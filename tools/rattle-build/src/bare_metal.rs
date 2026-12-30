//! Bare-metal self-hosting bootstrap planner (WP-1), pure-`std` peak RSS step
//! profiler (WP-2), and streaming 64 KiB Stage 4 == Stage 5 fixpoint verifier
//! (WP-6), grounded in upstream `rattle/bootstrap.sh`, `rattle/bootstrap/steps.sh`,
//! and `rattle/bazel/proofs.bzl:47-64`.

use crate::error::{Error, Result};
use crate::json_codec::Json;
use crate::scheduler::attach_linux_process_guardrails;
use crate::sha256::Sha256;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const STREAM_CHUNK_BYTES: usize = 64 * 1024;
pub const EXPECTED_PROFILE_LINES: usize = 10_950;
pub const EXPECTED_PROFILE_BYTES: u64 = 1_928_017;
pub const STAGE1_ANTT_JOB_MIB: u64 = 4_403; // 4.3 GiB from rattle/bootstrap/steps.sh:139
pub const FULL_PROVE_HOST_FLOOR_MIB: u64 = 30_720; // ~32 GiB host floor (proofs.bzl:43)
pub const COMPILER_VERDICT_BUDGET_MIB: u64 = 8_000; // proofs.bzl:63

/// Environment variables scrubbed by `rattle/bootstrap/steps.sh:10-14` to keep
/// Stage 4 == Stage 5 byte-identical.
pub const HERMETIC_UNSET_VARS: &[&str] = &[
    "CARGO_ENCODED_RUSTFLAGS",
    "ANTT",
    "TIME",
    "MAX_TYPE_DEPTH",
    "SEARCH_DEPTH",
    "MAX_MACRO_DEPTH",
];

/// Measured upstream proof/compilation step memory budgets (`rattle/bazel/proofs.bzl:47-64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofBudgetClass {
    CasHitOnly,
    SmallStdlibTyping,
    SmallStdlibContracts,
    SmallStdlibTheorem,
    Crate3kTyping,
    Crate3kContracts,
    Crate3kTheorem,
    Crate3kVerdict,
    LargeStdlibTheorem,
    LargeUserTheorem,
    CompilerContracts,
    CompilerLargeContracts,
    CompilerTheorem,
    CompilerVerdict,
    Stage1AnttJob,
}

impl ProofBudgetClass {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "cas-hit" => Ok(Self::CasHitOnly),
            "small-stdlib-typing" => Ok(Self::SmallStdlibTyping),
            "small-stdlib-contracts" => Ok(Self::SmallStdlibContracts),
            "small-stdlib-theorem" => Ok(Self::SmallStdlibTheorem),
            "crate3k-typing" => Ok(Self::Crate3kTyping),
            "crate3k-contracts" => Ok(Self::Crate3kContracts),
            "crate3k-theorem" => Ok(Self::Crate3kTheorem),
            "crate3k-verdict" => Ok(Self::Crate3kVerdict),
            "large-stdlib-theorem" => Ok(Self::LargeStdlibTheorem),
            "large-user-theorem" => Ok(Self::LargeUserTheorem),
            "compiler-contracts" => Ok(Self::CompilerContracts),
            "compiler-large-contracts" => Ok(Self::CompilerLargeContracts),
            "compiler-theorem" => Ok(Self::CompilerTheorem),
            "compiler-verdict" => Ok(Self::CompilerVerdict),
            "stage1-antt" => Ok(Self::Stage1AnttJob),
            other => Err(Error::Config(format!(
                "unknown budget class `{other}`"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CasHitOnly => "cas-hit",
            Self::SmallStdlibTyping => "small-stdlib-typing",
            Self::SmallStdlibContracts => "small-stdlib-contracts",
            Self::SmallStdlibTheorem => "small-stdlib-theorem",
            Self::Crate3kTyping => "crate3k-typing",
            Self::Crate3kContracts => "crate3k-contracts",
            Self::Crate3kTheorem => "crate3k-theorem",
            Self::Crate3kVerdict => "crate3k-verdict",
            Self::LargeStdlibTheorem => "large-stdlib-theorem",
            Self::LargeUserTheorem => "large-user-theorem",
            Self::CompilerContracts => "compiler-contracts",
            Self::CompilerLargeContracts => "compiler-large-contracts",
            Self::CompilerTheorem => "compiler-theorem",
            Self::CompilerVerdict => "compiler-verdict",
            Self::Stage1AnttJob => "stage1-antt",
        }
    }

    pub fn budget_mb(self) -> u64 {
        match self {
            Self::CasHitOnly => 100,
            Self::SmallStdlibTyping => 800,
            Self::SmallStdlibContracts => 1_200,
            Self::SmallStdlibTheorem => 2_000,
            Self::Crate3kTyping => 1_100,
            Self::Crate3kContracts => 1_900,
            Self::Crate3kTheorem => 4_400,
            Self::Crate3kVerdict => 5_000,
            Self::LargeStdlibTheorem => 7_900,
            Self::LargeUserTheorem => 12_500,
            Self::CompilerContracts => 2_400,
            Self::CompilerLargeContracts => 6_700,
            Self::CompilerTheorem => 3_600,
            Self::CompilerVerdict => COMPILER_VERDICT_BUDGET_MIB,
            Self::Stage1AnttJob => STAGE1_ANTT_JOB_MIB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapProfile {
    LowRam,
    Balanced,
    FullProve,
}

impl BootstrapProfile {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "low-ram" => Ok(Self::LowRam),
            "balanced" => Ok(Self::Balanced),
            "full-prove" => Ok(Self::FullProve),
            other => Err(Error::Config(format!(
                "unknown bootstrap profile `{other}` (expected low-ram, balanced, or full-prove)"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::LowRam => "low-ram",
            Self::Balanced => "balanced",
            Self::FullProve => "full-prove",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BootstrapPlanRequest {
    pub profile: BootstrapProfile,
    pub mem_available_mib: u64,
    pub cpu_count: u32,
    pub max_jobs_override: Option<u32>,
    pub threads_override: Option<u32>,
    pub prebuilt_rattle: Option<PathBuf>,
    pub profile_txt_path: Option<PathBuf>,
    pub allow_oversubscribe: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagePlan {
    pub stage: u8,
    pub name: String,
    pub max_jobs: u32,
    pub threads: u32,
    pub antt_cache_dir: String,
    pub requires_cargo: bool,
    pub est_peak_mib: u64,
    pub notes: String,
}

impl StagePlan {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("stage".to_string(), Json::Uint(u64::from(self.stage)));
        m.insert("name".to_string(), Json::Str(self.name.clone()));
        m.insert("max_jobs".to_string(), Json::Uint(u64::from(self.max_jobs)));
        m.insert("threads".to_string(), Json::Uint(u64::from(self.threads)));
        m.insert(
            "antt_cache_dir".to_string(),
            Json::Str(self.antt_cache_dir.clone()),
        );
        m.insert("requires_cargo".to_string(), Json::Bool(self.requires_cargo));
        m.insert("est_peak_mib".to_string(), Json::Uint(self.est_peak_mib));
        m.insert("notes".to_string(), Json::Str(self.notes.clone()));
        Json::Obj(m)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapPlan {
    pub profile: BootstrapProfile,
    pub mem_available_mib: u64,
    pub cpu_count: u32,
    pub effective_max_jobs: u32,
    pub effective_threads: u32,
    pub env_gate_blocked: bool,
    pub env_gate_reason: Option<String>,
    pub profile_txt_verified: Option<bool>,
    pub rattle_binary_formally_verified: bool,
    pub stages: Vec<StagePlan>,
}

impl BootstrapPlan {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-bootstrap-plan-v1".to_string()),
        );
        m.insert(
            "profile".to_string(),
            Json::Str(self.profile.as_str().to_string()),
        );
        m.insert(
            "mem_available_mib".to_string(),
            Json::Uint(self.mem_available_mib),
        );
        m.insert("cpu_count".to_string(), Json::Uint(u64::from(self.cpu_count)));
        m.insert(
            "effective_max_jobs".to_string(),
            Json::Uint(u64::from(self.effective_max_jobs)),
        );
        m.insert(
            "effective_threads".to_string(),
            Json::Uint(u64::from(self.effective_threads)),
        );
        m.insert(
            "env_gate_blocked".to_string(),
            Json::Bool(self.env_gate_blocked),
        );
        m.insert(
            "env_gate_reason".to_string(),
            match &self.env_gate_reason {
                Some(r) => Json::Str(r.clone()),
                None => Json::Null,
            },
        );
        m.insert(
            "profile_txt_verified".to_string(),
            match self.profile_txt_verified {
                Some(v) => Json::Bool(v),
                None => Json::Null,
            },
        );
        m.insert(
            "rattle_binary_formally_verified".to_string(),
            Json::Bool(self.rattle_binary_formally_verified),
        );
        m.insert(
            "hermetic_unset_vars".to_string(),
            Json::Arr(
                HERMETIC_UNSET_VARS
                    .iter()
                    .map(|s| Json::Str((*s).to_string()))
                    .collect(),
            ),
        );
        m.insert(
            "stages".to_string(),
            Json::Arr(self.stages.iter().map(StagePlan::to_json).collect()),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "Bare-Metal Bootstrap Plan (profile={}, mem={} MiB, cpus={}, jobs={}, threads={}, env_gate_blocked={})\n",
            self.profile.as_str(),
            self.mem_available_mib,
            self.cpu_count,
            self.effective_max_jobs,
            self.effective_threads,
            self.env_gate_blocked,
        ));
        if let Some(ref reason) = self.env_gate_reason {
            out.push_str(&format!("  ENV_GATE: {reason}\n"));
        }
        for s in &self.stages {
            out.push_str(&format!(
                "  Stage {}: {:<22} jobs={} threads={} cargo={} peak~{} MiB cache={}\n",
                s.stage,
                s.name,
                s.max_jobs,
                s.threads,
                s.requires_cargo,
                s.est_peak_mib,
                s.antt_cache_dir,
            ));
        }
        out
    }
}

/// Parse `MemAvailable:` in KiB from `/proc/meminfo` text.
pub fn parse_proc_meminfo_available_kb(raw: &str) -> Option<u64> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("MemAvailable:") {
            let tok = rest.split_whitespace().next()?;
            return tok.parse::<u64>().ok();
        }
    }
    None
}

/// Parse `VmHWM:` (or fallback `VmRSS:`) in KiB from `/proc/<pid>/status` text.
pub fn parse_proc_status_vm_hwm_kb(raw: &str) -> Option<u64> {
    let mut rss_fallback = None;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("VmHWM:") {
            if let Some(val) = rest.split_whitespace().next().and_then(|t| t.parse::<u64>().ok()) {
                return Some(val);
            }
        }
        if let Some(rest) = trimmed.strip_prefix("VmRSS:") {
            rss_fallback = rest.split_whitespace().next().and_then(|t| t.parse::<u64>().ok());
        }
    }
    rss_fallback
}

/// Read host `MemAvailable` in MiB from `/proc/meminfo` (returns `0` if unavailable).
pub fn host_mem_available_mib() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| parse_proc_meminfo_available_kb(&s))
        .map(|kb| kb / 1024)
        .unwrap_or(0)
}

/// Read host logical CPU count (minimum `1`).
pub fn host_cpu_count() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get().min(u32::MAX as usize) as u32)
        .unwrap_or(1)
        .max(1)
}

/// Verify `rattle/compiler/cli/rattle/profile.txt` exists and matches expected
/// upstream byte/line counts via streaming 64 KiB reads.
pub fn verify_profile_txt(path: &Path) -> Result<bool> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() {
        return Err(Error::Policy(format!(
            "profile.txt `{}` is not a plain file",
            path.display()
        )));
    }
    let mut f = File::open(path)?;
    let mut buf = [0u8; STREAM_CHUNK_BYTES];
    let mut total_bytes: u64 = 0;
    let mut total_lines: usize = 0;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total_bytes = total_bytes.saturating_add(n as u64);
        for &b in &buf[..n] {
            if b == b'\n' {
                total_lines = total_lines.saturating_add(1);
            }
        }
    }
    Ok(total_bytes == EXPECTED_PROFILE_BYTES && total_lines == EXPECTED_PROFILE_LINES)
}

/// Build a memory-bounded, deterministic Stage 0..5 bootstrap plan (WP-1).
pub fn build_bootstrap_plan(req: &BootstrapPlanRequest) -> Result<BootstrapPlan> {
    let cpus = req.cpu_count.max(1);
    let mem = req.mem_available_mib;

    let stage1_fit = if mem < STAGE1_ANTT_JOB_MIB {
        1
    } else {
        (mem / STAGE1_ANTT_JOB_MIB).min(u64::from(cpus)) as u32
    };

    let (default_jobs, default_threads) = match req.profile {
        BootstrapProfile::LowRam => (1, 1),
        BootstrapProfile::Balanced => (stage1_fit.max(1).min(2), 2),
        BootstrapProfile::FullProve => (stage1_fit.max(1), 4),
    };

    let effective_max_jobs = req
        .max_jobs_override
        .map(|j| j.max(1))
        .unwrap_or(default_jobs);
    let effective_threads = req
        .threads_override
        .map(|t| t.clamp(1, 12))
        .unwrap_or(default_threads);

    let profile_txt_verified = match &req.profile_txt_path {
        Some(p) => Some(verify_profile_txt(p)?),
        None => None,
    };

    let (env_gate_blocked, env_gate_reason) = match req.profile {
        BootstrapProfile::FullProve if mem < FULL_PROVE_HOST_FLOOR_MIB && !req.allow_oversubscribe => (
            true,
            Some(format!(
                "full-prove requires >= {FULL_PROVE_HOST_FLOOR_MIB} MiB available RAM (host has {mem} MiB); pass --allow-oversubscribe to override"
            )),
        ),
        BootstrapProfile::LowRam | BootstrapProfile::Balanced
            if req.prebuilt_rattle.is_none()
                && mem < STAGE1_ANTT_JOB_MIB
                && !req.allow_oversubscribe =>
        (
            true,
            Some(format!(
                "Stage 1 compile_with_antt requires >= {STAGE1_ANTT_JOB_MIB} MiB (4.3 GiB) per job (host has {mem} MiB); supply --prebuilt-rattle or a larger host"
            )),
        ),
        _ => (false, None),
    };

    let stage1_note = if req.prebuilt_rattle.is_some() {
        "Compiles compiler/cli/bootstrap with trusted prebuilt rattle (skips stage0.sh)".to_string()
    } else {
        "Runs reference/stage0/stage0.sh --unproved (4.3 GiB/job; Theorem.antt checks backend proof)"
            .to_string()
    };

    let stages = vec![
        StagePlan {
            stage: 0,
            name: "build-antt".to_string(),
            max_jobs: effective_max_jobs,
            threads: effective_threads,
            antt_cache_dir: "build/stage0/antt-cache".to_string(),
            requires_cargo: true,
            est_peak_mib: 2_048,
            notes: "Cargo builds antt (x86_64-unknown-linux-musl) + generate_sources".to_string(),
        },
        StagePlan {
            stage: 1,
            name: "bootstrap-compiler".to_string(),
            max_jobs: if req.prebuilt_rattle.is_some() {
                effective_max_jobs
            } else {
                stage1_fit.min(effective_max_jobs).max(1)
            },
            threads: effective_threads,
            antt_cache_dir: "build/stage1/antt-cache".to_string(),
            requires_cargo: false,
            est_peak_mib: if req.prebuilt_rattle.is_some() {
                2_048
            } else {
                STAGE1_ANTT_JOB_MIB
            },
            notes: stage1_note,
        },
        StagePlan {
            stage: 2,
            name: "compile-prover-image".to_string(),
            max_jobs: effective_max_jobs,
            threads: effective_threads,
            antt_cache_dir: "build/stage2/antt-cache".to_string(),
            requires_cargo: true,
            est_peak_mib: COMPILER_VERDICT_BUDGET_MIB,
            notes: "Bounded compile + cargo rustc --offline musl build_image (links antt + facade)"
                .to_string(),
        },
        StagePlan {
            stage: 3,
            name: "dev-optimize".to_string(),
            max_jobs: effective_max_jobs,
            threads: effective_threads,
            antt_cache_dir: "build/stage3/antt-cache".to_string(),
            requires_cargo: false,
            est_peak_mib: ProofBudgetClass::CompilerTheorem.budget_mb(),
            notes: "Bounded optimize (fixes steps.sh nproc hardcode) + link --image".to_string(),
        },
        StagePlan {
            stage: 4,
            name: "o3-profile-stage4".to_string(),
            max_jobs: effective_max_jobs,
            threads: effective_threads,
            antt_cache_dir: "build/stage4/antt-cache".to_string(),
            requires_cargo: false,
            est_peak_mib: ProofBudgetClass::CompilerTheorem.budget_mb(),
            notes: "O3 with checked-in compiler/cli/rattle/profile.txt + link --image".to_string(),
        },
        StagePlan {
            stage: 5,
            name: "o3-fixpoint-stage5".to_string(),
            max_jobs: effective_max_jobs,
            threads: effective_threads,
            antt_cache_dir: "build/stage5/antt-cache".to_string(),
            requires_cargo: false,
            est_peak_mib: ProofBudgetClass::CompilerTheorem.budget_mb(),
            notes: "Must match Stage 4 byte-for-byte (verify-fixpoint); final binary unverified per bootstrap/README.md:31"
                .to_string(),
        },
    ];

    Ok(BootstrapPlan {
        profile: req.profile,
        mem_available_mib: mem,
        cpu_count: cpus,
        effective_max_jobs,
        effective_threads,
        env_gate_blocked,
        env_gate_reason,
        profile_txt_verified,
        rattle_binary_formally_verified: false,
        stages,
    })
}

/// WP-2: Pure-`std` peak RSS sample for a single command invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepMemorySample {
    pub label: String,
    pub budget_class: ProofBudgetClass,
    pub budget_mb: u64,
    pub peak_rss_kb: u64,
    pub peak_rss_mb: u64,
    pub wall_ms: u64,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub oom_risk: &'static str,
}

impl StepMemorySample {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-mem-profile-v1".to_string()),
        );
        m.insert("label".to_string(), Json::Str(self.label.clone()));
        m.insert(
            "budget_class".to_string(),
            Json::Str(self.budget_class.as_str().to_string()),
        );
        m.insert("budget_mb".to_string(), Json::Uint(self.budget_mb));
        m.insert("peak_rss_kb".to_string(), Json::Uint(self.peak_rss_kb));
        m.insert("peak_rss_mb".to_string(), Json::Uint(self.peak_rss_mb));
        m.insert("wall_ms".to_string(), Json::Uint(self.wall_ms));
        m.insert(
            "exit_code".to_string(),
            match self.exit_code {
                Some(c) if c >= 0 => Json::Uint(c as u64),
                _ => Json::Null,
            },
        );
        m.insert("timed_out".to_string(), Json::Bool(self.timed_out));
        m.insert("oom_risk".to_string(), Json::Str(self.oom_risk.to_string()));
        Json::Obj(m)
    }
}

pub fn classify_oom_risk(peak_rss_mb: u64, budget_mb: u64) -> &'static str {
    if budget_mb == 0 || peak_rss_mb > budget_mb {
        "fail"
    } else if peak_rss_mb.saturating_mul(100) >= budget_mb.saturating_mul(85) {
        "warn"
    } else {
        "ok"
    }
}

/// Spawn `program` with `args`, poll `/proc/<pid>/status` (`VmHWM`/`VmRSS`) until
/// exit or `timeout`, and classify peak RSS against `budget_class`.
pub fn profile_command(
    label: &str,
    budget_class: ProofBudgetClass,
    program: &Path,
    args: &[String],
    timeout: Duration,
) -> Result<StepMemorySample> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env("LC_ALL", "C");
    for var in HERMETIC_UNSET_VARS {
        cmd.env_remove(var);
    }
    attach_linux_process_guardrails(&mut cmd, None);

    let start = Instant::now();
    let mut child = cmd.spawn()?;
    let pid = child.id();
    let status_path = PathBuf::from(format!("/proc/{pid}/status"));
    let mut peak_kb: u64 = 0;
    let mut timed_out = false;
    let mut exit_code: Option<i32> = None;

    loop {
        if let Ok(raw) = fs::read_to_string(&status_path) {
            if let Some(kb) = parse_proc_status_vm_hwm_kb(&raw) {
                if kb > peak_kb {
                    peak_kb = kb;
                }
            }
        }
        if let Some(st) = child.try_wait()? {
            exit_code = st.code();
            break;
        }
        if start.elapsed() >= timeout {
            timed_out = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }

    let peak_mb = peak_kb.div_ceil(1024);
    let budget_mb = budget_class.budget_mb();
    let wall_ms = start.elapsed().as_millis().min(u64::MAX as u128) as u64;
    Ok(StepMemorySample {
        label: label.to_string(),
        budget_class,
        budget_mb,
        peak_rss_kb: peak_kb,
        peak_rss_mb: peak_mb,
        wall_ms,
        exit_code,
        timed_out,
        oom_risk: classify_oom_risk(peak_mb, budget_mb),
    })
}

/// WP-6: Streaming 64 KiB Stage 4 == Stage 5 fixpoint verification report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixpointReport {
    pub byte_identical: bool,
    pub files_compared: usize,
    pub total_bytes_compared: u64,
    pub stage4_tree_sha256: String,
    pub stage5_tree_sha256: String,
    pub mismatches: Vec<String>,
    pub rattle_binary_formally_verified: bool,
}

impl FixpointReport {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-fixpoint-v1".to_string()),
        );
        m.insert(
            "byte_identical".to_string(),
            Json::Bool(self.byte_identical),
        );
        m.insert(
            "files_compared".to_string(),
            Json::Uint(self.files_compared as u64),
        );
        m.insert(
            "total_bytes_compared".to_string(),
            Json::Uint(self.total_bytes_compared),
        );
        m.insert(
            "stage4_tree_sha256".to_string(),
            Json::Str(self.stage4_tree_sha256.clone()),
        );
        m.insert(
            "stage5_tree_sha256".to_string(),
            Json::Str(self.stage5_tree_sha256.clone()),
        );
        m.insert(
            "mismatches".to_string(),
            Json::Arr(
                self.mismatches
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect(),
            ),
        );
        m.insert(
            "rattle_binary_formally_verified".to_string(),
            Json::Bool(self.rattle_binary_formally_verified),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut out = format!(
            "Fixpoint Verification (byte_identical={}, files={}, bytes={}, formally_verified={})\n  stage4={}\n  stage5={}\n",
            self.byte_identical,
            self.files_compared,
            self.total_bytes_compared,
            self.rattle_binary_formally_verified,
            self.stage4_tree_sha256,
            self.stage5_tree_sha256,
        );
        for mm in &self.mismatches {
            out.push_str(&format!("  MISMATCH: {mm}\n"));
        }
        out
    }
}

fn collect_plain_files(root: &Path, cur: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(cur)? {
        entries.push(entry?.path());
    }
    entries.sort();
    for path in entries {
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            return Err(Error::Policy(format!(
                "fixpoint verification rejects symlink `{}`",
                path.display()
            )));
        }
        if meta.file_type().is_dir() {
            collect_plain_files(root, &path, out)?;
        } else if meta.file_type().is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| Error::Config(format!("strip_prefix failed: {e}")))?;
            out.push(rel.to_path_buf());
        } else {
            return Err(Error::Policy(format!(
                "fixpoint verification rejects non-plain file `{}`",
                path.display()
            )));
        }
    }
    Ok(())
}

fn stream_hash_file_64k(path: &Path) -> Result<(String, u64)> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; STREAM_CHUNK_BYTES];
    let mut total: u64 = 0;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }
    Ok((h.finalize_hex(), total))
}

fn stream_compare_exact_64k(a: &Path, b: &Path) -> Result<bool> {
    let mut fa = File::open(a)?;
    let mut fb = File::open(b)?;
    let mut ba = [0u8; STREAM_CHUNK_BYTES];
    let mut bb = [0u8; STREAM_CHUNK_BYTES];
    loop {
        let na = read_full_chunk(&mut fa, &mut ba)?;
        let nb = read_full_chunk(&mut fb, &mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

fn read_full_chunk(f: &mut File, buf: &mut [u8]) -> Result<usize> {
    let mut filled = 0usize;
    while filled < buf.len() {
        let n = f.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(filled)
}

/// Compare Stage 4 and Stage 5 output directories using bounded 64 KiB streaming I/O.
pub fn verify_fixpoint_dirs(stage4: &Path, stage5: &Path) -> Result<FixpointReport> {
    let mut f4 = Vec::new();
    let mut f5 = Vec::new();
    collect_plain_files(stage4, stage4, &mut f4)?;
    collect_plain_files(stage5, stage5, &mut f5)?;
    f4.sort();
    f5.sort();

    let mut mismatches = Vec::new();
    let mut h4 = Sha256::new();
    let mut h5 = Sha256::new();
    h4.update(b"rattle-fixpoint-tree-v1\0");
    h5.update(b"rattle-fixpoint-tree-v1\0");

    let mut map4 = BTreeMap::new();
    for rel in &f4 {
        let (sha, sz) = stream_hash_file_64k(&stage4.join(rel))?;
        let key = rel.to_string_lossy().into_owned();
        h4.update(&(key.len() as u64).to_le_bytes());
        h4.update(key.as_bytes());
        h4.update(sha.as_bytes());
        map4.insert(key, (rel.clone(), sha, sz));
    }

    let mut map5 = BTreeMap::new();
    for rel in &f5 {
        let (sha, sz) = stream_hash_file_64k(&stage5.join(rel))?;
        let key = rel.to_string_lossy().into_owned();
        h5.update(&(key.len() as u64).to_le_bytes());
        h5.update(key.as_bytes());
        h5.update(sha.as_bytes());
        map5.insert(key, (rel.clone(), sha, sz));
    }

    let mut files_compared = 0usize;
    let mut total_bytes_compared = 0u64;

    for (key, (rel4, sha4, sz4)) in &map4 {
        match map5.get(key) {
            None => mismatches.push(format!("missing in stage5: {key}")),
            Some((rel5, sha5, sz5)) => {
                files_compared += 1;
                total_bytes_compared = total_bytes_compared.saturating_add(*sz4);
                if sz4 != sz5 || sha4 != sha5 {
                    mismatches.push(format!(
                        "content differs for `{key}` (stage4={sz4}B/{sha4}, stage5={sz5}B/{sha5})"
                    ));
                } else if !stream_compare_exact_64k(&stage4.join(rel4), &stage5.join(rel5))? {
                    mismatches.push(format!("byte comparison failed for `{key}`"));
                }
            }
        }
    }
    for key in map5.keys() {
        if !map4.contains_key(key) {
            mismatches.push(format!("extra in stage5: {key}"));
        }
    }

    let stage4_tree_sha256 = h4.finalize_hex();
    let stage5_tree_sha256 = h5.finalize_hex();
    let byte_identical = mismatches.is_empty() && stage4_tree_sha256 == stage5_tree_sha256;

    Ok(FixpointReport {
        byte_identical,
        files_compared,
        total_bytes_compared,
        stage4_tree_sha256,
        stage5_tree_sha256,
        mismatches,
        rattle_binary_formally_verified: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_meminfo_and_status_and_enforces_ram_gate() {
        let meminfo = "MemTotal:       8178892 kB\nMemFree:        6710886 kB\nMemAvailable:   6920601 kB\n";
        assert_eq!(parse_proc_meminfo_available_kb(meminfo), Some(6_920_601));

        let status = "Name:\trattle\nVmPeak:\t123456 kB\nVmHWM:\t 42000 kB\nVmRSS:\t 31000 kB\n";
        assert_eq!(parse_proc_status_vm_hwm_kb(status), Some(42_000));

        let plan = build_bootstrap_plan(&BootstrapPlanRequest {
            profile: BootstrapProfile::FullProve,
            mem_available_mib: 6_600,
            cpu_count: 2,
            max_jobs_override: None,
            threads_override: None,
            prebuilt_rattle: None,
            profile_txt_path: None,
            allow_oversubscribe: false,
        })
        .expect("plan");
        assert!(plan.env_gate_blocked);
        assert!(!plan.rattle_binary_formally_verified);
        assert_eq!(plan.stages.len(), 6);
    }
}
