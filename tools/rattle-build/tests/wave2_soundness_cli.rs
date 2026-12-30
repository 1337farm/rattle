//! Wave 1 & Wave 2 CLI and negative soundness verification tests.

use rattle_build::cas::CasKeyInputs;
use rattle_build::error::Error;
use rattle_build::fs_safe::random_hex_16;
use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::sha256::sha256_hex;
use rattle_build::steps::{wipe_sidecar_cache, RattleStep};
use rattle_build::target::{TargetTriple, VerificationTier};
use rattle_build::toolchain::{probe_fork_hooks, ResolvedToolchain};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn mk_tmp(prefix: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rb-w2-{prefix}-{}", random_hex_16()));
    fs::create_dir_all(&p).expect("mkdir tmp");
    p
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    let mut perms = fs::metadata(path).expect("stat").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).expect("chmod");
}

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_rattle-build")
}

fn make_mock_rattle(dir: &Path) -> PathBuf {
    let script = r#"#!/bin/sh
set -eu
if [ "${1:-}" = "--help" ]; then
  echo "usage: rattle <step>"
  echo "  contract-list"
  echo "  --recipe <path>"
  exit 0
fi
step="$1"
shift
out=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift 2 ;;
    --codegen-output) printf "rtc" > "$2"; shift 2 ;;
    --export-output) printf "rtg" > "$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ -n "$out" ]; then
  if [ "$step" = "contracts" ] || [ "$step" = "theorem" ] || [ "$step" = "typing" ] || [ "$step" = "verdict" ]; then
    if [ -e "$out.cache" ]; then
      echo "DIRTY_CACHE_DETECTED" >&2
      exit 99
    fi
  fi
  printf "artifact:%s" "$step" > "$out"
fi
exit 0
"#;
    let p = dir.join("mock-rattle");
    write_exec(&p, script);
    p
}

#[test]
fn w1_cli_init_lock_check_lock_gc_and_invalid_limits() {
    let dir = mk_tmp("cli-lock");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(dir.join("src/main.rt"), "fn main() {}\n").expect("main.rt");
    let manifest = dir.join("Rattle.toml");
    fs::write(&manifest, "[package]\nname = \"demo\"\nkind = \"bin\"\n").expect("manifest");
    let mock = make_mock_rattle(&dir);

    // init-lock with --pin-toolchain must succeed and NEVER emit driver_bin_sha256
    let init = Command::new(bin_path())
        .args(["init-lock", "--manifest-path"])
        .arg(&manifest)
        .args(["--rattle-bin"])
        .arg(&mock)
        .arg("--pin-toolchain")
        .output()
        .expect("init-lock");
    assert!(init.status.success(), "stderr: {}", String::from_utf8_lossy(&init.stderr));
    let lock_text = fs::read_to_string(dir.join("Rattle.lock")).expect("read lock");
    assert!(!lock_text.contains("driver_bin_sha256"));
    assert!(lock_text.contains("rattle_bin_sha256"));

    // check-lock must pass on clean tree
    let ok = Command::new(bin_path())
        .args(["check-lock", "--manifest-path"])
        .arg(&manifest)
        .args(["--rattle-bin"])
        .arg(&mock)
        .output()
        .expect("check-lock");
    assert!(ok.status.success(), "stderr: {}", String::from_utf8_lossy(&ok.stderr));

    // W2.4a: tamper source file -> check-lock MUST reject
    fs::write(dir.join("src/main.rt"), "fn main() { /* tampered */ }\n").expect("tamper");
    let bad_tree = Command::new(bin_path())
        .args(["check-lock", "--manifest-path"])
        .arg(&manifest)
        .args(["--rattle-bin"])
        .arg(&mock)
        .output()
        .expect("check-lock bad tree");
    assert!(!bad_tree.status.success());

    // Restore source and tamper rattle binary -> check-lock MUST reject
    fs::write(dir.join("src/main.rt"), "fn main() {}\n").expect("restore");
    let alt_rattle = dir.join("alt-rattle");
    write_exec(&alt_rattle, "#!/bin/sh\nexit 0\n");
    let bad_bin = Command::new(bin_path())
        .args(["check-lock", "--manifest-path"])
        .arg(&manifest)
        .args(["--rattle-bin"])
        .arg(&alt_rattle)
        .output()
        .expect("check-lock bad bin");
    assert!(!bad_bin.status.success());

    // Invalid --jobs 0 and --max-mem-mb 0 must fail cleanly
    let bad_jobs = Command::new(bin_path())
        .args(["build", "--jobs", "0"])
        .output()
        .expect("bad jobs");
    assert!(!bad_jobs.status.success());
    let bad_mem = Command::new(bin_path())
        .args(["build", "--max-mem-mb", "0"])
        .output()
        .expect("bad mem");
    assert!(!bad_mem.status.success());

    // gc runs cleanly on empty cache dir
    let gc = Command::new(bin_path())
        .args(["gc", "--cache-dir"])
        .arg(dir.join("cache"))
        .args(["--max-bytes", "1024"])
        .output()
        .expect("gc");
    assert!(gc.status.success());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w2_unproved_modules_taint_blocks_proved_dag() {
    let dir = mk_tmp("unproved-taint");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(dir.join("src/lib.rt"), "pub fn x() {}\n").expect("lib.rt");
    let mock = make_mock_rattle(&dir);
    let tc = ResolvedToolchain::resolve(Some(&mock), None).expect("tc");
    let manifest = Manifest::parse(
        r#"
[package]
name = "tainted"
kind = "lib"
[build]
unproved_modules = ["ffi_shim"]
"#,
    )
    .expect("manifest");

    let mut opts = BuildOptions {
        manifest_path: dir.join("Rattle.toml"),
        target: TargetTriple::X86_64Linux,
        allow_unproved: false,
        dev_trial: false,
        verbose: false,
        keep_intermediates: false,
        cache_dir: dir.join("cache"),
        out_dir: dir.join("out"),
        json_receipt: None,
        checked_logic_dir: None,
        logic_hashes_file: None,
        jobs: None,
        max_mem_mb: None,
        dep_digests: std::collections::BTreeMap::new(),
    };

    let err = run_crate_pipeline(&manifest, &tc, &opts).expect_err("must reject tainted proved DAG");
    assert!(matches!(err, Error::Policy(_)));

    opts.allow_unproved = true;
    let ok = run_crate_pipeline(&manifest, &tc, &opts).expect("allow_unproved build ok");
    assert_eq!(ok.verification_tier, VerificationTier::Unproved);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w2_tests_vs_sliced_lib_cas_isolation() {
    let base = |crate_name: &str, sliced: bool| CasKeyInputs {
        step: RattleStep::Theorem,
        target_triple: TargetTriple::X86_64Linux,
        host_facts: TargetTriple::X86_64Linux.default_host_facts(),
        rattle_bin_sha256: sha256_hex(b"rattle"),
        antt_bin_sha256: None,
        driver_bin_sha256: sha256_hex(b"driver"),
        host_syscall_table_sha256: sha256_hex(b"syscalls"),
        plugin_bin_sha256s: vec![],
        checked_logic_tree_sha256: sha256_hex(b"logic"),
        logic_hashes_sha256: sha256_hex(b"lh"),
        package_name: "demo".to_string(),
        crate_name: crate_name.to_string(),
        uses_core: true,
        sliced,
        const_eval: false,
        needs_type_depth: None,
        debug_assertions: true,
        edition: None,
        features: vec![],
        axioms: vec![],
        logic_axioms: vec![],
        unproved_modules: vec![],
        limits: BTreeMap::new(),
        env: BTreeMap::new(),
        src_tree_sha256: sha256_hex(b"src"),
        specs_tree_sha256: sha256_hex(b"specs"),
        lemmas_tree_sha256: sha256_hex(b"lemmas"),
        proofs_tree_sha256: sha256_hex(b"proofs"),
        dep_digests: BTreeMap::new(),
        verification_tier: VerificationTier::VerifiedE2e,
    };

    let k_lib = base("demo", true).action_key();
    let k_tests = base("demo.tests", false).action_key();
    assert_ne!(k_lib, k_tests, "NAME.tests and sliced lib must have isolated CAS keys");
}

#[test]
fn w2_dirty_sidecar_cache_wiped_before_retry() {
    let dir = mk_tmp("dirty-cache");
    let out = dir.join("crate.rtt");
    let sidecar = dir.join("crate.rtt.cache");
    fs::create_dir_all(&sidecar).expect("mkdir sidecar");
    fs::write(sidecar.join("stale.bin"), b"stale").expect("write stale");

    wipe_sidecar_cache(&out).expect("wipe first");
    assert!(!sidecar.exists());

    // Simulate retry where stale cache reappears
    fs::create_dir_all(&sidecar).expect("mkdir sidecar retry");
    fs::write(sidecar.join("stale2.bin"), b"stale2").expect("write stale2");
    wipe_sidecar_cache(&out).expect("wipe retry");
    assert!(!sidecar.exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w2_strip_custom_without_rattle_sab_layout_rejected() {
    let dir = mk_tmp("sab-layout");
    let plug = dir.join("dummy-plugin");
    write_exec(&plug, "#!/bin/sh\nexit 0\n");
    let mir = dir.join("in.rtm");
    fs::write(&mir, b"mir").expect("mir");
    let out = dir.join("out.wasm");

    // 1. Manifest::parse auto-preserves `rattle_sab_layout` even if omitted
    let manifest = Manifest::parse(&format!(
        r#"
[package]
name = "wbad"
kind = "lib"
[target."wasm32-unknown-unknown"]
has_64bit_pointers = false
[[target."wasm32-unknown-unknown".plugin]]
executable = "{}"
strip_custom = true
preserve_custom_sections = ["custom_other"]
"#,
        plug.display()
    ))
    .expect("manifest");
    let parsed_plug = &manifest.targets[&TargetTriple::Wasm32UnknownUnknown].plugins[0];
    assert!(parsed_plug
        .preserve_custom_sections
        .iter()
        .any(|s| s == "rattle_sab_layout"));

    // 2. Direct plugin execution fails closed if `rattle_sab_layout` is absent
    let bad_spec = rattle_build::manifest::TargetPluginSpec {
        executable: plug.to_string_lossy().into_owned(),
        strip_custom: true,
        preserve_custom_sections: vec!["custom_other".to_string()],
    };
    let err = rattle_build::plugin::run_target_plugin(
        &bad_spec,
        TargetTriple::Wasm32UnknownUnknown,
        &TargetTriple::Wasm32UnknownUnknown.default_host_facts(),
        &mir,
        &out,
        &dir,
        false,
        false,
    )
    .expect_err("must require rattle_sab_layout");
    assert!(matches!(err, Error::Policy(_)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w3_probe_fork_hooks_and_migrate_bazel_cli() {
    let dir = mk_tmp("hooks-migrate");
    let mock = make_mock_rattle(&dir);
    let caps = probe_fork_hooks(&mock);
    assert!(caps.supports_contract_list);
    assert!(caps.supports_prove_recipe);

    let bazel = dir.join("BUILD.bazel");
    fs::write(
        &bazel,
        "rattle_library(\n    name = \"sample\",\n    uses_core = True,\n    sliced = True,\n)\n",
    )
    .expect("write bazel");
    let out = Command::new(bin_path())
        .args(["migrate-bazel"])
        .arg(&bazel)
        .output()
        .expect("migrate-bazel");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("name = \"sample\""));
    assert!(stdout.contains("kind = \"lib\""));

    let _ = fs::remove_dir_all(&dir);
}
