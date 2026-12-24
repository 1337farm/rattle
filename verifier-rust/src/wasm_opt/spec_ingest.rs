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
    GeckoDescriptorToml,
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
            "gecko-descriptor-toml" => Ok(Self::GeckoDescriptorToml),
            "mdn-units" => Ok(Self::MdnUnitsJson),
            other => Err(format!(
                "unknown spec kind `{other}` (expected idl|css-json5|pdl|at-rule-names|webref-css|webkit-css|gecko-stylo-toml|gecko-descriptor-toml|mdn-units)"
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
            Self::GeckoDescriptorToml => "gecko-descriptor-toml",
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
        SpecKind::GeckoDescriptorToml => parse_gecko_descriptor_toml(input)?,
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

/// Summarizes a collection of `buildop.facts.v1` JSON files into a deterministic
/// `buildop.specs_summary.v1` JSON report (zero external crates, zero panics).
pub fn buildop_specs_summary(specs: &[(&str, &str)]) -> (usize, usize, String) {
    let mut total_facts = 0usize;
    let mut total_classified = 0usize;
    let mut total_unspec = 0usize;
    let mut total_reflow = 0usize;
    let mut total_paint = 0usize;
    let mut total_comp = 0usize;
    let mut total_novis = 0usize;
    let mut total_desc = 0usize;
    let mut total_other = 0usize;
    let mut counted_specs = 0usize;

    let mut rows = String::with_capacity(specs.len() * 192);
    for (file_name, text) in specs {
        let mut facts = 0usize;
        let mut reflow = 0usize;
        let mut paint = 0usize;
        let mut comp = 0usize;
        let mut novis = 0usize;
        let mut desc = 0usize;
        let mut unspec = 0usize;
        let mut other = 0usize;

        let mut cursor = 0usize;
        while let Some(rel) = text.get(cursor..).and_then(|s| s.find("\"cost_class\"")) {
            let after_key = cursor + rel + 12;
            let Some(rest) = text.get(after_key..) else { break };
            let Some(colon) = rest.find(':') else { break };
            let Some(val_start_rel) = rest.get(colon + 1..).and_then(|r| r.find('"')) else { break };
            let val_start = after_key + colon + 1 + val_start_rel + 1;
            let Some(val_end_rel) = text.get(val_start..).and_then(|r| r.find('"')) else { break };
            let val = &text[val_start..val_start + val_end_rel];
            facts += 1;
            match val {
                "forced_reflow" => reflow += 1,
                "paint_invalidation" => paint += 1,
                "compositor_thread" => comp += 1,
                "no_visual_diff" => novis += 1,
                "descriptor_only" => desc += 1,
                "unspecified" => unspec += 1,
                _ => other += 1,
            }
            cursor = val_start + val_end_rel + 1;
        }
        if facts == 0 {
            continue;
        }
        if counted_specs > 0 {
            rows.push_str(",\n");
        }
        let classified = facts - unspec;
        counted_specs += 1;
        total_facts += facts;
        total_classified += classified;
        total_unspec += unspec;
        total_reflow += reflow;
        total_paint += paint;
        total_comp += comp;
        total_novis += novis;
        total_desc += desc;
        total_other += other;

        rows.push_str("    {\"file\": \"");
        push_json_esc(&mut rows, file_name);
        let _ = write!(
            rows,
            "\", \"facts\": {facts}, \"classified\": {classified}, \"unspecified\": {unspec}, \"forced_reflow\": {reflow}, \"paint_invalidation\": {paint}, \"compositor_thread\": {comp}, \"no_visual_diff\": {novis}, \"descriptor_only\": {desc}, \"other\": {other}}}"
        );
    }

    let mut out = String::with_capacity(512 + rows.len());
    out.push_str("{\n  \"schema\": \"buildop.specs_summary.v1\",\n");
    out.push_str("  \"license\": \"LicenseRef-DanielWhite-Mandatory-Attribution-1.0\",\n");
    out.push_str("  \"attribution_url\": \"https://github.com/1337farm/licensing\",\n");
    out.push_str("  \"totals\": {\n");
    let _ = writeln!(out, "    \"specs\": {counted_specs},");
    let _ = writeln!(out, "    \"facts\": {total_facts},");
    let _ = writeln!(out, "    \"classified\": {total_classified},");
    let _ = writeln!(out, "    \"unspecified\": {total_unspec},");
    let _ = writeln!(out, "    \"forced_reflow\": {total_reflow},");
    let _ = writeln!(out, "    \"paint_invalidation\": {total_paint},");
    let _ = writeln!(out, "    \"compositor_thread\": {total_comp},");
    let _ = writeln!(out, "    \"no_visual_diff\": {total_novis},");
    let _ = writeln!(out, "    \"descriptor_only\": {total_desc},");
    let _ = writeln!(out, "    \"other\": {total_other}");
    out.push_str("  },\n  \"specs\": [\n");
    out.push_str(&rows);
    if !rows.is_empty() {
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    (counted_specs, total_facts, out)
}

fn parse_gecko_descriptor_toml(input: &str) -> Result<Vec<IngestedFact>, String> {
    let mut raw = parse_gecko_stylo_toml(input)?;
    for f in &mut raw {
        f.cost_class = "descriptor_only".to_owned();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in f.id.bytes().chain(std::iter::once(b'|')).chain(f.status.bytes()).chain(std::iter::once(b'|')).chain(f.since.bytes()).chain(std::iter::once(b'|')).chain(f.cost_class.bytes()) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        let mut hx = String::with_capacity(16); let _ = write!(hx, "{h:016x}"); f.semantic_hash = hx;
    }
    Ok(raw)
}

fn extract_fact_cost_map<'a>(facts_json: &'a str, prefix: &str) -> BTreeMap<&'a str, &'a str> {
    let mut map = BTreeMap::new();
    let mut cursor = 0usize;
    while let Some(rel) = facts_json.get(cursor..).and_then(|s| s.find("\"id\"")) {
        let after_id = cursor + rel + 4;
        let Some(r1) = facts_json.get(after_id..) else { break };
        let Some(c1) = r1.find(':') else { break };
        let Some(q1) = r1.get(c1 + 1..).and_then(|x| x.find('"')) else { break };
        let id_start = after_id + c1 + 1 + q1 + 1;
        let Some(id_end_rel) = facts_json.get(id_start..).and_then(|x| x.find('"')) else { break };
        let id_val = &facts_json[id_start..id_start + id_end_rel];
        let next_pos = id_start + id_end_rel + 1;
        let Some(cost_rel) = facts_json.get(next_pos..).and_then(|x| x.find("\"cost_class\"")) else { break };
        let after_cost = next_pos + cost_rel + 12;
        let Some(r2) = facts_json.get(after_cost..) else { break };
        let Some(c2) = r2.find(':') else { break };
        let Some(q2) = r2.get(c2 + 1..).and_then(|x| x.find('"')) else { break };
        let cs = after_cost + c2 + 1 + q2 + 1;
        let Some(ce_rel) = facts_json.get(cs..).and_then(|x| x.find('"')) else { break };
        let cost_val = &facts_json[cs..cs + ce_rel];
        if let Some(short) = id_val.strip_prefix(prefix) {
            map.insert(short, cost_val);
        }
        cursor = cs + ce_rel + 1;
    }
    map
}

fn eq_snake_ci(toml_name: &str, snake_id: &str) -> bool {
    let mut tb = toml_name.trim_start_matches('-').bytes();
    let mut sb = snake_id.bytes();
    loop {
        match (tb.next(), sb.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) => {
                let na = if a == b'-' { b'_' } else { a.to_ascii_lowercase() };
                if na != b {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Propagates worst-case (sound upper-bound) invalidation `cost_class` from Gecko
/// longhands (`gecko-longhands.spec.json`) onto shorthands using `sub_properties`
/// declared directly in `shorthands.toml` (zero loop allocations).
pub fn propagate_gecko_shorthand_costs(
    shorthands_toml: &str,
    gecko_longhands_json: &str,
) -> Result<(usize, usize, String), String> {
    let longhand_costs = extract_fact_cost_map(gecko_longhands_json, "gecko.css.");
    let raw = parse_gecko_stylo_toml(shorthands_toml)?;

    // Zero-allocation pass: record (raw_toml_section_name, raw_array_slice_range)
    let mut sub_ranges: Vec<(&str, &str)> = Vec::new();
    let mut cur_name: Option<&str> = None;
    let mut in_subtable = false;
    let mut arr_start: Option<usize> = None;
    let mut offset = 0usize;

    for raw_line in shorthands_toml.split('\n') {
        let line_start = offset;
        offset += raw_line.len() + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(a_start) = arr_start {
            if let Some(close_rel) = raw_line.find(']') {
                let a_end = line_start + close_rel;
                if let (Some(name), Some(slice)) = (cur_name, shorthands_toml.get(a_start..a_end)) {
                    sub_ranges.push((name, slice));
                }
                arr_start = None;
            }
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let inner = line[1..line.len() - 1].trim().trim_matches('"');
            if inner.contains('.') {
                in_subtable = true;
                continue;
            }
            in_subtable = false;
            cur_name = Some(inner);
            continue;
        }
        if in_subtable || cur_name.is_none() {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == "sub_properties" {
                let val = v.trim();
                if let Some(open_rel) = raw_line.find('[') {
                    let after_open = line_start + open_rel + 1;
                    if let Some(close_rel) = raw_line.get(open_rel + 1..).and_then(|r| r.find(']')) {
                        let a_end = after_open + close_rel;
                        if let (Some(name), Some(slice)) = (cur_name, shorthands_toml.get(after_open..a_end)) {
                            sub_ranges.push((name, slice));
                        }
                    } else if val.contains('[') {
                        arr_start = Some(after_open);
                    }
                }
            }
        }
    }

    let mut propagated = 0usize;
    let mut map: BTreeMap<String, IngestedFact> = BTreeMap::new();
    for mut f in raw {
        let mut chosen: Option<&'static str> = None;
        if f.cost_class == "unspecified" {
            let short_key = f.id.strip_prefix("gecko.css.").unwrap_or(&f.id);
            if let Some(&(_, slice)) = sub_ranges.iter().find(|(n, _)| eq_snake_ci(n, short_key)) {
                let mut best_rank = 0u8;
                for tok in slice.split(',') {
                    let cleaned = tok.trim().trim_matches('"').trim_matches('\'');
                    if cleaned.is_empty() {
                        continue;
                    }
                    if let Some((_, &c)) = longhand_costs.iter().find(|(k, _)| eq_snake_ci(cleaned, k)) {
                        let norm = match c {
                            "forced_reflow" => Some("forced_reflow"),
                            "paint_invalidation" => Some("paint_invalidation"),
                            "compositor_thread" => Some("compositor_thread"),
                            "no_visual_diff" => Some("no_visual_diff"),
                            "descriptor_only" => Some("descriptor_only"),
                            _ => None,
                        };
                        if let Some(n) = norm {
                            let r = css_cost_rank(n);
                            if chosen.is_none() || r > best_rank {
                                chosen = Some(n);
                                best_rank = r;
                            }
                        }
                    }
                }
            }
        }
        if let Some(c) = chosen {
            f.cost_class = c.to_owned();
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in f.id.bytes().chain(std::iter::once(b'|')).chain(f.status.bytes()).chain(std::iter::once(b'|')).chain(f.since.bytes()).chain(std::iter::once(b'|')).chain(f.cost_class.bytes()) {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            let mut hx = String::with_capacity(16); let _ = write!(hx, "{h:016x}"); f.semantic_hash = hx;
            propagated += 1;
        }
        let key = std::mem::take(&mut f.id);
        let mut owned = f;
        owned.id.push_str(&key);
        map.insert(key, owned);
    }
    let ordered: Vec<IngestedFact> = map.into_values().collect();
    let total = ordered.len();
    Ok((total, propagated, render_facts_json(&ordered)))
}

fn envelope_tier(cost: &str) -> &'static str {
    match cost {
        "forced_reflow" => "forced_reflow",
        "paint_invalidation" => "paint_invalidation",
        "compositor_thread" => "compositor_thread",
        "no_visual_diff" => "no_visual_diff",
        "descriptor_only" => "descriptor_only",
        _ => "unspecified",
    }
}

/// Computes the sound worst-case cross-engine CSS invalidation envelope
/// (`max(blink, gecko)` over the invalidation cost lattice) across Blink,
/// Gecko longhands, and Gecko shorthands. Zero external crates, zero loop clones.
pub fn cross_engine_envelope(
    blink_json: &str,
    gecko_longhands_json: &str,
    gecko_shorthands_json: &str,
) -> Result<(usize, usize, usize, String), String> {
    let blink_map = extract_fact_cost_map(blink_json, "blink.css.");
    let gl_map = extract_fact_cost_map(gecko_longhands_json, "gecko.css.");
    let gs_map = extract_fact_cost_map(gecko_shorthands_json, "gecko.css.");

    let mut union: BTreeMap<&str, (Option<&str>, Option<&str>)> = BTreeMap::new();
    for (&k, &v) in &blink_map {
        union.entry(k).or_insert((None, None)).0 = Some(v);
    }
    for (&k, &v) in &gl_map {
        union.entry(k).or_insert((None, None)).1 = Some(v);
    }
    for (&k, &v) in &gs_map {
        union.entry(k).or_insert((None, None)).1 = Some(v);
    }

    let mut both_agree = 0usize;
    let mut blink_stricter = 0usize;
    let mut gecko_stricter = 0usize;
    let mut blink_only = 0usize;
    let mut gecko_only = 0usize;
    let mut env_reflow = 0usize;
    let mut env_paint = 0usize;
    let mut env_comp = 0usize;
    let mut env_novis = 0usize;
    let mut env_desc = 0usize;

    let mut rows = String::with_capacity(union.len() * 112);
    let mut first = true;
    for (&prop, &(b_opt, g_opt)) in &union {
        let (env, source) = match (b_opt, g_opt) {
            (Some(b), Some(g)) => {
                let bt = envelope_tier(b);
                let gt = envelope_tier(g);
                let br = css_cost_rank(bt);
                let gr = css_cost_rank(gt);
                if bt == gt {
                    both_agree += 1;
                    (bt, "both_agree")
                } else if br > gr {
                    blink_stricter += 1;
                    (bt, "blink_stricter")
                } else {
                    gecko_stricter += 1;
                    (gt, "gecko_stricter")
                }
            }
            (Some(b), None) => {
                blink_only += 1;
                (envelope_tier(b), "blink_only")
            }
            (None, Some(g)) => {
                gecko_only += 1;
                (envelope_tier(g), "gecko_only")
            }
            (None, None) => continue,
        };
        match env {
            "forced_reflow" => env_reflow += 1,
            "paint_invalidation" => env_paint += 1,
            "compositor_thread" => env_comp += 1,
            "no_visual_diff" => env_novis += 1,
            "descriptor_only" => env_desc += 1,
            _ => {}
        }
        if !first {
            rows.push_str(",\n");
        }
        first = false;
        rows.push_str("    {\"property\": \"");
        push_json_esc(&mut rows, prop);
        rows.push_str("\", \"envelope\": \"");
        rows.push_str(env);
        rows.push_str("\", \"source\": \"");
        rows.push_str(source);
        rows.push_str("\"");
        if let Some(b) = b_opt {
            rows.push_str(", \"blink\": \"");
            push_json_esc(&mut rows, b);
            rows.push('"');
        }
        if let Some(g) = g_opt {
            rows.push_str(", \"gecko\": \"");
            push_json_esc(&mut rows, g);
            rows.push('"');
        }
        rows.push('}');
    }

    let total = union.len();
    let mut out = String::with_capacity(640 + rows.len());
    out.push_str("{\n  \"schema\": \"buildop.cross_engine_envelope.v1\",\n");
    out.push_str("  \"license\": \"LicenseRef-DanielWhite-Mandatory-Attribution-1.0\",\n");
    out.push_str("  \"attribution_url\": \"https://github.com/1337farm/licensing\",\n");
    out.push_str("  \"lattice\": \"forced_reflow(4) > paint_invalidation(3) > compositor_thread(2) > no_visual_diff(1) > descriptor_only(0)\",\n");
    out.push_str("  \"counts\": {\n");
    let _ = writeln!(out, "    \"union_properties\": {total},");
    let _ = writeln!(out, "    \"both_agree\": {both_agree},");
    let _ = writeln!(out, "    \"blink_stricter\": {blink_stricter},");
    let _ = writeln!(out, "    \"gecko_stricter\": {gecko_stricter},");
    let _ = writeln!(out, "    \"blink_only\": {blink_only},");
    let _ = writeln!(out, "    \"gecko_only\": {gecko_only},");
    let _ = writeln!(out, "    \"envelope_forced_reflow\": {env_reflow},");
    let _ = writeln!(out, "    \"envelope_paint_invalidation\": {env_paint},");
    let _ = writeln!(out, "    \"envelope_compositor_thread\": {env_comp},");
    let _ = writeln!(out, "    \"envelope_no_visual_diff\": {env_novis},");
    let _ = writeln!(out, "    \"envelope_descriptor_only\": {env_desc}");
    out.push_str("  },\n  \"properties\": [\n");
    out.push_str(&rows);
    if !rows.is_empty() {
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    Ok((total, blink_stricter, gecko_stricter, out))
}

fn extract_gecko_stricter_props<'a>(envelope_json: &'a str) -> Vec<(&'a str, &'a str, &'a str)> {
    let mut out = Vec::new();
    for line in envelope_json.lines() {
        if !line.contains("\"source\": \"gecko_stricter\"") {
            continue;
        }
        let Some(prop) = json_str_field(line, "\"property\"") else { continue };
        let Some(blink) = json_str_field(line, "\"blink\"") else { continue };
        let Some(gecko) = json_str_field(line, "\"gecko\"") else { continue };
        out.push((prop, blink, gecko));
    }
    out
}

fn json_str_field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pos = line.find(key)?;
    let rest = line.get(pos + key.len()..)?;
    let colon = rest.find(':')?;
    let after_colon = rest.get(colon + 1..)?;
    let q1 = after_colon.find('"')?;
    let val_start = after_colon.get(q1 + 1..)?;
    let q2 = val_start.find('"')?;
    val_start.get(..q2)
}

fn line_matches_css_prop_ctx(
    line: &str,
    in_css: bool,
    snake_prop: &str,
    kebab_buf: &mut String,
    camel_buf: &mut String,
) -> Option<&'static str> {
    kebab_buf.clear();
    camel_buf.clear();
    let mut upper_next = false;
    for ch in snake_prop.chars() {
        if ch == '_' {
            kebab_buf.push('-');
            upper_next = true;
        } else {
            kebab_buf.push(ch);
            if upper_next {
                camel_buf.push(ch.to_ascii_uppercase());
                upper_next = false;
            } else {
                camel_buf.push(ch);
            }
        }
    }
    kebab_buf.push(':');

    let is_inline_attr = line.contains("style=\"") || line.contains("style='");
    if in_css || is_inline_attr {
        let mut from = 0usize;
        while let Some(rel) = line.get(from..).and_then(|r| r.find(kebab_buf.as_str())) {
            let pos = from + rel;
            let prev = pos.checked_sub(1).and_then(|i| line.as_bytes().get(i)).copied();
            let boundary_ok =
                !matches!(prev, Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_'));
            if boundary_ok {
                return Some(if is_inline_attr && !in_css {
                    "inline_style"
                } else {
                    "static_css"
                });
            }
            from = pos + kebab_buf.len();
        }
    }
    if !in_css {
        // Direct JS DOM mutation: `el.style.<camelProp>`
        let mut from = 0usize;
        while let Some(rel) = line.get(from..).and_then(|r| r.find("style.")) {
            let prop_start = from + rel + 6;
            if let Some(rest) = line.get(prop_start..) {
                if rest.starts_with(camel_buf.as_str()) {
                    let after = rest.as_bytes().get(camel_buf.len()).copied();
                    if matches!(after, Some(b' ' | b'=' | b':' | b';' | b')' | b'\t')) {
                        return Some("dom_mutation");
                    }
                }
                if rest.starts_with("cssText") {
                    let mut cfrom = 0usize;
                    while let Some(crel) = rest.get(cfrom..).and_then(|r| r.find(kebab_buf.as_str())) {
                        let cpos = cfrom + crel;
                        let prev = cpos.checked_sub(1).and_then(|i| rest.as_bytes().get(i)).copied();
                        if !matches!(prev, Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_')) {
                            return Some("dom_mutation");
                        }
                        cfrom = cpos + kebab_buf.len();
                    }
                }
            }
            from = prop_start;
        }
    }
    None
}

fn classify_trap_severity(context: &str, gecko: &str, prop: &str) -> &'static str {
    let is_reflow = gecko == "forced_reflow";
    match context {
        "dom_mutation" | "animation" => {
            if is_reflow { "high" } else { "medium" }
        }
        "inline_style" => {
            if is_reflow { "medium" } else { "low" }
        }
        _ => {
            if is_reflow && matches!(prop, "backdrop_filter" | "filter" | "box_shadow") {
                "medium"
            } else {
                "low"
            }
        }
    }
}

fn severity_rank(sev: &str) -> u8 {
    match sev {
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

/// Scans source files (`.html`, `.css`, `.js`, `.mjs`, `.ts`) for references to
/// CSS properties where Gecko invalidation is strictly more expensive than Blink
/// according to `buildop.cross_engine_envelope.v1`.
/// Context-aware with severity classification (`high` / `medium` / `low`).
pub fn audit_css_envelope_sources(
    files: &[(&str, &str)],
    envelope_json: &str,
) -> (usize, usize, String) {
    audit_css_envelope_sources_min_sev(files, envelope_json, "low")
}

/// Same as `audit_css_envelope_sources`, filtering findings to `>= min_severity` (`low|medium|high`).
pub fn audit_css_envelope_sources_min_sev(
    files: &[(&str, &str)],
    envelope_json: &str,
    min_severity: &str,
) -> (usize, usize, String) {
    let min_rank = severity_rank(min_severity);
    let traps = extract_gecko_stricter_props(envelope_json);
    let mut hits = 0usize;
    let mut sev_high = 0usize;
    let mut sev_med = 0usize;
    let mut sev_low = 0usize;
    let mut rows = String::with_capacity(512);
    let mut kebab_buf = String::with_capacity(48);
    let mut camel_buf = String::with_capacity(48);

    for &(fname, content) in files {
        let is_html = fname.ends_with(".html") || fname.ends_with(".htm");
        let is_css = fname.ends_with(".css");
        let mut in_style_tag = false;
        let mut keyframe_depth: i32 = 0;

        for (line_idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if is_html && trimmed.contains("<style") && !trimmed.contains("</style") {
                in_style_tag = true;
            }
            let in_css = is_css || (is_html && in_style_tag);
            if in_css {
                if trimmed.starts_with("@keyframes") {
                    keyframe_depth = 1;
                    for b in trimmed.bytes() {
                        if b == b'{' { keyframe_depth += 1; }
                        if b == b'}' { keyframe_depth -= 1; }
                    }
                    if keyframe_depth > 1 { keyframe_depth -= 1; }
                } else if keyframe_depth > 0 {
                    for b in trimmed.bytes() {
                        if b == b'{' { keyframe_depth += 1; }
                        if b == b'}' { keyframe_depth -= 1; }
                    }
                    if keyframe_depth < 0 { keyframe_depth = 0; }
                }
            } else {
                keyframe_depth = 0;
            }

            let skip = trimmed.starts_with("//")
                || trimmed.starts_with("/*")
                || trimmed.starts_with('*')
                || trimmed.starts_with("<!--");
            if !skip {
                let is_anim = in_css && (keyframe_depth > 0 || trimmed.contains("transition:"));
                for &(prop, blink, gecko) in &traps {
                    if let Some(raw_ctx) =
                        line_matches_css_prop_ctx(trimmed, in_css, prop, &mut kebab_buf, &mut camel_buf)
                    {
                        let ctx = if raw_ctx == "static_css" && is_anim {
                            "animation"
                        } else {
                            raw_ctx
                        };
                        let sev = classify_trap_severity(ctx, gecko, prop);
                        if severity_rank(sev) < min_rank {
                            continue;
                        }
                        match sev {
                            "high" => sev_high += 1,
                            "medium" => sev_med += 1,
                            _ => sev_low += 1,
                        }
                        if hits > 0 {
                            rows.push_str(",\n");
                        }
                        hits += 1;
                        rows.push_str("    {\"file\": \"");
                        push_json_esc(&mut rows, fname);
                        let _ = write!(rows, "\", \"line\": {}, \"severity\": \"", line_idx + 1);
                        rows.push_str(sev);
                        rows.push_str("\", \"context\": \"");
                        rows.push_str(ctx);
                        rows.push_str("\", \"property\": \"");
                        push_json_esc(&mut rows, prop);
                        rows.push_str("\", \"blink\": \"");
                        push_json_esc(&mut rows, blink);
                        rows.push_str("\", \"gecko\": \"");
                        push_json_esc(&mut rows, gecko);
                        rows.push_str("\"}");
                    }
                }
            }
            if is_html && trimmed.contains("</style") {
                in_style_tag = false;
                keyframe_depth = 0;
            }
        }
    }

    let mut out = String::with_capacity(640 + rows.len());
    out.push_str("{\n  \"schema\": \"buildop.css_envelope_audit.v1\",\n");
    out.push_str("  \"license\": \"LicenseRef-DanielWhite-Mandatory-Attribution-1.0\",\n");
    out.push_str("  \"attribution_url\": \"https://github.com/1337farm/licensing\",\n");
    let _ = writeln!(out, "  \"files_scanned\": {},", files.len());
    let _ = writeln!(out, "  \"trap_rules\": {},", traps.len());
    let _ = writeln!(out, "  \"min_severity\": \"{min_severity}\",");
    let _ = writeln!(out, "  \"hits\": {hits},");
    let _ = writeln!(out, "  \"high\": {sev_high},");
    let _ = writeln!(out, "  \"medium\": {sev_med},");
    let _ = writeln!(out, "  \"low\": {sev_low},");
    out.push_str("  \"findings\": [\n");
    out.push_str(&rows);
    if !rows.is_empty() {
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    (files.len(), hits, out)
}

fn sev_to_sarif_level(sev: &str) -> &'static str {
    match sev {
        "high" => "error",
        "medium" => "warning",
        _ => "note",
    }
}

/// Emits a deterministic SARIF 2.1.0 report (`$schema` + `runs[0].results`) for
/// `audit_css_envelope_sources_min_sev`, ready for GitHub Code Scanning / VS Code.
/// Zero external crates, zero panics, zero loop clones.
pub fn audit_css_envelope_sources_sarif(
    files: &[(&str, &str)],
    envelope_json: &str,
    min_severity: &str,
) -> (usize, usize, String) {
    let (scanned, hits, raw_json) = audit_css_envelope_sources_min_sev(files, envelope_json, min_severity);
    let mut results = String::with_capacity(hits * 220 + 64);
    let mut rules = String::with_capacity(256);
    let mut seen_rules: BTreeSet<&str> = BTreeSet::new();
    let mut first = true;
    let mut first_rule = true;
    for line in raw_json.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("{\"file\":") {
            continue;
        }
        let Some(file) = json_str_field(trimmed, "\"file\"") else { continue };
        let Some(sev) = json_str_field(trimmed, "\"severity\"") else { continue };
        let Some(ctx) = json_str_field(trimmed, "\"context\"") else { continue };
        let Some(prop) = json_str_field(trimmed, "\"property\"") else { continue };
        let Some(blink) = json_str_field(trimmed, "\"blink\"") else { continue };
        let Some(gecko) = json_str_field(trimmed, "\"gecko\"") else { continue };
        let line_no: usize = trimmed
            .find("\"line\": ")
            .and_then(|i| trimmed.get(i + 8..))
            .and_then(|r| r.split(',').next())
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(1);
        if !first {
            results.push_str(",\n");
        }
        first = false;
        let level = sev_to_sarif_level(sev);
        if seen_rules.insert(prop) {
            if !first_rule {
                rules.push_str(",\n");
            }
            first_rule = false;
            rules.push_str("            {\"id\": \"buildop/css-gecko-stricter/");
            push_json_esc(&mut rules, prop);
            rules.push_str("\", \"shortDescription\": {\"text\": \"Gecko invalidation stricter than Blink for `");
            push_json_esc(&mut rules, prop);
            rules.push_str("`\"}, \"defaultConfiguration\": {\"level\": \"");
            rules.push_str(level);
            rules.push_str("\"}}");
        }
        results.push_str("        {\"ruleId\": \"buildop/css-gecko-stricter/");
        push_json_esc(&mut results, prop);
        results.push_str("\", \"level\": \"");
        results.push_str(level);
        results.push_str("\", \"message\": {\"text\": \"CSS property `");
        push_json_esc(&mut results, prop);
        results.push_str("` (");
        push_json_esc(&mut results, ctx);
        results.push_str(") is `");
        push_json_esc(&mut results, blink);
        results.push_str("` in Blink but `");
        push_json_esc(&mut results, gecko);
        results.push_str("` in Gecko Stylo.\"}, \"locations\": [{\"physicalLocation\": {\"artifactLocation\": {\"uri\": \"");
        push_json_esc(&mut results, file);
        results.push_str("\"}, \"region\": {\"startLine\": "); let _ = write!(results, "{line_no}"); results.push_str("}}}]}" );
    }

    let mut out = String::with_capacity(512 + results.len());
    out.push_str("{\n  \"version\": \"2.1.0\",\n");
    out.push_str("  \"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\",\n");
    out.push_str("  \"runs\": [\n    {\n      \"tool\": {\n        \"driver\": {\n");
    out.push_str("          \"name\": \"rattle_wasm_opt\",\n");
    out.push_str("          \"informationUri\": \"https://github.com/1337farm/rattle\",\n");
    out.push_str("          \"rules\": [\n");
    out.push_str(&rules);
    if !rules.is_empty() {
        out.push('\n');
    }
    out.push_str("          ]\n        }\n      },\n      \"results\": [\n");
    out.push_str(&results);
    if !results.is_empty() {
        out.push('\n');
    }
    out.push_str("      ]\n    }\n  ]\n}\n");
    (scanned, hits, out)
}

/// Computes a 4-way cross-engine CSS property coverage matrix across Blink, Gecko
/// (longhands + shorthands), WebKit, and W3C `webref`. Zero external crates, zero loop clones.
pub fn css_coverage_matrix(
    blink_json: &str,
    gecko_longhands_json: &str,
    gecko_shorthands_json: &str,
    webkit_json: &str,
    webref_json: &str,
) -> (usize, usize, String) {
    let b_map = extract_fact_cost_map(blink_json, "blink.css.");
    let gl_map = extract_fact_cost_map(gecko_longhands_json, "gecko.css.");
    let gs_map = extract_fact_cost_map(gecko_shorthands_json, "gecko.css.");
    let wk_map = extract_fact_cost_map(webkit_json, "webkit.css.");
    let wr_map = extract_fact_cost_map(webref_json, "css.prop.");

    // Bitmask: 1=Blink, 2=Gecko, 4=WebKit, 8=W3C webref
    let mut union: BTreeMap<&str, u8> = BTreeMap::new();
    for &k in b_map.keys() { *union.entry(k).or_insert(0) |= 1; }
    for &k in gl_map.keys() { *union.entry(k).or_insert(0) |= 2; }
    for &k in gs_map.keys() { *union.entry(k).or_insert(0) |= 2; }
    for &k in wk_map.keys() { *union.entry(k).or_insert(0) |= 4; }
    for &k in wr_map.keys() { *union.entry(k).or_insert(0) |= 8; }

    let mut blink_n = 0usize;
    let mut gecko_n = 0usize;
    let mut webkit_n = 0usize;
    let mut webref_n = 0usize;
    let mut all_four = 0usize;
    let mut all_three_engines = 0usize;
    let mut w3c_not_in_blink = 0usize;
    let mut webkit_only = 0usize;
    let mut gecko_only = 0usize;
    let mut blink_only = 0usize;
    let mut webref_only = 0usize;

    let mut gaps = String::with_capacity(1024);
    let mut first_gap = true;
    for (&prop, &mask) in &union {
        if mask & 1 != 0 { blink_n += 1; }
        if mask & 2 != 0 { gecko_n += 1; }
        if mask & 4 != 0 { webkit_n += 1; }
        if mask & 8 != 0 { webref_n += 1; }
        if mask == 0b1111 { all_four += 1; }
        if (mask & 0b0111) == 0b0111 { all_three_engines += 1; }
        if (mask & 8 != 0) && (mask & 1 == 0) { w3c_not_in_blink += 1; }
        match mask {
            1 => blink_only += 1,
            2 => gecko_only += 1,
            4 => webkit_only += 1,
            8 => webref_only += 1,
            _ => {}
        }
        // Record properties in W3C webref that are missing from at least one engine
        if (mask & 8 != 0) && (mask & 0b0111) != 0b0111 {
            if !first_gap { gaps.push_str(",\n"); }
            first_gap = false;
            gaps.push_str("    {\"property\": \"");
            push_json_esc(&mut gaps, prop);
            let _ = write!(
                gaps,
                "\", \"blink\": {}, \"gecko\": {}, \"webkit\": {}}}",
                (mask & 1) != 0,
                (mask & 2) != 0,
                (mask & 4) != 0
            );
        }
    }

    let total = union.len();
    let mut out = String::with_capacity(768 + gaps.len());
    out.push_str("{\n  \"schema\": \"buildop.css_coverage_matrix.v1\",\n");
    out.push_str("  \"license\": \"LicenseRef-DanielWhite-Mandatory-Attribution-1.0\",\n");
    out.push_str("  \"attribution_url\": \"https://github.com/1337farm/licensing\",\n");
    out.push_str("  \"counts\": {\n");
    let _ = writeln!(out, "    \"union_properties\": {total},");
    let _ = writeln!(out, "    \"blink\": {blink_n},");
    let _ = writeln!(out, "    \"gecko\": {gecko_n},");
    let _ = writeln!(out, "    \"webkit\": {webkit_n},");
    let _ = writeln!(out, "    \"webref\": {webref_n},");
    let _ = writeln!(out, "    \"all_four\": {all_four},");
    let _ = writeln!(out, "    \"all_three_engines\": {all_three_engines},");
    let _ = writeln!(out, "    \"w3c_not_in_blink\": {w3c_not_in_blink},");
    let _ = writeln!(out, "    \"blink_only\": {blink_only},");
    let _ = writeln!(out, "    \"gecko_only\": {gecko_only},");
    let _ = writeln!(out, "    \"webkit_only\": {webkit_only},");
    let _ = writeln!(out, "    \"webref_only\": {webref_only}");
    out.push_str("  },\n  \"w3c_partial_engine_gaps\": [\n");
    out.push_str(&gaps);
    if !gaps.is_empty() {
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    (total, all_three_engines, out)
}

fn parse_json_usize_field(json: &str, key: &str) -> Option<usize> {
    let pos = json.find(key)?;
    let rest = json.get(pos + key.len()..)?;
    let colon = rest.find(':')?;
    let val = rest.get(colon + 1..)?.trim_start();
    let end = val.find(|c: char| !c.is_ascii_digit()).unwrap_or(val.len());
    val.get(..end)?.parse().ok()
}

/// Pure-Rust self-checking conformance gate over `buildop-registry/generated/`:
/// verifies mathematical invariants across `specs-summary.json`,
/// `cross-engine-invalidation-audit.json`, `cross-engine-envelope.json`,
/// and `css-coverage-matrix.json`. Zero external crates, zero panics.
pub fn conformance_check_generated(
    specs_summary_json: &str,
    audit_json: &str,
    envelope_json: &str,
    matrix_json: &str,
) -> Result<String, String> {
    let specs_total = parse_json_usize_field(specs_summary_json, "\"facts\"")
        .ok_or_else(|| "specs-summary.json missing totals.facts".to_owned())?;
    let specs_classified = parse_json_usize_field(specs_summary_json, "\"classified\"")
        .ok_or_else(|| "specs-summary.json missing totals.classified".to_owned())?;
    let specs_unspec = parse_json_usize_field(specs_summary_json, "\"unspecified\"")
        .ok_or_else(|| "specs-summary.json missing totals.unspecified".to_owned())?;
    if specs_unspec != 0 {
        return Err(format!("specs-summary has unspecified={specs_unspec} (expected 0)"));
    }
    if specs_classified != specs_total {
        return Err(format!("specs-summary classified={specs_classified} != facts={specs_total}"));
    }

    let shared = parse_json_usize_field(audit_json, "\"shared_properties\"")
        .ok_or_else(|| "audit missing shared_properties".to_owned())?;
    let compared = parse_json_usize_field(audit_json, "\"compared_both_classified\"")
        .ok_or_else(|| "audit missing compared_both_classified".to_owned())?;
    let agree = parse_json_usize_field(audit_json, "\"agree\"")
        .ok_or_else(|| "audit missing agree".to_owned())?;
    let disagree = parse_json_usize_field(audit_json, "\"disagree\"")
        .ok_or_else(|| "audit missing disagree".to_owned())?;
    if compared != shared {
        return Err(format!("audit compared={compared} != shared={shared}"));
    }
    if agree + disagree != shared {
        return Err(format!("audit agree({agree})+disagree({disagree}) != shared({shared})"));
    }

    let env_union = parse_json_usize_field(envelope_json, "\"union_properties\"")
        .ok_or_else(|| "envelope missing union_properties".to_owned())?;
    let env_agree = parse_json_usize_field(envelope_json, "\"both_agree\"")
        .ok_or_else(|| "envelope missing both_agree".to_owned())?;
    let env_b = parse_json_usize_field(envelope_json, "\"blink_stricter\"")
        .ok_or_else(|| "envelope missing blink_stricter".to_owned())?;
    let env_g = parse_json_usize_field(envelope_json, "\"gecko_stricter\"")
        .ok_or_else(|| "envelope missing gecko_stricter".to_owned())?;
    let env_bo = parse_json_usize_field(envelope_json, "\"blink_only\"")
        .ok_or_else(|| "envelope missing blink_only".to_owned())?;
    let env_go = parse_json_usize_field(envelope_json, "\"gecko_only\"")
        .ok_or_else(|| "envelope missing gecko_only".to_owned())?;
    if env_agree != agree {
        return Err(format!("envelope both_agree({env_agree}) != audit agree({agree})"));
    }
    if env_b + env_g != disagree {
        return Err(format!("envelope stricter sum({}+{}) != audit disagree({disagree})", env_b, env_g));
    }
    if env_agree + env_b + env_g + env_bo + env_go != env_union {
        return Err(format!("envelope partition sum != union_properties({env_union})"));
    }

    let m_union = parse_json_usize_field(matrix_json, "\"union_properties\"")
        .ok_or_else(|| "matrix missing union_properties".to_owned())?;
    let m_four = parse_json_usize_field(matrix_json, "\"all_four\"")
        .ok_or_else(|| "matrix missing all_four".to_owned())?;
    let m_three = parse_json_usize_field(matrix_json, "\"all_three_engines\"")
        .ok_or_else(|| "matrix missing all_three_engines".to_owned())?;
    if m_four > m_three || m_three > m_union {
        return Err(format!("matrix ordering violated: four={m_four} three={m_three} union={m_union}"));
    }

    let mut msg = String::with_capacity(192);
    let _ = write!(
        msg,
        "conformance-check: PASS (facts={specs_total} unspec=0 shared={shared} agree={agree} disagree={disagree} env_union={env_union} matrix_union={m_union} all_four={m_four})"
    );
    Ok(msg)
}
