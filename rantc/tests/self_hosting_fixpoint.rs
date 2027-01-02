//! End-to-end self-hosting fixpoint & pure-Rant toolchain/stdlib test:
//!   Stage 0 (Rust `rantc`) -> compiles `rant/compiler/rantc.rt` -> Stage 1 native binary
//!   Stage 1 (pure Rant)    -> compiles `rant/compiler/rantc.rt` -> Stage 2 native binary
//!   Stage 2 (pure Rant)    -> compiles `rant/compiler/rantc.rt` -> Stage 3 native binary
//! Verifies:
//!   1. `sha256(Stage 1 C) == sha256(Stage 2 C) == sha256(Stage 3 C)` (exact fixpoint)
//!   2. Stage 3 pure-Rant binary compiles all 25/25 `examples/rant/de_26.rt..de_50.rt`
//!      byte-for-byte identically to Stage 0
//!   3. Stage 3 pure-Rant binary compiles and executes ALL 6 pure-Rant binaries:
//!      - `rant/compiler/rant_oracle.rt` (RJT2 tags 0..=17 verifier)
//!      - `rant/compiler/rant_build.rt` (FNV-1a build receipt tool)
//!      - `rant/compiler/rant_wasm.rt` (bit-identical WASM32 binary emitter)
//!      - `rant/stdlib/big_nat.rt` (BigUint + overflow + sat_sub + div0 fail-closed)
//!      - `rant/stdlib/rant_core_suite.rt` (two-arena canary, proved DAG, LEB128/Kahn, AppendVec)
//!      - `rant/stdlib/rant_elab_suite.rt` (refiner, tactics de Bruijn, IDE LineIndex)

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

    // 1. rant_oracle.rt (pure Rant RJT2 verifier)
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

    let bad_hex = work.join("bad.rjt2.hex");
    fs::write(&bad_hex, "524a5432 00 0000000000000000\n").expect("write bad hex");
    let run_bad = Command::new(&oracle_bin)
        .arg("verify-hex")
        .arg(&bad_hex)
        .output()
        .expect("run rant_oracle_rt bad");
    assert!(!run_bad.status.success());

    // 2. rant_build.rt (pure Rant receipt tool)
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

    // 3. rant_wasm.rt (pure Rant WASM32 emitter -> bit-identical to Stage 0)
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

    // 4. big_nat.rt (pure Rant BigUint)
    let bn_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/big_nat.rt"),
        &work,
        "rant_bignat_rt",
    );
    let run_bn = Command::new(&bn_bin).output().expect("run rant_bignat_rt");
    assert!(run_bn.status.success(), "{}", String::from_utf8_lossy(&run_bn.stderr));
    assert!(String::from_utf8_lossy(&run_bn.stdout).starts_with("PASS RANT_BIGNAT 4/4"));

    // 5. rant_core_suite.rt (two-arena, proved kernel, formats/Kahn, AppendVec)
    let core_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/rant_core_suite.rt"),
        &work,
        "rant_core_suite_rt",
    );
    let run_c = Command::new(&core_bin).output().expect("run rant_core_suite_rt");
    assert!(run_c.status.success(), "{}", String::from_utf8_lossy(&run_c.stderr));
    assert!(String::from_utf8_lossy(&run_c.stdout).starts_with("PASS RANT_CORE_SUITE 4/4"));

    // 6. rant_elab_suite.rt (refiner, tactics, IDE)
    let elab_bin = stage3_compile_and_build(
        &s3_bin,
        &root.join("rant/stdlib/rant_elab_suite.rt"),
        &work,
        "rant_elab_suite_rt",
    );
    let run_e = Command::new(&elab_bin).output().expect("run rant_elab_suite_rt");
    assert!(run_e.status.success(), "{}", String::from_utf8_lossy(&run_e.stderr));
    assert!(String::from_utf8_lossy(&run_e.stdout).starts_with("PASS RANT_ELAB_SUITE 3/3"));

    let _ = fs::remove_dir_all(&work);
}
