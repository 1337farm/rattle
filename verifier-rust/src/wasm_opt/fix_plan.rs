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
use super::cdp_workop::{parse_json, JsonVal};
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
        ".git" | ".agents" | "target" | "node_modules" | "vendor" | "dist" | "build" | "__pycache__" | ".next"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceLang {
    Rust,
    JsTs,
    Html,
    Css,
    Shader,
    Python,
}

fn detect_source_lang(path: &Path) -> Option<SourceLang> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => Some(SourceLang::Rust),
        Some("js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx") => Some(SourceLang::JsTs),
        Some("html" | "htm") => Some(SourceLang::Html),
        Some("css") => Some(SourceLang::Css),
        Some("wgsl" | "glsl" | "vert" | "frag" | "comp") => Some(SourceLang::Shader),
        Some("py") => Some(SourceLang::Python),
        _ => None,
    }
}

fn is_test_source_file(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    if rel.components().any(|c| c.as_os_str() == "tests") {
        return true;
    }
    match path.file_name().and_then(|s| s.to_str()) {
        Some(name) => {
            name == "tests.rs"
                || name.ends_with("_test.rs")
                || name.ends_with("_tests.rs")
                || name.ends_with(".test.js")
                || name.ends_with(".test.mjs")
                || name.ends_with(".test.ts")
                || name.ends_with(".spec.js")
                || name.ends_with(".spec.ts")
                || (name.starts_with("test_") && name.ends_with(".py"))
                || name.ends_with("_test.py")
        }
        None => false,
    }
}

fn collect_source_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    if root.is_file() {
        if detect_source_lang(root).is_some() {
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
            } else if detect_source_lang(&path).is_some() && !is_test_source_file(root, &path) {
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

fn is_obviously_non_copy_cloned_line(mline: &str) -> bool {
    const NON_COPY_MARKERS: &[&str] = &[
        "Vec<String>",
        "Vec<Vec<",
        "Option<String>",
        "Result<String",
        ": String =",
        ": HashMap<",
        ": BTreeMap<",
        ": HashSet<",
        ": BTreeSet<",
        "PathBuf",
        "OsString",
        "Arc::",
        "Rc::",
        "JsonVal",
        "as_arr()",
        "as_obj()",
        "Box<",
        "Cow<",
        "VecDeque<",
        "CString",
        "Mutex<",
        "RwLock<",
        "RefCell<",
        ".ends_with(",
    ];
    NON_COPY_MARKERS.iter().any(|m| mline.contains(m))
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
    let mut brace_depth = 0usize;
    let mut pending_cfg_test = false;
    let mut cfg_test_start_depth: Option<usize> = None;
    while byte_off < mb.len() {
        let (line_end, next_start) = next_line_span(mb, byte_off);
        let mline = &masked[byte_off..line_end];
        let line_len = line_end - byte_off;
        let line_no = (idx as u64) + 1;
        let in_loop = loop_lines.get(idx).copied().unwrap_or(false);
        let t = mline.trim_start();

        if t.starts_with("#[cfg(test)]") || t.contains("#[cfg(all(test") {
            pending_cfg_test = true;
        }
        let line_in_cfg_test = cfg_test_start_depth.is_some();
        for &ch in mline.as_bytes() {
            if ch == b'{' {
                brace_depth += 1;
                if pending_cfg_test && cfg_test_start_depth.is_none() {
                    cfg_test_start_depth = Some(brace_depth);
                    pending_cfg_test = false;
                }
            } else if ch == b'}' {
                if cfg_test_start_depth == Some(brace_depth) {
                    cfg_test_start_depth = None;
                }
                brace_depth = brace_depth.saturating_sub(1);
            }
        }
        if pending_cfg_test && t.trim_end().ends_with(';') && !mline.contains('{') {
            pending_cfg_test = false;
        }

        let skip_cold = line_in_cfg_test
            || cfg_test_start_depth.is_some()
            || t.starts_with("return Err(")
            || t.starts_with(".map_err(")
            || t.starts_with(".ok_or_else(")
            || t.contains("=> return Err(")
            || t.contains("=> Err(");

        if !skip_cold {
            // Rule A: `.cloned()` -> `.copied()` (rustc_gated) — find all sites on line
            let mut coff = 0usize;
            let prev_line = if byte_off > 0 {
                let p_end = byte_off.saturating_sub(1);
                let p_start = masked[..p_end].rfind('\n').map(|i| i + 1).unwrap_or(0);
                &masked[p_start..p_end]
            } else {
                ""
            };
            let next_line = if next_start < mb.len() {
                let (ne, _) = next_line_span(mb, next_start);
                &masked[next_start..ne]
            } else {
                ""
            };
            let prev_is_chain = !prev_line.trim_end().ends_with(';') && !prev_line.trim_end().ends_with('{') && !prev_line.trim_end().ends_with('}');
            let skip_cloned = is_obviously_non_copy_cloned_line(mline)
                || (prev_is_chain && is_obviously_non_copy_cloned_line(prev_line))
                || next_line.contains(".unwrap_or(JsonVal");
            while !skip_cloned && mline[coff..].contains(".cloned()") {
                let Some(rel) = mline[coff..].find(".cloned()") else { break; };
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
            if t.starts_with("let mut ") && t.contains(".clone()") && !t.contains("Arc::new(") && !t.contains("Rc::new(") {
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

fn confidence_rank(c: FixConfidence) -> u8 {
    match c {
        FixConfidence::SafeAuto => 0,
        FixConfidence::RustcGated => 1,
        FixConfidence::ReviewPatch => 2,
    }
}

/// Drops overlapping edits deterministically (keeping the higher-confidence edit, then
/// earlier byte range) so automated appliers can patch files in descending byte order
/// without offset drift.
pub fn filter_non_overlapping_edits(mut edits: Vec<FixEdit>) -> (Vec<FixEdit>, u64) {
    edits.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| confidence_rank(a.confidence).cmp(&confidence_rank(b.confidence)))
            .then_with(|| a.start_byte.cmp(&b.start_byte))
            .then_with(|| a.end_byte.cmp(&b.end_byte))
    });
    let mut kept: Vec<FixEdit> = Vec::with_capacity(edits.len());
    let mut skipped = 0u64;
    for edit in edits {
        let overlaps = kept
            .iter()
            .rev()
            .take_while(|prev| prev.file == edit.file)
            .any(|prev| edit.start_byte < prev.end_byte && prev.start_byte < edit.end_byte);
        if overlaps {
            skipped += 1;
        } else {
            kept.push(edit);
        }
    }
    kept.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.start_byte.cmp(&b.start_byte))
            .then_with(|| a.end_byte.cmp(&b.end_byte))
    });
    (kept, skipped)
}

fn is_js_method_def_raf(mline: &str) -> bool {
    let Some(pos) = mline.find("requestAnimationFrame(") else {
        return false;
    };
    let after_open = &mline[pos + "requestAnimationFrame(".len()..];
    let trimmed_arg = after_open.trim_start();
    if trimmed_arg.starts_with("function") || trimmed_arg.starts_with('(') {
        return false;
    }
    let ab = after_open.as_bytes();
    let mut depth = 1usize;
    let mut i = 0usize;
    while i < ab.len() {
        match ab[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let rest = after_open[i + 1..].trim_start();
                    return rest.starts_with('{');
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

pub(crate) fn is_inner_html_write(mline: &str) -> bool {
    let mut off = 0usize;
    while let Some(rel) = mline[off..].find(".innerHTML") {
        let after = mline[off + rel + ".innerHTML".len()..].trim_start();
        if after.starts_with("+=") || (after.starts_with('=') && !after.starts_with("==")) {
            return true;
        }
        off += rel + ".innerHTML".len();
    }
    false
}

pub(crate) fn has_js_dom_or_style_write(mline: &str) -> bool {
    mline.contains(".style.")
        || mline.contains(".classList.")
        || mline.contains(".appendChild(")
        || mline.contains(".removeChild(")
        || mline.contains(".replaceChild(")
        || mline.contains(".insertBefore(")
        || mline.contains(".setAttribute(")
        || mline.contains(".removeAttribute(")
        || mline.contains(".textContent")
        || is_inner_html_write(mline)
}

pub(crate) fn js_enclosing_block_has_dom_write(clean: &str, pos: usize) -> bool {
    let b = clean.as_bytes();
    let p = pos.min(b.len());
    // Find opening '{' of innermost enclosing block
    let mut depth = 0usize;
    let mut open = 0usize;
    let mut i = p;
    while i > 0 {
        i -= 1;
        if b[i] == b'}' {
            depth += 1;
        } else if b[i] == b'{' {
            if depth == 0 {
                open = i + 1;
                break;
            }
            depth -= 1;
        }
    }
    // Find matching closing '}'
    depth = 0;
    let mut close = b.len();
    let mut j = open;
    while j < b.len() {
        if b[j] == b'{' {
            depth += 1;
        } else if b[j] == b'}' {
            if depth == 0 {
                close = j;
                break;
            }
            depth -= 1;
        }
        j += 1;
    }
    has_js_dom_or_style_write(&clean[open..close])
}

pub(super) fn js_enclosing_scope_uses_document_fragment(masked: &str, target_byte: usize) -> bool {
    let mb = masked.as_bytes();
    let end = target_byte.min(mb.len());
    // Find the nearest enclosing unmatched '{' before end (function/block scope).
    let mut depth: i32 = 0;
    let mut scope_start = 0usize;
    let mut i = end;
    while i > 0 {
        i -= 1;
        match mb[i] {
            b'}' => depth += 1,
            b'{' => {
                if depth == 0 {
                    scope_start = i;
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    // Walk up to 4 enclosing brace scopes (e.g. function -> for -> if -> for) to find
    // a `createDocumentFragment(` declaration guarding this loop.
    let mut outer_start = scope_start;
    let mut cur = scope_start;
    for _ in 0..4 {
        if cur == 0 {
            break;
        }
        depth = 0;
        let mut found_outer = false;
        let mut j = cur;
        while j > 0 {
            j -= 1;
            match mb[j] {
                b'}' => depth += 1,
                b'{' => {
                    if depth == 0 {
                        outer_start = j;
                        cur = j;
                        found_outer = true;
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        if !found_outer {
            break;
        }
    }
    masked[outer_start..end].contains("createDocumentFragment(")
}

fn loop_region_uses_document_fragment(masked: &str, loop_lines: &[bool], target_idx: usize) -> bool {
    if !loop_lines.get(target_idx).copied().unwrap_or(false) {
        return false;
    }
    let mb = masked.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    while byte_off < mb.len() {
        let (_line_end, next_start) = next_line_span(mb, byte_off);
        if idx == target_idx {
            return js_enclosing_scope_uses_document_fragment(masked, byte_off);
        }
        byte_off = next_start;
        idx += 1;
    }
    false
}

fn loop_region_has_dom_write(masked: &str, loop_lines: &[bool], target_idx: usize) -> bool {
    if !loop_lines.get(target_idx).copied().unwrap_or(false) {
        return false;
    }
    let mut start_idx = target_idx;
    while start_idx > 0 && loop_lines[start_idx - 1] {
        start_idx -= 1;
    }
    let mut end_idx = target_idx;
    while end_idx + 1 < loop_lines.len() && loop_lines[end_idx + 1] {
        end_idx += 1;
    }
    let mb = masked.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    while byte_off < mb.len() && idx <= end_idx {
        let (line_end, next_start) = next_line_span(mb, byte_off);
        if idx >= start_idx && has_js_dom_or_style_write(&masked[byte_off..line_end]) {
            return true;
        }
        byte_off = next_start;
        idx += 1;
    }
    false
}

pub fn scan_js_fix_plan_source(src: &str, file_label: &str, loop_lines: &mut Vec<bool>, edits: &mut Vec<FixEdit>) {
    let masked = mask_non_code_keep_newlines(src, true);
    mark_loop_lines(&masked, loop_lines);
    let mb = masked.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    while byte_off < mb.len() {
        let (line_end, next_start) = next_line_span(mb, byte_off);
        let mline = &masked[byte_off..line_end];
        let line_len = line_end - byte_off;
        let line_no = (idx as u64) + 1;
        let in_loop = loop_lines.get(idx).copied().unwrap_or(false);

        if mline.contains("requestAnimationFrame(") && !is_js_method_def_raf(mline) {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "js_raf_loop", FixConfidence::ReviewPatch, in_loop, "",
                "Remove requestAnimationFrame polling; drive updates from user/worker/Atomics.waitAsync events (Zero-rAF standard).",
                "Verify continuous canvas/WebGPU animation vs. idle-sleep UI before removing rAF.",
                edits,
            );
        }
        if in_loop
            && (mline.contains("getBoundingClientRect")
                || mline.contains("getComputedStyle")
                || mline.contains("offsetWidth")
                || mline.contains("offsetHeight")
                || mline.contains("clientWidth")
                || mline.contains("clientHeight"))
            && loop_region_has_dom_write(&masked, loop_lines, idx)
        {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "js_forced_reflow_in_loop", FixConfidence::ReviewPatch, true, "",
                "Hoist layout/geometry read before loop or split read/write passes to avoid forced synchronous reflow.",
                "Ensure geometry does not depend on mutations inside earlier iterations of the same loop.",
                edits,
            );
        }
        if in_loop
            && (is_inner_html_write(mline)
                || ((mline.contains("createElement(") || mline.contains("createElementNS("))
                    && !loop_region_uses_document_fragment(&masked, loop_lines, idx)))
        {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "js_dom_alloc_in_loop", FixConfidence::ReviewPatch, true, "",
                "Batch DOM creation via DocumentFragment or reuse pooled nodes instead of allocating per iteration.",
                "Verify event listeners and node identity when pooling DOM elements.",
                edits,
            );
        }
        if in_loop
            && (mline.contains("createOscillator(")
                || mline.contains("createGain(")
                || mline.contains("createBiquadFilter(")
                || mline.contains("createBufferSource("))
        {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "js_audio_node_in_loop", FixConfidence::ReviewPatch, true, "",
                "Avoid per-iteration WebAudio node graph allocations; reuse voice pool or move synthesis to AudioWorklet WASM.",
                "AudioBufferSourceNode/OscillatorNode are one-shot; pooling applies to persistent gain/filter/worklet nodes.",
                edits,
            );
        }
        if in_loop
            && (mline.contains("createBuffer(")
                || mline.contains("createTexture(")
                || mline.contains("createBindGroup(")
                || mline.contains("createImageData(")
                || mline.contains("getImageData("))
        {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "js_canvas_gpu_alloc_in_loop", FixConfidence::ReviewPatch, true, "",
                "Hoist WebGPU/WebGL/Canvas buffer, texture, bindGroup, or ImageData allocations outside loops.",
                "Ensure buffer sizes and GPU command-encoder lifetimes remain valid across frames.",
                edits,
            );
        }
        byte_off = next_start;
        idx += 1;
    }
}

pub fn scan_html_fix_plan_source(src: &str, file_label: &str, edits: &mut Vec<FixEdit>) {
    let sb = src.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    let mut in_head = false;
    while byte_off < sb.len() {
        let (line_end, next_start) = next_line_span(sb, byte_off);
        let line = &src[byte_off..line_end];
        let line_len = line_end - byte_off;
        let line_no = (idx as u64) + 1;
        if line.contains("<head") {
            in_head = true;
        }
        if in_head
            && line.contains("<script ")
            && line.contains("src=")
            && !line.contains("defer")
            && !line.contains("async")
            && !line.contains("type=\"module\"")
            && !line.contains("type='module'")
        {
            if let Some(gt) = line.find('>') {
                let pos = byte_off + gt;
                push_line_edit(
                    src, file_label, line_no, pos, pos + 1,
                    "html_blocking_script", FixConfidence::SafeAuto, false, " defer>",
                    "Add `defer` to parser-blocking external <script> in <head>.",
                    "Verify script does not rely on synchronous `document.write()` during HTML parsing.",
                    edits,
                );
            }
        }
        if line.contains("</head>") {
            in_head = false;
        }
        if line.contains("onclick=") || line.contains("onchange=") || line.contains("oninput=") {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "html_inline_event_handler", FixConfidence::ReviewPatch, false, "",
                "Replace inline HTML event handler with delegated `data-action` listener for strict CSP compliance.",
                "Requires moving handler dispatch into external JS module.",
                edits,
            );
        }
        byte_off = next_start;
        idx += 1;
    }
}

pub fn scan_css_fix_plan_source(src: &str, file_label: &str, edits: &mut Vec<FixEdit>) {
    let sb = src.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    while byte_off < sb.len() {
        let (line_end, next_start) = next_line_span(sb, byte_off);
        let line = &src[byte_off..line_end];
        let line_len = line_end - byte_off;
        let line_no = (idx as u64) + 1;
        let t = line.trim_start();
        if t.starts_with("@import ") {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "css_import_waterfall", FixConfidence::ReviewPatch, false, "",
                "Replace `@import` with bundled CSS or `<link rel=\"stylesheet\">` to eliminate render-blocking waterfall.",
                "Preserve stylesheet cascade order when flattening `@import`.",
                edits,
            );
        }
        if (t.starts_with("transition:") || t.starts_with("animation:"))
            && (t.contains("width")
                || t.contains("height")
                || t.contains("top")
                || t.contains("left")
                || t.contains("margin")
                || t.contains("padding"))
        {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "css_layout_anim_prop", FixConfidence::ReviewPatch, false, "",
                "Animating layout-triggering CSS properties forces main-thread layout; animate `transform` or `opacity` instead.",
                "Verify visual layout equivalence when switching to GPU-composited transforms.",
                edits,
            );
        }
        byte_off = next_start;
        idx += 1;
    }
}

fn is_shader_control_header(before_brace: &str) -> bool {
    let b = before_brace.as_bytes();
    const HEADERS: &[&[u8]] = &[b"if", b"else", b"for", b"while", b"loop", b"switch"];
    let mut i = 0usize;
    while i < b.len() {
        if !b[i].is_ascii_alphabetic() && b[i] != b'_' {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
            i += 1;
        }
        let word = &b[start..i];
        if HEADERS.contains(&word) {
            return true;
        }
    }
    false
}

pub fn scan_shader_fix_plan_source(src: &str, file_label: &str, edits: &mut Vec<FixEdit>) {
    let masked = mask_non_code_keep_newlines(src, false);
    let mb = masked.as_bytes();
    let mut byte_off = 0usize;
    let mut idx = 0usize;
    let mut ctrl_stack: Vec<bool> = Vec::new();
    let mut ctrl_depth = 0usize;
    while byte_off < mb.len() {
        let (line_end, next_start) = next_line_span(mb, byte_off);
        let mline = &masked[byte_off..line_end];
        let line_len = line_end - byte_off;
        let line_no = (idx as u64) + 1;
        let t = mline.trim_start();
        if t.starts_with("while (true)") || t.starts_with("while(true)") {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "shader_unbounded_loop", FixConfidence::ReviewPatch, true, "",
                "Unbounded shader loop risks GPU TDR watchdog reset; replace with fixed iteration cap.",
                "Ensure early break condition is preserved under capped loop bound.",
                edits,
            );
        }
        let mut line_in_ctrl = ctrl_depth > 0;
        let mut seg_start = 0usize;
        for (bi, &ch) in mline.as_bytes().iter().enumerate() {
            if ch == b'{' {
                let is_ctrl = is_shader_control_header(&mline[seg_start..bi]);
                ctrl_stack.push(is_ctrl);
                if is_ctrl {
                    ctrl_depth += 1;
                    line_in_ctrl = true;
                }
                seg_start = bi + 1;
            } else if ch == b'}' {
                if let Some(was_ctrl) = ctrl_stack.pop() {
                    if was_ctrl && ctrl_depth > 0 {
                        ctrl_depth -= 1;
                    }
                }
                seg_start = bi + 1;
            }
        }
        if line_in_ctrl && (t.contains("workgroupBarrier()") || t.contains("storageBarrier()")) {
            push_line_edit(
                src, file_label, line_no, byte_off, byte_off + line_len,
                "shader_barrier_uniformity", FixConfidence::ReviewPatch, false, "",
                "Verify GPU barrier executes in uniform control flow (WGSL uniformity requirement).",
                "Divergent barriers cause undefined behavior or WebGPU pipeline creation failure.",
                edits,
            );
        }
        byte_off = next_start;
        idx += 1;
    }
}

fn scan_one_file(target: &Path, path: &Path, loop_lines: &mut Vec<bool>, edits: &mut Vec<FixEdit>) -> Result<(), String> {
    let Some(lang) = detect_source_lang(path) else {
        return Ok(());
    };
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return Err(format!("read {} failed: {e}", path.display())),
    };
    let label = rel_label(target, path);
    match lang {
        SourceLang::Rust => scan_rust_fix_plan_source(&src, &label, loop_lines, edits),
        SourceLang::JsTs => scan_js_fix_plan_source(&src, &label, loop_lines, edits),
        SourceLang::Html => scan_html_fix_plan_source(&src, &label, edits),
        SourceLang::Css => scan_css_fix_plan_source(&src, &label, edits),
        SourceLang::Shader => scan_shader_fix_plan_source(&src, &label, edits),
        SourceLang::Python => scan_python_fix_plan_source(&src, &label, edits),
    }
    Ok(())
}

pub fn scan_rust_fix_plan_source(src: &str, file_label: &str, loop_lines: &mut Vec<bool>, edits: &mut Vec<FixEdit>) {
    let masked = mask_non_code_keep_newlines(src, false);
    mark_loop_lines(&masked, loop_lines);
    scan_derive_copy_enums(src, &masked, file_label, edits);
    scan_line_patterns(src, &masked, file_label, loop_lines, edits);
}

fn mask_python_non_code_keep_newlines(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = vec![b' '; bytes.len()];
    let mut i = 0usize;
    let n = bytes.len();
    let mut state: u8 = 0; // 0=code, 1=comment, 2=squote, 3=dquote, 4=triple_squote, 5=triple_dquote
    while i < n {
        let b = bytes[i];
        if state == 0 {
            if b == b'#' {
                state = 1;
                i += 1;
                continue;
            }
            if b == b'\'' {
                if i + 2 < n && bytes[i + 1] == b'\'' && bytes[i + 2] == b'\'' {
                    state = 4;
                    i += 3;
                } else {
                    state = 2;
                    i += 1;
                }
                continue;
            }
            if b == b'"' {
                if i + 2 < n && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
                    state = 5;
                    i += 3;
                } else {
                    state = 3;
                    i += 1;
                }
                continue;
            }
            out[i] = b;
            i += 1;
        } else if state == 1 {
            if b == b'\n' {
                out[i] = b'\n';
                state = 0;
            }
            i += 1;
        } else if state == 2 || state == 3 {
            let quote = if state == 2 { b'\'' } else { b'"' };
            if b == b'\n' {
                out[i] = b'\n';
                state = 0;
                i += 1;
            } else if b == b'\\' && i + 1 < n {
                if bytes[i + 1] == b'\n' {
                    out[i + 1] = b'\n';
                }
                i += 2;
            } else if b == quote {
                state = 0;
                i += 1;
            } else {
                i += 1;
            }
        } else {
            let quote = if state == 4 { b'\'' } else { b'"' };
            if b == b'\n' {
                out[i] = b'\n';
                i += 1;
            } else if b == b'\\' && i + 1 < n {
                if bytes[i + 1] == b'\n' {
                    out[i + 1] = b'\n';
                }
                i += 2;
            } else if b == quote && i + 2 < n && bytes[i + 1] == quote && bytes[i + 2] == quote {
                state = 0;
                i += 3;
            } else {
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

fn py_indent_cols(line: &str) -> usize {
    let mut cols = 0usize;
    for b in line.bytes() {
        match b {
            b' ' => cols += 1,
            b'\t' => cols += 4,
            _ => break,
        }
    }
    cols
}

fn is_py_word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn find_py_bare_call(line: &str, name: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let nb = name.as_bytes();
    let mut search = 0usize;
    while let Some(rel) = line.get(search..).and_then(|s| s.find(name)) {
        let pos = search + rel;
        let after = pos + nb.len();
        let prev_ok = if pos == 0 {
            true
        } else {
            let pb = bytes[pos - 1];
            !is_py_word_char(pb) && pb != b'.'
        };
        let next_ok = bytes.get(after).copied() == Some(b'(');
        if prev_ok && next_ok {
            return Some(pos);
        }
        search = pos + nb.len();
    }
    None
}

fn is_py_while_true_header(trimmed: &str) -> bool {
    if !trimmed.ends_with(':') {
        return false;
    }
    let inner = trimmed.get(.."while".len()).unwrap_or("");
    if inner != "while" {
        return false;
    }
    let rest = trimmed
        .get("while".len()..trimmed.len().saturating_sub(1))
        .unwrap_or("")
        .trim();
    rest == "True" || rest == "1"
}

fn is_py_for_or_while_header(trimmed: &str) -> bool {
    if !trimmed.ends_with(':') {
        return false;
    }
    let starts_for = trimmed.starts_with("for ") || trimmed.starts_with("async for ");
    let starts_while = trimmed.starts_with("while ");
    starts_for || starts_while
}

fn py_line_has_exit_stmt(trimmed: &str) -> bool {
    if trimmed == "break" || trimmed == "return" || trimmed.starts_with("return ") {
        return true;
    }
    if trimmed == "raise" || trimmed.starts_with("raise ") {
        return true;
    }
    if trimmed.contains("sys.exit(") || trimmed.contains("os._exit(") || trimmed.contains("os.execv") {
        return true;
    }
    false
}

fn is_py_daemon_fn_name(name: &str) -> bool {
    name.contains("serve") || name.contains("watch") || name.contains("daemon") || name.contains("run_forever")
}

#[derive(Clone, Copy)]
struct PyLoopFrame {
    indent: usize,
    is_unbounded_candidate: bool,
    has_exit: bool,
    line_num: u64,
    start_byte: usize,
    end_byte: usize,
}

fn finalize_py_loop_frame(
    frame: PyLoopFrame,
    src: &str,
    file_label: &str,
    edits: &mut Vec<FixEdit>,
) {
    if !frame.is_unbounded_candidate || frame.has_exit {
        return;
    }
    let orig = src.get(frame.start_byte..frame.end_byte).unwrap_or("");
    if orig.is_empty() {
        return;
    }
    let mut repl = String::with_capacity(orig.len() + 40);
    repl.push_str(orig);
    repl.push_str("  # rattle:add stop condition or pragma");
    edits.push(FixEdit {
        file: file_label.to_string(),
        line: frame.line_num,
        start_byte: frame.start_byte,
        end_byte: frame.end_byte,
        rule: "py_unbounded_loop",
        confidence: FixConfidence::ReviewPatch,
        in_loop: true,
        original: orig.to_string(),
        replacement: repl,
        reason: "Python while True/1 loop has no break, return, raise, or exit call".to_string(),
        risk: "Verify daemon/watcher loops intentionally run forever or add # rattle:allow-unbounded.",
    });
}

fn extract_py_def_name(trimmed: &str) -> Option<&str> {
    let rest = if let Some(r) = trimmed.strip_prefix("async def ") {
        r
    } else {
        trimmed.strip_prefix("def ")?
    };
    let end = rest.find('(')?;
    Some(rest.get(..end)?.trim())
}

#[allow(clippy::too_many_arguments)]
fn push_py_edit(
    edits: &mut Vec<FixEdit>,
    file_label: &str,
    line_num: u64,
    start_byte: usize,
    end_byte: usize,
    rule: &'static str,
    in_loop: bool,
    original: &str,
    replacement: &str,
    reason: &str,
    risk: &'static str,
) {
    edits.push(FixEdit {
        file: file_label.to_string(),
        line: line_num,
        start_byte,
        end_byte,
        rule,
        confidence: FixConfidence::ReviewPatch,
        in_loop,
        original: original.to_string(),
        replacement: replacement.to_string(),
        reason: reason.to_string(),
        risk,
    });
}

pub fn scan_python_fix_plan_source(src: &str, file_label: &str, edits: &mut Vec<FixEdit>) {
    let masked = mask_python_non_code_keep_newlines(src);
    let mut loop_stack: Vec<PyLoopFrame> = Vec::with_capacity(8);
    let mut def_stack: Vec<(usize, bool)> = Vec::with_capacity(8);
    let mut line_start = 0usize;
    let mut line_idx = 0usize;

    let src_bytes = src.as_bytes();
    while line_start <= src_bytes.len() {
        let line_end = match src.get(line_start..).and_then(|s| s.find('\n')) {
            Some(rel) => line_start + rel,
            None => src_bytes.len(),
        };
        if line_start == src_bytes.len() && line_idx > 0 {
            break;
        }
        let raw_line = src.get(line_start..line_end).unwrap_or("");
        let code_line = masked.get(line_start..line_end).unwrap_or("");
        let trimmed = code_line.trim();
        let line_num = (line_idx as u64) + 1;
        let has_allow_unbounded = raw_line.contains("rattle:allow-unbounded");

        if !trimmed.is_empty() {
            let indent = py_indent_cols(code_line);
            while let Some(top) = loop_stack.last().copied() {
                if indent <= top.indent {
                    loop_stack.pop();
                    finalize_py_loop_frame(top, src, file_label, edits);
                } else {
                    break;
                }
            }
            while let Some(&(d_indent, _)) = def_stack.last() {
                if indent <= d_indent {
                    def_stack.pop();
                } else {
                    break;
                }
            }

            let in_daemon_fn = def_stack.iter().any(|&(_, is_d)| is_d);
            let in_loop = !loop_stack.is_empty();

            if in_loop && py_line_has_exit_stmt(trimmed) {
                if let Some(top) = loop_stack.last_mut() {
                    top.has_exit = true;
                }
            }

            if in_loop {
                let blocking_pat = if code_line.contains("time.sleep(") {
                    Some(("time.sleep(", "time.sleep() blocks inside a Python loop"))
                } else if code_line.contains("subprocess.run(") {
                    Some(("subprocess.run(", "subprocess.run() blocks inside a Python loop"))
                } else if code_line.contains("urllib.request.urlopen(") {
                    Some(("urllib.request.urlopen(", "blocking network urlopen() inside a Python loop"))
                } else {
                    None
                };
                if let Some((pat, reason)) = blocking_pat {
                    if let Some(rel) = code_line.find(pat) {
                        let sb = line_start + rel;
                        let eb = sb + pat.len();
                        let orig = src.get(sb..eb).unwrap_or(pat);
                        push_py_edit(
                            edits,
                            file_label,
                            line_num,
                            sb,
                            eb,
                            "py_blocking_in_loop",
                            true,
                            orig,
                            orig,
                            reason,
                            "Verify deadline/backoff polling or move blocking work outside hot loops.",
                        );
                    }
                }
            }

            let dyn_call = if let Some(rel) = find_py_bare_call(code_line, "eval") {
                Some((rel, "eval", "dynamic eval() call risks arbitrary code execution"))
            } else {
                find_py_bare_call(code_line, "exec")
                    .map(|rel| (rel, "exec", "dynamic exec() call risks arbitrary code execution"))
            };
            if let Some((rel, name, reason)) = dyn_call {
                if !trimmed.starts_with("def ") && !trimmed.starts_with("async def ") {
                    let sb = line_start + rel;
                    let eb = sb + name.len();
                    let orig = src.get(sb..eb).unwrap_or(name);
                    push_py_edit(
                        edits,
                        file_label,
                        line_num,
                        sb,
                        eb,
                        "py_dynamic_eval",
                        in_loop,
                        orig,
                        orig,
                        reason,
                        "Replace with ast.literal_eval() or an explicit dispatch table.",
                    );
                }
            }

            if let Some(rel) = find_py_bare_call(code_line, "open") {
                let prefix = code_line.get(..rel).unwrap_or("").trim_start();
                let is_with = prefix.starts_with("with ") || code_line.contains(" with ");
                let is_def = trimmed.starts_with("def ") || trimmed.starts_with("async def ");
                if !is_with && !is_def {
                    let sb = line_start + rel;
                    let eb = sb + 4;
                    let orig = src.get(sb..eb).unwrap_or("open");
                    push_py_edit(
                        edits,
                        file_label,
                        line_num,
                        sb,
                        eb,
                        "py_open_without_with",
                        in_loop,
                        orig,
                        "with open",
                        "open() without a `with` context manager can leak file handles",
                        "Wrap in `with open(...) as f:` unless ownership intentionally escapes the function.",
                    );
                }
            }

            if trimmed == "except:" {
                if let Some(rel) = code_line.find("except:") {
                    let sb = line_start + rel;
                    let eb = sb + "except:".len();
                    push_py_edit(
                        edits,
                        file_label,
                        line_num,
                        sb,
                        eb,
                        "py_bare_except",
                        in_loop,
                        "except:",
                        "except Exception:",
                        "bare `except:` catches BaseException including KeyboardInterrupt and SystemExit",
                        "Narrow to a specific exception class or `except Exception:`.",
                    );
                }
            }

            let none_cmp = if let Some(rel) = code_line.find(" == None") {
                Some((rel, " == None", " is None"))
            } else {
                code_line
                    .find(" != None")
                    .map(|rel| (rel, " != None", " is not None"))
            };
            if let Some((rel, pat, repl)) = none_cmp {
                let after = rel + pat.len();
                let next_ok = code_line
                    .as_bytes()
                    .get(after)
                    .map(|b| !is_py_word_char(*b))
                    .unwrap_or(true);
                if next_ok {
                    let sb = line_start + rel;
                    let eb = sb + pat.len();
                    push_py_edit(
                        edits,
                        file_label,
                        line_num,
                        sb,
                        eb,
                        "py_eq_none",
                        in_loop,
                        pat,
                        repl,
                        "compare against None using `is` / `is not` instead of equality",
                        "Skip for NumPy/pandas objects whose __eq__ returns element-wise arrays.",
                    );
                }
            }

            if let Some(def_name) = extract_py_def_name(trimmed) {
                def_stack.push((indent, is_py_daemon_fn_name(def_name)));
            } else if is_py_for_or_while_header(trimmed) {
                let is_unbounded = is_py_while_true_header(trimmed) && !in_daemon_fn && !has_allow_unbounded;
                loop_stack.push(PyLoopFrame {
                    indent,
                    is_unbounded_candidate: is_unbounded,
                    has_exit: false,
                    line_num,
                    start_byte: line_start,
                    end_byte: line_end,
                });
            }
        }

        if line_end == src_bytes.len() {
            break;
        }
        line_start = line_end + 1;
        line_idx += 1;
    }

    while let Some(top) = loop_stack.pop() {
        finalize_py_loop_frame(top, src, file_label, edits);
    }
}

pub fn generate_fix_plan(target: &Path) -> Result<FixPlanReport, String> {
    let files = collect_source_files(target)?;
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

// =============================================================================
// Auto-Rewrite Applier (dry-run by default, staleness-checked, overlap-safe)
// =============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOptions {
    pub allow_rustc_gated: bool,
    pub write: bool,
    /// Optional Cargo.toml path or crate directory to run `cargo check --all-targets`
    /// after writing; if compilation fails, all modified files are automatically restored.
    pub verify_cargo_dir: Option<String>,
    /// Optional generic shell verification command (e.g. `npm test`, `tsc --noEmit`) for any language.
    pub verify_cmd: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    pub dry_run: bool,
    pub files_modified: u64,
    pub applied: u64,
    pub skipped_confidence: u64,
    pub skipped_empty_replacement: u64,
    pub skipped_overlap: u64,
    pub skipped_stale: u64,
    pub rolled_back: bool,
}

fn parse_confidence(s: &str) -> FixConfidence {
    match s {
        "safe_auto" => FixConfidence::SafeAuto,
        "rustc_gated" => FixConfidence::RustcGated,
        _ => FixConfidence::ReviewPatch,
    }
}

fn json_usize(v: &JsonVal, key: &str) -> usize {
    v.get(key)
        .and_then(|x| x.as_f64())
        .map(|n| if n < 0.0 { 0 } else { n.round() as usize })
        .unwrap_or(0)
}

fn parse_one_fix_edit(item: &JsonVal) -> FixEdit {
    let rule_s = item.get("rule").and_then(|v| v.as_str()).unwrap_or("");
    let rule_static: &'static str = match rule_s {
        "derive_copy_enum" => "derive_copy_enum",
        "cloned_to_copied" => "cloned_to_copied",
        "clone_mutate_push" => "clone_mutate_push",
        "pool_pop_clone_fallback" => "pool_pop_clone_fallback",
        "side_bucket_clone_push" => "side_bucket_clone_push",
        "loop_vec_new_hoist" => "loop_vec_new_hoist",
        "js_raf_loop" => "js_raf_loop",
        "js_forced_reflow_in_loop" => "js_forced_reflow_in_loop",
        "js_dom_alloc_in_loop" => "js_dom_alloc_in_loop",
        "js_audio_node_in_loop" => "js_audio_node_in_loop",
        "js_canvas_gpu_alloc_in_loop" => "js_canvas_gpu_alloc_in_loop",
        "html_blocking_script" => "html_blocking_script",
        "html_inline_event_handler" => "html_inline_event_handler",
        "css_import_waterfall" => "css_import_waterfall",
        "css_layout_anim_prop" => "css_layout_anim_prop",
        "shader_unbounded_loop" => "shader_unbounded_loop",
        "shader_barrier_uniformity" => "shader_barrier_uniformity",
        "py_unbounded_loop" => "py_unbounded_loop",
        "py_blocking_in_loop" => "py_blocking_in_loop",
        "py_dynamic_eval" => "py_dynamic_eval",
        "py_open_without_with" => "py_open_without_with",
        "py_bare_except" => "py_bare_except",
        "py_eq_none" => "py_eq_none",
        _ => "unknown",
    };
    let conf_s = item.get("confidence").and_then(|v| v.as_str()).unwrap_or("review_patch");
    FixEdit {
        file: item.get("file").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        line: json_usize(item, "line") as u64,
        start_byte: json_usize(item, "start_byte"),
        end_byte: json_usize(item, "end_byte"),
        rule: rule_static,
        confidence: parse_confidence(conf_s),
        in_loop: item.get("in_loop").and_then(|v| v.as_bool()).unwrap_or(false),
        original: item.get("original").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        replacement: item.get("replacement").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        reason: item.get("reason").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        risk: "",
    }
}

pub fn parse_fix_plan_json(raw: &str) -> Result<FixPlanReport, String> {
    let root = parse_json(raw)?;
    let target = root
        .get("target")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let files_scanned = json_usize(&root, "files_scanned") as u64;
    let skipped_overlaps = json_usize(&root, "skipped_overlaps") as u64;
    let mut edits = Vec::new();
    if let Some(JsonVal::Arr(items)) = root.get("edits") {
        for item in items {
            edits.push(parse_one_fix_edit(item));
        }
    }
    Ok(FixPlanReport {
        target,
        files_scanned,
        edits,
        skipped_overlaps,
    })
}

fn edit_allowed(edit: &FixEdit, opts: &ApplyOptions) -> bool {
    match edit.confidence {
        FixConfidence::SafeAuto => true,
        FixConfidence::RustcGated => opts.allow_rustc_gated,
        FixConfidence::ReviewPatch => false,
    }
}

/// Applies non-overlapping, staleness-checked edits in descending byte order
/// to an in-memory source string. Never shifts earlier byte offsets.
pub fn apply_edits_to_source(
    src: &str,
    edits: Vec<FixEdit>,
    opts: &ApplyOptions,
) -> (String, ApplyReport) {
    let mut report = ApplyReport {
        dry_run: !opts.write,
        files_modified: 0,
        applied: 0,
        skipped_confidence: 0,
        skipped_empty_replacement: 0,
        skipped_overlap: 0,
        skipped_stale: 0,
        rolled_back: false,
    };

    let mut eligible = Vec::with_capacity(edits.len());
    for e in edits {
        if !edit_allowed(&e, opts) {
            report.skipped_confidence += 1;
            continue;
        }
        if e.replacement.is_empty() {
            report.skipped_empty_replacement += 1;
            continue;
        }
        eligible.push(e);
    }

    let (mut kept, skipped_ov) = filter_non_overlapping_edits(eligible);
    report.skipped_overlap = skipped_ov;

    // Descending byte order guarantees earlier edits never shift later offsets.
    kept.sort_by(|a, b| b.start_byte.cmp(&a.start_byte));

    let mut out = src.to_string();
    for e in &kept {
        let valid = e.start_byte <= e.end_byte
            && e.end_byte <= out.len()
            && out.is_char_boundary(e.start_byte)
            && out.is_char_boundary(e.end_byte)
            && out.get(e.start_byte..e.end_byte) == Some(e.original.as_str());
        if !valid {
            report.skipped_stale += 1;
            continue;
        }
        out.replace_range(e.start_byte..e.end_byte, &e.replacement);
        report.applied += 1;
    }
    if report.applied > 0 {
        report.files_modified = 1;
    }
    (out, report)
}

fn write_file_atomic(target: &Path, contents: &str) -> Result<(), String> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let fname = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file.rs");
    let pid = std::process::id();
    let tmp = parent.join(format!(".{fname}.rattle_tmp_{pid}"));
    if let Err(e) = fs::write(&tmp, contents) {
        return Err(format!("write temp {} failed: {e}", tmp.display()));
    }
    if let Err(e) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("atomic rename to {} failed: {e}", target.display()));
    }
    Ok(())
}

fn apply_one_file_edits(
    base_dir: &Path,
    rel_file: &str,
    file_edits: Vec<FixEdit>,
    opts: &ApplyOptions,
    backups: &mut Vec<(PathBuf, String)>,
    agg: &mut ApplyReport,
) -> Result<(), String> {
    let full = if base_dir.is_file() {
        base_dir.to_path_buf()
    } else {
        base_dir.join(rel_file)
    };
    let src = match fs::read_to_string(&full) {
        Ok(s) => s,
        Err(e) => return Err(format!("read {} failed: {e}", full.display())),
    };
    let (updated, rep) = apply_edits_to_source(&src, file_edits, opts);
    agg.applied += rep.applied;
    agg.skipped_confidence += rep.skipped_confidence;
    agg.skipped_empty_replacement += rep.skipped_empty_replacement;
    agg.skipped_overlap += rep.skipped_overlap;
    agg.skipped_stale += rep.skipped_stale;
    if rep.applied > 0 {
        agg.files_modified += 1;
        if opts.write {
            backups.push((full.clone(), src));
            write_file_atomic(&full, &updated)?;
        }
    }
    Ok(())
}

fn run_cargo_check_verify(dir_or_manifest: &str) -> bool {
    let p = Path::new(dir_or_manifest);
    let mut cmd = std::process::Command::new("cargo");
    cmd.arg("check").arg("--all-targets");
    if p.is_file() {
        cmd.arg("--manifest-path").arg(p);
    } else {
        cmd.current_dir(p);
    }
    match cmd.output() {
        Ok(out) => out.status.success(),
        Err(_) => false,
    }
}

pub fn apply_fix_plan(plan: &FixPlanReport, opts: &ApplyOptions) -> Result<ApplyReport, String> {
    let base = Path::new(&plan.target);
    let mut by_file: BTreeMap<String, Vec<FixEdit>> = BTreeMap::new();
    for e in &plan.edits {
        group_edit_by_file(&mut by_file, e);
    }
    let mut agg = ApplyReport {
        dry_run: !opts.write,
        files_modified: 0,
        applied: 0,
        skipped_confidence: 0,
        skipped_empty_replacement: 0,
        skipped_overlap: plan.skipped_overlaps,
        skipped_stale: 0,
        rolled_back: false,
    };
    let mut backups: Vec<(PathBuf, String)> = Vec::new();
    for (rel, edits) in by_file {
        apply_one_file_edits(base, &rel, edits, opts, &mut backups, &mut agg)?;
    }
    if opts.write && !backups.is_empty() {
        let mut ok = true;
        if let Some(verify_dir) = opts.verify_cargo_dir.as_deref() {
            if !run_cargo_check_verify(verify_dir) {
                ok = false;
            }
        }
        if ok {
            if let Some(cmd_str) = opts.verify_cmd.as_deref() {
                let status = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(cmd_str)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if !status {
                    ok = false;
                }
            }
        }
        if !ok {
            for (path, orig) in &backups {
                let _ = write_file_atomic(path, orig);
            }
            agg.rolled_back = true;
        }
    }
    Ok(agg)
}

fn group_edit_by_file(map: &mut BTreeMap<String, Vec<FixEdit>>, e: &FixEdit) {
    if let Some(v) = map.get_mut(&e.file) {
        v.push(e.clone());
    } else {
        map.insert(e.file.clone(), vec![e.clone()]);
    }
}

impl ApplyReport {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"schema\":\"{}.apply\",\"dry_run\":{},\"files_modified\":{},\"applied\":{},\"skipped_confidence\":{},\"skipped_empty_replacement\":{},\"skipped_overlap\":{},\"skipped_stale\":{},\"rolled_back\":{}}}",
            FIX_PLAN_SCHEMA,
            self.dry_run,
            self.files_modified,
            self.applied,
            self.skipped_confidence,
            self.skipped_empty_replacement,
            self.skipped_overlap,
            self.skipped_stale,
            self.rolled_back,
        )
    }

    pub fn format_text(&self) -> String {
        format!(
            "apply-fix-plan mode={} files_modified={} applied={} skipped(conf={} empty={} overlap={} stale={}) rolled_back={}\n",
            if self.dry_run { "dry-run" } else { "write" },
            self.files_modified,
            self.applied,
            self.skipped_confidence,
            self.skipped_empty_replacement,
            self.skipped_overlap,
            self.skipped_stale,
            self.rolled_back,
        )
    }
}
