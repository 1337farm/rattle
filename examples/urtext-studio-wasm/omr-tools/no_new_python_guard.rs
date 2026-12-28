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

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

fn should_skip_dir(name: &str) -> bool {
    matches!(name, ".git" | "target" | ".build" | "node_modules" | "__pycache__")
}

fn collect_py_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {:?}: {}", dir, e))?;
    for entry in entries {
        let Ok(ent) = entry else { continue };
        let path = ent.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if should_skip_dir(name) {
                    continue;
                }
            }
            collect_py_files(&path, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("py") {
            out.push(path);
        }
    }
    Ok(())
}

fn check_workflows_no_python(wf_dir: &Path) -> Result<(), Vec<String>> {
    if !wf_dir.is_dir() {
        return Ok(());
    }
    let mut errs = Vec::new();
    let entries = match fs::read_dir(wf_dir) {
        Ok(e) => e,
        Err(e) => return Err(vec![format!("cannot read {:?}: {}", wf_dir, e)]),
    };
    for entry in entries {
        let Ok(ent) = entry else { continue };
        let path = ent.path();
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
    if failed {
        process::exit(1);
    }
    println!("NO_PYTHON_GUARD_OK: 0 .py files in repo | 0 python refs in workflows");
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
