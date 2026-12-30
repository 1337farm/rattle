use rattle_build::bare_metal::{
    build_bootstrap_plan, classify_oom_risk, profile_command, verify_fixpoint_dirs,
    BootstrapPlanRequest, BootstrapProfile, ProofBudgetClass, STREAM_CHUNK_BYTES,
};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rattle_wave20_{tag}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn wp1_bootstrap_plan_enforces_ram_gates_and_isolates_stage_caches() {
    // Low-RAM 6.6 GiB host with LowRam profile passes Stage 1 (4.3 GiB) with jobs=1, threads=1.
    let low = build_bootstrap_plan(&BootstrapPlanRequest {
        profile: BootstrapProfile::LowRam,
        mem_available_mib: 6_600,
        cpu_count: 2,
        max_jobs_override: None,
        threads_override: None,
        prebuilt_rattle: None,
        profile_txt_path: None,
        allow_oversubscribe: false,
    })
    .expect("low-ram plan");
    assert!(!low.env_gate_blocked);
    assert_eq!(low.effective_max_jobs, 1);
    assert_eq!(low.effective_threads, 1);
    assert!(!low.rattle_binary_formally_verified);
    // Every stage has its own isolated ANTT_CACHE_DIR.
    let caches: std::collections::BTreeSet<&str> = low
        .stages
        .iter()
        .map(|s| s.antt_cache_dir.as_str())
        .collect();
    assert_eq!(caches.len(), 6);
    // Stage 0 and Stage 2 honestly disclose Cargo requirement.
    assert!(low.stages[0].requires_cargo);
    assert!(low.stages[2].requires_cargo);

    // 3.5 GiB host without prebuilt rattle is blocked at Stage 1 (4.3 GiB floor).
    let tiny = build_bootstrap_plan(&BootstrapPlanRequest {
        profile: BootstrapProfile::LowRam,
        mem_available_mib: 3_500,
        cpu_count: 2,
        max_jobs_override: None,
        threads_override: None,
        prebuilt_rattle: None,
        profile_txt_path: None,
        allow_oversubscribe: false,
    })
    .expect("tiny plan");
    assert!(tiny.env_gate_blocked);

    // 32 GiB host with FullProve succeeds cleanly.
    let full = build_bootstrap_plan(&BootstrapPlanRequest {
        profile: BootstrapProfile::FullProve,
        mem_available_mib: 32_768,
        cpu_count: 12,
        max_jobs_override: None,
        threads_override: None,
        prebuilt_rattle: None,
        profile_txt_path: None,
        allow_oversubscribe: false,
    })
    .expect("full-prove plan");
    assert!(!full.env_gate_blocked);
    assert_eq!(full.effective_threads, 4);
}

#[test]
fn wp2_profile_command_measures_subprocess_and_classifies_budgets() {
    assert_eq!(ProofBudgetClass::CasHitOnly.budget_mb(), 100);
    assert_eq!(ProofBudgetClass::LargeUserTheorem.budget_mb(), 12_500);
    assert_eq!(ProofBudgetClass::CompilerVerdict.budget_mb(), 8_000);
    assert_eq!(classify_oom_risk(50, 100), "ok");
    assert_eq!(classify_oom_risk(90, 100), "warn");
    assert_eq!(classify_oom_risk(101, 100), "fail");

    let sample = profile_command(
        "echo-smoke",
        ProofBudgetClass::SmallStdlibTyping,
        std::path::Path::new("/bin/sh"),
        &["-c".to_string(), ":".to_string()],
        Duration::from_secs(10),
    )
    .expect("profile /bin/sh");
    assert_eq!(sample.exit_code, Some(0));
    assert!(!sample.timed_out);
    assert_eq!(sample.oom_risk, "ok");
    let json = sample.to_json().to_json_string();
    assert!(json.contains("\"schema\":\"rattle-mem-profile-v1\""));
}

#[test]
fn wp6_fixpoint_verifier_streams_64k_detects_1byte_diff_and_rejects_symlinks() {
    let root = temp_dir("fixpoint");
    let s4 = root.join("stage4");
    let s5 = root.join("stage5");
    fs::create_dir_all(s4.join("sub")).expect("mkdir s4");
    fs::create_dir_all(s5.join("sub")).expect("mkdir s5");

    // Create a >2x 64 KiB binary payload to exercise multi-chunk streaming.
    let payload: Vec<u8> = (0..(STREAM_CHUNK_BYTES * 2 + 137))
        .map(|i| ((i.wrapping_mul(31) ^ (i >> 3)) & 0xff) as u8)
        .collect();
    fs::write(s4.join("rattle"), &payload).expect("write s4 rattle");
    fs::write(s5.join("rattle"), &payload).expect("write s5 rattle");
    fs::write(s4.join("sub/core.object"), b"deterministic-obj").expect("write s4 obj");
    fs::write(s5.join("sub/core.object"), b"deterministic-obj").expect("write s5 obj");

    let ok_rep = verify_fixpoint_dirs(&s4, &s5).expect("verify identical");
    assert!(ok_rep.byte_identical);
    assert_eq!(ok_rep.files_compared, 2);
    assert_eq!(ok_rep.stage4_tree_sha256, ok_rep.stage5_tree_sha256);
    assert!(!ok_rep.rattle_binary_formally_verified);
    assert!(ok_rep.mismatches.is_empty());

    // Flip 1 byte in the second 64 KiB chunk.
    let mut mutated = payload.clone();
    mutated[STREAM_CHUNK_BYTES + 42] ^= 0x01;
    fs::write(s5.join("rattle"), &mutated).expect("write mutated");
    let diff_rep = verify_fixpoint_dirs(&s4, &s5).expect("verify mutated");
    assert!(!diff_rep.byte_identical);
    assert!(!diff_rep.mismatches.is_empty());

    // Restore and add an extra file in stage5.
    fs::write(s5.join("rattle"), &payload).expect("restore");
    fs::write(s5.join("extra.tmp"), b"stray").expect("extra");
    let extra_rep = verify_fixpoint_dirs(&s4, &s5).expect("verify extra");
    assert!(!extra_rep.byte_identical);
    assert!(extra_rep
        .mismatches
        .iter()
        .any(|m| m.contains("extra in stage5")));
    fs::remove_file(s5.join("extra.tmp")).expect("rm extra");

    // Symlink in stage5 must fail closed.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(s5.join("rattle"), s5.join("evil_link")).expect("symlink");
        let err = verify_fixpoint_dirs(&s4, &s5).expect_err("symlink must be rejected");
        assert!(err.to_string().contains("symlink"));
    }

    let _ = fs::remove_dir_all(&root);
}
