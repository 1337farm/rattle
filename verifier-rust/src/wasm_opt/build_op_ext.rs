// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Attribution & License: https://github.com/1337farm/licensing
//
// Clean-room, zero-dependency daily-driver BuildOp frontends for:
//   - Rust (.rs)
//   - Rattle (.rt)
//   - Python (.py)
//   - JS/TS/Node.js string/template/regex masking + Chrome-only API facts
//
// All frontends emit into the shared BuildOpReport and reuse the iterative
// Tarjan SCC call-graph analyzer from build_op.rs. Zero `.unwrap()`.

use std::fmt::Write as _;
use std::collections::{BTreeMap, BTreeSet};

use super::build_op::{analyze_call_graph, BuildOpDiagnostic, BuildOpReport, BuildOpSeverity};

// =============================================================================
// 1. State-Machine Lexer Masker (Comments, Strings, Template Raw Text, Regex)
// =============================================================================

/// Masks comments and string literals with spaces while preserving `\n` so
/// line numbers remain exact and string literals never trigger token checks.
/// For JS/TS, also masks raw template-literal segments (keeping `${ ... }`
/// expressions live) and simple regex literals.
fn is_hex_digit(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

/// If `b[start..]` starts a Rust raw string (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`),
/// returns `Some((body_start, hashes))` where `body_start` is just after the opening `"`.
fn match_rust_raw_string_prefix(b: &[u8], start: usize) -> Option<(usize, usize)> {
    let n = b.len();
    if start > 0 && (b[start - 1].is_ascii_alphanumeric() || b[start - 1] == b'_') {
        return None;
    }
    let mut k = start;
    if k < n && (b[k] == b'b' || b[k] == b'c') {
        k += 1;
    }
    if k >= n || b[k] != b'r' {
        return None;
    }
    k += 1;
    let mut hashes = 0usize;
    while k < n && b[k] == b'#' {
        hashes += 1;
        k += 1;
    }
    if k < n && b[k] == b'"' {
        Some((k + 1, hashes))
    } else {
        None
    }
}

/// If `b[start..]` is a valid Rust char literal (single escape, `\xHH`, `\u{...}`,
/// or 1..4-byte UTF-8 scalar), returns `Some(end_exclusive)` just after the closing `'`.
fn match_rust_char_lit(b: &[u8], start: usize) -> Option<usize> {
    let n = b.len();
    if start >= n || b[start] != b'\'' {
        return None;
    }
    let mut k = start + 1;
    if k >= n {
        return None;
    }
    if b[k] == b'\\' {
        k += 1;
        if k >= n {
            return None;
        }
        match b[k] {
            b'n' | b'r' | b't' | b'\\' | b'0' | b'\'' | b'"' => k += 1,
            b'x' => {
                if k + 2 < n && is_hex_digit(b[k + 1]) && is_hex_digit(b[k + 2]) {
                    k += 3;
                } else {
                    return None;
                }
            }
            b'u' => {
                if k + 1 >= n || b[k + 1] != b'{' {
                    return None;
                }
                k += 2;
                let mut hex_count = 0usize;
                while k < n && b[k] != b'}' {
                    if b[k] == b'_' {
                        k += 1;
                        continue;
                    }
                    if !is_hex_digit(b[k]) || hex_count >= 6 {
                        return None;
                    }
                    hex_count += 1;
                    k += 1;
                }
                if hex_count == 0 || k >= n || b[k] != b'}' {
                    return None;
                }
                k += 1;
            }
            _ => return None,
        }
    } else {
        let b0 = b[k];
        let width = if b0 < 0x80 {
            1
        } else if (b0 & 0xE0) == 0xC0 {
            2
        } else if (b0 & 0xF0) == 0xE0 {
            3
        } else if (b0 & 0xF8) == 0xF0 {
            4
        } else {
            return None;
        };
        if k + width >= n {
            return None;
        }
        k += width;
    }
    if k < n && b[k] == b'\'' {
        Some(k + 1)
    } else {
        None
    }
}

fn is_js_regex_prefix_keyword(word: &str) -> bool {
    matches!(
        word,
        "return"
            | "throw"
            | "typeof"
            | "void"
            | "delete"
            | "case"
            | "yield"
            | "await"
            | "in"
            | "instanceof"
            | "of"
            | "new"
            | "do"
            | "else"
    )
}

fn is_js_member_before(b: &[u8], word_start: usize) -> bool {
    let mut k = word_start;
    while k > 0 && b[k - 1].is_ascii_whitespace() {
        k -= 1;
    }
    k > 0 && b[k - 1] == b'.'
}

pub fn mask_non_code_keep_newlines(src: &str, is_js: bool) -> String {
    let b = src.as_bytes();
    let n = b.len();
    let mut out = vec![b' '; n];
    let mut i = 0usize;
    // Track `${ ... }` nesting inside template literals for JS/TS.
    let mut tpl_brace_stack: Vec<usize> = Vec::new();
    let mut last_non_ws: u8 = b';';
    let mut last_kw_allows_regex = false;

    while i < n {
        let ch = b[i];
        if ch == b'\n' {
            out[i] = b'\n';
            i += 1;
            continue;
        }
        // Line comment `//`
        if ch == b'/' && i + 1 < n && b[i + 1] == b'/' {
            i += 2;
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment `/* ... */` (nested in Rust)
        if ch == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < n && depth > 0 {
                if !is_js && i + 1 < n && b[i] == b'/' && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                    continue;
                }
                if i + 1 < n && b[i] == b'*' && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                    continue;
                }
                if b[i] == b'\n' {
                    out[i] = b'\n';
                }
                i += 1;
            }
            continue;
        }
        // Rust raw string literal (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`).
        if !is_js && (ch == b'r' || ch == b'b' || ch == b'c') {
            if let Some((body_start, hashes)) = match_rust_raw_string_prefix(b, i) {
                i = body_start;
                while i < n {
                    if b[i] == b'\n' {
                        out[i] = b'\n';
                        i += 1;
                        continue;
                    }
                    if b[i] == b'"' && i + 1 + hashes <= n {
                        let mut matched = true;
                        let mut h = 0usize;
                        while h < hashes {
                            if b[i + 1 + h] != b'#' {
                                matched = false;
                                break;
                            }
                            h += 1;
                        }
                        if matched {
                            i += 1 + hashes;
                            break;
                        }
                    }
                    i += 1;
                }
                last_non_ws = b'"';
                continue;
            }
        }
        // Single- or double-quoted string literal
        if ch == b'\'' || ch == b'"' {
            // Rust char literal (`'a'`, `'\n'`, `'\x41'`, `'\u{1F600}'`, `'é'`) vs lifetime (`'a`).
            if !is_js && ch == b'\'' {
                if let Some(end_excl) = match_rust_char_lit(b, i) {
                    i = end_excl;
                    last_non_ws = b'"';
                    continue;
                }
                out[i] = ch;
                last_non_ws = ch;
                i += 1;
                continue;
            }
            let quote = ch;
            i += 1;
            while i < n {
                if b[i] == b'\\' && i + 1 < n {
                    if b[i + 1] == b'\n' {
                        out[i + 1] = b'\n';
                    }
                    i += 2;
                    continue;
                }
                if b[i] == b'\n' {
                    out[i] = b'\n';
                }
                if b[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            last_non_ws = b'"';
            continue;
        }
        // JS/TS template literal `` `...${expr}...` ``
        if is_js && ch == b'`' {
            i += 1;
            while i < n {
                if b[i] == b'\\' && i + 1 < n {
                    if b[i + 1] == b'\n' {
                        out[i + 1] = b'\n';
                    }
                    i += 2;
                    continue;
                }
                if b[i] == b'\n' {
                    out[i] = b'\n';
                }
                if b[i] == b'`' {
                    i += 1;
                    last_non_ws = b'"';
                    break;
                }
                if b[i] == b'$' && i + 1 < n && b[i + 1] == b'{' {
                    out[i] = b' ';
                    out[i + 1] = b' ';
                    tpl_brace_stack.push(1);
                    last_non_ws = b'(';
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // Track braces inside active `${ ... }` template expression.
        if is_js && !tpl_brace_stack.is_empty() {
            if ch == b'{' {
                if let Some(top) = tpl_brace_stack.last_mut() {
                    *top += 1;
                }
            } else if ch == b'}' {
                if let Some(top) = tpl_brace_stack.last_mut() {
                    *top -= 1;
                    if *top == 0 {
                        tpl_brace_stack.pop();
                        // Resume scanning template literal raw segment until `` ` `` or next `${`.
                        i += 1;
                        while i < n {
                            if b[i] == b'\\' && i + 1 < n {
                                if b[i + 1] == b'\n' {
                                    out[i + 1] = b'\n';
                                }
                                i += 2;
                                continue;
                            }
                            if b[i] == b'\n' {
                                out[i] = b'\n';
                            }
                            if b[i] == b'`' {
                                i += 1;
                                last_non_ws = b'"';
                                break;
                            }
                            if b[i] == b'$' && i + 1 < n && b[i + 1] == b'{' {
                                tpl_brace_stack.push(1);
                                last_non_ws = b'(';
                                i += 2;
                                break;
                            }
                            i += 1;
                        }
                        continue;
                    }
                }
            }
        }
        // JS/TS regex literal heuristic: `/` after expression-starting punctuator or keyword.
        if is_js
            && ch == b'/'
            && (last_kw_allows_regex
                || matches!(
                    last_non_ws,
                    b'(' | b'[' | b'{' | b',' | b';' | b':' | b'=' | b'!' | b'&' | b'|' | b'?' | b'~'
                        | b'+' | b'-' | b'*' | b'%' | b'<' | b'>' | b'^'
                ))
        {
            i += 1;
            let mut in_class = false;
            while i < n && b[i] != b'\n' {
                if b[i] == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if b[i] == b'[' {
                    in_class = true;
                } else if b[i] == b']' {
                    in_class = false;
                } else if b[i] == b'/' && !in_class {
                    i += 1;
                    while i < n && b[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    break;
                }
                i += 1;
            }
            last_non_ws = b'"';
            continue;
        }
        if is_js && (ch.is_ascii_alphabetic() || ch == b'_' || ch == b'$') {
            let ws = i;
            while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$') {
                out[i] = b[i];
                i += 1;
            }
            let word = &src[ws..i];
            last_kw_allows_regex =
                is_js_regex_prefix_keyword(word) && !is_js_member_before(b, ws);
            last_non_ws = b[i - 1];
            continue;
        }
        out[i] = ch;
        if !ch.is_ascii_whitespace() {
            last_kw_allows_regex = false;
            last_non_ws = ch;
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn count_hot_rust_allocs(lbody: &str) -> u64 {
    let mut count = 0u64;
    let mut cold_paren_depth: i32 = 0;
    for line in lbody.lines() {
        let t = line.trim_start();
        if cold_paren_depth > 0 {
            for &ch in t.as_bytes() {
                match ch {
                    b'(' => cold_paren_depth += 1,
                    b')' => {
                        cold_paren_depth -= 1;
                        if cold_paren_depth <= 0 {
                            cold_paren_depth = 0;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        if t.starts_with("return Err(")
            || t.starts_with(".map_err(")
            || t.starts_with(".ok_or_else(")
            || t.contains("=> return Err(")
            || t.contains("=> Err(")
        {
            // Track multi-line cold error closures so nested `format!(...)` is ignored.
            let mut d = 0i32;
            let start = t
                .find(".map_err(")
                .or_else(|| t.find(".ok_or_else("))
                .or_else(|| t.find("Err("))
                .unwrap_or(0);
            for &ch in t[start..].as_bytes() {
                match ch {
                    b'(' => d += 1,
                    b')' => d -= 1,
                    _ => {}
                }
            }
            if d > 0 {
                cold_paren_depth = d;
            }
            continue;
        }
        // Only inspect the hot prefix before inline cold error-formatting closures.
        let (hot, tail_opt) = if let Some(pos) = t.find(".map_err(").or_else(|| t.find(".ok_or_else(")) {
            (&t[..pos], Some(&t[pos..]))
        } else {
            (t, None)
        };
        if let Some(tail) = tail_opt {
            let mut d = 0i32;
            for &ch in tail.as_bytes() {
                match ch {
                    b'(' => d += 1,
                    b')' => d -= 1,
                    _ => {}
                }
            }
            if d > 0 {
                cold_paren_depth = d;
            }
        }
        for pat in ["Vec::new", "String::from(", ".to_string(", ".clone(", "format!(", "Box::new"] {
            if hot.contains(pat) {
                count += 1;
            }
        }
    }
    count
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn is_call_site(src: &str, name: &str) -> bool {
    let sb = src.as_bytes();
    let nb = name.as_bytes();
    if nb.is_empty() || nb.len() > sb.len() {
        return false;
    }
    let mut i = 0usize;
    while i + nb.len() <= sb.len() {
        if &sb[i..i + nb.len()] == nb {
            let before_ok = if i == 0 {
                true
            } else if is_ident(sb[i - 1]) {
                false
            } else if sb[i - 1] == b'.' {
                // Only treat `self.<name>(` as a direct self-call; ignore `other.<name>(` / `super().<name>(`.
                i >= 5 && &sb[i - 5..i] == b"self." && (i == 5 || !is_ident(sb[i - 6]))
            } else if i >= 2 && sb[i - 2] == b':' && sb[i - 1] == b':' {
                // Only treat `Self::<name>(` as a self-call; ignore `TcpStream::connect(`.
                i >= 6 && &sb[i - 6..i] == b"Self::" && (i == 6 || !is_ident(sb[i - 7]))
            } else {
                true
            };
            let after = i + nb.len();
            if before_ok {
                let is_call = (after < sb.len() && sb[after] == b'(')
                    || (after + 1 < sb.len() && sb[after] == b':' && sb[after + 1] == b':');
                if is_call {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// Zero-alloc call-site check for Rust function bodies that skips nested `fn` item
/// definitions (e.g. vtable callbacks inside a constructor) and optionally requires
/// an explicit `self.` / `Self::` receiver (so an `impl` method delegating to a
/// same-named free function is not misclassified as direct self-recursion).
fn is_call_site_rust(src: &str, name: &str, require_self_prefix: bool) -> bool {
    let sb = src.as_bytes();
    let nb = name.as_bytes();
    if nb.is_empty() || nb.len() > sb.len() {
        return false;
    }
    let mut i = 0usize;
    while i < sb.len() {
        // Skip nested `fn <ident>(...) { ... }` item bodies.
        if i + 3 < sb.len()
            && &sb[i..i + 2] == b"fn"
            && (i == 0 || !is_ident(sb[i - 1]))
            && sb[i + 2].is_ascii_whitespace()
        {
            let mut k = i + 2;
            while k < sb.len() && sb[k] != b'{' && sb[k] != b';' {
                k += 1;
            }
            if k < sb.len() && sb[k] == b'{' {
                if let Some(close) = find_matching_brace(sb, k) {
                    i = close + 1;
                    continue;
                }
            }
        }
        if i + nb.len() <= sb.len() && &sb[i..i + nb.len()] == nb {
            let is_self_dot =
                i >= 5 && &sb[i - 5..i] == b"self." && (i == 5 || !is_ident(sb[i - 6]));
            let is_self_colon =
                i >= 6 && &sb[i - 6..i] == b"Self::" && (i == 6 || !is_ident(sb[i - 7]));
            let before_ok = if i == 0 {
                !require_self_prefix
            } else if is_ident(sb[i - 1]) {
                false
            } else if sb[i - 1] == b'.' {
                is_self_dot
            } else if i >= 2 && sb[i - 2] == b':' && sb[i - 1] == b':' {
                is_self_colon
            } else {
                !require_self_prefix
            };
            let after = i + nb.len();
            if before_ok {
                let is_call = (after < sb.len() && sb[after] == b'(')
                    || (after + 1 < sb.len() && sb[after] == b':' && sb[after + 1] == b':');
                if is_call {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn contains_bare_py_call(line: &str, name: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("def ") || trimmed.starts_with("async def ") {
        return false;
    }
    let sb = trimmed.as_bytes();
    let nb = name.as_bytes();
    if nb.is_empty() || nb.len() + 1 > sb.len() {
        return false;
    }
    let mut i = 0usize;
    while i + nb.len() < sb.len() {
        if &sb[i..i + nb.len()] == nb && sb[i + nb.len()] == b'(' {
            let before_ok = i == 0 || (!is_ident(sb[i - 1]) && sb[i - 1] != b'.');
            if before_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn contains_tok(src: &str, tok: &str) -> bool {
    let sb = src.as_bytes();
    let tb = tok.as_bytes();
    if tb.is_empty() || tb.len() > sb.len() {
        return false;
    }
    let mut i = 0usize;
    while i + tb.len() <= sb.len() {
        if &sb[i..i + tb.len()] == tb {
            let before_ok = i == 0 || !is_ident(sb[i - 1]);
            let after_pos = i + tb.len();
            let after_ok = after_pos >= sb.len() || !is_ident(sb[after_pos]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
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

// =============================================================================
// 2. Chrome-Only Non-Standard & Node.js API Detection (Spec Fact Hooks)
// =============================================================================

const CHROME_ONLY_APIS: &[(&str, &str)] = &[
    ("navigator.hid", "WebHID (Chromium-only hardware IPC API)"),
    ("navigator.usb", "WebUSB (Chromium-only hardware IPC API)"),
    ("navigator.serial", "WebSerial (Chromium-only hardware IPC API)"),
    ("navigator.bluetooth", "WebBluetooth (Chromium-only IPC API)"),
    ("navigator.nfc", "WebNFC (Chromium-only mobile IPC API)"),
    ("navigator.ml", "WebNN (Chromium experimental ML/GPU API)"),
    ("showOpenFilePicker", "File System Access picker (Chromium-only)"),
    ("showSaveFilePicker", "File System Access picker (Chromium-only)"),
    ("documentPictureInPicture", "Document PiP (Chromium-only window API)"),
    ("getScreenDetails", "Window Management (Chromium-only multi-screen API)"),
    ("PressureObserver", "Compute Pressure (Chromium-only telemetry API)"),
    ("LanguageModel", "Chrome Built-in AI Prompt API (Chromium-only)"),
    ("performance.memory", "V8 heap memory (Chromium non-standard)"),
];

const NODE_SYNC_IO_IN_LOOP: &[&str] = &[
    "readFileSync",
    "writeFileSync",
    "appendFileSync",
    "statSync",
    "readdirSync",
    "execSync",
    "spawnSync",
];

pub fn scan_js_extra_facts(masked: &str, label: &str, report: &mut BuildOpReport) {
    let mut chrome_hits: Vec<(&str, &str)> = Vec::new();
    for &(sym, desc) in CHROME_ONLY_APIS {
        if masked.contains(sym) {
            chrome_hits.push((sym, desc));
        }
    }
    if !chrome_hits.is_empty() {
        use std::fmt::Write;
        let mut measured = String::from("apis=");
        for (i, &(sym, desc)) in chrome_hits.iter().enumerate() {
            if i > 0 {
                measured.push_str("; ");
            }
            let _ = write!(measured, "{sym} ({desc})");
        }
        report.summary.chrome_only_apis += chrome_hits.len() as u64;
        report.push_diag(BuildOpDiagnostic {
            code: "CHROME_ONLY_API",
            severity: BuildOpSeverity::Info,
            target: label.to_owned(),
            measured,
            remediation: "Guard Chromium-only APIs with feature detection and document non-standard fallback behavior for cross-browser portability.".into(),
        });
    }
    for sym in NODE_SYNC_IO_IN_LOOP {
        if contains_tok(masked, sym) {
            report.summary.node_sync_io += 1;
            let mut measured = String::with_capacity(sym.len() + 8);
            let _ = write!(measured, "api={sym}");
            let mut remediation = String::with_capacity(sym.len() + 128);
            if *sym == "execSync" || *sym == "spawnSync" {
                let _ = write!(remediation, "Replace synchronous `{sym}` with async child_process (`spawn`/`execFile`) or worker-thread execution to avoid blocking the Node.js event loop.");
            } else {
                let _ = write!(remediation, "Replace synchronous `{sym}` with async fs/promises or worker-thread I/O to avoid blocking the Node.js event loop.");
            }
            report.push_diag(BuildOpDiagnostic {
                code: "NODE_SYNC_IO",
                severity: BuildOpSeverity::Warn,
                target: label.to_owned(),
                measured,
                remediation,
            });
        }
    }
    // Dynamic code execution (CSP violation, JIT deoptimization, security risk)
    let eval_hits = usize::from(has_direct_js_eval(masked))
        + usize::from(masked.contains("new Function("));
    if eval_hits > 0 {
        report.summary.js_dynamic_eval += eval_hits as u64;
        report.push_diag(BuildOpDiagnostic {
            code: "JS_DYNAMIC_EVAL",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("sites={eval_hits}"),
            remediation: "Avoid `eval()` and `new Function()`; use explicit dispatch, JSON.parse, or precompiled modules for CSP and JIT safety.".into(),
        });
    }
    // Parser-blocking document.write / document.writeln
    if masked.contains("document.write(") || masked.contains("document.writeln(") {
        report.summary.js_document_write += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "JS_DOCUMENT_WRITE",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: "api=document.write".into(),
            remediation: "Replace `document.write()`/`writeln()` with DOM node insertion (`appendChild`, `insertAdjacentHTML`) to avoid blocking the HTML parser.".into(),
        });
    }
    // Synchronous XMLHttpRequest (blocks main thread)
    if masked.contains("XMLHttpRequest") && contains_sync_xhr_open(masked) {
        report.summary.js_sync_xhr += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "JS_SYNC_XHR",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: "api=XMLHttpRequest.open(async=false)".into(),
            remediation: "Use asynchronous `fetch()` or async `XMLHttpRequest` (`async=true`) instead of synchronous main-thread XHR.".into(),
        });
    }
}


fn has_direct_js_eval(masked: &str) -> bool {
    let sb = masked.as_bytes();
    let nb = b"eval";
    let mut i = 0usize;
    while i + nb.len() <= sb.len() {
        if &sb[i..i + nb.len()] == nb {
            let before_ok = if i == 0 {
                true
            } else if is_ident(sb[i - 1]) || sb[i - 1] == b'.' {
                false
            } else {
                let prefix = masked[..i].trim_end();
                !(prefix.ends_with("async")
                    || prefix.ends_with("function")
                    || prefix.ends_with("get")
                    || prefix.ends_with("set"))
            };
            if before_ok {
                let mut k = i + nb.len();
                while k < sb.len() && sb[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < sb.len() && sb[k] == b'(' {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn contains_sync_xhr_open(masked: &str) -> bool {
    let mut pos = 0usize;
    while let Some(rel) = masked[pos..].find(".open(") {
        let start = pos + rel + ".open(".len();
        if let Some(end_rel) = masked[start..].find(')') {
            let args = &masked[start..start + end_rel];
            let mut commas = 0usize;
            for ch in args.bytes() {
                if ch == b',' {
                    commas += 1;
                }
            }
            if commas >= 2 {
                if let Some(last) = args.rsplit(',').next() {
                    if last.trim() == "false" {
                        return true;
                    }
                }
            }
            pos = start + end_rel + 1;
        } else {
            break;
        }
    }
    false
}

// =============================================================================
// 3. Rust (.rs) & Rattle (.rt) Clean-Room Static BuildOp Frontend
// =============================================================================

fn is_cfg_test_attr_body(body: &str) -> bool {
    let target = b"cfg(test)";
    let mut ti = 0usize;
    for b in body.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if ti >= target.len() || b != target[ti] {
            return false;
        }
        ti += 1;
    }
    ti == target.len()
}

/// Returns `true` iff `masked` (already stripped of comments and string literals)
/// contains a top-level inner `#![cfg(test)]` attribute before the first non-attribute item.
fn has_inner_cfg_test(masked: &str) -> bool {
    let mut rest = masked;
    loop {
        rest = rest.trim_start();
        if let Some(after_hash) = rest.strip_prefix('#') {
            let after_ws = after_hash.trim_start();
            if let Some(after_bang) = after_ws.strip_prefix('!') {
                let after_ws2 = after_bang.trim_start();
                if let Some(after_brack) = after_ws2.strip_prefix('[') {
                    let Some(end) = after_brack.find(']') else {
                        return false;
                    };
                    if is_cfg_test_attr_body(&after_brack[..end]) {
                        return true;
                    }
                    rest = &after_brack[end + 1..];
                    continue;
                }
            }
        }
        return false;
    }
}

fn analyze_brace_lang(
    src: &str,
    label: &str,
    is_rattle: bool,
    report: &mut BuildOpReport,
) {
    if is_rattle {
        report.summary.rattle_files += 1;
    } else {
        report.summary.rust_files += 1;
    }
    let masked = mask_non_code_keep_newlines(src, false);
    if !is_rattle && has_inner_cfg_test(&masked) {
        return;
    }
    let b = masked.as_bytes();
    let n = b.len();

    // Trim `#[cfg(test)] mod tests { ... }` region heuristically for unwrap/panic checks.
    let mut test_ranges: Vec<(usize, usize)> = Vec::new();
    let mut tp = 0usize;
    while let Some(rel) = masked[tp..].find("#[cfg(test)]") {
        let pos = tp + rel;
        if let Some(open_rel) = masked[pos..].find('{') {
            let open = pos + open_rel;
            if let Some(close) = find_matching_brace(b, open) {
                test_ranges.push((pos, close));
                tp = close + 1;
                continue;
            }
        }
        tp = pos + "#[cfg(test)]".len();
    }
    let is_test_file = !is_rattle
        && (label.ends_with("tests.rs")
            || label.ends_with("_test.rs")
            || label.contains("/tests/"));
    let in_test = |pos: usize| is_test_file || test_ranges.iter().any(|&(s, e)| pos >= s && pos <= e);

    // Collect `fn name(...) { ... }` definitions and bodies.
    let mut funcs: Vec<(String, usize, usize)> = Vec::new();
    let mut i = 0usize;
    while i + 3 < n {
        if &b[i..i + 2] == b"fn"
            && (i == 0 || !is_ident(b[i - 1]))
            && i + 2 < n
            && b[i + 2].is_ascii_whitespace()
        {
            let mut j = i + 2;
            while j < n && b[j].is_ascii_whitespace() {
                j += 1;
            }
            let name_start = j;
            while j < n && is_ident(b[j]) {
                j += 1;
            }
            let name = String::from_utf8_lossy(&b[name_start..j]).into_owned();
            if !name.is_empty() && !in_test(i) {
                // Find body `{` before any `;` (skip trait signatures).
                let mut k = j;
                while k < n && b[k] != b'{' && b[k] != b';' {
                    k += 1;
                }
                if k < n && b[k] == b'{' {
                    if let Some(close) = find_matching_brace(b, k) {
                        funcs.push((name, k + 1, close));
                        i = close + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    if is_rattle {
        report.summary.rattle_funcs += funcs.len() as u64;
    } else {
        report.summary.rust_funcs += funcs.len() as u64;
    }

    // Collect top-level `impl ... { ... }` brace ranges so `impl` methods delegating
    // to same-named free functions are not misclassified as direct self-recursion.
    let mut impl_ranges: Vec<(usize, usize)> = Vec::new();
    if !is_rattle {
        let mut ip = 0usize;
        while ip + 4 < n {
            if &b[ip..ip + 4] == b"impl"
                && (ip == 0 || !is_ident(b[ip - 1]))
                && (b[ip + 4].is_ascii_whitespace() || b[ip + 4] == b'<')
            {
                let mut k = ip + 4;
                while k < n && b[k] != b'{' && b[k] != b';' {
                    k += 1;
                }
                if k < n && b[k] == b'{' {
                    if let Some(close) = find_matching_brace(b, k) {
                        impl_ranges.push((k, close));
                        ip = close + 1;
                        continue;
                    }
                }
            }
            ip += 1;
        }
    }
    let fn_in_impl: Vec<bool> = funcs
        .iter()
        .map(|(_, s, e)| !is_rattle && impl_ranges.iter().any(|&(rs, re)| *s > rs && *e <= re))
        .collect();

    // Build call graph across discovered functions.
    let mut name_to_idx: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, (name, _, _)) in funcs.iter().enumerate() {
        name_to_idx.entry(name.as_str()).or_insert(idx);
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); funcs.len()];
    for (idx, (_, start, end)) in funcs.iter().enumerate() {
        let body = &masked[*start..*end];
        let mut callees = BTreeSet::new();
        for (callee_name, &callee_idx) in &name_to_idx {
            let hit = if is_rattle {
                is_call_site(body, callee_name)
            } else {
                is_call_site_rust(body, callee_name, fn_in_impl[idx] && idx == callee_idx)
            };
            if hit {
                callees.insert(callee_idx);
            }
        }
        adj[idx] = callees.into_iter().collect();
    }

    let cg = analyze_call_graph(&adj);
    for &idx in &cg.direct_recursive {
        if is_rattle {
            report.summary.rattle_direct_recursion += 1;
        } else {
            report.summary.rust_direct_recursion += 1;
        }
        report.push_diag(BuildOpDiagnostic {
            code: if is_rattle { "RATTLE_DIRECT_RECURSION" } else { "RUST_DIRECT_RECURSION" },
            severity: BuildOpSeverity::Warn,
            target: { let mut t = String::with_capacity(label.len() + funcs[idx].0.len() + 2); let _ = write!(t, "{label}::{}", funcs[idx].0); t },
            measured: "direct_self_recursion=true".into(),
            remediation: "Convert self-recursion to an explicit bounded loop with a monotone termination measure or fixed-capacity stack.".into(),
        });
    }
    for scc in &cg.mutual_sccs {
        if is_rattle {
            report.summary.rattle_mutual_recursion_sccs += 1;
        } else {
            report.summary.rust_mutual_recursion_sccs += 1;
        }
        let members: Vec<&str> = scc.iter().map(|&idx| funcs[idx].0.as_str()).collect();
        report.push_diag(BuildOpDiagnostic {
            code: if is_rattle { "RATTLE_MUTUAL_RECURSION" } else { "RUST_MUTUAL_RECURSION" },
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: { let mut m = String::with_capacity(32); let _ = write!(m, "scc_size={} members=[{}]", scc.len(), members.join(", ")); m },
            remediation: "Break mutual recursion into a tagged state-machine loop with an explicit step budget.".into(),
        });
    }

    // Per-function / file structural checks (unsafe, unwrap/expect/panic, loop checks, contracts).
    let mut unsafe_count = 0u64;
    let mut undocumented_unsafe_count = 0u64;
    let mut panic_count = 0u64;
    let mut unbounded_loops = 0u64;
    let mut alloc_in_loops = 0u64;
    let mut await_in_loops = 0u64;
    let mut rattle_contracts = 0u64;

    // Collect `impl ... Index<...> for ... { ... }` ranges (std::ops::Index contract requires returning `&T`).
    let mut index_impl_ranges: Vec<(usize, usize)> = Vec::new();
    if !is_rattle {
        let mut ip = 0usize;
        while ip + 4 < n {
            if &b[ip..ip + 4] == b"impl"
                && (ip == 0 || !is_ident(b[ip - 1]))
                && (b[ip + 4].is_ascii_whitespace() || b[ip + 4] == b'<')
            {
                let mut k = ip + 4;
                while k < n && b[k] != b'{' && b[k] != b';' {
                    k += 1;
                }
                if k < n && b[k] == b'{' {
                    let hdr = &masked[ip..k];
                    if contains_tok(hdr, "Index") && contains_tok(hdr, "for") {
                        if let Some(close) = find_matching_brace(b, k) {
                            index_impl_ranges.push((k, close));
                        }
                    }
                    ip = k + 1;
                    continue;
                }
            }
            ip += 1;
        }
    }

    let mut alloc_scan_end = 0usize;
    let mut p = 0usize;
    while p < n {
        if !in_test(p) {
            if b[p] == b'u' && p + 6 <= n && &b[p..p + 6] == b"unsafe"
                && (p == 0 || !is_ident(b[p - 1]))
                && (p + 6 == n || !is_ident(b[p + 6]))
            {
                unsafe_count += 1;
                if !has_safety_invariant_comment(src, p) {
                    undocumented_unsafe_count += 1;
                }
                p += 6;
                continue;
            }
            if is_rattle && ((b[p] == b'r' && p + 8 <= n && &b[p..p + 8] == b"requires")
                || (b[p] == b'e' && p + 7 <= n && &b[p..p + 7] == b"ensures"))
                && (p == 0 || !is_ident(b[p - 1]))
            {
                rattle_contracts += 1;
            }
            if !is_rattle
                && !index_impl_ranges.iter().any(|&(rs, re)| p > rs && p < re)
                && ((b[p] == b'.' && p + 8 <= n && &b[p..p + 8] == b".unwrap(")
                    || (b[p] == b'.' && p + 8 <= n && &b[p..p + 8] == b".expect(")
                    || (b[p] == b'p' && p + 7 <= n && &b[p..p + 7] == b"panic!("))
            {
                panic_count += 1;
            }
            // Check `loop { ... }` blocks for missing break/return and hot-loop patterns.
            if b[p] == b'l'
                && p + 4 <= n
                && &b[p..p + 4] == b"loop"
                && (p == 0 || !is_ident(b[p - 1]))
                && (p + 4 == n || !is_ident(b[p + 4]))
            {
                let mut k = p + 4;
                while k < n && b[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < n && b[k] == b'{' {
                    if let Some(close) = find_matching_brace(b, k) {
                        let lbody = &masked[k + 1..close];
                        let raw_lbody = src.get(k + 1..close).unwrap_or("");
                        let is_wfi_halt = raw_lbody.contains("asm!(\"wfi\")")
                            || raw_lbody.contains("asm!(\"wfe\")");
                        if !contains_tok(lbody, "break")
                            && !contains_tok(lbody, "return")
                            && !is_wfi_halt
                        {
                            unbounded_loops += 1;
                        }
                        if p >= alloc_scan_end {
                            alloc_in_loops += count_hot_rust_allocs(lbody);
                            // Event-driven `loop { ... select! ... }` daemons multiplex wakes
                            // rather than serializing independent batchable futures.
                            let is_select_daemon = lbody.contains("select!");
                            if lbody.contains(".await") && !is_select_daemon {
                                await_in_loops += 1;
                            }
                            alloc_scan_end = close;
                        }
                    }
                }
            }
            // Also scan `for` / `while` bodies for loop allocations and `.await`.
            let is_for_tok = b[p] == b'f'
                && p + 3 <= n
                && &b[p..p + 3] == b"for"
                && (p == 0 || !is_ident(b[p - 1]))
                && (p + 3 == n || !is_ident(b[p + 3]));
            let is_for = if is_for_tok {
                // Skip HRTB `for<'a>` and `impl ... for ... {` trait-impl headers.
                let mut ak = p + 3;
                while ak < n && b[ak].is_ascii_whitespace() {
                    ak += 1;
                }
                if ak < n && b[ak] == b'<' {
                    false
                } else {
                    let mut bs = p;
                    while bs > 0 && b[bs - 1] != b';' && b[bs - 1] != b'{' && b[bs - 1] != b'}' {
                        bs -= 1;
                    }
                    !contains_tok(&masked[bs..p], "impl")
                }
            } else {
                false
            };
            let is_while = b[p] == b'w'
                && p + 5 <= n
                && &b[p..p + 5] == b"while"
                && (p == 0 || !is_ident(b[p - 1]))
                && (p + 5 == n || !is_ident(b[p + 5]));
            if is_for || is_while {
                let mut k = p + if is_for { 3 } else { 5 };
                while k < n && b[k] != b'{' && b[k] != b';' {
                    k += 1;
                }
                if k < n && b[k] == b'{' {
                    if let Some(close) = find_matching_brace(b, k) {
                        if p >= alloc_scan_end {
                            let lbody = &masked[k + 1..close];
                            alloc_in_loops += count_hot_rust_allocs(lbody);
                            if lbody.contains(".await") {
                                await_in_loops += 1;
                            }
                            alloc_scan_end = close;
                        }
                    }
                }
            }
        }
        p += 1;
    }

    if is_rattle {
        report.summary.rattle_unsafe_blocks += unsafe_count;
        report.summary.rattle_unbounded_loops += unbounded_loops;
        report.summary.rattle_contracts += rattle_contracts;
    } else {
        report.summary.rust_unsafe_blocks += unsafe_count;
        report.summary.rust_panic_calls += panic_count;
        report.summary.rust_unbounded_loops += unbounded_loops;
        report.summary.rust_alloc_in_loops += alloc_in_loops;
        report.summary.rust_await_in_loops += await_in_loops;
    }

    if undocumented_unsafe_count > 0 {
        report.push_diag(BuildOpDiagnostic {
            code: if is_rattle { "RATTLE_UNSAFE" } else { "RUST_UNSAFE" },
            severity: BuildOpSeverity::Info,
            target: label.to_owned(),
            measured: format!("undocumented_unsafe={undocumented_unsafe_count}/{unsafe_count}"),
            remediation: if is_rattle {
                "Verify every `unsafe` block discharges its Rattle/AnTT proof obligations and document `// SAFETY:`."
            } else {
                "Isolate `unsafe` behind audited minimal FFI wrappers with explicit `// SAFETY:` or `/// # Safety` invariants."
            }.into(),
        });
    }
    if panic_count > 0 {
        report.push_diag(BuildOpDiagnostic {
            code: "RUST_PANIC_SITE",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("panic_sites={panic_count}"),
            remediation: "Replace `.unwrap()`/`.expect()`/`panic!()` in non-test code with typed `Result` propagation (`?`) or saturating bounds.".into(),
        });
    }
    if unbounded_loops > 0 {
        report.push_diag(BuildOpDiagnostic {
            code: if is_rattle { "RATTLE_UNBOUNDED_LOOP" } else { "RUST_UNBOUNDED_LOOP" },
            severity: BuildOpSeverity::Error,
            target: label.to_owned(),
            measured: format!("unbounded_loops={unbounded_loops}"),
            remediation: "Add a reachable `break`/`return` guarded by a monotone bound or replace the spin loop with event-driven signaling.".into(),
        });
    }
    if alloc_in_loops > 0 && !is_rattle {
        report.push_diag(BuildOpDiagnostic {
            code: "RUST_ALLOC_IN_LOOP",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("alloc_sites={alloc_in_loops}"),
            remediation: "Hoist reusable buffers outside the loop and call `.clear()` or borrow slices instead of cloning/allocating per iteration.".into(),
        });
    }
    if await_in_loops > 0 && !is_rattle {
        report.push_diag(BuildOpDiagnostic {
            code: "RUST_AWAIT_IN_LOOP",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("await_sites={await_in_loops}"),
            remediation: "Batch independent futures outside the loop rather than serializing `.await` calls per iteration.".into(),
        });
    }
}

pub fn analyze_rust_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    analyze_brace_lang(src, label, false, report);
}

pub fn analyze_rattle_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    analyze_brace_lang(src, label, true, report);
}

// =============================================================================
// 4. Python (.py) Clean-Room Indentation-Aware BuildOp Frontend
// =============================================================================


pub fn analyze_python_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    report.summary.python_files += 1;
    let mut funcs: Vec<(&str, usize, usize, usize)> = Vec::new(); // (name, indent, start_line, end_line)
    let lines: Vec<&str> = src.lines().collect();

    let mut i = 0usize;
    while i < lines.len() {
        let raw = lines[i];
        let trimmed = raw.trim_start();
        let indent = raw.len().saturating_sub(trimmed.len());
        let def_rest = if let Some(r) = trimmed.strip_prefix("async def ") {
            Some(r)
        } else {
            trimmed.strip_prefix("def ")
        };
        if let Some(rest) = def_rest {
            let name_end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let name = &rest[..name_end];
            if !name.is_empty() {
                let mut end = i + 1;
                while end < lines.len() {
                    let lt = lines[end].trim();
                    if !lt.is_empty() && !lt.starts_with('#') {
                        let li = lines[end].len().saturating_sub(lines[end].trim_start().len());
                        if li <= indent {
                            break;
                        }
                    }
                    end += 1;
                }
                funcs.push((name, indent, i + 1, end));
            }
        }
        i += 1;
    }

    report.summary.python_funcs += funcs.len() as u64;

    let mut name_to_idx: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, (name, _, _, _)) in funcs.iter().enumerate() {
        name_to_idx.entry(*name).or_insert(idx);
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); funcs.len()];
    let mut body = String::new();
    let mut callees: BTreeSet<usize> = BTreeSet::new();
    for (idx, (_, _, s, e)) in funcs.iter().enumerate() {
        body.clear();
        for &l in &lines[*s..*e] {
            if !l.trim_start().starts_with('#') {
                body.push_str(l);
                body.push('\n');
            }
        }
        callees.clear();
        for (cname, &cidx) in &name_to_idx {
            if is_call_site(&body, cname) {
                callees.insert(cidx);
            }
        }
        adj[idx].extend(callees.iter().copied());
    }

    let cg = analyze_call_graph(&adj);
    for &idx in &cg.direct_recursive {
        report.summary.python_direct_recursion += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "PY_DIRECT_RECURSION",
            severity: BuildOpSeverity::Warn,
            target: { let mut t = String::with_capacity(label.len() + funcs[idx].0.len() + 2); let _ = write!(t, "{label}::{}", funcs[idx].0); t },
            measured: "direct_self_recursion=true".into(),
            remediation: "Convert recursion to an explicit iterative loop/stack to avoid Python's recursion limit and per-frame overhead.".into(),
        });
    }
    for scc in &cg.mutual_sccs {
        report.summary.python_mutual_recursion_sccs += 1;
        let members: Vec<&str> = scc.iter().map(|&idx| funcs[idx].0).collect();
        report.push_diag(BuildOpDiagnostic {
            code: "PY_MUTUAL_RECURSION",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: { let mut m = String::with_capacity(32); let _ = write!(m, "scc_size={} members=[{}]", scc.len(), members.join(", ")); m },
            remediation: "Replace mutually recursive Python functions with an explicit worklist loop.".into(),
        });
    }

    let mut unbounded = 0u64;
    let mut dyn_eval = 0u64;
    let mut block_in_loop = 0u64;
    let mut seen_block_lines = std::collections::HashSet::<usize>::new();

    for li in 0..lines.len() {
        let trimmed = lines[li].trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        let indent = lines[li].len().saturating_sub(trimmed.len());
        if contains_bare_py_call(trimmed, "eval") || contains_bare_py_call(trimmed, "exec") {
            dyn_eval += 1;
        }
        if trimmed.starts_with("while True:") || trimmed.starts_with("for ") || trimmed.starts_with("while ") {
            let is_while_true = trimmed.starts_with("while True:") || trimmed.starts_with("while 1:") || trimmed.starts_with("while (True):");
            let allow_unbounded = lines[li].contains("rattle:allow-unbounded");
            let mut end = li + 1;
            let mut has_exit = false;
            while end < lines.len() {
                let lt = lines[end].trim();
                if !lt.is_empty() && !lt.starts_with('#') {
                    let li2 = lines[end].len().saturating_sub(lines[end].trim_start().len());
                    if li2 <= indent {
                        break;
                    }
                    if contains_tok(lt, "break") || contains_tok(lt, "return") || contains_tok(lt, "raise") {
                        has_exit = true;
                    }
                    let is_blocking_sleep = lt.contains("time.sleep(") && !(is_while_true && allow_unbounded);
                    if (lt.contains("subprocess.run(") || is_blocking_sleep || contains_bare_py_call(lt, "open"))
                        && seen_block_lines.insert(end)
                    {
                        block_in_loop += 1;
                    }
                }
                end += 1;
            }
            if is_while_true
                && !has_exit
                && !allow_unbounded
            {
                unbounded += 1;
            }
        }
    }

    report.summary.python_unbounded_loops += unbounded;
    report.summary.python_dynamic_eval += dyn_eval;
    if unbounded > 0 {
        report.push_diag(BuildOpDiagnostic {
            code: "PY_UNBOUNDED_LOOP",
            severity: BuildOpSeverity::Error,
            target: label.to_owned(),
            measured: format!("unbounded_while_true={unbounded}"),
            remediation: "Add a reachable `break`, `return`, or bounded iteration count to `while True:`.".into(),
        });
    }
    if dyn_eval > 0 {
        report.push_diag(BuildOpDiagnostic {
            code: "PY_DYNAMIC_EVAL",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("eval_exec_sites={dyn_eval}"),
            remediation: "Remove dynamic `eval()`/`exec()` in favor of explicit dispatch or `ast.literal_eval()`.".into(),
        });
    }
    if block_in_loop > 0 {
        report.push_diag(BuildOpDiagnostic {
            code: "PY_BLOCKING_IN_LOOP",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("blocking_sites={block_in_loop}"),
            remediation: "Hoist repeated file/subprocess/sleep operations outside hot loops or batch work.".into(),
        });
    }
}


// =============================================================================
// 5. Web HTML (.html/.htm) & CSS (.css) Static BuildOp Frontends
// =============================================================================

fn strip_css_comments_keep_newlines(src: &str) -> String {
    let b = src.as_bytes();
    let n = b.len();
    let mut out = vec![b' '; n];
    let mut i = 0usize;
    while i < n {
        if b[i] == b'\n' {
            out[i] = b'\n';
            i += 1;
            continue;
        }
        if b[i] == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(b[i] == b'*' && b[i + 1] == b'/') {
                if b[i] == b'\n' {
                    out[i] = b'\n';
                }
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
        out[i] = b[i];
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const CSS_LAYOUT_PROPS: &[&str] = &[
    "width", "height", "top", "left", "right", "bottom", "margin", "padding",
];

pub fn analyze_css_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    report.summary.css_files += 1;
    let stripped = strip_css_comments_keep_newlines(src);
    let lower = stripped.to_ascii_lowercase();

    // 1. @import waterfall
    if lower.contains("@import") {
        report.summary.css_perf_issues += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "CSS_IMPORT_WATERFALL",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: "rule=@import".into(),
            remediation: "Replace CSS `@import` with parallel `<link rel=\"stylesheet\">` tags or bundled CSS to eliminate render-blocking waterfalls.".into(),
        });
    }

    // 2. transition: all / transition-property: all
    let has_transition_all = lower.split(['{', '}', ';']).any(|decl| {
        let t = decl.trim();
        (t.starts_with("transition:") || t.starts_with("transition-property:"))
            && t.split([':', ' ', '\t']).any(|tok| tok == "all")
    });
    if has_transition_all {
        report.summary.css_perf_issues += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "CSS_TRANSITION_ALL",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: "property=transition:all".into(),
            remediation: "List explicit compositor-friendly properties (`transform`, `opacity`) instead of `transition: all`.".into(),
        });
    }

    // 3. Layout-triggering properties animated inside @keyframes blocks
    let mut brace_depth = 0usize;
    let mut kf_depth: Option<usize> = None;
    let mut layout_hits: BTreeSet<&'static str> = BTreeSet::new();
    let mut cur = String::new();
    for ch in lower.chars() {
        match ch {
            '{' => {
                let hdr = cur.trim();
                if kf_depth.is_none()
                    && (hdr.starts_with("@keyframes") || hdr.starts_with("@-webkit-keyframes"))
                {
                    kf_depth = Some(brace_depth + 1);
                }
                brace_depth += 1;
                cur.clear();
            }
            '}' => {
                if kf_depth.is_some() {
                    if let Some((prop, _val)) = cur.split_once(':') {
                        let p = prop.trim();
                        for &lp in CSS_LAYOUT_PROPS {
                            if p == lp {
                                layout_hits.insert(lp);
                            }
                        }
                    }
                }
                cur.clear();
                brace_depth = brace_depth.saturating_sub(1);
                if let Some(kd) = kf_depth {
                    if brace_depth < kd {
                        kf_depth = None;
                    }
                }
            }
            ';' => {
                if kf_depth.is_some() {
                    if let Some((prop, _val)) = cur.split_once(':') {
                        let p = prop.trim();
                        for &lp in CSS_LAYOUT_PROPS {
                            if p == lp {
                                layout_hits.insert(lp);
                            }
                        }
                    }
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !layout_hits.is_empty() {
        report.summary.css_perf_issues += 1;
        let props: Vec<&str> = layout_hits.into_iter().collect();
        report.push_diag(BuildOpDiagnostic {
            code: "CSS_LAYOUT_ANIMATION",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("props={}", props.join(",")),
            remediation: "Animate compositor-only `transform`/`opacity` inside `@keyframes` instead of layout-triggering box properties.".into(),
        });
    }
}

const HTML_INLINE_EVENTS: &[&str] = &[
    "onclick=", "onload=", "onerror=", "onchange=", "onsubmit=",
    "oninput=", "onkeydown=", "onkeyup=", "onmouseover=",
];

pub fn analyze_html_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    report.summary.html_files += 1;
    let lower = src.to_ascii_lowercase();

    // Check <head> for render-blocking <script src=...> without defer/async/type=module
    if let (Some(hs), Some(he_rel)) = (lower.find("<head"), lower.find("</head>")) {
        if let Some(gt_rel) = lower[hs..].find('>') {
            let head_start = hs + gt_rel + 1;
            if head_start <= he_rel {
                let head = &lower[head_start..he_rel];
                let mut pos = 0usize;
                while let Some(rel) = head[pos..].find("<script") {
                    let s = pos + rel;
                    let Some(gt) = head[s..].find('>') else {
                        break;
                    };
                    let tag = &head[s..s + gt + 1];
                    let has_src = tag.contains("src=");
                    let non_blocking = tag.contains("defer")
                        || tag.contains("async")
                        || tag.contains("type=\"module\"")
                        || tag.contains("type='module'");
                    if has_src && !non_blocking {
                        report.summary.html_blocking_scripts += 1;
                        report.push_diag(BuildOpDiagnostic {
                            code: "HTML_BLOCKING_SCRIPT",
                            severity: BuildOpSeverity::Warn,
                            target: label.to_owned(),
                            measured: "tag=<script src=...> in <head>".into(),
                            remediation: "Add `defer`, `async`, or `type=\"module\"` to `<script src=...>` tags in `<head>` to avoid blocking initial HTML parsing.".into(),
                        });
                    }
                    pos = s + gt + 1;
                }
            }
        }
    }

    // Check inline event handler attributes (CSP / coupling)
    let mut inline_events = 0u64;
    let mut tpos = 0usize;
    while let Some(rel_lt) = lower[tpos..].find('<') {
        let s = tpos + rel_lt;
        if lower[s..].starts_with("<!--") {
            if let Some(end_c) = lower[s + 4..].find("-->") {
                tpos = s + 4 + end_c + 3;
                continue;
            }
            break;
        }
        let Some(gt) = lower[s..].find('>') else {
            break;
        };
        let tag = &lower[s..s + gt + 1];
        for &ev in HTML_INLINE_EVENTS {
            if let Some(idx) = tag.find(ev) {
                let prev_ok = idx == 0 || tag.as_bytes()[idx - 1].is_ascii_whitespace();
                if prev_ok {
                    inline_events += 1;
                }
            }
        }
        tpos = s + gt + 1;
    }
    if inline_events > 0 {
        report.summary.html_inline_handlers += inline_events;
        report.push_diag(BuildOpDiagnostic {
            code: "HTML_INLINE_EVENT_HANDLER",
            severity: BuildOpSeverity::Warn,
            target: label.to_owned(),
            measured: format!("handlers={inline_events}"),
            remediation: "Bind DOM events via `addEventListener()` in JS modules instead of inline `on*=` attributes for strict CSP compatibility.".into(),
        });
    }

    // Forward inline <style> blocks to CSS analyzer
    let mut sub_label = String::with_capacity(label.len() + 16);
    let mut spos = 0usize;
    let mut sidx = 0usize;
    while let Some(rel_open) = lower[spos..].find("<style") {
        let open_start = spos + rel_open;
        let Some(rel_gt) = lower[open_start..].find('>') else {
            break;
        };
        let body_start = open_start + rel_gt + 1;
        let Some(rel_close) = lower[body_start..].find("</style>") else {
            break;
        };
        let body_end = body_start + rel_close;
        sub_label.clear();
        let _ = write!(sub_label, "{label}#style[{sidx}]");
        analyze_css_build_op(&src[body_start..body_end], &sub_label, report);
        sidx += 1;
        spos = body_end + "</style>".len();
    }

    // Forward inline <script> blocks (skipping external src= and JSON data blocks)
    let mut pos = 0usize;
    let mut idx = 0usize;
    while let Some(rel_open) = lower[pos..].find("<script") {
        let open_start = pos + rel_open;
        let Some(rel_gt) = lower[open_start..].find('>') else {
            break;
        };
        let open_tag = &lower[open_start..open_start + rel_gt + 1];
        let body_start = open_start + rel_gt + 1;
        let Some(rel_close) = lower[body_start..].find("</script>") else {
            break;
        };
        let body_end = body_start + rel_close;
        let is_data = open_tag.contains("application/json")
            || open_tag.contains("application/ld+json");
        if !open_tag.contains("src=") && !is_data {
            sub_label.clear();
            let _ = write!(sub_label, "{label}#script[{idx}]");
            super::build_op::analyze_js_build_op(
                &src[body_start..body_end],
                &sub_label,
                report,
            );
        }
        idx += 1;
        pos = body_end + "</script>".len();
    }
}

/// Returns `true` when `reason` contains a substantive safety rationale rather than
/// whitespace or a placeholder marker (`todo`, `tbd`, `fixme`, `xxx`, `n/a`, `none`).
fn is_substantive_safety_reason(reason: &str) -> bool {
    let trimmed = reason.trim();
    let tb = trimmed.as_bytes();
    if tb.is_empty() {
        return false;
    }
    for ph in [b"todo".as_slice(), b"tbd", b"fixme", b"xxx", b"n/a", b"none"] {
        if tb.len() >= ph.len()
            && tb[..ph.len()].eq_ignore_ascii_case(ph)
            && matches!(tb.get(ph.len()), None | Some(b' ') | Some(b':') | Some(b'.'))
        {
            return false;
        }
    }
    trimmed.bytes().filter(|c| c.is_ascii_alphanumeric()).count() >= 8
}

/// Returns `true` if `tail` (text after `unsafe` on the same line) contains a real
/// `// SAFETY: <reason>` line comment that does not appear inside a string literal.
fn has_trailing_safety_comment(tail: &str) -> bool {
    let b = tail.as_bytes();
    let mut in_str = false;
    let mut esc = false;
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            if let Some(comment) = tail.get(i + 2..) {
                if let Some(reason) = comment.trim_start().strip_prefix("SAFETY:") {
                    return is_substantive_safety_reason(reason);
                }
            }
            return false;
        }
        i += 1;
    }
    false
}

/// Returns `true` when an `unsafe` site at `byte_pos` has a valid, substantive
/// `// SAFETY: <reason>` or `/// # Safety` (with non-empty doc body) invariant
/// comment on the same line (outside strings) or within the preceding 5 contiguous
/// comment/attribute/`unsafe impl` lines. Stops at unrelated code statements or
/// closed-block boundaries.
fn has_safety_invariant_comment(src: &str, byte_pos: usize) -> bool {
    let bytes = src.as_bytes();
    let end = byte_pos.min(bytes.len());

    let mut line_start = end;
    while line_start > 0 && bytes[line_start - 1] != b'\n' {
        line_start -= 1;
    }
    let mut line_end = end;
    while line_end < bytes.len() && bytes[line_end] != b'\n' {
        line_end += 1;
    }

    if let Some(tail) = src.get(end..line_end) {
        if has_trailing_safety_comment(tail) {
            return true;
        }
    }

    let mut cur_end = line_start;
    let mut seen_doc_body = false;
    let mut doc_body_substantive = false;
    let mut checked = 0u8;
    while cur_end > 0 && checked < 5 {
        let content_end = cur_end - 1;
        let mut cur_start = content_end;
        while cur_start > 0 && bytes[cur_start - 1] != b'\n' {
            cur_start -= 1;
        }
        let line = src.get(cur_start..content_end).unwrap_or("").trim();
        cur_end = cur_start;
        checked += 1;

        if line.is_empty() || line.starts_with("#[") {
            continue;
        }
        if line.starts_with("unsafe impl ") {
            continue;
        }
        if let Some(doc) = line.strip_prefix("///").or_else(|| line.strip_prefix("//!")) {
            let dt = doc.trim();
            if let Some(after) = dt.strip_prefix("# Safety") {
                if is_substantive_safety_reason(after) || (seen_doc_body && doc_body_substantive) {
                    return true;
                }
                return false;
            }
            if !dt.is_empty() {
                seen_doc_body = true;
                if is_substantive_safety_reason(dt) {
                    doc_body_substantive = true;
                }
            }
            continue;
        }
        if let Some(comment) = line.strip_prefix("//") {
            if let Some(reason) = comment.trim_start().strip_prefix("SAFETY:") {
                if is_substantive_safety_reason(reason) {
                    return true;
                }
            }
            continue;
        }
        break;
    }
    false
}
