// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Attribution & License: https://github.com/1337farm/licensing
//
// Multi-recommendation batch iteration driver (`rattle_wasm_opt --iterate`).
// Runs a full-project BuildOp scan in a single pass, scores issues by weighted
// flow cost, groups parallelizable fixes into actionable wave batches, diffs
// against an optional prior snapshot (`--baseline`), saves the current snapshot
// (`--save-state`), and prints what can and cannot be done next to cut tool-call
// churn across optimization cycles. Zero external dependencies, zero `.unwrap()`.

use std::collections::{BTreeMap, BTreeSet};

use super::build_op::{json_esc, BuildOpReport, BuildOpSeverity};
use super::cdp_workop::{parse_json, JsonVal};

#[derive(Debug, Clone)]
pub struct CodeMeta {
    pub weight: u64,
    pub batch: &'static str,
    pub action: &'static str, // "do_now" | "evaluate"
}

pub fn meta_for_code(code: &str, severity: BuildOpSeverity) -> CodeMeta {
    let base = match severity {
        BuildOpSeverity::Error => 100,
        BuildOpSeverity::Warn => 25,
        BuildOpSeverity::Info => 10,
    };
    match code {
        // Critical main-thread & runtime blockers
        "JS_RAF_VIOLATION" => CodeMeta { weight: 90, batch: "critical-runtime", action: "do_now" },
        "JS_SYNC_XHR" => CodeMeta { weight: 80, batch: "critical-runtime", action: "do_now" },
        "WASM_MEM_GROW_IN_LOOP" => CodeMeta { weight: 85, batch: "critical-runtime", action: "do_now" },
        "WASM_UNBOUNDED_LOOP" | "JS_UNBOUNDED_LOOP" | "SHADER_UNBOUNDED_LOOP" => {
            CodeMeta { weight: 60, batch: "critical-runtime", action: "evaluate" }
        }
        // Web perf & CSP hardening
        "HTML_BLOCKING_SCRIPT" => CodeMeta { weight: 45, batch: "web-perf-and-csp", action: "do_now" },
        "JS_DOCUMENT_WRITE" => CodeMeta { weight: 45, batch: "web-perf-and-csp", action: "do_now" },
        "JS_DYNAMIC_EVAL" => CodeMeta { weight: 50, batch: "web-perf-and-csp", action: "do_now" },
        "HTML_INLINE_EVENT_HANDLER" => CodeMeta { weight: 30, batch: "web-perf-and-csp", action: "do_now" },
        "CSS_IMPORT_WATERFALL" => CodeMeta { weight: 40, batch: "web-perf-and-csp", action: "do_now" },
        "CSS_LAYOUT_ANIMATION" => CodeMeta { weight: 35, batch: "web-perf-and-csp", action: "do_now" },
        "CSS_TRANSITION_ALL" => CodeMeta { weight: 25, batch: "web-perf-and-csp", action: "do_now" },
        "JS_REFLOW_IN_LOOP" => CodeMeta { weight: 55, batch: "web-perf-and-csp", action: "do_now" },
        "JS_DOM_ALLOC_IN_LOOP" => CodeMeta { weight: 45, batch: "web-perf-and-csp", action: "do_now" },
        "CHROME_ONLY_API" => CodeMeta { weight: 30, batch: "web-perf-and-csp", action: "evaluate" },
        // Hot-loop & graph ops
        "WASM_INT_DIV_IN_LOOP" => CodeMeta { weight: 35, batch: "hot-loop-ops", action: "evaluate" },
        "WASM_INDIRECT_CALL_IN_LOOP" => CodeMeta { weight: 40, batch: "hot-loop-ops", action: "evaluate" },
        "WASM_GC_ALLOC_IN_LOOP" => CodeMeta { weight: 45, batch: "hot-loop-ops", action: "evaluate" },
        "WASM_DEEP_LOOP_NEST" | "WASM_DEEP_LOOP_NESTING" => CodeMeta { weight: 30, batch: "hot-loop-ops", action: "evaluate" },
        "WASM_DIRECT_RECURSION" | "WASM_MUTUAL_RECURSION" | "JS_DEEP_LOOP_NESTING" => {
            CodeMeta { weight: 35, batch: "hot-loop-ops", action: "evaluate" }
        }
        "SHADER_BARRIER_IN_BRANCH" => CodeMeta { weight: 55, batch: "hot-loop-ops", action: "evaluate" },
        // Tools & systems safety
        "NODE_SYNC_IO" => CodeMeta { weight: 35, batch: "tools-and-safety", action: "do_now" },
        "PY_DYNAMIC_EVAL" => CodeMeta { weight: 45, batch: "tools-and-safety", action: "do_now" },
        "PY_BLOCKING_IN_LOOP" => CodeMeta { weight: 35, batch: "tools-and-safety", action: "do_now" },
        "RUST_PANIC_CALL" => CodeMeta { weight: 25, batch: "tools-and-safety", action: "evaluate" },
        "RUST_ALLOC_IN_LOOP" => CodeMeta { weight: 30, batch: "tools-and-safety", action: "evaluate" },
        "RUST_AWAIT_IN_LOOP" => CodeMeta { weight: 30, batch: "tools-and-safety", action: "evaluate" },
        "RUST_UNSAFE" | "RUST_UNSAFE_BLOCK" | "RATTLE_UNSAFE_BLOCK" => {
            CodeMeta { weight: 15, batch: "tools-and-safety", action: "evaluate" }
        }
        _ => CodeMeta { weight: base, batch: "general", action: "evaluate" },
    }
}

#[derive(Debug, Clone)]
pub struct CodeBucket {
    pub code: String,
    pub batch: String,
    pub action: String,
    pub severity: &'static str,
    pub count: u64,
    pub flow_cost: u64,
    pub targets: Vec<String>,
    pub remediation: String,
}

#[derive(Debug, Clone)]
pub struct TargetHotspot {
    pub target_file: String,
    pub issue_count: u64,
    pub flow_cost: u64,
    pub codes: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct BaselineState {
    pub cycle: u64,
    pub total_cost: u64,
    pub code_counts: BTreeMap<String, u64>,
}

pub fn parse_baseline_json(raw: &str) -> Result<BaselineState, String> {
    let val = parse_json(raw)?;
    let cycle = val.get("cycle").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
    let total_cost = val
        .get("total_flow_cost")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as u64;
    let mut code_counts = BTreeMap::new();
    if let Some(JsonVal::Obj(map)) = val.get("code_counts") {
        for (k, v) in map {
            if let Some(n) = v.as_f64() {
                code_counts.insert(k.clone(), n.max(0.0) as u64);
            }
        }
    }
    Ok(BaselineState {
        cycle,
        total_cost,
        code_counts,
    })
}

fn base_file_of(target: &str) -> String {
    target
        .split('#')
        .next()
        .unwrap_or(target)
        .split("::")
        .next()
        .unwrap_or(target)
        .to_string()
}

fn severity_str(s: BuildOpSeverity) -> &'static str {
    match s {
        BuildOpSeverity::Error => "error",
        BuildOpSeverity::Warn => "warn",
        BuildOpSeverity::Info => "info",
    }
}

#[derive(Debug, Clone)]
pub struct IteratePlan {
    pub cycle: u64,
    pub total_diagnostics: u64,
    pub total_flow_cost: u64,
    pub has_baseline: bool,
    pub prev_total_cost: u64,
    pub cost_delta: i64,
    pub plateaued: bool,
    pub floor_reached: bool,
    pub resolved_codes: Vec<String>,
    pub new_codes: Vec<String>,
    pub code_counts: BTreeMap<String, u64>,
    pub recommendations: Vec<CodeBucket>,
    pub hotspots: Vec<TargetHotspot>,
    pub can_do_now: Vec<String>,
    pub needs_eval: Vec<String>,
    pub cannot_auto_verify: Vec<String>,
}

pub fn build_iterate_plan(
    report: &BuildOpReport,
    baseline: Option<&BaselineState>,
    top_n: usize,
) -> IteratePlan {
    let mut by_code: BTreeMap<String, CodeBucket> = BTreeMap::new();
    let mut by_code_targets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut by_file_cost: BTreeMap<String, (u64, u64, BTreeSet<String>)> = BTreeMap::new();
    let mut code_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_flow_cost = 0u64;

    for d in &report.diagnostics {
        let meta = meta_for_code(d.code, d.severity);
        total_flow_cost += meta.weight;
        *code_counts.entry(d.code.to_string()).or_insert(0) += 1;

        let bucket = by_code.entry(d.code.to_string()).or_insert_with(|| CodeBucket {
            code: d.code.to_string(),
            batch: meta.batch.to_string(),
            action: meta.action.to_string(),
            severity: severity_str(d.severity),
            count: 0,
            flow_cost: 0,
            targets: Vec::new(),
            remediation: d.remediation.clone(),
        });
        bucket.count += 1;
        bucket.flow_cost += meta.weight;
        by_code_targets
            .entry(d.code.to_string())
            .or_default()
            .insert(d.target.clone());

        let file = base_file_of(&d.target);
        let entry = by_file_cost
            .entry(file)
            .or_insert_with(|| (0, 0, BTreeSet::new()));
        entry.0 += 1;
        entry.1 += meta.weight;
        entry.2.insert(d.code.to_string());
    }

    for (code, bucket) in &mut by_code {
        if let Some(ts) = by_code_targets.get(code) {
            bucket.targets = ts.iter().take(5).cloned().collect();
        }
    }

    let mut recommendations: Vec<CodeBucket> = by_code.into_values().collect();
    recommendations.sort_by(|a, b| {
        b.flow_cost
            .cmp(&a.flow_cost)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.code.cmp(&b.code))
    });

    let mut hotspots: Vec<TargetHotspot> = by_file_cost
        .into_iter()
        .map(|(target_file, (issue_count, flow_cost, codes))| TargetHotspot {
            target_file,
            issue_count,
            flow_cost,
            codes: codes.into_iter().collect(),
        })
        .collect();
    hotspots.sort_by(|a, b| {
        b.flow_cost
            .cmp(&a.flow_cost)
            .then_with(|| b.issue_count.cmp(&a.issue_count))
            .then_with(|| a.target_file.cmp(&b.target_file))
    });

    let limit = top_n.max(1);
    let mut can_do_now = Vec::new();
    let mut needs_eval = Vec::new();
    for r in &recommendations {
        let line = format!(
            "{} [{}] x{} (cost {}): {}",
            r.code, r.batch, r.count, r.flow_cost, r.remediation
        );
        if r.action == "do_now" {
            if can_do_now.len() < limit {
                can_do_now.push(line);
            }
        } else if needs_eval.len() < limit {
            needs_eval.push(line);
        }
    }

    let (cycle, has_baseline, prev_total_cost, cost_delta, resolved_codes, new_codes, plateaued) =
        if let Some(prev) = baseline {
            let mut resolved = Vec::new();
            let mut added = Vec::new();
            for (k, &old_n) in &prev.code_counts {
                let new_n = code_counts.get(k).copied().unwrap_or(0);
                if old_n > 0 && new_n == 0 {
                    resolved.push(k.clone());
                }
            }
            for (k, &new_n) in &code_counts {
                let old_n = prev.code_counts.get(k).copied().unwrap_or(0);
                if old_n == 0 && new_n > 0 {
                    added.push(k.clone());
                }
            }
            let delta = total_flow_cost as i64 - prev.total_cost as i64;
            let plat = delta >= 0 && resolved.is_empty();
            (
                prev.cycle + 1,
                true,
                prev.total_cost,
                delta,
                resolved,
                added,
                plat,
            )
        } else {
            (1, false, 0, 0, Vec::new(), Vec::new(), false)
        };

    let floor_reached = total_flow_cost == 0 || (has_baseline && plateaued && can_do_now.is_empty());

    let mut cannot_auto_verify = Vec::new();
    if report.summary.wasm_files > 0 {
        cannot_auto_verify.push(
            "Runtime FPS / SIMD speedup & numerical metrology require target benchmarks and corpus tests."
                .to_string(),
        );
    }
    if report.summary.html_files > 0 || report.summary.css_files > 0 {
        cannot_auto_verify.push(
            "Visual layout stability, real browser paint/composite timing, and strict CSP headers require live browser checks."
                .to_string(),
        );
    }
    if !needs_eval.is_empty() {
        cannot_auto_verify.push(
            "Hot-loop/recursion/unsafe findings need manual trade-off review (binary size vs speed vs safety invariants)."
                .to_string(),
        );
    }

    recommendations.truncate(limit);
    hotspots.truncate(limit);

    IteratePlan {
        cycle,
        total_diagnostics: report.diagnostics.len() as u64,
        total_flow_cost,
        has_baseline,
        prev_total_cost,
        cost_delta,
        plateaued,
        floor_reached,
        resolved_codes,
        new_codes,
        code_counts,
        recommendations,
        hotspots,
        can_do_now,
        needs_eval,
        cannot_auto_verify,
    }
}

impl IteratePlan {
    pub fn to_json(&self) -> String {
        let recs: Vec<String> = self
            .recommendations
            .iter()
            .map(|r| {
                let ts: Vec<String> = r
                    .targets
                    .iter()
                    .map(|t| format!("{}", json_esc(t)))
                    .collect();
                format!(
                    "{{\"code\":{},\"batch\":{},\"action\":{},\"severity\":{},\"count\":{},\"flow_cost\":{},\"targets\":[{}],\"remediation\":{}}}",
                    json_esc(&r.code),
                    json_esc(&r.batch),
                    json_esc(&r.action),
                    json_esc(r.severity),
                    r.count,
                    r.flow_cost,
                    ts.join(","),
                    json_esc(&r.remediation)
                )
            })
            .collect();

        let hots: Vec<String> = self
            .hotspots
            .iter()
            .map(|h| {
                let cs: Vec<String> = h
                    .codes
                    .iter()
                    .map(|c| format!("{}", json_esc(c)))
                    .collect();
                format!(
                    "{{\"file\":{},\"issue_count\":{},\"flow_cost\":{},\"codes\":[{}]}}",
                    json_esc(&h.target_file),
                    h.issue_count,
                    h.flow_cost,
                    cs.join(",")
                )
            })
            .collect();

        let counts: Vec<String> = self
            .code_counts
            .iter()
            .map(|(k, v)| format!("{}:{}", json_esc(k), v))
            .collect();

        let str_arr = |xs: &[String]| -> String {
            xs.iter()
                .map(|x| format!("{}", json_esc(x)))
                .collect::<Vec<_>>()
                .join(",")
        };

        format!(
            "{{\"schema\":\"rattle.iterate.v1\",\"cycle\":{},\"total_diagnostics\":{},\"total_flow_cost\":{},\"has_baseline\":{},\"prev_total_cost\":{},\"cost_delta\":{},\"plateaued\":{},\"floor_reached\":{},\"resolved_codes\":[{}],\"new_codes\":[{}],\"code_counts\":{{{}}},\"recommendations\":[{}],\"hotspots\":[{}],\"next_prompt\":{{\"can_do_now\":[{}],\"needs_eval\":[{}],\"cannot_auto_verify\":[{}]}}}}",
            self.cycle,
            self.total_diagnostics,
            self.total_flow_cost,
            self.has_baseline,
            self.prev_total_cost,
            self.cost_delta,
            self.plateaued,
            self.floor_reached,
            str_arr(&self.resolved_codes),
            str_arr(&self.new_codes),
            counts.join(","),
            recs.join(","),
            hots.join(","),
            str_arr(&self.can_do_now),
            str_arr(&self.needs_eval),
            str_arr(&self.cannot_auto_verify),
        )
    }

    pub fn render_text(&self, report: &BuildOpReport, target: &str) -> String {
        let s = &report.summary;
        let mut out = String::new();
        out.push_str(&format!(
            "Rattle Iterate Cycle {} — target: {}\n",
            self.cycle, target
        ));
        out.push_str(&format!(
            "Coverage: wasm={} js/ts={} html={} css={} shaders={} rust={} rattle={} python={}\n",
            s.wasm_files,
            s.js_ts_files,
            s.html_files,
            s.css_files,
            s.shader_files,
            s.rust_files,
            s.rattle_files,
            s.python_files
        ));
        if self.has_baseline {
            out.push_str(&format!(
                "Flow cost: {} (prev {}, delta {:+}) | diagnostics: {} | plateaued={} | floor_reached={}\n",
                self.total_flow_cost,
                self.prev_total_cost,
                self.cost_delta,
                self.total_diagnostics,
                self.plateaued,
                self.floor_reached
            ));
            if !self.resolved_codes.is_empty() {
                out.push_str(&format!(
                    "Resolved codes: {}\n",
                    self.resolved_codes.join(", ")
                ));
            }
            if !self.new_codes.is_empty() {
                out.push_str(&format!("New codes: {}\n", self.new_codes.join(", ")));
            }
        } else {
            out.push_str(&format!(
                "Flow cost: {} | diagnostics: {} | floor_reached={}\n",
                self.total_flow_cost, self.total_diagnostics, self.floor_reached
            ));
        }

        if !self.hotspots.is_empty() {
            out.push_str("\nTop file hotspots (fix multiple findings per edit pass):\n");
            for h in &self.hotspots {
                out.push_str(&format!(
                    "  - {} (cost {}, {} issues): {}\n",
                    h.target_file,
                    h.flow_cost,
                    h.issue_count,
                    h.codes.join(", ")
                ));
            }
        }

        out.push_str("\nWhat CAN be done next (batch recommendations):\n");
        if self.can_do_now.is_empty() {
            out.push_str("  - [do_now] None remaining (static auto-fixable floor reached).\n");
        } else {
            for line in &self.can_do_now {
                out.push_str(&format!("  - [do_now] {line}\n"));
            }
        }
        if !self.needs_eval.is_empty() {
            for line in &self.needs_eval {
                out.push_str(&format!("  - [evaluate] {line}\n"));
            }
        }

        out.push_str("\nWhat CANNOT be proven statically (needs runtime/human check):\n");
        if self.cannot_auto_verify.is_empty() {
            out.push_str("  - None flagged.\n");
        } else {
            for line in &self.cannot_auto_verify {
                out.push_str(&format!("  - {line}\n"));
            }
        }
        out
    }
}
