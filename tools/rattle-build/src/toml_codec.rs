//! Minimal strict TOML subset parser tailored for `Rattle.toml` and `Rattle.lock`.
//! Supports `[table]`, `[a.b]`, `[[array_of_tables]]`, string, bool, u64, arrays,
//! inline tables (`{ k = v }`), and `#` comments.

use crate::error::{Error, Result};
use std::collections::BTreeMap;
use crate::toml_codec_value::{parse_key_path, parse_value, split_eq, strip_comment, unquote_key};
pub use crate::toml_codec_value::escape_toml_str;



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
