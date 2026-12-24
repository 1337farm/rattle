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
    AtRuleNamesJson5,
    WebrefCss,
    WebkitCssJson,
    GeckoStyloToml,
    MdnUnitsJson,
}

impl SpecKind {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "idl" => Ok(Self::Idl),
            "css-json5" => Ok(Self::CssJson5),
            "pdl" => Ok(Self::Pdl),
            "at-rule-names" => Ok(Self::AtRuleNamesJson5),
            "webref-css" => Ok(Self::WebrefCss),
            "webkit-css" => Ok(Self::WebkitCssJson),
            "gecko-stylo-toml" => Ok(Self::GeckoStyloToml),
            "mdn-units" => Ok(Self::MdnUnitsJson),
            other => Err(format!(
                "unknown spec kind `{other}` (expected idl|css-json5|pdl|at-rule-names|webref-css|webkit-css|gecko-stylo-toml|mdn-units)"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idl => "idl",
            Self::CssJson5 => "css-json5",
            Self::Pdl => "pdl",
            Self::AtRuleNamesJson5 => "at-rule-names",
            Self::WebrefCss => "webref-css",
            Self::WebkitCssJson => "webkit-css",
            Self::GeckoStyloToml => "gecko-stylo-toml",
            Self::MdnUnitsJson => "mdn-units",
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

fn css_cost_rank(cost: &str) -> u8 {
    match cost {
        "forced_reflow" => 4,
        "paint_invalidation" => 3,
        "compositor_thread" => 2,
        "no_visual_diff" => 1,
        _ => 0,
    }
}

/// Family-level rules derived from Blink's `computed_style_extra_fields.json5`
/// (which replaced `computed_style_diff_functions.json5` in Chromium main).
/// Primary-source Blink C++ fallback table for properties without `invalidate`
/// in `css_properties.json5` or `computed_style_extra_fields.json5`.
/// Citations verified against Chromium `main` (`computed_style.cc`, `layout_object.cc`,
/// `layout_box.cc`, `paint_property_tree_builder.cc`, `style_engine.cc`, `longhands_custom.cc`).
fn classify_blink_cpp_override(name: &str) -> Option<&'static str> {
    if name.starts_with("scroll-margin")
        || name.starts_with("scroll-padding")
        || name.starts_with("scroll-timeline")
        || name.starts_with("view-timeline")
        || name.starts_with("interest-delay")
    {
        // layout_box.cc:899-930 (EnqueueForSnapUpdateIfNeeded), computed_style.cc:293-310
        return Some("no_visual_diff");
    }
    if name.starts_with("timeline-trigger") {
        // computed_style.cc:312-319, 982-984 (DiffNeedsFullLayoutForAnimationTriggers)
        return Some("forced_reflow");
    }
    match name {
        // computed_style.cc:337-408 (NeedsReattachLayoutTree), layout_box.cc:808-917, style_engine.cc:1000-1028
        "all"
        | "appearance"
        | "content"
        | "counter-increment"
        | "counter-reset"
        | "counter-set"
        | "math-depth"
        | "math-shift"
        | "math-style"
        | "overlay"
        | "overscroll-container-type"
        | "page"
        | "scroll-marker-group"
        | "scroll-snap-align"
        | "shape-image-threshold"
        | "view-transition-scope"
        | "-internal-empty-line-height"
        | "-internal-font-size-delta"
        | "-internal-overscroll-container" => Some("forced_reflow"),

        // layout_object.cc:3714-3786, 5815-5818; computed_style.cc:2635, 2914-2928; longhands_custom.cc:11374
        "color-rendering"
        | "color-scheme"
        | "forced-color-adjust"
        | "pointer-events"
        | "touch-action"
        | "-internal-forced-border-color"
        | "-internal-forced-color"
        | "-internal-forced-outline-color"
        | "-internal-forced-visited-color"
        | "-webkit-border-image"
        | "-webkit-tap-highlight-color"
        | "-webkit-text-decorations-in-effect" => Some("paint_invalidation"),

        // computed_style.cc:1236-1238, 1300; paint_property_tree_builder.cc:1884; longhands_custom.cc:11985-12649
        "transform-style"
        | "view-transition-name"
        | "-webkit-perspective-origin-x"
        | "-webkit-perspective-origin-y"
        | "-webkit-transform-origin-x"
        | "-webkit-transform-origin-y"
        | "-webkit-transform-origin-z" => Some("compositor_thread"),

        // computed_style.cc:274-277; layout_object.cc:3710-3712; layout_box.cc:900-930; style_engine.cc:1138
        "buffered-rendering"
        | "container-name"
        | "origin-trial-test-property"
        | "overflow-anchor"
        | "scroll-behavior"
        | "scroll-snap-stop"
        | "scroll-snap-type"
        | "scroll-target-group"
        | "speak"
        | "timeline-scope"
        | "view-transition-class"
        | "view-transition-group" => Some("no_visual_diff"),

        _ => None,
    }
}

fn classify_css_extra_field(name: &str) -> Option<&'static str> {
    if name == "zoom" || name == "line-height" || name.starts_with("font-") {
        Some("forced_reflow")
    } else if name.starts_with("background-")
        || name.starts_with("mask-")
        || name.starts_with("-webkit-mask-")
        || name.starts_with("border-image-")
        || name.starts_with("text-emphasis-")
    {
        Some("paint_invalidation")
    } else if name == "cursor"
        || name.starts_with("animation-")
        || name.starts_with("transition-")
    {
        // Per computed_style.cc:877-883, animation/transition/cursor produce no layout/paint diff.
        Some("no_visual_diff")
    } else {
        None
    }
}

fn classify_invalidate_token(tok: &str) -> Option<&'static str> {
    match tok {
        "layout" | "reshape" | "border-width" | "inset" | "stroke" | "gap-decorations"
        | "scrollbar-style" => Some("forced_reflow"),
        "paint" | "visual-overflow" | "border-visual" | "border-image" | "border-radius"
        | "border-shape" | "background" | "color" | "currentcolor" | "mask"
        | "text-decoration" | "border-outline-visited-color" | "outline" | "background-color"
        | "box-paint-property" | "accent-color" | "clip" | "filter-data" | "scrollbar-color"
        | "z-index" => Some("paint_invalidation"),
        "compositing" | "transform-other" | "transform-data" | "transform-property"
        | "has-transform" | "opacity" | "clip-path" | "blend-mode" => Some("compositor_thread"),
        _ => None,
    }
}

fn best_cost_from_invalidate(arr: &[JsonVal]) -> Option<&'static str> {
    let mut best: Option<&'static str> = None;
    let mut best_rank: u8 = 0;
    for x in arr {
        if let Some(tok) = x.as_str() {
            if let Some(c) = classify_invalidate_token(tok) {
                let r = css_cost_rank(c);
                if r > best_rank {
                    best_rank = r;
                    best = Some(c);
                }
            }
        }
    }
    best
}

fn parse_extra_fields_map(input: &str) -> Result<std::collections::BTreeMap<String, &'static str>, String> {
    let no_comments = strip_c_comments(input, true)
        .map_err(|e| format!("extra-fields-json5: {e}"))?;
    let no_commas = strip_trailing_commas(&no_comments);
    let clean = quote_json5_keys(&no_commas);
    let root = parse_json(&clean).map_err(|e| format!("extra-fields-json5: {e}"))?;

    let items = match &root {
        JsonVal::Arr(a) => a.as_slice(),
        JsonVal::Obj(_) => match root.get("data") {
            Some(JsonVal::Arr(a)) => a.as_slice(),
            _ => return Ok(std::collections::BTreeMap::new()),
        },
        _ => return Ok(std::collections::BTreeMap::new()),
    };

    let mut map = std::collections::BTreeMap::new();
    for entry in items {
        let Some(name) = jstr(entry, "name") else {
            continue;
        };
        if let Some(inv) = entry.get("invalidate").and_then(|v| v.as_arr()) {
            if let Some(cost) = best_cost_from_invalidate(inv) {
                map.insert(name.to_owned(), cost);
            }
        }
    }
    Ok(map)
}

fn classify_stored_on_extra_field(
    entry: &JsonVal,
    extra_map: &std::collections::BTreeMap<String, &'static str>,
) -> Option<&'static str> {
    let mut best: Option<&'static str> = None;
    let mut best_rank: u8 = 0;
    match entry.get("stored_on_extra_field") {
        Some(JsonVal::Str(s)) => {
            if let Some(&c) = extra_map.get(s.as_str()) {
                return Some(c);
            }
        }
        Some(JsonVal::Arr(arr)) => {
            for item in arr {
                if let Some(s) = item.as_str() {
                    if let Some(&c) = extra_map.get(s) {
                        let r = css_cost_rank(c);
                        if r > best_rank {
                            best_rank = r;
                            best = Some(c);
                        }
                    }
                }
            }
        }
        _ => {}
    }
    best
}

fn classify_css_direct(
    entry: &JsonVal,
    name: &str,
    extra_map: Option<&std::collections::BTreeMap<String, &'static str>>,
) -> &'static str {
    let explicit_cost = jstr(entry, "cost_class");
    let inv = entry.get("invalidate").and_then(|v| v.as_arr());
    if jbool(entry, "compositor_only")
        || jbool(entry, "compositor")
        || jbool(entry, "is_compositable")
        || jbool(entry, "compositable")
        || explicit_cost == Some("compositor_thread")
    {
        "compositor_thread"
    } else if jbool(entry, "layout_trigger") || explicit_cost == Some("forced_reflow") {
        "forced_reflow"
    } else if jbool(entry, "paint_trigger")
        || jbool(entry, "paint_only")
        || explicit_cost == Some("paint_invalidation")
    {
        "paint_invalidation"
    } else if let Some(arr) = inv {
        if arr.is_empty() {
            "no_visual_diff"
        } else if let Some(c) = best_cost_from_invalidate(arr) {
            c
        } else if let Some(extra) = classify_css_extra_field(name) {
            extra
        } else if let Some(fk) = extra_map.and_then(|m| classify_stored_on_extra_field(entry, m)) {
            fk
        } else if jbool(entry, "is_descriptor")
            || (jbool(entry, "valid_for_page_context")
                && matches!(entry.get("computable"), Some(JsonVal::Bool(false))))
        {
            "descriptor_only"
        } else {
            "unspecified"
        }
    } else if let Some(extra) = classify_css_extra_field(name) {
        extra
    } else if let Some(fk) = extra_map.and_then(|m| classify_stored_on_extra_field(entry, m)) {
        fk
    } else if jbool(entry, "is_descriptor")
        || (jbool(entry, "valid_for_page_context")
            && matches!(entry.get("computable"), Some(JsonVal::Bool(false))))
    {
        "descriptor_only"
    } else if let Some(cpp) = classify_blink_cpp_override(name) {
        cpp
    } else {
        "unspecified"
    }
}

fn parse_css_json5(input: &str) -> Result<Vec<IngestedFact>, String> {
    parse_css_json5_with_extra_fields(input, None)
}

fn parse_css_json5_with_extra_fields(
    input: &str,
    extra_map: Option<&std::collections::BTreeMap<String, &'static str>>,
) -> Result<Vec<IngestedFact>, String> {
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

    struct CssMeta<'a> {
        prop: String,
        status: &'static str,
        cost: &'static str,
        refs: [Option<&'a str>; 4],
        lpg_name: Option<&'a str>,
        longhands: Option<&'a [JsonVal]>,
    }

    let mut metas: Vec<CssMeta<'_>> = Vec::with_capacity(items.len());
    let mut name_to_idx: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut lpg_members: std::collections::BTreeMap<&str, Vec<usize>> = std::collections::BTreeMap::new();

    for entry in items {
        let Some(name) = jstr(entry, "name") else {
            continue;
        };
        let prop = to_snake_case(name);
        if prop.is_empty() {
            continue;
        }
        let cost = classify_css_direct(entry, name, extra_map);
        let status = if jstr(entry, "status") == Some("deprecated") {
            "deprecated"
        } else if jstr(entry, "runtime_flag").is_some() {
            "experimental"
        } else {
            "standard"
        };
        let refs = [
            jstr(entry, "alias_for"),
            jstr(entry, "surrogate_for"),
            jstr(entry, "visited_property_for"),
            jstr(entry, "alternative_of"),
        ];
        let lpg_name = entry
            .get("logical_property_group")
            .and_then(|v| jstr(v, "name").or_else(|| v.as_str()));
        let longhands = entry.get("longhands").and_then(|v| v.as_arr());
        let idx = metas.len();
        name_to_idx.entry(name).or_insert(idx);
        if let Some(g) = lpg_name {
            lpg_members.entry(g).or_default().push(idx);
        }
        metas.push(CssMeta { prop, status, cost, refs, lpg_name, longhands });
    }

    for _pass in 0..8 {
        let mut changed = false;
        let len = metas.len();
        for i in 0..len {
            if metas[i].cost != "unspecified" {
                continue;
            }
            let mut resolved: Option<&'static str> = None;
            for target in metas[i].refs.iter().flatten() {
                if let Some(&tidx) = name_to_idx.get(target) {
                    let tcost = metas[tidx].cost;
                    if tcost != "unspecified" {
                        resolved = Some(tcost);
                        break;
                    }
                }
            }
            if let Some(rcost) = resolved {
                metas[i].cost = rcost;
                changed = true;
                continue;
            }
            if let Some(g) = metas[i].lpg_name {
                let mut best: &'static str = "unspecified";
                let mut best_rank: u8 = 0;
                if let Some(&gidx) = name_to_idx.get(g) {
                    let gcost = metas[gidx].cost;
                    let r = css_cost_rank(gcost);
                    if r > best_rank {
                        best_rank = r;
                        best = gcost;
                    }
                }
                if let Some(members) = lpg_members.get(g) {
                    for &midx in members {
                        let mcost = metas[midx].cost;
                        let r = css_cost_rank(mcost);
                        if r > best_rank {
                            best_rank = r;
                            best = mcost;
                        }
                    }
                }
                if best_rank > 0 {
                    metas[i].cost = best;
                    changed = true;
                    continue;
                }
            }
            if let Some(lhs) = metas[i].longhands {
                let mut best: &'static str = "unspecified";
                let mut best_rank: u8 = 0;
                for lh in lhs {
                    if let Some(lh_name) = lh.as_str() {
                        if let Some(&lidx) = name_to_idx.get(lh_name) {
                            let lcost = metas[lidx].cost;
                            let r = css_cost_rank(lcost);
                            if r > best_rank {
                                best_rank = r;
                                best = lcost;
                            }
                        }
                    }
                }
                if best_rank > 0 {
                    metas[i].cost = best;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut out = Vec::with_capacity(metas.len());
    for m in metas {
        let since = if m.cost == "compositor_thread" {
            "CSS-3"
        } else {
            "CSS-2"
        };
        let mut id = String::with_capacity(m.prop.len() + 10);
        let _ = write!(id, "blink.css.{}", m.prop);
        out.push(make_fact(id, m.status, since, &["Window"], m.cost));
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


fn classify_at_rule_descriptor(name: &str) -> &'static str {
    match name {
        // @font-face (style_engine.cc:1225,3210-3221) & @counter-style (style_engine.cc:907-918) & @property (style_engine.cc:3653-3661)
        "font-family"
        | "src"
        | "unicode-range"
        | "font-display"
        | "font-stretch"
        | "font-style"
        | "font-variant"
        | "font-weight"
        | "font-feature-settings"
        | "font-variation-settings"
        | "ascent-override"
        | "descent-override"
        | "line-gap-override"
        | "size-adjust"
        | "system"
        | "negative"
        | "prefix"
        | "suffix"
        | "range"
        | "pad"
        | "fallback"
        | "symbols"
        | "additive-symbols"
        | "syntax"
        | "initial-value"
        | "inherits" => "forced_reflow",
        // @font-palette-values (style_engine.cc:240-241,3264-3268)
        "base-palette" | "override-colors" => "paint_invalidation",
        // @view-transition (style_engine.cc:2955-2981)
        "navigation" | "types" => "compositor_thread",
        // @counter-style speak-as (aural/AX only)
        "speak-as" => "no_visual_diff",
        // @function / @location descriptors
        _ => "descriptor_only",
    }
}

fn parse_at_rule_names_json5(input: &str) -> Result<Vec<IngestedFact>, String> {
    let no_comments = strip_c_comments(input, true).map_err(|e| format!("at-rule-names json5: {e}"))?;
    let no_commas = strip_trailing_commas(&no_comments);
    let clean = quote_json5_keys(&no_commas);
    let root = parse_json(&clean).map_err(|e| format!("at-rule-names json5: {e}"))?;
    let Some(JsonVal::Arr(data)) = root.get("data") else {
        return Err("at-rule-names json5: missing `data` array".to_string());
    };
    let mut out = Vec::new();
    for item in data {
        let Some(name) = jstr(item, "name") else {
            continue;
        };
        let status = if item.get("alias").is_some() {
            "alias"
        } else {
            "standard"
        };
        let cost = classify_at_rule_descriptor(name);
        let mut id = String::with_capacity(name.len() + 24);
        let _ = write!(id, "blink.css.descriptor.{}", to_snake_case(name));
        out.push(make_fact(id, status, "Blink", &["Style"], cost));
    }
    Ok(out)
}

fn parse_webref_css(input: &str) -> Result<Vec<IngestedFact>, String> {
    let root = parse_json(input).map_err(|e| format!("webref-css json: {e}"))?;
    let mut out = Vec::new();
    if let Some(JsonVal::Arr(props)) = root.get("properties") {
        for p in props {
            let Some(name) = jstr(p, "name") else {
                continue;
            };
            let status = if p.get("legacyAliasOf").is_some() {
                "alias"
            } else {
                "standard"
            };
            let cost = if let Some(cpp) = classify_blink_cpp_override(name) {
                cpp
            } else {
                "spec_property"
            };
            let mut id = String::with_capacity(name.len() + 12);
            let _ = write!(id, "css.prop.{}", to_snake_case(name));
            out.push(make_fact(id, status, "W3C-webref", &["CSS"], cost));
        }
    }
    if let Some(JsonVal::Arr(atrules)) = root.get("atrules") {
        for ar in atrules {
            let Some(name) = jstr(ar, "name") else {
                continue;
            };
            let mut id = String::with_capacity(name.len() + 16);
            let aname = name.trim_start_matches('@'); let _ = write!(id, "css.at_rule.{}", to_snake_case(aname));
            out.push(make_fact(id, "standard", "W3C-webref", &["CSS"], "descriptor_only"));
            if let Some(JsonVal::Arr(descs)) = ar.get("descriptors") {
                for d in descs {
                    let Some(dname) = jstr(d, "name") else {
                        continue;
                    };
                    let mut did = String::with_capacity(name.len() + dname.len() + 16);
                    let _ = write!(
                        did,
                        "css.desc.{}.{}",
                        to_snake_case(aname),
                        to_snake_case(dname)
                    );
                    out.push(make_fact(
                        did,
                        "standard",
                        "W3C-webref",
                        &["CSS"],
                        classify_at_rule_descriptor(dname),
                    ));
                }
            }
        }
    }
    if let Some(JsonVal::Arr(fns)) = root.get("functions") {
        for f in fns {
            let Some(name) = jstr(f, "name") else {
                continue;
            };
            let mut id = String::with_capacity(name.len() + 10);
            let fname = name.trim_end_matches("()"); let _ = write!(id, "css.fn.{}", to_snake_case(fname));
            out.push(make_fact(id, "standard", "W3C-webref", &["CSS"], "css_function"));
        }
    }
    if let Some(JsonVal::Arr(sels)) = root.get("selectors") {
        for sel in sels {
            let Some(name) = jstr(sel, "name") else {
                continue;
            };
            let mut id = String::with_capacity(name.len() + 12);
            let sname = name.trim_start_matches(':').trim_end_matches("()"); let _ = write!(id, "css.sel.{}", to_snake_case(sname));
            out.push(make_fact(id, "standard", "W3C-webref", &["CSS"], "css_selector"));
        }
    }
    Ok(out)
}


fn webkit_status_str(val: &JsonVal) -> &'static str {
    let raw = match val.get("status") {
        Some(JsonVal::Str(s)) => Some(s.as_str()),
        Some(JsonVal::Obj(_)) => val.get("status").and_then(|o| jstr(o, "status")),
        _ => None,
    };
    match raw {
        Some("obsolete") | Some("deprecated") => "deprecated",
        Some("experimental") | Some("in development") => "experimental",
        Some("non-standard") => "non_standard",
        _ => "standard",
    }
}

fn parse_webkit_css_json(input: &str) -> Result<Vec<IngestedFact>, String> {
    let root = parse_json(input).map_err(|e| format!("webkit-css json: {e}"))?;
    let mut out = Vec::new();
    if let Some(JsonVal::Obj(props)) = root.get("properties") {
        for (name, val) in props {
            let status = webkit_status_str(val);
            let cost = if let Some(cpp) = classify_blink_cpp_override(name) {
                cpp
            } else {
                "webkit_property"
            };
            let mut id = String::with_capacity(name.len() + 14);
            let _ = write!(id, "webkit.css.{}", to_snake_case(name));
            out.push(make_fact(id, status, "WebKit", &["WebKit"], cost));
        }
    }
    if let Some(JsonVal::Obj(descs)) = root.get("descriptors") {
        for (at_rule, inner) in descs {
            let ar = at_rule.trim_start_matches('@');
            if let JsonVal::Obj(entries) = inner {
                for (dname, dval) in entries {
                    let status = webkit_status_str(dval);
                    let mut id = String::with_capacity(ar.len() + dname.len() + 24);
                    let _ = write!(
                        id,
                        "webkit.css.descriptor.{}.{}",
                        to_snake_case(ar),
                        to_snake_case(dname)
                    );
                    out.push(make_fact(
                        id,
                        status,
                        "WebKit",
                        &["WebKit"],
                        classify_at_rule_descriptor(dname),
                    ));
                }
            }
        }
    }
    Ok(out)
}

fn map_gecko_affects(val: &str) -> &'static str {
    let v = val.trim().trim_matches('"');
    if v.is_empty() {
        "no_visual_diff"
    } else if v.contains("layout") || v.contains("overflow") || v.contains("box") {
        "forced_reflow"
    } else if v.contains("paint") {
        "paint_invalidation"
    } else {
        "unspecified"
    }
}

fn parse_gecko_stylo_toml(input: &str) -> Result<Vec<IngestedFact>, String> {
    let mut out = Vec::new();
    let mut cur_name: Option<&str> = None;
    let mut cur_engine: Option<&str> = None;
    let mut cur_affects: Option<&'static str> = None;
    let mut cur_is_alias = false;
    let mut in_subtable = false;

    let flush = |out: &mut Vec<IngestedFact>,
                 name: &mut Option<&str>,
                 engine: &mut Option<&str>,
                 affects: &mut Option<&'static str>,
                 is_alias: &mut bool| {
        if let Some(n) = name.take() {
            let status = if *is_alias { "alias" } else { "standard" };
            let cost = affects.unwrap_or_else(|| {
                classify_blink_cpp_override(n).unwrap_or("unspecified")
            });
            let exposed = match *engine {
                Some("servo") => ["Servo"],
                _ => ["Gecko"],
            };
            let since = match *engine {
                Some("gecko") => "Gecko-Stylo",
                Some("servo") => "Servo-Stylo",
                _ => "Gecko+Servo-Stylo",
            };
            let mut id = String::with_capacity(n.len() + 12);
            let _ = write!(id, "gecko.css.{}", to_snake_case(n));
            out.push(make_fact(id, status, since, &exposed, cost));
        }
        *engine = None;
        *affects = None;
        *is_alias = false;
    };

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let inner = line[1..line.len() - 1].trim().trim_matches('"');
            if inner.contains('.') {
                in_subtable = true;
                continue;
            }
            flush(&mut out, &mut cur_name, &mut cur_engine, &mut cur_affects, &mut cur_is_alias);
            cur_name = Some(inner);
            in_subtable = false;
            continue;
        }
        if in_subtable || cur_name.is_none() {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "engine" => {
                    cur_engine = Some(val.trim_matches('"'));
                }
                "affects" => {
                    cur_affects = Some(map_gecko_affects(val));
                }
                "alias" | "aliases" => {
                    cur_is_alias = true;
                }
                _ => {}
            }
        }
    }
    flush(&mut out, &mut cur_name, &mut cur_engine, &mut cur_affects, &mut cur_is_alias);
    Ok(out)
}


const CURATED_MODERN_CSS_UNITS: &[(&str, &str)] = &[
    ("svw", "viewport_relative"), ("svh", "viewport_relative"), ("svi", "viewport_relative"),
    ("svb", "viewport_relative"), ("svmin", "viewport_relative"), ("svmax", "viewport_relative"),
    ("lvw", "viewport_relative"), ("lvh", "viewport_relative"), ("lvi", "viewport_relative"),
    ("lvb", "viewport_relative"), ("lvmin", "viewport_relative"), ("lvmax", "viewport_relative"),
    ("dvw", "viewport_relative"), ("dvh", "viewport_relative"), ("dvi", "viewport_relative"),
    ("dvb", "viewport_relative"), ("dvmin", "viewport_relative"), ("dvmax", "viewport_relative"),
    ("vb", "viewport_relative"), ("vi", "viewport_relative"),
    ("cqw", "container_relative"), ("cqh", "container_relative"), ("cqi", "container_relative"),
    ("cqb", "container_relative"), ("cqmin", "container_relative"), ("cqmax", "container_relative"),
    ("lh", "font_relative"), ("rlh", "font_relative"), ("rex", "font_relative"),
    ("rch", "font_relative"), ("rcap", "font_relative"), ("ric", "font_relative"),
];

fn classify_css_unit(unit: &str) -> &'static str {
    match unit {
        "px" | "cm" | "mm" | "Q" | "in" | "pc" | "pt" => "absolute_length",
        "em" | "rem" | "ex" | "ch" | "cap" | "ic" | "lh" | "rlh" | "rex" | "rch" | "rcap" | "ric" => "font_relative",
        "vw" | "vh" | "vmin" | "vmax" | "vb" | "vi"
        | "svw" | "svh" | "svi" | "svb" | "svmin" | "svmax"
        | "lvw" | "lvh" | "lvi" | "lvb" | "lvmin" | "lvmax"
        | "dvw" | "dvh" | "dvi" | "dvb" | "dvmin" | "dvmax" => "viewport_relative",
        "cqw" | "cqh" | "cqi" | "cqb" | "cqmin" | "cqmax" => "container_relative",
        "fr" => "grid_flex",
        "deg" | "grad" | "rad" | "turn" => "angle",
        "s" | "ms" => "time",
        "Hz" | "kHz" => "frequency",
        "dpi" | "dpcm" | "dppx" | "x" => "resolution",
        _ => "css_unit",
    }
}

fn parse_mdn_units_json(input: &str) -> Result<Vec<IngestedFact>, String> {
    let root = parse_json(input).map_err(|e| format!("mdn-units json: {e}"))?;
    let Some(JsonVal::Obj(units)) = root.get("data").or(Some(&root)) else {
        return Err("mdn-units json: expected object map".to_string());
    };
    let mut out = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for (unit, _) in units {
        if unit.is_empty() {
            continue;
        }
        seen.insert(unit.as_str());
        let mut id = String::with_capacity(unit.len() + 10);
        let _ = write!(id, "css.unit.{}", unit);
        out.push(make_fact(id, "standard", "MDN-data", &["CSS"], classify_css_unit(unit)));
    }
    for &(unit, cat) in CURATED_MODERN_CSS_UNITS {
        if seen.contains(unit) {
            continue;
        }
        let mut id = String::with_capacity(unit.len() + 10);
        let _ = write!(id, "css.unit.{}", unit);
        out.push(make_fact(id, "standard", "CSS-Values-4", &["CSS"], cat));
    }
    Ok(out)
}

pub fn ingest_spec(kind: SpecKind, input: &str) -> Result<Vec<IngestedFact>, String> {
    let raw = match kind {
        SpecKind::Idl => parse_webidl(input)?,
        SpecKind::CssJson5 => parse_css_json5(input)?,
        SpecKind::Pdl => parse_pdl(input)?,
        SpecKind::AtRuleNamesJson5 => parse_at_rule_names_json5(input)?,
        SpecKind::WebrefCss => parse_webref_css(input)?,
        SpecKind::WebkitCssJson => parse_webkit_css_json(input)?,
        SpecKind::GeckoStyloToml => parse_gecko_stylo_toml(input)?,
        SpecKind::MdnUnitsJson => parse_mdn_units_json(input)?,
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
    let facts = if kind == SpecKind::Pdl {
        let expanded = expand_pdl_includes(path, &txt)?;
        ingest_spec(kind, &expanded)?
    } else if kind == SpecKind::CssJson5 {
        let extra_map = match path.parent().map(|p| p.join("computed_style_extra_fields.json5")) {
            Some(ep) if ep.is_file() => {
                let etxt = fs::read_to_string(&ep)
                    .map_err(|e| format!("read {}: {e}", ep.display()))?;
                Some(parse_extra_fields_map(&etxt)?)
            }
            _ => None,
        };
        let mut list = parse_css_json5_with_extra_fields(&txt, extra_map.as_ref())?;
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list.dedup_by(|a, b| a.id == b.id);
        list
    } else {
        ingest_spec(kind, &txt)?
    };
    let count = facts.len();
    Ok((count, render_facts_json(&facts)))
}

/// Pure-Rust cross-engine CSS invalidation audit comparing Blink `buildop.facts.v1`
/// against Gecko Stylo longhands + shorthands `buildop.facts.v1`.
pub fn cross_engine_css_audit(
    blink_json: &str,
    gecko_long_json: &str,
    gecko_short_json: &str,
) -> Result<(usize, usize, usize, String), String> {
    let blink_root = parse_json(blink_json).map_err(|e| format!("blink facts json: {e}"))?;
    let gl_root = parse_json(gecko_long_json).map_err(|e| format!("gecko longhands json: {e}"))?;
    let gs_root = parse_json(gecko_short_json).map_err(|e| format!("gecko shorthands json: {e}"))?;

    let mut b_map: BTreeMap<&str, &str> = BTreeMap::new();
    if let Some(JsonVal::Arr(arr)) = blink_root.get("facts") {
        for f in arr {
            if let (Some(id), Some(cc)) = (jstr(f, "id"), jstr(f, "cost_class")) {
                let key = id.strip_prefix("blink.css.").unwrap_or(id);
                b_map.insert(key, cc);
            }
        }
    }
    let mut g_map: BTreeMap<&str, &str> = BTreeMap::new();
    for root in [&gl_root, &gs_root] {
        if let Some(JsonVal::Arr(arr)) = root.get("facts") {
            for f in arr {
                if let (Some(id), Some(cc)) = (jstr(f, "id"), jstr(f, "cost_class")) {
                    let key = id.strip_prefix("gecko.css.").unwrap_or(id);
                    g_map.insert(key, cc);
                }
            }
        }
    }

    let mut shared = 0usize;
    let mut agree = 0usize;
    let mut gecko_unspec = 0usize;
    let mut disagree: Vec<(&str, &str, &str)> = Vec::new();
    for (&name, &bc) in &b_map {
        let Some(&gc) = g_map.get(name) else {
            continue;
        };
        shared += 1;
        if gc == "unspecified" {
            gecko_unspec += 1;
        } else if bc == gc {
            agree += 1;
        } else {
            disagree.push((name, bc, gc));
        }
    }
    let compared = agree + disagree.len();
    let pct_x100 = if compared == 0 {
        0usize
    } else {
        (agree * 10_000 + compared / 2) / compared
    };

    let mut out = String::with_capacity(512 + disagree.len() * 88);
    out.push_str("{\n  \"schema\": \"buildop.cross_engine_invalidation_audit.v1\",\n");
    out.push_str("  \"license\": \"LicenseRef-DanielWhite-Mandatory-Attribution-1.0\",\n");
    out.push_str("  \"attribution_url\": \"https://github.com/1337farm/licensing\",\n");
    out.push_str("  \"counts\": {\n");
    let _ = writeln!(out, "    \"shared_properties\": {shared},");
    let _ = writeln!(out, "    \"compared_both_classified\": {compared},");
    let _ = writeln!(out, "    \"agree\": {agree},");
    let _ = writeln!(out, "    \"disagree\": {},", disagree.len());
    let _ = writeln!(out, "    \"gecko_unspecified\": {gecko_unspec},");
    let _ = writeln!(out, "    \"agreement_pct\": {}.{:02}", pct_x100 / 100, pct_x100 % 100);
    out.push_str("  },\n  \"disagreements\": [\n");
    for (idx, (name, bc, gc)) in disagree.iter().enumerate() {
        let comma = if idx + 1 < disagree.len() { "," } else { "" };
        out.push_str("    {\"property\": \"");
        push_json_esc(&mut out, name);
        out.push_str("\", \"blink\": \"");
        push_json_esc(&mut out, bc);
        out.push_str("\", \"gecko\": \"");
        push_json_esc(&mut out, gc);
        out.push_str("\"}");
        out.push_str(comma);
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    Ok((shared, agree, disagree.len(), out))
}
