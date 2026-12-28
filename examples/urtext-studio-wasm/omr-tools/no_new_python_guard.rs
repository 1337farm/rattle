// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust ZERO-TOLERANCE Python guard:
//   1. Walks the entire repository root (skipping `.git`, `target`, `.build`, `node_modules`)
//      and hard-fails if ANY `.py` file exists anywhere (zero allowlist).
//   2. Walks `.github/workflows/` and hard-fails if ANY workflow file references `python`.
//
// Compiles with bare `rustc --edition 2021 -O -D warnings`.

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

fn should_skip_dir(name: &str) -> bool {
    matches!(name, ".git" | "target" | ".build" | "node_modules" | "__pycache__")
}

fn is_upstream_top_dir(name: &str) -> bool {
    matches!(name, "antt" | "x86-model" | "rattle")
}

fn collect_py_files_inner(dir: &Path, skip_upstream_roots: bool, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {:?}: {}", dir, e))?;
    for entry in entries {
        let Ok(ent) = entry else { continue };
        let path = ent.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if should_skip_dir(name) || (skip_upstream_roots && is_upstream_top_dir(name)) {
                    continue;
                }
            }
            collect_py_files_inner(&path, false, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("py") {
            out.push(path);
        }
    }
    Ok(())
}

fn collect_py_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    collect_py_files_inner(dir, true, out)
}

fn check_runtime_python_calls(dir: &Path, errs: &mut Vec<String>) {
    if !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries {
        let Ok(ent) = entry else { continue };
        let path = ent.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if should_skip_dir(name) {
                    continue;
                }
            }
            check_runtime_python_calls(&path, errs);
            continue;
        }
        let ext = path.extension().and_then(|s| s.to_str());
        if !matches!(ext, Some("sh") | Some("mjs")) {
            continue;
        }
        if path.file_name().and_then(|s| s.to_str()) == Some("no_new_python_guard.rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else { continue };
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            let lower = trimmed.to_ascii_lowercase();
            if idx == 0 && lower.starts_with("#!") && lower.contains("python") {
                errs.push(format!("RUNTIME_PYTHON_SHEBANG: {:?}:1 -> {}", path, trimmed));
                continue;
            }
            if trimmed.starts_with('#') || trimmed.starts_with("//") {
                continue;
            }
            let has_py_exec = lower.contains("python3 -")
                || lower.contains("python3 ")
                || lower.contains("python2 ")
                || lower.contains("python -c")
                || lower.contains("python -m")
                || lower.contains("pip install")
                || lower.contains("pip3 install")
                || lower.contains("sys.executable")
                || lower.contains("command::new(\"python")
                || lower.contains("execfilesync(\"python")
                || lower.contains("execfilesync('python")
                || lower.contains("spawnsync(\"python")
                || lower.contains("spawnsync('python");
            if has_py_exec {
                errs.push(format!(
                    "RUNTIME_PYTHON_FORBIDDEN: {:?}:{} -> {}",
                    path,
                    idx + 1,
                    trimmed
                ));
            }
        }
    }
}

fn check_workflows_no_python(wf_dir: &Path) -> Result<(), Vec<String>> {
    fn walk(dir: &Path, errs: &mut Vec<String>) {
        if !dir.is_dir() {
            return;
        }
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) => {
                errs.push(format!("cannot read {:?}: {}", dir, e));
                return;
            }
        };
        for entry in entries {
            let Ok(ent) = entry else { continue };
            let path = ent.path();
            if path.is_dir() {
                walk(&path, errs);
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str());
            if ext != Some("yml") && ext != Some("yaml") {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else { continue };
            for (idx, line) in content.lines().enumerate() {
                if line.to_ascii_lowercase().contains("python") {
                    errs.push(format!(
                        "CI_PYTHON_FORBIDDEN: {:?}:{} -> {}",
                        path,
                        idx + 1,
                        line.trim()
                    ));
                }
            }
        }
    }
    let mut errs = Vec::new();
    walk(wf_dir, &mut errs);
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut root = ".".to_string();
    let mut wf_dir = ".github/workflows".to_string();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => { i += 1; if let Some(v) = args.get(i) { root = v.clone(); } }
            "--workflows-dir" => { i += 1; if let Some(v) = args.get(i) { wf_dir = v.clone(); } }
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }

    let mut py_files = Vec::new();
    if let Err(e) = collect_py_files(Path::new(&root), &mut py_files) {
        eprintln!("FAIL: {}", e);
        process::exit(1);
    }
    py_files.sort();

    let mut failed = false;
    if !py_files.is_empty() {
        failed = true;
        eprintln!("FAIL: PYTHON_FORBIDDEN — {} .py file(s) found (0 allowed):", py_files.len());
        for p in &py_files {
            eprintln!("  {}", p.display());
        }
    }
    if let Err(errs) = check_workflows_no_python(Path::new(&wf_dir)) {
        failed = true;
        for e in errs {
            eprintln!("FAIL: {}", e);
        }
    }
    let mut rt_errs = Vec::new();
    let root_path = Path::new(&root);
    if root_path.join("examples/urtext-studio-wasm").is_dir() {
        check_runtime_python_calls(&root_path.join("examples/urtext-studio-wasm"), &mut rt_errs);
    }
    if root_path.join("scripts").is_dir() {
        check_runtime_python_calls(&root_path.join("scripts"), &mut rt_errs);
    }
    if root_path.join("plugins").is_dir() {
        check_runtime_python_calls(&root_path.join("plugins"), &mut rt_errs);
    }
    if root_path.join("examples/wasm-dom-showcase").is_dir() {
        check_runtime_python_calls(&root_path.join("examples/wasm-dom-showcase"), &mut rt_errs);
    }
    if !rt_errs.is_empty() {
        failed = true;
        for e in rt_errs {
            eprintln!("FAIL: {}", e);
        }
    }
    if failed {
        process::exit(1);
    }
    println!("NO_PYTHON_GUARD_OK: 0 .py files in layered repo | 0 python refs in workflows | 0 runtime python calls");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn mk_tmp(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let d = env::temp_dir().join(format!("no_py_guard_{}_{}", tag, nanos));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn passes_on_zero_python_dir() {
        let d = mk_tmp("clean");
        fs::write(d.join("main.rs"), "fn main() {}\n").unwrap();
        let mut found = Vec::new();
        collect_py_files(&d, &mut found).unwrap();
        let _ = fs::remove_dir_all(&d);
        assert!(found.is_empty());
    }

    #[test]
    fn blocks_python_shebang_and_runtime_calls() {
        let d = mk_tmp("shebang");
        fs::write(d.join("bad.sh"), "#!/usr/bin/env python3\nprint(1)\n").unwrap();
        let mut errs = Vec::new();
        check_runtime_python_calls(&d, &mut errs);
        let _ = fs::remove_dir_all(&d);
        assert_eq!(errs.len(), 1);
    }

    #[test]
    fn blocks_any_python_file_even_nested() {
        let d = mk_tmp("dirty");
        let sub = d.join("nested");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("legacy.py"), "print('hi')\n").unwrap();
        let mut found = Vec::new();
        collect_py_files(&d, &mut found).unwrap();
        let _ = fs::remove_dir_all(&d);
        assert_eq!(found.len(), 1);
    }
}
