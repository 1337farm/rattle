//! Pure-`std` Option C 3-headed formal verification orchestration driver.
//!
//! Dispatches formal verification obligations across three pluggable subprocess
//! heads — **AnTT** (`unbounded-proof`), **Kani** (`bounded-model-check`), and
//! **TLC** (`finite-state-model`) — while strictly preserving separate per-head
//! guarantee levels, pinning backend binary SHA-256 digests in a domain-separated
//! `rattle-formal-v1` CAS namespace, and failing closed on proof holes, timeouts,
//! or missing binaries under `--strict`.

use crate::error::{Error, Result};
use crate::fs_safe::{atomic_write_bytes, hash_file};
use crate::json_codec::{parse_json, Json};
use crate::proc_exec::{run_command, ProcOutcome};
use crate::scheduler::{attach_linux_process_guardrails, ResourceBudget, StepReservation};
use crate::sha256::Sha256;
use crate::toml_codec::{parse_toml, TomlVal};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub const FORMAL_RECEIPT_SCHEMA: &str = "rattle-formal-receipt-v1";
const FORMAL_CAS_DOMAIN: &[u8] = b"rattle-formal-v1\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormalHead {
    Antt,
    Kani,
    Tlc,
}

impl FormalHead {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Antt => "antt",
            Self::Kani => "kani",
            Self::Tlc => "tlc",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "antt" => Ok(Self::Antt),
            "kani" => Ok(Self::Kani),
            "tlc" => Ok(Self::Tlc),
            other => Err(Error::Config(format!(
                "unknown formal head `{other}` (expected antt, kani, or tlc)"
            ))),
        }
    }

    pub fn guarantee_level(self) -> &'static str {
        match self {
            Self::Antt => "unbounded-proof",
            Self::Kani => "bounded-model-check",
            Self::Tlc => "finite-state-model",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormalStatus {
    Passed,
    CacheHit,
    Failed,
    TimedOut,
    SkippedEnvGate,
}

impl FormalStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::CacheHit => "cache_hit",
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::SkippedEnvGate => "skipped_env_gate",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObligationSpec {
    pub id: String,
    pub source_files: Vec<String>,
    pub heads: Vec<FormalHead>,
    pub antt_spec: Option<String>,
    pub kani_manifest: Option<String>,
    pub kani_harness: Option<String>,
    pub kani_unwind: Option<u32>,
    pub tla_spec: Option<String>,
    pub tla_cfg: Option<String>,
    pub timeout_secs: u64,
    pub mem_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalManifest {
    pub schema_version: u64,
    pub obligations: Vec<ObligationSpec>,
}

impl FormalManifest {
    pub fn parse(raw: &str) -> Result<Self> {
        let doc = parse_toml(raw)?;
        let schema_version = doc
            .get("schema_version")
            .and_then(TomlVal::as_u64)
            .ok_or_else(|| {
                Error::Config("formal manifest missing integer `schema_version`".to_string())
            })?;
        if schema_version != 1 {
            return Err(Error::Config(format!(
                "unsupported formal manifest schema_version {schema_version} (expected 1)"
            )));
        }
        let arr = doc
            .get("obligation")
            .and_then(TomlVal::as_arr)
            .ok_or_else(|| {
                Error::Config("formal manifest missing `[[obligation]]` entries".to_string())
            })?;
        let mut obligations = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            let tbl = item.as_table().ok_or_else(|| {
                Error::Config(format!("obligation[{idx}] must be a TOML table"))
            })?;
            let id = req_str(tbl, "id", idx)?;
            let source_files = parse_str_array(tbl.get("source_files"), &id, "source_files")?;
            if source_files.is_empty() {
                return Err(Error::Config(format!(
                    "obligation `{id}` must declare at least one entry in `source_files`"
                )));
            }
            let head_strs = parse_str_array(tbl.get("heads"), &id, "heads")?;
            if head_strs.is_empty() {
                return Err(Error::Config(format!(
                    "obligation `{id}` must declare at least one head in `heads`"
                )));
            }
            let mut heads = Vec::with_capacity(head_strs.len());
            for hs in head_strs {
                heads.push(FormalHead::parse(&hs)?);
            }
            crate::fs_safe::validate_manifest_rel_paths(&source_files, "source_files")?;
            let antt_spec = opt_str(tbl, "antt_spec", &id)?;
            crate::fs_safe::validate_opt_manifest_rel_path(antt_spec.as_deref(), "antt_spec")?;
            let kani_manifest = opt_str(tbl, "kani_manifest", &id)?;
            crate::fs_safe::validate_opt_manifest_rel_path(kani_manifest.as_deref(), "kani_manifest")?;
            let kani_harness = opt_str(tbl, "kani_harness", &id)?;
            let kani_unwind = opt_u32_min(tbl, "kani_unwind", &id, 1)?;
            let tla_spec = opt_str(tbl, "tla_spec", &id)?;
            crate::fs_safe::validate_opt_manifest_rel_path(tla_spec.as_deref(), "tla_spec")?;
            let tla_cfg = opt_str(tbl, "tla_cfg", &id)?;
            crate::fs_safe::validate_opt_manifest_rel_path(tla_cfg.as_deref(), "tla_cfg")?;
            let timeout_secs = opt_u64_default_min(tbl, "timeout_secs", &id, 60, 1)?;
            let mem_mb = opt_u64_default_min(tbl, "mem_mb", &id, 512, 64)?;
            obligations.push(ObligationSpec {
                id,
                source_files,
                heads,
                antt_spec,
                kani_manifest,
                kani_harness,
                kani_unwind,
                tla_spec,
                tla_cfg,
                timeout_secs,
                mem_mb,
            });
        }
        Ok(Self {
            schema_version,
            obligations,
        })
    }
}

fn req_str(tbl: &BTreeMap<String, TomlVal>, key: &str, idx: usize) -> Result<String> {
    tbl.get(key)
        .and_then(TomlVal::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Error::Config(format!(
                "obligation[{idx}] missing required non-empty string `{key}`"
            ))
        })
}

fn opt_str(tbl: &BTreeMap<String, TomlVal>, key: &str, id: &str) -> Result<Option<String>> {
    match tbl.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_str()
            .map(|s| Some(s.to_string()))
            .ok_or_else(|| Error::Config(format!("obligation `{id}` `{key}` must be a string"))),
    }
}

fn opt_u32_min(
    tbl: &BTreeMap<String, TomlVal>,
    key: &str,
    id: &str,
    min: u32,
) -> Result<Option<u32>> {
    let Some(v) = tbl.get(key) else {
        return Ok(None);
    };
    let n = v
        .as_u64()
        .ok_or_else(|| Error::Config(format!("obligation `{id}` `{key}` must be integer")))?;
    let u = u32::try_from(n)
        .map_err(|_| Error::Config(format!("obligation `{id}` `{key}` overflows u32")))?;
    Ok(Some(u.max(min)))
}

fn opt_u64_default_min(
    tbl: &BTreeMap<String, TomlVal>,
    key: &str,
    id: &str,
    default: u64,
    min: u64,
) -> Result<u64> {
    let Some(v) = tbl.get(key) else {
        return Ok(default);
    };
    let n = v
        .as_u64()
        .ok_or_else(|| Error::Config(format!("obligation `{id}` `{key}` must be integer")))?;
    Ok(n.max(min))
}

fn parse_str_array(val: Option<&TomlVal>, id: &str, field: &str) -> Result<Vec<String>> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_arr()
        .ok_or_else(|| Error::Config(format!("obligation `{id}` `{field}` must be an array")))?;
    let mut out = Vec::with_capacity(arr.len());
    for elem in arr {
        let s = elem.as_str().ok_or_else(|| {
            Error::Config(format!(
                "obligation `{id}` `{field}` contains non-string element"
            ))
        })?;
        out.push(s.to_string());
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct FormalBackends {
    pub antt_bin: Option<PathBuf>,
    pub kani_bin: Option<PathBuf>,
    pub java_bin: Option<PathBuf>,
    pub tla2tools_jar: Option<PathBuf>,
}

impl FormalBackends {
    pub fn discover_from_env() -> Self {
        Self {
            antt_bin: env_or_path("ANTT_BIN", "antt"),
            kani_bin: env_or_path("KANI_BIN", "cargo-kani"),
            java_bin: env_or_path("JAVA_BIN", "java"),
            tla2tools_jar: std::env::var_os("TLA2TOOLS_JAR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .filter(|p| p.is_file()),
        }
    }
}

fn env_or_path(env_key: &str, bin_name: &str) -> Option<PathBuf> {
    if let Some(v) = std::env::var_os(env_key).filter(|v| !v.is_empty()) {
        let p = PathBuf::from(v);
        if p.is_file() {
            return Some(p);
        }
        return None;
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(bin_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct FormalRunOptions {
    pub crate_root: PathBuf,
    pub manifest_path: PathBuf,
    pub cache_dir: PathBuf,
    pub head_filter: Option<FormalHead>,
    pub obligation_filter: Option<String>,
    pub strict: bool,
    pub backends: FormalBackends,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadResult {
    pub obligation_id: String,
    pub head: FormalHead,
    pub guarantee_level: &'static str,
    pub status: FormalStatus,
    pub action_key: Option<String>,
    pub backend_sha256: Option<String>,
    pub proof_holes: Option<u64>,
    pub bound_params: String,
    pub duration_ms: u64,
    pub detail: String,
}

impl HeadResult {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "obligation_id".to_string(),
            Json::Str(self.obligation_id.clone()),
        );
        m.insert("head".to_string(), Json::Str(self.head.as_str().to_string()));
        m.insert(
            "guarantee_level".to_string(),
            Json::Str(self.guarantee_level.to_string()),
        );
        m.insert(
            "status".to_string(),
            Json::Str(self.status.as_str().to_string()),
        );
        m.insert(
            "action_key".to_string(),
            match &self.action_key {
                Some(k) => Json::Str(k.clone()),
                None => Json::Null,
            },
        );
        m.insert(
            "backend_sha256".to_string(),
            match &self.backend_sha256 {
                Some(s) => Json::Str(s.clone()),
                None => Json::Null,
            },
        );
        m.insert(
            "proof_holes".to_string(),
            match self.proof_holes {
                Some(n) => Json::Uint(n),
                None => Json::Null,
            },
        );
        m.insert(
            "bound_params".to_string(),
            Json::Str(self.bound_params.clone()),
        );
        m.insert("duration_ms".to_string(), Json::Uint(self.duration_ms));
        m.insert("detail".to_string(), Json::Str(self.detail.clone()));
        Json::Obj(m)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalReceipt {
    pub manifest_sha256: String,
    pub overall_complete: bool,
    pub passed: usize,
    pub cached: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub skipped_env_gate: usize,
    pub results: Vec<HeadResult>,
}

impl FormalReceipt {
    pub fn to_json(&self) -> Json {
        let mut summary = BTreeMap::new();
        summary.insert("passed".to_string(), Json::Uint(self.passed as u64));
        summary.insert("cached".to_string(), Json::Uint(self.cached as u64));
        summary.insert("failed".to_string(), Json::Uint(self.failed as u64));
        summary.insert("timed_out".to_string(), Json::Uint(self.timed_out as u64));
        summary.insert(
            "skipped_env_gate".to_string(),
            Json::Uint(self.skipped_env_gate as u64),
        );

        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str(FORMAL_RECEIPT_SCHEMA.to_string()),
        );
        m.insert(
            "manifest_sha256".to_string(),
            Json::Str(self.manifest_sha256.clone()),
        );
        m.insert(
            "overall_complete".to_string(),
            Json::Bool(self.overall_complete),
        );
        m.insert("summary".to_string(), Json::Obj(summary));
        m.insert(
            "results".to_string(),
            Json::Arr(self.results.iter().map(HeadResult::to_json).collect()),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "Formal Verification Report (overall_complete={}, passed={}, cached={}, failed={}, timed_out={}, skipped_env_gate={})\n",
            self.overall_complete,
            self.passed,
            self.cached,
            self.failed,
            self.timed_out,
            self.skipped_env_gate,
        ));
        for r in &self.results {
            out.push_str(&format!(
                "  [{status:<16}] {id:<28} head={head:<4} ({guarantee}) {detail}\n",
                status = r.status.as_str(),
                id = r.obligation_id,
                head = r.head.as_str(),
                guarantee = r.guarantee_level,
                detail = r.detail,
            ));
        }
        out
    }
}

fn feed(h: &mut Sha256, k: &str, v: &str) {
    h.update(&(k.len() as u64).to_le_bytes());
    h.update(k.as_bytes());
    h.update(&(v.len() as u64).to_le_bytes());
    h.update(v.as_bytes());
}

fn compute_formal_action_key(
    ob: &ObligationSpec,
    head: FormalHead,
    backend_sha: &str,
    spec_sha: &str,
    source_shas: &[(String, String)],
    bound_params: &str,
) -> String {
    let mut h = Sha256::new();
    h.update(FORMAL_CAS_DOMAIN);
    feed(&mut h, "obligation_id", &ob.id);
    feed(&mut h, "head", head.as_str());
    feed(&mut h, "guarantee", head.guarantee_level());
    feed(&mut h, "backend_sha256", backend_sha);
    feed(&mut h, "spec_sha256", spec_sha);
    feed(&mut h, "bound_params", bound_params);
    for (rel, sha) in source_shas {
        feed(&mut h, "source_file", rel);
        feed(&mut h, "source_sha256", sha);
    }
    h.finalize_hex()
}

fn formal_cache_path(cache_dir: &Path, action_key: &str) -> PathBuf {
    cache_dir
        .join("v1")
        .join("formal")
        .join("actions")
        .join(&action_key[..2])
        .join(format!("{action_key}.json"))
}

fn try_read_formal_cache(cache_dir: &Path, action_key: &str) -> Option<Option<u64>> {
    let path = formal_cache_path(cache_dir, action_key);
    let raw = fs::read_to_string(path).ok()?;
    let json = parse_json(&raw).ok()?;
    let status = json.get("status").and_then(Json::as_str)?;
    if status != "passed" {
        return None;
    }
    let holes = match json.get("proof_holes") {
        Some(Json::Uint(n)) => Some(*n),
        Some(Json::Null) | None => None,
        _ => return None,
    };
    Some(holes)
}

fn write_formal_cache(
    cache_dir: &Path,
    action_key: &str,
    head: FormalHead,
    proof_holes: Option<u64>,
) -> Result<()> {
    let path = formal_cache_path(cache_dir, action_key);
    let mut m = BTreeMap::new();
    m.insert("schema".to_string(), Json::Str(FORMAL_RECEIPT_SCHEMA.to_string()));
    m.insert("status".to_string(), Json::Str("passed".to_string()));
    m.insert("head".to_string(), Json::Str(head.as_str().to_string()));
    m.insert(
        "proof_holes".to_string(),
        match proof_holes {
            Some(n) => Json::Uint(n),
            None => Json::Null,
        },
    );
    atomic_write_bytes(&path, Json::Obj(m).to_json_string().as_bytes())
}

fn has_antt_hole_marker(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    for marker in ["sorry", "admit", "unsolved hole", "proof hole"] {
        if lower.contains(marker) {
            return true;
        }
    }
    false
}

/// Execute all matching obligations from `manifest_path` across configured heads.
pub fn run_formal_verification(opts: &FormalRunOptions) -> Result<FormalReceipt> {
    let manifest_raw = crate::fs_safe::read_to_string_bounded_nofollow(&opts.manifest_path, 4 * 1024 * 1024)?;
    let manifest_sha256 = hash_file(&opts.manifest_path)?;
    let manifest = FormalManifest::parse(&manifest_raw)?;
    let budget = ResourceBudget::new(2, 4096);

    let mut results = Vec::new();
    for ob in &manifest.obligations {
        if let Some(ref only_id) = opts.obligation_filter {
            if &ob.id != only_id {
                continue;
            }
        }
        let mut source_shas = Vec::with_capacity(ob.source_files.len());
        for rel in &ob.source_files {
            let full = opts.crate_root.join(rel);
            let sha = hash_file(&full)?;
            source_shas.push((rel.clone(), sha));
        }
        source_shas.sort();

        for &head in &ob.heads {
            if let Some(filter) = opts.head_filter {
                if filter != head {
                    continue;
                }
            }
            let r = run_single_head(ob, head, &source_shas, opts, &budget)?;
            results.push(r);
        }
    }

    let mut passed = 0usize;
    let mut cached = 0usize;
    let mut failed = 0usize;
    let mut timed_out = 0usize;
    let mut skipped_env_gate = 0usize;
    for r in &results {
        match r.status {
            FormalStatus::Passed => passed += 1,
            FormalStatus::CacheHit => cached += 1,
            FormalStatus::Failed => failed += 1,
            FormalStatus::TimedOut => timed_out += 1,
            FormalStatus::SkippedEnvGate => skipped_env_gate += 1,
        }
    }
    let overall_complete =
        failed == 0 && timed_out == 0 && skipped_env_gate == 0 && (passed + cached) > 0;
    let receipt = FormalReceipt {
        manifest_sha256,
        overall_complete,
        passed,
        cached,
        failed,
        timed_out,
        skipped_env_gate,
        results,
    };
    if opts.strict && !receipt.overall_complete {
        return Err(Error::Policy(format!(
            "formal verification incomplete under --strict (passed={}, cached={}, failed={}, timed_out={}, skipped_env_gate={})",
            receipt.passed, receipt.cached, receipt.failed, receipt.timed_out, receipt.skipped_env_gate
        )));
    }
    Ok(receipt)
}

fn skipped_result(ob: &ObligationSpec, head: FormalHead, detail: impl Into<String>) -> HeadResult {
    HeadResult {
        obligation_id: ob.id.clone(),
        head,
        guarantee_level: head.guarantee_level(),
        status: FormalStatus::SkippedEnvGate,
        action_key: None,
        backend_sha256: None,
        proof_holes: None,
        bound_params: String::new(),
        duration_ms: 0,
        detail: detail.into(),
    }
}

fn run_single_head(
    ob: &ObligationSpec,
    head: FormalHead,
    source_shas: &[(String, String)],
    opts: &FormalRunOptions,
    budget: &ResourceBudget,
) -> Result<HeadResult> {
    let (mut cmd, backend_sha, spec_sha, bound_params) = match head {
        FormalHead::Antt => {
            let Some(ref antt_bin) = opts.backends.antt_bin else {
                return Ok(skipped_result(ob, head, "ENV_GATE: antt binary not installed"));
            };
            let Some(ref rel_spec) = ob.antt_spec else {
                return Ok(skipped_result(ob, head, "no `antt_spec` configured"));
            };
            let spec_path = opts.crate_root.join(rel_spec);
            if !spec_path.is_file() {
                return Ok(skipped_result(
                    ob,
                    head,
                    format!("spec file missing: `{rel_spec}`"),
                ));
            }
            let mut c = Command::new(antt_bin);
            c.arg("check").arg(&spec_path);
            (
                c,
                hash_file(antt_bin)?,
                hash_file(&spec_path)?,
                "unbounded".to_string(),
            )
        }
        FormalHead::Kani => {
            let Some(ref kani_bin) = opts.backends.kani_bin else {
                return Ok(skipped_result(ob, head, "ENV_GATE: cargo-kani not installed"));
            };
            let (Some(ref rel_man), Some(ref harness)) = (&ob.kani_manifest, &ob.kani_harness)
            else {
                return Ok(skipped_result(
                    ob,
                    head,
                    "no `kani_manifest`/`kani_harness` configured",
                ));
            };
            let man_path = opts.crate_root.join(rel_man);
            if !man_path.is_file() {
                return Ok(skipped_result(
                    ob,
                    head,
                    format!("kani manifest missing: `{rel_man}`"),
                ));
            }
            let mut c = Command::new(kani_bin);
            c.arg("--manifest-path")
                .arg(&man_path)
                .arg("--harness")
                .arg(harness);
            let bound = match ob.kani_unwind {
                Some(u) => {
                    c.arg("--unwind").arg(u.to_string());
                    format!("harness={harness},unwind={u},unwinding_assertions=on")
                }
                None => format!("harness={harness},unwinding_assertions=on"),
            };
            (c, hash_file(kani_bin)?, hash_file(&man_path)?, bound)
        }
        FormalHead::Tlc => {
            let (Some(ref java_bin), Some(ref jar_path)) =
                (&opts.backends.java_bin, &opts.backends.tla2tools_jar)
            else {
                return Ok(skipped_result(
                    ob,
                    head,
                    "ENV_GATE: java or TLA2TOOLS_JAR not installed",
                ));
            };
            let (Some(ref rel_spec), Some(ref rel_cfg)) = (&ob.tla_spec, &ob.tla_cfg) else {
                return Ok(skipped_result(
                    ob,
                    head,
                    "no `tla_spec`/`tla_cfg` configured",
                ));
            };
            let spec_path = opts.crate_root.join(rel_spec);
            let cfg_path = opts.crate_root.join(rel_cfg);
            if !spec_path.is_file() || !cfg_path.is_file() {
                return Ok(skipped_result(
                    ob,
                    head,
                    format!("TLA+ spec or cfg missing: `{rel_spec}`, `{rel_cfg}`"),
                ));
            }
            let cfg_sha = hash_file(&cfg_path)?;
            let mut c = Command::new(java_bin);
            c.arg(format!("-Xmx{}m", ob.mem_mb))
                .arg("-cp")
                .arg(jar_path)
                .arg("tlc2.TLC")
                .arg("-deadlock")
                .arg("-workers")
                .arg("1")
                .arg("-config")
                .arg(&cfg_path)
                .arg(&spec_path);
            let bound = format!("workers=1,mem_mb={},cfg_sha={cfg_sha}", ob.mem_mb);
            (c, hash_file(jar_path)?, hash_file(&spec_path)?, bound)
        }
    };

    let action_key =
        compute_formal_action_key(ob, head, &backend_sha, &spec_sha, source_shas, &bound_params);
    if let Some(cached_holes) = try_read_formal_cache(&opts.cache_dir, &action_key) {
        return Ok(HeadResult {
            obligation_id: ob.id.clone(),
            head,
            guarantee_level: head.guarantee_level(),
            status: FormalStatus::CacheHit,
            action_key: Some(action_key),
            backend_sha256: Some(backend_sha),
            proof_holes: cached_holes,
            bound_params,
            duration_ms: 0,
            detail: "verified from formal CAS cache".to_string(),
        });
    }

    let _permit = budget.acquire(StepReservation {
        cpu_reserve: 1,
        mem_mb: ob.mem_mb,
        cli_threads: 1,
    });
    attach_linux_process_guardrails(&mut cmd, None);
    let started = Instant::now();
    let outcome = run_command(
        &mut cmd,
        Some(Duration::from_secs(ob.timeout_secs)),
        Duration::from_millis(10),
    )?;
    let duration_ms = started.elapsed().as_millis() as u64;

    match outcome {
        ProcOutcome::TimedOut { .. } => Ok(HeadResult {
            obligation_id: ob.id.clone(),
            head,
            guarantee_level: head.guarantee_level(),
            status: FormalStatus::TimedOut,
            action_key: Some(action_key),
            backend_sha256: Some(backend_sha),
            proof_holes: None,
            bound_params,
            duration_ms,
            detail: format!("timed out after {}s", ob.timeout_secs),
        }),
        ProcOutcome::Exited {
            code: Some(0),
            signal: None,
            stderr,
        } => {
            if head == FormalHead::Antt && has_antt_hole_marker(&stderr) {
                return Ok(HeadResult {
                    obligation_id: ob.id.clone(),
                    head,
                    guarantee_level: head.guarantee_level(),
                    status: FormalStatus::Failed,
                    action_key: Some(action_key),
                    backend_sha256: Some(backend_sha),
                    proof_holes: Some(1),
                    bound_params,
                    duration_ms,
                    detail: "antt output reported proof hole/sorry/admit".to_string(),
                });
            }
            let proof_holes = if head == FormalHead::Antt {
                Some(0)
            } else {
                None
            };
            write_formal_cache(&opts.cache_dir, &action_key, head, proof_holes)?;
            Ok(HeadResult {
                obligation_id: ob.id.clone(),
                head,
                guarantee_level: head.guarantee_level(),
                status: FormalStatus::Passed,
                action_key: Some(action_key),
                backend_sha256: Some(backend_sha),
                proof_holes,
                bound_params,
                duration_ms,
                detail: "verified".to_string(),
            })
        }
        ProcOutcome::Exited {
            code,
            signal,
            stderr,
        } => Ok(HeadResult {
            obligation_id: ob.id.clone(),
            head,
            guarantee_level: head.guarantee_level(),
            status: FormalStatus::Failed,
            action_key: Some(action_key),
            backend_sha256: Some(backend_sha),
            proof_holes: None,
            bound_params,
            duration_ms,
            detail: format!(
                "checker failed (code={code:?}, signal={signal:?}): {}",
                stderr.lines().next().unwrap_or("")
            ),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_manifest_and_separates_head_guarantees() {
        let toml = r#"
schema_version = 1

[[obligation]]
id = "resource_budget"
source_files = ["src/scheduler.rs"]
heads = ["antt", "kani", "tlc"]
antt_spec = "proofs/FormalInvariants.antt"
kani_manifest = "proofs/kani/Cargo.toml"
kani_harness = "check_budget"
kani_unwind = 8
tla_spec = "proofs/tla/ResourceBudget.tla"
tla_cfg = "proofs/tla/ResourceBudget.cfg"
timeout_secs = 30
mem_mb = 512
"#;
        let m = FormalManifest::parse(toml).expect("parse formal manifest");
        assert_eq!(m.obligations.len(), 1);
        assert_eq!(FormalHead::Antt.guarantee_level(), "unbounded-proof");
        assert_eq!(FormalHead::Kani.guarantee_level(), "bounded-model-check");
        assert_eq!(FormalHead::Tlc.guarantee_level(), "finite-state-model");
    }
}
