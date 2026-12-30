//! Wave 10A tests:
//! - W10A.1: CLI `[workspace]` dispatch for `init-lock`, `check-lock`, `build`, and `prove`
//! - W10A.2: OS-coupled stdlib gating (`os`, `access`, `heap`, `std` forbidden on `wasm*`)

use rattle_build::error::Error;
use rattle_build::manifest::Manifest;
use rattle_build::pipeline::{run_crate_pipeline, BuildOptions};
use rattle_build::sha256::sha256_hex;
use rattle_build::stdlib::validate_stdlib_for_target;
use rattle_build::target::TargetTriple;
use rattle_build::toolchain::ResolvedToolchain;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w10a-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

fn make_mock_rattle(dir: &Path) -> PathBuf {
    let p = dir.join("mock-rattle");
    write_exec(
        &p,
        r#"#!/bin/sh
set -eu
out=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ -n "$out" ]; then
  mkdir -p "$(dirname "$out")"
  printf "rattle-ok:%s\n" "$(basename "$out")" > "$out"
fi
exit 0
"#,
    );
    p
}

#[test]
fn cli_workspace_init_check_and_build() {
    let dir = mk_tmp("ws-cli");
    fs::write(
        dir.join("Rattle.toml"),
        "[workspace]\nmembers = [\"lib_a\", \"app_b\"]\n",
    )
    .unwrap();
    fs::create_dir_all(dir.join("lib_a/src")).unwrap();
    fs::write(dir.join("lib_a/src/lib.rt"), "pub fn a() {}\n").unwrap();
    fs::write(
        dir.join("lib_a/Rattle.toml"),
        "[package]\nname = \"lib_a\"\nkind = \"lib\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.join("app_b/src")).unwrap();
    fs::write(dir.join("app_b/src/main.rt"), "fn main() {}\n").unwrap();
    fs::write(
        dir.join("app_b/Rattle.toml"),
        "[package]\nname = \"app_b\"\nkind = \"bin\"\n[dependencies]\nlib_a = { path = \"../lib_a\" }\n",
    )
    .unwrap();

    let mock_rattle = make_mock_rattle(&dir);
    let bin = env!("CARGO_BIN_EXE_rattle-build");

    // 1. init-lock --pin-toolchain across workspace members
    let init = Command::new(bin)
        .args([
            "init-lock",
            "--manifest-path",
            dir.join("Rattle.toml").to_str().unwrap(),
            "--rattle-bin",
            mock_rattle.to_str().unwrap(),
            "--pin-toolchain",
        ])
        .output()
        .expect("run init-lock");
    assert!(
        init.status.success(),
        "init-lock failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    assert!(dir.join("Rattle.lock").is_file());

    // 2. check-lock succeeds
    let check = Command::new(bin)
        .args([
            "check-lock",
            "--manifest-path",
            dir.join("Rattle.toml").to_str().unwrap(),
            "--rattle-bin",
            mock_rattle.to_str().unwrap(),
        ])
        .output()
        .expect("run check-lock");
    assert!(
        check.status.success(),
        "check-lock failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );

    // 3. prove --frozen builds the whole workspace DAG and prints JSON receipts
    let prove = Command::new(bin)
        .args([
            "prove",
            "--frozen",
            "--manifest-path",
            dir.join("Rattle.toml").to_str().unwrap(),
            "--rattle-bin",
            mock_rattle.to_str().unwrap(),
            "--cache-dir",
            dir.join("cache").to_str().unwrap(),
            "--out-dir",
            dir.join("out").to_str().unwrap(),
            "--jobs",
            "2",
        ])
        .output()
        .expect("run prove");
    assert!(
        prove.status.success(),
        "workspace prove failed: {}",
        String::from_utf8_lossy(&prove.stderr)
    );
    let stdout = String::from_utf8_lossy(&prove.stdout);
    assert!(stdout.contains("\"lib_a\""), "missing lib_a receipt: {stdout}");
    assert!(stdout.contains("\"app_b\""), "missing app_b receipt: {stdout}");

    // 4. Mutating a member invalidates check-lock
    fs::write(dir.join("lib_a/src/lib.rt"), "pub fn a() { let x = 1; }\n").unwrap();
    let bad_check = Command::new(bin)
        .args([
            "check-lock",
            "--manifest-path",
            dir.join("Rattle.toml").to_str().unwrap(),
            "--rattle-bin",
            mock_rattle.to_str().unwrap(),
        ])
        .output()
        .expect("run bad check-lock");
    assert!(!bad_check.status.success(), "mutated member must fail check-lock");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_os_coupled_stdlib_on_wasm() {
    let wasm_targets = [
        TargetTriple::Wasm32UnknownUnknown,
        TargetTriple::Wasm32Wasip1,
        TargetTriple::Wasm64UnknownUnknown,
    ];
    let empty = BTreeMap::new();
    for forbidden in ["os", "access", "heap", "std"] {
        for t in wasm_targets {
            let err = validate_stdlib_for_target(forbidden, &empty, t)
                .expect_err("OS-coupled crate must fail on wasm");
            assert!(matches!(err, Error::Policy(_)));

            let mut deps = BTreeMap::new();
            deps.insert(forbidden.to_string(), "0.1".to_string());
            let dep_err = validate_stdlib_for_target("my_app", &deps, t)
                .expect_err("dependency on OS-coupled crate must fail on wasm");
            assert!(matches!(dep_err, Error::Policy(_)));
        }
        assert!(validate_stdlib_for_target(forbidden, &empty, TargetTriple::X86_64Linux).is_ok());
    }

    for allowed in ["core", "global", "arena", "bump", "alloc"] {
        for t in wasm_targets {
            assert!(validate_stdlib_for_target(allowed, &empty, t).is_ok());
        }
    }

    // Also verify pipeline entry rejects `std` dependency on wasm32-unknown-unknown.
    let dir = mk_tmp("stdlib-pipe");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.rt"), "fn main() {}\n").unwrap();
    let mpath = dir.join("Rattle.toml");
    let toml = "[package]\nname = \"w\"\nkind = \"bin\"\n[dependencies]\nstd = \"0.1\"\n";
    fs::write(&mpath, toml).unwrap();
    let manifest = Manifest::parse(toml).unwrap();
    let tc = ResolvedToolchain {
        rattle_bin: make_mock_rattle(&dir),
        rattle_sha256: sha256_hex(b"r"),
        antt_bin: None,
        antt_sha256: None,
        driver_sha256: sha256_hex(b"d"),
        supports_contract_list: false,
    };
    let opts = BuildOptions {
        manifest_path: mpath,
        target: TargetTriple::Wasm32UnknownUnknown,
        cache_dir: dir.join("cache"),
        out_dir: dir.join("out"),
        allow_unproved: false,
        dev_trial: false,
        keep_intermediates: false,
        checked_logic_dir: None,
        logic_hashes_file: None,
        json_receipt: None,
        jobs: Some(1),
        max_mem_mb: Some(1024),
        dep_digests: BTreeMap::new(),
        verbose: false,
    };
    let err = run_crate_pipeline(&manifest, &tc, &opts).expect_err("must reject std on wasm");
    assert!(matches!(err, Error::Policy(_)));

    let _ = fs::remove_dir_all(&dir);
}
