//! Per-crate proved build/prove pipeline with strict `<output>.cache/` wipe,
//! `--allow-unproved` gating, isolated `dev --trial` mode, `ResourceBudget`
//! admission control, TOCTOU-free input snapshots, and JSON build receipt.

use crate::cas::{CasActionMeta, CasKeyInputs, CasStore};
use crate::error::{Error, Result};
use crate::fs_safe::{atomic_write_bytes, hash_dir_tree, hash_file, InputSnapshot};
use crate::json_codec::Json;
use crate::manifest::{CheckedReleaseMode, CrateKind, Manifest};
use crate::plugin::run_target_plugin;
use crate::scheduler::{
    attach_linux_process_guardrails, clamp_reservation_to_jobs, compute_step_reservation,
    maybe_apply_glibc_tunables, probe_available_mem_mb, ResourceBudget,
};
use crate::steps::{
    collect_impls_proof_files, emit_axiom_flags, emit_crate_condition_flags, emit_limit_flags,
    emit_logic_flag, emit_processor_flag, emit_unproved_module_flags, hash_crate_lemmas,
    maybe_untracked_flag, select_verdict_linked_input, validate_axioms_for_verdict,
    validate_sidecar_extension, validate_transitive_contracts_before_typing, wipe_sidecar_cache,
    RattleStep,
};
use crate::target::{TargetTriple, VerificationTier};
use crate::toolchain::ResolvedToolchain;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_STDERR_CAPTURE_BYTES: usize = 1024 * 1024;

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
        .unwrap_or_else(|| Path::new("."));
    let host_facts = manifest.host_facts_for(opts.target);
    host_facts.validate_requirements(&manifest.proof.host_requirements)?;
    crate::stdlib::validate_stdlib_for_target(
        &manifest.package.crate_name,
        &manifest.dependencies,
        opts.target,
    )?;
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

    let cas = CasStore::new(&opts.cache_dir);
    let tier = if opts.allow_unproved {
        VerificationTier::Unproved
    } else if opts.target.is_wasm() {
        VerificationTier::VerifiedMirOnly
    } else {
        VerificationTier::VerifiedE2e
    };

    // Capture the input snapshot BEFORE hashing so any edit between hashing and step
    // completion is caught by `input_snap.check_unedited()` (no TOCTOU CAS poisoning).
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
    let existing_inputs: Vec<PathBuf> = snapshot_paths.into_iter().filter(|p| p.exists()).collect();
    let input_snap = InputSnapshot::capture(&existing_inputs)?;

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
    let action_key = key_inputs.action_key();
    fs::create_dir_all(&opts.out_dir)?;

    let out_name = if manifest.package.kind == CrateKind::AnttOnly {
        format!("{}.logic_hashes", manifest.package.crate_name)
    } else if opts.allow_unproved {
        format!("{}.unproved", manifest.package.crate_name)
    } else if opts.target.is_wasm() {
        format!("{}.wasm", manifest.package.crate_name)
    } else {
        format!("{}.verdict", manifest.package.crate_name)
    };
    let final_artifact = opts.out_dir.join(&out_name);
    let checked_key = match &checked_dir {
        Some(_) => Some(compute_pipeline_checked_key(tc, opts, manifest, &action_key)?),
        None => None,
    };
    if manifest.proof.checked_release_mode == CheckedReleaseMode::Take {
        if let (Some(ref cdir), Some(ref ckey)) = (&checked_dir, &checked_key) {
            let entry = cdir.join(format!("{ckey}.tar"));
            if !entry.is_file() {
                return Err(Error::Integrity(format!(
                    "build/checked has no `{out_name}` entry at `{}`",
                    entry.display()
                )));
            }
            let extracted =
                crate::checked_tar::verify_and_extract_checked_tar(&entry, ckey, &opts.out_dir)?;
            let path = extracted
                .into_iter()
                .find(|p| p.file_name() == final_artifact.file_name())
                .ok_or_else(|| {
                    Error::Integrity(format!(
                        "checked tar `{}` missing expected artifact `{out_name}`",
                        entry.display()
                    ))
                })?;
            let sha = hash_file(&path)?;
            let receipt = BuildReceipt {
                package: manifest.package.name.clone(),
                crate_name: manifest.package.crate_name.clone(),
                target_triple: opts.target,
                verification_tier: tier,
                artifact_path: path,
                artifact_sha256: sha,
                cas_hit: false,
                proof_holes: None,
                rattle_bin_sha256: tc.rattle_sha256.clone(),
                antt_bin_sha256: tc.antt_sha256.clone(),
                driver_bin_sha256: tc.driver_sha256.clone(),
            };
            write_receipt_if_requested(&receipt, opts.json_receipt.as_deref())?;
            return Ok(receipt);
        }
    }

    // Check CAS first (never in `dev --trial` mode).
    if !opts.dev_trial {
        if let Some(restored) = cas.take_with_meta(&action_key, &opts.out_dir)? {
            let path = restored
                .paths
                .into_iter()
                .find(|p| p.file_name() == final_artifact.file_name())
                .ok_or_else(|| {
                    Error::Integrity(format!(
                        "CAS entry `{action_key}` missing expected artifact `{out_name}`"
                    ))
                })?;
            let sha = hash_file(&path)?;
            let receipt = BuildReceipt {
                package: manifest.package.name.clone(),
                crate_name: manifest.package.crate_name.clone(),
                target_triple: opts.target,
                verification_tier: restored.meta.verification_tier.unwrap_or(tier),
                artifact_path: path,
                artifact_sha256: sha,
                cas_hit: true,
                proof_holes: restored.meta.proof_holes,
                rattle_bin_sha256: tc.rattle_sha256.clone(),
                antt_bin_sha256: tc.antt_sha256.clone(),
                driver_bin_sha256: tc.driver_sha256.clone(),
            };
            write_receipt_if_requested(&receipt, opts.json_receipt.as_deref())?;
            return Ok(receipt);
        }
    }

    let mut effective_tier = tier;
    let mut effective_proof_holes: Option<u64> = None;
    let staged_checked_logic = if let Some(ref cl) = opts.checked_logic_dir {
        let staged = opts
            .out_dir
            .join(format!("{}.checked_logic", manifest.package.crate_name));
        crate::logic::stage_checked_logic(cl, &staged)?;
        Some(staged)
    } else {
        None
    };

    if manifest.package.kind == CrateKind::AnttOnly {
        let antt_bin = tc.antt_bin.as_ref().ok_or_else(|| {
            Error::Config("`antt-only` crate requires `antt` binary".to_string())
        })?;
        let logic_line = crate::logic::hash_library_dir(
            &manifest.package.crate_name,
            &crate_root.join("src"),
        )?;
        let mut cmd = Command::new(antt_bin);
        if let Some(ref staged) = staged_checked_logic {
            cmd.arg("--checked-logic").arg(staged);
        }
        attach_linux_process_guardrails(&mut cmd, parse_optional_u64_env("RATTLE_BUILD_RLIMIT_AS_BYTES"));
        let out = cmd.output()?;
        if !out.status.success() {
            return Err(Error::RattleStepFailed {
                step: "antt".to_string(),
                exit_code: out.status.code(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        atomic_write_bytes(&final_artifact, format!("{logic_line}\n").as_bytes())?;
    } else if opts.allow_unproved {
        let mut args = vec![
            "build".to_string(),
            "--unproved".to_string(),
            "--crate-name".to_string(),
            manifest.package.crate_name.clone(),
            "--output".to_string(),
            final_artifact.to_string_lossy().into_owned(),
        ];
        args.extend(emit_crate_condition_flags(
            &manifest.package.crate_name,
            manifest.package.edition.as_deref(),
            &manifest.build,
        ));
        args.extend(emit_unproved_module_flags(&manifest.build.unproved_modules));
        args.extend(emit_limit_flags(RattleStep::Build, &manifest.build));
        invoke_rattle(
            tc,
            RattleStep::Build,
            &args,
            manifest,
            opts,
            &budget,
            false,
            staged_checked_logic.as_deref(),
        )?;
    } else {
        // Proved pipeline: interface -> bodies -> contracts -> theorem -> [typing] -> verdict
        let rti = opts
            .out_dir
            .join(format!("{}.rti", manifest.package.crate_name));
        let rtc = opts
            .out_dir
            .join(format!("{}.rtc", manifest.package.crate_name));
        validate_sidecar_extension(RattleStep::Interface, &rtc)?;
        let rtb = opts
            .out_dir
            .join(format!("{}.rtb", manifest.package.crate_name));
        let rtg = opts
            .out_dir
            .join(format!("{}.rtg", manifest.package.crate_name));
        validate_sidecar_extension(RattleStep::Bodies, &rtg)?;
        let contracts = opts
            .out_dir
            .join(format!("{}.contracts", manifest.package.crate_name));
        let theorem = opts
            .out_dir
            .join(format!("{}.theorem", manifest.package.crate_name));
        let typed = opts
            .out_dir
            .join(format!("{}.typed", manifest.package.crate_name));

        let mut iface_args = vec![
            "interface".to_string(),
            "--crate-name".to_string(),
            manifest.package.crate_name.clone(),
            "--output".to_string(),
            rti.to_string_lossy().into_owned(),
            "--codegen-output".to_string(),
            rtc.to_string_lossy().into_owned(),
        ];
        iface_args.extend(emit_crate_condition_flags(
            &manifest.package.crate_name,
            manifest.package.edition.as_deref(),
            &manifest.build,
        ));
        iface_args.extend(emit_limit_flags(RattleStep::Interface, &manifest.build));
        invoke_rattle(
            tc,
            RattleStep::Interface,
            &iface_args,
            manifest,
            opts,
            &budget,
            false,
            staged_checked_logic.as_deref(),
        )?;

        let mut bodies_args = vec![
            "bodies".to_string(),
            "--crate-name".to_string(),
            manifest.package.crate_name.clone(),
            "--output".to_string(),
            rtb.to_string_lossy().into_owned(),
            "--export-output".to_string(),
            rtg.to_string_lossy().into_owned(),
        ];
        bodies_args.extend(emit_crate_condition_flags(
            &manifest.package.crate_name,
            manifest.package.edition.as_deref(),
            &manifest.build,
        ));
        bodies_args.extend(emit_limit_flags(RattleStep::Bodies, &manifest.build));
        invoke_rattle(
            tc,
            RattleStep::Bodies,
            &bodies_args,
            manifest,
            opts,
            &budget,
            false,
            staged_checked_logic.as_deref(),
        )?;

        // Always wipe `<output>.cache/` before proved steps (unless isolated `dev --trial`).
        let mut c_args = vec![
            "contracts".to_string(),
            "--crate-name".to_string(),
            manifest.package.crate_name.clone(),
            "--output".to_string(),
            contracts.to_string_lossy().into_owned(),
        ];
        c_args.extend(emit_crate_condition_flags(
            &manifest.package.crate_name,
            manifest.package.edition.as_deref(),
            &manifest.build,
        ));
        for (pkg_rel, full_path) in collect_impls_proof_files(crate_root)? {
            c_args.push("--antt".to_string());
            c_args.push(format!("../{pkg_rel}={}", full_path.display()));
        }
        if let Some(ref staged) = staged_checked_logic {
            c_args.extend(emit_logic_flag("checked", staged));
        }
        if let Some(u) = maybe_untracked_flag(RattleStep::Contracts, !opts.dev_trial) {
            c_args.push(u.to_string());
        }
        c_args.extend(emit_limit_flags(RattleStep::Contracts, &manifest.build));
        invoke_rattle_proved_step(
            tc,
            RattleStep::Contracts,
            &c_args,
            &contracts,
            manifest,
            opts,
            &budget,
            staged_checked_logic.as_deref(),
        )?;

        let mut t_args = vec![
            "theorem".to_string(),
            "--crate-name".to_string(),
            manifest.package.crate_name.clone(),
            "--contracts".to_string(),
            contracts.to_string_lossy().into_owned(),
            "--output".to_string(),
            theorem.to_string_lossy().into_owned(),
        ];
        t_args.extend(emit_crate_condition_flags(
            &manifest.package.crate_name,
            manifest.package.edition.as_deref(),
            &manifest.build,
        ));
        t_args.extend(emit_processor_flag(&manifest.build));
        if let Some(ref staged) = staged_checked_logic {
            t_args.extend(emit_logic_flag("checked", staged));
        }
        if opts.dev_trial {
            t_args.push("--trial".to_string());
        }
        if let Some(u) = maybe_untracked_flag(RattleStep::Theorem, !opts.dev_trial) {
            t_args.push(u.to_string());
        }
        t_args.extend(emit_limit_flags(RattleStep::Theorem, &manifest.build));
        invoke_rattle_proved_step(
            tc,
            RattleStep::Theorem,
            &t_args,
            &theorem,
            manifest,
            opts,
            &budget,
            staged_checked_logic.as_deref(),
        )?;

        if manifest.package.kind == CrateKind::Lib {
            validate_transitive_contracts_before_typing(
                std::slice::from_ref(&manifest.package.crate_name),
                &[(manifest.package.crate_name.clone(), contracts.clone())],
            )?;
            let mut ty_args = vec![
                "typing".to_string(),
                "--contracts".to_string(),
                contracts.to_string_lossy().into_owned(),
                "--theorem".to_string(),
                theorem.to_string_lossy().into_owned(),
                "--output".to_string(),
                typed.to_string_lossy().into_owned(),
            ];
            ty_args.extend(emit_crate_condition_flags(
                &manifest.package.crate_name,
                manifest.package.edition.as_deref(),
                &manifest.build,
            ));
            if let Some(ref staged) = staged_checked_logic {
                ty_args.extend(emit_logic_flag("checked", staged));
            }
            if manifest.build.sliced {
                ty_args.push("--sliced".to_string());
            }
            ty_args.extend(emit_limit_flags(RattleStep::Typing, &manifest.build));
            invoke_rattle_proved_step(
                tc,
                RattleStep::Typing,
                &ty_args,
                &typed,
                manifest,
                opts,
                &budget,
                staged_checked_logic.as_deref(),
            )?;
        }

        // Only `Lib` crates run `typing` (producing `.typed`); `Bin` crates and `sliced` libs
        // link directly against `<crate>.theorem`.
        let use_untyped_theorem =
            manifest.package.kind != CrateKind::Lib || manifest.build.sliced;
        let linked = select_verdict_linked_input(use_untyped_theorem, &theorem, &typed);
        if opts.target.is_wasm() {
            let mir_out = opts
                .out_dir
                .join(format!("{}.verdict.mir", manifest.package.crate_name));
            let mut v_args = vec![
                "verdict".to_string(),
                "--mir".to_string(),
                "--linked".to_string(),
                linked.to_string_lossy().into_owned(),
                "--output".to_string(),
                mir_out.to_string_lossy().into_owned(),
            ];
            v_args.extend(emit_crate_condition_flags(
                &manifest.package.crate_name,
                manifest.package.edition.as_deref(),
                &manifest.build,
            ));
            v_args.extend(emit_processor_flag(&manifest.build));
            if let Some(ref staged) = staged_checked_logic {
                v_args.extend(emit_logic_flag("checked", staged));
            }
            v_args.extend(emit_axiom_flags(&manifest.proof.axioms));
            v_args.extend(emit_limit_flags(RattleStep::Verdict, &manifest.build));
            invoke_rattle_proved_step(
                tc,
                RattleStep::Verdict,
                &v_args,
                &mir_out,
                manifest,
                opts,
                &budget,
                staged_checked_logic.as_deref(),
            )?;

            let plugins = manifest
                .targets
                .get(&opts.target)
                .map(|t| t.plugins.as_slice())
                .unwrap_or(&[]);
            if plugins.is_empty() {
                return Err(Error::Config(format!(
                    "target `{}` requires a `[[target.\"{}\".plugin]]` adapter",
                    opts.target.as_str(),
                    opts.target.as_str()
                )));
            }
            let mut stage_input = mir_out.clone();
            let mut folded_tier: Option<VerificationTier> = None;
            let mut total_holes: Option<u64> = None;
            for (idx, plugin) in plugins.iter().enumerate() {
                let is_last = idx + 1 == plugins.len();
                let stage_out = if is_last {
                    final_artifact.clone()
                } else {
                    opts.out_dir
                        .join(format!("{}.plugin_stage_{idx}.wasm", manifest.package.crate_name))
                };
                let preceipt = run_target_plugin(
                    plugin,
                    opts.target,
                    &host_facts,
                    &stage_input,
                    &stage_out,
                    &opts.out_dir,
                    false,
                    opts.verbose,
                )?;
                folded_tier = Some(match folded_tier {
                    None => preceipt.verification_tier,
                    Some(prev) => VerificationTier::weakest(prev, preceipt.verification_tier),
                });
                if let Some(h) = preceipt.proof_holes {
                    total_holes = Some(total_holes.unwrap_or(0).saturating_add(h));
                }
                stage_input = stage_out;
            }
            if let Some(ft) = folded_tier {
                effective_tier = ft;
            }
            effective_proof_holes = total_holes;
        } else {
            let mut v_args = vec![
                "verdict".to_string(),
                "--linked".to_string(),
                linked.to_string_lossy().into_owned(),
                "--output".to_string(),
                final_artifact.to_string_lossy().into_owned(),
            ];
            v_args.extend(emit_crate_condition_flags(
                &manifest.package.crate_name,
                manifest.package.edition.as_deref(),
                &manifest.build,
            ));
            v_args.extend(emit_processor_flag(&manifest.build));
            if let Some(ref staged) = staged_checked_logic {
                v_args.extend(emit_logic_flag("checked", staged));
            }
            v_args.extend(emit_axiom_flags(&manifest.proof.axioms));
            v_args.extend(emit_limit_flags(RattleStep::Verdict, &manifest.build));
            invoke_rattle_proved_step(
                tc,
                RattleStep::Verdict,
                &v_args,
                &final_artifact,
                manifest,
                opts,
                &budget,
                staged_checked_logic.as_deref(),
            )?;
        }
    }

    input_snap.check_unedited()?;
    let sha = hash_file(&final_artifact)?;

    // Never promote `dev --trial` outputs into the authoritative CAS.
    if !opts.dev_trial {
        let is_exec = !opts.target.is_wasm() && manifest.package.kind != CrateKind::AnttOnly;
        cas.keep_with_meta(
            &action_key,
            &[(out_name.clone(), final_artifact.clone(), is_exec)],
            Some(&CasActionMeta {
                verification_tier: Some(effective_tier),
                proof_holes: effective_proof_holes,
            }),
        )?;
    }

    if manifest.proof.checked_release_mode == CheckedReleaseMode::Record {
        if let (Some(ref cdir), Some(ref ckey)) = (&checked_dir, &checked_key) {
            let entry = cdir.join(format!("{ckey}.tar"));
            crate::checked_tar::write_checked_tar(
                &entry,
                &opts.out_dir,
                std::slice::from_ref(&out_name),
                ckey,
            )?;
        }
    }
    let receipt = BuildReceipt {
        package: manifest.package.name.clone(),
        crate_name: manifest.package.crate_name.clone(),
        target_triple: opts.target,
        verification_tier: effective_tier,
        artifact_path: final_artifact,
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

fn invoke_rattle_proved_step(
    tc: &ResolvedToolchain,
    step: RattleStep,
    args: &[String],
    output_path: &Path,
    manifest: &Manifest,
    opts: &BuildOptions,
    budget: &ResourceBudget,
    staged_checked_logic: Option<&Path>,
) -> Result<()> {
    // Always wipe `<output>.cache/` before proved runs (even if `--keep-intermediates` was passed
    // on a previous run; `--keep-intermediates` only skips post-run cleanup).
    if !opts.dev_trial {
        let _ = wipe_sidecar_cache(output_path)?;
    }
    let res = invoke_rattle(
        tc,
        step,
        args,
        manifest,
        opts,
        budget,
        true,
        staged_checked_logic,
    );
    if !opts.dev_trial && !opts.keep_intermediates {
        let _ = wipe_sidecar_cache(output_path)?;
    }
    res
}

fn parse_optional_u64_env(name: &str) -> Option<u64> {
    std::env::var(name).ok().and_then(|v| v.trim().parse::<u64>().ok())
}

fn invoke_rattle(
    tc: &ResolvedToolchain,
    step: RattleStep,
    args: &[String],
    manifest: &Manifest,
    opts: &BuildOptions,
    budget: &ResourceBudget,
    apply_glibc_tunables: bool,
    staged_checked_logic: Option<&Path>,
) -> Result<()> {
    let mut cmd = Command::new(&tc.rattle_bin);
    cmd.args(args);
    let _permit = if step.is_proving_step() {
        let res = clamp_reservation_to_jobs(
            compute_step_reservation(
                step,
                manifest.package.kind == CrateKind::Lib,
                manifest.build.large,
                manifest.build.is_compiler_crate,
                false,
                manifest.build.proof_megabytes,
                manifest.build.threads,
            ),
            opts.jobs,
        );
        cmd.arg("--threads").arg(res.cli_threads.to_string());
        Some(budget.acquire(res))
    } else {
        None
    };
    if let Some(staged) = staged_checked_logic {
        cmd.arg("--checked-logic").arg(staged);
    } else if let Some(ref cl) = opts.checked_logic_dir {
        cmd.arg("--checked-logic").arg(cl);
    }
    if let Some(ref lh) = opts.logic_hashes_file {
        cmd.arg("--logic-hashes").arg(lh);
    }
    // Apply glibc defaults first so `manifest.build.env` can override `GLIBC_TUNABLES`.
    if apply_glibc_tunables && !manifest.build.env.contains_key("GLIBC_TUNABLES") {
        maybe_apply_glibc_tunables(&mut cmd);
    }
    for (k, v) in &manifest.build.env {
        cmd.env(k, v);
    }
    let rlimit_as_bytes = parse_optional_u64_env("RATTLE_BUILD_RLIMIT_AS_BYTES");
    let timeout = parse_optional_u64_env("RATTLE_BUILD_STEP_TIMEOUT_SECS")
        .filter(|&s| s > 0)
        .map(Duration::from_secs);
    // Always attach `PR_SET_PDEATHSIG=SIGKILL` on Linux so no child outlives `rattle-build`.
    // `RLIMIT_AS` stays opt-in (`RATTLE_BUILD_RLIMIT_AS_BYTES`) because virtual address space >> RSS.
    attach_linux_process_guardrails(&mut cmd, rlimit_as_bytes);
    if opts.verbose {
        eprintln!("[rattle-build] exec: {cmd:?}");
    }
    let (status, stderr) = run_command_with_optional_timeout(&mut cmd, timeout)?;
    if !status.success() {
        return Err(Error::RattleStepFailed {
            step: step.as_str().to_string(),
            exit_code: status.code(),
            stderr,
        });
    }
    Ok(())
}

fn run_command_with_optional_timeout(
    cmd: &mut Command,
    timeout: Option<Duration>,
) -> Result<(std::process::ExitStatus, String)> {
    let Some(limit) = timeout else {
        let out = cmd.output()?;
        return Ok((
            out.status,
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        extern "C" {
            fn setpgid(pid: i32, pgid: i32) -> i32;
        }
        // SAFETY: `setpgid(0, 0)` is async-signal-safe and isolates the child into its own
        // process group so timeouts terminate grandchildren cleanly.
        unsafe {
            cmd.pre_exec(|| {
                if setpgid(0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    let mut child = cmd.spawn()?;
    let stderr_handle = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut captured = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                match err.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        if captured.len() < MAX_STDERR_CAPTURE_BYTES {
                            let take = (MAX_STDERR_CAPTURE_BYTES - captured.len()).min(n);
                            captured.extend_from_slice(&chunk[..take]);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            String::from_utf8_lossy(&captured).into_owned()
        })
    });

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let buf = stderr_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default();
            return Ok((status, buf));
        }
        if start.elapsed() >= limit {
            #[cfg(unix)]
            {
                extern "C" {
                    fn killpg(pgrp: i32, sig: i32) -> i32;
                }
                let pgid = child.id() as i32;
                if pgid > 0 {
                    // SAFETY: `pgid` was placed in its own process group by `setpgid(0, 0)`.
                    unsafe {
                        let _ = killpg(pgid, 9);
                    }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = stderr_handle {
                let _ = h.join();
            }
            return Err(Error::RattleStepFailed {
                step: "timeout".to_string(),
                exit_code: Some(124),
                stderr: format!("step exceeded timeout of {}s", limit.as_secs()),
            });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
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
