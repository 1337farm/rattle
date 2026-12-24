// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Attribution & License: https://github.com/1337farm/licensing
//
// Multi-recommendation batch iteration driver (`rattle_wasm_opt --iterate`).
// Runs a full-project BuildOp scan in a single pass, scores issues by weighted
// flow cost with path-aware runtime vs CLI/test weighting, groups parallelizable
// fixes into wave batches, computes exact cycle-over-cycle deltas (resolved,
// improved, regressed, new), supports CI ratchet gating (`--fail-on-regression`),
// and prints what can and cannot be done next to minimize tool-call churn.
// Zero external dependencies, zero `.unwrap()`.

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
        "WASM_DEEP_LOOP_NEST" | "WASM_DEEP_LOOP_NESTING" => {
            CodeMeta { weight: 30, batch: "hot-loop-ops", action: "evaluate" }
        }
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

/// Identifies CLI/script/test paths where patterns like `fs.readFileSync` or
/// benchmark `eval` are lower priority than browser/runtime hot paths.
pub fn is_tooling_path(target: &str) -> bool {
    let f = base_file_of(target).to_ascii_lowercase().replace('\\', "/");
    let padded = format!("/{f}");
    padded.contains("/scripts/")
        || padded.contains("/tests/")
        || padded.contains("/test/")
        || padded.contains("/__tests__/")
        || f.contains(".test.")
        || f.contains(".spec.")
}

#[derive(Debug, Clone)]
pub struct CodeBucket {
    pub code: String,
    pub batch: String,
    pub action: String, // "do_now" | "evaluate"
    pub scope: String,  // "runtime" | "tooling"
    pub severity: &'static str,
    pub count: u64,
    pub flow_cost: u64,
    pub targets: Vec<String>,
    pub remediation: String,
}

#[derive(Debug, Clone)]
pub struct ActionWave {
    pub batch: String,
    pub action: String,
    pub flow_cost: u64,
    pub issue_count: u64,
    pub codes: Vec<String>,
    pub files: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TargetHotspot {
    pub target_file: String,
    pub scope: String,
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
    pub runtime_flow_cost: u64,
    pub tooling_flow_cost: u64,
    pub has_baseline: bool,
    pub prev_total_cost: u64,
    pub cost_delta: i64,
    pub regressed: bool,
    pub plateaued: bool,
    pub floor_reached: bool,
    pub resolved_codes: Vec<String>,
    pub improved_codes: Vec<String>,
    pub regressed_codes: Vec<String>,
    pub new_codes: Vec<String>,
    pub code_counts: BTreeMap<String, u64>,
    pub waves: Vec<ActionWave>,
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
    // Key by (code, scope) so runtime findings aren't blended with test/script tooling
    let mut by_code_scope: BTreeMap<(String, &'static str), CodeBucket> = BTreeMap::new();
    let mut by_code_targets: BTreeMap<(String, &'static str), BTreeSet<String>> = BTreeMap::new();
    let mut by_file_cost: BTreeMap<String, (&'static str, u64, u64, BTreeSet<String>)> =
        BTreeMap::new();
    let mut by_wave: BTreeMap<(String, String), (u64, u64, BTreeSet<String>, BTreeSet<String>)> =
        BTreeMap::new();
    let mut code_counts: BTreeMap<String, u64> = BTreeMap::new();

    let mut total_flow_cost = 0u64;
    let mut runtime_flow_cost = 0u64;
    let mut tooling_flow_cost = 0u64;

    for d in &report.diagnostics {
        let mut meta = meta_for_code(d.code, d.severity);
        let tooling = is_tooling_path(&d.target)
            && matches!(d.code, "NODE_SYNC_IO" | "JS_DYNAMIC_EVAL" | "JS_DEEP_LOOP_NESTING");
        let scope: &'static str = if tooling { "tooling" } else { "runtime" };
        if tooling {
            meta.weight = (meta.weight / 3).max(5);
            meta.action = "evaluate";
            meta.batch = "scripts-and-tests";
        }

        total_flow_cost += meta.weight;
        if tooling {
            tooling_flow_cost += meta.weight;
        } else {
            runtime_flow_cost += meta.weight;
        }

        *code_counts.entry(d.code.to_string()).or_insert(0) += 1;

        let key = (d.code.to_string(), scope);
        let bucket = by_code_scope.entry(key.clone()).or_insert_with(|| CodeBucket {
            code: d.code.to_string(),
            batch: meta.batch.to_string(),
            action: meta.action.to_string(),
            scope: scope.to_string(),
            severity: severity_str(d.severity),
            count: 0,
            flow_cost: 0,
            targets: Vec::new(),
            remediation: d.remediation.clone(),
        });
        bucket.count += 1;
        bucket.flow_cost += meta.weight;
        by_code_targets
            .entry(key)
            .or_default()
            .insert(d.target.clone());

        let file = base_file_of(&d.target);
        let entry = by_file_cost
            .entry(file.clone())
            .or_insert_with(|| (scope, 0, 0, BTreeSet::new()));
        entry.1 += 1;
        entry.2 += meta.weight;
        entry.3.insert(d.code.to_string());

        let wkey = (meta.batch.to_string(), meta.action.to_string());
        let w = by_wave
            .entry(wkey)
            .or_insert_with(|| (0, 0, BTreeSet::new(), BTreeSet::new()));
        w.0 += meta.weight;
        w.1 += 1;
        w.2.insert(d.code.to_string());
        w.3.insert(file);
    }

    for ((code, scope), bucket) in &mut by_code_scope {
        let s: &'static str = if *scope == "tooling" { "tooling" } else { "runtime" };
        if let Some(ts) = by_code_targets.get(&(code.clone(), s)) {
            bucket.targets = ts.iter().take(5).cloned().collect();
        }
    }

    let mut recommendations: Vec<CodeBucket> = by_code_scope.into_values().collect();
    recommendations.sort_by(|a, b| {
        let a_prio = u8::from(a.action != "do_now");
        let b_prio = u8::from(b.action != "do_now");
        a_prio
            .cmp(&b_prio)
            .then_with(|| b.flow_cost.cmp(&a.flow_cost))
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.code.cmp(&b.code))
    });

    let mut waves: Vec<ActionWave> = by_wave
        .into_iter()
        .map(|((batch, action), (flow_cost, issue_count, codes, files))| ActionWave {
            batch,
            action,
            flow_cost,
            issue_count,
            codes: codes.into_iter().collect(),
            files: files.into_iter().take(8).collect(),
        })
        .collect();
    waves.sort_by(|a, b| {
        let a_prio = u8::from(a.action != "do_now");
        let b_prio = u8::from(b.action != "do_now");
        a_prio
            .cmp(&b_prio)
            .then_with(|| b.flow_cost.cmp(&a.flow_cost))
            .then_with(|| a.batch.cmp(&b.batch))
    });

    let mut hotspots: Vec<TargetHotspot> = by_file_cost
        .into_iter()
        .map(|(target_file, (scope, issue_count, flow_cost, codes))| TargetHotspot {
            target_file,
            scope: scope.to_string(),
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
        let tag = if r.scope == "tooling" { "tooling" } else { r.batch.as_str() };
        let line = format!(
            "{} [{tag}] x{} (cost {}): {}",
            r.code, r.count, r.flow_cost, r.remediation
        );
        if r.action == "do_now" {
            if can_do_now.len() < limit {
                can_do_now.push(line);
            }
        } else if needs_eval.len() < limit {
            needs_eval.push(line);
        }
    }

    let (
        cycle,
        has_baseline,
        prev_total_cost,
        cost_delta,
        resolved_codes,
        improved_codes,
        regressed_codes,
        new_codes,
        plateaued,
        regressed,
    ) = if let Some(prev) = baseline {
        let mut resolved = Vec::new();
        let mut improved = Vec::new();
        let mut regr = Vec::new();
        let mut added = Vec::new();
        for (k, &old_n) in &prev.code_counts {
            let new_n = code_counts.get(k).copied().unwrap_or(0);
            if old_n > 0 && new_n == 0 {
                resolved.push(k.clone());
            } else if new_n < old_n {
                improved.push(format!("{k}:{old_n}->{new_n}"));
            } else if new_n > old_n {
                regr.push(format!("{k}:{old_n}->{new_n}"));
            }
        }
        for (k, &new_n) in &code_counts {
            let old_n = prev.code_counts.get(k).copied().unwrap_or(0);
            if old_n == 0 && new_n > 0 {
                added.push(k.clone());
            }
        }
        let delta = total_flow_cost as i64 - prev.total_cost as i64;
        let plat = delta >= 0 && resolved.is_empty() && improved.is_empty();
        let is_regr = delta > 0 || !added.is_empty() || !regr.is_empty();
        (
            prev.cycle + 1,
            true,
            prev.total_cost,
            delta,
            resolved,
            improved,
            regr,
            added,
            plat,
            is_regr,
        )
    } else {
        (1, false, 0, 0, Vec::new(), Vec::new(), Vec::new(), Vec::new(), false, false)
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
            "Hot-loop/recursion/unsafe/tooling findings need manual trade-off review (binary size vs speed vs safety invariants)."
                .to_string(),
        );
    }

    recommendations.truncate(limit);
    hotspots.truncate(limit);

    IteratePlan {
        cycle,
        total_diagnostics: report.diagnostics.len() as u64,
        total_flow_cost,
        runtime_flow_cost,
        tooling_flow_cost,
        has_baseline,
        prev_total_cost,
        cost_delta,
        regressed,
        plateaued,
        floor_reached,
        resolved_codes,
        improved_codes,
        regressed_codes,
        new_codes,
        code_counts,
        waves,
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
                let ts: Vec<String> = r.targets.iter().map(|t| json_esc(t)).collect();
                format!(
                    "{{\"code\":{},\"batch\":{},\"action\":{},\"scope\":{},\"severity\":{},\"count\":{},\"flow_cost\":{},\"targets\":[{}],\"remediation\":{}}}",
                    json_esc(&r.code),
                    json_esc(&r.batch),
                    json_esc(&r.action),
                    json_esc(&r.scope),
                    json_esc(r.severity),
                    r.count,
                    r.flow_cost,
                    ts.join(","),
                    json_esc(&r.remediation)
                )
            })
            .collect();

        let waves_json: Vec<String> = self
            .waves
            .iter()
            .map(|w| {
                let cs: Vec<String> = w.codes.iter().map(|c| json_esc(c)).collect();
                let fs: Vec<String> = w.files.iter().map(|f| json_esc(f)).collect();
                format!(
                    "{{\"batch\":{},\"action\":{},\"flow_cost\":{},\"issue_count\":{},\"codes\":[{}],\"files\":[{}]}}",
                    json_esc(&w.batch),
                    json_esc(&w.action),
                    w.flow_cost,
                    w.issue_count,
                    cs.join(","),
                    fs.join(",")
                )
            })
            .collect();

        let hots: Vec<String> = self
            .hotspots
            .iter()
            .map(|h| {
                let cs: Vec<String> = h.codes.iter().map(|c| json_esc(c)).collect();
                format!(
                    "{{\"file\":{},\"scope\":{},\"issue_count\":{},\"flow_cost\":{},\"codes\":[{}]}}",
                    json_esc(&h.target_file),
                    json_esc(&h.scope),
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
            xs.iter().map(|x| json_esc(x)).collect::<Vec<_>>().join(",")
        };

        format!(
            "{{\"schema\":\"rattle.iterate.v1\",\"cycle\":{},\"total_diagnostics\":{},\"total_flow_cost\":{},\"runtime_flow_cost\":{},\"tooling_flow_cost\":{},\"has_baseline\":{},\"prev_total_cost\":{},\"cost_delta\":{},\"regressed\":{},\"plateaued\":{},\"floor_reached\":{},\"resolved_codes\":[{}],\"improved_codes\":[{}],\"regressed_codes\":[{}],\"new_codes\":[{}],\"code_counts\":{{{}}},\"waves\":[{}],\"recommendations\":[{}],\"hotspots\":[{}],\"next_prompt\":{{\"can_do_now\":[{}],\"needs_eval\":[{}],\"cannot_auto_verify\":[{}]}}}}",
            self.cycle,
            self.total_diagnostics,
            self.total_flow_cost,
            self.runtime_flow_cost,
            self.tooling_flow_cost,
            self.has_baseline,
            self.prev_total_cost,
            self.cost_delta,
            self.regressed,
            self.plateaued,
            self.floor_reached,
            str_arr(&self.resolved_codes),
            str_arr(&self.improved_codes),
            str_arr(&self.regressed_codes),
            str_arr(&self.new_codes),
            counts.join(","),
            waves_json.join(","),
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
                "Flow cost: {} (runtime {}, tooling {}; prev {}, delta {:+}) | diagnostics: {} | regressed={} | plateaued={} | floor_reached={}\n",
                self.total_flow_cost,
                self.runtime_flow_cost,
                self.tooling_flow_cost,
                self.prev_total_cost,
                self.cost_delta,
                self.total_diagnostics,
                self.regressed,
                self.plateaued,
                self.floor_reached
            ));
            if !self.resolved_codes.is_empty() {
                out.push_str(&format!("Resolved: {}\n", self.resolved_codes.join(", ")));
            }
            if !self.improved_codes.is_empty() {
                out.push_str(&format!("Improved: {}\n", self.improved_codes.join(", ")));
            }
            if !self.regressed_codes.is_empty() {
                out.push_str(&format!("Regressed: {}\n", self.regressed_codes.join(", ")));
            }
            if !self.new_codes.is_empty() {
                out.push_str(&format!("New: {}\n", self.new_codes.join(", ")));
            }
        } else {
            out.push_str(&format!(
                "Flow cost: {} (runtime {}, tooling {}) | diagnostics: {} | floor_reached={}\n",
                self.total_flow_cost,
                self.runtime_flow_cost,
                self.tooling_flow_cost,
                self.total_diagnostics,
                self.floor_reached
            ));
        }

        if !self.waves.is_empty() {
            out.push_str("\nExecution waves (batch multiple fixes per turn):\n");
            for w in &self.waves {
                out.push_str(&format!(
                    "  - [{}] {} (cost {}, {} issues, {} files): {}\n",
                    w.action,
                    w.batch,
                    w.flow_cost,
                    w.issue_count,
                    w.files.len(),
                    w.codes.join(", ")
                ));
            }
        }

        if !self.hotspots.is_empty() {
            out.push_str("\nTop file hotspots (fix multiple findings per edit pass):\n");
            for h in &self.hotspots {
                out.push_str(&format!(
                    "  - {} [{}] (cost {}, {} issues): {}\n",
                    h.target_file,
                    h.scope,
                    h.flow_cost,
                    h.issue_count,
                    h.codes.join(", ")
                ));
            }
        }

        out.push_str("\nWhat CAN be done next (batch recommendations):\n");
        if self.can_do_now.is_empty() {
            out.push_str("  - [do_now] None remaining (runtime auto-fixable floor reached).\n");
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
