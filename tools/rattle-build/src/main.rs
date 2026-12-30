use rattle_build::cas::CasStore;
use rattle_build::error::{Error, Result};
use rattle_build::fs_safe::hash_dir_tree;
use rattle_build::lockfile::Lockfile;
use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::target::TargetTriple;
use rattle_build::test_runner::{parse_test_list, run_single_test, TestOutcome};
use rattle_build::toolchain::ResolvedToolchain;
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

    let mut manifest_path = PathBuf::from("Rattle.toml");
    let mut target = TargetTriple::X86_64Linux;
    let mut rattle_bin: Option<PathBuf> = None;
    let mut antt_bin: Option<PathBuf> = None;
    let mut allow_unproved = false;
    let mut frozen = false;
    let mut offline = false;
    let mut verbose = false;
    let mut keep_intermediates = false;
    let mut cache_dir = PathBuf::from(".rattle-cache");
    let mut out_dir = PathBuf::from("target/rattle");
    let mut json_receipt: Option<PathBuf> = None;
    let mut max_bytes: u64 = 10 * 1024 * 1024 * 1024; // 10 GB default

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--manifest-path" => manifest_path = PathBuf::from(next_val(&mut args, "--manifest-path")?),
            "--target" => target = TargetTriple::parse(&next_val(&mut args, "--target")?)?,
            "--rattle-bin" => rattle_bin = Some(PathBuf::from(next_val(&mut args, "--rattle-bin")?)),
            "--antt-bin" => antt_bin = Some(PathBuf::from(next_val(&mut args, "--antt-bin")?)),
            "--allow-unproved" => allow_unproved = true,
            "--frozen" => frozen = true,
            "--offline" => offline = true,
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
            "--jobs" | "--max-mem-mb" => {
                let _ = next_val(&mut args, &arg)?;
            }
            other => return Err(Error::Config(format!("unknown flag `{other}`"))),
        }
    }
    let _ = (frozen, offline);

    match subcmd.as_str() {
        "build" | "prove" | "dev" => {
            let manifest = Manifest::from_file(&manifest_path)?;
            let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
            let dev_trial = subcmd == "dev";
            let receipt = run_crate_pipeline(
                &manifest,
                &tc,
                &BuildOptions {
                    manifest_path,
                    target,
                    allow_unproved: allow_unproved && subcmd == "build",
                    dev_trial,
                    verbose,
                    keep_intermediates,
                    cache_dir,
                    out_dir,
                    json_receipt,
                    checked_logic_dir: manifest.proof.checked_logic.as_ref().map(PathBuf::from),
                    logic_hashes_file: None,
                },
            )?;
            println!("{}", receipt.to_json().to_json_string());
            Ok(())
        }
        "check-lock" => {
            let manifest = Manifest::from_file(&manifest_path)?;
            let root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
            let lock_path = root.join("Rattle.lock");
            let lock = Lockfile::from_file(&lock_path)?;
            let tc = ResolvedToolchain::resolve(rattle_bin.as_deref(), antt_bin.as_deref())?;
            lock.verify_toolchain(&tc.rattle_sha256, tc.antt_sha256.as_deref())?;
            let tree_sha = hash_dir_tree(root)?;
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

fn next_val(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String> {
    args.next()
        .ok_or_else(|| Error::Config(format!("missing value for `{flag}`")))
}

fn print_usage() {
    println!(
        "rattle-build <build|prove|test|dev|check-lock|gc> [options]\n\
         Options:\n\
           --manifest-path <path>    Path to Rattle.toml (default: Rattle.toml)\n\
           --target <triple>         x86_64-linux | wasm32-unknown-unknown | wasm32-wasip1 | wasm64-unknown-unknown\n\
           --rattle-bin <path>       Override `rattle` executable\n\
           --antt-bin <path>         Override optional `antt` executable\n\
           --allow-unproved          Permit unproved `build --unproved` (forbidden in proved DAGs)\n\
           --frozen --offline        Offline/frozen build flags\n\
           --jobs <n>                Max concurrent jobs\n\
           --max-mem-mb <n>          Memory budget ceiling (decimal MB)\n\
           --cache-dir <path>        CAS directory (default: .rattle-cache)\n\
           --out-dir <path>          Output directory (default: target/rattle)\n\
           --json-receipt <path>     Write JSON receipt to file\n\
           --max-bytes <n>           GC byte target (default: 10 GiB)\n\
           --verbose                 Print executed commands\n\
           --keep-intermediates      Preserve `<output>.cache/` after run (never reused on proved runs)"
    );
}
