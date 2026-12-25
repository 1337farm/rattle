// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Rust/Rattle assembler for Urtext Studio's modular web sources.
// Reads `examples/urtext-studio-wasm/web/src/manifest.txt` and deterministically
// emits `examples/urtext-studio-wasm/web/index.html`.
//
// Usage:
//   rustc -O examples/urtext-studio-wasm/tools/build_urtext_html.rs -o /tmp/build_urtext_html
//   /tmp/build_urtext_html          # rebuild index.html from web/src/
//   /tmp/build_urtext_html --check  # verify index.html matches web/src/ byte-for-byte

use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn unescape_literal_into(s: &str, out: &mut Vec<u8>) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'\\' => out.push(b'\\'),
                other => {
                    out.push(b'\\');
                    out.push(other);
                }
            }
            i += 2;
        } else {
            out.push(b);
            i += 1;
        }
    }
}

fn assemble(src_dir: &Path, manifest_path: &Path) -> Result<(Vec<u8>, usize), String> {
    let manifest = fs::read_to_string(manifest_path)
        .map_err(|e| format!("failed to read {}: {}", manifest_path.display(), e))?;
    let mut out = Vec::with_capacity(1_048_576);
    let mut file_count: usize = 0;
    let mut part_path = src_dir.to_path_buf();

    for (line_idx, raw_line) in manifest.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rel) = trimmed.strip_prefix("file ") {
            part_path.clear();
            part_path.push(src_dir);
            part_path.push(rel.trim());
            let mut f = File::open(&part_path).map_err(|e| {
                format!(
                    "manifest line {}: failed to open {}: {}",
                    line_idx + 1,
                    part_path.display(),
                    e
                )
            })?;
            f.read_to_end(&mut out).map_err(|e| {
                format!(
                    "manifest line {}: failed to read {}: {}",
                    line_idx + 1,
                    part_path.display(),
                    e
                )
            })?;
            file_count += 1;
        } else if let Some(lit) = line.strip_prefix("literal ") {
            unescape_literal_into(lit, &mut out);
        } else {
            return Err(format!(
                "manifest line {}: unrecognized directive: {}",
                line_idx + 1,
                trimmed
            ));
        }
    }

    Ok((out, file_count))
}

fn run() -> Result<(), String> {
    let mut check_only = false;
    let mut web_dir = PathBuf::from("examples/urtext-studio-wasm/web");

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check_only = true,
            "--web-dir" => {
                if let Some(dir) = args.next() {
                    web_dir = PathBuf::from(dir);
                } else {
                    return Err("--web-dir requires a path argument".to_string());
                }
            }
            "--help" | "-h" => {
                println!("Usage: build_urtext_html [--check] [--web-dir <path>]");
                return Ok(());
            }
            other => return Err(format!("unknown argument: {}", other)),
        }
    }

    let src_dir = web_dir.join("src");
    let manifest_path = src_dir.join("manifest.txt");
    let out_path = web_dir.join("index.html");

    let (assembled, file_count) = assemble(&src_dir, &manifest_path)?;

    if check_only {
        let existing = fs::read(&out_path)
            .map_err(|e| format!("failed to read {}: {}", out_path.display(), e))?;
        if existing == assembled {
            println!(
                "OK: {} matches {} source parts ({} bytes)",
                out_path.display(),
                file_count,
                assembled.len()
            );
            return Ok(());
        }
        return Err(format!(
            "DRIFT: {} ({} bytes) does not match assembled output ({} bytes) — rebuild with build_urtext_html",
            out_path.display(),
            existing.len(),
            assembled.len()
        ));
    }

    fs::write(&out_path, &assembled)
        .map_err(|e| format!("failed to write {}: {}", out_path.display(), e))?;
    println!(
        "Built {} from {} source parts ({} bytes)",
        out_path.display(),
        file_count,
        assembled.len()
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("build_urtext_html error: {}", msg);
            ExitCode::FAILURE
        }
    }
}
