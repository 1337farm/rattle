// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Attribution & License: https://github.com/1337farm/licensing
//
// Deterministic ops capturing and snapshotting (`rattle_wasm_opt --ops-snapshot` / `--ops-diff`).
// Captures BuildOp counters, diagnostic code counts, and per-module WASM op profiles
// (bytes, instructions, locals, mem/fp/f32_div/simd ops, loops, branches, redundancy sites,
// and FNV-1a content hashes) into a single versioned JSON snapshot (`rattle.ops_snapshot.v1`),
// then diffs baseline vs. candidate snapshots with exact deltas and regression gating.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::build_op::{analyze_project_build_op, json_esc};
use super::cdp_workop::{parse_json, JsonVal};
use super::profile::profile_wasm_bytes;

pub const OPS_SNAPSHOT_SCHEMA: &str = "rattle.ops_snapshot.v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmOpsEntry {
    pub path: String,
    pub fnv1a64: String,
    pub total_bytes: u64,
    pub code_bytes: u64,
    pub import_func_count: u64,
    pub function_count: u64,
    pub total_insns: u64,
    pub total_locals: u64,
    pub local_ops: u64,
    pub global_ops: u64,
    pub mem_ops: u64,
    pub fp_ops: u64,
    pub f32_div_ops: u64,
    pub simd_ops: u64,
    pub loop_blocks: u64,
    pub branches: u64,
    pub repeated_addr_patterns: u64,
    pub live_redundant_addr_calcs: u64,
    pub set_end_get_same: u64,
    pub f32_div_const_local_sites: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpsSnapshot {
    pub target: String,
    pub buildop: BTreeMap<String, u64>,
    pub diag_counts: BTreeMap<String, u64>,
    pub wasm_modules: Vec<WasmOpsEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricDelta<'a> {
    pub key: &'a str,
    pub baseline: u64,
    pub candidate: u64,
    pub delta: i128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmModuleDelta<'a> {
    pub path: &'a str,
    pub hash_changed: bool,
    pub metrics: Vec<MetricDelta<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpsSnapshotDiff<'a> {
    pub verdict: &'static str, // "improved" | "unchanged" | "regressed" | "mixed"
    pub regressed: bool,
    pub buildop_deltas: Vec<MetricDelta<'a>>,
    pub diag_resolved: Vec<&'a str>,
    pub diag_added: Vec<&'a str>,
    pub diag_deltas: Vec<MetricDelta<'a>>,
    pub wasm_added: Vec<&'a str>,
    pub wasm_removed: Vec<&'a str>,
    pub wasm_deltas: Vec<WasmModuleDelta<'a>>,
}

fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let mut out = String::with_capacity(16);
    let _ = write!(out, "{h:016x}");
    out
}

fn should_skip_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | ".agents" | "target" | "node_modules" | "dist" | "build" | "__pycache__" | ".next"
    )
}

fn collect_wasm_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    if root.is_file() {
        if root.extension().and_then(|e| e.to_str()) == Some("wasm") {
            out.push(root.to_path_buf());
        }
        return Ok(out);
    }
    let mut stack = Vec::with_capacity(16);
    stack.push(root.to_path_buf());
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) => return Err(format!("read_dir {} failed: {e}", dir.display())),
        };
        for ent_res in rd {
            let ent = match ent_res {
                Ok(ent) => ent,
                Err(_) => continue,
            };
            let path = ent.path();
            if path.is_dir() {
                let name = ent.file_name();
                if let Some(s) = name.to_str() {
                    if !should_skip_dir(s) {
                        stack.push(path);
                    }
                }
            } else if path.extension().and_then(|e| e.to_str()) == Some("wasm") {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn inc_diag_count(map: &mut BTreeMap<String, u64>, code: &str) {
    if let Some(v) = map.get_mut(code) {
        *v += 1;
    } else {
        map.insert(code.to_string(), 1);
    }
}

fn rel_label(root: &Path, file: &Path) -> String {
    if root.is_file() {
        return file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("module.wasm")
            .to_string();
    }
    match file.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => file.to_string_lossy().replace('\\', "/"),
    }
}

fn capture_one_wasm_entry(target: &Path, path: &Path) -> Result<Option<WasmOpsEntry>, String> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => return Err(format!("read {} failed: {e}", path.display())),
    };
    let prof = match profile_wasm_bytes(&bytes) {
        Ok(p) => p,
        Err(_) => return Ok(None),
    };
    Ok(Some(WasmOpsEntry {
        path: rel_label(target, path),
        fnv1a64: fnv1a64_hex(&bytes),
        total_bytes: prof.total_bytes as u64,
        code_bytes: prof.code_bytes as u64,
        import_func_count: prof.import_func_count as u64,
        function_count: prof.function_count as u64,
        total_insns: prof.total_insns as u64,
        total_locals: prof.total_locals as u64,
        local_ops: prof.local_ops as u64,
        global_ops: prof.global_ops as u64,
        mem_ops: prof.mem_ops as u64,
        fp_ops: prof.fp_ops as u64,
        f32_div_ops: prof.f32_div_ops as u64,
        simd_ops: prof.simd_ops as u64,
        loop_blocks: prof.loop_blocks as u64,
        branches: prof.branches as u64,
        repeated_addr_patterns: prof.repeated_addr_patterns as u64,
        live_redundant_addr_calcs: prof.live_redundant_addr_calcs as u64,
        set_end_get_same: prof.set_end_get_same as u64,
        f32_div_const_local_sites: prof.f32_div_const_local_sites as u64,
    }))
}

pub fn capture_ops_snapshot(target: &Path) -> Result<OpsSnapshot, String> {
    let report = analyze_project_build_op(target)?;
    let s = &report.summary;

    let mut buildop = BTreeMap::new();
    buildop.insert("errors".to_string(), s.errors);
    buildop.insert("warnings".to_string(), s.warnings);
    buildop.insert("infos".to_string(), s.infos);
    buildop.insert("rust_files".to_string(), s.rust_files);
    buildop.insert("rust_funcs".to_string(), s.rust_funcs);
    buildop.insert("rust_alloc_in_loops".to_string(), s.rust_alloc_in_loops);
    buildop.insert("rust_panic_calls".to_string(), s.rust_panic_calls);
    buildop.insert("rust_unsafe_blocks".to_string(), s.rust_unsafe_blocks);
    buildop.insert("html_files".to_string(), s.html_files);
    buildop.insert("js_funcs".to_string(), s.js_funcs);
    buildop.insert("js_direct_recursion".to_string(), s.js_direct_recursion);
    buildop.insert("js_mutual_recursion_sccs".to_string(), s.js_mutual_recursion_sccs);
    buildop.insert("js_raf_violations".to_string(), s.js_raf_violations);
    buildop.insert("js_unbounded_loops".to_string(), s.js_unbounded_loops);
    buildop.insert("js_dom_alloc_in_loops".to_string(), s.js_dom_alloc_in_loops);
    buildop.insert("js_reflow_in_loops".to_string(), s.js_reflow_in_loops);
    buildop.insert("js_max_loop_depth".to_string(), s.js_max_loop_depth);

    let mut diag_counts = BTreeMap::new();
    for d in &report.diagnostics {
        inc_diag_count(&mut diag_counts, d.code);
    }

    let wasm_files = collect_wasm_files(target)?;
    let mut wasm_modules = Vec::with_capacity(wasm_files.len());
    for path in &wasm_files {
        if let Some(entry) = capture_one_wasm_entry(target, path)? {
            wasm_modules.push(entry);
        }
    }

    Ok(OpsSnapshot {
        target: target.to_string_lossy().replace('\\', "/"),
        buildop,
        diag_counts,
        wasm_modules,
    })
}

fn write_u64_map_json(map: &BTreeMap<String, u64>, out: &mut String) {
    out.push('{');
    for (idx, (k, v)) in map.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}:{v}", json_esc(k));
    }
    out.push('}');
}

impl OpsSnapshot {
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(1024 + self.wasm_modules.len() * 320);
        let _ = write!(
            out,
            "{{\"schema\":\"{}\",\"target\":{},\"buildop\":",
            OPS_SNAPSHOT_SCHEMA,
            json_esc(&self.target)
        );
        write_u64_map_json(&self.buildop, &mut out);
        out.push_str(",\"diag_counts\":");
        write_u64_map_json(&self.diag_counts, &mut out);
        out.push_str(",\"wasm_modules\":[");
        for (i, m) in self.wasm_modules.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"path\":{},\"fnv1a64\":{},\"total_bytes\":{},\"code_bytes\":{},\"import_func_count\":{},\"function_count\":{},\"total_insns\":{},\"total_locals\":{},\"local_ops\":{},\"global_ops\":{},\"mem_ops\":{},\"fp_ops\":{},\"f32_div_ops\":{},\"simd_ops\":{},\"loop_blocks\":{},\"branches\":{},\"repeated_addr_patterns\":{},\"live_redundant_addr_calcs\":{},\"set_end_get_same\":{},\"f32_div_const_local_sites\":{}}}",
                json_esc(&m.path),
                json_esc(&m.fnv1a64),
                m.total_bytes,
                m.code_bytes,
                m.import_func_count,
                m.function_count,
                m.total_insns,
                m.total_locals,
                m.local_ops,
                m.global_ops,
                m.mem_ops,
                m.fp_ops,
                m.f32_div_ops,
                m.simd_ops,
                m.loop_blocks,
                m.branches,
                m.repeated_addr_patterns,
                m.live_redundant_addr_calcs,
                m.set_end_get_same,
                m.f32_div_const_local_sites,
            );
        }
        out.push_str("]}");
        out
    }

    pub fn format_text(&self) -> String {
        let mut out = String::with_capacity(512);
        let err = self.buildop.get("errors").copied().unwrap_or(0);
        let warn = self.buildop.get("warnings").copied().unwrap_or(0);
        let info = self.buildop.get("infos").copied().unwrap_or(0);
        let js_f = self.buildop.get("js_funcs").copied().unwrap_or(0);
        let rs_f = self.buildop.get("rust_funcs").copied().unwrap_or(0);
        let _ = writeln!(
            out,
            "ops-snapshot target={} schema={}",
            self.target, OPS_SNAPSHOT_SCHEMA
        );
        let _ = writeln!(
            out,
            "  buildop: err={err} warn={warn} info={info} rust_funcs={rs_f} js_funcs={js_f} wasm_modules={}",
            self.wasm_modules.len()
        );
        for m in &self.wasm_modules {
            let _ = writeln!(
                out,
                "  wasm {}: {}B (code={}B) insns={} locals={} local_ops={} mem={} fp={} fdiv={} simd={} loops={} br={} hash={}",
                m.path,
                m.total_bytes,
                m.code_bytes,
                m.total_insns,
                m.total_locals,
                m.local_ops,
                m.mem_ops,
                m.fp_ops,
                m.f32_div_ops,
                m.simd_ops,
                m.loop_blocks,
                m.branches,
                &m.fnv1a64[..m.fnv1a64.len().min(12)],
            );
        }
        out
    }
}

fn json_u64(v: &JsonVal, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| x.as_f64())
        .map(|n| if n < 0.0 { 0 } else { n.round() as u64 })
        .unwrap_or(0)
}

fn insert_json_u64(out: &mut BTreeMap<String, u64>, k: &str, v: &JsonVal) {
    if let Some(n) = v.as_f64() {
        if n >= 0.0 {
            out.insert(k.to_string(), n.round() as u64);
        }
    }
}

fn parse_u64_map(val: Option<&JsonVal>) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    if let Some(JsonVal::Obj(entries)) = val {
        for (k, v) in entries {
            insert_json_u64(&mut out, k, v);
        }
    }
    out
}

fn parse_wasm_entry_json(item: &JsonVal) -> WasmOpsEntry {
    WasmOpsEntry {
        path: item.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        fnv1a64: item.get("fnv1a64").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        total_bytes: json_u64(item, "total_bytes"),
        code_bytes: json_u64(item, "code_bytes"),
        import_func_count: json_u64(item, "import_func_count"),
        function_count: json_u64(item, "function_count"),
        total_insns: json_u64(item, "total_insns"),
        total_locals: json_u64(item, "total_locals"),
        local_ops: json_u64(item, "local_ops"),
        global_ops: json_u64(item, "global_ops"),
        mem_ops: json_u64(item, "mem_ops"),
        fp_ops: json_u64(item, "fp_ops"),
        f32_div_ops: json_u64(item, "f32_div_ops"),
        simd_ops: json_u64(item, "simd_ops"),
        loop_blocks: json_u64(item, "loop_blocks"),
        branches: json_u64(item, "branches"),
        repeated_addr_patterns: json_u64(item, "repeated_addr_patterns"),
        live_redundant_addr_calcs: json_u64(item, "live_redundant_addr_calcs"),
        set_end_get_same: json_u64(item, "set_end_get_same"),
        f32_div_const_local_sites: json_u64(item, "f32_div_const_local_sites"),
    }
}

pub fn parse_ops_snapshot_json(raw: &str) -> Result<OpsSnapshot, String> {
    let root = parse_json(raw)?;
    let target = root
        .get("target")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let buildop = parse_u64_map(root.get("buildop"));
    let diag_counts = parse_u64_map(root.get("diag_counts"));
    let mut wasm_modules = Vec::new();
    if let Some(JsonVal::Arr(items)) = root.get("wasm_modules") {
        for item in items {
            wasm_modules.push(parse_wasm_entry_json(item));
        }
    }
    Ok(OpsSnapshot {
        target,
        buildop,
        diag_counts,
        wasm_modules,
    })
}

fn is_lower_is_better_buildop_key(key: &str) -> bool {
    matches!(
        key,
        "errors"
            | "warnings"
            | "rust_alloc_in_loops"
            | "rust_panic_calls"
            | "rust_unsafe_blocks"
            | "js_direct_recursion"
            | "js_mutual_recursion_sccs"
            | "js_raf_violations"
            | "js_unbounded_loops"
            | "js_dom_alloc_in_loops"
            | "js_reflow_in_loops"
            | "js_max_loop_depth"
    )
}

fn push_wasm_metric<'a>(out: &mut Vec<MetricDelta<'a>>, key: &'a str, b: u64, c: u64) -> (bool, bool) {
    if b == c {
        return (false, false);
    }
    let delta = (c as i128) - (b as i128);
    out.push(MetricDelta {
        key,
        baseline: b,
        candidate: c,
        delta,
    });
    let lower_is_better = !matches!(key, "simd_ops" | "import_func_count" | "function_count");
    if lower_is_better {
        (delta < 0, delta > 0)
    } else {
        (false, false)
    }
}

fn diff_wasm_module<'a>(
    path: &'a str,
    bm: &WasmOpsEntry,
    cm: &WasmOpsEntry,
) -> (Option<WasmModuleDelta<'a>>, bool, bool) {
    let mut metrics = Vec::new();
    let mut imp = false;
    let mut reg = false;
    let pairs = [
        ("total_bytes", bm.total_bytes, cm.total_bytes),
        ("code_bytes", bm.code_bytes, cm.code_bytes),
        ("total_insns", bm.total_insns, cm.total_insns),
        ("total_locals", bm.total_locals, cm.total_locals),
        ("local_ops", bm.local_ops, cm.local_ops),
        ("global_ops", bm.global_ops, cm.global_ops),
        ("mem_ops", bm.mem_ops, cm.mem_ops),
        ("fp_ops", bm.fp_ops, cm.fp_ops),
        ("f32_div_ops", bm.f32_div_ops, cm.f32_div_ops),
        ("simd_ops", bm.simd_ops, cm.simd_ops),
        ("loop_blocks", bm.loop_blocks, cm.loop_blocks),
        ("branches", bm.branches, cm.branches),
        ("repeated_addr_patterns", bm.repeated_addr_patterns, cm.repeated_addr_patterns),
        ("live_redundant_addr_calcs", bm.live_redundant_addr_calcs, cm.live_redundant_addr_calcs),
        ("set_end_get_same", bm.set_end_get_same, cm.set_end_get_same),
        ("f32_div_const_local_sites", bm.f32_div_const_local_sites, cm.f32_div_const_local_sites),
    ];
    for (mkey, bv, cv) in pairs {
        let (i1, r1) = push_wasm_metric(&mut metrics, mkey, bv, cv);
        imp |= i1;
        reg |= r1;
    }
    let hash_changed = bm.fnv1a64 != cm.fnv1a64;
    if hash_changed || !metrics.is_empty() {
        (Some(WasmModuleDelta { path, hash_changed, metrics }), imp, reg)
    } else {
        (None, imp, reg)
    }
}

pub fn diff_ops_snapshots<'a>(baseline: &'a OpsSnapshot, candidate: &'a OpsSnapshot) -> OpsSnapshotDiff<'a> {
    let mut any_improved = false;
    let mut any_regressed = false;

    let mut buildop_keys = BTreeMap::<&str, ()>::new();
    for k in baseline.buildop.keys().chain(candidate.buildop.keys()) {
        buildop_keys.insert(k.as_str(), ());
    }
    let mut buildop_deltas = Vec::new();
    for k in buildop_keys.keys() {
        let bv = baseline.buildop.get(*k).copied().unwrap_or(0);
        let cv = candidate.buildop.get(*k).copied().unwrap_or(0);
        if bv != cv {
            let delta = (cv as i128) - (bv as i128);
            if is_lower_is_better_buildop_key(k) {
                if delta < 0 {
                    any_improved = true;
                } else {
                    any_regressed = true;
                }
            }
            buildop_deltas.push(MetricDelta {
                key: *k,
                baseline: bv,
                candidate: cv,
                delta,
            });
        }
    }

    let mut diag_keys = BTreeMap::<&str, ()>::new();
    for k in baseline
        .diag_counts
        .keys()
        .chain(candidate.diag_counts.keys())
    {
        diag_keys.insert(k.as_str(), ());
    }
    let mut diag_resolved = Vec::new();
    let mut diag_added = Vec::new();
    let mut diag_deltas = Vec::new();
    for k in diag_keys.keys() {
        let bv = baseline.diag_counts.get(*k).copied().unwrap_or(0);
        let cv = candidate.diag_counts.get(*k).copied().unwrap_or(0);
        if bv > 0 && cv == 0 {
            diag_resolved.push(*k);
        } else if bv == 0 && cv > 0 {
            diag_added.push(*k);
        }
        if bv != cv {
            diag_deltas.push(MetricDelta {
                key: *k,
                baseline: bv,
                candidate: cv,
                delta: (cv as i128) - (bv as i128),
            });
        }
    }

    let b_mods: BTreeMap<&str, &WasmOpsEntry> = baseline
        .wasm_modules
        .iter()
        .map(|m| (m.path.as_str(), m))
        .collect();
    let c_mods: BTreeMap<&str, &WasmOpsEntry> = candidate
        .wasm_modules
        .iter()
        .map(|m| (m.path.as_str(), m))
        .collect();
    let mut mod_keys = BTreeMap::<&str, ()>::new();
    for k in b_mods.keys().chain(c_mods.keys()) {
        mod_keys.insert(*k, ());
    }
    let mut wasm_added = Vec::new();
    let mut wasm_removed = Vec::new();
    let mut wasm_deltas = Vec::new();
    for k in mod_keys.keys() {
        match (b_mods.get(k), c_mods.get(k)) {
            (None, Some(_)) => wasm_added.push(*k),
            (Some(_), None) => wasm_removed.push(*k),
            (Some(bm), Some(cm)) => {
                let (delta_opt, imp, reg) = diff_wasm_module(*k, bm, cm);
                any_improved |= imp;
                any_regressed |= reg;
                if let Some(wd) = delta_opt {
                    wasm_deltas.push(wd);
                }
            }
            (None, None) => {}
        }
    }

    let verdict = match (any_improved, any_regressed) {
        (true, false) => "improved",
        (false, true) => "regressed",
        (true, true) => "mixed",
        (false, false) => "unchanged",
    };

    OpsSnapshotDiff {
        verdict,
        regressed: any_regressed,
        buildop_deltas,
        diag_resolved,
        diag_added,
        diag_deltas,
        wasm_added,
        wasm_removed,
        wasm_deltas,
    }
}

fn write_metric_deltas_json(deltas: &[MetricDelta<'_>], out: &mut String) {
    out.push('[');
    for (i, d) in deltas.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"key\":{},\"baseline\":{},\"candidate\":{},\"delta\":{}}}",
            json_esc(d.key),
            d.baseline,
            d.candidate,
            d.delta
        );
    }
    out.push(']');
}

fn write_str_list_json(items: &[&str], out: &mut String) {
    out.push('[');
    for (i, s) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", json_esc(s));
    }
    out.push(']');
}

impl OpsSnapshotDiff<'_> {
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(1024);
        let _ = write!(
            out,
            "{{\"schema\":\"{}.diff\",\"verdict\":\"{}\",\"regressed\":{},\"buildop_deltas\":",
            OPS_SNAPSHOT_SCHEMA, self.verdict, self.regressed
        );
        write_metric_deltas_json(&self.buildop_deltas, &mut out);
        out.push_str(",\"diag_resolved\":");
        write_str_list_json(&self.diag_resolved, &mut out);
        out.push_str(",\"diag_added\":");
        write_str_list_json(&self.diag_added, &mut out);
        out.push_str(",\"diag_deltas\":");
        write_metric_deltas_json(&self.diag_deltas, &mut out);
        out.push_str(",\"wasm_added\":");
        write_str_list_json(&self.wasm_added, &mut out);
        out.push_str(",\"wasm_removed\":");
        write_str_list_json(&self.wasm_removed, &mut out);
        out.push_str(",\"wasm_deltas\":[");
        for (i, wd) in self.wasm_deltas.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"path\":\"{}\",\"hash_changed\":{},\"metrics\":",
                json_esc(wd.path),
                wd.hash_changed
            );
            write_metric_deltas_json(&wd.metrics, &mut out);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn format_text(&self) -> String {
        let mut out = String::with_capacity(512);
        let _ = writeln!(
            out,
            "ops-diff verdict={} regressed={}",
            self.verdict, self.regressed
        );
        for d in &self.buildop_deltas {
            let _ = writeln!(
                out,
                "  buildop.{}: {} -> {} ({:+})",
                d.key, d.baseline, d.candidate, d.delta
            );
        }
        if !self.diag_resolved.is_empty() {
            let _ = writeln!(out, "  diag_resolved: {}", self.diag_resolved.join(", "));
        }
        if !self.diag_added.is_empty() {
            let _ = writeln!(out, "  diag_added: {}", self.diag_added.join(", "));
        }
        for wd in &self.wasm_deltas {
            let _ = writeln!(
                out,
                "  wasm {} (hash_changed={}):",
                wd.path, wd.hash_changed
            );
            for d in &wd.metrics {
                let _ = writeln!(
                    out,
                    "    {}: {} -> {} ({:+})",
                    d.key, d.baseline, d.candidate, d.delta
                );
            }
        }
        out
    }
}
