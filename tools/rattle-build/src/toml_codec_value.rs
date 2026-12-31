//! Value, key-path, and string-escape helpers for `crate::toml_codec`.

use crate::error::{Error, Result};
use crate::toml_codec::TomlVal;
use std::collections::BTreeMap;

const MAX_TOML_DEPTH: usize = 128;

pub(crate) fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut esc = false;
    for (idx, b) in line.bytes().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'#' {
            return &line[..idx];
        }
    }
    line
}

pub(crate) fn split_eq(line: &str) -> Option<(&str, &str)> {
    let mut in_str = false;
    let mut esc = false;
    for (idx, b) in line.bytes().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'=' {
            return Some((&line[..idx], &line[idx + 1..]));
        }
    }
    None
}

fn parse_unicode_escape(hex: &str, expected_len: usize, line_no: usize) -> Result<char> {
    if hex.len() != expected_len || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Config(format!(
            "line {line_no}: invalid unicode escape `{hex}`"
        )));
    }
    let code = u32::from_str_radix(hex, 16)
        .map_err(|_| Error::Config(format!("line {line_no}: invalid unicode escape")))?;
    char::from_u32(code).ok_or_else(|| {
        Error::Config(format!("line {line_no}: invalid unicode scalar U+{code:X}"))
    })
}

fn parse_quoted_str(s: &str, line_no: usize) -> Result<String> {
    let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else {
        return Err(Error::Config(format!("line {line_no}: unterminated string")));
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('b') => out.push('\u{0008}'),
                Some('f') => out.push('\u{000c}'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(parse_unicode_escape(&hex, 4, line_no)?);
                }
                Some('U') => {
                    let hex: String = chars.by_ref().take(8).collect();
                    out.push(parse_unicode_escape(&hex, 8, line_no)?);
                }
                Some(other) => {
                    return Err(Error::Config(format!(
                        "line {line_no}: unsupported escape '\\{other}'"
                    )))
                }
                None => {
                    return Err(Error::Config(format!(
                        "line {line_no}: trailing backslash"
                    )))
                }
            }
        } else if c == '"' {
            return Err(Error::Config(format!(
                "line {line_no}: unescaped quote inside string"
            )));
        } else if (c as u32) < 0x20 || c == '\x7f' {
            return Err(Error::Config(format!(
                "line {line_no}: unescaped control char in string"
            )));
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

pub(crate) fn parse_key_path(s: &str, line_no: usize) -> Result<Vec<String>> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let mut esc = false;
    for b in s.chars() {
        if in_str {
            cur.push(b);
            if esc {
                esc = false;
            } else if b == '\\' {
                esc = true;
            } else if b == '"' {
                in_str = false;
            }
        } else if b == '"' {
            in_str = true;
            cur.push(b);
        } else if b == '.' {
            let seg = unquote_key(cur.trim(), line_no)?;
            parts.push(seg);
            cur.clear();
        } else {
            cur.push(b);
        }
    }
    if in_str {
        return Err(Error::Config(format!(
            "line {line_no}: unterminated quoted key"
        )));
    }
    let seg = unquote_key(cur.trim(), line_no)?;
    parts.push(seg);
    Ok(parts)
}

pub(crate) fn unquote_key(s: &str, line_no: usize) -> Result<String> {
    if s.starts_with('"') || s.ends_with('"') {
        return parse_quoted_str(s, line_no);
    }
    if s.is_empty() {
        return Err(Error::Config(format!("line {line_no}: empty key")));
    }
    Ok(s.to_string())
}

pub(crate) fn parse_value(s: &str, line_no: usize, depth: usize) -> Result<TomlVal> {
    if depth > MAX_TOML_DEPTH {
        return Err(Error::Config(format!(
            "line {line_no}: TOML nesting depth exceeded"
        )));
    }
    if s.starts_with('"') {
        return parse_quoted_str(s, line_no).map(TomlVal::Str);
    }
    if s == "true" {
        return Ok(TomlVal::Bool(true));
    }
    if s == "false" {
        return Ok(TomlVal::Bool(false));
    }
    if let Some(inner) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
        let mut items = Vec::new();
        for part in split_top_level(inner, ',') {
            let p = part.trim();
            if !p.is_empty() {
                items.push(parse_value(p, line_no, depth + 1)?);
            }
        }
        return Ok(TomlVal::Arr(items));
    }
    if let Some(inner) = s.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
        let mut tbl = BTreeMap::new();
        for part in split_top_level(inner, ',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            let Some((k, v)) = split_eq(p) else {
                return Err(Error::Config(format!(
                    "line {line_no}: invalid inline table entry `{p}`"
                )));
            };
            let key = unquote_key(k.trim(), line_no)?;
            if tbl.contains_key(&key) {
                return Err(Error::Config(format!(
                    "line {line_no}: duplicate inline table key `{key}`"
                )));
            }
            tbl.insert(key, parse_value(v.trim(), line_no, depth + 1)?);
        }
        return Ok(TomlVal::Table(tbl));
    }
    if !s.is_empty()
        && s.bytes().all(|b| b.is_ascii_digit() || b == b'_')
        && !s.starts_with('_')
        && !s.ends_with('_')
        && !s.contains("__")
    {
        let clean = s.replace('_', "");
        if clean.len() > 1 && clean.starts_with('0') {
            return Err(Error::Config(format!(
                "line {line_no}: leading zero in integer `{s}`"
            )));
        }
        return clean
            .parse::<u64>()
            .map(TomlVal::Uint)
            .map_err(|_| Error::Config(format!("line {line_no}: u64 overflow `{s}`")));
    }
    Err(Error::Config(format!(
        "line {line_no}: unsupported TOML value `{s}`"
    )))
}

fn split_top_level(s: &str, delim: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '[' | '{' => depth += 1,
            ']' | '}' => depth = depth.saturating_sub(1),
            c if c == delim && depth == 0 => {
                parts.push(&s[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

pub fn escape_toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\x7f' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

