// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust code guard enforcing the Python Sunset Directive:
//   1. Hard-fails if any new `.py` file appears in `examples/urtext-studio-wasm/omr/`
//      outside the frozen legacy sunset allowlist (32 files).
//   2. Hard-fails if any already-deleted `.py` file is resurrected.
//   3. Hard-fails if any `python` / `python3` invocation appears in
//      `.github/workflows/wasm-target.yml`.
//
// Compiles with bare `rustc --edition 2021 -O -D warnings`.

use std::env;
use std::fs;
use std::path::Path;
use std::process;

const FROZEN_LEGACY_PY_ALLOWLIST: [&str; 32] = [
    "audit_conformance_guardian.py",
    "export_tier2a_crops.py",
    "fetch_openscore_cc0.py",
    "fetch_smufl_ofl_fonts.py",
    "generate_abc_omr_tree.py",
    "generate_conformance_datasets.py",
    "generate_hierarchical_omr_tree.py",
    "generate_lilypond_omr_tree.py",
    "generate_musescore_omr_tree.py",
    "generate_urtext_glyph_crops.py",
    "generate_vexflow_omr_tree.py",
    "omr64m_bridge.py",
    "omr64m_spec.py",
    "omr64m_wfst.py",
    "omr_mpbd.py",
    "omr_tree_v2_model.py",
    "omr_v2_fullpage_runner.py",
    "omr_v2_preprocess.py",
    "test_antt_spec_anticheat.py",
    "test_export_tier2a_crops.py",
    "test_generate_conformance_datasets.py",
    "test_omr64m.py",
    "test_omr64m_anticheat.py",
    "test_omr_mpbd.py",
    "test_omr_v2_tooling.py",
    "test_tier2a_model.py",
    "tier2a_model.py",
    "train_omr_v2_tree.py",
    "train_tier2a.py",
    "train_tier2a_mutopia_gpu.py",
    "train_tier2a_streaming_1gb.py",
    "train_tier2a_torch.py",
];

const RETIRED_BANNED_PY: [&str; 3] = [
    "build_holdout_spotcheck.py",
    "render_conformance_html.py",
    "triage_review_queue.py",
];

fn check_omr_dir(omr_dir: &Path) -> Result<usize, Vec<String>> {
    let mut errs = Vec::new();
    let entries = match fs::read_dir(omr_dir) {
        Ok(e) => e,
        Err(e) => return Err(vec![format!("cannot read {:?}: {}", omr_dir, e)]),
    };
    let mut count = 0usize;
    for entry in entries {
        let Ok(ent) = entry else { continue };
        let path = ent.path();
        if path.extension().and_then(|s| s.to_str()) != Some("py") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else { continue };
        count += 1;
        if RETIRED_BANNED_PY.contains(&name) {
            errs.push(format!("RETIRED_PY_RESURRECTED: '{}' was already sunsetted and deleted", name));
        } else if !FROZEN_LEGACY_PY_ALLOWLIST.contains(&name) {
            errs.push(format!(
                "NEW_PYTHON_FORBIDDEN: '{}' is not in the frozen legacy allowlist (write Rust/Rattle/WASM instead)",
                name
            ));
        }
    }
    if errs.is_empty() { Ok(count) } else { Err(errs) }
}

fn check_workflow_no_python(wf_path: &Path) -> Result<(), Vec<String>> {
    let content = match fs::read_to_string(wf_path) {
        Ok(s) => s,
        Err(e) => return Err(vec![format!("cannot read {:?}: {}", wf_path, e)]),
    };
    let mut errs = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("python") {
            errs.push(format!(
                "CI_PYTHON_FORBIDDEN: {:?}:{} references python: {}",
                wf_path,
                idx + 1,
                line.trim()
            ));
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut omr_dir = "examples/urtext-studio-wasm/omr".to_string();
    let mut wf_path = ".github/workflows/wasm-target.yml".to_string();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--omr-dir" => { i += 1; if let Some(v) = args.get(i) { omr_dir = v.clone(); } }
            "--workflow" => { i += 1; if let Some(v) = args.get(i) { wf_path = v.clone(); } }
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }

    let mut failed = false;
    let mut py_count = 0usize;
    match check_omr_dir(Path::new(&omr_dir)) {
        Ok(n) => py_count = n,
        Err(errs) => {
            failed = true;
            for e in errs { eprintln!("FAIL: {}", e); }
        }
    }
    if let Err(errs) = check_workflow_no_python(Path::new(&wf_path)) {
        failed = true;
        for e in errs { eprintln!("FAIL: {}", e); }
    }
    if failed {
        process::exit(1);
    }
    println!(
        "NO_NEW_PYTHON_GUARD_OK: {}/{} legacy .py remaining | 0 new | 0 resurrected | 0 in CI",
        py_count,
        FROZEN_LEGACY_PY_ALLOWLIST.len(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_repo_passes_python_sunset_guard() {
        let count = check_omr_dir(Path::new("examples/urtext-studio-wasm/omr")).unwrap();
        assert!(count <= FROZEN_LEGACY_PY_ALLOWLIST.len());
        assert!(check_workflow_no_python(Path::new(".github/workflows/wasm-target.yml")).is_ok());
    }

    #[test]
    fn allowlist_and_banned_lists_are_disjoint() {
        for b in RETIRED_BANNED_PY {
            assert!(!FROZEN_LEGACY_PY_ALLOWLIST.contains(&b), "overlap on {}", b);
        }
    }
}
