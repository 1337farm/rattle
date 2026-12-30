use rattle_build::bazel_migrate::migrate_bazel_file;
use rattle_build::cas::CasStore;
use rattle_build::error::{Error, Result};
use rattle_build::formal_verify::{
    run_formal_verification, FormalBackends, FormalHead, FormalRunOptions,
};
use rattle_build::fs_safe::{atomic_write_bytes, hash_dir_tree, hash_file};
use rattle_build::lockfile::{LockedPackage, LockedToolchain, Lockfile, LOCKFILE_SCHEMA_VERSION};
use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::sha256::sha256_hex;
use rattle_build::target::TargetTriple;
use rattle_build::test_runner::{parse_test_list, run_single_test, TestOutcome};
use rattle_build::json_codec::Json;
use rattle_build::toml_codec::parse_toml;
use rattle_build::toolchain::ResolvedToolchain;
use rattle_build::workspace::{parse_workspace_members, run_workspace_pipeline, WorkspaceOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn main() {
    if let Err(err) = run() {
        eprintln!("rattle-build: {err}");
        std::process::exit(err.exit_code());
    }
}

fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(subcmd) = args.next() else {
        print_usage();
        return Ok(());
    };
    if matches!(subcmd.as_str(), "-h" | "--help" | "help") {
        print_usage();
        return Ok(());
    }

    if subcmd == "verify-formal" {
        return run_verify_formal_cmd(args);
    }
    if subcmd == "debug-trace" {
        let mut input_path: Option<PathBuf> = None;
        let mut json_out = false;
        let mut check_invariants = false;
        let mut dargs = args.collect::<Vec<_>>().into_iter();
        while let Some(a) = dargs.next() {
            match a.as_str() {
                "--input" => {
                    input_path = Some(PathBuf::from(
                        dargs
                            .next()
                            .ok_or_else(|| Error::Config("--input requires a path".to_string()))?,
                    ));
                }
                "--json" => json_out = true,
                "--check-invariants" => check_invariants = true,
                other => {
                    return Err(Error::Config(format!(
                        "unknown flag `{other}` for `debug-trace`"
                    )));
                }
            }
        }
        let path = input_path
            .ok_or_else(|| Error::Config("`debug-trace` requires `--input <trace.jsonl>`".to_string()))?;
        let text = std::fs::read_to_string(&path)?;
        let trace = rattle_build::op_debug::OpTrace::from_jsonl(&text)?;
        if json_out {
            println!("{}", trace.to_summary_json().to_json_string());
        } else {
            print!("{}", trace.render_tree());
        }
        if check_invariants && !trace.validate_invariants().is_empty() {
            std::process::exit(1);
        }
        return Ok(());
    }
    if subcmd == "risk-report" {
        let mut root = PathBuf::from("src");
        let mut json_out = false;
        let mut max_risk: Option<u32> = None;
        let mut rargs = args.collect::<Vec<_>>().into_iter();
        while let Some(a) = rargs.next() {
            match a.as_str() {
                "--root" => {
                    root = PathBuf::from(
                        rargs
                            .next()
                            .ok_or_else(|| Error::Config("--root requires a path".to_string()))?,
                    );
                }
                "--json" => json_out = true,
                "--max-risk" => {
                    let raw = rargs
                        .next()
                        .ok_or_else(|| Error::Config("--max-risk requires a number".to_string()))?;
                    let parsed = raw
                        .parse::<u32>()
                        .map_err(|_| Error::Config(format!("invalid `--max-risk` value `{raw}`")))?;
                    max_risk = Some(parsed);
                }
                other => {
                    return Err(Error::Config(format!(
                        "unknown flag `{other}` for `risk-report`"
                    )));
                }
            }
        }
        let report = rattle_build::risk::analyze_path(&root)?;
        if json_out {
            println!("{}", report.to_json().to_json_string());
        } else {
            print!("{}", report.render_text());
        }
        if let Some(limit) = max_risk {
            if report.max_risk_score > limit {
                return Err(Error::Policy(format!(
                    "max risk score {} exceeds threshold {limit}",
                    report.max_risk_score
                )));
            }
        }
        return Ok(());
    }
    if subcmd == "conformance" {
        let mut crate_root = PathBuf::from(".");
        let mut ledger_path = PathBuf::from("docs/RFC2_MASTER_EXECUTION_LEDGER.md");
        let mut json_out = false;
        let mut cargs = args.collect::<Vec<_>>().into_iter();
        while let Some(a) = cargs.next() {
            match a.as_str() {
                "--json" => json_out = true,
                "--crate-root" => {
                    crate_root = PathBuf::from(
                        cargs
                            .next()
                            .ok_or_else(|| Error::Config("--crate-root requires a path".to_string()))?,
                    );
                }
                "--ledger" => {
                    ledger_path = PathBuf::from(
                        cargs
                            .next()
                            .ok_or_else(|| Error::Config("--ledger requires a path".to_string()))?,
                    );
                }
                other => {
                    return Err(Error::Config(format!(
                        "unknown flag `{other}` for `conformance`"
                    )));
                }
            }
        }
        let report = rattle_build::conformance::run_conformance(&crate_root, &ledger_path)?;
        if json_out {
            println!("{}", report.to_json().to_json_string());
        } else {
            print!("{}", report.render_text());
        }
        if !report.all_checks_passed {
            std::process::exit(1);
        }
        return Ok(());
    }
    if subcmd == "migrate-bazel" {
        let bazel_path = args.next().ok_or_else(|| {
            Error::Config("usage: rattle-build migrate-bazel <path/to/BUILD.bazel>".to_string())
        })?;
        if let Some(extra) = args.next() {
            return Err(Error::Config(format!(
                "unexpected extra argument `{extra}` for `migrate-bazel`"
            )));
        }
        let rendered = migrate_bazel_file(Path::new(&bazel_path))?;
        print!("{rendered}");
        return Ok(());
    }

    let mut manifest_path = PathBuf::from("Rattle.toml");
    let mut target = TargetTriple::X86_64Linux;
    let mut rattle_bin: Option<PathBuf> = None;
    let mut antt_bin: Option<PathBuf> = None;
    let mut allow_unproved = false;
    let mut frozen = false;
    let mut offline = false;
    let mut pin_toolchain = false;
    let mut verbose = false;
    let mut keep_intermediates = false;
    let mut cache_dir = PathBuf::from(".rattle-cache");
    let mut out_dir = PathBuf::from("target/rattle");
    let mut json_receipt: Option<PathBuf> = None;
    let mut max_bytes: u64 = 10 * 1024 * 1024 * 1024; // 10 GiB default
    let mut jobs: Option<u32> = None;
    let mut max_mem_mb: Option<u64> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--manifest-path" => manifest_path = PathBuf::from(next_val(&mut args, "--manifest-path")?),
            "--target" => target = TargetTriple::parse(&next_val(&mut args, "--target")?)?,
            "--rattle-bin" => rattle_bin = Some(PathBuf::from(next_val(&mut args, "--rattle-bin")?)),
            "--antt-bin" => antt_bin = Some(PathBuf::from(next_val(&mut args, "--antt-bin")?)),
            "--allow-unproved" => allow_unproved = true,
            "--frozen" => frozen = true,
            "--offline" => offline = true,
            "--pin-toolchain" => pin_toolchain = true,
            "--verbose" => verbose = true,
            "--keep-intermediates" => keep_intermediates = true,
            "--cache-dir" => cache_dir = PathBuf::from(next_val(&mut args, "--cache-dir")?),
            "--out-dir" => out_dir = PathBuf::from(next_val(&mut args, "--out-dir")?),
            "--json-receipt" => {
                json_receipt = Some(PathBuf::from(next_val(&mut args, "--json-receipt")?))
            }
            "--max-bytes" => {
                let raw = next_val(&mut args, "--max-bytes")?;
                max_bytes = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --max-bytes `{raw}`")))?;
            }
            "--jobs" => {
                let raw = next_val(&mut args, "--jobs")?;
                let parsed = raw
                    .parse::<u32>()
                    .map_err(|_| Error::Config(format!("invalid --jobs `{raw}`")))?;
                if parsed == 0 {
                    return Err(Error::Config("--jobs must be >= 1".to_string()));
                }
                jobs = Some(parsed);
            }
            "--max-mem-mb" => {
                let raw = next_val(&mut args, "--max-mem-mb")?;
                let parsed = raw
                    .parse::<u64>()
                    .map_err(|_| Error::Config(format!("invalid --max-mem-mb `{raw}`")))?;
                if parsed == 0 {
                    return Err(Error::Config("--max-mem-mb must be >= 1".to_string()));
                }
                max_mem_mb = Some(parsed);
            }
            other => return Err(Error::Config(format!("unknown flag `{other}`"))),
        }
    }

    if allow_unproved && subcmd != "build" {
        return Err(Error::Policy(format!(
            "`--allow-unproved` is only permitted with `build` (rejected on `{subcmd}`)"
        )));
    }

    match subcmd.as_str() {
        "build" | "prove" | "dev" => {
            if is_workspace_manifest(&manifest_path)? {
                let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
                if frozen {
                    let root = manifest_root(&manifest_path);
                    let lock_path = root.join("Rattle.lock");
                    let lock = Lockfile::from_file(&lock_path)?;
                    lock.verify_toolchain(&tc.rattle_sha256, tc.antt_sha256.as_deref())?;
                    for member_path in parse_workspace_members(&manifest_path)? {
                        let m = Manifest::from_file(&member_path)?;
                        let m_root = manifest_root(&member_path);
                        let tree_sha = hash_package_tree(m_root, &member_path)?;
                        lock.verify_package_tree(&m.package.name, &tree_sha)?;
                    }
                }
                let dev_trial = subcmd == "dev";
                let receipts = run_workspace_pipeline(
                    &tc,
                    &WorkspaceOptions {
                        root_manifest: Some(manifest_path.clone()),
                        member_manifests: Vec::new(),
                        base_opts: BuildOptions {
                            manifest_path,
                            target,
                            allow_unproved,
                            dev_trial,
                            verbose,
                            keep_intermediates,
                            cache_dir,
                            out_dir,
                            json_receipt,
                            checked_logic_dir: None,
                            logic_hashes_file: None,
                            jobs,
                            max_mem_mb,
                            dep_digests: std::collections::BTreeMap::new(),
                        },
                    },
                )?;
                let mut obj = std::collections::BTreeMap::new();
                for (name, r) in receipts {
                    obj.insert(name, r.to_json());
                }
                println!("{}", Json::Obj(obj).to_json_string());
                return Ok(());
            }
            let manifest = Manifest::from_file(&manifest_path)?;
            let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
            if frozen {
                let root = manifest_root(&manifest_path);
                let lock_path = root.join("Rattle.lock");
                let lock = Lockfile::from_file(&lock_path)?;
                lock.verify_toolchain(&tc.rattle_sha256, tc.antt_sha256.as_deref())?;
                let tree_sha = hash_package_tree(root, &manifest_path)?;
                lock.verify_package_tree(&manifest.package.name, &tree_sha)?;
            }
            if verbose && (jobs.is_some() || max_mem_mb.is_some() || offline) {
                eprintln!(
                    "[rattle-build] scheduler overrides: jobs={jobs:?} max_mem_mb={max_mem_mb:?} offline={offline}"
                );
            }
            let dev_trial = subcmd == "dev";
            let receipt = run_crate_pipeline(
                &manifest,
                &tc,
                &BuildOptions {
                    manifest_path,
                    target,
                    allow_unproved,
                    dev_trial,
                    verbose,
                    keep_intermediates,
                    cache_dir,
                    out_dir,
                    json_receipt,
                    checked_logic_dir: manifest.proof.checked_logic.as_ref().map(PathBuf::from),
                    logic_hashes_file: None,
                    jobs,
                    max_mem_mb,
                    dep_digests: std::collections::BTreeMap::new(),
                },
            )?;
            println!("{}", receipt.to_json().to_json_string());
            Ok(())
        }
        "init-lock" => {
            if is_workspace_manifest(&manifest_path)? {
                let root = manifest_root(&manifest_path);
                let toolchain = if pin_toolchain {
                    let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
                    LockedToolchain {
                        rattle_bin_sha256: Some(tc.rattle_sha256),
                        antt_bin_sha256: tc.antt_sha256,
                    }
                } else {
                    LockedToolchain::default()
                };
                let mut packages = Vec::new();
                for member_path in parse_workspace_members(&manifest_path)? {
                    let m = Manifest::from_file(&member_path)?;
                    let m_root = manifest_root(&member_path);
                    let tree_sha = hash_package_tree(m_root, &member_path)?;
                    packages.push(LockedPackage {
                        name: m.package.name,
                        crate_name: m.package.crate_name,
                        tree_sha256: tree_sha,
                        logic_hashes: vec![],
                    });
                }
                packages.sort_by(|a, b| a.name.cmp(&b.name));
                let lock = Lockfile {
                    schema_version: LOCKFILE_SCHEMA_VERSION,
                    toolchain,
                    packages,
                };
                let lock_path = root.join("Rattle.lock");
                atomic_write_bytes(&lock_path, lock.to_toml_string().as_bytes())?;
                println!("ok: wrote {}", lock_path.display());
                return Ok(());
            }
            let manifest = Manifest::from_file(&manifest_path)?;
            let root = manifest_root(&manifest_path);
            let toolchain = if pin_toolchain {
                let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
                LockedToolchain {
                    rattle_bin_sha256: Some(tc.rattle_sha256),
                    antt_bin_sha256: tc.antt_sha256,
                }
            } else {
                LockedToolchain::default()
            };
            let tree_sha = hash_package_tree(root, &manifest_path)?;
            let lock = Lockfile {
                schema_version: LOCKFILE_SCHEMA_VERSION,
                toolchain,
                packages: vec![LockedPackage {
                    name: manifest.package.name.clone(),
                    crate_name: manifest.package.crate_name.clone(),
                    tree_sha256: tree_sha,
                    logic_hashes: vec![],
                }],
            };
            let lock_path = root.join("Rattle.lock");
            atomic_write_bytes(&lock_path, lock.to_toml_string().as_bytes())?;
            println!("ok: wrote {}", lock_path.display());
            Ok(())
        }
        "check-lock" => {
            if is_workspace_manifest(&manifest_path)? {
                let root = manifest_root(&manifest_path);
                let lock_path = root.join("Rattle.lock");
                let lock = Lockfile::from_file(&lock_path)?;
                let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
                lock.verify_toolchain(&tc.rattle_sha256, tc.antt_sha256.as_deref())?;
                for member_path in parse_workspace_members(&manifest_path)? {
                    let m = Manifest::from_file(&member_path)?;
                    let m_root = manifest_root(&member_path);
                    let tree_sha = hash_package_tree(m_root, &member_path)?;
                    lock.verify_package_tree(&m.package.name, &tree_sha)?;
                }
                println!("ok: Rattle.lock verified");
                return Ok(());
            }
            let manifest = Manifest::from_file(&manifest_path)?;
            let root = manifest_root(&manifest_path);
            let lock_path = root.join("Rattle.lock");
            let lock = Lockfile::from_file(&lock_path)?;
            let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
            lock.verify_toolchain(&tc.rattle_sha256, tc.antt_sha256.as_deref())?;
            let tree_sha = hash_package_tree(root, &manifest_path)?;
            lock.verify_package_tree(&manifest.package.name, &tree_sha)?;
            println!("ok: Rattle.lock verified");
            Ok(())
        }
        "gc" => {
            let cas = CasStore::new(&cache_dir);
            let stats = cas.gc(max_bytes, Duration::from_secs(3600))?;
            println!(
                "gc: removed {} tmp, {} actions, {} objects",
                stats.tmp_removed, stats.actions_removed, stats.objects_removed
            );
            Ok(())
        }
        "test" => {
            let manifest = Manifest::from_file(&manifest_path)?;
            let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
            let list_out = Command::new(&tc.rattle_bin)
                .args(["test-list", "--crate-name", &manifest.package.crate_name])
                .output()?;
            if !list_out.status.success() {
                return Err(Error::RattleStepFailed {
                    step: "test-list".to_string(),
                    exit_code: list_out.status.code(),
                    stderr: String::from_utf8_lossy(&list_out.stderr).into_owned(),
                });
            }
            let entries = parse_test_list(&String::from_utf8_lossy(&list_out.stdout))?;
            let mut passed = 0usize;
            let mut ignored = 0usize;
            let mut failed = 0usize;
            let tmpdir = out_dir.join("test_tmp");
            let tcfg = manifest.tests.first().ok_or_else(|| {
                Error::Config("no `[[test]]` harness configured in Rattle.toml".to_string())
            })?;
            let plain = PathBuf::from(tcfg.harness.as_deref().ok_or_else(|| {
                Error::Config("`[[test]].harness` missing".to_string())
            })?);
            let io_h = tcfg.io_harness.as_deref().map(Path::new);
            for entry in &entries {
                match run_single_test(
                    entry,
                    &plain,
                    io_h,
                    &tmpdir,
                    Duration::from_secs(tcfg.timeout_secs),
                )? {
                    TestOutcome::Passed { .. } => passed += 1,
                    TestOutcome::Ignored => ignored += 1,
                    TestOutcome::Failed { exit_code, reason } => {
                        failed += 1;
                        eprintln!("FAIL {} (exit {exit_code}): {reason}", entry.name);
                    }
                }
            }
            println!("test result: {passed} passed, {failed} failed, {ignored} ignored");
            if failed > 0 {
                return Err(Error::Policy(format!("{failed} test(s) failed")));
            }
            Ok(())
        }
        other => Err(Error::Config(format!("unknown subcommand `{other}`"))),
    }
}

fn run_verify_formal_cmd(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut crate_root = PathBuf::from(".");
    let mut manifest_path = PathBuf::from("proofs/manifest.toml");
    let mut cache_dir = PathBuf::from(".rattle-cache");
    let mut head_filter: Option<FormalHead> = None;
    let mut obligation_filter: Option<String> = None;
    let mut json_out = false;
    let mut strict = false;

    while let Some(a) = args.next() {
        match a.as_str() {
            "--manifest" => manifest_path = PathBuf::from(next_val(&mut args, "--manifest")?),
            "--crate-root" => crate_root = PathBuf::from(next_val(&mut args, "--crate-root")?),
            "--cache-dir" => cache_dir = PathBuf::from(next_val(&mut args, "--cache-dir")?),
            "--head" => head_filter = Some(FormalHead::parse(&next_val(&mut args, "--head")?)?),
            "--obligation" => obligation_filter = Some(next_val(&mut args, "--obligation")?),
            "--json" => json_out = true,
            "--strict" => strict = true,
            other => {
                return Err(Error::Config(format!(
                    "unknown flag `{other}` for `verify-formal`"
                )));
            }
        }
    }

    let opts = FormalRunOptions {
        crate_root,
        manifest_path,
        cache_dir,
        head_filter,
        obligation_filter,
        strict,
        backends: FormalBackends::discover_from_env(),
    };
    let receipt = run_formal_verification(&opts)?;
    if json_out {
        println!("{}", receipt.to_json().to_json_string());
    } else {
        print!("{}", receipt.render_text());
    }
    if receipt.failed > 0 || receipt.timed_out > 0 || (strict && !receipt.overall_complete) {
        std::process::exit(1);
    }
    Ok(())
}

fn is_workspace_manifest(manifest_path: &Path) -> Result<bool> {
    let raw = std::fs::read_to_string(manifest_path)?;
    let doc = parse_toml(&raw)?;
    Ok(doc.contains_key("workspace"))
}

fn manifest_root(manifest_path: &Path) -> &Path {
    manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn next_val(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String> {
    args.next()
        .ok_or_else(|| Error::Config(format!("missing value for `{flag}`")))
}

fn print_usage() {
    println!(
        "rattle-build <build|prove|test|dev|init-lock|check-lock|gc|migrate-bazel|conformance|debug-trace|risk-report|verify-formal> [options]\n\
         Options:\n\
           --manifest-path <path>    Path to Rattle.toml (default: Rattle.toml)\n\
           --target <triple>         x86_64-linux | wasm32-unknown-unknown | wasm32-wasip1 | wasm64-unknown-unknown\n\
           --rattle-bin <path>       Override `rattle` executable\n\
           --antt-bin <path>         Override optional `antt` executable\n\
           --allow-unproved          Permit unproved `build --unproved` (forbidden in proved DAGs)\n\
           --frozen                  Require and verify Rattle.lock before building/proving\n\
           --offline                 Disable network fetches (local-only mode)\n\
           --pin-toolchain           For `init-lock`, pin rattle/antt release-artifact SHA-256 (never driver)\n\
           --jobs <n>                Max concurrent jobs (>= 1)\n\
           --max-mem-mb <n>          Memory budget ceiling in decimal MB (>= 1)\n\
           --cache-dir <path>        CAS directory (default: .rattle-cache)\n\
           --out-dir <path>          Output directory (default: target/rattle)\n\
           --json-receipt <path>     Write JSON receipt to file\n\
           --max-bytes <n>           GC byte target (default: 10 GiB)\n\
           --verbose                 Print executed commands\n\
           --keep-intermediates      Preserve `<output>.cache/` after run (never reused on proved runs)\n\
           --json                    Emit machine-readable JSON (conformance, debug-trace, risk-report, verify-formal)\n\
           --input <path>            OpTrace JSONL file for `debug-trace`\n\
           --check-invariants        Exit non-zero if `debug-trace` finds invariant violations\n\
           --root <path>             Source root for `risk-report` (default: src)\n\
           --max-risk <n>            Fail `risk-report` if any file exceeds score <n>\n\
           --manifest <path>         Formal obligations manifest for `verify-formal` (default: proofs/manifest.toml)\n\
           --head <antt|kani|tlc>    Filter `verify-formal` to a single verification head\n\
           --obligation <id>         Filter `verify-formal` to a single obligation ID\n\
           --strict                  Fail `verify-formal` if any backend is missing or any head is skipped"
    );
}

fn hash_package_tree(root: &Path, manifest_path: &Path) -> Result<String> {
    let mut parts = Vec::new();
    if manifest_path.is_file() {
        let name = manifest_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Rattle.toml");
        parts.push(format!("{name}:{}", hash_file(manifest_path)?));
    }
    for sub in ["src", "specs", "lemmas", "proofs"] {
        let dir = root.join(sub);
        if dir.is_dir() {
            parts.push(format!("{sub}:{}", hash_dir_tree(&dir)?));
        }
    }
    Ok(sha256_hex(parts.join("\n").as_bytes()))
}
