//! End-to-end integration tests for `checked_release_mode = record | take`
//! backed by pure-`std` `checked_tar` (`rattle/bazel/checked.sh` parity).

use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::target::TargetTriple;
use rattle_build::toolchain::ResolvedToolchain;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rattle-build-checked-{tag}-{}-{}",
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

#[test]
fn checked_release_record_then_take_and_tamper_rejection() {
    let dir = temp_dir("e2e");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();

    let checked_dir = dir.join("checked");
    fs::create_dir_all(&checked_dir).unwrap();

    let mock = dir.join("mock_rattle.sh");
    let flag_file = dir.join("rattle_called");
    write_executable(
        &mock,
        &format!(
            r#"#!/bin/sh
set -eu
echo called >> "{}"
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
  printf 'recorded:%s\n' "$step" > "$out"
fi
"#,
            flag_file.display()
        ),
    );
    let tc = ResolvedToolchain::resolve(Some(&mock), None).unwrap();

    let rec_manifest_path = dir.join("Record.toml");
    fs::write(
        &rec_manifest_path,
        r#"
[package]
name = "chk-app"
crate_name = "chk_app"
kind = "bin"

[proof]
checked_release_mode = "record"
"#,
    )
    .unwrap();
    let rec_manifest = Manifest::from_file(&rec_manifest_path).unwrap();

    let take_manifest_path = dir.join("Take.toml");
    fs::write(
        &take_manifest_path,
        r#"
[package]
name = "chk-app"
crate_name = "chk_app"
kind = "bin"

[proof]
checked_release_mode = "take"
"#,
    )
    .unwrap();
    let take_manifest = Manifest::from_file(&take_manifest_path).unwrap();

    // 1. Without RATTLE_CHECKED_DIR, take must fail closed.
    std::env::remove_var("RATTLE_CHECKED_DIR");
    let err = run_crate_pipeline(
        &take_manifest,
        &tc,
        &BuildOptions {
            manifest_path: take_manifest_path.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas0"),
            out_dir: dir.join("out0"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    )
    .expect_err("take without RATTLE_CHECKED_DIR must fail closed");
    assert!(err.to_string().contains("RATTLE_CHECKED_DIR"));

    // 2. Record mode runs rattle and writes deterministic `<key>.tar`.
    std::env::set_var("RATTLE_CHECKED_DIR", &checked_dir);
    let rec = run_crate_pipeline(
        &rec_manifest,
        &tc,
        &BuildOptions {
            manifest_path: rec_manifest_path.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas_rec"),
            out_dir: dir.join("out_shared"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    )
    .expect("record mode must succeed");
    assert!(flag_file.is_file());
    let tars: Vec<_> = fs::read_dir(&checked_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("tar"))
        .collect();
    assert_eq!(tars.len(), 1, "expected exactly one recorded .tar");

    // 3. Take mode extracts exact artifact WITHOUT invoking rattle!
    let _ = fs::remove_file(&flag_file);
    let _ = fs::remove_dir_all(dir.join("out_shared"));
    let taken = run_crate_pipeline(
        &take_manifest,
        &tc,
        &BuildOptions {
            manifest_path: take_manifest_path.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas_take"),
            out_dir: dir.join("out_shared"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    )
    .expect("take mode must extract recorded artifact without invoking rattle");
    assert!(!flag_file.exists(), "take mode must NOT invoke rattle");
    assert_eq!(taken.artifact_sha256, rec.artifact_sha256);

    // 4. Tampering with the tar archive must fail closed on take.
    let mut bad = fs::read(&tars[0]).unwrap();
    if let Some(b) = bad.first_mut() {
        *b ^= 0xFF;
    }
    fs::write(&tars[0], bad).unwrap();
    let tamper_err = run_crate_pipeline(
        &take_manifest,
        &tc,
        &BuildOptions {
            manifest_path: take_manifest_path.clone(),
            target: TargetTriple::X86_64Linux,
            allow_unproved: false,
            dev_trial: false,
            verbose: false,
            keep_intermediates: false,
            cache_dir: dir.join("cas_tamper"),
            out_dir: dir.join("out_shared"),
            json_receipt: None,
            checked_logic_dir: None,
            logic_hashes_file: None,
            jobs: Some(1),
            max_mem_mb: Some(2048),
            dep_digests: BTreeMap::new(),
        },
    );
    std::env::remove_var("RATTLE_CHECKED_DIR");
    assert!(tamper_err.is_err(), "tampered checked tar must fail closed");

    let _ = fs::remove_dir_all(&dir);
}
