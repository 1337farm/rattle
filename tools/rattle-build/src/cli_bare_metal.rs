//! CLI dispatch handlers for bare-metal toolchain & WP-1/WP-2/WP-4/WP-6 subcommands.
//! Extracted from `src/main.rs` to keep binary entrypoint risk and complexity low.

use crate::bare_metal::{
    build_bootstrap_plan, host_cpu_count, host_mem_available_mib, profile_command,
    verify_fixpoint_dirs, BootstrapPlanRequest, BootstrapProfile, ProofBudgetClass,
};
use crate::cutoff::{
    check_memory_gate, decimal_mb_to_mib_ceil, estimate_cutoff_savings, parse_samples_kv,
    MemoryGatePolicy,
};
use crate::error::{Error, Result};
use crate::json_codec::Json;
use crate::rantc_backend::{run_rantc_emit, run_rantc_fixpoint, RantcEmitMode, ResolvedRantc};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn next_val(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String> {
    args.next()
        .ok_or_else(|| Error::Config(format!("missing value for `{flag}`")))
}

fn parse_nonzero_u32(raw: &str, flag: &str) -> Result<u32> {
    let v = raw
        .parse::<u32>()
        .map_err(|_| Error::Config(format!("invalid {flag} `{raw}`")))?;
    if v == 0 {
        return Err(Error::Config(format!("{flag} must be > 0")));
    }
    Ok(v)
}

fn parse_nonzero_u64(raw: &str, flag: &str) -> Result<u64> {
    let v = raw
        .parse::<u64>()
        .map_err(|_| Error::Config(format!("invalid {flag} `{raw}`")))?;
    if v == 0 {
        return Err(Error::Config(format!("{flag} must be > 0")));
    }
    Ok(v)
}

fn parse_nonzero_usize(raw: &str, flag: &str) -> Result<usize> {
    let v = raw
        .parse::<usize>()
        .map_err(|_| Error::Config(format!("invalid {flag} `{raw}`")))?;
    if v == 0 {
        return Err(Error::Config(format!("{flag} must be > 0")));
    }
    Ok(v)
}

pub fn run_bootstrap_plan_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut profile = BootstrapProfile::LowRam;
    let mut mem_mib = host_mem_available_mib();
    let mut cpus = host_cpu_count();
    let mut max_jobs_override = None;
    let mut threads_override = None;
    let mut prebuilt_rattle = None;
    let mut profile_txt_path = None;
    let mut allow_oversubscribe = false;
    let mut json_out = false;

    while let Some(a) = args.next() {
        match a.as_str() {
            "--profile" => profile = BootstrapProfile::parse(&next_val(&mut args, "--profile")?)?,
            "--mem-mib" => {
                let raw = next_val(&mut args, "--mem-mib")?;
                mem_mib = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --mem-mib `{raw}`")))?;
            }
            "--cpus" => {
                let raw = next_val(&mut args, "--cpus")?;
                cpus = parse_nonzero_u32(&raw, "--cpus")?;
            }
            "--max-jobs" => {
                let raw = next_val(&mut args, "--max-jobs")?;
                max_jobs_override = Some(parse_nonzero_u32(&raw, "--max-jobs")?);
            }
            "--threads" => {
                let raw = next_val(&mut args, "--threads")?;
                threads_override = Some(parse_nonzero_u32(&raw, "--threads")?);
            }
            "--prebuilt-rattle" => {
                prebuilt_rattle = Some(PathBuf::from(next_val(&mut args, "--prebuilt-rattle")?))
            }
            "--profile-txt" => {
                profile_txt_path = Some(PathBuf::from(next_val(&mut args, "--profile-txt")?))
            }
            "--allow-oversubscribe" => allow_oversubscribe = true,
            "--json" => json_out = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `bootstrap-plan`"
                )));
            }
        }
    }

    let plan = build_bootstrap_plan(&BootstrapPlanRequest {
        profile,
        mem_available_mib: mem_mib,
        cpu_count: cpus,
        max_jobs_override,
        threads_override,
        prebuilt_rattle,
        profile_txt_path,
        allow_oversubscribe,
    })?;
    if json_out {
        println!("{}", plan.to_json().to_json_string());
    } else {
        print!("{}", plan.render_text());
    }
    if plan.env_gate_blocked {
        std::process::exit(1);
    }
    Ok(())
}

pub fn run_profile_step_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut label = "step".to_string();
    let mut budget = ProofBudgetClass::SmallStdlibTyping;
    let mut timeout_secs: u64 = 600;
    let mut cmd_parts: Vec<String> = Vec::new();
    let mut in_cmd = false;

    while let Some(a) = args.next() {
        if in_cmd {
            cmd_parts.push(a);
            continue;
        }
        match a.as_str() {
            "--" => in_cmd = true,
            "--label" => label = next_val(&mut args, "--label")?,
            "--budget" => budget = ProofBudgetClass::parse(&next_val(&mut args, "--budget")?)?,
            "--timeout-secs" => {
                let raw = next_val(&mut args, "--timeout-secs")?;
                timeout_secs = parse_nonzero_u64(&raw, "--timeout-secs")?;
            }
            "--json" => {}
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `profile-step` (use `-- <cmd> [args...]`)"
                )));
            }
        }
    }

    let Some((prog, rest)) = cmd_parts.split_first() else {
        return Err(Error::Config(
            "`profile-step` requires `-- <program> [args...]`".to_string(),
        ));
    };
    let sample = profile_command(
        &label,
        budget,
        Path::new(prog),
        rest,
        Duration::from_secs(timeout_secs),
    )?;
    println!("{}", sample.to_json().to_json_string());
    if sample.timed_out || sample.exit_code != Some(0) || sample.oom_risk == "fail" {
        std::process::exit(1);
    }
    Ok(())
}

pub fn run_verify_fixpoint_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut stage4: Option<PathBuf> = None;
    let mut stage5: Option<PathBuf> = None;
    let mut json_out = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--stage4" => stage4 = Some(PathBuf::from(next_val(&mut args, "--stage4")?)),
            "--stage5" => stage5 = Some(PathBuf::from(next_val(&mut args, "--stage5")?)),
            "--json" => json_out = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `verify-fixpoint`"
                )));
            }
        }
    }
    let s4 = stage4
        .ok_or_else(|| Error::Config("`verify-fixpoint` requires `--stage4 <dir>`".to_string()))?;
    let s5 = stage5
        .ok_or_else(|| Error::Config("`verify-fixpoint` requires `--stage5 <dir>`".to_string()))?;
    let report = verify_fixpoint_dirs(&s4, &s5)?;
    if json_out {
        println!("{}", report.to_json().to_json_string());
    } else {
        print!("{}", report.render_text());
    }
    if !report.byte_identical {
        std::process::exit(1);
    }
    Ok(())
}

pub fn run_cutoff_report_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut input_path: Option<PathBuf> = None;
    let mut json_out = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--input" => input_path = Some(PathBuf::from(next_val(&mut args, "--input")?)),
            "--json" => json_out = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `cutoff-report`"
                )));
            }
        }
    }
    let path = input_path.ok_or_else(|| {
        Error::Config("`cutoff-report` requires `--input <samples.kv>`".to_string())
    })?;
    const MAX_CUTOFF_INPUT_BYTES: u64 = 16 * 1024 * 1024;
    let file = crate::fs_safe::open_regular_nofollow(&path)?;
    let mut raw = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(file, MAX_CUTOFF_INPUT_BYTES + 1), &mut raw)?;
    if raw.len() as u64 > MAX_CUTOFF_INPUT_BYTES {
        return Err(Error::Config(format!(
            "`cutoff-report` input `{}` exceeds {} byte limit",
            path.display(),
            MAX_CUTOFF_INPUT_BYTES
        )));
    }
    let samples = parse_samples_kv(&raw)?;
    let report = estimate_cutoff_savings(&samples);
    if json_out {
        println!("{}", report.to_json().to_json_string());
    } else {
        print!("{}", report.render_text());
    }
    Ok(())
}

pub fn run_memory_gate_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut class: Option<ProofBudgetClass> = None;
    let mut active_rss_mib: u64 = 0;
    let mut active_heavy_jobs: usize = 0;
    let mut host_avail_mib = host_mem_available_mib();
    let mut policy = MemoryGatePolicy::default();
    let mut json_out = false;

    while let Some(a) = args.next() {
        match a.as_str() {
            "--class" => class = Some(ProofBudgetClass::parse(&next_val(&mut args, "--class")?)?),
            "--active-rss-mib" => {
                let raw = next_val(&mut args, "--active-rss-mib")?;
                active_rss_mib = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --active-rss-mib `{raw}`")))?;
            }
            "--active-heavy" => {
                let raw = next_val(&mut args, "--active-heavy")?;
                active_heavy_jobs = raw
                    .parse::<usize>()
                    .map_err(|_| Error::Config(format!("invalid --active-heavy `{raw}`")))?;
            }
            "--host-avail-mib" => {
                let raw = next_val(&mut args, "--host-avail-mib")?;
                host_avail_mib = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --host-avail-mib `{raw}`")))?;
            }
            "--ceiling-mib" => {
                let raw = next_val(&mut args, "--ceiling-mib")?;
                policy.hard_ceiling_mib = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --ceiling-mib `{raw}`")))?;
            }
            "--reserve-mib" => {
                let raw = next_val(&mut args, "--reserve-mib")?;
                policy.reserve_mib = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --reserve-mib `{raw}`")))?;
            }
            "--max-concurrent-heavy" => {
                let raw = next_val(&mut args, "--max-concurrent-heavy")?;
                policy.max_concurrent_heavy = parse_nonzero_usize(&raw, "--max-concurrent-heavy")?;
            }
            "--allow-oversubscribe" => policy.allow_oversubscribe = true,
            "--json" => json_out = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `memory-gate`"
                )));
            }
        }
    }

    let c = class.ok_or_else(|| {
        Error::Config("`memory-gate` requires `--class <budget-class>`".to_string())
    })?;
    let decision = check_memory_gate(c, active_rss_mib, active_heavy_jobs, host_avail_mib, &policy);
    if json_out {
        let mut m = BTreeMap::new();
        m.insert(
            "schema".to_string(),
            Json::Str("rattle-memory-gate-v1".to_string()),
        );
        m.insert("class".to_string(), Json::Str(c.as_str().to_string()));
        m.insert(
            "required_mib".to_string(),
            Json::Uint(decimal_mb_to_mib_ceil(c.budget_mb())),
        );
        m.insert(
            "ceiling_mib".to_string(),
            Json::Uint(policy.hard_ceiling_mib),
        );
        m.insert("host_avail_mib".to_string(), Json::Uint(host_avail_mib));
        m.insert(
            "available_mib".to_string(),
            Json::Uint(host_avail_mib.saturating_sub(policy.reserve_mib)),
        );
        m.insert("active_rss_mib".to_string(), Json::Uint(active_rss_mib));
        m.insert(
            "active_heavy_jobs".to_string(),
            Json::Uint(active_heavy_jobs as u64),
        );
        m.insert("reserve_mib".to_string(), Json::Uint(policy.reserve_mib));
        m.insert(
            "max_concurrent_heavy".to_string(),
            Json::Uint(policy.max_concurrent_heavy as u64),
        );
        m.insert(
            "allow_oversubscribe".to_string(),
            Json::Bool(policy.allow_oversubscribe),
        );
        m.insert(
            "decision".to_string(),
            Json::Str(decision.as_str().to_string()),
        );
        println!("{}", Json::Obj(m).to_json_string());
    } else {
        println!(
            "memory-gate: class={} required={}MiB decision={}",
            c.as_str(),
            decimal_mb_to_mib_ceil(c.budget_mb()),
            decision.as_str()
        );
    }
    let code = decision.exit_code();
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

pub fn run_rantc_build_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut mode = RantcEmitMode::for_host().unwrap_or(RantcEmitMode::Elf);
    let mut mode_set = false;
    let mut rantc_bin: Option<PathBuf> = None;
    let mut timeout_secs: Option<u64> = None;
    let mut json_out = false;

    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--input" => input = Some(PathBuf::from(next_val(&mut args, "--input")?)),
            "--output" => output = Some(PathBuf::from(next_val(&mut args, "--output")?)),
            "--mode" => {
                mode = RantcEmitMode::parse(&next_val(&mut args, "--mode")?)?;
                mode_set = true;
            }
            "--rantc-bin" => rantc_bin = Some(PathBuf::from(next_val(&mut args, "--rantc-bin")?)),
            "--timeout-secs" => {
                timeout_secs = Some(parse_nonzero_u64(
                    &next_val(&mut args, "--timeout-secs")?,
                    "--timeout-secs",
                )?);
            }
            "--json" => json_out = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `rantc-build`"
                )));
            }
        }
    }
    if !mode_set {
        mode = RantcEmitMode::for_host()?;
    }
    let in_p = input.ok_or_else(|| Error::Config("`rantc-build` requires `--input <in.rt>`".to_string()))?;
    let out_p = output.ok_or_else(|| Error::Config("`rantc-build` requires `--output <out>`".to_string()))?;
    let tc = ResolvedRantc::resolve(rantc_bin.as_deref())?;
    let rec = run_rantc_emit(&tc, mode, &in_p, &out_p, timeout_secs.map(Duration::from_secs))?;
    if json_out {
        println!("{}", rec.to_json().to_json_string());
    } else {
        println!(
            "rantc-build: ok mode={} zero_cc={} bytes={} sha256={}",
            rec.mode.as_str(),
            rec.zero_cc,
            rec.output_bytes,
            rec.output_sha256
        );
    }
    Ok(())
}

pub fn run_rantc_fixpoint_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut src: Option<PathBuf> = None;
    let mut work_dir: Option<PathBuf> = None;
    let mut mode = RantcEmitMode::for_host().unwrap_or(RantcEmitMode::Elf);
    let mut mode_set = false;
    let mut rantc_bin: Option<PathBuf> = None;
    let mut timeout_secs: Option<u64> = None;
    let mut json_out = false;

    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--src" => src = Some(PathBuf::from(next_val(&mut args, "--src")?)),
            "--work-dir" => work_dir = Some(PathBuf::from(next_val(&mut args, "--work-dir")?)),
            "--mode" => {
                mode = RantcEmitMode::parse(&next_val(&mut args, "--mode")?)?;
                mode_set = true;
            }
            "--rantc-bin" => rantc_bin = Some(PathBuf::from(next_val(&mut args, "--rantc-bin")?)),
            "--timeout-secs" => {
                timeout_secs = Some(parse_nonzero_u64(
                    &next_val(&mut args, "--timeout-secs")?,
                    "--timeout-secs",
                )?);
            }
            "--json" => json_out = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `rantc-fixpoint`"
                )));
            }
        }
    }
    if !mode_set {
        mode = RantcEmitMode::for_host()?;
    }
    let src_p = src.ok_or_else(|| Error::Config("`rantc-fixpoint` requires `--src <rantc.rt>`".to_string()))?;
    let work_p = work_dir.ok_or_else(|| Error::Config("`rantc-fixpoint` requires `--work-dir <dir>`".to_string()))?;
    let tc = ResolvedRantc::resolve(rantc_bin.as_deref())?;
    let report = run_rantc_fixpoint(&tc, mode, &src_p, &work_p, timeout_secs.map(Duration::from_secs))?;
    if json_out {
        println!("{}", report.to_json().to_json_string());
    } else {
        println!(
            "rantc-fixpoint: byte_identical={} files={} sha256={}",
            report.byte_identical, report.files_compared, report.stage4_tree_sha256
        );
    }
    if !report.byte_identical {
        std::process::exit(1);
    }
    Ok(())
}

pub fn try_run_bare_metal_cmd(
    subcmd: &str,
    args: impl Iterator<Item = String>,
) -> Option<Result<()>> {
    match subcmd {
        "bootstrap-plan" => Some(run_bootstrap_plan_cmd(args)),
        "profile-step" => Some(run_profile_step_cmd(args)),
        "verify-fixpoint" => Some(run_verify_fixpoint_cmd(args)),
        "cutoff-report" => Some(run_cutoff_report_cmd(args)),
        "memory-gate" => Some(run_memory_gate_cmd(args)),
        "rantc-build" => Some(run_rantc_build_cmd(args)),
        "rantc-fixpoint" => Some(run_rantc_fixpoint_cmd(args)),
        _ => None,
    }
}
