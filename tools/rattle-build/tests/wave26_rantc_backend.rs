use rattle_build::error::Error;
use rattle_build::rantc_backend::{
    run_rantc_emit, run_rantc_fixpoint, verify_macho64_arm64, verify_native_output, RantcEmitMode,
    ResolvedRantc,
};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn unique_tmp(name: &str) -> PathBuf {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("rattle_w26_{name}_{pid}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir tmp");
    dir
}

fn minimal_elf64_x86_64() -> Vec<u8> {
    let mut b = vec![0u8; 64];
    b[0..4].copy_from_slice(b"\x7fELF");
    b[4] = 2; // ELFCLASS64
    b[5] = 1; // ELFDATA2LSB
    b[6] = 1; // EV_CURRENT
    b[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    b[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
    b[20..24].copy_from_slice(&1u32.to_le_bytes());
    b[52..54].copy_from_slice(&64u16.to_le_bytes()); // ehsize
    b[54..56].copy_from_slice(&56u16.to_le_bytes()); // phentsize
    b[56..58].copy_from_slice(&0u16.to_le_bytes()); // phnum = 0 (no PT_INTERP)
    b
}

fn minimal_macho64_arm64() -> Vec<u8> {
    let mut b = vec![0u8; 40];
    b[0..4].copy_from_slice(&0xFEED_FACFu32.to_le_bytes());
    b[4..8].copy_from_slice(&0x0100_000Cu32.to_le_bytes()); // CPU_TYPE_ARM64
    b[20..24].copy_from_slice(&8u32.to_le_bytes()); // sizeofcmds = 8 (32+8 == 40)
    b
}

#[test]
fn rantc_mode_parse_and_subcommand() {
    assert_eq!(RantcEmitMode::parse("elf").unwrap(), RantcEmitMode::Elf);
    assert_eq!(
        RantcEmitMode::parse("emit-elf").unwrap(),
        RantcEmitMode::Elf
    );
    assert_eq!(RantcEmitMode::Elf.subcommand(), "emit-elf");
    assert_eq!(RantcEmitMode::parse("macho").unwrap(), RantcEmitMode::Macho);
    assert_eq!(
        RantcEmitMode::parse("emit-macho").unwrap(),
        RantcEmitMode::Macho
    );
    assert_eq!(RantcEmitMode::Macho.subcommand(), "emit-macho");
    assert!(matches!(
        RantcEmitMode::parse("wasm"),
        Err(Error::Config(_))
    ));
}

#[test]
fn verify_macho64_arm64_accepts_minimal_and_rejects_bad() {
    let good = minimal_macho64_arm64();
    verify_macho64_arm64(&good).expect("valid minimal ARM64 Mach-O");

    assert!(matches!(
        verify_macho64_arm64(&good[..16]),
        Err(Error::Integrity(_))
    ));

    let mut bad_magic = good.clone();
    bad_magic[0] = 0x00;
    assert!(matches!(
        verify_macho64_arm64(&bad_magic),
        Err(Error::Integrity(_))
    ));

    let mut bad_cpu = good.clone();
    bad_cpu[4..8].copy_from_slice(&0x0100_0007u32.to_le_bytes()); // x86_64
    assert!(matches!(
        verify_macho64_arm64(&bad_cpu),
        Err(Error::Integrity(_))
    ));

    let mut bad_size = good.clone();
    bad_size[20..24].copy_from_slice(&128u32.to_le_bytes());
    assert!(matches!(
        verify_macho64_arm64(&bad_size),
        Err(Error::Integrity(_))
    ));
}

#[test]
fn verify_native_output_validates_elf_and_macho() {
    let dir = unique_tmp("verify_out");
    let elf_p = dir.join("out.elf");
    let macho_p = dir.join("out.macho");
    fs::write(&elf_p, minimal_elf64_x86_64()).unwrap();
    fs::write(&macho_p, minimal_macho64_arm64()).unwrap();

    let (elf_len, elf_sha) = verify_native_output(RantcEmitMode::Elf, &elf_p).unwrap();
    assert_eq!(elf_len, 64);
    assert_eq!(elf_sha.len(), 64);

    let (m_len, m_sha) = verify_native_output(RantcEmitMode::Macho, &macho_p).unwrap();
    assert_eq!(m_len, 40);
    assert_eq!(m_sha.len(), 64);

    assert!(matches!(
        verify_native_output(RantcEmitMode::Elf, &macho_p),
        Err(Error::Integrity(_))
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn rantc_emit_and_fixpoint_with_mock_driver() {
    use std::os::unix::fs::PermissionsExt;

    let dir = unique_tmp("mock_driver");
    let src = dir.join("sample.rt");
    fs::write(&src, "fn main() -> u64 { return 0; }\n").unwrap();

    // Deterministic mock rantc that emits a minimal valid ELF64 script-like payload?
    // For run_rantc_fixpoint, stage_a/rantc must itself be executable, so test
    // run_rantc_emit on ELF + Mach-O and test run_rantc_fixpoint with a real executable script
    // or verify fixpoint directly with a real rantc if built in /tmp/rant-cargo-target.
    let mock_elf = dir.join("mock_rantc.sh");
    let elf_bytes = minimal_elf64_x86_64();
    let hex_elf: String = elf_bytes.iter().map(|b| format!("\\{:03o}", b)).collect();
    let macho_bytes = minimal_macho64_arm64();
    let hex_macho: String = macho_bytes.iter().map(|b| format!("\\{:03o}", b)).collect();

    let script = format!(
        "#!/bin/sh\nset -eu\ncase \"$1\" in\n  emit-elf) printf '{hex_elf}' > \"$3\" ;;\n  emit-macho) printf '{hex_macho}' > \"$3\" ;;\n  *) exit 2 ;;\nesac\n"
    );
    fs::write(&mock_elf, script).unwrap();
    fs::set_permissions(&mock_elf, fs::Permissions::from_mode(0o755)).unwrap();

    let tc = ResolvedRantc::resolve(Some(&mock_elf)).unwrap();
    let out_elf = dir.join("a.elf");
    let rec_elf = run_rantc_emit(&tc, RantcEmitMode::Elf, &src, &out_elf, None).unwrap();
    assert!(rec_elf.zero_cc);
    assert_eq!(rec_elf.output_bytes, 64);

    let out_macho = dir.join("a.macho");
    let rec_macho = run_rantc_emit(&tc, RantcEmitMode::Macho, &src, &out_macho, None).unwrap();
    assert!(rec_macho.zero_cc);
    assert_eq!(rec_macho.output_bytes, 40);

    // CLI end-to-end check for `rattle-build rantc-build --json`.
    let bin = env!("CARGO_BIN_EXE_rattle-build");
    let cli_out = dir.join("cli.macho");
    let output = Command::new(bin)
        .args([
            "rantc-build",
            "--input",
            src.to_str().unwrap(),
            "--output",
            cli_out.to_str().unwrap(),
            "--mode",
            "macho",
            "--rantc-bin",
            mock_elf.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run rattle-build rantc-build");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"schema\":\"rattle-rantc-emit-v1\""));
    assert!(stdout.contains("\"zero_cc\":true"));

    // If Stage 0 rantc is present in CARGO_TARGET_DIR on Linux x86_64, also exercise real fixpoint!
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let real_rantc = PathBuf::from("/tmp/rant-cargo-target/debug/rantc");
        let real_src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../rant/compiler/rantc.rt");
        if real_rantc.is_file() && real_src.is_file() {
            let real_tc = ResolvedRantc::resolve(Some(&real_rantc)).unwrap();
            let fp_dir = dir.join("real_fp");
            let report = run_rantc_fixpoint(
                &real_tc,
                RantcEmitMode::Elf,
                &real_src,
                &fp_dir,
                None,
            )
            .expect("real zero-cc ELF64 rantc fixpoint");
            assert!(report.byte_identical, "Stage A != Stage B ELF64 fixpoint");
        }
    }

    let _ = fs::remove_dir_all(&dir);
}
