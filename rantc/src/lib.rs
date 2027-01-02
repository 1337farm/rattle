#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` Rant (`.rt`) Stage 0 bootstrap compiler wired to the hardened
//! `rattle-judge-kernel` (`RJT2`) and `rattle-proved-kernel`.

pub mod ast;
pub mod codegen_arm64;
pub mod codegen_c;
pub mod codegen_wasm;
pub mod codegen_x86_64;
pub mod lexer;
pub mod parser;
pub mod proof;
pub mod typeck;

use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct CompileArtifacts {
    pub module: ast::Module,
    pub checked: typeck::CheckedModule,
    pub proof: proof::ProofReceipt,
    pub c_source: String,
}

/// Full checked compilation pipeline: lex -> parse -> typecheck -> emit & verify
/// RJT2 proof through `rattle-judge-kernel` -> emit canonical C99.

/// Wave 46: Recursively resolve top-level `use "rel/path.rt";` directives relative to
/// each file's directory, with cycle/duplicate prevention.
pub fn load_source_with_uses(path: &Path) -> Result<String, String> {
    let mut seen = std::collections::HashSet::new();
    load_uses_inner(path, &mut seen)
}

fn load_uses_inner(
    path: &Path,
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
) -> Result<String, String> {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !seen.insert(canon.clone()) {
        return Ok(String::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("use \"") && trimmed.ends_with("\";") && trimmed.len() > 7 {
            let rel = &trimmed[5..trimmed.len() - 2];
            let child = base_dir.join(rel);
            let child_src = load_uses_inner(&child, seen)?;
            out.push_str(&child_src);
            if !child_src.ends_with('\n') && !child_src.is_empty() {
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

pub fn compile_to_c(src: &str) -> Result<CompileArtifacts, String> {
    let tokens = lexer::lex(src)?;
    let module = parser::parse(&tokens)?;
    let checked = typeck::check_module(&module)?;
    let proof = proof::emit_and_verify_module_proof(&module)?;
    let c_source = codegen_c::emit_c(&module);
    Ok(CompileArtifacts {
        module,
        checked,
        proof,
        c_source,
    })
}

/// Compile `.rt` source directly to a pure-`std` WASM32 binary module.
pub fn compile_to_wasm(src: &str) -> Result<(Vec<u8>, proof::ProofReceipt), String> {
    let tokens = lexer::lex(src)?;
    let module = parser::parse(&tokens)?;
    let _checked = typeck::check_module(&module)?;
    let proof = proof::emit_and_verify_module_proof(&module)?;
    let wasm = codegen_wasm::emit_wasm(&module)?;
    Ok((wasm, proof))
}

/// Compile `.rt` source directly to a standalone static Linux `x86_64` ELF64 executable (zero `cc`, zero libc).
pub fn compile_to_elf(src: &str) -> Result<(Vec<u8>, proof::ProofReceipt), String> {
    let tokens = lexer::lex(src)?;
    let module = parser::parse(&tokens)?;
    let _checked = typeck::check_module(&module)?;
    let proof = proof::emit_and_verify_module_proof(&module)?;
    let elf = codegen_x86_64::emit_elf64(&module)?;
    Ok((elf, proof))
}


/// Compile `.rt` source directly to a standalone Apple Silicon ARM64 Mach-O 64-bit executable (zero `cc`).
pub fn compile_to_macho(src: &str) -> Result<(Vec<u8>, proof::ProofReceipt), String> {
    let tokens = lexer::lex(src)?;
    let module = parser::parse(&tokens)?;
    let _checked = typeck::check_module(&module)?;
    let proof = proof::emit_and_verify_module_proof(&module)?;
    let macho = codegen_arm64::emit_macho_arm64(&module)?;
    Ok((macho, proof))
}

/// Compile a generated C99 file to a native executable binary using the host C compiler (`cc`).
pub fn compile_c_file_to_binary(c_path: &Path, out_bin: &Path) -> Result<(), String> {
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let out = Command::new(&cc)
        .args(["-O2", "-std=c99", "-Wall", "-Wextra", "-Wno-unused-function"])
        .arg(c_path)
        .arg("-o")
        .arg(out_bin)
        .output()
        .map_err(|e| format!("failed to invoke C compiler `{cc}`: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "C compiler `{cc}` failed (status {:?}):\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

/// Pure-`std` SHA-256 (FIPS 180-4) returning lowercase 64-char hex digest.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(hex, "{:08x}", word);
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_and_verifies_de26_example_to_c_and_wasm() {
        let src = r#"
-- SPDX-License-Identifier: Apache-2.0
module Rant.Examples.de_26

pub fn arena_canary_word() -> u64 {
  0xDEAD_BEEF_DEAD_BEEF
}

pub fn deterministic_step(seed: u64, delta: u64) -> u64 {
  (seed ^ delta) + 1
}
"#;
        let art = compile_to_c(src).expect("compile_to_c");
        assert_eq!(art.checked.fn_count, 2);
        assert!(art.c_source.contains("rant_fn_arena_canary_word"));
        assert!(art.c_source.contains("16045690984833335023ULL"));

        let (wasm, _proof) = compile_to_wasm(src).expect("compile_to_wasm");
        assert_eq!(&wasm[0..4], b"\0asm");
        assert_eq!(&wasm[4..8], &[1, 0, 0, 0]);
    }

    #[test]
    fn compiles_and_runs_native_binary() {
        let src = r#"
module Test.NativeRun

fn add_mul(a: u64, b: u64) -> u64 {
    let mut acc: u64 = a + b;
    acc = acc * 2;
    return acc;
}

pub fn main() -> u64 {
    let v: u64 = add_mul(10, 11);
    if v == 42 {
        rt_print("OK:42\n");
        return 0;
    }
    return 1;
}
"#;
        let art = compile_to_c(src).expect("compile_to_c");
        let tmp = std::env::temp_dir().join(format!("rantc_test_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let c_path = tmp.join("prog.c");
        let bin_path = tmp.join("prog");
        std::fs::write(&c_path, &art.c_source).expect("write c");
        compile_c_file_to_binary(&c_path, &bin_path).expect("cc");
        let out = Command::new(&bin_path).output().expect("run bin");
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "OK:42\n");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn compiles_direct_elf64_zero_cc() {
        let src = r#"
module Test.DirectElf64

const EXPECTED: u64 = 55;

fn fib(n: u64) -> u64 {
    if n <= 1 {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

pub fn main() -> u64 {
    let f: u64 = fib(10);
    if f == EXPECTED {
        rt_print("OK_DIRECT_ELF64\n");
        return 0;
    }
    return 1;
}
"#;
        let (elf, _proof) = compile_to_elf(src).expect("compile_to_elf");
        assert!(elf.len() > 120);
        assert_eq!(&elf[0..4], b"\x7fELF");
        assert_eq!(elf[4], 2); // ELFCLASS64
        assert_eq!(elf[18], 62); // EM_X86_64

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            use std::os::unix::fs::PermissionsExt;
            let tmp = std::env::temp_dir().join(format!("rantc_elf_{}", std::process::id()));
            std::fs::create_dir_all(&tmp).expect("mkdir");
            let bin_path = tmp.join("direct_prog");
            std::fs::write(&bin_path, &elf).expect("write elf");
            let mut perms = std::fs::metadata(&bin_path).expect("meta").permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&bin_path, perms).expect("chmod");
            let out = Command::new(&bin_path).output().expect("exec direct elf");
            assert!(out.status.success(), "exit={:?}", out.status.code());
            assert_eq!(String::from_utf8_lossy(&out.stdout), "OK_DIRECT_ELF64\n");
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }


    #[test]
    fn compiles_direct_arm64_macho_zero_cc() {
        let src = r#"
module Test.DirectMachO

fn fib(n: u64) -> u64 {
    if n <= 1 {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

pub fn main() -> u64 {
    if fib(10) == 55 {
        rt_print("OK_ARM64_MACHO\n");
        return 0;
    }
    return 1;
}
"#;
        let (bin, _proof) = compile_to_macho(src).expect("compile_to_macho");
        assert!(bin.len() > 512);
        assert_eq!(&bin[0..4], &[0xCF, 0xFA, 0xED, 0xFE]); // MH_MAGIC_64 LE
        assert_eq!(&bin[4..8], &[0x0C, 0x00, 0x00, 0x01]); // CPU_TYPE_ARM64
        assert_eq!(&bin[12..16], &[0x02, 0x00, 0x00, 0x00]); // MH_EXECUTE
    }

    #[test]
    fn sha256_matches_fips_test_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
