//! Step execution and compiler/verdict invocation helpers for `crate::pipeline`.

use crate::error::{Error, Result};
use crate::fs_safe::atomic_write_bytes;
use crate::manifest::{CrateKind, Manifest};
use crate::op_debug::OpPhase;
use crate::pipeline::{BuildOptions, PreparedBuild, TraceSession};
use crate::plugin::run_target_plugin;
use crate::proc_exec::{run_command, ProcOutcome};
use crate::scheduler::{
    attach_linux_process_guardrails, clamp_reservation_to_jobs, compute_step_reservation,
    maybe_apply_glibc_tunables, ResourceBudget,
};
use crate::steps::{
    collect_impls_proof_files, emit_axiom_flags, emit_crate_condition_flags, emit_limit_flags,
    emit_logic_flag, emit_processor_flag, emit_unproved_module_flags, maybe_untracked_flag,
    select_verdict_linked_input, validate_sidecar_extension,
    validate_transitive_contracts_before_typing, wipe_sidecar_cache, RattleStep,
};
use crate::target::VerificationTier;
use crate::toolchain::ResolvedToolchain;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub(crate) fn run_antt_only(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    prep: &PreparedBuild,
    staged_checked_logic: Option<&Path>,
    mut tracer: Option<&mut TraceSession>,
) -> Result<()> {
    let antt_bin = tc
        .antt_bin
        .as_ref()
        .ok_or_else(|| Error::Config("`antt-only` crate requires `antt` binary".to_string()))?;
    let logic_line = crate::logic::hash_library_dir(
        &manifest.package.crate_name,
        &prep.crate_root.join("src"),
    )?;
    let mut cmd = Command::new(antt_bin);
    if let Some(staged) = staged_checked_logic {
        cmd.arg("--checked-logic").arg(staged);
    }
    let rlimit = parse_optional_u64_env("RATTLE_BUILD_RLIMIT_AS_BYTES")?;
    attach_linux_process_guardrails(&mut cmd, rlimit);
    let span = tracer
        .as_deref_mut()
        .map(|t| t.begin_step("antt", Some(&prep.action_key)));
    let outcome = run_command(&mut cmd, None, Duration::from_millis(10))?;
    if !outcome.is_success() {
        if let (Some(t), Some((id, st))) = (tracer, span) {
            t.end_step(&id, "antt", st, OpPhase::Err, Some(&prep.action_key), "failed");
        }
        return Err(Error::RattleStepFailed {
            step: "antt".to_string(),
            exit_code: outcome.exit_code(),
            stderr: outcome.stderr().to_string(),
        });
    }
    if let (Some(t), Some((id, st))) = (tracer, span) {
        t.end_step(&id, "antt", st, OpPhase::Ok, Some(&prep.action_key), "");
    }
    atomic_write_bytes(&prep.final_artifact, format!("{logic_line}\n").as_bytes())?;
    Ok(())
}

pub(crate) fn run_unproved_build(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    budget: &ResourceBudget,
    prep: &PreparedBuild,
    staged_checked_logic: Option<&Path>,
    tracer: Option<&mut TraceSession>,
) -> Result<()> {
    let mut args = vec![
        "build".to_string(),
        "--unproved".to_string(),
        "--crate-name".to_string(),
        manifest.package.crate_name.clone(),
        "--output".to_string(),
        prep.final_artifact.to_string_lossy().into_owned(),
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
        budget,
        false,
        staged_checked_logic,
        tracer,
        Some(&prep.action_key),
    )
}

pub(crate) fn run_proved_pipeline(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    budget: &ResourceBudget,
    prep: &PreparedBuild,
    staged_checked_logic: Option<&Path>,
    mut tracer: Option<&mut TraceSession>,
) -> Result<(VerificationTier, Option<u64>)> {
    let name = &manifest.package.crate_name;
    let rti = opts.out_dir.join(format!("{name}.rti"));
    let rtc = opts.out_dir.join(format!("{name}.rtc"));
    validate_sidecar_extension(RattleStep::Interface, &rtc)?;
    let rtb = opts.out_dir.join(format!("{name}.rtb"));
    let rtg = opts.out_dir.join(format!("{name}.rtg"));
    validate_sidecar_extension(RattleStep::Bodies, &rtg)?;
    let contracts = opts.out_dir.join(format!("{name}.contracts"));
    let theorem = opts.out_dir.join(format!("{name}.theorem"));
    let typed = opts.out_dir.join(format!("{name}.typed"));

    let mut iface_args = vec![
        "interface".to_string(),
        "--crate-name".to_string(),
        name.clone(),
        "--output".to_string(),
        rti.to_string_lossy().into_owned(),
        "--codegen-output".to_string(),
        rtc.to_string_lossy().into_owned(),
    ];
    iface_args.extend(emit_crate_condition_flags(
        name,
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
        budget,
        false,
        staged_checked_logic,
        tracer.as_deref_mut(),
        Some(&prep.action_key),
    )?;

    let mut bodies_args = vec![
        "bodies".to_string(),
        "--crate-name".to_string(),
        name.clone(),
        "--output".to_string(),
        rtb.to_string_lossy().into_owned(),
        "--export-output".to_string(),
        rtg.to_string_lossy().into_owned(),
    ];
    bodies_args.extend(emit_crate_condition_flags(
        name,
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
        budget,
        false,
        staged_checked_logic,
        tracer.as_deref_mut(),
        Some(&prep.action_key),
    )?;

    let mut c_args = vec![
        "contracts".to_string(),
        "--crate-name".to_string(),
        name.clone(),
        "--output".to_string(),
        contracts.to_string_lossy().into_owned(),
    ];
    c_args.extend(emit_crate_condition_flags(
        name,
        manifest.package.edition.as_deref(),
        &manifest.build,
    ));
    for (pkg_rel, full_path) in collect_impls_proof_files(&prep.crate_root)? {
        c_args.push("--antt".to_string());
        c_args.push(format!("../{pkg_rel}={}", full_path.display()));
    }
    if let Some(staged) = staged_checked_logic {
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
        budget,
        staged_checked_logic,
        tracer.as_deref_mut(),
        Some(&prep.action_key),
    )?;

    let mut t_args = vec![
        "theorem".to_string(),
        "--crate-name".to_string(),
        name.clone(),
        "--contracts".to_string(),
        contracts.to_string_lossy().into_owned(),
        "--output".to_string(),
        theorem.to_string_lossy().into_owned(),
    ];
    t_args.extend(emit_crate_condition_flags(
        name,
        manifest.package.edition.as_deref(),
        &manifest.build,
    ));
    t_args.extend(emit_processor_flag(&manifest.build));
    if let Some(staged) = staged_checked_logic {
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
        budget,
        staged_checked_logic,
        tracer.as_deref_mut(),
        Some(&prep.action_key),
    )?;

    if manifest.package.kind == CrateKind::Lib {
        validate_transitive_contracts_before_typing(
            std::slice::from_ref(name),
            &[(name.clone(), contracts.clone())],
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
            name,
            manifest.package.edition.as_deref(),
            &manifest.build,
        ));
        if let Some(staged) = staged_checked_logic {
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
            budget,
            staged_checked_logic,
            tracer.as_deref_mut(),
            Some(&prep.action_key),
        )?;
    }

    let use_untyped_theorem = manifest.package.kind != CrateKind::Lib || manifest.build.sliced;
    let linked = select_verdict_linked_input(use_untyped_theorem, &theorem, &typed);
    if opts.target.is_wasm() {
        run_wasm_verdict_and_plugins(
            manifest,
            tc,
            opts,
            budget,
            prep,
            linked,
            staged_checked_logic,
            tracer,
        )
    } else {
        run_native_verdict(
            manifest,
            tc,
            opts,
            budget,
            prep,
            linked,
            staged_checked_logic,
            tracer,
        )
        .map(|()| (prep.tier, None))
    }
}

fn run_wasm_verdict_and_plugins(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    budget: &ResourceBudget,
    prep: &PreparedBuild,
    linked: &Path,
    staged_checked_logic: Option<&Path>,
    mut tracer: Option<&mut TraceSession>,
) -> Result<(VerificationTier, Option<u64>)> {
    let name = &manifest.package.crate_name;
    let mir_out = opts.out_dir.join(format!("{name}.verdict.mir"));
    let mut v_args = vec![
        "verdict".to_string(),
        "--mir".to_string(),
        "--linked".to_string(),
        linked.to_string_lossy().into_owned(),
        "--output".to_string(),
        mir_out.to_string_lossy().into_owned(),
    ];
    v_args.extend(emit_crate_condition_flags(
        name,
        manifest.package.edition.as_deref(),
        &manifest.build,
    ));
    v_args.extend(emit_processor_flag(&manifest.build));
    if let Some(staged) = staged_checked_logic {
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
        budget,
        staged_checked_logic,
        tracer.as_deref_mut(),
        Some(&prep.action_key),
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
    let mut stage_input = mir_out;
    let mut folded_tier: Option<VerificationTier> = None;
    let mut total_holes: Option<u64> = None;
    for (idx, plugin) in plugins.iter().enumerate() {
        let is_last = idx + 1 == plugins.len();
        let stage_out = if is_last {
            prep.final_artifact.clone()
        } else {
            opts.out_dir
                .join(format!("{name}.plugin_stage_{idx}.wasm"))
        };
        let preceipt = run_target_plugin(
            plugin,
            opts.target,
            &prep.host_facts,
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
    Ok((folded_tier.unwrap_or(prep.tier), total_holes))
}

fn run_native_verdict(
    manifest: &Manifest,
    tc: &ResolvedToolchain,
    opts: &BuildOptions,
    budget: &ResourceBudget,
    prep: &PreparedBuild,
    linked: &Path,
    staged_checked_logic: Option<&Path>,
    tracer: Option<&mut TraceSession>,
) -> Result<()> {
    let name = &manifest.package.crate_name;
    let mut v_args = vec![
        "verdict".to_string(),
        "--linked".to_string(),
        linked.to_string_lossy().into_owned(),
        "--output".to_string(),
        prep.final_artifact.to_string_lossy().into_owned(),
    ];
    v_args.extend(emit_crate_condition_flags(
        name,
        manifest.package.edition.as_deref(),
        &manifest.build,
    ));
    v_args.extend(emit_processor_flag(&manifest.build));
    if let Some(staged) = staged_checked_logic {
        v_args.extend(emit_logic_flag("checked", staged));
    }
    v_args.extend(emit_axiom_flags(&manifest.proof.axioms));
    v_args.extend(emit_limit_flags(RattleStep::Verdict, &manifest.build));
    invoke_rattle_proved_step(
        tc,
        RattleStep::Verdict,
        &v_args,
        &prep.final_artifact,
        manifest,
        opts,
        budget,
        staged_checked_logic,
        tracer,
        Some(&prep.action_key),
    )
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
    tracer: Option<&mut TraceSession>,
    action_key: Option<&str>,
) -> Result<()> {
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
        tracer,
        action_key,
    );
    if !opts.dev_trial && !opts.keep_intermediates {
        let _ = wipe_sidecar_cache(output_path)?;
    }
    res
}

fn parse_optional_u64_env(name: &str) -> Result<Option<u64>> {
    let Some(raw) = std::env::var_os(name) else {
        return Ok(None);
    };
    let s = raw.to_string_lossy();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<u64>()
        .map(Some)
        .map_err(|_| Error::Config(format!("invalid integer in env `{name}`: `{trimmed}`")))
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
    mut tracer: Option<&mut TraceSession>,
    action_key: Option<&str>,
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
    if apply_glibc_tunables && !manifest.build.env.contains_key("GLIBC_TUNABLES") {
        maybe_apply_glibc_tunables(&mut cmd);
    }
    for (k, v) in &manifest.build.env {
        cmd.env(k, v);
    }
    let rlimit_as_bytes = parse_optional_u64_env("RATTLE_BUILD_RLIMIT_AS_BYTES")?;
    let timeout = parse_optional_u64_env("RATTLE_BUILD_STEP_TIMEOUT_SECS")?
        .filter(|&s| s > 0)
        .map(Duration::from_secs);
    attach_linux_process_guardrails(&mut cmd, rlimit_as_bytes);
    if opts.verbose {
        eprintln!("[rattle-build] exec: {cmd:?}");
    }
    let span = tracer
        .as_deref_mut()
        .map(|t| t.begin_step(step.as_str(), action_key));
    let outcome = run_command(&mut cmd, timeout, Duration::from_millis(10))?;
    match outcome {
        ProcOutcome::Exited {
            code: Some(0),
            signal: None,
            ..
        } => {
            if let (Some(t), Some((id, st))) = (tracer, span) {
                t.end_step(&id, step.as_str(), st, OpPhase::Ok, action_key, "");
            }
            Ok(())
        }
        ProcOutcome::TimedOut { .. } => {
            let secs = timeout.map(|d| d.as_secs()).unwrap_or(0);
            if let (Some(t), Some((id, st))) = (tracer, span) {
                t.end_step(&id, step.as_str(), st, OpPhase::Timeout, action_key, "timeout");
            }
            Err(Error::RattleStepFailed {
                step: step.as_str().to_string(),
                exit_code: Some(124),
                stderr: format!("step exceeded timeout of {secs}s"),
            })
        }
        ProcOutcome::Exited { code, stderr, .. } => {
            if let (Some(t), Some((id, st))) = (tracer, span) {
                t.end_step(&id, step.as_str(), st, OpPhase::Err, action_key, "failed");
            }
            Err(Error::RattleStepFailed {
                step: step.as_str().to_string(),
                exit_code: code,
                stderr,
            })
        }
    }
}

