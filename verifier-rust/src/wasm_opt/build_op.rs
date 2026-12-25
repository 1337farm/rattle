// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Clean-room, zero-dependency BuildOp static structural analyzer:
//! - Arbitrary-depth loop nesting histograms (`[u64; 16]` + `>=16` overflow bucket)
//! - Exact call-graph extraction + Tarjan's Strongly Connected Components (direct &
//!   mutual recursion) + condensed DAG max call-chain depth
//! - Statically unbounded loop detection (WASM exit-target analysis, JS/TS, WGSL/GLSL)
//! - Structural performance/correctness defect detection (`memory.grow`/`call_indirect`/
//!   `int_div` in WASM loops; Zero-rAF violations, forced reflow & DOM alloc in JS loops;
//!   workgroup barriers in divergent shader branches)
//! - Machine-readable & human/LLM-actionable baseline remediation diagnostics.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildOpSeverity {
    Error,
    Warn,
    Info,
}

impl BuildOpSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            BuildOpSeverity::Error => "error",
            BuildOpSeverity::Warn => "warn",
            BuildOpSeverity::Info => "info",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildOpDiagnostic {
    pub code: &'static str,
    pub severity: BuildOpSeverity,
    pub target: String,
    pub measured: String,
    pub remediation: String,
}


fn fmt_kv(prefix: &str, v: impl std::fmt::Display) -> String {
    let mut s = String::with_capacity(prefix.len() + 16);
    let _ = write!(s, "{prefix}{v}");
    s
}

fn fmt_join2(a: &str, sep: &str, b: impl std::fmt::Display) -> String {
    let mut s = String::with_capacity(a.len() + sep.len() + 16);
    let _ = write!(s, "{a}{sep}{b}");
    s
}

pub(crate) fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl BuildOpDiagnostic {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"code\":{},\"severity\":{},\"target\":{},\"measured\":{},\"remediation\":{}}}",
            json_esc(self.code),
            json_esc(self.severity.as_str()),
            json_esc(&self.target),
            json_esc(&self.measured),
            json_esc(&self.remediation),
        )
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct BuildOpSummary {
    pub wasm_files: u64,
    pub js_ts_files: u64,
    pub html_files: u64,
    pub shader_files: u64,
    pub wasm_funcs: u64,
    pub wasm_max_loop_depth: u64,
    pub wasm_loop_depth_hist: [u64; 16],
    pub wasm_loops_depth_ge_16: u64,
    pub wasm_max_call_depth: u64,
    pub wasm_direct_recursion: u64,
    pub wasm_mutual_recursion_sccs: u64,
    pub wasm_unbounded_loops: u64,
    pub wasm_mem_grow_in_loops: u64,
    pub wasm_indirect_calls_in_loops: u64,
    pub wasm_int_divs_in_loops: u64,
    pub js_funcs: u64,
    pub js_max_loop_depth: u64,
    pub js_direct_recursion: u64,
    pub js_mutual_recursion_sccs: u64,
    pub js_unbounded_loops: u64,
    pub js_raf_violations: u64,
    pub js_reflow_in_loops: u64,
    pub js_dom_alloc_in_loops: u64,
    pub shader_unbounded_loops: u64,
    pub shader_barrier_in_branch: u64,
    pub wasm_tail_calls: u64,
    pub wasm_gc_alloc_in_loops: u64,
    pub chrome_only_apis: u64,
    pub node_sync_io: u64,
    pub js_dynamic_eval: u64,
    pub js_document_write: u64,
    pub js_sync_xhr: u64,
    pub css_files: u64,
    pub css_perf_issues: u64,
    pub html_blocking_scripts: u64,
    pub html_inline_handlers: u64,
    pub rust_files: u64,
    pub rust_funcs: u64,
    pub rust_direct_recursion: u64,
    pub rust_mutual_recursion_sccs: u64,
    pub rust_unbounded_loops: u64,
    pub rust_unsafe_blocks: u64,
    pub rust_panic_calls: u64,
    pub rust_alloc_in_loops: u64,
    pub rust_await_in_loops: u64,
    pub rattle_files: u64,
    pub rattle_funcs: u64,
    pub rattle_direct_recursion: u64,
    pub rattle_mutual_recursion_sccs: u64,
    pub rattle_unbounded_loops: u64,
    pub rattle_unsafe_blocks: u64,
    pub rattle_contracts: u64,
    pub python_files: u64,
    pub python_funcs: u64,
    pub python_direct_recursion: u64,
    pub python_mutual_recursion_sccs: u64,
    pub python_unbounded_loops: u64,
    pub python_dynamic_eval: u64,
    pub errors: u64,
    pub warnings: u64,
    pub infos: u64,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct BuildOpReport {
    pub summary: BuildOpSummary,
    pub diagnostics: Vec<BuildOpDiagnostic>,
}

impl BuildOpReport {
    pub(super) fn push_diag(&mut self, d: BuildOpDiagnostic) {
        match d.severity {
            BuildOpSeverity::Error => self.summary.errors += 1,
            BuildOpSeverity::Warn => self.summary.warnings += 1,
            BuildOpSeverity::Info => self.summary.infos += 1,
        }
        self.diagnostics.push(d);
    }

    pub fn to_json(&self) -> String {
        let s = &self.summary;
        let hist: Vec<String> = s.wasm_loop_depth_hist.iter().map(|v| v.to_string()).collect();
        let diags: Vec<String> = self.diagnostics.iter().map(|d| d.to_json()).collect();
        format!(
            "{{\"schema\":\"rattle.build_op.v2\",\"summary\":{{\"wasm_files\":{},\"js_ts_files\":{},\"html_files\":{},\"shader_files\":{},\"wasm_funcs\":{},\"wasm_max_loop_depth\":{},\"wasm_loop_depth_hist\":[{}],\"wasm_loops_depth_ge_16\":{},\"wasm_max_call_depth\":{},\"wasm_direct_recursion\":{},\"wasm_mutual_recursion_sccs\":{},\"wasm_unbounded_loops\":{},\"wasm_mem_grow_in_loops\":{},\"wasm_indirect_calls_in_loops\":{},\"wasm_int_divs_in_loops\":{},\"wasm_tail_calls\":{},\"wasm_gc_alloc_in_loops\":{},\"js_funcs\":{},\"js_max_loop_depth\":{},\"js_direct_recursion\":{},\"js_mutual_recursion_sccs\":{},\"js_unbounded_loops\":{},\"js_raf_violations\":{},\"js_reflow_in_loops\":{},\"js_dom_alloc_in_loops\":{},\"chrome_only_apis\":{},\"node_sync_io\":{},\"js_dynamic_eval\":{},\"js_document_write\":{},\"js_sync_xhr\":{},\"css_files\":{},\"css_perf_issues\":{},\"html_blocking_scripts\":{},\"html_inline_handlers\":{},\"shader_unbounded_loops\":{},\"shader_barrier_in_branch\":{},\"rust_files\":{},\"rust_funcs\":{},\"rust_direct_recursion\":{},\"rust_mutual_recursion_sccs\":{},\"rust_unbounded_loops\":{},\"rust_unsafe_blocks\":{},\"rust_panic_calls\":{},\"rust_alloc_in_loops\":{},\"rust_await_in_loops\":{},\"rattle_files\":{},\"rattle_funcs\":{},\"rattle_direct_recursion\":{},\"rattle_mutual_recursion_sccs\":{},\"rattle_unbounded_loops\":{},\"rattle_unsafe_blocks\":{},\"rattle_contracts\":{},\"python_files\":{},\"python_funcs\":{},\"python_direct_recursion\":{},\"python_mutual_recursion_sccs\":{},\"python_unbounded_loops\":{},\"python_dynamic_eval\":{},\"errors\":{},\"warnings\":{},\"infos\":{}}},\"diagnostics\":[{}]}}",
            s.wasm_files,
            s.js_ts_files,
            s.html_files,
            s.shader_files,
            s.wasm_funcs,
            s.wasm_max_loop_depth,
            hist.join(","),
            s.wasm_loops_depth_ge_16,
            s.wasm_max_call_depth,
            s.wasm_direct_recursion,
            s.wasm_mutual_recursion_sccs,
            s.wasm_unbounded_loops,
            s.wasm_mem_grow_in_loops,
            s.wasm_indirect_calls_in_loops,
            s.wasm_int_divs_in_loops,
            s.wasm_tail_calls,
            s.wasm_gc_alloc_in_loops,
            s.js_funcs,
            s.js_max_loop_depth,
            s.js_direct_recursion,
            s.js_mutual_recursion_sccs,
            s.js_unbounded_loops,
            s.js_raf_violations,
            s.js_reflow_in_loops,
            s.js_dom_alloc_in_loops,
            s.chrome_only_apis,
            s.node_sync_io,
            s.js_dynamic_eval,
            s.js_document_write,
            s.js_sync_xhr,
            s.css_files,
            s.css_perf_issues,
            s.html_blocking_scripts,
            s.html_inline_handlers,
            s.shader_unbounded_loops,
            s.shader_barrier_in_branch,
            s.rust_files,
            s.rust_funcs,
            s.rust_direct_recursion,
            s.rust_mutual_recursion_sccs,
            s.rust_unbounded_loops,
            s.rust_unsafe_blocks,
            s.rust_panic_calls,
            s.rust_alloc_in_loops,
            s.rust_await_in_loops,
            s.rattle_files,
            s.rattle_funcs,
            s.rattle_direct_recursion,
            s.rattle_mutual_recursion_sccs,
            s.rattle_unbounded_loops,
            s.rattle_unsafe_blocks,
            s.rattle_contracts,
            s.python_files,
            s.python_funcs,
            s.python_direct_recursion,
            s.python_mutual_recursion_sccs,
            s.python_unbounded_loops,
            s.python_dynamic_eval,
            s.errors,
            s.warnings,
            s.infos,
            diags.join(","),
        )
    }
}

// =============================================================================
// 1. Clean-Room Tarjan's Strongly Connected Components & Condensed DAG Depth
// =============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallGraphAnalysis {
    pub direct_recursive: Vec<usize>,
    pub mutual_sccs: Vec<Vec<usize>>,
    pub max_dag_depth: u64,
}

/// Iterative-safe clean-room Tarjan SCC + condensed DAG longest-path depth.
/// `adj[u]` lists all callees `v < adj.len()`.
pub fn analyze_call_graph(adj: &[Vec<usize>]) -> CallGraphAnalysis {
    let n = adj.len();
    let mut index = 0usize;
    let mut indices = vec![usize::MAX; n];
    let mut lowlink = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::with_capacity(n);
    let mut sccs: Vec<Vec<usize>> = Vec::new();
    let mut comp_of = vec![0usize; n];

    // Explicit-stack iterative Tarjan SCC (zero host recursion even on 50k+ node call graphs)
    let mut work: Vec<(usize, usize)> = Vec::with_capacity(n);
    for start in 0..n {
        if indices[start] != usize::MAX {
            continue;
        }
        indices[start] = index;
        lowlink[start] = index;
        index += 1;
        stack.push(start);
        on_stack[start] = true;
        work.push((start, 0));

        while let Some((v, ei)) = work.last_mut() {
            let v_node = *v;
            if *ei < adj[v_node].len() {
                let w = adj[v_node][*ei];
                *ei += 1;
                if w >= n {
                    continue;
                }
                if indices[w] == usize::MAX {
                    indices[w] = index;
                    lowlink[w] = index;
                    index += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    work.push((w, 0));
                } else if on_stack[w] && indices[w] < lowlink[v_node] {
                    lowlink[v_node] = indices[w];
                }
            } else {
                work.pop();
                if lowlink[v_node] == indices[v_node] {
                    let cid = sccs.len();
                    let mut comp = Vec::with_capacity(4);
                    while let Some(w) = stack.pop() {
                        on_stack[w] = false;
                        comp_of[w] = cid;
                        comp.push(w);
                        if w == v_node {
                            break;
                        }
                    }
                    comp.sort_unstable();
                    sccs.push(comp);
                }
                if let Some(&(parent, _)) = work.last() {
                    if lowlink[v_node] < lowlink[parent] {
                        lowlink[parent] = lowlink[v_node];
                    }
                }
            }
        }
    }

    let mut direct_recursive = Vec::new();
    for (u, edges) in adj.iter().enumerate() {
        if edges.contains(&u) {
            direct_recursive.push(u);
        }
    }

    // Tarjan emits SCCs in reverse topological order: for any edge u -> v in
    // distinct components, comp_of[v] < comp_of[u]. Compute longest DAG path.
    let num_c = sccs.len();
    let mut dag_depth = vec![0u64; num_c];
    for c in 0..num_c {
        let mut best = 0u64;
        for &u in &sccs[c] {
            for &v in &adj[u] {
                if v < n {
                    let cv = comp_of[v];
                    if cv != c && dag_depth[cv] + 1 > best {
                        best = dag_depth[cv] + 1;
                    }
                }
            }
        }
        dag_depth[c] = best;
    }
    let max_dag_depth = dag_depth.into_iter().max().unwrap_or(0);
    let mut mutual_sccs: Vec<Vec<usize>> = sccs
        .into_iter()
        .filter(|c| c.len() >= 2)
        .collect();
    mutual_sccs.sort();

    CallGraphAnalysis {
        direct_recursive,
        mutual_sccs,
        max_dag_depth,
    }
}

// =============================================================================
// 2. WASM Deep-Loop, Unbounded-Loop & Call-Graph Recursion Analyzer
// =============================================================================

fn read_uleb32(buf: &[u8], i: &mut usize) -> Result<u32, String> {
    let mut res = 0u32;
    let mut shift = 0u32;
    for _ in 0..5 {
        if *i >= buf.len() {
            return Err("truncated uleb32".into());
        }
        let b = buf[*i];
        *i += 1;
        res |= ((b & 0x7F) as u32) << shift;
        if (b & 0x80) == 0 {
            return Ok(res);
        }
        shift += 7;
    }
    Err("overlong uleb32".into())
}

fn read_uleb64(buf: &[u8], i: &mut usize) -> Result<u64, String> {
    let mut res = 0u64;
    let mut shift = 0u32;
    for _ in 0..10 {
        if *i >= buf.len() {
            return Err("truncated uleb64".into());
        }
        let b = buf[*i];
        *i += 1;
        res |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            return Ok(res);
        }
        shift += 7;
    }
    Err("overlong uleb64".into())
}

fn read_sleb64(buf: &[u8], i: &mut usize) -> Result<i64, String> {
    let mut res = 0i64;
    let mut shift = 0u32;
    for _ in 0..10 {
        if *i >= buf.len() {
            return Err("truncated sleb64".into());
        }
        let b = buf[*i];
        *i += 1;
        res |= ((b & 0x7F) as i64) << shift;
        shift += 7;
        if (b & 0x80) == 0 {
            if shift < 64 && (b & 0x40) != 0 {
                res |= !0i64 << shift;
            }
            return Ok(res);
        }
    }
    Err("overlong sleb64".into())
}

#[derive(Clone, Copy)]
struct WasmCfFrame {
    is_loop: bool,
    is_if: bool,
    has_branch_to_self: bool,
    /// For `loop` frames: whether any instruction inside exits strictly outside this loop
    has_outward_exit: bool,
    /// Unconditional `br` back-edge targeting this loop (`0x0C`)
    has_uncond_back_edge: bool,
    /// Conditional `br_if` back-edge targeting this loop (`0x0D`): falls through `end` when false
    has_cond_back_edge: bool,
    /// Inner `unreachable` (`0x00`) trap/dead-code tail
    has_unreachable: bool,
}

fn mark_outward_exits(cf: &mut [WasmCfFrame], rel_depth: u32, is_conditional: bool) {
    // Target block is `cf.len() - 1 - rel_depth` (or function return if `rel_depth >= cf.len()`).
    // Any `loop` frame STRICTLY INSIDE the target gets `has_outward_exit = true`.
    // If the target itself IS a `loop` frame, record unconditional `br` vs conditional `br_if`.
    let n = cf.len();
    let d = rel_depth as usize;
    if d >= n {
        for f in cf.iter_mut() {
            if f.is_loop {
                f.has_outward_exit = true;
            }
        }
        return;
    }
    let target_idx = n - 1 - d;
    if cf[target_idx].is_loop {
        // A `br` inside a nested `if` or inside a `block` that has a branch
        // skipping past it only executes conditionally; falling out of that
        // frame reaches the loop `end` and terminates the loop.
        let nested_bypass = cf[target_idx + 1..]
            .iter()
            .any(|f| f.is_if || (!f.is_loop && f.has_branch_to_self));
        if is_conditional || nested_bypass {
            cf[target_idx].has_cond_back_edge = true;
        } else {
            cf[target_idx].has_uncond_back_edge = true;
        }
    } else {
        cf[target_idx].has_branch_to_self = true;
    }
    for f in cf.iter_mut().skip(target_idx + 1) {
        if f.is_loop {
            f.has_outward_exit = true;
        }
    }
}

pub fn analyze_wasm_build_op(wasm: &[u8], label: &str, report: &mut BuildOpReport) -> Result<(), String> {
    if wasm.len() < 8 || &wasm[0..8] != b"\x00asm\x01\x00\x00\x00" {
        return Err("invalid WebAssembly magic/version header".into());
    }
    report.summary.wasm_files += 1;

    let mut num_func_imports = 0u32;
    let mut export_names: BTreeMap<u32, String> = BTreeMap::new();
    let mut code_slice: Option<&[u8]> = None;

    let mut i = 8usize;
    while i < wasm.len() {
        let sid = wasm[i];
        i += 1;
        let slen = read_uleb32(wasm, &mut i)? as usize;
        if slen > wasm.len().saturating_sub(i) {
            return Err(format!("section {sid} truncated"));
        }
        let sec = &wasm[i..i + slen];
        let mut p = 0usize;
        match sid {
            2 => {
                // Import section: count function imports (kind == 0x00)
                let cnt = read_uleb32(sec, &mut p)?;
                for _ in 0..cnt {
                    let mlen = read_uleb32(sec, &mut p)? as usize;
                    if mlen > sec.len().saturating_sub(p) {
                        return Err("truncated import module".into());
                    }
                    p += mlen;
                    let nlen = read_uleb32(sec, &mut p)? as usize;
                    if nlen > sec.len().saturating_sub(p) {
                        return Err("truncated import name".into());
                    }
                    p += nlen;
                    if p >= sec.len() {
                        return Err("truncated import kind".into());
                    }
                    let kind = sec[p];
                    p += 1;
                    match kind {
                        0x00 => {
                            num_func_imports += 1;
                            let _ = read_uleb32(sec, &mut p)?;
                        }
                        0x01 => {
                            if p >= sec.len() {
                                return Err("truncated table import".into());
                            }
                            p += 1; // reftype
                            if p >= sec.len() {
                                return Err("truncated table limits".into());
                            }
                            let flags = sec[p];
                            p += 1;
                            let _ = read_uleb32(sec, &mut p)?;
                            if (flags & 1) != 0 {
                                let _ = read_uleb32(sec, &mut p)?;
                            }
                        }
                        0x02 => {
                            if p >= sec.len() {
                                return Err("truncated memory limits".into());
                            }
                            let flags = sec[p];
                            p += 1;
                            let _ = read_uleb64(sec, &mut p)?;
                            if (flags & 1) != 0 {
                                let _ = read_uleb64(sec, &mut p)?;
                            }
                        }
                        0x03 => {
                            if 2 > sec.len().saturating_sub(p) {
                                return Err("truncated global import".into());
                            }
                            p += 2;
                        }
                        _ => break,
                    }
                }
            }
            7 => {
                // Export section: map function index -> export name
                let cnt = read_uleb32(sec, &mut p)?;
                for _ in 0..cnt {
                    let nlen = read_uleb32(sec, &mut p)? as usize;
                    if nlen > sec.len().saturating_sub(p) {
                        return Err("truncated export name".into());
                    }
                    let name = String::from_utf8_lossy(&sec[p..p + nlen]).into_owned();
                    p += nlen;
                    if p >= sec.len() {
                        return Err("truncated export kind".into());
                    }
                    let kind = sec[p];
                    p += 1;
                    let idx = read_uleb32(sec, &mut p)?;
                    if kind == 0x00 {
                        export_names.entry(idx).or_insert(name);
                    }
                }
            }
            10 => {
                code_slice = Some(sec);
            }
            _ => {}
        }
        i += slen;
    }

    let Some(code) = code_slice else {
        return Ok(());
    };
    let mut c = 0usize;
    let fn_count = read_uleb32(code, &mut c)? as usize;
    report.summary.wasm_funcs += fn_count as u64;

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); fn_count];
    let mut cf: Vec<WasmCfFrame> = Vec::with_capacity(32);

    let fn_label = |local_idx: usize, exports: &BTreeMap<u32, String>, n_imp: u32| -> String {
        let abs = n_imp + local_idx as u32;
        if let Some(name) = exports.get(&abs) {
            format!("{label}::fn[{abs}] ({name})")
        } else {
            format!("{label}::fn[{abs}]")
        }
    };

    for local_fn in 0..fn_count {
        let body_len = read_uleb32(code, &mut c)? as usize;
        if body_len > code.len().saturating_sub(c) {
            return Err("function body truncated".into());
        }
        let body_end = c + body_len;
        let body = &code[..body_end];
        let local_decls = read_uleb32(body, &mut c)?;
        for _ in 0..local_decls {
            let _ = read_uleb32(body, &mut c)?;
            if c >= body_end {
                return Err("local type truncated".into());
            }
            c += 1;
        }

        cf.clear();
        let mut loop_depth = 0u64;
        let mut fn_max_loop_depth = 0u64;
        let mut fn_unbounded_loops = 0u64;
        let mut fn_mem_grow_in_loops = 0u64;
        let mut fn_indirect_in_loops = 0u64;
        let mut fn_int_div_in_loops = 0u64;
        let mut callees: BTreeSet<usize> = BTreeSet::new();

        while c < body_end {
            let op = body[c];
            c += 1;
            match op {
                0x02..=0x04 => {
                    if c >= body_end {
                        return Err("blocktype truncated".into());
                    }
                    let bt = body[c];
                    if bt == 0x40 || (0x70..=0x7F).contains(&bt) || bt == 0x6F {
                        c += 1;
                    } else {
                        let _ = read_sleb64(body, &mut c)?;
                    }
                    let is_loop = op == 0x03;
                    let is_if = op == 0x04;
                    cf.push(WasmCfFrame {
                        is_loop,
                        is_if,
                        has_branch_to_self: false,
                        has_outward_exit: false,
                        has_uncond_back_edge: false,
                        has_cond_back_edge: false,
                        has_unreachable: false,
                    });
                    if is_loop {
                        loop_depth += 1;
                        if loop_depth > fn_max_loop_depth {
                            fn_max_loop_depth = loop_depth;
                        }
                        if loop_depth > report.summary.wasm_max_loop_depth {
                            report.summary.wasm_max_loop_depth = loop_depth;
                        }
                        let bucket = (loop_depth - 1) as usize;
                        if bucket < 16 {
                            report.summary.wasm_loop_depth_hist[bucket] += 1;
                        } else {
                            report.summary.wasm_loops_depth_ge_16 += 1;
                        }
                    }
                }
                0x0B => {
                    if let Some(frame) = cf.pop() {
                        if frame.is_loop {
                            loop_depth = loop_depth.saturating_sub(1);
                            // Conservative zero-false-positive rule: a WASM loop is statically
                            // unbounded only with an unconditional `br 0` back-edge, zero outward
                            // exits, zero conditional `br_if 0` fallthroughs, and no `unreachable`.
                            if frame.has_uncond_back_edge
                                && !frame.has_outward_exit
                                && !frame.has_cond_back_edge
                                && !frame.has_unreachable
                            {
                                fn_unbounded_loops += 1;
                            }
                        }
                    }
                }
                0x00 => {
                    for f in cf.iter_mut() {
                        if f.is_loop {
                            f.has_unreachable = true;
                        }
                    }
                }
                0x08 => {
                    let _ = read_uleb32(body, &mut c)?;
                    for f in cf.iter_mut() {
                        if f.is_loop {
                            f.has_outward_exit = true;
                        }
                    }
                }
                0x0A => {
                    for f in cf.iter_mut() {
                        if f.is_loop {
                            f.has_outward_exit = true;
                        }
                    }
                }
                0x0C => {
                    let depth = read_uleb32(body, &mut c)?;
                    mark_outward_exits(&mut cf, depth, false);
                }
                0x0D => {
                    let depth = read_uleb32(body, &mut c)?;
                    mark_outward_exits(&mut cf, depth, true);
                }
                0x0E => {
                    let n = read_uleb32(body, &mut c)?;
                    if (n as usize) >= body_end.saturating_sub(c) {
                        return Err("truncated br_table targets".into());
                    }
                    for _ in 0..=n {
                        let depth = read_uleb32(body, &mut c)?;
                        mark_outward_exits(&mut cf, depth, true);
                    }
                }
                0x0F => {
                    // return exits every active loop frame
                    for f in cf.iter_mut() {
                        if f.is_loop {
                            f.has_outward_exit = true;
                        }
                    }
                }
                0x10 => {
                    let target = read_uleb32(body, &mut c)?;
                    if target >= num_func_imports {
                        let local_target = (target - num_func_imports) as usize;
                        if local_target < fn_count {
                            callees.insert(local_target);
                        }
                    }
                }
                0x11 => {
                    let _ = read_uleb32(body, &mut c)?;
                    let _ = read_uleb32(body, &mut c)?;
                    if loop_depth > 0 {
                        fn_indirect_in_loops += 1;
                    }
                }
                0x12 => {
                    // WASM tail call (`return_call`): bounded-stack, NOT added to recursion edges.
                    let _ = read_uleb32(body, &mut c)?;
                    report.summary.wasm_tail_calls += 1;
                    for f in cf.iter_mut() {
                        if f.is_loop {
                            f.has_outward_exit = true;
                        }
                    }
                }
                0x13 => {
                    // WASM indirect tail call (`return_call_indirect`)
                    let _ = read_uleb32(body, &mut c)?;
                    let _ = read_uleb32(body, &mut c)?;
                    report.summary.wasm_tail_calls += 1;
                    for f in cf.iter_mut() {
                        if f.is_loop {
                            f.has_outward_exit = true;
                        }
                    }
                }
                0x1C => {
                    let n = read_uleb32(body, &mut c)? as usize;
                    if n > body_end.saturating_sub(c) {
                        return Err("truncated select_t".into());
                    }
                    c += n;
                }
                0x20..=0x26 | 0x3F | 0xD2 => {
                    let _ = read_uleb32(body, &mut c)?;
                }
                0x40 => {
                    let _ = read_uleb32(body, &mut c)?;
                    if loop_depth > 0 {
                        fn_mem_grow_in_loops += 1;
                    }
                }
                0x28..=0x3E => {
                    let _ = read_uleb32(body, &mut c)?;
                    let _ = read_uleb64(body, &mut c)?;
                }
                0x41 | 0x42 | 0xD0 => {
                    let _ = read_sleb64(body, &mut c)?;
                }
                0x43 => {
                    if 4 > body_end.saturating_sub(c) {
                        return Err("truncated f32.const".into());
                    }
                    c += 4;
                }
                0x44 => {
                    if 8 > body_end.saturating_sub(c) {
                        return Err("truncated f64.const".into());
                    }
                    c += 8;
                }
                0x6D..=0x70 | 0x7F..=0x82 => {
                    if loop_depth > 0 {
                        fn_int_div_in_loops += 1;
                    }
                }
                0xFB => {
                    // WASM GC prefix: decode exact immediate arities & count allocs in loops.
                    let sub = read_uleb32(body, &mut c)?;
                    match sub {
                        0 | 1 | 6 | 7 => {
                            let _ = read_uleb32(body, &mut c)?;
                            if loop_depth > 0 {
                                report.summary.wasm_gc_alloc_in_loops += 1;
                            }
                        }
                        8..=10 => {
                            let _ = read_uleb32(body, &mut c)?;
                            let _ = read_uleb32(body, &mut c)?;
                            if loop_depth > 0 {
                                report.summary.wasm_gc_alloc_in_loops += 1;
                            }
                        }
                        2..=5 | 17 => {
                            let _ = read_uleb32(body, &mut c)?;
                            let _ = read_uleb32(body, &mut c)?;
                        }
                        11..=14 | 16 => {
                            let _ = read_uleb32(body, &mut c)?;
                        }
                        _ => {}
                    }
                }
                0xFC => {
                    let sub = read_uleb32(body, &mut c)?;
                    match sub {
                        8 | 10 | 12 | 14 => {
                            let _ = read_uleb32(body, &mut c)?;
                            let _ = read_uleb32(body, &mut c)?;
                        }
                        9 | 11 | 13 | 15..=17 => {
                            let _ = read_uleb32(body, &mut c)?;
                        }
                        _ => {}
                    }
                }
                0xFD => {
                    let sub = read_uleb32(body, &mut c)?;
                    match sub {
                        0..=11 | 92 | 93 => {
                            let _ = read_uleb32(body, &mut c)?;
                            let _ = read_uleb64(body, &mut c)?;
                        }
                        84..=91 => {
                            let _ = read_uleb32(body, &mut c)?;
                            let _ = read_uleb64(body, &mut c)?;
                            if c >= body_end {
                                return Err("truncated v128 lane".into());
                            }
                            c += 1;
                        }
                        12 | 13 => {
                            if 16 > body_end.saturating_sub(c) {
                                return Err("truncated v128.const".into());
                            }
                            c += 16;
                        }
                        21..=34 => {
                            if c >= body_end {
                                return Err("truncated v128 lane".into());
                            }
                            c += 1;
                        }
                        _ => {}
                    }
                }
                0xFE => {
                    let sub = read_uleb32(body, &mut c)?;
                    if sub == 0x03 {
                        if c >= body_end {
                            return Err("truncated atomic.fence".into());
                        }
                        c += 1;
                    } else {
                        let _ = read_uleb32(body, &mut c)?;
                        let _ = read_uleb64(body, &mut c)?;
                    }
                }
                _ => {}
            }
        }

        adj[local_fn] = callees.into_iter().collect();
        let target = fn_label(local_fn, &export_names, num_func_imports);

        if fn_unbounded_loops > 0 {
            report.summary.wasm_unbounded_loops += fn_unbounded_loops;
            report.push_diag(BuildOpDiagnostic {
                code: "WASM_UNBOUNDED_LOOP",
                severity: BuildOpSeverity::Error,
                target: target.to_owned(),
                measured: fmt_kv("unbounded_loops=", fn_unbounded_loops),
                remediation: "Add a provable monotone induction bound and outward `br_if` or `return` exit targeting outside the loop block; replace spin loops with event-driven signaling.".into(),
            });
        }
        if fn_mem_grow_in_loops > 0 {
            report.summary.wasm_mem_grow_in_loops += fn_mem_grow_in_loops;
            report.push_diag(BuildOpDiagnostic {
                code: "WASM_MEM_GROW_IN_LOOP",
                severity: BuildOpSeverity::Error,
                target: target.to_owned(),
                measured: fmt_kv("memory_grow_in_loops=", fn_mem_grow_in_loops),
                remediation: "Hoist allocation outside the loop and pre-reserve a fixed RSAB/scratch arena capacity before entering the loop.".into(),
            });
        }
        if fn_indirect_in_loops > 0 {
            report.summary.wasm_indirect_calls_in_loops += fn_indirect_in_loops;
            report.push_diag(BuildOpDiagnostic {
                code: "WASM_INDIRECT_CALL_IN_LOOP",
                severity: BuildOpSeverity::Warn,
                target: target.to_owned(),
                measured: fmt_kv("call_indirect_in_loops=", fn_indirect_in_loops),
                remediation: "Devirtualize or hoist the indirect dispatch outside the hot loop so the callee is statically known and inlinable.".into(),
            });
        }
        if fn_int_div_in_loops > 0 {
            report.summary.wasm_int_divs_in_loops += fn_int_div_in_loops;
            report.push_diag(BuildOpDiagnostic {
                code: "WASM_INT_DIV_IN_LOOP",
                severity: BuildOpSeverity::Info,
                target: target.to_owned(),
                measured: fmt_kv("int_divs_in_loops=", fn_int_div_in_loops),
                remediation: "Replace power-of-two divisors with shifts/masks or precompute Barrett/reciprocal multiplier outside the loop.".into(),
            });
        }
        if fn_max_loop_depth >= 4 {
            report.push_diag(BuildOpDiagnostic {
                code: "WASM_DEEP_LOOP_NESTING",
                severity: BuildOpSeverity::Warn,
                target: target.to_owned(),
                measured: fmt_kv("max_loop_depth=", fn_max_loop_depth),
                remediation: "Flatten or tile nested loops (depth >= 4), hoist loop-invariant loads/strides, and consider SIMD128 vectorization on the innermost stride.".into(),
            });
        }
    }

    let cg = analyze_call_graph(&adj);
    if cg.max_dag_depth > report.summary.wasm_max_call_depth {
        report.summary.wasm_max_call_depth = cg.max_dag_depth;
    }
    for u in cg.direct_recursive {
        report.summary.wasm_direct_recursion += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "WASM_DIRECT_RECURSION",
            severity: BuildOpSeverity::Warn,
            target: fn_label(u, &export_names, num_func_imports),
            measured: "self_edge=1".into(),
            remediation: "Convert direct recursion to an explicit bounded loop (or fixed-capacity scratch stack) to guarantee bounded WASM shadow-stack usage and eliminate call overhead.".into(),
        });
    }
    for scc in cg.mutual_sccs {
        report.summary.wasm_mutual_recursion_sccs += 1;
        let members: Vec<String> = scc
            .iter()
            .map(|&u| fn_label(u, &export_names, num_func_imports))
            .collect();
        report.push_diag(BuildOpDiagnostic {
            code: "WASM_MUTUAL_RECURSION",
            severity: BuildOpSeverity::Warn,
            target: members.join(" <-> "),
            measured: fmt_kv("scc_size=", scc.len()),
            remediation: "Break mutual recursion cycle into a trampoline/state-machine loop with an explicit bounded work stack to guarantee stack safety and static termination.".into(),
        });
    }

    Ok(())
}

// =============================================================================
// 3. JS / TS / HTML `<script>` Deep-Loop, Recursion & Structural Defect Analyzer
// =============================================================================

fn strip_comments_keep_newlines(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\'' || c == b'"' || c == b'`' {
            let q = c;
            out.push(c);
            i += 1;
            while i < b.len() {
                let ch = b[i];
                out.push(ch);
                i += 1;
                if ch == b'\\' && i < b.len() {
                    out.push(b[i]);
                    i += 1;
                } else if ch == q {
                    break;
                }
            }
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                if b[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_ident_b(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn find_matching_delim(b: &[u8], open_pos: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < b.len() {
        let c = b[i];
        if c == b'\'' || c == b'"' || c == b'`' {
            let q = c;
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn contains_tok(src: &str, tok: &str) -> bool {
    let b = src.as_bytes();
    let n = tok.as_bytes();
    if n.is_empty() || b.len() < n.len() {
        return false;
    }
    let mut i = 0usize;
    while i + n.len() <= b.len() {
        if &b[i..i + n.len()] == n {
            let prev_ok = i == 0 || !is_ident_b(b[i - 1]);
            let next_ok = i + n.len() == b.len() || !is_ident_b(b[i + n.len()]);
            if prev_ok && next_ok {
                return true;
            }
            i += n.len();
        } else {
            i += 1;
        }
    }
    false
}

fn is_unbounded_cond(cond: &str) -> bool {
    let compact: String = cond.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    matches!(compact.as_str(), "true" | "1" | ";;")
}

fn is_sync_js_hof(name: &str) -> bool {
    matches!(
        name,
        "forEach"
            | "map"
            | "filter"
            | "reduce"
            | "reduceRight"
            | "some"
            | "every"
            | "find"
            | "findIndex"
            | "findLast"
            | "findLastIndex"
            | "flatMap"
            | "sort"
    )
}

fn skip_ws_bytes(bb: &[u8], mut i: usize, end: usize) -> usize {
    while i < end && bb[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn js_arrow_body_range(bb: &[u8], after_arrow: usize, end: usize) -> (usize, usize, usize) {
    let bs = skip_ws_bytes(bb, after_arrow, end);
    if bs >= end {
        return (end, end, end);
    }
    if bb[bs] == b'{' {
        if let Some(bend) = find_matching_delim(&bb[..end], bs, b'{', b'}') {
            return (bs + 1, bend, bend + 1);
        }
        return (bs + 1, end, end);
    }
    let (mut pd, mut bd, mut cd) = (0usize, 0usize, 0usize);
    let mut k = bs;
    while k < end {
        match bb[k] {
            b'(' => pd += 1,
            b')' => {
                if pd == 0 && bd == 0 && cd == 0 {
                    break;
                }
                pd = pd.saturating_sub(1);
            }
            b'[' => bd += 1,
            b']' => {
                if pd == 0 && bd == 0 && cd == 0 {
                    break;
                }
                bd = bd.saturating_sub(1);
            }
            b'{' => cd += 1,
            b'}' => {
                if pd == 0 && bd == 0 && cd == 0 {
                    break;
                }
                cd = cd.saturating_sub(1);
            }
            b',' | b';' if pd == 0 && bd == 0 && cd == 0 => break,
            _ => {}
        }
        k += 1;
    }
    (bs, k, k)
}

/// If `bb[start..end]` starts with a JS function or arrow expression (ignoring leading `async`),
/// returns `Some((body_start, body_end, expr_end))`.
fn match_js_fn_expr(bb: &[u8], start: usize, end: usize) -> Option<(usize, usize, usize)> {
    let mut s = skip_ws_bytes(bb, start, end);
    if s + 5 <= end && &bb[s..s + 5] == b"async" && (s + 5 == end || !is_ident_b(bb[s + 5])) {
        s = skip_ws_bytes(bb, s + 5, end);
    }
    if s >= end {
        return None;
    }
    if s + 8 <= end && &bb[s..s + 8] == b"function" && (s + 8 == end || !is_ident_b(bb[s + 8])) {
        let mut k = skip_ws_bytes(bb, s + 8, end);
        if k < end && bb[k] == b'*' {
            k = skip_ws_bytes(bb, k + 1, end);
        }
        while k < end && is_ident_b(bb[k]) {
            k += 1;
        }
        k = skip_ws_bytes(bb, k, end);
        if k < end && bb[k] == b'(' {
            let p_end = find_matching_delim(&bb[..end], k, b'(', b')')?;
            let bstart = skip_ws_bytes(bb, p_end + 1, end);
            if bstart < end && bb[bstart] == b'{' {
                let bend = find_matching_delim(&bb[..end], bstart, b'{', b'}')?;
                return Some((bstart + 1, bend, bend + 1));
            }
        }
        return None;
    }
    if bb[s] == b'(' {
        let p_end = find_matching_delim(&bb[..end], s, b'(', b')')?;
        let arrow = skip_ws_bytes(bb, p_end + 1, end);
        if arrow + 1 < end && bb[arrow] == b'=' && bb[arrow + 1] == b'>' {
            return Some(js_arrow_body_range(bb, arrow + 2, end));
        }
        return None;
    }
    if is_ident_b(bb[s]) {
        let mut k = s;
        while k < end && is_ident_b(bb[k]) {
            k += 1;
        }
        let arrow = skip_ws_bytes(bb, k, end);
        if arrow + 1 < end && bb[arrow] == b'=' && bb[arrow + 1] == b'>' {
            return Some(js_arrow_body_range(bb, arrow + 2, end));
        }
    }
    None
}

fn is_member_callee(bb: &[u8], ident_start: usize) -> bool {
    let mut k = ident_start;
    while k > 0 && bb[k - 1].is_ascii_whitespace() {
        k -= 1;
    }
    k > 0 && bb[k - 1] == b'.'
}

fn is_invoked_next(bb: &[u8], after: usize, end: usize) -> bool {
    let k = skip_ws_bytes(bb, after, end);
    k < end && bb[k] == b'('
}

/// Iteratively collects synchronous call edges from a JS function body, skipping
/// deferred closures (nested `function` / arrow expressions) while still scanning:
/// - eager expressions in argument lists (e.g., `setTimeout(walk(), 10)`),
/// - direct callback arguments to synchronous HOFs (e.g., `forEach`, `map`, `filter`),
/// - immediately-invoked function expressions (IIFEs).
fn scan_sync_js_call_edges(
    body: &str,
    name_to_id: &BTreeMap<&str, usize>,
    edges: &mut BTreeSet<usize>,
    work: &mut Vec<(usize, usize)>,
) {
    let bb = body.as_bytes();
    work.clear();
    work.push((0, bb.len()));
    while let Some((rstart, rend)) = work.pop() {
        let mut pos = rstart;
        while pos < rend {
            if bb[pos] == b'(' {
                if let Some(pend) = find_matching_delim(&bb[..rend], pos, b'(', b')') {
                    let after = skip_ws_bytes(bb, pend + 1, rend);
                    if after + 1 < rend && bb[after] == b'=' && bb[after + 1] == b'>' {
                        let (_, _, expr_end) = js_arrow_body_range(bb, after + 2, rend);
                        pos = expr_end;
                        continue;
                    }
                    if is_invoked_next(bb, pend + 1, rend) {
                        if let Some((bs, be, _)) = match_js_fn_expr(bb, pos + 1, pend) {
                            work.push((bs, be));
                            pos = pend + 1;
                            continue;
                        }
                    }
                }
                pos += 1;
                continue;
            }
            if is_ident_b(bb[pos]) {
                let s = pos;
                while pos < rend && is_ident_b(bb[pos]) {
                    pos += 1;
                }
                let tok = &body[s..pos];
                if tok == "function" {
                    if let Some((bs, be, expr_end)) = match_js_fn_expr(bb, s, rend) {
                        if is_invoked_next(bb, expr_end, rend) {
                            work.push((bs, be));
                        }
                        pos = expr_end;
                        continue;
                    }
                }
                let look = skip_ws_bytes(bb, pos, rend);
                if look + 1 < rend && bb[look] == b'=' && bb[look + 1] == b'>' {
                    let (_, _, expr_end) = js_arrow_body_range(bb, look + 2, rend);
                    pos = expr_end;
                    continue;
                }
                if look < rend && bb[look] == b'(' {
                    if !is_member_callee(bb, s) {
                        if let Some(&v) = name_to_id.get(tok) {
                            edges.insert(v);
                        }
                    }
                    if is_sync_js_hof(tok) {
                        if let Some(cend) = find_matching_delim(&bb[..rend], look, b'(', b')') {
                            let mut astart = look + 1;
                            let (mut pd, mut bd, mut cd) = (0usize, 0usize, 0usize);
                            let mut k = astart;
                            while k <= cend {
                                let at_sep = k == cend
                                    || (bb[k] == b',' && pd == 0 && bd == 0 && cd == 0);
                                if at_sep {
                                    if let Some((bs, be, _)) = match_js_fn_expr(bb, astart, k) {
                                        work.push((bs, be));
                                    } else if astart < k {
                                        work.push((astart, k));
                                    }
                                    astart = k + 1;
                                } else {
                                    match bb[k] {
                                        b'(' => pd += 1,
                                        b')' => pd = pd.saturating_sub(1),
                                        b'[' => bd += 1,
                                        b']' => bd = bd.saturating_sub(1),
                                        b'{' => cd += 1,
                                        b'}' => cd = cd.saturating_sub(1),
                                        _ => {}
                                    }
                                }
                                k += 1;
                            }
                            pos = cend + 1;
                            continue;
                        }
                    }
                }
            } else {
                pos += 1;
            }
        }
    }
}

pub fn analyze_js_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    let clean = super::build_op_ext::mask_non_code_keep_newlines(src, true);
    super::build_op_ext::scan_js_extra_facts(&clean, label, report);
    let b = clean.as_bytes();

    // 1. Zero-rAF hard check
    if contains_tok(&clean, "requestAnimationFrame") {
        report.summary.js_raf_violations += 1;
        report.push_diag(BuildOpDiagnostic {
            code: "JS_RAF_VIOLATION",
            severity: BuildOpSeverity::Error,
            target: label.to_string(),
            measured: "requestAnimationFrame>=1".into(),
            remediation: "Remove requestAnimationFrame; drive updates strictly from user/worker/Atomics.waitAsync events (Zero-rAF standard).".into(),
        });
    }

    // 2. Collect JS function definitions (`function name(...)`, `const/let/var name = (...) => ...`,
    //    and `const/let/var name = function(...) { ... }`) for call-graph Tarjan SCC.
    let mut fn_names: Vec<&str> = Vec::new();
    let mut fn_bodies: Vec<(usize, usize)> = Vec::new();
    let mut name_to_id: BTreeMap<&str, usize> = BTreeMap::new();

    let mut i = 0usize;
    while i < b.len() {
        if !is_ident_b(b[i]) {
            i += 1;
            continue;
        }
        let s = i;
        while i < b.len() && is_ident_b(b[i]) {
            i += 1;
        }
        let kw = &clean[s..i];
        if kw == "function" {
            let mut k = skip_ws_bytes(b, i, b.len());
            if k < b.len() && b[k] == b'*' {
                k = skip_ws_bytes(b, k + 1, b.len());
            }
            let nstart = k;
            while k < b.len() && is_ident_b(b[k]) {
                k += 1;
            }
            if k > nstart {
                let name = &clean[nstart..k];
                k = skip_ws_bytes(b, k, b.len());
                if k < b.len() && b[k] == b'(' {
                    if let Some(p_end) = find_matching_delim(b, k, b'(', b')') {
                        let bstart = skip_ws_bytes(b, p_end + 1, b.len());
                        if bstart < b.len() && b[bstart] == b'{' {
                            if let Some(bend) = find_matching_delim(b, bstart, b'{', b'}') {
                                if !name_to_id.contains_key(name) {
                                    let id = fn_names.len();
                                    name_to_id.insert(name, id);
                                    fn_names.push(name);
                                    fn_bodies.push((bstart + 1, bend));
                                }
                            }
                        }
                    }
                }
            }
        } else if matches!(kw, "const" | "let" | "var") {
            let nstart = skip_ws_bytes(b, i, b.len());
            let mut nend = nstart;
            while nend < b.len() && is_ident_b(b[nend]) {
                nend += 1;
            }
            if nend > nstart {
                let eq = skip_ws_bytes(b, nend, b.len());
                if eq < b.len() && b[eq] == b'=' && (eq + 1 >= b.len() || b[eq + 1] != b'=') {
                    if let Some((bs, be, _)) = match_js_fn_expr(b, eq + 1, b.len()) {
                        let name = &clean[nstart..nend];
                        if !name_to_id.contains_key(name) {
                            let id = fn_names.len();
                            name_to_id.insert(name, id);
                            fn_names.push(name);
                            fn_bodies.push((bs, be));
                        }
                    }
                }
            }
        }
    }

    report.summary.js_funcs += fn_names.len() as u64;
    if !fn_names.is_empty() {
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); fn_names.len()];
        let mut edges: BTreeSet<usize> = BTreeSet::new();
        let mut work: Vec<(usize, usize)> = Vec::with_capacity(16);
        for (u, &(bs, be)) in fn_bodies.iter().enumerate() {
            let body = &clean[bs..be];
            edges.clear();
            scan_sync_js_call_edges(body, &name_to_id, &mut edges, &mut work);
            adj[u].extend(edges.iter().copied());
        }
        let cg = analyze_call_graph(&adj);
        for u in cg.direct_recursive {
            report.summary.js_direct_recursion += 1;
            report.push_diag(BuildOpDiagnostic {
                code: "JS_DIRECT_RECURSION",
                severity: BuildOpSeverity::Warn,
                target: fmt_join2(label, "::", &fn_names[u]),
                measured: "self_call=1".into(),
                remediation: "Convert direct recursion to an explicit iterative stack/queue loop with a hard depth cap to prevent V8 call-stack overflow on deep inputs.".into(),
            });
        }
        for scc in cg.mutual_sccs {
            report.summary.js_mutual_recursion_sccs += 1;
            let names: Vec<&str> = scc.iter().map(|&u| fn_names[u]).collect();
            report.push_diag(BuildOpDiagnostic {
                code: "JS_MUTUAL_RECURSION",
                severity: BuildOpSeverity::Warn,
                target: { let mut t = String::with_capacity(label.len() + 32); let _ = write!(t, "{label}::({})", names.join(" <-> ")); t },
                measured: fmt_kv("scc_size=", scc.len()),
                remediation: "Replace mutual recursion cycle with an explicit iterative state machine or bounded worklist.".into(),
            });
        }
    }

    // 3. Closure-aware lexical loop-nesting, unbounded loops, forced reflow & DOM alloc in loops.
    //    Deferred `function` / arrow closures suspend the enclosing `loop_depth` so callbacks
    //    registered inside a loop (e.g. `el.addEventListener("click", () => ...)`) do not inherit
    //    the registration loop's depth. Synchronous HOF callbacks (`forEach`, `map`, etc.) keep it.
    enum JsBraceScope {
        Normal,
        Loop,
        DeferredFn(u64),
    }
    let mut brace_scopes: Vec<JsBraceScope> = Vec::with_capacity(32);
    let mut deferred_braces: BTreeSet<usize> = BTreeSet::new();
    let mut sync_braces: BTreeSet<usize> = BTreeSet::new();
    let mut loop_depth = 0u64;
    let mut file_max_loop_depth = 0u64;
    let mut pending_loop_brace = false;
    let mut line = 1u64;
    let mut reflow_in_loops = 0u64;
    let mut dom_alloc_in_loops = 0u64;

    // Pre-mark opening `{` positions of deferred function / arrow bodies.
    let mut mp = 0usize;
    while mp < b.len() {
        if b[mp] == b'(' {
            if let Some(pend) = find_matching_delim(b, mp, b'(', b')') {
                let after = skip_ws_bytes(b, pend + 1, b.len());
                if after + 1 < b.len() && b[after] == b'=' && b[after + 1] == b'>' {
                    let bs = skip_ws_bytes(b, after + 2, b.len());
                    if bs < b.len() && b[bs] == b'{' {
                        if let Some(bend) = find_matching_delim(b, bs, b'{', b'}') {
                            if !is_invoked_next(b, bend + 1, b.len()) {
                                deferred_braces.insert(bs);
                            }
                        }
                    }
                }
            }
            mp += 1;
            continue;
        }
        if is_ident_b(b[mp]) {
            let ms = mp;
            while mp < b.len() && is_ident_b(b[mp]) {
                mp += 1;
            }
            let tok = &clean[ms..mp];
            if tok == "function" {
                let mut k = skip_ws_bytes(b, mp, b.len());
                if k < b.len() && b[k] == b'*' {
                    k = skip_ws_bytes(b, k + 1, b.len());
                }
                while k < b.len() && is_ident_b(b[k]) {
                    k += 1;
                }
                k = skip_ws_bytes(b, k, b.len());
                if k < b.len() && b[k] == b'(' {
                    if let Some(pend) = find_matching_delim(b, k, b'(', b')') {
                        let bs = skip_ws_bytes(b, pend + 1, b.len());
                        if bs < b.len() && b[bs] == b'{' {
                            if let Some(bend) = find_matching_delim(b, bs, b'{', b'}') {
                                if !is_invoked_next(b, bend + 1, b.len()) {
                                    deferred_braces.insert(bs);
                                }
                            }
                        }
                    }
                }
            } else if is_sync_js_hof(tok) {
                let look = skip_ws_bytes(b, mp, b.len());
                if look < b.len() && b[look] == b'(' {
                    if let Some(cend) = find_matching_delim(b, look, b'(', b')') {
                        // Direct callback arg of a synchronous HOF runs synchronously — keep loop_depth.
                        let mut astart = look + 1;
                        let (mut pd, mut bd, mut cd) = (0usize, 0usize, 0usize);
                        let mut k = astart;
                        while k <= cend {
                            let at_sep = k == cend
                                || (b[k] == b',' && pd == 0 && bd == 0 && cd == 0);
                            if at_sep {
                                if let Some((bs, _, _)) = match_js_fn_expr(b, astart, k) {
                                    if bs > 0 && bs - 1 < b.len() && b[bs - 1] == b'{' {
                                        sync_braces.insert(bs - 1);
                                    }
                                }
                                astart = k + 1;
                            } else {
                                match b[k] {
                                    b'(' => pd += 1,
                                    b')' => pd = pd.saturating_sub(1),
                                    b'[' => bd += 1,
                                    b']' => bd = bd.saturating_sub(1),
                                    b'{' => cd += 1,
                                    b'}' => cd = cd.saturating_sub(1),
                                    _ => {}
                                }
                            }
                            k += 1;
                        }
                    }
                }
            } else {
                let look = skip_ws_bytes(b, mp, b.len());
                if look + 1 < b.len() && b[look] == b'=' && b[look + 1] == b'>' {
                    let bs = skip_ws_bytes(b, look + 2, b.len());
                    if bs < b.len() && b[bs] == b'{' {
                        deferred_braces.insert(bs);
                    }
                }
            }
            continue;
        }
        mp += 1;
    }

    let mut pos = 0usize;
    while pos < b.len() {
        let c = b[pos];
        if c == b'\n' {
            line += 1;
            pos += 1;
            continue;
        }
        if c == b'\'' || c == b'"' || c == b'`' {
            let q = c;
            pos += 1;
            while pos < b.len() {
                if b[pos] == b'\n' {
                    line += 1;
                }
                if b[pos] == b'\\' {
                    pos += 2;
                    continue;
                }
                if b[pos] == q {
                    pos += 1;
                    break;
                }
                pos += 1;
            }
            continue;
        }
        if c == b'{' {
            if deferred_braces.contains(&pos) && !sync_braces.contains(&pos) {
                brace_scopes.push(JsBraceScope::DeferredFn(loop_depth));
                loop_depth = 0;
                pending_loop_brace = false;
            } else if pending_loop_brace {
                brace_scopes.push(JsBraceScope::Loop);
                loop_depth += 1;
                if loop_depth > file_max_loop_depth {
                    file_max_loop_depth = loop_depth;
                }
                if loop_depth > report.summary.js_max_loop_depth {
                    report.summary.js_max_loop_depth = loop_depth;
                }
                pending_loop_brace = false;
            } else {
                brace_scopes.push(JsBraceScope::Normal);
            }
            pos += 1;
            continue;
        }
        if c == b'}' {
            if let Some(scope) = brace_scopes.pop() {
                match scope {
                    JsBraceScope::Loop => loop_depth = loop_depth.saturating_sub(1),
                    JsBraceScope::DeferredFn(saved) => loop_depth = saved,
                    JsBraceScope::Normal => {}
                }
            }
            pos += 1;
            continue;
        }
        if is_ident_b(c) {
            let s = pos;
            while pos < b.len() && is_ident_b(b[pos]) {
                pos += 1;
            }
            let tok = &clean[s..pos];
            match tok {
                "for" | "while" => {
                    let mut look = pos;
                    while look < b.len() && b[look].is_ascii_whitespace() {
                        look += 1;
                    }
                    if look < b.len() && b[look] == b'(' {
                        if let Some(p_end) = find_matching_delim(b, look, b'(', b')') {
                            let cond = &clean[look + 1..p_end];
                            let mut after = p_end + 1;
                            while after < b.len() && b[after].is_ascii_whitespace() {
                                after += 1;
                            }
                            if after < b.len() && b[after] == b'{' {
                                pending_loop_brace = true;
                                if is_unbounded_cond(cond) {
                                    if let Some(bend) = find_matching_delim(b, after, b'{', b'}') {
                                        let body = &clean[after + 1..bend];
                                        if !contains_tok(body, "break")
                                            && !contains_tok(body, "return")
                                            && !contains_tok(body, "throw")
                                        {
                                            report.summary.js_unbounded_loops += 1;
                                            report.push_diag(BuildOpDiagnostic {
                                                code: "JS_UNBOUNDED_LOOP",
                                                severity: BuildOpSeverity::Error,
                                                target: fmt_join2(label, ":", line),
                                                measured: { let mut m = String::with_capacity(tok.len() + cond.len() + 32); let _ = write!(m, "{tok}({cond}) without break/return/throw"); m },
                                                remediation: "Replace unbounded loop condition with an explicit monotone iteration cap and guaranteed exit branch.".into(),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                "do" => {
                    let mut look = pos;
                    while look < b.len() && b[look].is_ascii_whitespace() {
                        look += 1;
                    }
                    if look < b.len() && b[look] == b'{' {
                        pending_loop_brace = true;
                    }
                }
                "getBoundingClientRect"
                | "getClientRects"
                | "getBBox"
                | "getComputedStyle"
                | "offsetWidth"
                | "offsetHeight"
                | "clientWidth"
                | "clientHeight"
                | "scrollWidth"
                | "scrollHeight" => {
                    if loop_depth > 0 && super::fix_plan::js_enclosing_block_has_dom_write(&clean, pos) {
                        reflow_in_loops += 1;
                    }
                }
                "createElement" | "createElementNS" => {
                    if loop_depth > 0
                        && !super::fix_plan::js_enclosing_scope_uses_document_fragment(&clean, pos)
                    {
                        dom_alloc_in_loops += 1;
                    }
                }
                "innerHTML" => {
                    if loop_depth > 0 {
                        let start = pos.saturating_sub("innerHTML".len() + 1);
                        let end = (pos + 16).min(b.len());
                        if super::fix_plan::is_inner_html_write(&clean[start..end]) {
                            dom_alloc_in_loops += 1;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        pos += 1;
    }

    if reflow_in_loops > 0 {
        report.summary.js_reflow_in_loops += reflow_in_loops;
        report.push_diag(BuildOpDiagnostic {
            code: "JS_FORCED_REFLOW_IN_LOOP",
            severity: BuildOpSeverity::Warn,
            target: label.to_string(),
            measured: format!("reflow_reads_in_loops={reflow_in_loops}"),
            remediation: "Hoist layout/geometry reads before the loop or separate read and write passes to eliminate forced synchronous layout thrashing.".into(),
        });
    }
    if dom_alloc_in_loops > 0 {
        report.summary.js_dom_alloc_in_loops += dom_alloc_in_loops;
        report.push_diag(BuildOpDiagnostic {
            code: "JS_DOM_ALLOC_IN_LOOP",
            severity: BuildOpSeverity::Info,
            target: label.to_string(),
            measured: format!("dom_alloc_sites_in_loops={dom_alloc_in_loops}"),
            remediation: "Batch loop DOM insertions via DocumentFragment, hoist invariant SVG <defs>, or replace interactive hit-target nodes with a zero-DOM HitIndex.".into(),
        });
    }
    if file_max_loop_depth >= 4 {
        report.push_diag(BuildOpDiagnostic {
            code: "JS_DEEP_LOOP_NESTING",
            severity: BuildOpSeverity::Warn,
            target: label.to_string(),
            measured: format!("max_loop_depth={file_max_loop_depth}"),
            remediation: "Flatten deep nested JS loops (depth >= 4) or move hot inner numerical kernels into SIMD128 WASM.".into(),
        });
    }
}

// =============================================================================
// 4. WGSL / GLSL Shader Unbounded-Loop & Divergent-Barrier Analyzer
// =============================================================================

pub fn analyze_shader_build_op(src: &str, label: &str, report: &mut BuildOpReport) {
    report.summary.shader_files += 1;
    let clean = strip_comments_keep_newlines(src);
    let b = clean.as_bytes();
    let mut brace_is_branch: Vec<bool> = Vec::new();
    let mut branch_depth = 0u64;
    let mut pending_branch = false;
    let mut line = 1u64;

    let mut pos = 0usize;
    while pos < b.len() {
        let c = b[pos];
        if c == b'\n' {
            line += 1;
            pos += 1;
            continue;
        }
        if c == b'{' {
            brace_is_branch.push(pending_branch);
            if pending_branch {
                branch_depth += 1;
                pending_branch = false;
            }
            pos += 1;
            continue;
        }
        if c == b'}' {
            if let Some(was_br) = brace_is_branch.pop() {
                if was_br {
                    branch_depth = branch_depth.saturating_sub(1);
                }
            }
            pos += 1;
            continue;
        }
        if is_ident_b(c) {
            let s = pos;
            while pos < b.len() && is_ident_b(b[pos]) {
                pos += 1;
            }
            let tok = &clean[s..pos];
            match tok {
                "if" | "switch" => {
                    pending_branch = true;
                }
                "loop" => {
                    let mut look = pos;
                    while look < b.len() && b[look].is_ascii_whitespace() {
                        look += 1;
                    }
                    if look < b.len() && b[look] == b'{' {
                        if let Some(bend) = find_matching_delim(b, look, b'{', b'}') {
                            let body = &clean[look + 1..bend];
                            if !contains_tok(body, "break") && !contains_tok(body, "return") {
                                report.summary.shader_unbounded_loops += 1;
                                report.push_diag(BuildOpDiagnostic {
                                    code: "SHADER_UNBOUNDED_LOOP",
                                    severity: BuildOpSeverity::Error,
                                    target: fmt_join2(label, ":", line),
                                    measured: "wgsl loop without break/return".into(),
                                    remediation: "Add a bounded induction counter and `break` condition to prevent GPU watchdog TDR hangs.".into(),
                                });
                            }
                        }
                    }
                }
                "while" | "for" => {
                    let mut look = pos;
                    while look < b.len() && b[look].is_ascii_whitespace() {
                        look += 1;
                    }
                    if look < b.len() && b[look] == b'(' {
                        if let Some(p_end) = find_matching_delim(b, look, b'(', b')') {
                            let cond = &clean[look + 1..p_end];
                            let mut after = p_end + 1;
                            while after < b.len() && b[after].is_ascii_whitespace() {
                                after += 1;
                            }
                            if after < b.len() && b[after] == b'{' && is_unbounded_cond(cond) {
                                if let Some(bend) = find_matching_delim(b, after, b'{', b'}') {
                                    let body = &clean[after + 1..bend];
                                    if !contains_tok(body, "break") && !contains_tok(body, "return") {
                                        report.summary.shader_unbounded_loops += 1;
                                        report.push_diag(BuildOpDiagnostic {
                                            code: "SHADER_UNBOUNDED_LOOP",
                                            severity: BuildOpSeverity::Error,
                                            target: fmt_join2(label, ":", line),
                                            measured: { let mut m = String::with_capacity(tok.len() + cond.len() + 26); let _ = write!(m, "{tok}({cond}) without break/return"); m },
                                            remediation: "Bound shader loop iterations by a uniform/compile-time constant to prevent GPU TDR hang.".into(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                "workgroupBarrier" | "storageBarrier" | "barrier" | "memoryBarrier" => {
                    if branch_depth > 0 {
                        report.summary.shader_barrier_in_branch += 1;
                        report.push_diag(BuildOpDiagnostic {
                            code: "SHADER_BARRIER_IN_BRANCH",
                            severity: BuildOpSeverity::Error,
                            target: fmt_join2(label, ":", line),
                            measured: { let mut m = String::with_capacity(tok.len() + 24); let _ = write!(m, "{tok}() at branch_depth={branch_depth}"); m },
                            remediation: "Move workgroup/storage barrier to uniform control flow outside non-uniform `if`/`switch` branches to prevent GPU warp deadlock.".into(),
                        });
                    }
                }
                _ => {}
            }
            continue;
        }
        pos += 1;
    }
}

// =============================================================================
// 5. Recursive Project BuildOp Entry Point
// =============================================================================

fn is_build_op_test_file(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    if rel.components().any(|c| c.as_os_str() == "tests") {
        return true;
    }
    match path.file_name().and_then(|s| s.to_str()) {
        Some(name) => {
            name == "tests.rs"
                || name.ends_with("_test.rs")
                || name.ends_with("_tests.rs")
                || name.ends_with(".test.js")
                || name.ends_with(".test.mjs")
                || name.ends_with(".test.cjs")
                || name.ends_with(".test.jsx")
                || name.ends_with(".test.ts")
                || name.ends_with(".test.tsx")
                || name.ends_with(".spec.js")
                || name.ends_with(".spec.mjs")
                || name.ends_with(".spec.cjs")
                || name.ends_with(".spec.jsx")
                || name.ends_with(".spec.ts")
                || name.ends_with(".spec.tsx")
                || (name.ends_with(".py")
                    && (name.starts_with("test_")
                        || name.starts_with("bench_")
                        || name.starts_with("check_")
                        || name.starts_with("compare_")
                        || name.starts_with("generate_")
                        || name.starts_with("verify_")
                        || name.ends_with("_test.py")
                        || name == "render_pdf.py"))
        }
        None => false,
    }
}

fn visit_build_op(root: &Path, report: &mut BuildOpReport) -> Result<(), String> {
    let mut stack = vec![root.to_path_buf()];
    let mut entries: Vec<std::path::PathBuf> = Vec::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(
                name,
                ".git" | ".agents" | "node_modules" | "target" | "vendor" | "tests" | "__pycache__" | ".venv"
            ) {
                continue;
            }
            entries.clear();
            for entry in fs::read_dir(&path)
                .map_err(|e| format!("read_dir {}: {e}", path.display()))?
                .flatten()
            {
                entries.push(entry.path());
            }
            entries.sort();
            stack.extend(entries.drain(..).rev());
            continue;
        }
        if is_build_op_test_file(root, &path) {
            continue;
        }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut label = String::with_capacity(64); let _ = write!(label, "{}", path.display());
    match ext.as_str() {
        "wasm" => {
            if let Ok(bytes) = fs::read(path) {
                analyze_wasm_build_op(&bytes, &label, report)?;
            }
        }
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" => {
            if let Ok(txt) = fs::read_to_string(path) {
                report.summary.js_ts_files += 1;
                analyze_js_build_op(&txt, &label, report);
            }
        }
        "html" | "htm" => {
            if let Ok(txt) = fs::read_to_string(path) {
                super::build_op_ext::analyze_html_build_op(&txt, &label, report);
            }
        }
        "css" => {
            if let Ok(txt) = fs::read_to_string(path) {
                super::build_op_ext::analyze_css_build_op(&txt, &label, report);
            }
        }
        "wgsl" | "glsl" | "vert" | "frag" | "comp" => {
            if let Ok(txt) = fs::read_to_string(path) {
                analyze_shader_build_op(&txt, &label, report);
            }
        }
        "rs" => {
            if let Ok(txt) = fs::read_to_string(path) {
                super::build_op_ext::analyze_rust_build_op(&txt, &label, report);
            }
        }
        "rt" => {
            if let Ok(txt) = fs::read_to_string(path) {
                super::build_op_ext::analyze_rattle_build_op(&txt, &label, report);
            }
        }
        "py" => {
            if let Ok(txt) = fs::read_to_string(path) {
                super::build_op_ext::analyze_python_build_op(&txt, &label, report);
            }
        }
        _ => {}
        }
    }
    Ok(())
}

pub fn analyze_project_build_op(root: &Path) -> Result<BuildOpReport, String> {
    let mut report = BuildOpReport::default();
    visit_build_op(root, &mut report)?;
    Ok(report)
}
