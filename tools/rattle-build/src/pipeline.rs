//! Per-crate proved build/prove pipeline with strict `<output>.cache/` wipe,
//! `--allow-unproved` gating, isolated `dev --trial` mode, `ResourceBudget`
//! admission control, TOCTOU-free input snapshots, optional `RATTLE_OP_TRACE`
//! invariant tracing, and JSON build receipt.

use crate::cas::{CasActionMeta, CasKeyInputs, CasStore};
use crate::error::{Error, Result};
use crate::fs_safe::{atomic_write_bytes, hash_dir_tree, hash_file, InputSnapshot};
use crate::json_codec::Json;
use crate::manifest::{CheckedReleaseMode, CrateKind, Manifest};
use crate::op_debug::{OpKind, OpPhase, OpTrace};
use crate::pipeline_exec::{run_antt_only, run_proved_pipeline, run_unproved_build};
use crate::scheduler::{probe_available_mem_mb, ResourceBudget};
use crate::steps::{hash_crate_lemmas, validate_axioms_for_verdict, RattleStep};
use crate::target::{TargetTriple, VerificationTier};
use crate::toolchain::ResolvedToolchain;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct BuildOptions {
    pub manifest_path: PathBuf,
    pub target: TargetTriple,
    pub allow_unproved: bool,
    pub dev_trial: bool,
    pub verbose: bool,
    pub keep_intermediates: bool,
    pub cache_dir: PathBuf,
    pub out_dir: PathBuf,
    pub json_receipt: Option<PathBuf>,
    pub checked_logic_dir: Option<PathBuf>,
    pub logic_hashes_file: Option<PathBuf>,
    pub jobs: Option<u32>,
    pub max_mem_mb: Option<u64>,
    pub dep_digests: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildReceipt {
    pub package: String,
    pub crate_name: String,
    pub target_triple: TargetTriple,
    pub verification_tier: VerificationTier,
    pub artifact_path: PathBuf,
    pub artifact_sha256: String,
    pub cas_hit: bool,
    pub proof_holes: Option<u64>,
    pub rattle_bin_sha256: String,
    pub antt_bin_sha256: Option<String>,
    pub driver_bin_sha256: String,
}

impl BuildReceipt {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("schema_version".to_string(), Json::Uint(1));
        m.insert("package".to_string(), Json::Str(self.package.clone()));
        m.insert("crate_name".to_string(), Json::Str(self.crate_name.clone()));
        m.insert(
            "target_triple".to_string(),
            Json::Str(self.target_triple.as_str().to_string()),
        );
        m.insert(
            "verification_tier".to_string(),
            Json::Str(self.verification_tier.as_str().to_string()),
        );
        m.insert(
            "artifact_path".to_string(),
            Json::Str(self.artifact_path.to_string_lossy().into_owned()),
        );
        m.insert(
            "artifact_sha256".to_string(),
            Json::Str(self.artifact_sha256.clone()),
        );
        m.insert("cas_hit".to_string(), Json::Bool(self.cas_hit));
        m.insert(
            "proof_holes".to_string(),
            match self.proof_holes {
                Some(n) => Json::Uint(n),
                None => Json::Null,
            },
        );
        m.insert(
            "rattle_bin_sha256".to_string(),
            Json::Str(self.rattle_bin_sha256.clone()),
        );
        m.insert(
            "antt_bin_sha256".to_string(),
            match &self.antt_bin_sha256 {
                Some(s) => Json::Str(s.clone()),
                None => Json::Null,
            },
        );
        m.insert(
            "driver_bin_sha256".to_string(),
            Json::Str(self.driver_bin_sha256.clone()),
        );
        Json::Obj(m)
    }
}

pub(crate) struct TraceSession {
    path: PathBuf,
    trace: OpTrace,
    super_id: String,
    super_start: Instant,
    next_child: u64,
    closed: bool,
}

impl TraceSession {
    fn from_env(crate_name: &str, action_key: &str) -> Option<Self> {
        let path = std::env::var_os("RATTLE_OP_TRACE")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)?;
        let mut trace = OpTrace::new();
        let super_id = format!("super:{crate_name}");
        trace.record(
            &super_id,
            None,
            OpKind::SuperOp,
            "crate-pipeline",
            OpPhase::Start,
            0,
            Some(action_key.to_string()),
            "",
        );
        Some(Self {
            path,
            trace,
            super_id,
            super_start: Instant::now(),
            next_child: 1,
            closed: false,
        })
    }

    pub(crate) fn begin_step(&mut self, step: &str, action_key: Option<&str>) -> (String, Instant) {
        let op_id = format!("{}:{step}:{}", self.super_id, self.next_child);
        self.next_child = self.next_child.saturating_add(1);
        let started = Instant::now();
        self.trace.record(
            &op_id,
            Some(self.super_id.clone()),
            OpKind::BuildOp,
            step,
            OpPhase::Start,
            0,
            action_key.map(str::to_string),
            "",
        );
        (op_id, started)
    }

    pub(crate) fn end_step(
        &mut self,
        op_id: &str,
        step: &str,
        started: Instant,
        phase: OpPhase,
        action_key: Option<&str>,
        detail: &str,
    ) {
        let us = started.elapsed().as_micros() as u64;
        self.trace.record(
            op_id,
            Some(self.super_id.clone()),
            OpKind::BuildOp,
            step,
            phase,
            us,
            action_key.map(str::to_string),
            detail,
        );
    }

    fn record_cache_probe(&mut self, hit: bool, action_key: &str, detail: &str) {
        let (op_id, started) = self.begin_step("cas-probe", Some(action_key));
        let phase = if hit {
            OpPhase::CacheHit
        } else {
            OpPhase::CacheMiss
        };
        let us = started.elapsed().as_micros() as u64;
        self.trace.record(
            &op_id,
            Some(self.super_id.clone()),
            OpKind::BuildOp,
            "cas-probe",
            phase,
            us,
            Some(action_key.to_string()),
            detail,
        );
        self.end_step(&op_id, "cas-probe", started, OpPhase::Ok, Some(action_key), detail);
    }

    fn finish(mut self, phase: OpPhase, action_key: &str, detail: &str) {
        if self.closed {
            return;
        }
        let us = self.super_start.elapsed().as_micros() as u64;
        self.trace.record(
            &self.super_id,
            None,
            OpKind::SuperOp,
            "crate-pipeline",
            phase,
            us,
            Some(action_key.to_string()),
            detail,
        );
        self.closed = true;
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let _ = atomic_write_bytes(&self.path, self.trace.to_jsonl().as_bytes());
    }
}

pub(crate) struct PreparedBuild {
    pub(crate) crate_root: PathBuf,
    pub(crate) host_facts: crate::target::HostFacts,
    pub(crate) tier: VerificationTier,
    pub(crate) action_key: String,
    pub(crate) out_name: String,
    pub(crate) final_artifact: PathBuf,
    pub(crate) checked_dir: Option<PathBuf>,
    pub(crate) checked_key: Option<String>,
    pub(crate) input_snap: InputSnapshot,
    pub(crate) cas: CasStore,
}

/// Execute the build/prove pipeline for a single crate manifest.
pub fn run_crate_pipeline(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
) -> Result<BuildReceipt> {
    let max_cpus = opts.jobs.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1)
    });
    let max_mem_mb = opts.max_mem_mb.unwrap_or_else(probe_available_mem_mb);
    let budget = ResourceBudget::new(max_cpus, max_mem_mb);
    run_crate_pipeline_with_budget(manifest, tc, opts, &budget)
}

/// Execute the build/prove pipeline for a single crate manifest using a caller-owned `ResourceBudget`.
pub fn run_crate_pipeline_with_budget(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    budget: &ResourceBudget,
) -> Result<BuildReceipt> {
    let prep = prepare_build(manifest, tc, opts)?;
    let mut tracer = TraceSession::from_env(&manifest.package.crate_name, &prep.action_key);

    if let Some(receipt) = try_take_checked_tar(manifest, tc, opts, &prep, tracer.as_mut())? {
        if let Some(t) = tracer.take() {
            t.finish(OpPhase::Ok, &prep.action_key, "checked-tar");
        }
        return Ok(receipt);
    }

    if let Some(receipt) = try_take_cas(manifest, tc, opts, &prep, tracer.as_mut())? {
        if let Some(t) = tracer.take() {
            t.finish(OpPhase::Ok, &prep.action_key, "cas-hit");
        }
        return Ok(receipt);
    }

    let staged_checked_logic = stage_checked_logic_if_set(manifest, opts)?;
    let exec_res = if manifest.package.kind == CrateKind::AnttOnly {
        run_antt_only(manifest, tc, &prep, staged_checked_logic.as_deref(), tracer.as_mut())
            .map(|()| (prep.tier, None))
    } else if opts.allow_unproved {
        run_unproved_build(
            manifest,
            tc,
            opts,
            budget,
            &prep,
            staged_checked_logic.as_deref(),
            tracer.as_mut(),
        )
        .map(|()| (prep.tier, None))
    } else {
        run_proved_pipeline(
            manifest,
            tc,
            opts,
            budget,
            &prep,
            staged_checked_logic.as_deref(),
            tracer.as_mut(),
        )
    };

    let (effective_tier, effective_proof_holes) = match exec_res {
        Ok(pair) => pair,
        Err(err) => {
            if let Some(t) = tracer.take() {
                let phase = match &err {
                    Error::RattleStepFailed {
                        exit_code: Some(124),
                        ..
                    } => OpPhase::Timeout,
                    _ => OpPhase::Err,
                };
                t.finish(phase, &prep.action_key, &err.to_string());
            }
            return Err(err);
        }
    };

    let receipt = finalize_and_record(
        manifest,
        tc,
        opts,
        &prep,
        effective_tier,
        effective_proof_holes,
    )?;
    if let Some(t) = tracer.take() {
        t.finish(OpPhase::Ok, &prep.action_key, "executed");
    }
    Ok(receipt)
}

fn prepare_build(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
) -> Result<PreparedBuild> {
    if manifest.package.kind == CrateKind::AnttOnly && tc.antt_bin.is_none() {
        return Err(Error::Config(
            "package.kind = antt-only requires antt binary (--antt-bin, ANTT_BIN, or PATH)"
                .to_string(),
        ));
    }
    let crate_root = opts
        .manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let host_facts = manifest.host_facts_for(opts.target);
    host_facts.validate_requirements(&manifest.proof.host_requirements)?;
    crate::stdlib::validate_stdlib_for_target(
        &manifest.package.crate_name,
        &manifest.dependencies,
        opts.target,
    )?;

    let has_plugins = manifest
        .targets
        .get(&opts.target)
        .is_some_and(|t| !t.plugins.is_empty());
    if has_plugins && manifest.proof.checked_release_mode != CheckedReleaseMode::Off {
        return Err(Error::Policy(
            "checked_release_mode take/record is unsupported for targets with plugins (would drop plugin verification_tier/proof_holes)"
                .to_string(),
        ));
    }

    let checked_dir = resolve_checked_dir(manifest.proof.checked_release_mode)?;
    if let Some(ref antt_bin) = tc.antt_bin {
        if let Some(parent) = antt_bin.parent() {
            crate::toolchain::validate_antt_stdlib_dirs(parent)?;
        }
    }
    if !opts.allow_unproved && manifest.package.kind != CrateKind::AnttOnly {
        if !manifest.build.unproved_modules.is_empty() {
            return Err(Error::Policy(format!(
                "proved DAG rejects `unproved_modules = {:?}` (pass `--allow-unproved` on `build` only)",
                manifest.build.unproved_modules
            )));
        }
        validate_axioms_for_verdict(&manifest.proof.axioms, false)?;
    }

    let tier = if opts.allow_unproved {
        VerificationTier::Unproved
    } else if opts.target.is_wasm() {
        VerificationTier::VerifiedMirOnly
    } else {
        VerificationTier::VerifiedE2e
    };

    let input_snap = capture_crate_inputs(&crate_root, opts)?;
    let action_key = compute_action_key(manifest, tc, opts, &crate_root, &host_facts, tier)?;
    fs::create_dir_all(&opts.out_dir)?;

    let out_name = output_filename(manifest, opts);
    let final_artifact = opts.out_dir.join(&out_name);
    let checked_key = match &checked_dir {
        Some(_) => Some(compute_pipeline_checked_key(tc, opts, manifest, &action_key)?),
        None => None,
    };

    Ok(PreparedBuild {
        crate_root,
        host_facts,
        tier,
        action_key,
        out_name,
        final_artifact,
        checked_dir,
        checked_key,
        input_snap,
        cas: CasStore::new(&opts.cache_dir),
    })
}

pub(crate) fn output_filename(manifest: &Manifest, opts: &BuildOptions) -> String {
    if manifest.package.kind == CrateKind::AnttOnly {
        format!("{}.logic_hashes", manifest.package.crate_name)
    } else if opts.allow_unproved {
        format!("{}.unproved", manifest.package.crate_name)
    } else if opts.target.is_wasm() {
        format!("{}.wasm", manifest.package.crate_name)
    } else {
        format!("{}.verdict", manifest.package.crate_name)
    }
}

fn capture_crate_inputs(crate_root: &Path, opts: &BuildOptions) -> Result<InputSnapshot> {
    let mut snapshot_paths = vec![
        crate_root.join("src"),
        crate_root.join("specs"),
        crate_root.join("lemmas"),
        crate_root.join("proofs"),
    ];
    if opts.manifest_path.exists() {
        snapshot_paths.push(opts.manifest_path.clone());
    }
    if let Some(ref cl) = opts.checked_logic_dir {
        if cl.exists() {
            snapshot_paths.push(cl.clone());
        }
    }
    if let Some(ref lh) = opts.logic_hashes_file {
        if lh.exists() {
            snapshot_paths.push(lh.clone());
        }
    }
    let existing: Vec<PathBuf> = snapshot_paths.into_iter().filter(|p| p.exists()).collect();
    InputSnapshot::capture(&existing)
}

fn compute_action_key(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    crate_root: &Path,
    host_facts: &crate::target::HostFacts,
    tier: VerificationTier,
) -> Result<String> {
    let src_tree = hash_dir_tree(&crate_root.join("src"))?;
    let specs_tree = hash_dir_tree(&crate_root.join("specs"))?;
    let lemmas_tree = hash_crate_lemmas(crate_root)?;
    let proofs_tree = hash_dir_tree(&crate_root.join("proofs"))?;
    let checked_logic_sha = match &opts.checked_logic_dir {
        Some(d) => hash_dir_tree(d)?,
        None => "none".to_string(),
    };
    let logic_hashes_sha = match &opts.logic_hashes_file {
        Some(f) => hash_file(f)?,
        None => "none".to_string(),
    };
    let plugin_shas: Vec<String> = match manifest.targets.get(&opts.target) {
        Some(t) => t
            .plugins
            .iter()
            .map(|p| hash_file(Path::new(&p.executable)))
            .collect::<Result<Vec<_>>>()?,
        None => Vec::new(),
    };

    let mut dep_digests = BTreeMap::new();
    for (dep_name, spec) in &manifest.dependencies {
        let spec_digest = crate::sha256::sha256_hex(format!("spec:{spec}").as_bytes());
        dep_digests.insert(dep_name.clone(), spec_digest);
    }
    for (dep_name, digest) in &opts.dep_digests {
        dep_digests.insert(dep_name.clone(), digest.clone());
    }

    let key_inputs = CasKeyInputs {
        step: if opts.allow_unproved {
            RattleStep::Build
        } else {
            RattleStep::Verdict
        },
        target_triple: opts.target,
        host_facts: host_facts.clone(),
        rattle_bin_sha256: tc.rattle_sha256.clone(),
        antt_bin_sha256: tc.antt_sha256.clone(),
        driver_bin_sha256: tc.driver_sha256.clone(),
        host_syscall_table_sha256: crate::sha256::sha256_hex(
            format!("syscalls:{}:{}", opts.target.as_str(), host_facts.supports_syscalls).as_bytes(),
        ),
        plugin_bin_sha256s: plugin_shas,
        checked_logic_tree_sha256: checked_logic_sha,
        logic_hashes_sha256: logic_hashes_sha,
        package_name: manifest.package.name.clone(),
        crate_name: manifest.package.crate_name.clone(),
        uses_core: manifest.build.uses_core,
        sliced: manifest.build.sliced,
        const_eval: manifest.build.const_eval,
        needs_type_depth: manifest.build.needs_type_depth,
        debug_assertions: manifest.build.debug_assertions,
        edition: manifest.package.edition.clone(),
        features: manifest.build.features.clone(),
        axioms: manifest.proof.axioms.clone(),
        logic_axioms: manifest.proof.logic_axioms.clone(),
        unproved_modules: manifest.build.unproved_modules.clone(),
        limits: manifest.build.limits.clone(),
        env: manifest.build.env.clone(),
        src_tree_sha256: src_tree,
        specs_tree_sha256: specs_tree,
        lemmas_tree_sha256: lemmas_tree,
        proofs_tree_sha256: proofs_tree,
        dep_digests,
        verification_tier: tier,
    };
    Ok(key_inputs.action_key())
}

fn try_take_checked_tar(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    prep: &PreparedBuild,
    tracer: Option<&mut TraceSession>,
) -> Result<Option<BuildReceipt>> {
    if manifest.proof.checked_release_mode != CheckedReleaseMode::Take {
        return Ok(None);
    }
    let (Some(ref cdir), Some(ref ckey)) = (&prep.checked_dir, &prep.checked_key) else {
        return Ok(None);
    };
    let entry = cdir.join(format!("{ckey}.tar"));
    if !entry.is_file() {
        return Err(Error::Integrity(format!(
            "build/checked has no `{}` entry at `{}`",
            prep.out_name,
            entry.display()
        )));
    }
    let extracted =
        crate::checked_tar::verify_and_extract_checked_tar(&entry, ckey, &opts.out_dir)?;
    let path = extracted
        .into_iter()
        .find(|p| p.file_name() == prep.final_artifact.file_name())
        .ok_or_else(|| {
            Error::Integrity(format!(
                "checked tar `{}` missing expected artifact `{}`",
                entry.display(),
                prep.out_name
            ))
        })?;
    if let Some(t) = tracer {
        t.record_cache_probe(true, &prep.action_key, "checked-tar");
    }
    let sha = hash_file(&path)?;
    let receipt = BuildReceipt {
        package: manifest.package.name.clone(),
        crate_name: manifest.package.crate_name.clone(),
        target_triple: opts.target,
        verification_tier: prep.tier,
        artifact_path: path,
        artifact_sha256: sha,
        cas_hit: false,
        proof_holes: None,
        rattle_bin_sha256: tc.rattle_sha256.clone(),
        antt_bin_sha256: tc.antt_sha256.clone(),
        driver_bin_sha256: tc.driver_sha256.clone(),
    };
    write_receipt_if_requested(&receipt, opts.json_receipt.as_deref())?;
    Ok(Some(receipt))
}

fn try_take_cas(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    prep: &PreparedBuild,
    tracer: Option<&mut TraceSession>,
) -> Result<Option<BuildReceipt>> {
    if opts.dev_trial {
        return Ok(None);
    }
    let Some(restored) = prep.cas.take_with_meta(&prep.action_key, &opts.out_dir)? else {
        if let Some(t) = tracer {
            t.record_cache_probe(false, &prep.action_key, "cas-miss");
        }
        return Ok(None);
    };
    let path = restored
        .paths
        .into_iter()
        .find(|p| p.file_name() == prep.final_artifact.file_name())
        .ok_or_else(|| {
            Error::Integrity(format!(
                "CAS entry `{}` missing expected artifact `{}`",
                prep.action_key, prep.out_name
            ))
        })?;
    if let Some(t) = tracer {
        t.record_cache_probe(true, &prep.action_key, "cas-hit");
    }
    maybe_record_checked_tar(manifest, opts, prep)?;
    let sha = hash_file(&path)?;
    let receipt = BuildReceipt {
        package: manifest.package.name.clone(),
        crate_name: manifest.package.crate_name.clone(),
        target_triple: opts.target,
        verification_tier: restored.meta.verification_tier.unwrap_or(prep.tier),
        artifact_path: path,
        artifact_sha256: sha,
        cas_hit: true,
        proof_holes: restored.meta.proof_holes,
        rattle_bin_sha256: tc.rattle_sha256.clone(),
        antt_bin_sha256: tc.antt_sha256.clone(),
        driver_bin_sha256: tc.driver_sha256.clone(),
    };
    write_receipt_if_requested(&receipt, opts.json_receipt.as_deref())?;
    Ok(Some(receipt))
}

fn maybe_record_checked_tar(
    manifest: &Manifest,
    opts: &BuildOptions,
    prep: &PreparedBuild,
) -> Result<()> {
    if opts.dev_trial || manifest.proof.checked_release_mode != CheckedReleaseMode::Record {
        return Ok(());
    }
    if let (Some(ref cdir), Some(ref ckey)) = (&prep.checked_dir, &prep.checked_key) {
        let entry = cdir.join(format!("{ckey}.tar"));
        crate::checked_tar::write_checked_tar(
            &entry,
            &opts.out_dir,
            std::slice::from_ref(&prep.out_name),
            ckey,
        )?;
    }
    Ok(())
}

pub(crate) fn stage_checked_logic_if_set(manifest: &Manifest, opts: &BuildOptions) -> Result<Option<PathBuf>> {
    let Some(ref cl) = opts.checked_logic_dir else {
        return Ok(None);
    };
    let staged = opts
        .out_dir
        .join(format!("{}.checked_logic", manifest.package.crate_name));
    crate::logic::stage_checked_logic(cl, &staged)?;
    Ok(Some(staged))
}

pub(crate) fn finalize_and_record(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    prep: &PreparedBuild,
    effective_tier: VerificationTier,
    effective_proof_holes: Option<u64>,
) -> Result<BuildReceipt> {
    prep.input_snap.check_unedited()?;
    let sha = hash_file(&prep.final_artifact)?;

    if !opts.dev_trial {
        let is_exec = !opts.target.is_wasm() && manifest.package.kind != CrateKind::AnttOnly;
        prep.cas.keep_with_meta(
            &prep.action_key,
            &[(prep.out_name.clone(), prep.final_artifact.clone(), is_exec)],
            Some(&CasActionMeta {
                verification_tier: Some(effective_tier),
                proof_holes: effective_proof_holes,
            }),
        )?;
    }

    maybe_record_checked_tar(manifest, opts, prep)?;

    let receipt = BuildReceipt {
        package: manifest.package.name.clone(),
        crate_name: manifest.package.crate_name.clone(),
        target_triple: opts.target,
        verification_tier: effective_tier,
        artifact_path: prep.final_artifact.clone(),
        artifact_sha256: sha,
        cas_hit: false,
        proof_holes: effective_proof_holes,
        rattle_bin_sha256: tc.rattle_sha256.clone(),
        antt_bin_sha256: tc.antt_sha256.clone(),
        driver_bin_sha256: tc.driver_sha256.clone(),
    };
    write_receipt_if_requested(&receipt, opts.json_receipt.as_deref())?;
    Ok(receipt)
}

fn write_receipt_if_requested(receipt: &BuildReceipt, path: Option<&Path>) -> Result<()> {
    if let Some(p) = path {
        atomic_write_bytes(p, receipt.to_json().to_json_string().as_bytes())?;
    }
    Ok(())
}

fn resolve_checked_dir(mode: CheckedReleaseMode) -> Result<Option<PathBuf>> {
    if mode == CheckedReleaseMode::Off {
        return Ok(None);
    }
    match std::env::var_os("RATTLE_CHECKED_DIR") {
        Some(v) if !v.is_empty() => Ok(Some(PathBuf::from(v))),
        _ => Err(Error::Config(
            "checked_release_mode take/record requires RATTLE_CHECKED_DIR to be set".to_string(),
        )),
    }
}

fn compute_pipeline_checked_key(
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    manifest: &Manifest,
    action_key: &str,
) -> Result<String> {
    let bin_dir = opts.out_dir.to_string_lossy();
    let target_s = opts.target.as_str();
    let crate_s = manifest.package.crate_name.as_str();
    let args = [crate_s, target_s, action_key];
    let inputs: [(&str, &str); 0] = [];
    crate::checked_tar::compute_checked_key(&tc.rattle_sha256, &bin_dir, "", &args, &inputs)
}
