//! Wave 10B integration tests: dead soundness hooks (`checked_release_mode` fail-closed,
//! `stage_checked_logic` on proved crates, `proofs/Impls.antt` forwarding, `typing --contracts`)
//! and full verified upstream `3237c1496` CLI flag emission + wall-clock timeout enforcement.

use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::steps::{emit_if_io_tests_flags, emit_logic_flag};
use rattle_build::target::TargetTriple;
use rattle_build::toolchain::ResolvedToolchain;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rattle-build-w10b-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    let mut p = fs::metadata(path).unwrap().permissions();
    p.set_mode(0o755);
    fs::set_permissions(path, p).unwrap();
}

fn make_logging_mock_rattle(dir: &Path, log_path: &Path) -> PathBuf {
    let p = dir.join("mock_rattle_w10b.sh");
    let body = format!(
        r#"#!/bin/sh
set -eu
echo "$@" >> "{log}"
step="$1"
shift
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ -n "$out" ]; then
  mkdir -p "$(dirname "$out")"
  printf 'ok:%s\n' "$step" > "$out"
fi
"#,
        log = log_path.display()
    );
    write_executable(&p, &body);
    p
}

#[test]
fn soundness_hooks_fire_on_proved_crates() {
    let dir = temp_dir("hooks");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("proofs")).unwrap();
    fs::write(dir.join("src/lib.rs"), "pub fn f() -> u64 { 1 }\n").unwrap();
    fs::write(dir.join("proofs/Impls.antt"), "def impl_ok := 1\n").unwrap();

    // 1. checked_release_mode = "take" MUST fail closed until bazel/checked.sh is pinned.
    let take_manifest = dir.join("Take.toml");
    fs::write(
        &take_manifest,
        r#"
[package]
name = "w10b-take"
crate_name = "w10b_take"
kind = "lib"

[proof]
checked_release_mode = "take"
"#,
    )
    .unwrap();
    let log_path = dir.join("rattle.log");
    let mock = make_logging_mock_rattle(&dir, &log_path);
    let tc = ResolvedToolchain::resolve(Some(&mock), None).unwrap();
    let manifest_take = Manifest::from_file(&take_manifest).unwrap();
    let err = run_crate_pipeline(
        &manifest_take,
        &tc,
        &BuildOptions {
            manifest_path: take_manifest.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas1"),
            out_dir: dir.join("out1"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    )
    .expect_err("checked_release_mode=take must fail closed");
    assert!(
        err.to_string().contains("checked_release_mode"),
        "unexpected error: {err}"
    );

    // 2. Proved Lib crate with checked_logic_dir stages writable copy and passes
    //    `--antt ../proofs/Impls.antt=...` to contracts and `--contracts` to typing.
    let cl_src = dir.join("cl_src");
    fs::create_dir_all(&cl_src).unwrap();
    fs::write(cl_src.join("base.antt"), "def base := 1\n").unwrap();
    // Make source read-only to confirm staging applies `u+w`.
    let mut ro = fs::metadata(cl_src.join("base.antt")).unwrap().permissions();
    ro.set_mode(0o444);
    fs::set_permissions(cl_src.join("base.antt"), ro).unwrap();

    let lib_manifest = dir.join("Rattle.toml");
    fs::write(
        &lib_manifest,
        r#"
[package]
name = "w10b-lib"
crate_name = "w10b_lib"
kind = "lib"
edition = "2021"

[build]
features = ["fast"]
debug_assertions = false
processor = "x86-64-v3"
"#,
    )
    .unwrap();
    let manifest_lib = Manifest::from_file(&lib_manifest).unwrap();
    let out_dir = dir.join("out2");
    let receipt = run_crate_pipeline(
        &manifest_lib,
        &tc,
        &BuildOptions {
            manifest_path: lib_manifest.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: true,
            cache_dir: dir.join("cas2"),
            out_dir: out_dir.clone(),
            json_receipt: None,
            checked_logic_dir: Some(cl_src.clone()),
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    )
    .expect("proved lib pipeline should succeed");
    assert!(!receipt.cas_hit);

    let staged_file = out_dir.join("w10b_lib.checked_logic/base.antt");
    assert!(staged_file.is_file(), "staged checked_logic missing");
    assert_ne!(
        fs::metadata(&staged_file).unwrap().permissions().mode() & 0o200,
        0,
        "staged checked_logic file must be user-writable"
    );

    let log = fs::read_to_string(&log_path).unwrap();
    let contracts_line = log
        .lines()
        .find(|l| l.starts_with("contracts "))
        .expect("contracts step logged");
    assert!(
        contracts_line.contains("--antt ../proofs/Impls.antt="),
        "expected proofs/Impls.antt forwarded to contracts: {contracts_line}"
    );
    let typing_line = log
        .lines()
        .find(|l| l.starts_with("typing "))
        .expect("typing step logged");
    assert!(
        typing_line.contains("--contracts "),
        "expected --contracts passed to typing: {typing_line}"
    );
    assert!(
        typing_line.contains("w10b_lib.contracts"),
        "expected w10b_lib.contracts passed to typing: {typing_line}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn emits_full_upstream_cli_flags_and_enforces_timeout() {
    let dir = temp_dir("flags_timeout");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();

    let manifest_path = dir.join("Rattle.toml");
    fs::write(
        &manifest_path,
        r#"
[package]
name = "w10b-bin"
crate_name = "w10b_bin"
kind = "bin"
edition = "2024"

[build]
features = ["alpha", "beta"]
debug_assertions = false
processor = "x86-64-v3"

[build.env]
MY_MODE = "strict"
"#,
    )
    .unwrap();
    let log_path = dir.join("rattle.log");
    let mock = make_logging_mock_rattle(&dir, &log_path);
    let tc = ResolvedToolchain::resolve(Some(&mock), None).unwrap();
    let manifest = Manifest::from_file(&manifest_path).unwrap();

    let _ = run_crate_pipeline(
        &manifest,
        &tc,
        &BuildOptions {
            manifest_path: manifest_path.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas"),
            out_dir: dir.join("out"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    )
    .expect("proved bin pipeline should succeed");

    let log = fs::read_to_string(&log_path).unwrap();
    let theorem_line = log
        .lines()
        .find(|l| l.starts_with("theorem "))
        .expect("theorem step logged");
    for needle in [
        "--feature w10b_bin/alpha",
        "--feature w10b_bin/beta",
        "--no-debug-assertions w10b_bin",
        "--edition w10b_bin/2024",
        "--env w10b_bin/MY_MODE=strict",
        "--processor x86-64-v3",
    ] {
        assert!(
            theorem_line.contains(needle),
            "expected `{needle}` in theorem args: {theorem_line}"
        );
    }

    assert_eq!(
        emit_if_io_tests_flags(&[PathBuf::from("a.rti")]),
        vec!["--if-io-tests", "a.rti"]
    );
    assert_eq!(
        emit_logic_flag("checked", Path::new("/tmp/logic")),
        vec!["--logic", "checked=/tmp/logic"]
    );

    // Timeout enforcement test via a sleeping mock rattle.
    let sleeper = dir.join("mock_sleep.sh");
    write_executable(&sleeper, "#!/bin/sh\nsleep 10\n");
    let tc_sleep = ResolvedToolchain::resolve(Some(&sleeper), None).unwrap();
    std::env::set_var("RATTLE_BUILD_STEP_TIMEOUT_SECS", "1");
    let timeout_res = run_crate_pipeline(
        &manifest,
        &tc_sleep,
        &BuildOptions {
            manifest_path: manifest_path.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas_timeout"),
            out_dir: dir.join("out_timeout"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    );
    std::env::remove_var("RATTLE_BUILD_STEP_TIMEOUT_SECS");
    let err = timeout_res.expect_err("sleeping step must time out");
    assert!(
        err.to_string().contains("timeout") || err.to_string().contains("124"),
        "expected timeout error, got: {err}"
    );

    let _ = fs::remove_dir_all(&dir);
}
