//! Wave 14A tests: Release-cache lookup, `.sha256` sidecar parsing/validation,
//! and pure-`std` ELF64 static/musl verifier (synthetic static vs PT_INTERP ELF fixtures).

use rattle_build::error::Error;
use rattle_build::sha256::sha256_hex;
use rattle_build::toolchain::{
    find_in_release_cache, verify_elf64_static_musl, verify_sha256_sidecar, EM_AARCH64, EM_X86_64,
};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w14a-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

fn build_synthetic_elf64(e_machine: u16, p_types: &[u32]) -> Vec<u8> {
    let mut buf = vec![0u8; 64 + p_types.len() * 56];
    // ELF magic + ELFCLASS64 + ELFDATA2LSB + EV_CURRENT
    buf[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    buf[4] = 2; // ELFCLASS64
    buf[5] = 1; // ELFDATA2LSB
    buf[6] = 1; // EV_CURRENT
    // e_type = ET_EXEC (2)
    buf[16..18].copy_from_slice(&2u16.to_le_bytes());
    // e_machine
    buf[18..20].copy_from_slice(&e_machine.to_le_bytes());
    // e_phoff = 64
    buf[32..40].copy_from_slice(&64u64.to_le_bytes());
    // e_phentsize = 56
    buf[54..56].copy_from_slice(&56u16.to_le_bytes());
    // e_phnum
    buf[56..58].copy_from_slice(&(p_types.len() as u16).to_le_bytes());
    for (idx, &pt) in p_types.iter().enumerate() {
        let off = 64 + idx * 56;
        buf[off..off + 4].copy_from_slice(&pt.to_le_bytes());
    }
    buf
}

#[test]
fn elf64_static_musl_verifier_accepts_static_and_rejects_pt_interp() {
    // Static musl ELF64 with PT_LOAD (1) + PT_GNU_STACK (0x6474e551) -> OK
    let static_elf = build_synthetic_elf64(EM_X86_64, &[1, 0x6474_e551]);
    verify_elf64_static_musl(&static_elf, EM_X86_64).expect("static x86_64 ELF must pass");

    // Wrong architecture rejected
    let arch_err = verify_elf64_static_musl(&static_elf, EM_AARCH64)
        .expect_err("wrong e_machine must fail");
    assert!(matches!(arch_err, Error::Integrity(_)));

    // Dynamic ELF64 with PT_INTERP (3) rejected
    let dyn_elf = build_synthetic_elf64(EM_X86_64, &[1, 3, 2]);
    let dyn_err = verify_elf64_static_musl(&dyn_elf, EM_X86_64)
        .expect_err("dynamic PT_INTERP ELF must be rejected");
    assert!(matches!(dyn_err, Error::Integrity(_)));

    // Truncated header / bad magic rejected without panic
    assert!(verify_elf64_static_musl(b"not-an-elf", EM_X86_64).is_err());
    let mut trunc = static_elf.clone();
    trunc.truncate(80);
    assert!(verify_elf64_static_musl(&trunc, EM_X86_64).is_err());
}

#[test]
fn release_cache_and_sha256_sidecar_validation() {
    let dir = mk_tmp("cache-sidecar");
    let bin_path = dir.join("antt-linux-x86_64");
    let payload = build_synthetic_elf64(EM_X86_64, &[1]);
    fs::write(&bin_path, &payload).unwrap();
    let hex = sha256_hex(&payload);

    // 1. Bare 64-hex sidecar passes
    let sidecar = dir.join("antt-linux-x86_64.sha256");
    fs::write(&sidecar, format!("{hex}\n")).unwrap();
    assert_eq!(verify_sha256_sidecar(&bin_path, &sidecar).unwrap(), hex);
    assert_eq!(
        find_in_release_cache(&dir, "antt-linux-x86_64").unwrap(),
        Some(bin_path.clone())
    );

    // 2. sha256sum `<hex>  <filename>` format passes
    fs::write(&sidecar, format!("{hex}  antt-linux-x86_64\n")).unwrap();
    assert_eq!(verify_sha256_sidecar(&bin_path, &sidecar).unwrap(), hex);

    // 3. Path traversal in sidecar filename rejected
    fs::write(&sidecar, format!("{hex}  ../antt-linux-x86_64\n")).unwrap();
    assert!(verify_sha256_sidecar(&bin_path, &sidecar).is_err());

    // 4. Filename mismatch rejected
    fs::write(&sidecar, format!("{hex}  other-bin\n")).unwrap();
    assert!(verify_sha256_sidecar(&bin_path, &sidecar).is_err());

    // 5. Digest mismatch rejected (and find_in_release_cache fails closed)
    let wrong_hex = sha256_hex(b"tampered");
    fs::write(&sidecar, format!("{wrong_hex}  antt-linux-x86_64\n")).unwrap();
    assert!(verify_sha256_sidecar(&bin_path, &sidecar).is_err());
    assert!(find_in_release_cache(&dir, "antt-linux-x86_64").is_err());

    let _ = fs::remove_dir_all(&dir);
}
