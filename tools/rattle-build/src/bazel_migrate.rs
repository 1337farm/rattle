//! Pure-Rust helper converting simple `BUILD.bazel` Rattle targets into starter `Rattle.toml`.
//! Covers `name`, `crate_name`, `uses_core`, `sliced`, `large`, `const_eval`,
//! `needs_type_depth`, and `unproved` string lists without Python.

use crate::error::{Error, Result};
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
    out.push_str(&format!("name = \"{}\"\n", rule.name));
    if rule.crate_name != rule.name {
        out.push_str(&format!("crate_name = \"{}\"\n", rule.crate_name));
    }
    out.push_str(&format!("kind = \"{kind}\"\n"));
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
        out.push_str("\n[build]\n");
        let list = rule
            .unproved
            .iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("unproved_modules = [{list}]\n"));
    }
    Ok(out)
}

fn parse_primary_rule(input: &str) -> Result<MigratedRule> {
    let mut name: Option<String> = None;
    let mut crate_name: Option<String> = None;
    let mut rule_kind = "rattle_library".to_string();
    let mut uses_core = true;
    let mut sliced = true;
    let mut large = false;
    let mut const_eval = false;
    let mut needs_type_depth: Option<u64> = None;
    let mut unproved = Vec::new();

    for raw in input.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("rattle_library(") {
            rule_kind = "rattle_library".to_string();
        } else if line.starts_with("rattle_binary(") {
            rule_kind = "rattle_binary".to_string();
        } else if line.starts_with("antt_library(") {
            rule_kind = "antt_library".to_string();
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_end_matches(',').trim();
            match key {
                "name" => name = parse_str_lit(val),
                "crate_name" => crate_name = parse_str_lit(val),
                "uses_core" => uses_core = val == "True",
                "sliced" => sliced = val == "True",
                "large" => large = val == "True",
                "const_eval" => const_eval = val == "True",
                "needs_type_depth" => {
                    if let Ok(n) = val.parse::<u64>() {
                        needs_type_depth = Some(n);
                    }
                }
                "unproved" => {
                    if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                        for item in inner.split(',') {
                            if let Some(s) = parse_str_lit(item.trim()) {
                                unproved.push(s);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let pkg_name = name.ok_or_else(|| {
        Error::Config("BUILD.bazel did not contain a recognizable rule `name = \"...\"`".to_string())
    })?;
    let cname = crate_name.unwrap_or_else(|| pkg_name.clone());
    Ok(MigratedRule {
        rule_kind,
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

fn parse_str_lit(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        Some(trimmed[1..trimmed.len() - 1].to_string())
    } else {
        None
    }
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
    }

    #[test]
    fn rejects_empty_bazel() {
        assert!(migrate_bazel_text("# empty\n").is_err());
    }
}
