// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! AnTT proof & ops deep-insight analyzer (`--antt-insights`).
//!
//! Scans `.antt` source files and reports per-module and aggregate metrics:
//! declarations (`pub`), equality/bound theorem counts, tactic usage (`refl`,
//! `omega`, `ap`, `sym`, `rw`, `unfolding`, `elim`), hole/postulate counts
//! (`sorry`, `admit`, `postulate`, `axiom`, `assume`), and comment/code ratio.
//!
//! Zero external dependencies, zero recursion, zero allocations in hot loops.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct AnTTModuleStats {
    pub path: String,
    pub total_lines: usize,
    pub code_lines: usize,
    pub comment_lines: usize,
    pub pub_decls: usize,
    pub eq_theorems: usize,
    pub bound_theorems: usize,
    pub unfolding_count: usize,
    pub imports: usize,
    pub tactic_refl: usize,
    pub tactic_omega: usize,
    pub tactic_ap: usize,
    pub tactic_sym: usize,
    pub tactic_rw: usize,
    pub tactic_elim: usize,
    pub holes_or_axioms: usize,
}

#[derive(Debug, Default, Clone)]
pub struct AnTTProjectReport {
    pub modules: Vec<AnTTModuleStats>,
    pub total_files: usize,
    pub total_lines: usize,
    pub total_code_lines: usize,
    pub total_comment_lines: usize,
    pub total_pub_decls: usize,
    pub total_eq_theorems: usize,
    pub total_bound_theorems: usize,
    pub total_unfolding: usize,
    pub total_imports: usize,
    pub total_tactic_refl: usize,
    pub total_tactic_omega: usize,
    pub total_tactic_ap: usize,
    pub total_tactic_sym: usize,
    pub total_tactic_rw: usize,
    pub total_tactic_elim: usize,
    pub total_holes_or_axioms: usize,
}

fn count_word(line: &str, word: &str) -> usize {
    let mut count = 0usize;
    let bytes = line.as_bytes();
    let wb = word.as_bytes();
    let mut i = 0usize;
    while i + wb.len() <= bytes.len() {
        if &bytes[i..i + wb.len()] == wb {
            let left_ok = i == 0 || !is_ident_char(bytes[i - 1]);
            let right_pos = i + wb.len();
            let right_ok = right_pos == bytes.len() || !is_ident_char(bytes[right_pos]);
            if left_ok && right_ok {
                count += 1;
                i = right_pos;
                continue;
            }
        }
        i += 1;
    }
    count
}

#[inline]
fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

pub fn analyze_antt_source(label: String, src: &str) -> AnTTModuleStats {
    let mut st = AnTTModuleStats {
        path: label,
        ..Default::default()
    };

    for raw_line in src.lines() {
        st.total_lines += 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("--") {
            st.comment_lines += 1;
            continue;
        }
        // Strip inline `--` comments conservatively for metric counting.
        let code = match trimmed.find("--") {
            Some(pos) => trimmed[..pos].trim(),
            None => trimmed,
        };
        if code.is_empty() {
            st.comment_lines += 1;
            continue;
        }
        st.code_lines += 1;

        if code.starts_with("import ") || code.starts_with("pub import ") {
            st.imports += 1;
        }
        if code.starts_with("pub ") && code.contains(':') {
            st.pub_decls += 1;
            if code.contains('≡') {
                st.eq_theorems += 1;
            }
            if code.contains('≤') || code.contains(" < ") || code.contains('≥') || code.contains(" > ") {
                st.bound_theorems += 1;
            }
        }
        if code.starts_with("unfolding ") {
            st.unfolding_count += 1;
        }

        st.tactic_refl += count_word(code, "refl");
        st.tactic_omega += count_word(code, "omega");
        st.tactic_ap += count_word(code, "ap");
        st.tactic_sym += count_word(code, "sym");
        st.tactic_rw += count_word(code, "rw");
        st.tactic_elim += count_word(code, "elim");

        st.holes_or_axioms += count_word(code, "sorry")
            + count_word(code, "admit")
            + count_word(code, "postulate")
            + count_word(code, "axiom")
            + count_word(code, "assume");
    }

    st
}

pub fn analyze_antt_path(root: &Path) -> Result<AnTTProjectReport, String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut entries: Vec<PathBuf> = Vec::new();

    while let Some(p) = stack.pop() {
        if p.is_dir() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(name, ".git" | "target" | "node_modules" | "build") {
                continue;
            }
            entries.clear();
            let rd = fs::read_dir(&p).map_err(|e| err_read_dir(&p, e))?;
            for ent in rd.flatten() {
                entries.push(ent.path());
            }
            entries.sort();
            stack.extend(entries.drain(..).rev());
            continue;
        }
        if p.extension().and_then(|s| s.to_str()) == Some("antt") {
            files.push(p);
        }
    }
    files.sort();

    let mut report = AnTTProjectReport::default();
    for f in &files {
        let txt = fs::read_to_string(f).map_err(|e| err_read_file(f, e))?;
        let rel = f
            .strip_prefix(root)
            .ok()
            .filter(|r| !r.as_os_str().is_empty())
            .unwrap_or(f.as_path());
        let st = analyze_antt_rel(rel, &txt);

        report.total_files += 1;
        report.total_lines += st.total_lines;
        report.total_code_lines += st.code_lines;
        report.total_comment_lines += st.comment_lines;
        report.total_pub_decls += st.pub_decls;
        report.total_eq_theorems += st.eq_theorems;
        report.total_bound_theorems += st.bound_theorems;
        report.total_unfolding += st.unfolding_count;
        report.total_imports += st.imports;
        report.total_tactic_refl += st.tactic_refl;
        report.total_tactic_omega += st.tactic_omega;
        report.total_tactic_ap += st.tactic_ap;
        report.total_tactic_sym += st.tactic_sym;
        report.total_tactic_rw += st.tactic_rw;
        report.total_tactic_elim += st.tactic_elim;
        report.total_holes_or_axioms += st.holes_or_axioms;
        report.modules.push(st);
    }
    Ok(report)
}

impl AnTTProjectReport {
    pub fn format_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "antt-insights: files={} pub_decls={} eq={} bound={} unfolding={} holes={}",
            self.total_files,
            self.total_pub_decls,
            self.total_eq_theorems,
            self.total_bound_theorems,
            self.total_unfolding,
            self.total_holes_or_axioms
        );
        let _ = writeln!(
            out,
            "  lines: total={} code={} comment={} imports={}",
            self.total_lines, self.total_code_lines, self.total_comment_lines, self.total_imports
        );
        let _ = writeln!(
            out,
            "  tactics: refl={} omega={} ap={} sym={} rw={} elim={}",
            self.total_tactic_refl,
            self.total_tactic_omega,
            self.total_tactic_ap,
            self.total_tactic_sym,
            self.total_tactic_rw,
            self.total_tactic_elim
        );
        for m in &self.modules {
            let _ = writeln!(
                out,
                "  - {}: decls={} (eq={}, bound={}) lines={} holes={}",
                m.path, m.pub_decls, m.eq_theorems, m.bound_theorems, m.code_lines, m.holes_or_axioms
            );
        }
        out
    }

    pub fn to_json(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"schema\":\"rattle.antt_insights.v1\",\"summary\":{{\"files\":{},\"total_lines\":{},\"code_lines\":{},\"comment_lines\":{},\"pub_decls\":{},\"eq_theorems\":{},\"bound_theorems\":{},\"unfolding\":{},\"imports\":{},\"holes_or_axioms\":{},\"tactics\":{{\"refl\":{},\"omega\":{},\"ap\":{},\"sym\":{},\"rw\":{},\"elim\":{}}}}},\"modules\":[",
            self.total_files,
            self.total_lines,
            self.total_code_lines,
            self.total_comment_lines,
            self.total_pub_decls,
            self.total_eq_theorems,
            self.total_bound_theorems,
            self.total_unfolding,
            self.total_imports,
            self.total_holes_or_axioms,
            self.total_tactic_refl,
            self.total_tactic_omega,
            self.total_tactic_ap,
            self.total_tactic_sym,
            self.total_tactic_rw,
            self.total_tactic_elim,
        );
        for (idx, m) in self.modules.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"path\":\"");
            push_json_escaped(&mut out, &m.path);
            let _ = write!(
                out,
                "\",\"total_lines\":{},\"code_lines\":{},\"comment_lines\":{},\"pub_decls\":{},\"eq_theorems\":{},\"bound_theorems\":{},\"unfolding\":{},\"imports\":{},\"holes_or_axioms\":{},\"tactics\":{{\"refl\":{},\"omega\":{},\"ap\":{},\"sym\":{},\"rw\":{},\"elim\":{}}}}}",
                m.total_lines,
                m.code_lines,
                m.comment_lines,
                m.pub_decls,
                m.eq_theorems,
                m.bound_theorems,
                m.unfolding_count,
                m.imports,
                m.holes_or_axioms,
                m.tactic_refl,
                m.tactic_omega,
                m.tactic_ap,
                m.tactic_sym,
                m.tactic_rw,
                m.tactic_elim,
            );
        }
        out.push_str("]}");
        out
    }
}

fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

#[cold]
fn err_read_dir(p: &Path, e: std::io::Error) -> String {
    format!("read_dir {}: {e}", p.display())
}

#[cold]
fn err_read_file(p: &Path, e: std::io::Error) -> String {
    format!("read {}: {e}", p.display())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analyze_antt_source_counts() {
        let sample = "\
-- comment line
import Core
pub add_zero : (n : ℕ) → n + 0 ≡ n
add_zero zero = refl
add_zero (suc n) = ap suc (add_zero n)
pub bound_ok : (d : ℕ) → d < 128 → d + 1 ≤ 128
bound_ok d h = omega
";
        let st = analyze_antt_source("Sample.antt".into(), sample);
        assert_eq!(st.pub_decls, 2);
        assert_eq!(st.eq_theorems, 1);
        assert_eq!(st.bound_theorems, 1);
        assert_eq!(st.imports, 1);
        assert_eq!(st.tactic_refl, 1);
        assert_eq!(st.tactic_ap, 1);
        assert_eq!(st.tactic_omega, 1);
        assert_eq!(st.holes_or_axioms, 0);
    }

    #[test]
    fn test_analyze_wasm_backend_specs_zero_holes() {
        let specs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins/wasm-backend/specs/src");
        if specs.is_dir() {
            let report = analyze_antt_path(&specs).expect("analyze specs");
            assert!(report.total_files >= 8);
            assert!(report.total_pub_decls >= 100);
            assert_eq!(report.total_holes_or_axioms, 0);
            let json = report.to_json();
            assert!(json.contains("\"schema\":\"rattle.antt_insights.v1\""));
        }
    }
}

fn analyze_antt_rel(rel: &Path, txt: &str) -> AnTTModuleStats {
    analyze_antt_source(rel.display().to_string(), txt)
}
