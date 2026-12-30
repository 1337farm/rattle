//! Wave 19: Integration tests for Option C 3-headed formal verification driver
//! (`src/formal_verify.rs`, `proofs/manifest.toml`, `rattle-build verify-formal`).

use rattle_build::error::Error;
use rattle_build::formal_verify::{
    run_formal_verification, FormalBackends, FormalHead, FormalManifest, FormalRunOptions,
    FormalStatus,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w19-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod script");
    }
}

#[test]
fn parses_repo_proofs_manifest_with_all_eight_obligations() {
    let raw = fs::read_to_string("proofs/manifest.toml").expect("read proofs/manifest.toml");
    let m = FormalManifest::parse(&raw).expect("parse proofs/manifest.toml");
    assert_eq!(m.schema_version, 1);
    assert_eq!(m.obligations.len(), 8);
    let ids: Vec<&str> = m.obligations.iter().map(|o| o.id.as_str()).collect();
    for expected in [
        "cas_key_injectivity",
        "workspace_dag",
        "resource_budget",
        "host_facts_tier",
        "cutoff_noninterference",
        "unproved_taint_monotonicity",
        "op_debug_invariants",
        "risk_model_bounds",
    ] {
        assert!(ids.contains(&expected), "missing obligation `{expected}`");
    }
}

#[test]
fn missing_backends_report_env_gate_and_strict_fails_closed() {
    let dir = mk_tmp("missing");
    let opts = FormalRunOptions {
        crate_root: PathBuf::from("."),
        manifest_path: PathBuf::from("proofs/manifest.toml"),
        cache_dir: dir.join("cache"),
        head_filter: None,
        obligation_filter: Some("resource_budget".to_string()),
        strict: false,
        backends: FormalBackends {
            antt_bin: None,
            kani_bin: None,
            java_bin: None,
            tla2tools_jar: None,
        },
    };
    let receipt = run_formal_verification(&opts).expect("non-strict run");
    assert!(!receipt.overall_complete);
    assert_eq!(receipt.skipped_env_gate, 3);
    assert_eq!(receipt.passed, 0);

    let mut strict_opts = opts;
    strict_opts.strict = true;
    assert!(matches!(
        run_formal_verification(&strict_opts),
        Err(Error::Policy(_))
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn three_heads_execute_cache_invalidate_reject_holes_and_timeout() {
    let dir = mk_tmp("stubs");
    fs::create_dir_all(dir.join("src")).expect("mkdir src");
    fs::create_dir_all(dir.join("proofs/kani")).expect("mkdir kani");
    fs::create_dir_all(dir.join("proofs/tla")).expect("mkdir tla");

    fs::write(dir.join("src/mod.rs"), "pub fn ok() {}\n").expect("write src");
    fs::write(dir.join("proofs/Spec.antt"), "-- draft\n").expect("write antt");
    fs::write(dir.join("proofs/kani/Cargo.toml"), "[package]\nname=\"k\"\n").expect("write kani");
    fs::write(dir.join("proofs/tla/Spec.tla"), "---- MODULE Spec ----\n====\n").expect("write tla");
    fs::write(dir.join("proofs/tla/Spec.cfg"), "INIT Init\n").expect("write cfg");
    fs::write(dir.join("tla2tools.jar"), b"fake-jar-bytes").expect("write jar");

    let manifest_path = dir.join("proofs/manifest.toml");
    fs::write(
        &manifest_path,
        r#"
schema_version = 1

[[obligation]]
id = "demo_inv"
source_files = ["src/mod.rs"]
heads = ["antt", "kani", "tlc"]
antt_spec = "proofs/Spec.antt"
kani_manifest = "proofs/kani/Cargo.toml"
kani_harness = "h_demo"
kani_unwind = 4
tla_spec = "proofs/tla/Spec.tla"
tla_cfg = "proofs/tla/Spec.cfg"
timeout_secs = 2
mem_mb = 256
"#,
    )
    .expect("write manifest");

    let ok_bin = dir.join("ok_checker.sh");
    write_exec(&ok_bin, "#!/bin/sh\nexit 0\n");

    let opts = FormalRunOptions {
        crate_root: dir.clone(),
        manifest_path: manifest_path.clone(),
        cache_dir: dir.join("cache"),
        head_filter: None,
        obligation_filter: None,
        strict: true,
        backends: FormalBackends {
            antt_bin: Some(ok_bin.clone()),
            kani_bin: Some(ok_bin.clone()),
            java_bin: Some(ok_bin.clone()),
            tla2tools_jar: Some(dir.join("tla2tools.jar")),
        },
    };

    // 1. Cold run: all 3 heads pass with distinct guarantee levels.
    let r1 = run_formal_verification(&opts).expect("cold run");
    assert!(r1.overall_complete);
    assert_eq!(r1.passed, 3);
    assert_eq!(r1.cached, 0);
    assert_eq!(r1.results[0].guarantee_level, "unbounded-proof");
    assert_eq!(r1.results[0].proof_holes, Some(0));
    assert_eq!(r1.results[1].guarantee_level, "bounded-model-check");
    assert_eq!(r1.results[1].proof_holes, None);
    assert_eq!(r1.results[2].guarantee_level, "finite-state-model");

    // 2. Warm run: all 3 heads hit formal CAS cache.
    let r2 = run_formal_verification(&opts).expect("warm run");
    assert!(r2.overall_complete);
    assert_eq!(r2.cached, 3);
    assert_eq!(r2.passed, 0);

    // 3. Mutating source file invalidates cache on all 3 heads.
    fs::write(dir.join("src/mod.rs"), "pub fn ok() { let _ = 1; }\n").expect("mutate src");
    let r3 = run_formal_verification(&opts).expect("invalidated run");
    assert_eq!(r3.passed, 3);
    assert_eq!(r3.cached, 0);

    // 4. AnTT stub printing `sorry` even with exit 0 MUST fail closed and never cache.
    let hole_bin = dir.join("hole_antt.sh");
    write_exec(&hole_bin, "#!/bin/sh\necho 'warning: sorry hole' >&2\nexit 0\n");
    let mut hole_opts = opts.clone();
    hole_opts.head_filter = Some(FormalHead::Antt);
    hole_opts.strict = false;
    hole_opts.backends.antt_bin = Some(hole_bin);
    let r4 = run_formal_verification(&hole_opts).expect("hole run");
    assert!(!r4.overall_complete);
    assert_eq!(r4.failed, 1);
    assert_eq!(r4.results[0].status, FormalStatus::Failed);
    assert_eq!(r4.results[0].proof_holes, Some(1));

    // 5. Hanging backend times out cleanly and never caches.
    let hang_bin = dir.join("hang.sh");
    write_exec(&hang_bin, "#!/bin/sh\nsleep 30\n");
    let mut hang_opts = opts;
    hang_opts.head_filter = Some(FormalHead::Kani);
    hang_opts.strict = false;
    hang_opts.backends.kani_bin = Some(hang_bin);
    let r5 = run_formal_verification(&hang_opts).expect("timeout run");
    assert!(!r5.overall_complete);
    assert_eq!(r5.timed_out, 1);
    assert_eq!(r5.results[0].status, FormalStatus::TimedOut);

    let _ = fs::remove_dir_all(&dir);
}
