//! Wave 5 integration tests: `Bin` verdict `--linked` input, `--allow-unproved` policy
//! rejection on `prove`/`dev`, `--jobs` thread clamping, TOCTOU `InputSnapshot` additions
//! and `lemmas/` mutation detection, and dangling-symlink `wipe_sidecar_cache`.

use rattle_build::fs_safe::InputSnapshot;
use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::steps::wipe_sidecar_cache;
use rattle_build::target::TargetTriple;
use rattle_build::toolchain::ResolvedToolchain;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rattle-build-w5-{tag}-{}-{}",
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

/// Mock `rattle` that logs every invocation and enforces that `verdict --linked <path>`
/// actually exists on disk!
fn make_strict_mock_rattle(dir: &Path, log_path: &Path) -> PathBuf {
    let p = dir.join("mock_rattle_strict.sh");
    let body = format!(
        r#"#!/bin/sh
set -eu
echo "$@" >> "{log}"
step="$1"
shift
out=""
linked=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift 2 ;;
    --linked) linked="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ "$step" = "verdict" ]; then
  if [ -z "$linked" ] || [ ! -f "$linked" ]; then
    echo "error: verdict --linked target missing: $linked" >&2
    exit 1
  fi
fi
if [ -n "$out" ]; then
  mkdir -p "$(dirname "$out")"
  printf '%s:%s\n' "$step" "$linked" > "$out"
fi
"#,
        log = log_path.display()
    );
    write_executable(&p, &body);
    p
}

#[test]
fn w5_bin_verdict_links_existing_theorem_and_clamps_jobs_threads() {
    let dir = temp_dir("bin_verdict_jobs");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    let manifest_path = dir.join("Rattle.toml");
    let toml = r#"
[package]
name = "w5-app"
crate_name = "w5_app"
kind = "bin"
"#;
    fs::write(&manifest_path, toml).unwrap();

    let log_path = dir.join("rattle.log");
    let mock = make_strict_mock_rattle(&dir, &log_path);
    let tc = ResolvedToolchain::resolve(Some(&mock), None).unwrap();
    let manifest = Manifest::from_file(&manifest_path).unwrap();

    let receipt = run_crate_pipeline(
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
            jobs: Some(2),
            max_mem_mb: Some(2048),
        dep_digests: std::collections::BTreeMap::new(),
        },
    )
    .expect("Bin crate verdict must link against existing .theorem (not missing .typed)");
    assert!(!receipt.cas_hit);

    let log = fs::read_to_string(&log_path).unwrap();
    // Verify `verdict` received `.theorem` and NOT `.typed`
    let verdict_line = log
        .lines()
        .find(|l| l.starts_with("verdict "))
        .expect("verdict logged");
    assert!(
        verdict_line.contains("w5_app.theorem"),
        "expected .theorem in verdict args, got: {verdict_line}"
    );
    assert!(
        !verdict_line.contains("w5_app.typed"),
        "Bin crate must not pass missing .typed: {verdict_line}"
    );
    // Verify `--jobs 2` clamped `--threads` to `2` on proving steps
    for line in log.lines() {
        if line.contains("--threads") {
            assert!(
                line.contains("--threads 2"),
                "expected --threads 2 with --jobs 2, got: {line}"
            );
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w5_cli_rejects_allow_unproved_on_prove_and_dev() {
    let bin = env!("CARGO_BIN_EXE_rattle-build");
    let dir = temp_dir("policy_allow_unproved");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    let manifest_path = dir.join("Rattle.toml");
    fs::write(
        &manifest_path,
        "[package]\nname = \"p\"\ncrate_name = \"p\"\nkind = \"lib\"\n",
    )
    .unwrap();

    for subcmd in ["prove", "dev"] {
        let out = Command::new(bin)
            .args([
                subcmd,
                "--allow-unproved",
                "--manifest-path",
                manifest_path.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(3),
            "{subcmd} --allow-unproved must exit with Policy code 3, stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w5_input_snapshot_catches_lemmas_mutation_and_added_file() {
    let dir = temp_dir("snapshot_toctou");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("lemmas")).unwrap();
    fs::write(dir.join("src/lib.rs"), "pub fn x() {}\n").unwrap();
    fs::write(dir.join("lemmas/base.antt"), "lemma base : True\n").unwrap();

    let snap = InputSnapshot::capture(&[dir.join("src"), dir.join("lemmas")]).unwrap();
    assert!(snap.check_unedited().is_ok());

    // Newly added file must be caught
    fs::write(dir.join("src/sneaky.rs"), "pub fn y() {}\n").unwrap();
    let err_add = snap.check_unedited().unwrap_err();
    assert!(err_add.to_string().contains("added"), "err={err_add}");
    fs::remove_file(dir.join("src/sneaky.rs")).unwrap();
    assert!(snap.check_unedited().is_ok());

    // Mutated lemma file must be caught
    fs::write(dir.join("lemmas/base.antt"), "lemma base : False\n").unwrap();
    let err_mut = snap.check_unedited().unwrap_err();
    assert!(err_mut.to_string().contains("mutated"), "err={err_mut}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn w5_wipe_sidecar_cache_unlinks_dangling_symlink() {
    let dir = temp_dir("dangling_cache");
    let out_file = dir.join("foo.theorem");
    let cache_link = dir.join("foo.theorem.cache");
    std::os::unix::fs::symlink(dir.join("nonexistent_target"), &cache_link).unwrap();
    assert!(fs::symlink_metadata(&cache_link).is_ok());

    wipe_sidecar_cache(&out_file).unwrap();
    assert!(
        fs::symlink_metadata(&cache_link).is_err(),
        "dangling symlink sidecar cache must be unlinked"
    );
    let _ = fs::remove_dir_all(&dir);
}
