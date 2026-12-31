use rattle_build::bare_metal::{verify_fixpoint_dirs, ProofBudgetClass, STREAM_CHUNK_BYTES};
use rattle_build::cutoff::{
    check_memory_gate, decimal_mb_to_mib_ceil, estimate_cutoff_savings, parse_samples_kv,
    CutoffReason, GateDecision, MemoryGatePolicy, ProofUnitSample,
};
use rattle_build::sha256::sha256_hex;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rattle_wave21_{tag}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn wp4_cutoff_kv_parser_and_soundness_guards() {
    let kv = "\
# WP-4 cutoff attribution fixture
unit=core class=small-stdlib-theorem full_ms=2000 contract_ms=300 body_changed=true read_above_unchanged=true
unit=mid_ok class=crate3k-theorem full_ms=5000 contract_ms=400 body_changed=false read_above_unchanged=true
unit=mid_monolithic class=crate3k-theorem full_ms=5000 contract_ms=400 body_changed=false read_above_unchanged=true monolithic=true
unit=mid_negative class=crate3k-typing full_ms=200 contract_ms=500 body_changed=false read_above_unchanged=true
unit=app_verdict class=crate3k-verdict full_ms=9000 contract_ms=0 body_changed=false read_above_unchanged=true
";
    let samples = parse_samples_kv(kv).expect("parse kv");
    assert_eq!(samples.len(), 5);
    let rep = estimate_cutoff_savings(&samples);
    assert_eq!(rep.theorems_skipped, 1);
    assert!(rep.verdict_still_required);
    assert_eq!(rep.total_saved_ms, 4_600);
    assert_eq!(rep.total_ram_avoided_mb, 4_400);

    let mono = rep
        .attributions
        .iter()
        .find(|a| a.unit_id == "mid_monolithic")
        .expect("mid_monolithic");
    assert_eq!(mono.reason, CutoffReason::MonolithicOrSlicedDisallowed);
    let neg = rep
        .attributions
        .iter()
        .find(|a| a.unit_id == "mid_negative")
        .expect("mid_negative");
    assert_eq!(neg.reason, CutoffReason::NoPositiveSavings);

    // Overflow-safe u64::MAX basis points calculation.
    let extreme = estimate_cutoff_savings(&[ProofUnitSample {
        unit_id: "huge".to_string(),
        budget_class: ProofBudgetClass::LargeUserTheorem,
        full_proof_ms: u64::MAX,
        contract_only_ms: 0,
        peak_rss_mb: 12_500,
        body_or_proof_changed: false,
        read_above_unchanged: true,
        is_monolithic_or_sliced: false,
    }]);
    assert_eq!(extreme.savings_bps, 10_000);
}

#[test]
fn wp4_memory_gate_handles_units_headroom_and_heavy_cap() {
    assert_eq!(decimal_mb_to_mib_ceil(8_000), 7_630);
    let pol = MemoryGatePolicy {
        hard_ceiling_mib: 8_192,
        reserve_mib: 512,
        max_concurrent_heavy: 1,
        allow_oversubscribe: false,
    };
    // CompilerVerdict (7630 MiB) admitted when idle and host has 8192+512 MiB.
    assert_eq!(
        check_memory_gate(ProofBudgetClass::CompilerVerdict, 0, 0, 9_000, &pol),
        GateDecision::Admit
    );
    // Deferred when 1 heavy job is already active.
    assert!(matches!(
        check_memory_gate(ProofBudgetClass::CompilerVerdict, 0, 1, 32_768, &pol),
        GateDecision::Defer { .. }
    ));
    // Deferred when available_host_mib < reserve_mib (saturating_sub -> 0).
    assert!(matches!(
        check_memory_gate(ProofBudgetClass::SmallStdlibTyping, 0, 0, 200, &pol),
        GateDecision::Defer { .. }
    ));
    // Rejected when step exceeds hard ceiling without allow_oversubscribe.
    assert!(matches!(
        check_memory_gate(ProofBudgetClass::LargeUserTheorem, 0, 0, 32_768, &pol),
        GateDecision::RejectExceedsCeiling { .. }
    ));
}

#[test]
fn wp6_single_pass_fixpoint_preserves_full_tree_sha_on_byte0_and_asymmetric_eof() {
    let root = temp_dir("single_pass");
    let s4 = root.join("stage4");
    let s5 = root.join("stage5");
    fs::create_dir_all(&s4).expect("s4");
    fs::create_dir_all(&s5).expect("s5");

    // 1. Empty file (both empty)
    fs::write(s4.join("a_empty"), b"").expect("a4");
    fs::write(s5.join("a_empty"), b"").expect("a5");

    // 2. Multi-chunk file with byte-0 mismatch: full SHA-256 of BOTH files must still be hashed to EOF!
    let mut b4 = vec![0xAAu8; STREAM_CHUNK_BYTES * 2 + 19];
    let mut b5 = b4.clone();
    b5[0] = 0x55;
    b4[STREAM_CHUNK_BYTES * 2 + 18] = 0x11;
    fs::write(s4.join("b_diff0"), &b4).expect("b4");
    fs::write(s5.join("b_diff0"), &b5).expect("b5");

    // 3. Asymmetric file lengths (s4 shorter than s5 across chunk boundary)
    let c4 = vec![0x33u8; STREAM_CHUNK_BYTES - 7];
    let c5 = vec![0x33u8; STREAM_CHUNK_BYTES * 2 + 13];
    fs::write(s4.join("c_len"), &c4).expect("c4");
    fs::write(s5.join("c_len"), &c5).expect("c5");

    // 4. Stage4-only and Stage5-only files
    fs::write(s4.join("d_only4"), b"only-in-4").expect("d4");
    fs::write(s5.join("e_only5"), b"only-in-5").expect("e5");

    let rep = verify_fixpoint_dirs(&s4, &s5).expect("verify");
    assert!(!rep.byte_identical);
    assert_eq!(rep.files_compared, 3);
    assert!(rep
        .mismatches
        .iter()
        .any(|m| m.contains(&sha256_hex(&b4)) && m.contains(&sha256_hex(&b5))));
    assert!(rep
        .mismatches
        .iter()
        .any(|m| m.contains(&sha256_hex(&c4)) && m.contains(&sha256_hex(&c5))));
    assert!(rep
        .mismatches
        .iter()
        .any(|m| m == "missing in stage5: d_only4"));
    assert!(rep
        .mismatches
        .iter()
        .any(|m| m == "extra in stage5: e_only5"));
    assert!(!rep.rattle_binary_formally_verified);

    let _ = fs::remove_dir_all(&root);
}
