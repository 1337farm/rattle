//! Wave 18: Massive deterministic pure-`std` adversarial fuzz & property suite (zero external crates).
//! Covers every previously unfuzzed parser, binary reader, state machine, and security boundary
//! across `tools/rattle-build/` with >=75,000 deterministic `SplitMix64`-seeded adversarial inputs.

use rattle_build::cas::{CasKeyInputs, CasStore};
use rattle_build::checked_tar::{
    compute_checked_key, portable_word, validate_checked_inputs_and_args,
    verify_and_extract_checked_tar, write_checked_tar,
};
use rattle_build::conformance::parse_ledger_tickets;
use rattle_build::error::Error;
use rattle_build::fs_safe::create_staging_dir;
use rattle_build::logic::{hash_library_bytes, parse_optional_recipe_json};
use rattle_build::manifest::{BuildConfig, Manifest, LIMIT_KEYS};
use rattle_build::op_debug::{OpEvent, OpKind, OpPhase, OpTrace};
use rattle_build::plugin::{wasm_has_custom_section, PluginReceipt};
use rattle_build::risk::{analyze_rust_source, RiskTier};
use rattle_build::sha256::{is_valid_sha256_hex, sha256_bytes, sha256_hex, Sha256};
use rattle_build::stdlib::{validate_stdlib_for_target, STD_LIBRARIES};
use rattle_build::steps::{
    emit_limit_flags, maybe_untracked_flag, validate_axioms_for_verdict, RattleStep,
};
use rattle_build::target::{HostFactRequirements, TargetTriple, VerificationTier};
use rattle_build::test_runner::{
    decode_hex_utf8, evaluate_process_status, parse_test_list, TestEntry, EXIT_PANIC,
};
use rattle_build::toolchain::{verify_elf64_static_musl, verify_sha256_sidecar};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const SEED: u64 = 0x5241_5454_4C45_1801;

struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }

    fn gen_bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = self.range(max_len + 1);
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push((self.next_u64() & 0xff) as u8);
        }
        out
    }

    fn gen_str(&mut self, alphabet: &[u8], max_len: usize) -> String {
        let len = self.range(max_len + 1);
        let mut s = String::with_capacity(len);
        for _ in 0..len {
            s.push(alphabet[self.range(alphabet.len())] as char);
        }
        s
    }
}

fn mk_tmp(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("rattle-w18-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir tmp");
    d
}

fn make_raw_ustar_header(name: &str, size: u64, mode: u64, typeflag: u8) -> [u8; 512] {
    let mut hdr = [0u8; 512];
    let nb = name.as_bytes();
    let nlen = nb.len().min(100);
    hdr[..nlen].copy_from_slice(&nb[..nlen]);
    let mode_s = format!("{mode:07o}\0");
    hdr[100..108].copy_from_slice(mode_s.as_bytes());
    hdr[108..116].copy_from_slice(b"0000000\0");
    hdr[116..124].copy_from_slice(b"0000000\0");
    let size_s = format!("{size:011o}\0");
    hdr[124..136].copy_from_slice(size_s.as_bytes());
    hdr[136..148].copy_from_slice(b"00000000000\0");
    hdr[148..156].fill(b' ');
    hdr[156] = typeflag;
    hdr[257..263].copy_from_slice(b"ustar\0");
    hdr[263..265].copy_from_slice(b"00");
    let cksum: u32 = hdr.iter().map(|&b| b as u32).sum();
    let ck_s = format!("{cksum:06o}\0 ");
    hdr[148..156].copy_from_slice(ck_s.as_bytes());
    hdr
}

fn append_tar_member(buf: &mut Vec<u8>, name: &str, mode: u64, typeflag: u8, data: &[u8]) {
    buf.extend_from_slice(&make_raw_ustar_header(name, data.len() as u64, mode, typeflag));
    buf.extend_from_slice(data);
    let rem = data.len() % 512;
    if rem != 0 {
        buf.resize(buf.len() + (512 - rem), 0);
    }
}

#[test]
fn fuzz_checked_tar_ustar_binary_4k() {
    let dir = mk_tmp("tar");
    let mut rng = SplitMix64::new(SEED ^ 0x0101);
    let tar_path = dir.join("fuzz.tar");
    let out_dir = dir.join("out");

    // 1. 2,000 structured adversarial mutations (must fail closed with Integrity).
    let bad_names = ["../escape", "./key", "/abs", "a/../b", ""];
    let bad_types = [b'1', b'2', b'3', b'4', b'6', b'x', b'g'];
    for i in 0..2_000usize {
        let mut buf = Vec::new();
        match i % 8 {
            0 => {
                // Corrupt header checksum.
                append_tar_member(&mut buf, "ok.bin", 0o644, b'0', b"payload");
                append_tar_member(&mut buf, "key", 0o644, b'0', b"deadbeef\n");
                buf.extend_from_slice(&[0u8; 1024]);
                buf[10] ^= 0x55;
            }
            1 => {
                // Forbidden typeflag (symlink/hardlink/fifo/pax).
                let tf = bad_types[rng.range(bad_types.len())];
                append_tar_member(&mut buf, "link.bin", 0o644, tf, b"");
                append_tar_member(&mut buf, "key", 0o644, b'0', b"deadbeef\n");
                buf.extend_from_slice(&[0u8; 1024]);
            }
            2 => {
                // Unsafe path (../, ./key, /abs, empty).
                let nm = bad_names[rng.range(bad_names.len())];
                append_tar_member(&mut buf, nm, 0o644, b'0', b"x");
                append_tar_member(&mut buf, "key", 0o644, b'0', b"deadbeef\n");
                buf.extend_from_slice(&[0u8; 1024]);
            }
            3 => {
                // Duplicate member name.
                append_tar_member(&mut buf, "dup.bin", 0o644, b'0', b"1");
                append_tar_member(&mut buf, "dup.bin", 0o644, b'0', b"2");
                append_tar_member(&mut buf, "key", 0o644, b'0', b"deadbeef\n");
                buf.extend_from_slice(&[0u8; 1024]);
            }
            4 => {
                // Non-trailing `key`.
                append_tar_member(&mut buf, "key", 0o644, b'0', b"deadbeef\n");
                append_tar_member(&mut buf, "tail.bin", 0o644, b'0', b"x");
                buf.extend_from_slice(&[0u8; 1024]);
            }
            5 => {
                // Oversized forged octal length.
                let sz = 100_000_000u64 + (rng.next_u64() % 500_000_000);
                buf.extend_from_slice(&make_raw_ustar_header("big.bin", sz, 0o644, b'0'));
                buf.extend_from_slice(&[0u8; 1024]);
            }
            6 => {
                // Leading `+` in octal size field (must be rejected by strict ASCII octal check).
                let mut hdr = make_raw_ustar_header("plus.bin", 0, 0o644, b'0');
                hdr[124..136].copy_from_slice(b"+0000000010\0");
                hdr[148..156].fill(b' ');
                let ck: u32 = hdr.iter().map(|&b| b as u32).sum();
                let ck_s = format!("{ck:06o}\0 ");
                hdr[148..156].copy_from_slice(ck_s.as_bytes());
                buf.extend_from_slice(&hdr);
                buf.extend_from_slice(&[0u8; 1536]);
            }
            _ => {
                // Wrong key.
                append_tar_member(&mut buf, "ok.bin", 0o644, b'0', b"payload");
                append_tar_member(&mut buf, "key", 0o644, b'0', b"wrongkey\n");
                buf.extend_from_slice(&[0u8; 1024]);
            }
        }
        fs::write(&tar_path, &buf).expect("write mutated tar");
        let res = verify_and_extract_checked_tar(&tar_path, "deadbeef", &out_dir);
        assert!(
            matches!(res, Err(Error::Integrity(_))),
            "seed={SEED:#x} iter={i} mutated tar must fail with Integrity, got {res:?}"
        );
    }

    // 2. 2,000 raw random binary blobs (must never panic, must reject).
    for i in 0..2_000usize {
        let raw = rng.gen_bytes(1024);
        fs::write(&tar_path, &raw).expect("write raw tar");
        let res = verify_and_extract_checked_tar(&tar_path, "deadbeef", &out_dir);
        assert!(res.is_err(), "seed={SEED:#x} raw_iter={i} random bytes must not verify");
    }

    // 3. Portable key edge cases (bin_dir = "/" must not explode).
    assert_eq!(portable_word("a/b/c", "/", ""), "a/b/c");
    assert!(validate_checked_inputs_and_args("/", "repo", &["external/repo/a"], &[]).is_err());
    assert!(compute_checked_key("aa", "out", "", &["ok"], &[("bb", "ok.rs")]).is_ok());

    // 4. Clean round-trip check.
    let src = dir.join("src");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::write(src.join("art.bin"), b"clean-bytes").expect("write art");
    write_checked_tar(&tar_path, &src, &["art.bin".to_string()], "deadbeef").expect("write clean");
    let extracted = verify_and_extract_checked_tar(&tar_path, "deadbeef", &out_dir).expect("extract");
    assert_eq!(extracted.len(), 1);
    assert_eq!(fs::read(out_dir.join("art.bin")).expect("read"), b"clean-bytes");

    let _ = fs::remove_dir_all(&dir);
}

fn make_static_elf64(e_machine: u16, phnum: u16, inject_interp_at: Option<usize>) -> Vec<u8> {
    let mut buf = vec![0u8; 64 + (phnum as usize) * 56];
    buf[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    buf[4] = 2; // ELFCLASS64
    buf[5] = 1; // ELFDATA2LSB
    buf[18..20].copy_from_slice(&e_machine.to_le_bytes());
    buf[32..40].copy_from_slice(&64u64.to_le_bytes());
    buf[54..56].copy_from_slice(&56u16.to_le_bytes());
    buf[56..58].copy_from_slice(&phnum.to_le_bytes());
    for i in 0..(phnum as usize) {
        let off = 64 + i * 56;
        let p_type: u32 = if inject_interp_at == Some(i) { 3 } else { 1 };
        buf[off..off + 4].copy_from_slice(&p_type.to_le_bytes());
    }
    buf
}

#[test]
fn fuzz_toolchain_elf64_and_sidecar_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0202);

    // 5,000 structured ELF64 mutations + 5,000 raw random bytes.
    for i in 0..5_000usize {
        let phnum = (rng.range(6) + 1) as u16;
        let mach = if i % 2 == 0 { 62u16 } else { 183u16 };
        match i % 5 {
            0 => {
                let good = make_static_elf64(mach, phnum, None);
                assert!(
                    verify_elf64_static_musl(&good, mach).is_ok(),
                    "seed={SEED:#x} iter={i} valid static ELF rejected"
                );
            }
            1 => {
                let idx = rng.range(phnum as usize);
                let bad = make_static_elf64(mach, phnum, Some(idx));
                assert!(matches!(
                    verify_elf64_static_musl(&bad, mach),
                    Err(Error::Integrity(_))
                ));
            }
            2 => {
                let bad = make_static_elf64(mach ^ 1, phnum, None);
                assert!(matches!(
                    verify_elf64_static_musl(&bad, mach),
                    Err(Error::Integrity(_))
                ));
            }
            3 => {
                let mut bad = make_static_elf64(mach, phnum, None);
                let cut = rng.range(bad.len());
                bad.truncate(cut);
                assert!(matches!(
                    verify_elf64_static_musl(&bad, mach),
                    Err(Error::Integrity(_))
                ));
            }
            _ => {
                let mut bad = make_static_elf64(mach, phnum, None);
                bad[32..40].copy_from_slice(&u64::MAX.to_le_bytes());
                assert!(matches!(
                    verify_elf64_static_musl(&bad, mach),
                    Err(Error::Integrity(_))
                ));
            }
        }
    }
    for _ in 0..5_000usize {
        let raw = rng.gen_bytes(256);
        let _ = verify_elf64_static_musl(&raw, 62);
    }

    // Sidecar verification fuzzing.
    let dir = mk_tmp("sidecar");
    let bin = dir.join("antt");
    fs::write(&bin, b"elf-payload").expect("write bin");
    let real_sha = sha256_hex(b"elf-payload");
    let sidecar = dir.join("antt.sha256");

    let bad_sidecars = [
        format!("{real_sha}  ../antt\n"),
        format!("{real_sha}  other_bin\n"),
        format!("{real_sha}  antt\nextra_line\n"),
        format!("{real_sha}  antt extra_tok\n"),
        format!("{}00  antt\n", real_sha),
    ];
    for s in &bad_sidecars {
        fs::write(&sidecar, s).expect("write bad sidecar");
        assert!(verify_sha256_sidecar(&bin, &sidecar).is_err());
    }
    fs::write(&sidecar, format!("{real_sha}  antt\n")).expect("write good sidecar");
    assert_eq!(verify_sha256_sidecar(&bin, &sidecar).expect("good sidecar"), real_sha);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_op_debug_jsonl_and_lifecycle_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0303);
    let alphabet = b"{}[]:,\"\\0123456789seqop_idkindstephaslubdtrcm \n";

    // 5,000 random JSONL lines (never panics).
    for _ in 0..5_000usize {
        let line = rng.gen_str(alphabet, 128);
        let _ = OpEvent::from_json_line(&line);
    }

    // 5,000 generated valid & fault-injected traces.
    for i in 0..5_000usize {
        let mut t = OpTrace::new();
        t.record("s", None, OpKind::SuperOp, "pipe", OpPhase::Start, 0, Some("k0".into()), "");
        let children = rng.range(4) + 1;
        for c in 0..children {
            let cid = format!("b{c}");
            t.record(
                &cid,
                Some("s".into()),
                OpKind::BuildOp,
                "step",
                OpPhase::Start,
                1,
                Some(format!("k{c}")),
                "",
            );
            t.record(
                &cid,
                Some("s".into()),
                OpKind::BuildOp,
                "step",
                OpPhase::Ok,
                5,
                Some(format!("k{c}")),
                "",
            );
        }
        t.record("s", None, OpKind::SuperOp, "pipe", OpPhase::Ok, 10, Some("k0".into()), "");

        assert!(
            t.validate_invariants().is_empty(),
            "seed={SEED:#x} iter={i} valid trace failed invariants"
        );
        let reparsed = OpTrace::from_jsonl(&t.to_jsonl()).expect("jsonl round-trip");
        assert_eq!(reparsed.events, t.events);

        // Inject one fault and verify detection.
        match i % 4 {
            0 => {
                t.record("s", None, OpKind::SuperOp, "pipe", OpPhase::CacheMiss, 11, None, "");
                assert!(t.validate_invariants().iter().any(|v| v.code == "EVENT_AFTER_TERMINAL"));
            }
            1 => {
                t.record("late", Some("s".into()), OpKind::BuildOp, "x", OpPhase::Start, 11, None, "");
                assert!(t
                    .validate_invariants()
                    .iter()
                    .any(|v| v.code == "CHILD_AFTER_PARENT_TERMINAL"));
            }
            2 => {
                t.record("self", Some("self".into()), OpKind::BuildOp, "x", OpPhase::Start, 11, None, "");
                assert!(t.validate_invariants().iter().any(|v| v.code == "SELF_PARENT"));
            }
            _ => {
                t.record("orphan", None, OpKind::BuildOp, "x", OpPhase::Start, 11, None, "");
                assert!(t.validate_invariants().iter().any(|v| v.code == "ORPHAN_OPEN_OP"));
            }
        }
    }
}

#[test]
fn fuzz_risk_rust_lexer_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0404);
    let toks = [
        "fn ", "if ", "for ", "while ", "loop ", "=> ", "&& ", "|| ", "{", "}", "// ", "/* ",
        " */", "\"unsafe { }\"", "r#\"extern \"C\"\"#", "'{'", "'}'", "\n", "unsafe ",
        "extern \"C\" ", "Command::new", "#[cfg(test)]\n", "mod tests {\n", "x",
    ];
    for i in 0..10_000usize {
        let count = rng.range(24) + 1;
        let mut src = String::new();
        for _ in 0..count {
            src.push_str(toks[rng.range(toks.len())]);
        }
        let m = analyze_rust_source("fuzz.rs", &src);
        assert!(m.risk_score <= 100, "seed={SEED:#x} iter={i} score > 100");
        assert_eq!(m.tier, RiskTier::from_score(m.risk_score));
    }

    // Comment/string isolation & #[cfg(test)] tail monotonicity.
    let base = "pub fn f() { let _ = \"unsafe { } extern \\\"C\\\"\"; // unsafe { }\n }\n";
    let m1 = analyze_rust_source("clean.rs", base);
    assert_eq!(m1.unsafe_blocks, 0);
    assert_eq!(m1.ffi_externs, 0);
    let with_tests = format!("{base}\n#[cfg(test)]\nmod tests {{ unsafe {{ let _ = 1; }} }}\n");
    let m2 = analyze_rust_source("clean.rs", &with_tests);
    assert_eq!(m1.risk_score, m2.risk_score);
    assert_eq!(m2.unsafe_blocks, 0);
}

#[test]
fn fuzz_manifest_structured_and_raw_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0505);

    // 5,000 structured Rattle.toml docs.
    for i in 0..5_000usize {
        let lim_key = if i % 3 == 0 {
            "not_a_real_limit"
        } else {
            LIMIT_KEYS[rng.range(LIMIT_KEYS.len())]
        };
        let threads_val: u64 = match i % 5 {
            0 => 0,
            1 => 4,
            2 => u64::from(u32::MAX) + 1,
            _ => (rng.range(16) + 1) as u64,
        };
        let toml = format!(
            "[package]\nname = \"pkg-{i}\"\nversion = \"0.1.0\"\n\n[build]\nthreads = {threads_val}\n\n[build.limits]\n{lim_key} = 100\n"
        );
        let res = Manifest::parse(&toml);
        if lim_key == "not_a_real_limit" || threads_val > u64::from(u32::MAX) {
            assert!(
                res.is_err(),
                "seed={SEED:#x} iter={i} bad manifest must fail closed: {toml}"
            );
        } else {
            let m = res.expect("valid manifest");
            assert_eq!(m.package.crate_name, format!("pkg_{i}"));
            assert!(m.build.threads >= 1);
        }
    }

    // 5,000 raw random TOML strings.
    let alphabet = b"[]=.#\"'0123456789abcdef_-\n ,{}truefals";
    for _ in 0..5_000usize {
        let raw = rng.gen_str(alphabet, 128);
        let _ = Manifest::parse(&raw);
    }
}

#[test]
fn fuzz_plugin_receipt_and_wasm_leb128_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0606);
    let hf_sha = TargetTriple::Wasm32UnknownUnknown.default_host_facts().canonical_sha256();
    let in_sha = sha256_hex(b"in-mir");
    let out_sha = sha256_hex(b"out-wasm");
    let plug_sha = sha256_hex(b"plugin-bin");

    // 5,000 mutated JSON receipts.
    let tiers = [
        "unproved",
        "verified-mir-only",
        "verified-wasm-refinement",
        "verified-e2e",
        "bogus",
    ];
    for i in 0..5_000usize {
        let tier = tiers[rng.range(tiers.len())];
        let holes = rng.range(3);
        let axioms = if i % 4 == 0 { "[123]" } else { "[]" };
        let json = format!(
            "{{\"schema_version\":1,\"target_triple\":\"wasm32-unknown-unknown\",\"host_facts_sha256\":\"{hf_sha}\",\"input_mir_sha256\":\"{in_sha}\",\"output_wasm_sha256\":\"{out_sha}\",\"plugin_bin_sha256\":\"{plug_sha}\",\"verification_tier\":\"{tier}\",\"proof_holes\":{holes},\"axioms\":{axioms}}}"
        );
        let res = PluginReceipt::parse_and_validate(
            &json,
            TargetTriple::Wasm32UnknownUnknown,
            &hf_sha,
            &in_sha,
            &out_sha,
            &plug_sha,
            false,
        );
        let must_fail = tier == "bogus"
            || tier == "verified-e2e"
            || tier == "verified-wasm-refinement"
            || axioms == "[123]"
            || (holes > 0 && tier != "unproved");
        if must_fail {
            assert!(
                res.is_err(),
                "seed={SEED:#x} iter={i} unsafe receipt accepted: {json}"
            );
        } else {
            assert!(res.is_ok(), "seed={SEED:#x} iter={i} valid receipt rejected: {res:?}");
        }
    }

    // 5,000 mutated binary WASM blobs for custom-section scanner.
    for i in 0..5_000usize {
        let mut wasm = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
        if i % 3 == 0 {
            // Valid custom section carrying `rattle_sab_layout`.
            let name = b"rattle_sab_layout";
            let payload_len = 1 + name.len();
            wasm.push(0x00); // custom section id
            wasm.push(payload_len as u8);
            wasm.push(name.len() as u8);
            wasm.extend_from_slice(name);
            assert_eq!(
                wasm_has_custom_section(&wasm, "rattle_sab_layout").expect("valid wasm"),
                true
            );
        } else {
            wasm.extend_from_slice(&rng.gen_bytes(64));
            let _ = wasm_has_custom_section(&wasm, "rattle_sab_layout");
        }
    }
}

#[test]
fn fuzz_test_runner_list_hex_and_status_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0707);

    // 4,000 test-list strings.
    let list_alpha = b"0123456789abc_ panicsignored\t\n";
    for _ in 0..4_000usize {
        let s = rng.gen_str(list_alpha, 96);
        let _ = parse_test_list(&s);
    }

    // 4,000 hex decode round-trips & invalid inputs.
    for i in 0..4_000usize {
        if i % 2 == 0 {
            let msg = rng.gen_str(b"hello world 0123456789!@#$", 32);
            let mut hex = String::with_capacity(msg.len() * 2);
            for b in msg.as_bytes() {
                if i % 4 == 0 {
                    hex.push_str(&format!("{b:02x}"));
                } else {
                    hex.push_str(&format!("{b:02X}"));
                }
            }
            assert_eq!(decode_hex_utf8(&hex).expect("hex roundtrip"), msg);
        } else {
            let bad = format!("{}z", rng.gen_str(b"0123456789abcdef", 15));
            assert!(decode_hex_utf8(&bad).is_err());
        }
    }

    // 2,000 signal vs exit-code matrix checks (signal must NEVER pass).
    let entry = TestEntry {
        id: "0".into(),
        name: "t".into(),
        expected: "panics".into(),
        expected_hex_text: String::new(),
    };
    for i in 0..2_000usize {
        let sig = (rng.range(31) + 1) as i32;
        assert!(!evaluate_process_status(&entry, None, Some(sig), "panicked: x").expect("sig"));
        assert!(!evaluate_process_status(&entry, Some(EXIT_PANIC), Some(sig), "").expect("sig2"));
        if i % 10 == 0 {
            assert!(evaluate_process_status(&entry, Some(EXIT_PANIC), None, "").expect("real panic"));
        }
    }
}

#[test]
fn fuzz_steps_target_stdlib_combinatorial_10k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0808);
    let steps = [
        RattleStep::Interface,
        RattleStep::Bodies,
        RattleStep::Contracts,
        RattleStep::Theorem,
        RattleStep::Typing,
        RattleStep::Verdict,
        RattleStep::Build,
    ];
    let triples = [
        TargetTriple::X86_64Linux,
        TargetTriple::Wasm32UnknownUnknown,
        TargetTriple::Wasm32Wasip1,
        TargetTriple::Wasm64UnknownUnknown,
    ];

    for i in 0..10_000usize {
        let step = steps[rng.range(steps.len())];
        let mut cfg = BuildConfig::default();
        cfg.needs_type_depth = if i % 2 == 0 { Some(64) } else { None };
        cfg.limits.insert("max_type_depth".to_string(), 32);
        let flags = emit_limit_flags(step, &cfg);
        let max_depth_count = flags.iter().filter(|f| f.as_str() == "--max-type-depth").count();
        assert!(max_depth_count <= 1, "seed={SEED:#x} iter={i} duplicate --max-type-depth");

        let complete = i % 3 == 0;
        let untracked = maybe_untracked_flag(step, complete);
        assert_eq!(
            untracked.is_some(),
            complete && matches!(step, RattleStep::Contracts | RattleStep::Theorem)
        );

        let triple = triples[rng.range(triples.len())];
        let lib = &STD_LIBRARIES[rng.range(STD_LIBRARIES.len())];
        let deps = BTreeMap::new();
        let ok = validate_stdlib_for_target(lib.name, &deps, triple).is_ok();
        assert_eq!(ok, lib.supports_target(triple));

        // Dotless axiom without image must fail verdict.
        assert!(validate_axioms_for_verdict(&["dotless".to_string()], false).is_err());
        assert!(validate_axioms_for_verdict(&["dotless".to_string()], true).is_ok());

        // HostFacts default for every triple is self-consistent.
        let hf = triple.default_host_facts();
        assert!(hf.validate_requirements(&HostFactRequirements::default()).is_ok());
    }
}

#[test]
fn fuzz_logic_hash_library_and_recipe_5k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0909);

    for i in 0..2_500usize {
        let a = rng.gen_bytes(16);
        let b = rng.gen_bytes(16);
        let out = hash_library_bytes(
            "demo",
            &[("A.antt".into(), a.clone()), ("B.antt".into(), b.clone())],
        );
        let parts: Vec<&str> = out.split_whitespace().collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0], "demo");
        assert!(is_valid_sha256_hex(parts[1]), "seed={SEED:#x} iter={i}");
    }

    // Upstream `hash_library.sh` contract: reordering distinct files changes the digest.
    let h1 = hash_library_bytes("x", &[("A".into(), b"alpha".to_vec()), ("B".into(), b"beta".to_vec())]);
    let h2 = hash_library_bytes("x", &[("B".into(), b"beta".to_vec()), ("A".into(), b"alpha".to_vec())]);
    assert_ne!(h1, h2);

    // Recipe JSON non-string deps must fail closed.
    let dir = mk_tmp("recipe");
    let rp = dir.join("recipe.json");
    let alphabet = b"{}[]:,\"\\0123456789logicnamesrc_dirdeps ";
    for _ in 0..2_499usize {
        let raw = rng.gen_str(alphabet, 96);
        fs::write(&rp, raw).expect("write recipe");
        let _ = parse_optional_recipe_json(&rp);
    }
    fs::write(&rp, r#"{"logic":[{"name":"core","src_dir":"src","deps":["ok", 42]}]}"#).expect("write");
    assert!(parse_optional_recipe_json(&rp).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_fs_safe_and_cas_traversal_1k() {
    let dir = mk_tmp("cas-trav");
    let cas = CasStore::new(&dir.join("cas"));
    let src = dir.join("payload.bin");
    fs::write(&src, b"cas-integrity-test").expect("write src");

    let bad_names = ["", ".", "..", "a/b", "a\\b", "/abs", "a\0b"];
    let mut rng = SplitMix64::new(SEED ^ 0x0A0A);

    for i in 0..500usize {
        let bad = bad_names[rng.range(bad_names.len())];
        let k = sha256_hex(format!("bad-{i}").as_bytes());
        assert!(matches!(
            cas.keep(&k, &[(bad.to_string(), src.clone(), false)]),
            Err(Error::Integrity(_))
        ));
    }

    // Staging dir prefix sanitization must never escape tmp_root.
    let tmp_root = dir.join("stage_root");
    fs::create_dir_all(&tmp_root).expect("mkdir stage_root");
    for i in 0..250usize {
        let prefix = rng.gen_str(b"../\\abc0123_-", 16);
        let staged = create_staging_dir(&tmp_root, &prefix).expect("create_staging_dir");
        assert!(
            staged.starts_with(&tmp_root),
            "seed={SEED:#x} iter={i} staging dir escaped root: {}",
            staged.display()
        );
        let _ = fs::remove_dir_all(&staged);
    }

    // CasKeyInputs delimiter smuggling must never collide.
    for i in 0..250usize {
        let mut a = CasKeyInputs {
            step: RattleStep::Verdict,
            target_triple: TargetTriple::X86_64Linux,
            host_facts: TargetTriple::X86_64Linux.default_host_facts(),
            rattle_bin_sha256: "11".repeat(32),
            antt_bin_sha256: None,
            driver_bin_sha256: "22".repeat(32),
            host_syscall_table_sha256: "33".repeat(32),
            plugin_bin_sha256s: vec![],
            checked_logic_tree_sha256: "none".into(),
            logic_hashes_sha256: "none".into(),
            package_name: format!("p{i}\0x"),
            crate_name: "c".into(),
            uses_core: true,
            sliced: false,
            const_eval: false,
            needs_type_depth: None,
            debug_assertions: false,
            edition: Some("2024".into()),
            features: vec![],
            axioms: vec![],
            logic_axioms: vec![],
            unproved_modules: vec![],
            limits: BTreeMap::new(),
            env: BTreeMap::new(),
            src_tree_sha256: "44".repeat(32),
            specs_tree_sha256: "55".repeat(32),
            lemmas_tree_sha256: "66".repeat(32),
            proofs_tree_sha256: "77".repeat(32),
            dep_digests: BTreeMap::new(),
            verification_tier: VerificationTier::VerifiedE2e,
        };
        let mut b = a.clone();
        a.package_name = format!("p{i}");
        b.crate_name = "x\0c".into();
        assert_ne!(a.action_key(), b.action_key());
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_sha256_streaming_and_conformance_5k() {
    let mut rng = SplitMix64::new(SEED ^ 0x0B0B);

    // 2,500 streaming chunk-split SHA-256 equivalence checks.
    for i in 0..2_500usize {
        let data = rng.gen_bytes(512);
        let oneshot = sha256_bytes(&data);
        let mut h = Sha256::new();
        let mut pos = 0usize;
        while pos < data.len() {
            let step = (rng.range(17) + 1).min(data.len() - pos);
            h.update(&data[pos..pos + step]);
            pos += step;
        }
        let streamed = h.finalize();
        assert_eq!(oneshot, streamed, "seed={SEED:#x} iter={i} sha256 streaming mismatch");
        let hex = sha256_hex(&data);
        assert!(is_valid_sha256_hex(&hex));
        assert!(!is_valid_sha256_hex(&hex.to_uppercase()));
    }

    // 2,500 random ledger markdown snippets.
    let md_alpha = b"- []x*`W0123456789AB.ENV_GATE \n";
    for _ in 0..2_500usize {
        let md = rng.gen_str(md_alpha, 160);
        let tickets = parse_ledger_tickets(&md);
        let checked = tickets.iter().filter(|t| t.checked).count();
        assert!(checked <= tickets.len());
    }
}
