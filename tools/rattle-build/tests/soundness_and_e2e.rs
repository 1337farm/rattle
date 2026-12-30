//! End-to-end positive smoke tests and mandatory negative soundness tests
//! for `tools/rattle-build/` (RFC `1337farm/rattle#2`).

use rattle_build::cas::{can_subsume_tests_result, CasKeyInputs, CasStore, LibraryCutoffTuple};
use rattle_build::error::Error;
use rattle_build::fs_safe::{assert_real_dir_tree, random_hex_16};
use rattle_build::lockfile::{LockedPackage, LockedToolchain, Lockfile};
use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::plugin::PluginReceipt;
use rattle_build::sha256::sha256_hex;
use rattle_build::steps::RattleStep;
use rattle_build::target::{TargetTriple, VerificationTier};
use rattle_build::test_runner::{run_single_test, TestEntry, TestOutcome};
use rattle_build::toolchain::{validate_antt_stdlib_dirs, ResolvedToolchain};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn mk_tmp(prefix: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rb-it-{prefix}-{}", random_hex_16()));
    fs::create_dir_all(&p).expect("mkdir tmp");
    p
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    let mut perms = fs::metadata(path).expect("stat").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).expect("chmod");
}

fn make_mock_rattle(dir: &Path, fail_step: Option<&str>) -> PathBuf {
    let fail = fail_step.unwrap_or("");
    let script = format!(
        r#"#!/bin/sh
set -eu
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
if [ "$step" = "{fail}" ]; then
  echo "simulated proof failure on $step" >&2
  exit 1
fi
if [ -n "$out" ]; then
  # For proved steps, assert no stale sidecar cache survived pre-run wipe
  if [ "$step" = "contracts" ] || [ "$step" = "theorem" ] || [ "$step" = "typing" ] || [ "$step" = "verdict" ]; then
    if [ -e "$out.cache" ]; then
      echo "DIRTY_CACHE_DETECTED" >&2
      exit 99
    fi
  fi
  printf "artifact:%s" "$step" > "$out"
fi
exit 0
"#
    );
    let p = dir.join("mock-rattle");
    write_exec(&p, &script);
    p
}

fn make_mock_wasm_plugin(dir: &Path, spoof_tier: &str) -> PathBuf {
    let script = format!(
        r#"#!/bin/sh
set -eu
mir=""; target=""; hf=""; out=""; receipt=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --mir) mir="$2"; shift 2 ;;
    --target) target="$2"; shift 2 ;;
    --host-facts) hf="$2"; shift 2 ;;
    --output) out="$2"; shift 2 ;;
    --receipt) receipt="$2"; shift 2 ;;
    *) shift ;;
  esac
done
printf "\000asm\001\000\000\000\000\022\021rattle_sab_layout" > "$out"
hf_sha=$(sha256sum "$hf" | awk '{{print $1}}')
mir_sha=$(sha256sum "$mir" | awk '{{print $1}}')
out_sha=$(sha256sum "$out" | awk '{{print $1}}')
plug_sha=$(sha256sum "$0" | awk '{{print $1}}')
printf '{{"schema_version":1,"target_triple":"%s","host_facts_sha256":"%s","axioms":[],"input_mir_sha256":"%s","output_wasm_sha256":"%s","plugin_bin_sha256":"%s","verification_tier":"%s","proof_holes":null}}\n' \
  "$target" "$hf_sha" "$mir_sha" "$out_sha" "$plug_sha" "{spoof_tier}" > "$receipt"
exit 0
"#
    );
    let p = dir.join(format!("mock-wasm-plugin-{spoof_tier}"));
    write_exec(&p, &script);
    p
}

fn base_cas_inputs(triple: TargetTriple, axioms: Vec<String>) -> CasKeyInputs {
    CasKeyInputs {
        step: RattleStep::Contracts,
        target_triple: triple,
        host_facts: triple.default_host_facts(),
        rattle_bin_sha256: sha256_hex(b"rattle"),
        antt_bin_sha256: None,
        driver_bin_sha256: sha256_hex(b"driver"),
        host_syscall_table_sha256: sha256_hex(b"syscalls"),
        plugin_bin_sha256s: vec![],
        checked_logic_tree_sha256: sha256_hex(b"logic"),
        logic_hashes_sha256: sha256_hex(b"lh"),
        package_name: "demo".to_string(),
        crate_name: "demo".to_string(),
        uses_core: true,
        sliced: true,
        const_eval: false,
        needs_type_depth: Some(2),
        debug_assertions: true,
        edition: None,
        features: vec![],
        axioms,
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
    }
}

#[test]
fn positive_linux_e2e_and_cas_hit() {
    let dir = mk_tmp("linux-e2e");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(dir.join("src/main.rt"), "fn main() {}\n").expect("main.rt");
    let manifest_path = dir.join("Rattle.toml");
    fs::write(
        &manifest_path,
        r#"
[package]
name = "hello-world"
kind = "bin"
"#,
    )
    .expect("toml");

    let mock = make_mock_rattle(&dir, None);
    let tc = ResolvedToolchain::resolve(Some(&mock), None).expect("tc");
    let manifest = Manifest::from_file(&manifest_path).expect("manifest");
    let opts = BuildOptions {
        manifest_path: manifest_path.clone(),
        target: TargetTriple::X86_64Linux,
        allow_unproved: false,
        dev_trial: false,
        verbose: false,
        keep_intermediates: false,
        cache_dir: dir.join("cache"),
        out_dir: dir.join("out"),
        json_receipt: Some(dir.join("receipt.json")),
        checked_logic_dir: None,
        logic_hashes_file: None,
        jobs: None,
        max_mem_mb: None,
        dep_digests: std::collections::BTreeMap::new(),
    };

    // Seed a dirty sidecar cache to verify it gets wiped BEFORE running theorem.
    fs::create_dir_all(dir.join("out/hello_world.theorem.cache")).expect("dirty");
    fs::write(dir.join("out/hello_world.theorem.cache/poison"), b"stale").expect("poison");

    let r1 = run_crate_pipeline(&manifest, &tc, &opts).expect("run 1");
    assert_eq!(r1.verification_tier, VerificationTier::VerifiedE2e);
    assert!(!r1.cas_hit);
    assert!(r1.artifact_path.is_file());
    assert!(dir.join("receipt.json").is_file());

    let r2 = run_crate_pipeline(&manifest, &tc, &opts).expect("run 2");
    assert!(r2.cas_hit);
    assert_eq!(r1.artifact_sha256, r2.artifact_sha256);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn positive_wasm_plugin_and_negative_verified_e2e_spoof() {
    let dir = mk_tmp("wasm-plugin");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(dir.join("src/lib.rt"), "pub fn f() -> u32 { 1 }\n").expect("lib.rt");
    let mock_rattle = make_mock_rattle(&dir, None);
    let ok_plugin = make_mock_wasm_plugin(&dir, "verified-mir-only");
    let spoof_plugin = make_mock_wasm_plugin(&dir, "verified-e2e");

    let manifest_ok = Manifest::parse(&format!(
        r#"
[package]
name = "wlib"
kind = "lib"
[target."wasm32-unknown-unknown"]
has_64bit_pointers = false
[[target."wasm32-unknown-unknown".plugin]]
executable = "{}"
strip_custom = true
"#,
        ok_plugin.display()
    ))
    .expect("manifest ok");

    let tc = ResolvedToolchain::resolve(Some(&mock_rattle), None).expect("tc");
    let opts = BuildOptions {
        manifest_path: dir.join("Rattle.toml"),
        target: TargetTriple::Wasm32UnknownUnknown,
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
    let r = run_crate_pipeline(&manifest_ok, &tc, &opts).expect("wasm build ok");
    assert_eq!(r.verification_tier, VerificationTier::VerifiedMirOnly);

    let manifest_spoof = Manifest::parse(&format!(
        r#"
[package]
name = "wlib_spoof"
kind = "lib"
[target."wasm32-unknown-unknown"]
has_64bit_pointers = false
[[target."wasm32-unknown-unknown".plugin]]
executable = "{}"
"#,
        spoof_plugin.display()
    ))
    .expect("manifest spoof");
    let err = run_crate_pipeline(&manifest_spoof, &tc, &opts).expect_err("must reject spoof");
    assert!(matches!(err, Error::Policy(_)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn negative_broken_proof_never_commits_to_cas() {
    let dir = mk_tmp("broken-proof");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(dir.join("src/main.rt"), "fn main() {}\n").expect("main.rt");
    let mock = make_mock_rattle(&dir, Some("theorem"));
    let tc = ResolvedToolchain::resolve(Some(&mock), None).expect("tc");
    let manifest = Manifest::parse("[package]\nname = \"bad\"\nkind = \"bin\"\n").expect("m");
    let opts = BuildOptions {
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

    let err = run_crate_pipeline(&manifest, &tc, &opts).expect_err("must fail");
    assert!(matches!(err, Error::RattleStepFailed { .. }));
    assert!(!err.is_cas_poisonable());
    assert!(!dir.join("cache/v1/actions").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn negative_cas_key_isolation_cutoff_and_subsumption() {
    let k_linux = base_cas_inputs(TargetTriple::X86_64Linux, vec![]).action_key();
    let k_w32 = base_cas_inputs(TargetTriple::Wasm32UnknownUnknown, vec![]).action_key();
    let k_w64 = base_cas_inputs(TargetTriple::Wasm64UnknownUnknown, vec![]).action_key();
    let k_axiom =
        base_cas_inputs(TargetTriple::X86_64Linux, vec!["Prim.Axiom.lem".into()]).action_key();

    assert_ne!(k_linux, k_w32);
    assert_ne!(k_w32, k_w64);
    assert_ne!(k_linux, k_axiom);

    // 6-file early-cutoff applies strictly to library steps, never verdict/object/link
    assert!(LibraryCutoffTuple::is_valid_for_step(RattleStep::Contracts));
    assert!(LibraryCutoffTuple::is_valid_for_step(RattleStep::Typing));
    assert!(!LibraryCutoffTuple::is_valid_for_step(RattleStep::Verdict));
    assert!(!LibraryCutoffTuple::is_valid_for_step(RattleStep::Object));
    assert!(!LibraryCutoffTuple::is_valid_for_step(RattleStep::Link));

    // tests=true (sliced=false) may never subsume a sliced=true production library
    assert!(!can_subsume_tests_result(
        true,
        &["core".into()],
        &[],
        false,
        &["core".into()],
        &[]
    ));
    assert!(can_subsume_tests_result(
        false,
        &["core".into()],
        &[],
        false,
        &["core".into()],
        &[]
    ));
}

#[test]
fn negative_antt_stdlib_symlink_and_local_io_vs_integrity() {
    let dir = mk_tmp("antt-sym");
    fs::create_dir_all(dir.join("lib")).expect("lib");
    fs::write(dir.join("real.antt"), b"theorem A : True\n").expect("real");
    std::os::unix::fs::symlink(dir.join("real.antt"), dir.join("lib/linked.antt")).expect("sym");
    assert!(validate_antt_stdlib_dirs(&dir).is_err());
    assert!(assert_real_dir_tree(&dir.join("lib")).is_err());

    assert!(Error::Integrity("bad".into()).is_cas_poisonable());
    assert!(!Error::LocalIo("disk full".into()).is_cas_poisonable());

    // Tampered Rattle.lock fails closed
    let lf = Lockfile {
        schema_version: 1,
        toolchain: LockedToolchain {
            rattle_bin_sha256: Some(sha256_hex(b"good")),
            antt_bin_sha256: None,
        },
        packages: vec![LockedPackage {
            name: "demo".into(),
            crate_name: "demo".into(),
            tree_sha256: sha256_hex(b"tree"),
            logic_hashes: vec![],
        }],
    };
    assert!(lf.verify_toolchain(&sha256_hex(b"evil"), None).is_err());

    // Plugin receipt rejects proof_holes > 0 for proved tier
    let h = sha256_hex(b"x");
    let bad_receipt = format!(
        r#"{{"schema_version":1,"target_triple":"wasm32-unknown-unknown","host_facts_sha256":"{h}","axioms":[],"input_mir_sha256":"{h}","output_wasm_sha256":"{h}","plugin_bin_sha256":"{h}","verification_tier":"verified-mir-only","proof_holes":1}}"#
    );
    assert!(PluginReceipt::parse_and_validate(
        &bad_receipt,
        TargetTriple::Wasm32UnknownUnknown,
        &h,
        &h,
        &h,
        &h,
        false
    )
    .is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn positive_cas_gc_and_test_runner_lazy_io_retry() {
    let dir = mk_tmp("gc-io");
    let cas = CasStore::new(&dir.join("cache"));
    let src = dir.join("blob.bin");
    fs::write(&src, vec![42u8; 4096]).expect("write");
    let key = sha256_hex(b"action-1");
    cas.keep(&key, &[("blob.bin".into(), src, false)]).expect("keep");
    let stats = cas.gc(10, Duration::from_secs(0)).expect("gc");
    assert_eq!(stats.actions_removed, 1);
    assert_eq!(stats.objects_removed, 1);

    let plain = dir.join("plain.sh");
    let io_h = dir.join("io.sh");
    write_exec(&plain, "#!/bin/sh\nexit 52\n");
    write_exec(&io_h, "#!/bin/sh\nexit 50\n");
    let entry = TestEntry {
        id: "7".into(),
        name: "io_case".into(),
        expected: "".into(),
        expected_hex_text: "".into(),
    };
    let outcome = run_single_test(
        &entry,
        &plain,
        Some(&io_h),
        &dir.join("tmp"),
        Duration::from_secs(5),
    )
    .expect("run");
    assert_eq!(
        outcome,
        TestOutcome::Passed {
            used_io_harness: true
        }
    );

    let _ = fs::remove_dir_all(&dir);
}
