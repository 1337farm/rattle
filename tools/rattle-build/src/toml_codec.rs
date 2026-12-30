//! Minimal strict TOML subset parser tailored for `Rattle.toml` and `Rattle.lock`.
//! Supports `[table]`, `[a.b]`, `[[array_of_tables]]`, string, bool, u64, arrays,
//! inline tables (`{ k = v }`), and `#` comments.

use crate::error::{Error, Result};
use std::collections::BTreeMap;

const MAX_TOML_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TomlVal {
    Str(String),
    Bool(bool),
    Uint(u64),
    Arr(Vec<TomlVal>),
    Table(BTreeMap<String, TomlVal>),
}

impl TomlVal {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Uint(u) => Some(*u),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[TomlVal]> {
        match self {
            Self::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&BTreeMap<String, TomlVal>> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }
}

pub type TomlDoc = BTreeMap<String, TomlVal>;

pub fn parse_toml(input: &str) -> Result<TomlDoc> {
    let mut root = TomlDoc::new();
    let mut current_path: Vec<(String, bool)> = Vec::new(); // (key, is_array_element)

    for (line_no, raw_line) in input.lines().enumerate() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(inner) = line.strip_prefix("[[").and_then(|s| s.strip_suffix("]]")) {
            let keys = parse_key_path(inner.trim(), line_no + 1)?;
            current_path.clear();
            let mut tbl = &mut root;
            for (idx, k) in keys.iter().enumerate() {
                if idx + 1 == keys.len() {
                    let entry = tbl
                        .entry(k.clone())
                        .or_insert_with(|| TomlVal::Arr(Vec::new()));
                    let arr = match entry {
                        TomlVal::Arr(a) => a,
                        _ => {
                            return Err(Error::Config(format!(
                                "line {}: `{k}` is not an array table",
                                line_no + 1
                            )))
                        }
                    };
                    arr.push(TomlVal::Table(BTreeMap::new()));
                    current_path.push((k.clone(), true));
                } else {
                    let entry = tbl
                        .entry(k.clone())
                        .or_insert_with(|| TomlVal::Table(BTreeMap::new()));
                    tbl = match entry {
                        TomlVal::Table(t) => t,
                        TomlVal::Arr(a) => match a.last_mut() {
                            Some(TomlVal::Table(t)) => t,
                            _ => {
                                return Err(Error::Config(format!(
                                    "line {}: invalid parent `{k}`",
                                    line_no + 1
                                )))
                            }
                        },
                        _ => {
                            return Err(Error::Config(format!(
                                "line {}: `{k}` is not a table",
                                line_no + 1
                            )))
                        }
                    };
                    current_path.push((k.clone(), false));
                }
            }
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let keys = parse_key_path(inner.trim(), line_no + 1)?;
            current_path.clear();
            let mut tbl = &mut root;
            for k in &keys {
                let entry = tbl
                    .entry(k.clone())
                    .or_insert_with(|| TomlVal::Table(BTreeMap::new()));
                tbl = match entry {
                    TomlVal::Table(t) => t,
                    _ => {
                        return Err(Error::Config(format!(
                            "line {}: `{k}` is not a table",
                            line_no + 1
                        )))
                    }
                };
                current_path.push((k.clone(), false));
            }
            continue;
        }
        let Some((lhs, rhs)) = split_eq(line) else {
            return Err(Error::Config(format!(
                "line {}: expected `key = value`",
                line_no + 1
            )));
        };
        let key = unquote_key(lhs.trim(), line_no + 1)?;
        let val = parse_value(rhs.trim(), line_no + 1, 0)?;
        let target = descend_mut(&mut root, &current_path, line_no + 1)?;
        if target.contains_key(&key) {
            return Err(Error::Config(format!(
                "line {}: duplicate key `{key}`",
                line_no + 1
            )));
        }
        target.insert(key, val);
    }
    Ok(root)
}

fn descend_mut<'a>(
    root: &'a mut TomlDoc,
    path: &[(String, bool)],
    line_no: usize,
) -> Result<&'a mut TomlDoc> {
    let mut cur = root;
    for (k, is_arr) in path {
        let entry = cur
            .get_mut(k)
            .ok_or_else(|| Error::Config(format!("line {line_no}: missing table `{k}`")))?;
        if *is_arr {
            cur = match entry {
                TomlVal::Arr(a) => match a.last_mut() {
                    Some(TomlVal::Table(t)) => t,
                    _ => {
                        return Err(Error::Config(format!(
                            "line {line_no}: empty array table `{k}`"
                        )))
                    }
                },
                _ => {
                    return Err(Error::Config(format!(
                        "line {line_no}: expected array table `{k}`"
                    )))
                }
            };
        } else {
            cur = match entry {
                TomlVal::Table(t) => t,
                TomlVal::Arr(a) => match a.last_mut() {
                    Some(TomlVal::Table(t)) => t,
                    _ => {
                        return Err(Error::Config(format!(
                            "line {line_no}: expected table `{k}`"
                        )))
                    }
                },
                _ => {
                    return Err(Error::Config(format!(
                        "line {line_no}: expected table `{k}`"
                    )))
                }
            };
        }
    }
    Ok(cur)
}

fn strip_comment(line: &str) -> &str {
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

fn split_eq(line: &str) -> Option<(&str, &str)> {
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

fn parse_key_path(s: &str, line_no: usize) -> Result<Vec<String>> {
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

fn unquote_key(s: &str, line_no: usize) -> Result<String> {
    if s.starts_with('"') || s.ends_with('"') {
        return parse_quoted_str(s, line_no);
    }
    if s.is_empty() {
        return Err(Error::Config(format!("line {line_no}: empty key")));
    }
    Ok(s.to_string())
}

fn parse_value(s: &str, line_no: usize, depth: usize) -> Result<TomlVal> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tables_arrays_and_inline_tables() {
        let doc = parse_toml(
            r#"
[package]
name = "demo"
crate_name = "demo_rt"
kind = "lib"

[build]
sliced = true
needs_type_depth = 4
unproved_modules = ["a", "b"]
env = { FOO = "bar" }

[target."wasm32-unknown-unknown"]
has_64bit_pointers = false

[[target."wasm32-unknown-unknown".plugin]]
executable = "my-wasm-plugin"
strip_custom = true
"#,
        )
        .expect("toml ok");
        let pkg = doc["package"].as_table().expect("pkg");
        assert_eq!(pkg["name"].as_str(), Some("demo"));
        let b = doc["build"].as_table().expect("build");
        assert_eq!(b["sliced"].as_bool(), Some(true));
        assert_eq!(b["needs_type_depth"].as_u64(), Some(4));
        let tgt = doc["target"].as_table().expect("target");
        let wasm = tgt["wasm32-unknown-unknown"].as_table().expect("wasm");
        assert_eq!(wasm["has_64bit_pointers"].as_bool(), Some(false));
        assert_eq!(wasm["plugin"].as_arr().map(<[TomlVal]>::len), Some(1));
    }
}
