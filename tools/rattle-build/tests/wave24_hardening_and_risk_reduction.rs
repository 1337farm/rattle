//! Wave 24: Soundness & CLI hardening (`risk.rs` lexer-aware `#[cfg(test)]` & char literals,
//! `cutoff.rs` `verdict_still_required` + `u128` bps + `peak_rss_mb>0`, `cli_bare_metal.rs`
//! zero-flag rejection + `--json` + `memory-gate` full policy JSON + `open_regular_nofollow`),
//! `scheduler.rs`/`formal_verify.rs` risk reduction below 50 [MEDIUM], and `sha256` `compress_blocks`.

use rattle_build::bare_metal::ProofBudgetClass;
use rattle_build::cutoff::{estimate_cutoff_savings, parse_samples_kv, ProofUnitSample};
use rattle_build::risk::analyze_rust_source;
use rattle_build::sha256::{sha256_hex, Sha256};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn rattle_bin() -> &'static str {
    env!("CARGO_BIN_EXE_rattle-build")
}

fn unique_tmp(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "rattle_build_w24_{label}_{}_{}",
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
fn risk_lexer_handles_cfg_test_raw_strings_forward_mod_array_semicolon_and_char_escapes() {
    // 1. #[cfg(test)] inside a multiline raw string must NOT truncate following production code.
    let src_raw = r###"
pub const DOC: &str = r#"
#[cfg(test)]
mod fake_tests {}
"#;
pub fn prod_after_raw() {
    unsafe { let _ = 1; }
}
"###;
    let m_raw = analyze_rust_source("raw_cfg.rs", src_raw);
    assert_eq!(m_raw.functions, 1, "prod fn after raw string was truncated");
    assert_eq!(m_raw.unsafe_blocks, 1, "prod unsafe after raw string was truncated");

    // 2. #[cfg(test)] mod test_helpers; must NOT truncate following production code.
    let src_fwd = r#"
#[cfg(test)]
mod test_helpers;

pub fn prod_after_fwd() {
    unsafe { let _ = 2; }
}
"#;
    let m_fwd = analyze_rust_source("fwd_mod.rs", src_fwd);
    assert_eq!(m_fwd.functions, 1, "prod fn after `mod test_helpers;` was truncated");
    assert_eq!(m_fwd.unsafe_blocks, 1, "prod unsafe after `mod test_helpers;` was truncated");

    // 3. #[cfg(test)] fn helper(x: [u8; 2]) { unsafe { } } must NOT exit skip at array `;`.
    let src_arr = r#"
#[cfg(test)]
fn test_helper(x: [u8; 2]) {
    let _ = x;
    unsafe { let _ = 3; }
}

pub fn real_prod<'a, 'b>(a: &'a str, b: &'b str) -> usize {
    let c1 = '\x7d';
    let c2 = '\u{7d}';
    let c3 = 'é';
    let _ = (c1, c2, c3);
    a.len() + b.len()
}
"#;
    let m_arr = analyze_rust_source("arr_and_char.rs", src_arr);
    assert_eq!(m_arr.functions, 1, "cfg(test) fn with [u8; 2] leaked into prod count");
    assert_eq!(m_arr.unsafe_blocks, 0, "cfg(test) fn body leaked unsafe");
    assert_eq!(
        m_arr.max_nesting_depth, 1,
        "char escapes \\x7d/\\u{{7d}}/'é' or lifetimes corrupted nesting depth"
    );
}

#[test]
fn cutoff_fixes_verdict_required_u128_bps_and_rejects_zero_peak_rss() {
    // 1. Only read_above_unchanged == false must still require verdict.
    let samples_read_above = vec![ProofUnitSample {
        unit_id: "downstream".to_string(),
        budget_class: ProofBudgetClass::SmallStdlibTyping,
        full_proof_ms: 1000,
        contract_only_ms: 200,
        peak_rss_mb: 1500,
        body_or_proof_changed: false,
        read_above_unchanged: false,
        is_monolithic_or_sliced: false,
    }];
    let rep = estimate_cutoff_savings(&samples_read_above);
    assert!(
        rep.verdict_still_required,
        "read_above_unchanged=false must require verdict"
    );
    assert_eq!(rep.theorems_skipped, 0);

    // 2. u64::MAX saturation must not report 10_000 bps when half the work was NOT skipped.
    let samples_huge = vec![
        ProofUnitSample {
            unit_id: "skipped_huge".to_string(),
            budget_class: ProofBudgetClass::SmallStdlibTyping,
            full_proof_ms: u64::MAX,
            contract_only_ms: 0,
            peak_rss_mb: 500,
            body_or_proof_changed: false,
            read_above_unchanged: true,
            is_monolithic_or_sliced: false,
        },
        ProofUnitSample {
            unit_id: "changed_huge".to_string(),
            budget_class: ProofBudgetClass::SmallStdlibTyping,
            full_proof_ms: u64::MAX,
            contract_only_ms: 0,
            peak_rss_mb: 500,
            body_or_proof_changed: true,
            read_above_unchanged: true,
            is_monolithic_or_sliced: false,
        },
    ];
    let rep_huge = estimate_cutoff_savings(&samples_huge);
    assert_eq!(rep_huge.savings_bps, 5_000, "50% skipped must be 5000 bps");
    assert_eq!(rep_huge.total_projected_ms, u64::MAX);

    // 3. peak_rss_mb=0 must fail closed.
    let err = parse_samples_kv(
        "unit=a class=small-stdlib-typing full_ms=100 contract_ms=10 peak_rss_mb=0\n",
    )
    .expect_err("peak_rss_mb=0 must fail");
    assert!(err.to_string().contains("peak_rss_mb"), "{err}");
}

#[test]
fn cli_bare_metal_hardening_zero_flags_json_and_symlink_rejection() {
    // 1. profile-step accepts --json.
    let out = Command::new(rattle_bin())
        .args(["profile-step", "--json", "--label", "w24", "--", "/bin/sh", "-c", ":"])
        .output()
        .expect("run profile-step");
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"schema\":\"rattle-mem-profile-v1\""), "{stdout}");

    // 2. Zero values rejected on --cpus, --max-jobs, --threads, --timeout-secs, --max-concurrent-heavy.
    for args in [
        vec!["bootstrap-plan", "--cpus", "0"],
        vec!["bootstrap-plan", "--max-jobs", "0"],
        vec!["bootstrap-plan", "--threads", "0"],
        vec!["profile-step", "--timeout-secs", "0", "--", "/bin/sh", "-c", ":"],
        vec!["memory-gate", "--class", "small-stdlib-typing", "--max-concurrent-heavy", "0"],
    ] {
        let res = Command::new(rattle_bin()).args(&args).output().expect("run");
        assert!(!res.status.success(), "expected failure for {args:?}");
        let err = String::from_utf8_lossy(&res.stderr);
        assert!(err.contains("must be > 0"), "args={args:?} stderr={err}");
    }

    // 3. memory-gate --max-concurrent-heavy + full policy JSON fields.
    let mg = Command::new(rattle_bin())
        .args([
            "memory-gate",
            "--class",
            "small-stdlib-typing",
            "--host-avail-mib",
            "16384",
            "--reserve-mib",
            "1024",
            "--active-rss-mib",
            "512",
            "--active-heavy",
            "1",
            "--max-concurrent-heavy",
            "2",
            "--json",
        ])
        .output()
        .expect("run memory-gate");
    assert!(mg.status.success(), "stderr={}", String::from_utf8_lossy(&mg.stderr));
    let mg_out = String::from_utf8_lossy(&mg.stdout);
    for key in [
        "\"available_mib\":15360",
        "\"active_rss_mib\":512",
        "\"active_heavy_jobs\":1",
        "\"reserve_mib\":1024",
        "\"max_concurrent_heavy\":2",
        "\"allow_oversubscribe\":false",
    ] {
        assert!(mg_out.contains(key), "missing {key} in {mg_out}");
    }

    // 4. cutoff-report --input rejects symlinks via open_regular_nofollow.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let dir = unique_tmp("cutoff_symlink");
        let real = dir.join("real.kv");
        let link = dir.join("link.kv");
        fs::write(&real, "unit=a class=small-stdlib-typing full_ms=100 contract_ms=10\n")
            .expect("write");
        symlink(&real, &link).expect("symlink");
        let res = Command::new(rattle_bin())
            .args(["cutoff-report", "--input", link.to_str().expect("utf8")])
            .output()
            .expect("run cutoff-report");
        assert!(!res.status.success(), "symlink input must fail closed");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn sha256_compress_blocks_matches_single_shot_across_chunk_splits() {
    for len in [0usize, 1, 63, 64, 65, 127, 128, 129, 192, 4096, 65536, 131073] {
        let data: Vec<u8> = (0..len).map(|i| ((i * 31 + 17) & 0xff) as u8).collect();
        let expected = sha256_hex(&data);
        for step in [1usize, 7, 64, 191, 4096, 65536] {
            let mut h = Sha256::new();
            for chunk in data.chunks(step) {
                h.update(chunk);
            }
            assert_eq!(h.finalize_hex(), expected, "len={len} step={step}");
        }
    }
}
