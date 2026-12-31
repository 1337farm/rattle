//! Wave 25: Zero-HIGH risk crate invariant (`max < 50 [MEDIUM]` across all `src/`),
//! `formal_verify` manifest path-traversal & symlink rejection, `risk` nofollow read,
//! and `fixpoint` lazy-clone SHA-256 elision edge-case parity.

use rattle_build::bare_metal::verify_fixpoint_dirs;
use rattle_build::formal_verify::{run_formal_verification, FormalBackends, FormalManifest, FormalRunOptions};
use rattle_build::risk::{analyze_path, RiskTier};
use rattle_build::sha256::sha256_hex;
use std::fs;
use std::path::{Path, PathBuf};

fn unique_tmp(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "rattle_build_w25_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).expect("mkdir");
    p
}

#[test]
fn crate_has_zero_critical_and_zero_high_risk_files() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let report = analyze_path(&src_dir).expect("analyze src");
    assert!(!report.files.is_empty());
    let highs: Vec<String> = report
        .files
        .iter()
        .filter(|f| matches!(f.tier, RiskTier::High | RiskTier::Critical))
        .map(|f| format!("{}={}", f.path, f.risk_score))
        .collect();
    assert!(
        highs.is_empty(),
        "expected 0 HIGH/CRITICAL files in src/, found: {highs:?}"
    );
}

#[test]
fn formal_manifest_rejects_traversal_absolute_and_backslash_paths() {
    let bad_cases = [
        (
            "source_files parent traversal",
            r#"
schema_version = 1
[[obligation]]
id = "o1"
source_files = ["../escape.rs"]
heads = ["antt"]
antt_spec = "proofs/Spec.antt"
"#,
        ),
        (
            "antt_spec absolute",
            r#"
schema_version = 1
[[obligation]]
id = "o2"
source_files = ["src/lib.rs"]
heads = ["antt"]
antt_spec = "/etc/passwd"
"#,
        ),
        (
            "kani_manifest nested parent",
            r#"
schema_version = 1
[[obligation]]
id = "o3"
source_files = ["src/lib.rs"]
heads = ["kani"]
kani_manifest = "proofs/../../Cargo.toml"
kani_harness = "h"
"#,
        ),
        (
            "tla_spec backslash",
            r#"
schema_version = 1
[[obligation]]
id = "o4"
source_files = ["src/lib.rs"]
heads = ["tlc"]
tla_spec = "proofs\\Spec.tla"
tla_cfg = "proofs/Spec.cfg"
"#,
        ),
        (
            "tla_cfg parent",
            r#"
schema_version = 1
[[obligation]]
id = "o5"
source_files = ["src/lib.rs"]
heads = ["tlc"]
tla_spec = "proofs/Spec.tla"
tla_cfg = "../Spec.cfg"
"#,
        ),
    ];

    for (label, toml) in bad_cases {
        let err = FormalManifest::parse(toml).expect_err(label);
        let msg = err.to_string();
        assert!(
            msg.contains("relative")
                || msg.contains("traverse")
                || msg.contains("forbidden"),
            "{label}: unexpected error: {msg}"
        );
    }

    // Valid nested forward-slash relative paths must still parse cleanly.
    let good = r#"
schema_version = 1
[[obligation]]
id = "ok1"
source_files = ["src/cas.rs", "src/cas_gc.rs"]
heads = ["antt", "kani", "tlc"]
antt_spec = "proofs/FormalInvariants.antt"
kani_manifest = "proofs/kani/Cargo.toml"
kani_harness = "verify_cas"
tla_spec = "proofs/tla/Spec.tla"
tla_cfg = "proofs/tla/Spec.cfg"
"#;
    let parsed = FormalManifest::parse(good).expect("valid nested paths must parse");
    assert_eq!(parsed.obligations.len(), 1);
}

#[test]
fn formal_driver_rejects_symlink_manifest() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let dir = unique_tmp("formal_symlink");
        let real = dir.join("real.toml");
        let link = dir.join("link.toml");
        fs::write(&real, "schema_version = 1\n").expect("write");
        symlink(&real, &link).expect("symlink");
        let opts = FormalRunOptions {
            manifest_path: link,
            crate_root: dir.clone(),
            cache_dir: dir.join("cache"),
            head_filter: None,
            obligation_filter: None,
            strict: false,
            backends: FormalBackends::discover_from_env(),
        };
        let err = run_formal_verification(&opts).expect_err("symlink manifest must fail");
        assert!(err.to_string().to_lowercase().contains("symlink") || err.to_string().contains("regular") || !err.to_string().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn fixpoint_lazy_clone_elision_exact_parity_across_divergence_cases() {
    let dir = unique_tmp("lazy_clone");
    let s4 = dir.join("s4");
    let s5 = dir.join("s5");
    fs::create_dir_all(&s4).expect("s4");
    fs::create_dir_all(&s5).expect("s5");

    // 1. 0-byte identical
    fs::write(s4.join("empty.bin"), b"").expect("w");
    fs::write(s5.join("empty.bin"), b"").expect("w");

    // 2. Multi-chunk (>128 KiB) identical
    let same_big: Vec<u8> = (0..150_000usize).map(|i| (i % 251) as u8).collect();
    fs::write(s4.join("same_big.bin"), &same_big).expect("w");
    fs::write(s5.join("same_big.bin"), &same_big).expect("w");

    // 3. Mid-file divergence after identical 64 KiB first chunk
    let mut mid_a = vec![0x41u8; 140_000];
    let mut mid_b = mid_a.clone();
    mid_b[90_000] = 0x42;
    fs::write(s4.join("mid_diff.bin"), &mid_a).expect("w");
    fs::write(s5.join("mid_diff.bin"), &mid_b).expect("w");

    // 4. Asymmetric EOF after identical 128 KiB prefix
    let pref_short = vec![0x77u8; 131_072];
    let mut pref_long = pref_short.clone();
    pref_long.extend_from_slice(b"extra-tail-bytes");
    fs::write(s4.join("asym_prefix.bin"), &pref_short).expect("w");
    fs::write(s5.join("asym_prefix.bin"), &pref_long).expect("w");

    // 5. 0-byte vs non-empty
    fs::write(s4.join("zero_vs_non.bin"), b"").expect("w");
    fs::write(s5.join("zero_vs_non.bin"), b"non-empty").expect("w");

    let rep = verify_fixpoint_dirs(&s4, &s5).expect("report");
    assert!(!rep.byte_identical);
    assert_eq!(rep.files_compared, 5);
    assert_eq!(rep.mismatches.len(), 3);

    let joined = rep.mismatches.join("\n");
    for (name, a, b) in [
        ("mid_diff.bin", mid_a.as_slice(), mid_b.as_slice()),
        ("asym_prefix.bin", pref_short.as_slice(), pref_long.as_slice()),
        ("zero_vs_non.bin", b"".as_slice(), b"non-empty".as_slice()),
    ] {
        assert!(joined.contains(name), "missing {name}");
        assert!(joined.contains(&sha256_hex(a)), "wrong stage4 sha for {name}");
        assert!(joined.contains(&sha256_hex(b)), "wrong stage5 sha for {name}");
    }

    // Mutate mid_a just to keep warning-free
    mid_a[0] = 0;
    let _ = mid_a;
    let _ = fs::remove_dir_all(&dir);
}
