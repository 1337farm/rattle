// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Zero-dependency offline Spec-AST ingestor emitting deterministic `buildop-registry`
//! `facts.json` snapshots from WebIDL (`.idl`), CSS (`css_properties.json5`), and
//! Chrome DevTools Protocol (`.pdl`) source specifications.
//! Reuses `super::registry::fnv1a_hex` and `super::cdp_workop::parse_json`. Zero `.unwrap()`.

use std::fmt::Write as _;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::cdp_workop::{parse_json, JsonVal};
use super::registry::fnv1a_hex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecKind {
    Idl,
    CssJson5,
    Pdl,
}

impl SpecKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "idl" => Ok(Self::Idl),
            "css-json5" => Ok(Self::CssJson5),
            "pdl" => Ok(Self::Pdl),
            other => Err(format!(
                "unknown spec kind `{other}` (expected idl|css-json5|pdl)"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idl => "idl",
            Self::CssJson5 => "css-json5",
            Self::Pdl => "pdl",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IngestedFact {
    pub id: String,
    pub status: String,
    pub since: String,
    pub exposed_in: Vec<String>,
    pub cost_class: String,
    pub semantic_hash: String,
}

fn push_json_esc(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = std::fmt::Write::write_fmt(out, format_args!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
}

fn jstr<'a>(v: &'a JsonVal, key: &str) -> Option<&'a str> {
    v.get(key).and_then(|x| x.as_str())
}

fn jbool(v: &JsonVal, key: &str) -> bool {
    matches!(v.get(key), Some(JsonVal::Bool(true)))
}

fn make_fact(
    id: String,
    status: &str,
    since: &str,
    exposed_in: &[&str],
    cost_class: &str,
) -> IngestedFact {
    let mut uniq: BTreeSet<&str> = BTreeSet::new();
    for &e in exposed_in {
        let t = e.trim();
        if !t.is_empty() {
            uniq.insert(t);
        }
    }
    if uniq.is_empty() {
        uniq.insert("Window");
    }
    let exposed: Vec<String> = uniq.into_iter().map(|x| x.to_string()).collect();
    let canonical = format!("{}\x1f{}\x1f{}\x1f{}", id, status, exposed.join(","), cost_class);
    let semantic_hash = fnv1a_hex(canonical.as_bytes());
    IngestedFact {
        id,
        status: status.to_string(),
        since: since.to_string(),
        exposed_in: exposed,
        cost_class: cost_class.to_string(),
        semantic_hash,
    }
}

pub fn to_snake_case(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 4);
    for (i, &ch) in chars.iter().enumerate() {
        if ch == '-' || ch == ' ' || ch == '.' {
            if !out.ends_with('_') && !out.is_empty() {
                out.push('_');
            }
            continue;
        }
        if ch.is_ascii_uppercase() {
            let prev_is_lower_or_digit =
                i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
            let next_is_lower = i + 1 < chars.len() && chars[i + 1].is_ascii_lowercase();
            let prev_is_upper = i > 0 && chars[i - 1].is_ascii_uppercase();
            if i > 0 && !out.ends_with('_') && (prev_is_lower_or_digit || (prev_is_upper && next_is_lower)) {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn strip_c_comments(input: &str, allow_single_quote: bool) -> Result<String, String> {
    let b = input.as_bytes();
    let n = b.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0usize;
    let mut quote: u8 = 0;

    while i < n {
        let c = b[i];
        if quote != 0 {
            if c == b'\\' && i + 1 < n {
                if allow_single_quote && quote == b'\'' && b[i + 1] == b'\'' {
                    out.push(b'\'');
                } else {
                    out.push(b'\\');
                    out.push(b[i + 1]);
                }
                i += 2;
                continue;
            }
            if c == quote {
                quote = 0;
                out.push(b'"');
                i += 1;
                continue;
            }
            if allow_single_quote && quote == b'\'' && c == b'"' {
                out.push(b'\\');
                out.push(b'"');
                i += 1;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }
        if c == b'"' || (allow_single_quote && c == b'\'') {
            quote = c;
            out.push(b'"');
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'/' {
            i += 2;
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i += 2;
            let mut closed = false;
            while i + 1 < n {
                if b[i] == b'\n' {
                    out.push(b'\n');
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("unterminated block comment".into());
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn strip_trailing_commas(input: &str) -> String {
    let b = input.as_bytes();
    let n = b.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0usize;
    let mut in_str = false;

    while i < n {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == b'\\' && i + 1 < n {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == b',' {
            let mut j = i + 1;
            while j < n && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < n && (b[j] == b'}' || b[j] == b']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Quotes unquoted JSON5 object keys (identifiers immediately after `{` or `,`
/// followed by `:`), leaving quoted strings untouched. Zero recursion, zero
/// per-iteration heap allocations.
fn quote_json5_keys(input: &str) -> String {
    let b = input.as_bytes();
    let n = b.len();
    let mut out = Vec::with_capacity(n + 64);
    let mut i = 0usize;
    let mut in_str = false;
    let mut expect_key = false;

    while i < n {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == b'\\' && i + 1 < n {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            expect_key = false;
            out.push(c);
            i += 1;
            continue;
        }
        if c == b'{' || c == b',' {
            expect_key = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == b'}' || c == b'[' || c == b']' {
            expect_key = false;
            out.push(c);
            i += 1;
            continue;
        }
        if expect_key && !c.is_ascii_whitespace() {
            if c.is_ascii_alphabetic() || c == b'_' || c == b'$' {
                let start = i;
                let mut j = i + 1;
                while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'$' || b[j] == b'-') {
                    j += 1;
                }
                let mut k = j;
                while k < n && b[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < n && b[k] == b':' {
                    out.push(b'"');
                    out.extend_from_slice(&b[start..j]);
                    out.push(b'"');
                    out.extend_from_slice(&b[j..k]);
                    out.push(b':');
                    i = k + 1;
                    expect_key = false;
                    continue;
                }
            }
            expect_key = false;
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// =============================================================================
// 1. WebIDL (.idl) Parser
// =============================================================================

struct IdlExtAttr<'a> {
    name: &'a str,
    args: Vec<&'a str>,
}

fn parse_idl_ext_attrs<'a>(raw: &'a str) -> Vec<IdlExtAttr<'a>> {
    let mut attrs = Vec::new();
    let mut paren_depth = 0usize;
    let mut start = 0usize;
    let mut parts: Vec<&str> = Vec::with_capacity(4);

    for (idx, ch) in raw.char_indices() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            ',' if paren_depth == 0 => {
                parts.push(raw[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }

    for part in parts {
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            let inner = val
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(val);
            let args: Vec<&str> = inner
                .split(',')
                .map(|x| x.trim())
                .filter(|x| !x.is_empty())
                .collect();
            attrs.push(IdlExtAttr { name: key, args });
        } else {
            let key = part
                .split_once('(')
                .map(|(k, _)| k.trim())
                .unwrap_or(part.trim());
            if !key.is_empty() {
                attrs.push(IdlExtAttr {
                    name: key,
                    args: Vec::with_capacity(0),
                });
            }
        }
    }
    attrs
}

fn parse_webidl(input: &str) -> Result<Vec<IngestedFact>, String> {
    let cleaned = strip_c_comments(input, false)
        .map_err(|e| format!("webidl: {e}"))?;
    let mut out = Vec::new();
    let mut pending_attrs: Vec<IdlExtAttr<'_>> = Vec::new();
    let mut exposed: Vec<&str> = Vec::new();

    let b = cleaned.as_bytes();
    let n = b.len();
    let mut i = 0usize;

    while i < n {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i] == b'[' {
            let start = i + 1;
            let mut depth = 1usize;
            i += 1;
            while i < n && depth > 0 {
                if b[i] == b'[' {
                    depth += 1;
                } else if b[i] == b']' {
                    depth -= 1;
                }
                i += 1;
            }
            if depth != 0 {
                return Err("webidl: unterminated extended attribute '['".into());
            }
            let raw = &cleaned[start..i - 1];
            pending_attrs.extend(parse_idl_ext_attrs(raw));
            continue;
        }
        // Check for `interface`, `partial interface`, or `interface mixin`
        let rest = &cleaned[i..];
        let iface_rest = rest
            .strip_prefix("partial interface ")
            .or_else(|| rest.strip_prefix("interface mixin "))
            .or_else(|| rest.strip_prefix("interface "));
        if let Some(after) = iface_rest {
            let name_trimmed = after.trim_start();
            let name_end = name_trimmed
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(name_trimmed.len());
            let iface_name = &name_trimmed[..name_end];
            if !iface_name.is_empty() {
                exposed.clear();
                let mut status = "standard";
                let mut cost_class = "webidl_interface";
                for a in &pending_attrs {
                    match a.name {
                        "Exposed" => exposed.extend(a.args.iter().copied()),
                        "RuntimeEnabled" => status = "experimental",
                        "CEReactions" => cost_class = "dom_reaction_overhead",
                        "AllowShared" => cost_class = "sab_zero_copy",
                        "Transferable" => cost_class = "zero_copy_transfer",
                        _ => {}
                    }
                }
                let mut id = String::with_capacity(iface_name.len() + 16);
                let _ = write!(id, "blink.idl.{}", to_snake_case(iface_name));
                out.push(make_fact(id, status, "WebIDL-2", &exposed, cost_class));
                pending_attrs.clear();
                // Skip to end of statement (`;` or `{ ... }`)
                let mut brace_depth = 0usize;
                while i < n {
                    if b[i] == b'{' {
                        brace_depth += 1;
                    } else if b[i] == b'}' {
                        brace_depth = brace_depth.saturating_sub(1);
                        if brace_depth == 0 {
                            i += 1;
                            break;
                        }
                    } else if b[i] == b';' && brace_depth == 0 {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        // Any other non-whitespace token clears stale attributes only at `;` / `}`
        if b[i] == b';' || b[i] == b'}' {
            pending_attrs.clear();
        }
        i += 1;
    }

    Ok(out)
}

// =============================================================================
// 2. CSS css_properties.json5 Parser
// =============================================================================

fn parse_css_json5(input: &str) -> Result<Vec<IngestedFact>, String> {
    let no_comments = strip_c_comments(input, true)
        .map_err(|e| format!("css-json5: {e}"))?;
    let no_commas = strip_trailing_commas(&no_comments);
    let clean = quote_json5_keys(&no_commas);
    let root = parse_json(&clean).map_err(|e| format!("css-json5: {e}"))?;

    let items = match &root {
        JsonVal::Arr(a) => a.as_slice(),
        JsonVal::Obj(_) => match root.get("data") {
            Some(JsonVal::Arr(a)) => a.as_slice(),
            _ => return Err("css-json5: expected top-level array or object with `data` array".into()),
        },
        _ => return Err("css-json5: unexpected root JSON value".into()),
    };

    let mut out = Vec::new();
    for entry in items {
        let Some(name) = jstr(entry, "name") else {
            continue;
        };
        let prop = to_snake_case(name);
        if prop.is_empty() {
            continue;
        }
        let explicit_cost = jstr(entry, "cost_class");
        let inv = entry.get("invalidate").and_then(|v| v.as_arr());
        let has_inv = |needle: &str| -> bool {
            inv.map(|arr| arr.iter().any(|x| x.as_str() == Some(needle)))
                .unwrap_or(false)
        };
        let cost_class = if jbool(entry, "compositor_only")
            || jbool(entry, "compositor")
            || jbool(entry, "is_compositable")
            || jbool(entry, "compositable")
            || explicit_cost == Some("compositor_thread")
        {
            "compositor_thread"
        } else if jbool(entry, "layout_trigger")
            || explicit_cost == Some("forced_reflow")
            || has_inv("layout")
            || has_inv("reshape")
            || has_inv("inset")
            || has_inv("scrollbar-style")
        {
            "forced_reflow"
        } else if jbool(entry, "paint_trigger")
            || jbool(entry, "paint_only")
            || explicit_cost == Some("paint_invalidation")
            || has_inv("paint")
            || has_inv("visual-overflow")
            || has_inv("border-visual")
            || has_inv("color")
            || has_inv("text-decoration")
            || has_inv("border-outline-visited-color")
            || has_inv("outline")
            || has_inv("background-color")
            || has_inv("box-paint-property")
            || has_inv("accent-color")
            || has_inv("clip")
            || has_inv("filter-data")
            || has_inv("z-index")
        {
            "paint_invalidation"
        } else if has_inv("compositing")
            || has_inv("transform-other")
            || has_inv("transform-data")
            || has_inv("has-transform")
        {
            "compositor_thread"
        } else {
            "unspecified"
        };

        let status = if jstr(entry, "status") == Some("deprecated") {
            "deprecated"
        } else if jstr(entry, "runtime_flag").is_some() {
            "experimental"
        } else {
            "standard"
        };
        let since = if cost_class == "compositor_thread" {
            "CSS-3"
        } else {
            "CSS-2"
        };
        out.push(make_fact(
            { let mut id = String::with_capacity(prop.len() + 10); let _ = write!(id, "blink.css.{prop}"); id },
            status,
            since,
            &["Window"],
            cost_class,
        ));
    }

    Ok(out)
}

// =============================================================================
// 3. CDP .pdl Parser
// =============================================================================

fn parse_pdl(input: &str) -> Result<Vec<IngestedFact>, String> {
    let mut out = Vec::new();
    let mut current_domain: Option<String> = None;
    let mut domain_exp = false;
    let mut domain_dep = false;
    let mut pending_exp = false;
    let mut pending_dep = false;

    for raw_line in input.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == "experimental" {
            pending_exp = true;
            continue;
        }
        if trimmed == "deprecated" {
            pending_dep = true;
            continue;
        }

        let mut line = trimmed;
        let mut inline_exp = false;
        let mut inline_dep = false;
        loop {
            if let Some(r) = line.strip_prefix("experimental ") {
                inline_exp = true;
                line = r.trim_start();
            } else if let Some(r) = line.strip_prefix("deprecated ") {
                inline_dep = true;
                line = r.trim_start();
            } else {
                break;
            }
        }

        if let Some(rest) = line.strip_prefix("domain ") {
            let name = rest.split_whitespace().next().unwrap_or("");
            if !name.is_empty() {
                current_domain = Some(name.to_owned());
                domain_exp = pending_exp || inline_exp;
                domain_dep = pending_dep || inline_dep;
                pending_exp = false;
                pending_dep = false;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("command ") {
            let Some(ref dom) = current_domain else {
                return Err(format!("pdl: `command` declared before any `domain`: {trimmed}"));
            };
            let name = rest.split_whitespace().next().unwrap_or("");
            if !name.is_empty() {
                let is_dep = domain_dep || pending_dep || inline_dep;
                let is_exp = domain_exp || pending_exp || inline_exp;
                let status = if is_dep {
                    "deprecated"
                } else if is_exp {
                    "experimental"
                } else {
                    "standard"
                };
                out.push(make_fact(
                    { let mut id = String::with_capacity(dom.len() + name.len() + 8); let _ = write!(id, "cdp.{}.{}", to_snake_case(dom), to_snake_case(name)); id },
                    status,
                    "CDP-1.3",
                    &["Browser"],
                    "cdp_command",
                ));
            }
            pending_exp = false;
            pending_dep = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("event ") {
            let Some(ref dom) = current_domain else {
                return Err(format!("pdl: `event` declared before any `domain`: {trimmed}"));
            };
            let name = rest.split_whitespace().next().unwrap_or("");
            if !name.is_empty() {
                let is_dep = domain_dep || pending_dep || inline_dep;
                let is_exp = domain_exp || pending_exp || inline_exp;
                let status = if is_dep {
                    "deprecated"
                } else if is_exp {
                    "experimental"
                } else {
                    "standard"
                };
                out.push(make_fact(
                    { let mut id = String::with_capacity(dom.len() + name.len() + 8); let _ = write!(id, "cdp.{}.{}", to_snake_case(dom), to_snake_case(name)); id },
                    status,
                    "CDP-1.3",
                    &["Browser"],
                    "cdp_event",
                ));
            }
            pending_exp = false;
            pending_dep = false;
            continue;
        }
    }

    Ok(out)
}

// =============================================================================
// 4. Public API & Deterministic JSON Renderer
// =============================================================================

pub fn ingest_spec(kind: SpecKind, input: &str) -> Result<Vec<IngestedFact>, String> {
    let raw = match kind {
        SpecKind::Idl => parse_webidl(input)?,
        SpecKind::CssJson5 => parse_css_json5(input)?,
        SpecKind::Pdl => parse_pdl(input)?,
    };
    let mut map: BTreeMap<String, IngestedFact> = BTreeMap::new();
    for fact in raw {
        map.insert(fact.id.to_owned(), fact);
    }
    Ok(map.into_values().collect())
}

pub fn render_facts_json(facts: &[IngestedFact]) -> String {
    let mut out = String::with_capacity(facts.len().saturating_mul(180) + 32);
    out.push_str("{\n  \"facts\": [\n");
    for (idx, f) in facts.iter().enumerate() {
        out.push_str("    {\n      \"id\": \"");
        push_json_esc(&mut out, &f.id);
        out.push_str("\",\n      \"status\": \"");
        push_json_esc(&mut out, &f.status);
        out.push_str("\",\n      \"since\": \"");
        push_json_esc(&mut out, &f.since);
        out.push_str("\",\n      \"exposed_in\": [");
        for (ei, e) in f.exposed_in.iter().enumerate() {
            if ei > 0 {
                out.push_str(", ");
            }
            out.push('"');
            push_json_esc(&mut out, e);
            out.push('"');
        }
        out.push_str("],\n      \"cost_class\": \"");
        push_json_esc(&mut out, &f.cost_class);
        out.push_str("\",\n      \"semantic_hash\": \"");
        push_json_esc(&mut out, &f.semantic_hash);
        out.push_str("\"\n    }");
        if idx + 1 < facts.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    out
}

fn expand_pdl_includes(path: &Path, raw: &str) -> Result<String, String> {
    let Some(base) = path.parent() else {
        return Ok(raw.to_owned());
    };
    if !raw.lines().any(|l| l.trim_start().starts_with("include ")) {
        return Ok(raw.to_owned());
    }
    let mut out = String::with_capacity(raw.len() + 4096);
    for line in raw.lines() {
        let t = line.trim();
        if let Some(rel) = t.strip_prefix("include ") {
            let rel_clean = rel.trim();
            if rel_clean.contains("..") || rel_clean.starts_with('/') {
                return Err(format!("pdl: refusing unsafe include path `{rel_clean}`"));
            }
            let inc_path = base.join(rel_clean);
            if inc_path.is_file() {
                let inc_txt = fs::read_to_string(&inc_path)
                    .map_err(|e| format!("read pdl include {}: {e}", inc_path.display()))?;
                out.push_str(&inc_txt);
                out.push('\n');
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

pub fn ingest_spec_file(kind: SpecKind, path: &Path) -> Result<(usize, String), String> {
    let txt = fs::read_to_string(path)
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    let expanded = if kind == SpecKind::Pdl {
        expand_pdl_includes(path, &txt)?
    } else {
        txt
    };
    let facts = ingest_spec(kind, &expanded)?;
    let count = facts.len();
    Ok((count, render_facts_json(&facts)))
}
