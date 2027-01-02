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

use rantc::{compile_c_file_to_binary, compile_to_c, compile_to_wasm, sha256_hex};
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
    assert!(String::from_utf8_lossy(&run_t.stdout).starts_with("PASS RANT_TYPES_TEST 4/4"));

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


    let _ = fs::remove_dir_all(&work);
}
