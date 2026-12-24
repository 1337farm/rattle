// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Attribution & License: https://github.com/1337farm/licensing
//
// Structured, dry-run clone/allocation fix-plan generator (`rattle_wasm_opt --fix-plan`).
// Pure `std`, zero external dependencies, zero `.unwrap()`, zero recursion, zero loop heap churn.
// Classifies mechanical Rust clone/alloc patterns with exact byte spans, verbatim staleness
// guards (`original`), honest confidence tiers (`safe_auto` | `rustc_gated` | `review_patch`),
// hot-loop weighting (`in_loop`), explicit `risk` notes, and overlap rejection so downstream
// appliers never corrupt source files or apply unverified borrow-changing rewrites.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::build_op::json_esc;
use super::build_op_ext::mask_non_code_keep_newlines;

pub const FIX_PLAN_SCHEMA: &str = "rattle.fix_plan.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixConfidence {
    /// Syntactically and semantically guaranteed safe without changing ownership/borrows.
    SafeAuto,
    /// Mechanically trivial rewrite that must be gated by `cargo check` with automatic rollback.
    RustcGated,
    /// Structural rewrite needing human or borrow/lifecycle verification before applying.
    ReviewPatch,
}

impl FixConfidence {
    pub fn as_str(&self) -> &'static str {
        match self {
            FixConfidence::SafeAuto => "safe_auto",
            FixConfidence::RustcGated => "rustc_gated",
            FixConfidence::ReviewPatch => "review_patch",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixEdit {
    pub file: String,
    pub line: u64,
    pub start_byte: usize,
    pub end_byte: usize,
    pub rule: &'static str,
    pub confidence: FixConfidence,
    pub in_loop: bool,
    pub original: String,
    pub replacement: String,
    pub reason: String,
    pub risk: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixPlanReport {
    pub target: String,
    pub files_scanned: u64,
    pub edits: Vec<FixEdit>,
    pub skipped_overlaps: u64,
}

fn should_skip_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "target" | "node_modules" | "dist" | "build" | "__pycache__" | ".next"
    )
}

fn is_test_rs_file(path: &Path) -> bool {
    match path.file_name().and_then(|s| s.to_str()) {
        Some(name) => name == "tests.rs" || name.ends_with("_test.rs") || name.ends_with("_tests.rs"),
        None => false,
    }
}

fn collect_rs_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    if root.is_file() {
        if root.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(root.to_path_buf());
        }
        return Ok(out);
    }
    let mut stack = Vec::with_capacity(16);
    stack.push(root.to_path_buf());
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) => return Err(format!("read_dir {} failed: {e}", dir.display())),
        };
        for ent_res in rd {
            let ent = match ent_res {
                Ok(e) => e,
                Err(_) => continue,
            };
            let path = ent.path();
            if path.is_dir() {
                if let Some(s) = ent.file_name().to_str() {
                    if !should_skip_dir(s) {
                        stack.push(path);
                    }
                }
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") && !is_test_rs_file(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn rel_label(root: &Path, file: &Path) -> String {
    if root.is_file() {
        return file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("lib.rs")
            .to_string();
    }
    match file.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => file.to_string_lossy().replace('\\', "/"),
    }
}

fn is_ident_b(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn find_matching_brace(b: &[u8], open_pos: usize) -> Option<usize> {
    if open_pos >= b.len() || b[open_pos] != b'{' {
        return None;
    }
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < b.len() {
        match b[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn is_scalar_copy_type(ty: &str) -> bool {
    let t = ty.trim();
    matches!(
        t,
        "u8" | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "f32"
            | "f64"
            | "bool"
            | "char"
    )
}

fn is_enum_all_copy_variants(body: &str) -> bool {
    let mut saw_variant = false;
    for raw in body.split(',') {
        let v = raw.trim();
        if v.is_empty() {
            continue;
        }
        saw_variant = true;
        // Reject struct variants for now; only allow unit variants or scalar tuple variants.
        if v.contains('{') {
            return false;
        }
        if let Some(lp) = v.find('(') {
            let Some(rp) = v.rfind(')') else {
                return false;
            };
            if rp <= lp + 1 {
                continue;
            }
            let inner = &v[lp + 1..rp];
            for field in inner.split(',') {
                if !is_scalar_copy_type(field) {
                    return false;
                }
            }
        }
    }
    saw_variant
}

fn next_line_span(bytes: &[u8], start: usize) -> (usize, usize) {
    let mut end = start;
    while end < bytes.len() && bytes[end] != b'\n' {
        end += 1;
    }
    let line_end = if end > start && bytes[end - 1] == b'\r' {
        end - 1
    } else {
        end
    };
    let next = if end < bytes.len() { end + 1 } else { end };
    (line_end, next)
}

fn line_number_at(src: &str, byte_idx: usize) -> u64 {
    let end = byte_idx.min(src.len());
    let mut line = 1u64;
    for &b in &src.as_bytes()[..end] {
        if b == b'\n' {
            line += 1;
        }
    }
    line
}

fn push_derive_copy_edit(
    src: &str,
    file_label: &str,
    ds: usize,
    de: usize,
    has_clone: bool,
    edits: &mut Vec<FixEdit>,
) {
    let orig_inner = src.get(ds..de).unwrap_or("");
    let repl = if has_clone {
        format!("Copy, {orig_inner}")
    } else {
        format!("Copy, Clone, {orig_inner}")
    };
    edits.push(FixEdit {
        file: file_label.to_string(),
        line: line_number_at(src, ds),
        start_byte: ds,
        end_byte: de,
        rule: "derive_copy_enum",
        confidence: FixConfidence::SafeAuto,
        in_loop: false,
        original: orig_inner.to_string(),
        replacement: repl,
        reason: "All enum variants are unit or scalar Copy primitives.".to_string(),
        risk: "Check public SemVer if adding trait impls on exported crate APIs.",
    });
}

fn scan_derive_copy_enums(
    src: &str,
    masked: &str,
    file_label: &str,
    edits: &mut Vec<FixEdit>,
) {
    let mb = masked.as_bytes();
    let mut line_start = 0usize;
    let mut prev_derive_span: Option<(usize, usize)> = None;
    let mut prev_derive_has_copy = false;
    let mut prev_derive_has_clone = false;

    while line_start < mb.len() {
        let (line_end, next_start) = next_line_span(mb, line_start);
        let raw_line = &masked[line_start..line_end];
        let orig_line = src.get(line_start..line_end).unwrap_or("");
        let trimmed = orig_line.trim();
        if trimmed.starts_with("#[derive(") {
            if let Some(rp) = orig_line.find(")]") {
                let lp = orig_line.find('(').unwrap_or(0);
                let inner = &orig_line[lp + 1..rp];
                let has_copy = inner.split(',').any(|t| t.trim() == "Copy");
                let has_clone = inner.split(',').any(|t| t.trim() == "Clone");
                prev_derive_span = Some((line_start + lp + 1, line_start + rp));
                prev_derive_has_copy = has_copy;
                prev_derive_has_clone = has_clone;
            }
        } else if trimmed.starts_with("pub enum ") || trimmed.starts_with("enum ") {
            if let (Some((ds, de)), false) = (prev_derive_span, prev_derive_has_copy) {
                if let Some(rel_open) = raw_line.find('{') {
                    let header = &raw_line[..rel_open];
                    // Skip generic enums (`<T>` / `<'a>`) where adding `Copy` adds trait bounds.
                    if !header.contains('<') {
                        let abs_open = line_start + rel_open;
                        if let Some(abs_close) = find_matching_brace(mb, abs_open) {
                            let ebody = &masked[abs_open + 1..abs_close];
                            if is_enum_all_copy_variants(ebody) {
                                push_derive_copy_edit(src, file_label, ds, de, prev_derive_has_clone, edits);
                            }
                        }
                    }
                }
            }
            prev_derive_span = None;
        } else if !trimmed.is_empty() && !trimmed.starts_with("#[") && !trimmed.starts_with("//") {
            prev_derive_span = None;
        }
        line_start = next_start;
    }
}

fn push_line_edit(
    src: &str,
    file_label: &str,
    line_no: u64,
    start_byte: usize,
    end_byte: usize,
    rule: &'static str,
    confidence: FixConfidence,
    in_loop: bool,
    replacement: &str,
    reason: &str,
    risk: &'static str,
    edits: &mut Vec<FixEdit>,
) {
    let original = src.get(start_byte..end_byte).unwrap_or("").to_string();
    if original.is_empty() {
        return;
    }
    edits.push(FixEdit {
        file: file_label.to_string(),
        line: line_no,
        start_byte,
        end_byte,
        rule,
        confidence,
        in_loop,
        original,
        replacement: replacement.to_string(),
        reason: reason.to_string(),
        risk,
    });
}

fn mark_loop_lines(masked: &str, out: &mut Vec<bool>) {
    out.clear();
    let total_lines = masked.lines().count().max(1);
    out.resize(total_lines, false);

    let b = masked.as_bytes();
    let mut brace_is_loop: Vec<bool> = Vec::with_capacity(16);
    let mut loop_depth = 0usize;
    let mut pending_loop = false;
    let mut line_idx = 0usize;
    let mut i = 0usize;

    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line_idx += 1;
            i += 1;
            continue;
        }
        if c == b'{' {
            brace_is_loop.push(pending_loop);
            if pending_loop {
                loop_depth += 1;
                pending_loop = false;
            }
            if loop_depth > 0 && line_idx < out.len() {
                out[line_idx] = true;
            }
            i += 1;
            continue;
        }
        if c == b'}' {
            if let Some(was_loop) = brace_is_loop.pop() {
                if was_loop {
                    loop_depth = loop_depth.saturating_sub(1);
                }
            }
            i += 1;
            continue;
        }
        if loop_depth > 0 && line_idx < out.len() {
            out[line_idx] = true;
        }
        if is_ident_b(c) {
            let s = i;
            while i < b.len() && is_ident_b(b[i]) {
                i += 1;
            }
            let kw = &masked[s..i];
            if matches!(kw, "for" | "while" | "loop") {
                pending_loop = true;
            } else if kw == "fn" || kw == "match" || kw == "if" || kw == "else" {
                pending_loop = false;
            }
            continue;
        }
        i += 1;
    }
}

fn scan_line_patterns(
    src: &str,
    masked: &str,
    file_label: &str,
    loop_lines: &[bool],
    edits: &mut Vec<FixEdit>,
) {
    let mb = masked.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    while byte_off < mb.len() {
        let (line_end, next_start) = next_line_span(mb, byte_off);
        let mline = &masked[byte_off..line_end];
        let line_len = line_end - byte_off;
        let line_no = (idx as u64) + 1;
        let in_loop = loop_lines.get(idx).copied().unwrap_or(false);
        let t = mline.trim_start();

        let skip_cold = t.starts_with("return Err(")
            || t.starts_with(".map_err(")
            || t.starts_with(".ok_or_else(")
            || t.contains("=> return Err(")
            || t.contains("=> Err(");

        if !skip_cold {
            // Rule A: `.cloned()` -> `.copied()` (rustc_gated) — find all sites on line
            let mut coff = 0usize;
            while let Some(rel) = mline[coff..].find(".cloned()") {
                let s = byte_off + coff + rel;
                push_line_edit(
                    src,
                    file_label,
                    line_no,
                    s,
                    s + ".cloned()".len(),
                    "cloned_to_copied",
                    FixConfidence::RustcGated,
                    in_loop,
                    ".copied()",
                    "Prefer `.copied()` over `.cloned()` for Copy elements.",
                    "Requires `cargo check` rollback guard: fails to compile if element type is not Copy.",
                    edits,
                );
                coff += rel + ".cloned()".len();
            }

            // Rule B: `let mut x = y.clone();` (Pattern 1: clone-to-mutate-then-push)
            if t.starts_with("let mut ") && t.contains(".clone()") {
                if let Some(rel) = mline.find(".clone()") {
                    let s = byte_off + rel;
                    push_line_edit(
                        src,
                        file_label,
                        line_no,
                        byte_off,
                        byte_off + line_len,
                        "clone_mutate_push",
                        FixConfidence::ReviewPatch,
                        in_loop,
                        "",
                        "Clone into mutable binding detected; clamp/mutate in place or borrow if source is unused after this point.",
                        "Verify source binding is not read again after mutation and does not violate slice immutability.",
                        edits,
                    );
                    let _ = s;
                }
            }

            // Rule C: `.pop().unwrap_or_else(|| x.clone())` (Pattern 2: pool fallback clone)
            if t.contains(".pop()") && t.contains("unwrap_or_else(") && t.contains(".clone()") {
                push_line_edit(
                    src,
                    file_label,
                    line_no,
                    byte_off,
                    byte_off + line_len,
                    "pool_pop_clone_fallback",
                    FixConfidence::ReviewPatch,
                    in_loop,
                    "",
                    "Pooled Vec fallback clones source slice; reuse a cleared scratch buffer in place instead of cloning.",
                    "Verify pooled buffer ownership and ensure `.clear()` runs before reuse.",
                    edits,
                );
            }

            // Rule D: `bucket[p].push(items[i].clone())` (Pattern 3: side-bucket clone push)
            if t.contains(".push(") && t.contains('[') && t.contains(".clone())") {
                push_line_edit(
                    src,
                    file_label,
                    line_no,
                    byte_off,
                    byte_off + line_len,
                    "side_bucket_clone_push",
                    FixConfidence::ReviewPatch,
                    in_loop,
                    "",
                    "Side-bucket pushes cloned indexed element; store `usize` indices if bucket consumers are read-only.",
                    "Multi-site refactor: changing bucket element type from `Vec<T>` to `Vec<usize>` cascades to downstream readers.",
                    edits,
                );
            }

            // Rule E: `let mut buf = Vec::new();` inside a loop (hoist candidate)
            if in_loop && t.starts_with("let mut ") && t.contains("Vec::new()") {
                push_line_edit(
                    src,
                    file_label,
                    line_no,
                    byte_off,
                    byte_off + line_len,
                    "loop_vec_new_hoist",
                    FixConfidence::ReviewPatch,
                    true,
                    "",
                    "Loop-local `Vec::new()` allocation; hoist outside the loop with `Vec::with_capacity(...)` and call `.clear()` at loop top.",
                    "Unsafe if buffer escapes loop by move/return, is captured by a closure, or borrows loop-local lifetimes.",
                    edits,
                );
            }
        }

        byte_off = next_start;
        idx += 1;
    }
}

/// Drops overlapping edits deterministically (keeping the earlier/higher-confidence edit)
/// so automated appliers can patch files in descending byte order without offset drift.
pub fn filter_non_overlapping_edits(mut edits: Vec<FixEdit>) -> (Vec<FixEdit>, u64) {
    edits.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.start_byte.cmp(&b.start_byte))
            .then_with(|| a.end_byte.cmp(&b.end_byte))
    });
    let mut kept: Vec<FixEdit> = Vec::with_capacity(edits.len());
    let mut skipped = 0u64;
    for edit in edits {
        let overlaps = kept.last().is_some_and(|prev| {
            prev.file == edit.file && edit.start_byte < prev.end_byte
        });
        if overlaps {
            skipped += 1;
        } else {
            kept.push(edit);
        }
    }
    (kept, skipped)
}

fn scan_one_file(target: &Path, path: &Path, loop_lines: &mut Vec<bool>, edits: &mut Vec<FixEdit>) -> Result<(), String> {
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return Err(format!("read {} failed: {e}", path.display())),
    };
    let label = rel_label(target, path);
    scan_rust_fix_plan_source(&src, &label, loop_lines, edits);
    Ok(())
}

pub fn scan_rust_fix_plan_source(src: &str, file_label: &str, loop_lines: &mut Vec<bool>, edits: &mut Vec<FixEdit>) {
    let masked = mask_non_code_keep_newlines(src, false);
    mark_loop_lines(&masked, loop_lines);
    scan_derive_copy_enums(src, &masked, file_label, edits);
    scan_line_patterns(src, &masked, file_label, loop_lines, edits);
}

pub fn generate_fix_plan(target: &Path) -> Result<FixPlanReport, String> {
    let files = collect_rs_files(target)?;
    let mut raw_edits: Vec<FixEdit> = Vec::new();
    let mut loop_lines: Vec<bool> = Vec::with_capacity(256);
    for path in &files {
        scan_one_file(target, path, &mut loop_lines, &mut raw_edits)?;
    }
    let (edits, skipped_overlaps) = filter_non_overlapping_edits(raw_edits);
    Ok(FixPlanReport {
        target: target.to_string_lossy().replace('\\', "/"),
        files_scanned: files.len() as u64,
        edits,
        skipped_overlaps,
    })
}

fn inc_count<'a>(map: &mut BTreeMap<&'a str, u64>, key: &'a str) {
    if let Some(v) = map.get_mut(key) {
        *v += 1;
    } else {
        map.insert(key, 1);
    }
}

impl FixPlanReport {
    pub fn to_json(&self) -> String {
        let mut by_conf: BTreeMap<&str, u64> = BTreeMap::new();
        let mut by_rule: BTreeMap<&str, u64> = BTreeMap::new();
        for e in &self.edits {
            inc_count(&mut by_conf, e.confidence.as_str());
            inc_count(&mut by_rule, e.rule);
        }
        let mut out = String::with_capacity(512 + self.edits.len() * 240);
        let _ = write!(
            out,
            "{{\"schema\":\"{}\",\"target\":{},\"files_scanned\":{},\"total_edits\":{},\"skipped_overlaps\":{},\"by_confidence\":{{",
            FIX_PLAN_SCHEMA,
            json_esc(&self.target),
            self.files_scanned,
            self.edits.len(),
            self.skipped_overlaps
        );
        for (i, (k, v)) in by_conf.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{}:{v}", json_esc(k));
        }
        out.push_str("},\"by_rule\":{");
        for (i, (k, v)) in by_rule.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{}:{v}", json_esc(k));
        }
        out.push_str("},\"edits\":[");
        for (i, e) in self.edits.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"file\":{},\"line\":{},\"start_byte\":{},\"end_byte\":{},\"rule\":{},\"confidence\":{},\"in_loop\":{},\"original\":{},\"replacement\":{},\"reason\":{},\"risk\":{}}}",
                json_esc(&e.file),
                e.line,
                e.start_byte,
                e.end_byte,
                json_esc(e.rule),
                json_esc(e.confidence.as_str()),
                e.in_loop,
                json_esc(&e.original),
                json_esc(&e.replacement),
                json_esc(&e.reason),
                json_esc(e.risk),
            );
        }
        out.push_str("]}");
        out
    }

    pub fn format_text(&self) -> String {
        let mut by_conf: BTreeMap<&str, u64> = BTreeMap::new();
        let mut by_rule: BTreeMap<&str, u64> = BTreeMap::new();
        let mut hot = 0u64;
        for e in &self.edits {
            inc_count(&mut by_conf, e.confidence.as_str());
            inc_count(&mut by_rule, e.rule);
            if e.in_loop {
                hot += 1;
            }
        }
        let mut out = String::with_capacity(512);
        let _ = writeln!(
            out,
            "fix-plan target={} files={} edits={} (in_loop={} skipped_overlaps={})",
            self.target,
            self.files_scanned,
            self.edits.len(),
            hot,
            self.skipped_overlaps
        );
        let _ = writeln!(
            out,
            "  confidence: safe_auto={} rustc_gated={} review_patch={}",
            by_conf.get("safe_auto").copied().unwrap_or(0),
            by_conf.get("rustc_gated").copied().unwrap_or(0),
            by_conf.get("review_patch").copied().unwrap_or(0),
        );
        for (rule, cnt) in &by_rule {
            let _ = writeln!(out, "  rule {rule}: {cnt}");
        }
        out
    }
}
