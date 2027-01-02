//! End-to-end self-hosting fixpoint test:
//!   Stage 0 (Rust `rantc`) -> compiles `rant/compiler/rantc.rt` -> Stage 1 native binary
//!   Stage 1 (pure Rant)    -> compiles `rant/compiler/rantc.rt` -> Stage 2 native binary
//!   Stage 2 (pure Rant)    -> compiles `rant/compiler/rantc.rt` -> Stage 3 native binary
//! Verifies:
//!   1. `sha256(Stage 1 C) == sha256(Stage 2 C) == sha256(Stage 3 C)` (exact fixpoint)
//!   2. Stage 3 pure-Rant binary compiles all 25/25 `examples/rant/de_26.rt..de_50.rt`
//!      byte-for-byte identically to Stage 0
//!   3. Stage 3 pure-Rant binary compiles a `.rt` program to C99 -> native binary -> executes cleanly.

use rantc::{compile_c_file_to_binary, compile_to_c, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("rantc parent")
        .to_path_buf()
}

#[test]
fn self_hosting_stage0_to_stage3_fixpoint_and_corpus_parity() {
    let root = repo_root();
    let rantc_rt = root.join("rant/compiler/rantc.rt");
    assert!(rantc_rt.exists(), "missing {}", rantc_rt.display());

    let work = std::env::temp_dir().join(format!(
        "rantc_self_host_fixpoint_{}",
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

    // Stage 1 (pure Rant binary) -> Stage 2
    let s2_c = work.join("stage2.c");
    let s2_bin = work.join("stage2_rantc");
    let out1 = Command::new(&s1_bin)
        .arg("emit-c")
        .arg(&rantc_rt)
        .arg(&s2_c)
        .output()
        .expect("run stage1_rantc");
    assert!(
        out1.status.success(),
        "stage1_rantc failed: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    compile_c_file_to_binary(&s2_c, &s2_bin).expect("compile stage2 binary");

    // Stage 2 (pure Rant binary) -> Stage 3
    let s3_c = work.join("stage3.c");
    let s3_bin = work.join("stage3_rantc");
    let out2 = Command::new(&s2_bin)
        .arg("emit-c")
        .arg(&rantc_rt)
        .arg(&s3_c)
        .output()
        .expect("run stage2_rantc");
    assert!(
        out2.status.success(),
        "stage2_rantc failed: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    compile_c_file_to_binary(&s3_c, &s3_bin).expect("compile stage3 binary");

    // Fixpoint check: Stage 1 == Stage 2 == Stage 3
    let b1 = fs::read(&s1_c).expect("read stage1.c");
    let b2 = fs::read(&s2_c).expect("read stage2.c");
    let b3 = fs::read(&s3_c).expect("read stage3.c");
    assert_eq!(sha256_hex(&b1), sha256_hex(&b2), "Stage 1 != Stage 2");
    assert_eq!(sha256_hex(&b2), sha256_hex(&b3), "Stage 2 != Stage 3");

    // Stage 3 pure-Rant binary compiles all 25/25 examples/rant/*.rt identically to Stage 0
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
        assert!(
            res.status.success(),
            "stage3 failed on {}: {}",
            rt_path.display(),
            String::from_utf8_lossy(&res.stderr)
        );
        let s3_emitted = fs::read_to_string(&out_c).expect("read ex c");
        assert_eq!(
            s0_c,
            s3_emitted,
            "Stage 0 vs Stage 3 C99 mismatch on {}",
            rt_path.display()
        );
    }

    // Stage 3 compiles and runs a fresh pure-Rant program
    let hello_rt = work.join("hello.rt");
    let hello_c = work.join("hello.c");
    let hello_bin = work.join("hello");
    fs::write(
        &hello_rt,
        r#"
module Hello.SelfHosted

fn fib(n: u64) -> u64 {
    if n <= 1 { return n; }
    return fib(n - 1) + fib(n - 2);
}

pub fn main() -> u64 {
    let f: u64 = fib(10);
    if f == 55 {
        rt_print("RANT_SELF_HOSTED_FIB10=55\n");
        return 0;
    }
    return 1;
}
"#,
    )
    .expect("write hello.rt");

    let comp = Command::new(&s3_bin)
        .arg("emit-c")
        .arg(&hello_rt)
        .arg(&hello_c)
        .output()
        .expect("stage3 compile hello.rt");
    assert!(comp.status.success());
    compile_c_file_to_binary(&hello_c, &hello_bin).expect("cc hello.c");
    let run = Command::new(&hello_bin).output().expect("run hello");
    assert!(run.status.success());
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "RANT_SELF_HOSTED_FIB10=55\n"
    );

    let _ = fs::remove_dir_all(&work);
}
