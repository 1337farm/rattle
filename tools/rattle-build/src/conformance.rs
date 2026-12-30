//! RFC `#2` conformance checker and pure-completion reporter.

use crate::error::Result;
use crate::json_codec::Json;
use crate::manifest::LIMIT_KEYS;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerTicket {
    pub id: String,
    pub title: String,
    pub checked: bool,
    pub env_gated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformanceReport {
    pub total_tickets: usize,
    pub done_tickets: usize,
    pub remaining_tickets: usize,
    pub offline_total: usize,
    pub offline_done: usize,
    pub env_gate_total: usize,
    pub env_gate_done: usize,
    pub remaining_ids: Vec<String>,
    pub checks: Vec<StructuralCheck>,
    pub all_checks_passed: bool,
}

impl ConformanceReport {
    pub fn offline_pct(&self) -> f64 {
        pct(self.offline_done, self.offline_total)
    }

    pub fn overall_pct(&self) -> f64 {
        pct(self.done_tickets, self.total_tickets)
    }

    pub fn pure_completion_pct(&self) -> f64 {
        if self.all_checks_passed {
            self.overall_pct()
        } else {
            let checks_ok = self.checks.iter().filter(|c| c.passed).count();
            pct(
                self.done_tickets + checks_ok,
                self.total_tickets + self.checks.len(),
            )
        }
    }

    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("total_tickets".to_string(), Json::Uint(self.total_tickets as u64));
        m.insert("done_tickets".to_string(), Json::Uint(self.done_tickets as u64));
        m.insert(
            "remaining_tickets".to_string(),
            Json::Uint(self.remaining_tickets as u64),
        );
        m.insert("offline_total".to_string(), Json::Uint(self.offline_total as u64));
        m.insert("offline_done".to_string(), Json::Uint(self.offline_done as u64));
        m.insert(
            "env_gate_total".to_string(),
            Json::Uint(self.env_gate_total as u64),
        );
        m.insert("env_gate_done".to_string(), Json::Uint(self.env_gate_done as u64));
        m.insert(
            "offline_pct".to_string(),
            Json::Str(format!("{:.1}", self.offline_pct())),
        );
        m.insert(
            "overall_pct".to_string(),
            Json::Str(format!("{:.1}", self.overall_pct())),
        );
        m.insert(
            "pure_completion_pct".to_string(),
            Json::Str(format!("{:.1}", self.pure_completion_pct())),
        );
        m.insert(
            "all_checks_passed".to_string(),
            Json::Bool(self.all_checks_passed),
        );
        m.insert(
            "remaining_ids".to_string(),
            Json::Arr(
                self.remaining_ids
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect(),
            ),
        );
        m.insert(
            "checks".to_string(),
            Json::Arr(
                self.checks
                    .iter()
                    .map(|c| {
                        let mut cm = BTreeMap::new();
                        cm.insert("name".to_string(), Json::Str(c.name.clone()));
                        cm.insert("passed".to_string(), Json::Bool(c.passed));
                        cm.insert("detail".to_string(), Json::Str(c.detail.clone()));
                        Json::Obj(cm)
                    })
                    .collect(),
            ),
        );
        Json::Obj(m)
    }

    pub fn render_text(&self) -> String {
        let mut s = String::new();
        s.push_str("RFC #2 Conformance & Pure Completion Report\n");
        s.push_str(&format!(
            "Offline track : {}/{} ({:.1}%)\n",
            self.offline_done,
            self.offline_total,
            self.offline_pct()
        ));
        s.push_str(&format!(
            "ENV_GATE track: {}/{}\n",
            self.env_gate_done, self.env_gate_total
        ));
        s.push_str(&format!(
            "Overall ledger: {}/{} ({:.1}%)\n",
            self.done_tickets,
            self.total_tickets,
            self.overall_pct()
        ));
        s.push_str(&format!(
            "Pure complete : {:.1}% (checks: {}/{})\n",
            self.pure_completion_pct(),
            self.checks.iter().filter(|c| c.passed).count(),
            self.checks.len()
        ));
        if !self.remaining_ids.is_empty() {
            s.push_str(&format!("Remaining IDs : {}\n", self.remaining_ids.join(", ")));
        }
        s.push_str("Structural checks:\n");
        for c in &self.checks {
            let tag = if c.passed { "PASS" } else { "FAIL" };
            s.push_str(&format!("  [{tag}] {}: {}\n", c.name, c.detail));
        }
        s
    }
}

fn pct(num: usize, den: usize) -> f64 {
    if den == 0 {
        100.0
    } else {
        (num as f64) * 100.0 / (den as f64)
    }
}

/// Parse checkbox tickets (`- [x] **\`ID\`...**` or `- [ ] **\`ID\`...**`) from a ledger markdown.
pub fn parse_ledger_tickets(markdown: &str) -> Vec<LedgerTicket> {
    let mut tickets = Vec::new();
    for line in markdown.lines() {
        let (checked, rest) = if let Some(r) = line.strip_prefix("- [x] ") {
            (true, r)
        } else if let Some(r) = line.strip_prefix("- [ ] ") {
            (false, r)
        } else {
            continue;
        };
        let env_gated = rest.contains("[ENV_GATE")
            || rest.starts_with("**`W16.")
            || rest.starts_with("**`W10.0`");
        let id = extract_backtick_id(rest).unwrap_or_else(|| "unknown".to_string());
        tickets.push(LedgerTicket {
            id,
            title: rest.to_string(),
            checked,
            env_gated,
        });
    }
    tickets
}

fn extract_backtick_id(text: &str) -> Option<String> {
    let start = text.find('`')?;
    let after = &text[start + 1..];
    let end = after.find('`')?;
    Some(after[..end].to_string())
}

fn read_rs_files(dir: &Path, out: &mut Vec<(String, String)>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries = Vec::new();
    for ent in fs::read_dir(dir)? {
        entries.push(ent?.path());
    }
    entries.sort();
    for p in entries {
        if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = fs::read_to_string(&p)?;
            out.push((name, text));
        }
    }
    Ok(())
}

fn has_external_deps(cargo_toml: &str) -> bool {
    let mut in_deps = false;
    for line in cargo_toml.lines() {
        let t = line.trim();
        if t == "[dependencies]" {
            in_deps = true;
            continue;
        }
        if t.starts_with('[') {
            in_deps = false;
        }
        if in_deps && !t.is_empty() && !t.starts_with('#') {
            return true;
        }
    }
    false
}

fn count_pattern_in_lines(text: &str, needle: &str) -> usize {
    text.lines()
        .filter(|l| {
            let t = l.trim();
            !t.starts_with("//") && t.contains(needle)
        })
        .count()
}

fn strip_cfg_test(text: &str) -> &str {
    let mut offset = 0usize;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    for (idx, line) in lines.iter().enumerate() {
        if line.trim() == "#[cfg(test)]" && line.starts_with("#[cfg(test)]") {
            let next_non_empty = lines[idx + 1..]
                .iter()
                .map(|l| l.trim())
                .find(|l| !l.is_empty());
            if let Some(next) = next_non_empty {
                if next.starts_with("mod ") || next.starts_with("pub mod ") {
                    return &text[..offset];
                }
            }
        }
        offset += line.len();
    }
    text
}

/// Evaluate live RFC `#2` conformance checks and ledger ticket completion.
pub fn run_conformance(crate_root: &Path, ledger_path: &Path) -> Result<ConformanceReport> {
    let ledger_text = fs::read_to_string(ledger_path)?;
    let tickets = parse_ledger_tickets(&ledger_text);

    let total_tickets = tickets.len();
    let done_tickets = tickets.iter().filter(|t| t.checked).count();
    let remaining_tickets = total_tickets.saturating_sub(done_tickets);
    let offline_total = tickets.iter().filter(|t| !t.env_gated).count();
    let offline_done = tickets.iter().filter(|t| !t.env_gated && t.checked).count();
    let env_gate_total = tickets.iter().filter(|t| t.env_gated).count();
    let env_gate_done = tickets.iter().filter(|t| t.env_gated && t.checked).count();
    let remaining_ids = tickets
        .iter()
        .filter(|t| !t.checked)
        .map(|t| t.id.clone())
        .collect();

    let mut src_files = Vec::new();
    let mut test_files = Vec::new();
    read_rs_files(&crate_root.join("src"), &mut src_files)?;
    read_rs_files(&crate_root.join("tests"), &mut test_files)?;

    let cargo_toml = fs::read_to_string(crate_root.join("Cargo.toml")).unwrap_or_default();
    let zero_deps = !has_external_deps(&cargo_toml);

    let mut allow_hits = 0usize;
    let mut macro_hits = 0usize;
    let mut panic_hits = 0usize;
    for (name, body) in &src_files {
        if name == "conformance.rs" {
            continue;
        }
        allow_hits += count_pattern_in_lines(body, "allow(");
        for m in ["todo!(", "unimplemented!(", "unreachable!("] {
            macro_hits += count_pattern_in_lines(body, m);
        }
        let non_test = strip_cfg_test(body);
        for p in [".unwrap(", ".expect(", "panic!("] {
            panic_hits += count_pattern_in_lines(non_test, p);
        }
    }
    for (_, body) in &test_files {
        allow_hits += count_pattern_in_lines(body, "allow(");
    }

    let contract_path = crate_root.join("docs/upstream_3237c1496_contract.md");
    let contract_text = fs::read_to_string(&contract_path).unwrap_or_default();
    let contract_ok = contract_path.is_file() && contract_text.contains("checked.sh");

    let plugin_text = fs::read_to_string(crate_root.join("src/plugin.rs")).unwrap_or_default();
    let gate_intact = !plugin_text.contains("has_checked_wasm_refinement_theorem = true");

    let checked_tar_ok = crate_root.join("src/checked_tar.rs").is_file();

    let checks = vec![
        StructuralCheck {
            name: "zero_external_deps".to_string(),
            passed: zero_deps,
            detail: if zero_deps {
                "Cargo.toml [dependencies] is empty".to_string()
            } else {
                "external dependency found in Cargo.toml".to_string()
            },
        },
        StructuralCheck {
            name: "zero_allow_attributes".to_string(),
            passed: allow_hits == 0,
            detail: format!("allow( hits = {allow_hits}"),
        },
        StructuralCheck {
            name: "zero_unimplemented_macros".to_string(),
            passed: macro_hits == 0,
            detail: format!("todo!/unimplemented!/unreachable! hits = {macro_hits}"),
        },
        StructuralCheck {
            name: "zero_non_test_panics".to_string(),
            passed: panic_hits == 0,
            detail: format!("non-test unwrap/expect/panic hits = {panic_hits}"),
        },
        StructuralCheck {
            name: "limit_keys_exact_16".to_string(),
            passed: LIMIT_KEYS.len() == 16,
            detail: format!("LIMIT_KEYS.len() = {}", LIMIT_KEYS.len()),
        },
        StructuralCheck {
            name: "upstream_contract_pinned".to_string(),
            passed: contract_ok,
            detail: if contract_ok {
                "docs/upstream_3237c1496_contract.md pins checked.sh".to_string()
            } else {
                "missing or incomplete docs/upstream_3237c1496_contract.md".to_string()
            },
        },
        StructuralCheck {
            name: "refinement_theorem_gate_intact".to_string(),
            passed: gate_intact,
            detail: if gate_intact {
                "has_checked_wasm_refinement_theorem is never spoofed true".to_string()
            } else {
                "refinement theorem gate violation detected".to_string()
            },
        },
        StructuralCheck {
            name: "checked_tar_module_present".to_string(),
            passed: checked_tar_ok,
            detail: if checked_tar_ok {
                "src/checked_tar.rs present".to_string()
            } else {
                "src/checked_tar.rs missing".to_string()
            },
        },
    ];
    let all_checks_passed = checks.iter().all(|c| c.passed);

    Ok(ConformanceReport {
        total_tickets,
        done_tickets,
        remaining_tickets,
        offline_total,
        offline_done,
        env_gate_total,
        env_gate_done,
        remaining_ids,
        checks,
        all_checks_passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_offline_and_env_gate_tickets() {
        let md = "\
- [x] **`W9.1a` — Injective CAS**\n\
- [x] **`W10.0` `[ENV_GATE: upstream]` — Contract**\n\
- [ ] **`W13B.1` `[ENV_GATE: antt]` — Formal specs**\n\
";
        let t = parse_ledger_tickets(md);
        assert_eq!(t.len(), 3);
        assert!(t[0].checked && !t[0].env_gated && t[0].id == "W9.1a");
        assert!(t[1].checked && t[1].env_gated && t[1].id == "W10.0");
        assert!(!t[2].checked && t[2].env_gated && t[2].id == "W13B.1");
    }
}
