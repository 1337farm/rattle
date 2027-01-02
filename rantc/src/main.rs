#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! `rantc` — Pure-`std` Rant self-hosting compiler CLI.
//!
//! Subcommands:
//!   rantc check <file.rt>
//!   rantc emit-c <file.rt> <out.c>
//!   rantc emit-wasm <file.rt> <out.wasm>
//!   rantc emit-elf <file.rt> <out.elf>
//!   rantc emit-macho <file.rt> <out.macho>
//!   rantc build <file.rt> -o <out_bin>
//!   rantc test-corpus <dir>
//!   rantc bootstrap <rantc.rt> --work-dir <dir>

use rantc::{compile_c_file_to_binary, compile_to_c, compile_to_elf, compile_to_macho, compile_to_wasm, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn usage() {
    eprintln!(
        "usage:\n  \
         rantc check <file.rt>\n  \
         rantc emit-c <file.rt> <out.c>\n  \
         rantc emit-wasm <file.rt> <out.wasm>\n  \
         rantc emit-elf <file.rt> <out.elf>\n  \
         rantc emit-macho <file.rt> <out.macho>\n  \
         rantc build <file.rt> -o <out_bin>\n  \
         rantc test-corpus <dir>\n  \
         rantc bootstrap <rantc.rt> --work-dir <dir>"
    );
}

fn run_check(path: &Path) -> Result<(), String> {
    let src = rantc::load_source_with_uses(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let art = compile_to_c(&src)?;
    println!(
        "OK {} (fns={}, consts={}, rjt2_bytes={}, digest={:016x})",
        path.display(),
        art.checked.fn_count,
        art.checked.const_count,
        art.proof.rjt2_bytes.len(),
        art.proof.fnv1a_digest
    );
    Ok(())
}

fn run_emit_c(in_path: &Path, out_path: &Path) -> Result<(), String> {
    let src = rantc::load_source_with_uses(Path::new(in_path))
        .map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let art = compile_to_c(&src)?;
    fs::write(out_path, &art.c_source)
        .map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(())
}

fn run_emit_wasm(in_path: &Path, out_path: &Path) -> Result<(), String> {
    let src = rantc::load_source_with_uses(Path::new(in_path))
        .map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let (wasm, _proof) = compile_to_wasm(&src)?;
    fs::write(out_path, &wasm).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(())
}

fn run_emit_elf(in_path: &Path, out_path: &Path) -> Result<(), String> {
    let src = rantc::load_source_with_uses(Path::new(in_path))
        .map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let (elf, _proof) = compile_to_elf(&src)?;
    fs::write(out_path, &elf).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(())
}

fn run_emit_macho(in_path: &Path, out_path: &Path) -> Result<(), String> {
    let src = rantc::load_source_with_uses(Path::new(in_path))
        .map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let (macho, _proof) = compile_to_macho(&src)?;
    fs::write(out_path, &macho).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(())
}

fn run_build(in_path: &Path, out_bin: &Path) -> Result<(), String> {
    let src = rantc::load_source_with_uses(Path::new(in_path))
        .map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let art = compile_to_c(&src)?;
    let c_path = out_bin.with_extension("c");
    fs::write(&c_path, &art.c_source).map_err(|e| format!("write {}: {e}", c_path.display()))?;
    compile_c_file_to_binary(&c_path, out_bin)?;
    println!(
        "BUILT {} (sha256={})",
        out_bin.display(),
        sha256_hex(&fs::read(out_bin).map_err(|e| format!("read {}: {e}", out_bin.display()))?)
    );
    Ok(())
}

fn run_test_corpus(dir: &Path) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read_dir {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("rt"))
        .collect();
    entries.sort();
    if entries.is_empty() {
        return Err(format!("no .rt files found in {}", dir.display()));
    }
    let mut passed = 0usize;
    for path in &entries {
        let src = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let _art = compile_to_c(&src).map_err(|e| format!("{}: {e}", path.display()))?;
        let (wasm, _proof) =
            compile_to_wasm(&src).map_err(|e| format!("{} (wasm): {e}", path.display()))?;
        if wasm.len() < 8 || &wasm[0..4] != b"\0asm" {
            return Err(format!("{}: invalid wasm output", path.display()));
        }
        passed += 1;
    }
    println!("CORPUS PASS {}/{} .rt modules (RJT2 + C99 + WASM32)", passed, entries.len());
    Ok(())
}

fn run_bootstrap(rantc_rt: &Path, work_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(work_dir).map_err(|e| format!("mkdir {}: {e}", work_dir.display()))?;

    // Stage 0 (Rust rantc) -> Stage 1 (native binary compiled from rantc.rt)
    let stage1_c = work_dir.join("stage1_rantc.c");
    let stage1_bin = work_dir.join("stage1_rantc");
    run_emit_c(rantc_rt, &stage1_c)?;
    compile_c_file_to_binary(&stage1_c, &stage1_bin)?;
    let s1_c_hash = sha256_hex(&fs::read(&stage1_c).map_err(|e| e.to_string())?);
    println!("Stage 1 (Stage0 -> rantc.rt): c_sha256={s1_c_hash}");

    // Stage 1 (self-hosted rantc) -> Stage 2
    let stage2_c = work_dir.join("stage2_rantc.c");
    let stage2_bin = work_dir.join("stage2_rantc");
    let s1_out = Command::new(&stage1_bin)
        .arg("emit-c")
        .arg(rantc_rt)
        .arg(&stage2_c)
        .output()
        .map_err(|e| format!("run stage1: {e}"))?;
    if !s1_out.status.success() {
        return Err(format!(
            "stage1 failed (status {:?}): {}",
            s1_out.status.code(),
            String::from_utf8_lossy(&s1_out.stderr)
        ));
    }
    compile_c_file_to_binary(&stage2_c, &stage2_bin)?;
    let s2_c_bytes = fs::read(&stage2_c).map_err(|e| e.to_string())?;
    let s2_c_hash = sha256_hex(&s2_c_bytes);
    println!("Stage 2 (Stage1 -> rantc.rt): c_sha256={s2_c_hash}");

    // Stage 2 (self-hosted rantc) -> Stage 3
    let stage3_c = work_dir.join("stage3_rantc.c");
    let stage3_bin = work_dir.join("stage3_rantc");
    let s2_out = Command::new(&stage2_bin)
        .arg("emit-c")
        .arg(rantc_rt)
        .arg(&stage3_c)
        .output()
        .map_err(|e| format!("run stage2: {e}"))?;
    if !s2_out.status.success() {
        return Err(format!(
            "stage2 failed (status {:?}): {}",
            s2_out.status.code(),
            String::from_utf8_lossy(&s2_out.stderr)
        ));
    }
    compile_c_file_to_binary(&stage3_c, &stage3_bin)?;
    let s3_c_bytes = fs::read(&stage3_c).map_err(|e| e.to_string())?;
    let s3_c_hash = sha256_hex(&s3_c_bytes);
    println!("Stage 3 (Stage2 -> rantc.rt): c_sha256={s3_c_hash}");

    if s2_c_bytes != s3_c_bytes {
        return Err(format!(
            "SELF-HOSTING FIXPOINT MISMATCH: stage2 ({s2_c_hash}) != stage3 ({s3_c_hash})"
        ));
    }

    let s2_bin_hash = sha256_hex(&fs::read(&stage2_bin).map_err(|e| e.to_string())?);
    let s3_bin_hash = sha256_hex(&fs::read(&stage3_bin).map_err(|e| e.to_string())?);
    println!("SELF-HOSTING FIXPOINT VERIFIED (Stage 2 == Stage 3): c_sha256={s3_c_hash}");
    println!("Stage 2 binary sha256={s2_bin_hash}");
    println!("Stage 3 binary sha256={s3_bin_hash}");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
        return ExitCode::from(2);
    }
    let res = match args[1].as_str() {
        "check" if args.len() == 3 => run_check(Path::new(&args[2])),
        "emit-c" if args.len() == 4 => run_emit_c(Path::new(&args[2]), Path::new(&args[3])),
        "emit-wasm" if args.len() == 4 => run_emit_wasm(Path::new(&args[2]), Path::new(&args[3])),
        "emit-elf" if args.len() == 4 => run_emit_elf(Path::new(&args[2]), Path::new(&args[3])),
        "emit-macho" if args.len() == 4 => run_emit_macho(Path::new(&args[2]), Path::new(&args[3])),
        "build" if args.len() == 5 && args[3] == "-o" => {
            run_build(Path::new(&args[2]), Path::new(&args[4]))
        }
        "test-corpus" if args.len() == 3 => run_test_corpus(Path::new(&args[2])),
        "bootstrap" if args.len() == 5 && args[3] == "--work-dir" => {
            run_bootstrap(Path::new(&args[2]), Path::new(&args[4]))
        }
        _ => {
            usage();
            return ExitCode::from(2);
        }
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
