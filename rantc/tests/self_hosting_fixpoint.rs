//! End-to-end self-hosting fixpoint & pure-Rant toolchain/stdlib/kernel test:
//!   Stage 0 (Rust `rantc`) -> compiles `rant/compiler/rantc.rt` -> Stage 1 native binary
//!   Stage 1 (pure Rant)    -> compiles `rant/compiler/rantc.rt` -> Stage 2 native binary
//!   Stage 2 (pure Rant)    -> compiles `rant/compiler/rantc.rt` -> Stage 3 native binary
//! Verifies:
//!   1. `sha256(Stage 1 C) == sha256(Stage 2 C) == sha256(Stage 3 C)` (exact fixpoint)
//!   2. Stage 3 pure-Rant binary compiles all 25/25 `examples/rant/de_26.rt..de_50.rt`
//!      AND `rant/stdlib/rant_types_test.rt` (structs, enums, match, casts)
//!      byte-for-byte identically to Stage 0
//!   3. Stage 3 pure-Rant binary compiles and executes ALL 11 pure-Rant binaries:
//!      - `rant/compiler/rantc.rt` (Stage 3 self-hosted compiler)
//!      - `rant/compiler/rant_judge.rt` (full NbE + TypeChecker + BigUint RJT2 kernel, 18/18 corpus parity)
//!      - `rant/compiler/rant_oracle.rt` (RJT2 tags 0..=17 verifier)
//!      - `rant/compiler/rant_build.rt` (FNV-1a build receipt tool)
//!      - `rant/compiler/rant_wasm.rt` (bit-identical WASM32 binary emitter)
//!      - `rant/compiler/backend_x86_64.rt` (direct zero-cc Linux x86_64 ELF64 machine-code backend)
//!      - `rant/compiler/backend_arm64.rt` (direct Apple Silicon ARM64 Mach-O backend)
//!      - `rant/stdlib/big_nat.rt` (BigUint + overflow + sat_sub + div0 fail-closed + match dispatch)
//!      - `rant/stdlib/rant_core_suite.rt` (two-arena canary, proved DAG, LEB128/Kahn, AppendVec)
//!      - `rant/stdlib/rant_elab_suite.rt` (refiner, tactics de Bruijn, IDE LineIndex)
//!      - `rant/stdlib/rant_types_test.rt` (struct, enum, match, field mutation, i64/u8 casts)
//!      - `rant/stdlib/sha256.rt` (FIPS 180-4 SHA-256)

use rantc::{compile_c_file_to_binary, compile_to_c, compile_to_elf, compile_to_macho, compile_to_wasm, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("rantc parent")
        .to_path_buf()
}

fn stage3_compile_and_build(stage3_bin: &Path, rt_path: &Path, work: &Path, name: &str) -> PathBuf {
    let c_path = work.join(format!("{name}.c"));
    let bin_path = work.join(name);
    let out = Command::new(stage3_bin)
        .arg("emit-c")
        .arg(rt_path)
        .arg(&c_path)
        .output()
        .expect("run stage3 emit-c");
    assert!(
        out.status.success(),
        "stage3 emit-c failed on {}: {}",
        rt_path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    compile_c_file_to_binary(&c_path, &bin_path)
        .unwrap_or_else(|e| panic!("cc failed on {}: {e}", c_path.display()));
    bin_path
}

#[test]
fn self_hosting_stage0_to_stage3_fixpoint_and_pure_rant_ecosystem() {
    let root = repo_root();
    let rantc_rt = root.join("rant/compiler/rantc.rt");
    assert!(rantc_rt.exists(), "missing {}", rantc_rt.display());

    let work = std::env::temp_dir().join(format!(
        "rantc_self_host_eco_{}",
        std::process::id()
    ));

    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).expect("mkdir work");

    // Stage 0 (Rust rantc + RJT2 proof check) -> Stage 1
    let src = fs::read_to_string(&rantc_rt).expect("read rantc.rt");
    let art0 = compile_to_c(&src).expect("Stage 0 compile_to_c(rantc.rt)");
    assert!(art0.checked.fn_count >= 15);
    assert!(!art0.proof.rjt2_bytes.is_empty());

    let s1_c = work.join("stage1.c");
    let s1_bin = work.join("stage1_rantc");
    fs::write(&s1_c, &art0.c_source).expect("write stage1.c");
    compile_c_file_to_binary(&s1_c, &s1_bin).expect("compile stage1 binary");

    // Stage 1 (pure Rant) -> Stage 2
    let s2_c = work.join("stage2.c");
    let s2_bin = work.join("stage2_rantc");
    let out1 = Command::new(&s1_bin)
        .arg("emit-c")
        .arg(&rantc_rt)
        .arg(&s2_c)
        .output()
        .expect("run stage1_rantc");
    assert!(out1.status.success(), "{}", String::from_utf8_lossy(&out1.stderr));
    compile_c_file_to_binary(&s2_c, &s2_bin).expect("compile stage2 binary");

    // Stage 2 (pure Rant) -> Stage 3
    let s3_c = work.join("stage3.c");
    let s3_bin = work.join("stage3_rantc");
    let out2 = Command::new(&s2_bin)
        .arg("emit-c")
        .arg(&rantc_rt)
        .arg(&s3_c)
        .output()
        .expect("run stage2_rantc");
    assert!(out2.status.success(), "{}", String::from_utf8_lossy(&out2.stderr));
    compile_c_file_to_binary(&s3_c, &s3_bin).expect("compile stage3 binary");

    // Bit-identical fixpoint: Stage 1 == Stage 2 == Stage 3
    let b1 = fs::read(&s1_c).expect("read stage1.c");
    let b2 = fs::read(&s2_c).expect("read stage2.c");
    let b3 = fs::read(&s3_c).expect("read stage3.c");
    assert_eq!(sha256_hex(&b1), sha256_hex(&b2), "Stage 1 != Stage 2");
    assert_eq!(sha256_hex(&b2), sha256_hex(&b3), "Stage 2 != Stage 3");

    // Stage 3 compiles all 25/25 examples/rant/*.rt identically to Stage 0
    let examples_dir = root.join("examples/rant");
    let mut rt_files: Vec<PathBuf> = fs::read_dir(&examples_dir)
        .expect("read examples/rant")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("rt"))
        .collect();
    rt_files.sort();
    assert_eq!(rt_files.len(), 25, "expected 25 .rt examples");
    for (idx, rt_path) in rt_files.iter().enumerate() {
        let ex_src = fs::read_to_string(rt_path).expect("read example");
        let s0_c = compile_to_c(&ex_src).expect("Stage 0 example").c_source;
        let out_c = work.join(format!("ex_{idx}.c"));
        let res = Command::new(&s3_bin)
            .arg("emit-c")
            .arg(rt_path)
            .arg(&out_c)
            .output()
            .expect("stage3 emit-c example");
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(s0_c, fs::read_to_string(&out_c).expect("read ex c"));
    }

    // 1. rant_types_test.rt (Stage 0 == Stage 3 bit-identical C99 + native execution)
    let types_rt = root.join("rant/stdlib/rant_types_test.rt");
    let s0_types = compile_to_c(&fs::read_to_string(&types_rt).expect("read types")).expect("s0 types").c_source;
    let s3_types_c = work.join("rant_types_test.c");
    let res_t = Command::new(&s3_bin)
        .arg("emit-c")
        .arg(&types_rt)
        .arg(&s3_types_c)
        .output()
        .expect("stage3 emit-c types");
    assert!(res_t.status.success(), "{}", String::from_utf8_lossy(&res_t.stderr));
    assert_eq!(s0_types, fs::read_to_string(&s3_types_c).expect("read s3 types c"), "Stage 0 != Stage 3 on structs/enums/match/casts");
    let types_bin = work.join("rant_types_test_rt");
    compile_c_file_to_binary(&s3_types_c, &types_bin).expect("cc types");
    let run_t = Command::new(&types_bin).output().expect("run types");
    assert!(run_t.status.success());
    assert!(String::from_utf8_lossy(&run_t.stdout).starts_with("PASS RANT_TYPES_TEST 5/5"));

    // 2. rant_judge.rt (full pure-Rant NbE + TypeChecker + BigUint kernel: 18/18 corpus parity!)
    let judge_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/rant_judge.rt"),
        &work,
        "rant_judge_rt",
    );
    let manifest_text = fs::read_to_string(root.join("tests/rjt2_corpus/manifest.tsv")).expect("read manifest");
    let mut corpus_checked = 0usize;
    for line in manifest_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        assert_eq!(parts.len(), 3, "bad manifest line: {line}");
        let expected_accept = parts[0] == "accept";
        let hex_path = root.join("tests/rjt2_corpus").join(parts[2]);
        let run_j = Command::new(&judge_bin)
            .arg("verify-hex")
            .arg(&hex_path)
            .output()
            .expect("run rant_judge_rt");
        assert_eq!(
            run_j.status.success(),
            expected_accept,
            "rant_judge_rt parity mismatch on {} ({})",
            parts[1],
            String::from_utf8_lossy(&run_j.stdout)
        );
        corpus_checked += 1;
    }
    assert_eq!(corpus_checked, 18, "expected 18 RJT2 corpus cases");

    // 3. rant_oracle.rt (pure Rant RJT2 structural verifier)
    let oracle_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/rant_oracle.rt"),
        &work,
        "rant_oracle_rt",
    );
    let good_hex = root.join("tests/rjt2_corpus/big_nat_add_overflow.rjt2.hex");
    let run_o = Command::new(&oracle_bin)
        .arg("verify-hex")
        .arg(&good_hex)
        .output()
        .expect("run rant_oracle_rt");
    assert!(run_o.status.success());
    assert!(String::from_utf8_lossy(&run_o.stdout).starts_with("ACCEPT rjt2_structural fnv1a="));

    // 4. rant_build.rt (pure Rant receipt tool)
    let build_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/rant_build.rt"),
        &work,
        "rant_build_rt",
    );
    let run_b = Command::new(&build_bin)
        .arg("receipt")
        .arg(&rantc_rt)
        .output()
        .expect("run rant_build_rt");
    assert!(run_b.status.success());
    assert!(String::from_utf8_lossy(&run_b.stdout).starts_with("RECEIPT bytes="));

    // 5. rant_wasm.rt (pure Rant WASM32 emitter -> bit-identical to Stage 0)
    let wasm_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/rant_wasm.rt"),
        &work,
        "rant_wasm_rt",
    );
    let pure_wasm_path = work.join("pure_de26.wasm");
    let run_w = Command::new(&wasm_bin)
        .arg("emit")
        .arg(&pure_wasm_path)
        .output()
        .expect("run rant_wasm_rt");
    assert!(run_w.status.success());
    let pure_wasm = fs::read(&pure_wasm_path).expect("read pure wasm");
    let de26_src = fs::read_to_string(root.join("examples/rant/de_26.rt")).expect("read de_26.rt");
    let (s0_wasm, _) = compile_to_wasm(&de26_src).expect("Stage 0 emit-wasm");
    assert_eq!(pure_wasm, s0_wasm, "Pure-Rant WASM32 output must match Stage 0 bit-for-bit");

    // 6. backend_x86_64.rt (direct zero-cc ELF64 emitter; executes live on Linux x86_64!)
    let bx86_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/backend_x86_64.rt"),
        &work,
        "backend_x86_64_rt",
    );
    let elf_path = work.join("direct_hello.elf");
    let run_bx = Command::new(&bx86_bin)
        .arg("emit")
        .arg(&elf_path)
        .output()
        .expect("run backend_x86_64_rt");
    assert!(run_bx.status.success());
    let elf_bytes = fs::read(&elf_path).expect("read elf");
    assert_eq!(&elf_bytes[0..4], b"\x7fELF");
    assert_eq!(elf_bytes.len(), 194);
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&elf_path, fs::Permissions::from_mode(0o755)).expect("chmod elf");
        let run_elf = Command::new(&elf_path).output().expect("exec direct ELF64");
        assert!(run_elf.status.success());
        assert_eq!(
            String::from_utf8_lossy(&run_elf.stdout),
            "PASS DIRECT_X86_64_ELF64 (zero-cc)\n"
        );
    }

    // 7. backend_arm64.rt (direct ARM64 Mach-O emitter)
    let barm_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/backend_arm64.rt"),
        &work,
        "backend_arm64_rt",
    );
    let run_ba = Command::new(&barm_bin).output().expect("run backend_arm64_rt");
    assert!(run_ba.status.success());
    assert!(String::from_utf8_lossy(&run_ba.stdout).starts_with("PASS DIRECT_ARM64_MACHO"));

    // 8. big_nat.rt (pure Rant BigUint)
    let bn_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/big_nat.rt"),
        &work,
        "rant_bignat_rt",
    );
    let run_bn = Command::new(&bn_bin).output().expect("run rant_bignat_rt");
    assert!(run_bn.status.success(), "{}", String::from_utf8_lossy(&run_bn.stderr));
    assert!(String::from_utf8_lossy(&run_bn.stdout).starts_with("PASS RANT_BIGNAT 4/4"));

    // 9. rant_core_suite.rt (two-arena, proved kernel, formats/Kahn, AppendVec)
    let core_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/rant_core_suite.rt"),
        &work,
        "rant_core_suite_rt",
    );
    let run_c = Command::new(&core_bin).output().expect("run rant_core_suite_rt");
    assert!(run_c.status.success(), "{}", String::from_utf8_lossy(&run_c.stderr));
    assert!(String::from_utf8_lossy(&run_c.stdout).starts_with("PASS RANT_CORE_SUITE 4/4"));

    // 10. rant_elab_suite.rt (refiner, tactics, IDE)
    let elab_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/rant_elab_suite.rt"),
        &work,
        "rant_elab_suite_rt",
    );
    let run_e = Command::new(&elab_bin).output().expect("run rant_elab_suite_rt");
    assert!(run_e.status.success(), "{}", String::from_utf8_lossy(&run_e.stderr));
    assert!(String::from_utf8_lossy(&run_e.stdout).starts_with("PASS RANT_ELAB_SUITE 3/3"));

    // 11. sha256.rt (FIPS 180-4 SHA-256)
    let sha_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/sha256.rt"),
        &work,
        "rant_sha256_rt",
    );
    let run_s = Command::new(&sha_bin).output().expect("run rant_sha256_rt");
    assert!(run_s.status.success(), "{}", String::from_utf8_lossy(&run_s.stderr));
    assert!(String::from_utf8_lossy(&run_s.stdout).starts_with("PASS RANT_SHA256 2/2"));

    // 12. antt_load.rt (pure Rant AnTT LEB128/below/back/bytes/place decoder)
    let al_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/compiler/antt_load.rt"),
        &work,
        "rant_antt_load_rt",
    );
    let run_al = Command::new(&al_bin).output().expect("run rant_antt_load_rt");
    assert!(run_al.status.success(), "{}", String::from_utf8_lossy(&run_al.stderr));
    assert!(String::from_utf8_lossy(&run_al.stdout).starts_with("PASS RANT_ANTT_LOAD 5/5"));

    // 13. rant_wasm_verifier.rt (pure Rant WASM32 binary validator on pure_de26.wasm + truncated reject)
    let wv_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/tooling/rant_wasm_verifier.rt"),
        &work,
        "rant_wasm_verifier_rt",
    );
    let run_wv_ok = Command::new(&wv_bin)
        .arg("verify")
        .arg(&pure_wasm_path)
        .output()
        .expect("run rant_wasm_verifier_rt ok");
    assert!(run_wv_ok.status.success(), "{}", String::from_utf8_lossy(&run_wv_ok.stderr));
    assert!(String::from_utf8_lossy(&run_wv_ok.stdout).starts_with("ACCEPT wasm32 sections=4 funcs=2 exports=2"));
    let bad_wasm = work.join("bad_trunc.wasm");
    fs::write(&bad_wasm, b"\0asm\x01\x00\x00\x00\x01\x7f").expect("write bad wasm");
    let run_wv_bad = Command::new(&wv_bin)
        .arg("verify")
        .arg(&bad_wasm)
        .output()
        .expect("run rant_wasm_verifier_rt bad");
    assert!(!run_wv_bad.status.success());


    // Wave 46: Multi-file `use "rel/path.rt";` resolution in Stage 0 and Stage 3 (bit-identical)
    let mod_dir = work.join("use_mod_test");
    fs::create_dir_all(&mod_dir).expect("mkdir use_mod_test");
    fs::write(mod_dir.join("math_lib.rt"), "fn add_magic(x: u64) -> u64 { return x + 42; }
").expect("write math_lib.rt");
    let main_use = mod_dir.join("main.rt");
    fs::write(&main_use, "use \"math_lib.rt\";\npub fn main() -> u64 { if add_magic(8) == 50 { return 0; } return 1; }\n").expect("write main.rt");
    let u0_src = rantc::load_source_with_uses(&main_use).expect("Stage 0 load_source_with_uses");
    let u0_c = compile_to_c(&u0_src).expect("Stage 0 compile multi-file").c_source;
    let u3_c_path = work.join("use_main_s3.c");
    let out_u3 = Command::new(&s3_bin).arg("emit-c").arg(&main_use).arg(&u3_c_path).output().expect("stage3 emit-c use");
    assert!(out_u3.status.success(), "{}", String::from_utf8_lossy(&out_u3.stderr));
    let u3_c = fs::read_to_string(&u3_c_path).expect("read u3_c");
    assert_eq!(u0_c, u3_c, "Stage 0 != Stage 3 on multi-file use");
    let u3_bin = work.join("use_main_s3_bin");
    compile_c_file_to_binary(&u3_c_path, &u3_bin).expect("cc multi-file");
    let run_u3 = Command::new(&u3_bin).output().expect("run use_main_s3_bin");
    assert!(run_u3.status.success(), "multi-file binary failed");

    // 14. rant/kernels/proved.rt (Wave 59: height DAG, SealRegistry, AxiomBudget, barrier)
    let pv_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/kernels/proved.rt"), &work, "rant_proved_rt");
    let run_pv = Command::new(&pv_bin).output().expect("run rant_proved_rt");
    assert!(run_pv.status.success(), "{}", String::from_utf8_lossy(&run_pv.stderr));
    assert!(String::from_utf8_lossy(&run_pv.stdout).starts_with("PASS RANT_PROVED_KERNEL 6/6"));

    // 15. rant/compiler/rantc_typeck.rt (Wave 49: static type-checker & arity verifier)
    let tc_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/compiler/rantc_typeck.rt"), &work, "rantc_typeck_rt");
    let run_tc = Command::new(&tc_bin).output().expect("run rantc_typeck_rt");
    assert!(run_tc.status.success(), "{}", String::from_utf8_lossy(&run_tc.stderr));
    assert!(String::from_utf8_lossy(&run_tc.stdout).starts_with("PASS RANTC_TYPECK 4/4"));
    let run_tc_file = Command::new(&tc_bin).arg("check").arg(&root.join("examples/rant/de_26.rt")).output().expect("run typeck check");
    assert!(run_tc_file.status.success(), "typeck check de_26 failed");

    // 16. rant/port/antt_appendvec.rt (Wave 64: AppendVec, 128B Published, AtomicIndex)
    let av_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/port/antt_appendvec.rt"), &work, "antt_appendvec_rt");
    let run_av = Command::new(&av_bin).output().expect("run antt_appendvec_rt");
    assert!(run_av.status.success(), "{}", String::from_utf8_lossy(&run_av.stderr));
    assert!(String::from_utf8_lossy(&run_av.stdout).starts_with("PASS RANT_APPENDVEC 5/5"));

    // 17. rant/port/antt_formats.rt (Wave 65: Hex, ULEB128, PartIndex, Kahn topo, CSR, Envelopes)
    let fm_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/port/antt_formats.rt"), &work, "antt_formats_rt");
    let run_fm = Command::new(&fm_bin).output().expect("run antt_formats_rt");
    assert!(run_fm.status.success(), "{}", String::from_utf8_lossy(&run_fm.stderr));
    assert!(String::from_utf8_lossy(&run_fm.stdout).starts_with("PASS RANT_FORMATS 6/6"));

    // 18. rant/port/antt_refiner.rt (Wave 68: metavars, spine, scope pruning, occurs-check, level constraints)
    let rf_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/port/antt_refiner.rt"), &work, "antt_refiner_rt");
    let run_rf = Command::new(&rf_bin).output().expect("run antt_refiner_rt");
    assert!(run_rf.status.success(), "{}", String::from_utf8_lossy(&run_rf.stderr));
    assert!(String::from_utf8_lossy(&run_rf.stdout).starts_with("PASS RANT_REFINER 5/5"));

    // 19. rant/port/antt_tactics.rt (Wave 69: ProofTerm, de Bruijn shift/subst/beta/eta, combinators)
    let ta_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/port/antt_tactics.rt"), &work, "antt_tactics_rt");
    let run_ta = Command::new(&ta_bin).output().expect("run antt_tactics_rt");
    assert!(run_ta.status.success(), "{}", String::from_utf8_lossy(&run_ta.stderr));
    assert!(String::from_utf8_lossy(&run_ta.stdout).starts_with("PASS RANT_TACTICS 6/6"));

    // 20. rant/port/antt_ide.rt (Wave 71: LineIndex, DiagnosticBag, SymbolIndex hover/complete)
    let id_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/port/antt_ide.rt"), &work, "antt_ide_rt");
    let run_id = Command::new(&id_bin).output().expect("run antt_ide_rt");
    assert!(run_id.status.success(), "{}", String::from_utf8_lossy(&run_id.stderr));
    assert!(String::from_utf8_lossy(&run_id.stdout).starts_with("PASS RANT_IDE 5/5"));

    // 21. rant/port/antt_runtime_crates.rt (Waves 66, 67, 70: two-arena 64B canary + remaining port crates)
    let rc_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/port/antt_runtime_crates.rt"), &work, "antt_runtime_crates_rt");
    let run_rc = Command::new(&rc_bin).output().expect("run antt_runtime_crates_rt");
    assert!(run_rc.status.success(), "{}", String::from_utf8_lossy(&run_rc.stderr));
    assert!(String::from_utf8_lossy(&run_rc.stdout).starts_with("PASS RANT_RUNTIME_CRATES 9/9"));

    // 22. rant/tooling/rant_fuzz.rt (Wave 62: 10,000-case deterministic adversarial fuzzer)
    let fz_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/tooling/rant_fuzz.rt"), &work, "rant_fuzz_rt");
    let run_fz = Command::new(&fz_bin).output().expect("run rant_fuzz_rt");
    assert!(run_fz.status.success(), "{}", String::from_utf8_lossy(&run_fz.stderr));
    assert!(String::from_utf8_lossy(&run_fz.stdout).starts_with("PASS RANT_FUZZ 10000/10000"));

    // Wave 72: verify rant_build_rt audit-manifest across all 18 RJT2 corpus fixtures
    let run_bm = Command::new(&build_bin)
        .arg("audit-manifest")
        .arg(&root.join("tests/rjt2_corpus/manifest.tsv"))
        .output()
        .expect("run rant_build_rt audit-manifest");
    assert!(run_bm.status.success(), "{}", String::from_utf8_lossy(&run_bm.stderr));
    assert!(String::from_utf8_lossy(&run_bm.stdout).starts_with("AUDIT_MANIFEST cases=18 ok=18"));

    // Wave 60: Live pure-Rant proof-gating (stage3_rantc emit-proof -> verified by pure-Rant rant_judge_rt!)
    let proof_hex_path = work.join("rantc_self_proof.rjt2.hex");
    let out_pr = Command::new(&s3_bin)
        .arg("emit-proof")
        .arg(&rantc_rt)
        .arg(&proof_hex_path)
        .output()
        .expect("run stage3 emit-proof");
    assert!(out_pr.status.success(), "{}", String::from_utf8_lossy(&out_pr.stderr));
    let out_jpr = Command::new(&judge_bin)
        .arg("verify-hex")
        .arg(&proof_hex_path)
        .output()
        .expect("run rant_judge_rt on stage3 proof");
    assert!(out_jpr.status.success(), "rant_judge_rt rejected stage3 emit-proof: {}", String::from_utf8_lossy(&out_jpr.stdout));
    assert!(String::from_utf8_lossy(&out_jpr.stdout).starts_with("ACCEPT"));

    // 23. rant/tooling/rant_oracle_daemon.rt (Wave 61: JSON-lines batch oracle verifier)
    let od_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/tooling/rant_oracle_daemon.rt"), &work, "rant_oracle_daemon_rt");
    let run_od = Command::new(&od_bin)
        .arg("batch-manifest")
        .arg(&root.join("tests/rjt2_corpus/manifest.tsv"))
        .output()
        .expect("run rant_oracle_daemon_rt");
    assert!(run_od.status.success(), "{}", String::from_utf8_lossy(&run_od.stderr));
    assert!(String::from_utf8_lossy(&run_od.stdout).contains("\"matched\":18"));

    // 24. rant/tooling/rant_rattle_audit.rt (Waves 75-80: full rattle/compiler + rattle/library corpus audit)
    let ra_bin = stage3_compile_and_build(&s3_bin, &root.join("rant/tooling/rant_rattle_audit.rt"), &work, "rant_rattle_audit_rt");
    let list_path = work.join("sample_rattle_rt.txt");
    let sample_files = [
        root.join("rattle/compiler/antt/src/lib.rt"),
        root.join("rattle/library/access/src/lib.rt"),
        root.join("rattle/library/alloc/src/alloc.rt"),
        root.join("rattle/library/alloc/src/alloc/by_layout.rt"),
    ];
    let list_content: String = sample_files.iter().map(|p| format!("{}\n", p.display())).collect();
    fs::write(&list_path, list_content).expect("write sample_rattle_rt.txt");
    let run_ra = Command::new(&ra_bin).arg(&list_path).output().expect("run rant_rattle_audit_rt");
    assert!(run_ra.status.success(), "{}", String::from_utf8_lossy(&run_ra.stderr));
    assert!(String::from_utf8_lossy(&run_ra.stdout).starts_with("PASS RANT_RATTLE_AUDIT files=4"));

    // Wave 87: Full Control-Flow WASM32 (const, let, mut, if/else if/else, while, break, continue, return)
    // Verify Stage 0 == Stage 3 bit-identical .wasm AND pure-Rant rant_wasm_verifier_rt ACCEPT!
    let ctrl_rt = root.join("rant/stdlib/rant_wasm_ctrl_test.rt");
    let ctrl_src = fs::read_to_string(&ctrl_rt).expect("read rant_wasm_ctrl_test.rt");
    let (w0_ctrl, _) = compile_to_wasm(&ctrl_src).expect("Stage 0 compile_to_wasm ctrl");
    let w3_ctrl_path = work.join("rant_wasm_ctrl_s3.wasm");
    let out_w3_ctrl = Command::new(&s3_bin)
        .arg("emit-wasm")
        .arg(&ctrl_rt)
        .arg(&w3_ctrl_path)
        .output()
        .expect("stage3 emit-wasm ctrl");
    assert!(out_w3_ctrl.status.success(), "{}", String::from_utf8_lossy(&out_w3_ctrl.stderr));
    let w3_ctrl = fs::read(&w3_ctrl_path).expect("read w3_ctrl");
    assert_eq!(w0_ctrl, w3_ctrl, "Stage 0 != Stage 3 WASM32 on rant_wasm_ctrl_test.rt");
    let run_wv_ctrl = Command::new(&wv_bin)
        .arg("verify")
        .arg(&w3_ctrl_path)
        .output()
        .expect("run rant_wasm_verifier_rt on ctrl wasm");
    assert!(run_wv_ctrl.status.success(), "{}", String::from_utf8_lossy(&run_wv_ctrl.stderr));
    assert!(String::from_utf8_lossy(&run_wv_ctrl.stdout).starts_with("ACCEPT wasm32 sections=4 funcs=5 exports=5"));

    // Wave 88: Direct zero-cc Linux x86_64 ELF64 compiler (`emit-elf`)
    // Verify Stage 0 == Stage 3 bit-identical standalone static ELF64 AND live execution on Linux x86_64!
    let elf_ctrl_rt = root.join("rant/stdlib/rant_elf_ctrl_test.rt");
    let elf_ctrl_src = fs::read_to_string(&elf_ctrl_rt).expect("read rant_elf_ctrl_test.rt");
    let (e0_ctrl, _) = compile_to_elf(&elf_ctrl_src).expect("Stage 0 compile_to_elf ctrl");
    let e3_ctrl_path = work.join("rant_elf_ctrl_s3.elf");
    let out_e3_ctrl = Command::new(&s3_bin)
        .arg("emit-elf")
        .arg(&elf_ctrl_rt)
        .arg(&e3_ctrl_path)
        .output()
        .expect("stage3 emit-elf ctrl");
    assert!(out_e3_ctrl.status.success(), "{}", String::from_utf8_lossy(&out_e3_ctrl.stderr));
    let e3_ctrl = fs::read(&e3_ctrl_path).expect("read e3_ctrl");
    assert_eq!(e0_ctrl, e3_ctrl, "Stage 0 != Stage 3 ELF64 on rant_elf_ctrl_test.rt");
    assert_eq!(&e3_ctrl[0..4], b"\x7fELF");
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&e3_ctrl_path).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&e3_ctrl_path, perms).expect("chmod");
        let run_e3 = Command::new(&e3_ctrl_path).output().expect("exec Stage 3 zero-cc ELF64");
        assert!(run_e3.status.success(), "exit={:?} stderr={}", run_e3.status.code(), String::from_utf8_lossy(&run_e3.stderr));
        assert_eq!(String::from_utf8_lossy(&run_e3.stdout), "PASS RANT_ELF64_ZERO_CC 7/7\n");
    }

    // Wave 89: Direct zero-cc Linux x86_64 ELF64 Syscall + mmap Buffer Runtime (`emit-elf`)
    // Verify Stage 0 == Stage 3 bit-identical AND live execution on Linux x86_64!
    let elf_sys_rt = root.join("rant/stdlib/rant_elf_sys_test.rt");
    let elf_sys_src = fs::read_to_string(&elf_sys_rt).expect("read rant_elf_sys_test.rt");
    let (e0_sys, _) = compile_to_elf(&elf_sys_src).expect("Stage 0 compile_to_elf sys");
    let e3_sys_path = work.join("rant_elf_sys_s3.elf");
    let out_e3_sys = Command::new(&s3_bin)
        .arg("emit-elf")
        .arg(&elf_sys_rt)
        .arg(&e3_sys_path)
        .output()
        .expect("stage3 emit-elf sys");
    assert!(out_e3_sys.status.success(), "{}", String::from_utf8_lossy(&out_e3_sys.stderr));
    let e3_sys = fs::read(&e3_sys_path).expect("read e3_sys");
    assert_eq!(e0_sys, e3_sys, "Stage 0 != Stage 3 ELF64 syscall runtime on rant_elf_sys_test.rt");
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&e3_sys_path).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&e3_sys_path, perms).expect("chmod");
        let run_e3s = Command::new(&e3_sys_path).output().expect("exec Stage 3 zero-cc syscall ELF64");
        assert!(run_e3s.status.success(), "exit={:?} stderr={}", run_e3s.status.code(), String::from_utf8_lossy(&run_e3s.stderr));
        assert_eq!(String::from_utf8_lossy(&run_e3s.stdout), "PASS RANT_ELF64_SYSCALL_RT 7/7\n");
        let _ = fs::remove_file("/tmp/rant_elf_sys.tmp");
    }

    // Wave 92: Full zero-cc Linux x86_64 ELF64 self-hosting fixpoint of rant/compiler/rantc.rt!
    // Stage 0 (Rust emit-elf) == Stage 3 (rantc emit-elf) == Stage 4 (zero-cc ELF64 rantc emit-elf)
    let rantc_src = fs::read_to_string(&rantc_rt).expect("read rantc.rt");
    let (e0_rantc, _) = compile_to_elf(&rantc_src).expect("Stage 0 compile_to_elf rantc.rt");
    let e3_rantc_path = work.join("rantc_zero_cc_s3.elf");
    let out_e3_rantc = Command::new(&s3_bin)
        .arg("emit-elf")
        .arg(&rantc_rt)
        .arg(&e3_rantc_path)
        .output()
        .expect("stage3 emit-elf rantc.rt");
    assert!(out_e3_rantc.status.success(), "{}", String::from_utf8_lossy(&out_e3_rantc.stderr));
    let e3_rantc = fs::read(&e3_rantc_path).expect("read e3_rantc");
    assert_eq!(e0_rantc, e3_rantc, "Stage 0 != Stage 3 zero-cc ELF64 on rant/compiler/rantc.rt");
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&e3_rantc_path).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&e3_rantc_path, perms).expect("chmod e3_rantc");
        let e4_rantc_path = work.join("rantc_zero_cc_s4.elf");
        let out_e4 = Command::new(&e3_rantc_path)
            .arg("emit-elf")
            .arg(&rantc_rt)
            .arg(&e4_rantc_path)
            .output()
            .expect("exec zero-cc ELF64 rantc on itself");
        assert!(out_e4.status.success(), "exit={:?} stderr={}", out_e4.status.code(), String::from_utf8_lossy(&out_e4.stderr));
        let e4_rantc = fs::read(&e4_rantc_path).expect("read e4_rantc");
        assert_eq!(e3_rantc, e4_rantc, "Zero-cc ELF64 self-hosting fixpoint mismatch (Stage 3 != Stage 4)");
    }


    // Waves 93–94: Full zero-cc Apple Silicon ARM64 Mach-O 64-bit (`emit-macho`) self-hosting fixpoint!
    // Verifies Stage 0 (Rust emit-macho) == Stage 3 (pure-Rant rantc.rt emit-macho) bit-for-bit on
    // ctrl, sys, and the full 6,203-line `rant/compiler/rantc.rt` on all platforms; on macOS aarch64,
    // ad-hoc signs with `codesign -s - --force` and verifies Stage 3 == Stage 4 native ARM64 fixpoint!
    let (m0_ctrl, _) = compile_to_macho(&elf_ctrl_src).expect("Stage 0 compile_to_macho ctrl");
    assert_eq!(&m0_ctrl[0..4], &[0xcf, 0xfa, 0xed, 0xfe], "ctrl Mach-O magic");
    let m3_ctrl_path = work.join("rant_a64_ctrl_s3.macho");
    let out_m3_ctrl = Command::new(&s3_bin)
        .arg("emit-macho")
        .arg(&elf_ctrl_rt)
        .arg(&m3_ctrl_path)
        .output()
        .expect("stage3 emit-macho ctrl");
    assert!(out_m3_ctrl.status.success(), "{}", String::from_utf8_lossy(&out_m3_ctrl.stderr));
    assert_eq!(m0_ctrl, fs::read(&m3_ctrl_path).expect("read m3_ctrl"), "Stage 0 != Stage 3 Mach-O on ctrl");

    let (m0_sys, _) = compile_to_macho(&elf_sys_src).expect("Stage 0 compile_to_macho sys");
    assert_eq!(&m0_sys[0..4], &[0xcf, 0xfa, 0xed, 0xfe], "sys Mach-O magic");
    let m3_sys_path = work.join("rant_a64_sys_s3.macho");
    let out_m3_sys = Command::new(&s3_bin)
        .arg("emit-macho")
        .arg(&elf_sys_rt)
        .arg(&m3_sys_path)
        .output()
        .expect("stage3 emit-macho sys");
    assert!(out_m3_sys.status.success(), "{}", String::from_utf8_lossy(&out_m3_sys.stderr));
    assert_eq!(m0_sys, fs::read(&m3_sys_path).expect("read m3_sys"), "Stage 0 != Stage 3 Mach-O on sys");

    let (m0_rantc, _) = compile_to_macho(&rantc_src).expect("Stage 0 compile_to_macho rantc.rt");
    assert_eq!(&m0_rantc[0..4], &[0xcf, 0xfa, 0xed, 0xfe], "rantc Mach-O magic");
    let m3_rantc_path = work.join("rantc_a64_s3.macho");
    let out_m3_rantc = Command::new(&s3_bin)
        .arg("emit-macho")
        .arg(&rantc_rt)
        .arg(&m3_rantc_path)
        .output()
        .expect("stage3 emit-macho rantc.rt");
    assert!(out_m3_rantc.status.success(), "{}", String::from_utf8_lossy(&out_m3_rantc.stderr));
    assert_eq!(m0_rantc, fs::read(&m3_rantc_path).expect("read m3_rantc"), "Stage 0 != Stage 3 Mach-O on rantc.rt");
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        use std::os::unix::fs::PermissionsExt;
        let sign_and_chmod = |p: &std::path::Path, bytes: &[u8]| {
            fs::write(p, bytes).expect("write macho");
            let mut perms = fs::metadata(p).expect("meta").permissions();
            perms.set_mode(0o755);
            fs::set_permissions(p, perms).expect("chmod macho");
            let cs = Command::new("codesign")
                .args(["-s", "-", "--force"])
                .arg(p)
                .output()
                .expect("codesign macho");
            assert!(
                cs.status.success(),
                "codesign failed for {}: {}",
                p.display(),
                String::from_utf8_lossy(&cs.stderr)
            );
        };

        let m_ctrl_path = work.join("rant_a64_ctrl.macho");
        sign_and_chmod(&m_ctrl_path, &m0_ctrl);
        let run_mc = Command::new(&m_ctrl_path).output().expect("exec ARM64 ctrl");
        assert!(run_mc.status.success(), "exit={:?} stderr={}", run_mc.status.code(), String::from_utf8_lossy(&run_mc.stderr));
        assert_eq!(String::from_utf8_lossy(&run_mc.stdout), "PASS RANT_ELF64_ZERO_CC 7/7\n");

        let m_sys_path = work.join("rant_a64_sys.macho");
        sign_and_chmod(&m_sys_path, &m0_sys);
        let run_ms = Command::new(&m_sys_path).output().expect("exec ARM64 sys");
        assert!(run_ms.status.success(), "exit={:?} stderr={}", run_ms.status.code(), String::from_utf8_lossy(&run_ms.stderr));
        assert_eq!(String::from_utf8_lossy(&run_ms.stdout), "PASS RANT_ELF64_SYSCALL_RT 7/7\n");
        let _ = fs::remove_file("/tmp/rant_elf_sys.tmp");

        let m_rantc_path = work.join("rantc_a64_zero_cc.macho");
        sign_and_chmod(&m_rantc_path, &m0_rantc);
        let a64_elf_out = work.join("rantc_from_a64.elf");
        let run_mr = Command::new(&m_rantc_path)
            .arg("emit-elf")
            .arg(&rantc_rt)
            .arg(&a64_elf_out)
            .output()
            .expect("exec zero-cc ARM64 rantc on rantc.rt");
        assert!(run_mr.status.success(), "exit={:?} stderr={}", run_mr.status.code(), String::from_utf8_lossy(&run_mr.stderr));
        let a64_elf = fs::read(&a64_elf_out).expect("read a64_elf_out");
        assert_eq!(a64_elf, e0_rantc, "Zero-cc ARM64 rantc emit-elf output must match Stage 0 bit-for-bit");

        let a64_macho_s4 = work.join("rantc_a64_zero_cc_s4.macho");
        let run_m4 = Command::new(&m_rantc_path)
            .arg("emit-macho")
            .arg(&rantc_rt)
            .arg(&a64_macho_s4)
            .output()
            .expect("exec zero-cc ARM64 rantc emit-macho on itself");
        assert!(run_m4.status.success(), "exit={:?} stderr={}", run_m4.status.code(), String::from_utf8_lossy(&run_m4.stderr));
        assert_eq!(
            fs::read(&a64_macho_s4).expect("read a64_macho_s4"),
            m0_rantc,
            "Zero-cc ARM64 Mach-O self-hosting fixpoint mismatch (Stage 3 != Stage 4)"
        );
    }

    let _ = fs::remove_dir_all(&work);
}
