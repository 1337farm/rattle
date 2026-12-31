//! Wave 22: FIPS 180-4 SHA-256 boundary & streaming equivalence,
//! strict fail-closed cutoff KV parser & u128 MiB conversion, and
//! fixpoint non-UTF-8 rejection + asymmetric >64 KiB EOF parity.

use rattle_build::bare_metal::verify_fixpoint_dirs;
use rattle_build::cutoff::{decimal_mb_to_mib_ceil, parse_samples_kv};
use rattle_build::sha256::{is_valid_sha256_hex, sha256_bytes, sha256_hex, Sha256};
use std::fs;
use std::path::PathBuf;

fn unique_tmp(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "rattle_build_w22_{label}_{}_{}",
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
fn sha256_block_boundaries_split_streaming_and_hex_validation() {
    // Known FIPS 180-4 boundary lengths (padding transitions at 55/56 and 63/64/65).
    for len in [0usize, 1, 55, 56, 63, 64, 65, 119, 120, 127, 128, 1024] {
        let data: Vec<u8> = (0..len)
            .map(|i| ((i.wrapping_mul(131).wrapping_add(17)) & 0xFF) as u8)
            .collect();
        let single = sha256_bytes(&data);
        let single_hex = sha256_hex(&data);
        assert!(is_valid_sha256_hex(&single_hex));

        // Streaming with arbitrary chunk sizes must match single-shot bit-for-bit.
        for step in [1usize, 7, 13, 55, 56, 63, 64, 65, 4096] {
            let mut h = Sha256::new();
            let mut pos = 0;
            while pos < data.len() {
                let end = (pos + step).min(data.len());
                h.update(&data[pos..end]);
                pos = end;
            }
            assert_eq!(
                h.finalize(),
                single,
                "streaming mismatch at len={len}, step={step}"
            );
        }
    }

    // Negative hex validation checks.
    assert!(!is_valid_sha256_hex(""));
    assert!(!is_valid_sha256_hex(&"a".repeat(63)));
    assert!(!is_valid_sha256_hex(&"a".repeat(65)));
    assert!(!is_valid_sha256_hex(&"A".repeat(64)));
    assert!(!is_valid_sha256_hex(&format!("{}g", "0".repeat(63))));
}

#[test]
fn cutoff_kv_rejects_duplicate_unknown_keys_duplicate_units_and_u128_mib_overflow() {
    // Duplicate key on same line must fail closed.
    let dup_key = "unit=core class=crate3k-theorem full_ms=5000 contract_ms=500 body_changed=true body_changed=false\n";
    let err = parse_samples_kv(dup_key).expect_err("duplicate key must fail");
    assert!(err.to_string().contains("duplicate key"), "{err}");

    // Unknown / typoed key must fail closed instead of defaulting safely-looking flags.
    let typo_key = "unit=core class=crate3k-theorem full_ms=5000 contract_ms=500 bod_changed=true\n";
    let err = parse_samples_kv(typo_key).expect_err("unknown key must fail");
    assert!(err.to_string().contains("unknown key"), "{err}");

    // Duplicate unit ID across lines must fail closed to prevent double-counting.
    let dup_unit = "\
unit=core class=crate3k-theorem full_ms=5000 contract_ms=500\n\
unit=core class=crate3k-theorem full_ms=5000 contract_ms=500\n";
    let err = parse_samples_kv(dup_unit).expect_err("duplicate unit must fail");
    assert!(err.to_string().contains("duplicate unit"), "{err}");

    // u128 intermediate math prevents saturating_mul under-provisioning on large MB.
    assert_eq!(decimal_mb_to_mib_ceil(8_000), 7_630);
    assert_eq!(
        decimal_mb_to_mib_ceil(20_000_000_000_000),
        19_073_486_328_125
    );
    assert_eq!(
        decimal_mb_to_mib_ceil(u64::MAX),
        17_592_186_044_416_000_000
    );
}

#[test]
fn fixpoint_handles_asymmetric_gt64k_and_rejects_non_utf8_paths() {
    let dir = unique_tmp("fixpoint");
    let s4 = dir.join("s4");
    let s5 = dir.join("s5");
    fs::create_dir_all(&s4).expect("s4");
    fs::create_dir_all(&s5).expect("s5");

    // Asymmetric >64 KiB vs <64 KiB exercises eof_b short-circuit + full tree hashing.
    let big = vec![0x5Au8; 140_000];
    let small = vec![0x5Au8; 1024];
    fs::write(s4.join("asym.bin"), &big).expect("w4");
    fs::write(s5.join("asym.bin"), &small).expect("w5");
    fs::write(s4.join("same.bin"), b"identical-payload").expect("w4b");
    fs::write(s5.join("same.bin"), b"identical-payload").expect("w5b");

    let rep = verify_fixpoint_dirs(&s4, &s5).expect("report");
    assert!(!rep.byte_identical);
    assert_eq!(rep.files_compared, 2);
    assert_eq!(rep.mismatches.len(), 1);
    assert!(rep.mismatches[0].contains("asym.bin"));
    assert!(rep.mismatches[0].contains(&sha256_hex(&big)));
    assert!(rep.mismatches[0].contains(&sha256_hex(&small)));

    // Unix-only: non-UTF-8 filename must fail closed instead of lossy-colliding.
    // On macOS APFS, the filesystem itself rejects invalid UTF-8 with EILSEQ.
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let bad_name = OsStr::from_bytes(b"bad_\xff.bin");
        match fs::write(s4.join(bad_name), b"A") {
            Ok(()) => {
                let err = verify_fixpoint_dirs(&s4, &s5).expect_err("non-utf8 must fail closed");
                assert!(err.to_string().contains("non-UTF-8"), "{err}");
            }
            Err(_) if cfg!(target_os = "macos") => {}
            Err(e) => panic!("write non-utf8: {e}"),
        }
    }

    let _ = fs::remove_dir_all(&dir);
}
