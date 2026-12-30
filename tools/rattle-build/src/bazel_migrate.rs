//! Pure-Rust helper converting simple `BUILD.bazel` Rattle targets into starter `Rattle.toml`.
//! Covers `name`, `crate_name`, `uses_core`, `sliced`, `large`, `const_eval`,
//! `needs_type_depth`, and `unproved` string lists without Python.

use crate::error::{Error, Result};
use crate::toml_codec::escape_toml_str;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigratedRule {
    pub rule_kind: String,
    pub name: String,
    pub crate_name: String,
    pub uses_core: bool,
    pub sliced: bool,
    pub large: bool,
    pub const_eval: bool,
    pub needs_type_depth: Option<u64>,
    pub unproved: Vec<String>,
}

/// Parse a `BUILD.bazel` file from disk and render a starter `Rattle.toml`.
pub fn migrate_bazel_file(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        Error::Config(format!("failed to read `{}`: {e}", path.display()))
    })?;
    migrate_bazel_text(&text)
}

/// Parse `BUILD.bazel` text and render a starter `Rattle.toml` for the primary rule.
pub fn migrate_bazel_text(input: &str) -> Result<String> {
    let rule = parse_primary_rule(input)?;
    let kind = match rule.rule_kind.as_str() {
        "rattle_library" => "lib",
        "rattle_binary" => "bin",
        "antt_library" => "antt-only",
        _ => "lib",
    };

    let mut out = String::new();
    out.push_str("[package]\n");
    out.push_str(&format!("name = {}\n", escape_toml_str(&rule.name)));
    if rule.crate_name != rule.name {
        out.push_str(&format!(
            "crate_name = {}\n",
            escape_toml_str(&rule.crate_name)
        ));
    }
    out.push_str(&format!("kind = \"{kind}\"\n"));
    out.push_str("\n[build]\n");
    out.push_str("uses_core = ");
    out.push_str(if rule.uses_core { "true\n" } else { "false\n" });
    out.push_str("sliced = ");
    out.push_str(if rule.sliced { "true\n" } else { "false\n" });
    if rule.large {
        out.push_str("large = true\n");
    }
    if rule.const_eval {
        out.push_str("const_eval = true\n");
    }
    if let Some(depth) = rule.needs_type_depth {
        out.push_str(&format!("needs_type_depth = {depth}\n"));
    }
    if !rule.unproved.is_empty() {
        let list = rule
            .unproved
            .iter()
            .map(|s| escape_toml_str(s))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("unproved_modules = [{list}]\n"));
    }
    Ok(out)
}

fn strip_starlark_comment(line: &str) -> &str {
    let mut quote: Option<u8> = None;
    let mut esc = false;
    for (idx, b) in line.bytes().enumerate() {
        if let Some(q) = quote {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'#' {
            return &line[..idx];
        }
    }
    line
}

fn update_paren_depth(line: &str, depth: &mut i32) {
    let mut quote: Option<u8> = None;
    let mut esc = false;
    for b in line.bytes() {
        if let Some(q) = quote {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'(' {
            *depth += 1;
        } else if b == b')' {
            *depth -= 1;
        }
    }
}

fn parse_starlark_bool(val: &str, key: &str) -> Result<bool> {
    match val {
        "True" => Ok(true),
        "False" => Ok(false),
        _ => Err(Error::Config(format!(
            "invalid Starlark boolean for `{key}`: `{val}` (expected `True` or `False`)"
        ))),
    }
}

fn is_valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_valid_crate_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn parse_str_list_items(inner: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut esc = false;
    for (idx, ch) in inner.char_indices() {
        if let Some(q) = quote {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == q {
                quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == ',' {
            let item = inner[start..idx].trim();
            if !item.is_empty() {
                out.push(parse_str_lit(item)?);
            }
            start = idx + 1;
        }
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        out.push(parse_str_lit(tail)?);
    }
    Ok(out)
}

fn parse_primary_rule(input: &str) -> Result<MigratedRule> {
    let mut name: Option<String> = None;
    let mut crate_name: Option<String> = None;
    let mut rule_kind: Option<String> = None;
    let mut uses_core = true;
    let mut sliced = true;
    let mut large = false;
    let mut const_eval = false;
    let mut needs_type_depth: Option<u64> = None;
    let mut unproved = Vec::new();

    let mut paren_depth: i32 = 0;
    let mut in_primary_rule = false;
    let mut unproved_accum: Option<String> = None;

    for raw in input.lines() {
        let line = strip_starlark_comment(raw).trim();
        if line.is_empty() {
            continue;
        }

        if !in_primary_rule {
            if line.starts_with("rattle_library(") {
                rule_kind = Some("rattle_library".to_string());
                in_primary_rule = true;
                update_paren_depth(line, &mut paren_depth);
                if paren_depth <= 0 {
                    break;
                }
                continue;
            } else if line.starts_with("rattle_binary(") {
                rule_kind = Some("rattle_binary".to_string());
                in_primary_rule = true;
                update_paren_depth(line, &mut paren_depth);
                if paren_depth <= 0 {
                    break;
                }
                continue;
            } else if line.starts_with("antt_library(") {
                rule_kind = Some("antt_library".to_string());
                in_primary_rule = true;
                update_paren_depth(line, &mut paren_depth);
                if paren_depth <= 0 {
                    break;
                }
                continue;
            } else {
                continue;
            }
        }

        if let Some(ref mut acc) = unproved_accum {
            acc.push(' ');
            acc.push_str(line);
            if let Some(end_idx) = acc.find(']') {
                let inner = acc[..end_idx].trim();
                unproved.extend(parse_str_list_items(inner)?);
                unproved_accum = None;
            }
            update_paren_depth(line, &mut paren_depth);
            if paren_depth <= 0 {
                break;
            }
            continue;
        }

        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_end_matches(',').trim();
            match key {
                "name" => name = Some(parse_str_lit(val)?),
                "crate_name" => crate_name = Some(parse_str_lit(val)?),
                "uses_core" => uses_core = parse_starlark_bool(val, "uses_core")?,
                "sliced" => sliced = parse_starlark_bool(val, "sliced")?,
                "large" => large = parse_starlark_bool(val, "large")?,
                "const_eval" => const_eval = parse_starlark_bool(val, "const_eval")?,
                "needs_type_depth" => {
                    let n = val.parse::<u64>().map_err(|_| {
                        Error::Config(format!("invalid `needs_type_depth` integer `{val}`"))
                    })?;
                    needs_type_depth = Some(n);
                }
                "unproved" => {
                    if let Some(rest) = val.strip_prefix('[') {
                        if let Some(inner) = rest.strip_suffix(']') {
                            unproved.extend(parse_str_list_items(inner)?);
                        } else {
                            unproved_accum = Some(rest.to_string());
                        }
                    } else {
                        return Err(Error::Config(format!(
                            "invalid `unproved` list literal `{val}`"
                        )));
                    }
                }
                _ => {}
            }
        }

        update_paren_depth(line, &mut paren_depth);
        if paren_depth <= 0 {
            break;
        }
    }

    if unproved_accum.is_some() {
        return Err(Error::Config(
            "unterminated multi-line `unproved` list in BUILD.bazel".to_string(),
        ));
    }

    let kind = rule_kind.ok_or_else(|| {
        Error::Config(
            "BUILD.bazel did not contain a recognizable rattle_library/rattle_binary/antt_library rule"
                .to_string(),
        )
    })?;
    let pkg_name = name.ok_or_else(|| {
        Error::Config("BUILD.bazel did not contain a recognizable rule `name = \"...\"`".to_string())
    })?;
    if !is_valid_package_name(&pkg_name) {
        return Err(Error::Config(format!(
            "invalid package name `{pkg_name}` in BUILD.bazel"
        )));
    }
    let cname = crate_name.unwrap_or_else(|| pkg_name.replace('-', "_"));
    if !is_valid_crate_name(&cname) {
        return Err(Error::Config(format!(
            "invalid crate_name `{cname}` in BUILD.bazel"
        )));
    }
    Ok(MigratedRule {
        rule_kind: kind,
        name: pkg_name,
        crate_name: cname,
        uses_core,
        sliced,
        large,
        const_eval,
        needs_type_depth,
        unproved,
    })
}

fn parse_str_lit(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    let (quote, inner) = if let Some(s) = trimmed.strip_prefix('"').and_then(|x| x.strip_suffix('"'))
    {
        ('"', s)
    } else if let Some(s) = trimmed.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        ('\'', s)
    } else {
        return Err(Error::Config(format!(
            "invalid Starlark string literal `{trimmed}`"
        )));
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    return Err(Error::Config(format!(
                        "unsupported Starlark escape '\\{other}'"
                    )))
                }
                None => {
                    return Err(Error::Config(
                        "trailing backslash in Starlark string".to_string(),
                    ))
                }
            }
        } else if c == quote {
            return Err(Error::Config(format!(
                "unescaped quote inside Starlark string `{trimmed}`"
            )));
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bazel_library_to_rattle_toml() {
        let bazel = r#"
rattle_library(
    name = "alloc_lib",
    crate_name = "alloc",
    uses_core = True,
    sliced = False,
    large = True,
    needs_type_depth = 3,
    unproved = ["sys", "raw"],
)
"#;
        let toml = migrate_bazel_text(bazel).expect("migrate ok");
        assert!(toml.contains("name = \"alloc_lib\""));
        assert!(toml.contains("crate_name = \"alloc\""));
        assert!(toml.contains("kind = \"lib\""));
        assert!(toml.contains("uses_core = true"));
        assert!(toml.contains("sliced = false"));
        assert!(toml.contains("large = true"));
        assert!(toml.contains("needs_type_depth = 3"));
        assert!(toml.contains("unproved_modules = [\"sys\", \"raw\"]"));
        let manifest = crate::manifest::Manifest::parse(&toml).expect("round-trip Manifest::parse");
        assert_eq!(manifest.package.name, "alloc_lib");
        assert_eq!(manifest.package.crate_name, "alloc");
        assert!(manifest.build.uses_core);
        assert!(!manifest.build.sliced);
        assert!(manifest.build.large);
        assert_eq!(manifest.build.needs_type_depth, Some(3));
        assert_eq!(manifest.build.unproved_modules, vec!["sys", "raw"]);
    }

    #[test]
    fn rejects_empty_bazel() {
        assert!(migrate_bazel_text("# empty\n").is_err());
    }
}
