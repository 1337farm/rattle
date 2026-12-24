// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Clock-free, deterministic `WorkOp` (96 B) and full-stack `BrowserWorkOp` (256 B)
//! ledgers plus zero-execution static WASM & HTML/CSS/JS ops analyzers shared across
//! `1337farm/rattle` (`rattle_wasm_opt`, Urtext Studio), `1337farm/piano`, and
//! `vectrafw-tesseraslice`.

use std::fmt::Write as _;
use super::codec::{read_sleb64, read_uleb32, read_uleb64};

/// Pareto comparison verdict across two clock-free `WorkOp` or `BrowserWorkOp` vectors.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkOpVerdict {
    /// Identical on every counter.
    Equal = 0,
    /// Candidate is `<=` baseline on every counter and `<` on at least one.
    Dominates = 1,
    /// Candidate is `>=` baseline on every counter and `>` on at least one.
    Regressed = 2,
    /// Candidate improved on at least one counter and regressed on at least one.
    Tradeoff = 3,
}

impl WorkOpVerdict {
    pub fn as_str(&self) -> &'static str {
        match self {
            WorkOpVerdict::Equal => "Equal",
            WorkOpVerdict::Dominates => "Dominates",
            WorkOpVerdict::Regressed => "Regressed",
            WorkOpVerdict::Tradeoff => "Tradeoff",
        }
    }

    pub fn is_non_regressing(&self) -> bool {
        matches!(self, WorkOpVerdict::Equal | WorkOpVerdict::Dominates)
    }
}

fn compare_words<const N: usize>(candidate: &[u64; N], baseline: &[u64; N]) -> WorkOpVerdict {
    let mut any_lt = false;
    let mut any_gt = false;
    for i in 0..N {
        if candidate[i] < baseline[i] {
            any_lt = true;
        } else if candidate[i] > baseline[i] {
            any_gt = true;
        }
    }
    match (any_lt, any_gt) {
        (false, false) => WorkOpVerdict::Equal,
        (true, false) => WorkOpVerdict::Dominates,
        (false, true) => WorkOpVerdict::Regressed,
        (true, true) => WorkOpVerdict::Tradeoff,
    }
}

/// Clock-free, deterministic work ledger shared across native, `no_std`, and WASM.
/// 96 bytes total, `#[repr(C)]`, zero allocations, zero strings, zero clock reads.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct WorkOp {
    // 8 shared machine-level buckets (64 B — one cache line)
    pub branches: u64,    // loop back-edges / br / br_if / br_table
    pub mem_ops: u64,     // loads, stores, memory.fill / memory.copy / bulk mem
    pub int_divs: u64,    // integer div / rem
    pub fp_ops: u64,      // f32 / f64 arithmetic & compares
    pub fp_trans: u64,    // f32 / f64 div, sqrt
    pub calls: u64,       // direct + indirect calls
    pub alloc_ops: u64,   // GlobalAlloc calls (native) or memory.grow (WASM)
    pub alloc_bytes: u64, // total bytes allocated

    // 4 caller-defined domain slots (32 B) — avoids cross-repo enum coupling
    pub domain: [u64; 4],
}

const _: () = assert!(core::mem::size_of::<WorkOp>() == WorkOp::BYTE_SIZE);
const _: () = assert!(core::mem::align_of::<WorkOp>() == 8);

impl WorkOp {
    /// Frozen cross-repo byte size of the `#[repr(C)]` `WorkOp` ledger.
    pub const BYTE_SIZE: usize = 96;

    /// Returns Pareto comparison verdict of `self` (candidate) vs. `baseline`.
    pub fn compare(&self, baseline: &Self) -> WorkOpVerdict {
        compare_words(&self.to_words(), &baseline.to_words())
    }

    /// Returns `true` iff `self` Pareto-dominates `other` (`<=` on every word, `<` on at least one).
    pub fn dominates(&self, other: &Self) -> bool {
        self.compare(other) == WorkOpVerdict::Dominates
    }

    /// Returns `true` iff `self` is `Equal` or `Dominates` relative to `baseline`.
    pub fn non_regressing(&self, baseline: &Self) -> bool {
        self.compare(baseline).is_non_regressing()
    }

    /// Strength-reduction-aware Pareto comparison using the exact unimodular basis
    /// `Phi(fp_ops, fp_trans) = (fp_ops + fp_trans, fp_trans)` in `u128` (zero overflow).
    /// Replacing `k` expensive `f32`/`f64` `div`/`sqrt` ops with `k` cheaper `mul` ops
    /// leaves `fp_total` invariant while strictly lowering `fp_trans`, so it evaluates to
    /// `WorkOpVerdict::Dominates` instead of a spurious `Tradeoff`.
    /// All other 10 counters compare identically to `compare()`.
    pub fn compare_sr(&self, baseline: &Self) -> WorkOpVerdict {
        let mut any_lt = false;
        let mut any_gt = false;
        let cw = self.to_words();
        let bw = baseline.to_words();
        // Compare all counters except index 3 (fp_ops), which is replaced by exact fp_total.
        for i in 0..12 {
            if i == 3 {
                continue;
            }
            if cw[i] < bw[i] {
                any_lt = true;
            } else if cw[i] > bw[i] {
                any_gt = true;
            }
        }
        let c_total = (self.fp_ops as u128) + (self.fp_trans as u128);
        let b_total = (baseline.fp_ops as u128) + (baseline.fp_trans as u128);
        if c_total < b_total {
            any_lt = true;
        } else if c_total > b_total {
            any_gt = true;
        }
        match (any_lt, any_gt) {
            (false, false) => WorkOpVerdict::Equal,
            (true, false) => WorkOpVerdict::Dominates,
            (false, true) => WorkOpVerdict::Regressed,
            (true, true) => WorkOpVerdict::Tradeoff,
        }
    }

    /// Returns `true` iff `self` strictly dominates `other` under `compare_sr`.
    pub fn dominates_sr(&self, other: &Self) -> bool {
        self.compare_sr(other) == WorkOpVerdict::Dominates
    }

    /// Returns `true` iff `self` is `Equal` or `Dominates` under `compare_sr`.
    pub fn non_regressing_sr(&self, baseline: &Self) -> bool {
        self.compare_sr(baseline).is_non_regressing()
    }

    /// Returns the 12 `u64` words in exact `#[repr(C)]` memory order.
    pub fn to_words(&self) -> [u64; 12] {
        [
            self.branches,
            self.mem_ops,
            self.int_divs,
            self.fp_ops,
            self.fp_trans,
            self.calls,
            self.alloc_ops,
            self.alloc_bytes,
            self.domain[0],
            self.domain[1],
            self.domain[2],
            self.domain[3],
        ]
    }

    /// Zero-dependency compact JSON serialization.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"branches\":{},\"mem_ops\":{},\"int_divs\":{},\"fp_ops\":{},\"fp_trans\":{},\"calls\":{},\"alloc_ops\":{},\"alloc_bytes\":{},\"domain\":[{},{},{},{}]}}",
            self.branches,
            self.mem_ops,
            self.int_divs,
            self.fp_ops,
            self.fp_trans,
            self.calls,
            self.alloc_ops,
            self.alloc_bytes,
            self.domain[0],
            self.domain[1],
            self.domain[2],
            self.domain[3],
        )
    }
}

/// Extended static WebAssembly instruction telemetry (flat + `10^depth` loop-weighted).
/// Kept separate from the frozen 96-byte `WorkOp` so cross-repo ABI stays 100% intact.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct WasmExtendedStats {
    pub total_insns: u64,
    pub local_ops: u64,
    pub global_ops: u64,
    pub simd_ops: u64,
    pub simd_fp_ops: u64,
    pub simd_fp_trans: u64,
    pub atomic_ops: u64,
    pub bulk_mem_ops: u64,
    pub table_ops: u64,
    pub loop_blocks: u64,
    pub max_loop_depth: u64,
    pub weighted_branches: u64,
    pub weighted_mem_ops: u64,
    pub weighted_fp_ops: u64,
    pub weighted_simd_ops: u64,
}

impl WasmExtendedStats {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"total_insns\":{},\"local_ops\":{},\"global_ops\":{},\"simd_ops\":{},\"simd_fp_ops\":{},\"simd_fp_trans\":{},\"atomic_ops\":{},\"bulk_mem_ops\":{},\"table_ops\":{},\"loop_blocks\":{},\"max_loop_depth\":{},\"weighted_branches\":{},\"weighted_mem_ops\":{},\"weighted_fp_ops\":{},\"weighted_simd_ops\":{}}}",
            self.total_insns,
            self.local_ops,
            self.global_ops,
            self.simd_ops,
            self.simd_fp_ops,
            self.simd_fp_trans,
            self.atomic_ops,
            self.bulk_mem_ops,
            self.table_ops,
            self.loop_blocks,
            self.max_loop_depth,
            self.weighted_branches,
            self.weighted_mem_ops,
            self.weighted_fp_ops,
            self.weighted_simd_ops,
        )
    }
}

/// Full-stack, 100% clock-free Chromium/WASM `BrowserWorkOp` ledger (256 bytes = 32 `u64` words,
/// 4 cache lines, `#[repr(C)]`) spanning all 7 layers from WASM/SAB down to Skia & Compositor.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BrowserWorkOp {
    // Cache Line 0 — L0: WASM / SAB (64 B)
    pub wasm_branches: u64,
    pub wasm_mem_ops: u64,
    pub wasm_int_divs: u64,
    pub wasm_fp_ops: u64,
    pub wasm_fp_trans: u64,
    pub wasm_calls: u64,
    pub wasm_alloc_ops: u64,
    pub wasm_alloc_bytes: u64,

    // Cache Line 1 — L1: JS/V8 (48 B) + L2: DOM/SVG Alloc Start (16 B)
    pub js_func_calls: u64,
    pub js_alloc_bytes: u64,
    pub js_gc_minor_ops: u64,
    pub js_gc_major_ops: u64,
    pub js_backing_bytes: u64,
    pub raf_ops: u64, // Hard 0 invariant for Zero-rAF architectures
    pub svg_alloc_ops: u64,
    pub html_alloc_ops: u64,

    // Cache Line 2 — L2: DOM / HTML / SVG Boundary (64 B)
    pub node_other_ops: u64,
    pub dom_attr_ops: u64,
    pub dom_attr_bytes: u64,
    pub dom_tree_ops: u64,
    pub dom_text_ops: u64,
    pub dom_query_ops: u64,
    pub dom_listener_ops: u64,
    pub dom_nodes_live: u64,

    // Cache Line 3 — L3 CSS (16 B) + L4 LayoutNG (16 B) + L5 Paint/Skia (16 B) + L6 Compositor (16 B)
    pub css_recalc_ops: u64,
    pub css_style_ops: u64,
    pub layout_forced_sync_ops: u64,
    pub layout_count: u64,
    pub paint_ops: u64,
    pub skia_command_ops: u64,
    pub compositor_commit_ops: u64,
    pub raster_task_ops: u64,
}

const _: () = assert!(core::mem::size_of::<BrowserWorkOp>() == BrowserWorkOp::BYTE_SIZE);
const _: () = assert!(core::mem::align_of::<BrowserWorkOp>() == 8);

impl BrowserWorkOp {
    /// Frozen byte size of the 7-layer `#[repr(C)] BrowserWorkOp` ledger (4 cache lines).
    pub const BYTE_SIZE: usize = 256;

    /// Exact field names in `#[repr(C)]` word order (`0..32`).
    pub const FIELD_NAMES: [&'static str; 32] = [
        "wasm_branches",
        "wasm_mem_ops",
        "wasm_int_divs",
        "wasm_fp_ops",
        "wasm_fp_trans",
        "wasm_calls",
        "wasm_alloc_ops",
        "wasm_alloc_bytes",
        "js_func_calls",
        "js_alloc_bytes",
        "js_gc_minor_ops",
        "js_gc_major_ops",
        "js_backing_bytes",
        "raf_ops",
        "svg_alloc_ops",
        "html_alloc_ops",
        "node_other_ops",
        "dom_attr_ops",
        "dom_attr_bytes",
        "dom_tree_ops",
        "dom_text_ops",
        "dom_query_ops",
        "dom_listener_ops",
        "dom_nodes_live",
        "css_recalc_ops",
        "css_style_ops",
        "layout_forced_sync_ops",
        "layout_count",
        "paint_ops",
        "skia_command_ops",
        "compositor_commit_ops",
        "raster_task_ops",
    ];

    pub fn to_words(&self) -> [u64; 32] {
        [
            self.wasm_branches,
            self.wasm_mem_ops,
            self.wasm_int_divs,
            self.wasm_fp_ops,
            self.wasm_fp_trans,
            self.wasm_calls,
            self.wasm_alloc_ops,
            self.wasm_alloc_bytes,
            self.js_func_calls,
            self.js_alloc_bytes,
            self.js_gc_minor_ops,
            self.js_gc_major_ops,
            self.js_backing_bytes,
            self.raf_ops,
            self.svg_alloc_ops,
            self.html_alloc_ops,
            self.node_other_ops,
            self.dom_attr_ops,
            self.dom_attr_bytes,
            self.dom_tree_ops,
            self.dom_text_ops,
            self.dom_query_ops,
            self.dom_listener_ops,
            self.dom_nodes_live,
            self.css_recalc_ops,
            self.css_style_ops,
            self.layout_forced_sync_ops,
            self.layout_count,
            self.paint_ops,
            self.skia_command_ops,
            self.compositor_commit_ops,
            self.raster_task_ops,
        ]
    }

    pub fn from_words(w: [u64; 32]) -> Self {
        Self {
            wasm_branches: w[0],
            wasm_mem_ops: w[1],
            wasm_int_divs: w[2],
            wasm_fp_ops: w[3],
            wasm_fp_trans: w[4],
            wasm_calls: w[5],
            wasm_alloc_ops: w[6],
            wasm_alloc_bytes: w[7],
            js_func_calls: w[8],
            js_alloc_bytes: w[9],
            js_gc_minor_ops: w[10],
            js_gc_major_ops: w[11],
            js_backing_bytes: w[12],
            raf_ops: w[13],
            svg_alloc_ops: w[14],
            html_alloc_ops: w[15],
            node_other_ops: w[16],
            dom_attr_ops: w[17],
            dom_attr_bytes: w[18],
            dom_tree_ops: w[19],
            dom_text_ops: w[20],
            dom_query_ops: w[21],
            dom_listener_ops: w[22],
            dom_nodes_live: w[23],
            css_recalc_ops: w[24],
            css_style_ops: w[25],
            layout_forced_sync_ops: w[26],
            layout_count: w[27],
            paint_ops: w[28],
            skia_command_ops: w[29],
            compositor_commit_ops: w[30],
            raster_task_ops: w[31],
        }
    }

    pub fn compare(&self, baseline: &Self) -> WorkOpVerdict {
        compare_words(&self.to_words(), &baseline.to_words())
    }

    pub fn dominates(&self, other: &Self) -> bool {
        self.compare(other) == WorkOpVerdict::Dominates
    }

    pub fn non_regressing(&self, baseline: &Self) -> bool {
        self.compare(baseline).is_non_regressing()
    }

    /// Seeds L0 WASM words from a 96-byte `WorkOp`, leaving L1–L6 zeroed.
    pub fn from_work_op(op: &WorkOp) -> Self {
        Self {
            wasm_branches: op.branches,
            wasm_mem_ops: op.mem_ops,
            wasm_int_divs: op.int_divs,
            wasm_fp_ops: op.fp_ops,
            wasm_fp_trans: op.fp_trans,
            wasm_calls: op.calls,
            wasm_alloc_ops: op.alloc_ops,
            wasm_alloc_bytes: op.alloc_bytes,
            ..Self::default()
        }
    }

    /// Projects the 256-byte `BrowserWorkOp` into the frozen 96-byte `WorkOp` ABI:
    /// L0 passes through directly; L1, L2, L3+L4, and L5+L6 fold into `domain[0..4]` via saturating adds.
    pub fn to_work_op(&self) -> WorkOp {
        WorkOp {
            branches: self.wasm_branches,
            mem_ops: self.wasm_mem_ops,
            int_divs: self.wasm_int_divs,
            fp_ops: self.wasm_fp_ops,
            fp_trans: self.wasm_fp_trans,
            calls: self.wasm_calls,
            alloc_ops: self.wasm_alloc_ops,
            alloc_bytes: self.wasm_alloc_bytes,
            domain: [
                self.js_func_calls
                    .saturating_add(self.js_gc_minor_ops)
                    .saturating_add(self.js_gc_major_ops)
                    .saturating_add(self.raf_ops),
                self.svg_alloc_ops
                    .saturating_add(self.html_alloc_ops)
                    .saturating_add(self.node_other_ops)
                    .saturating_add(self.dom_attr_ops)
                    .saturating_add(self.dom_tree_ops)
                    .saturating_add(self.dom_text_ops)
                    .saturating_add(self.dom_query_ops)
                    .saturating_add(self.dom_listener_ops),
                self.css_recalc_ops
                    .saturating_add(self.css_style_ops)
                    .saturating_add(self.layout_forced_sync_ops)
                    .saturating_add(self.layout_count),
                self.paint_ops
                    .saturating_add(self.skia_command_ops)
                    .saturating_add(self.compositor_commit_ops)
                    .saturating_add(self.raster_task_ops),
            ],
        }
    }

    /// Zero-dependency flat JSON serialization matching `FIELD_NAMES`.
    pub fn to_json(&self) -> String {
        let w = self.to_words();
        let mut out = String::with_capacity(768);
        out.push('{');
        for i in 0..32 {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(Self::FIELD_NAMES[i]);
            out.push_str("\":");
            let _ = write!(out, "{}", w[i]);
        }
        out.push('}');
        out
    }

    /// Strict zero-dependency JSON parser for flat `BrowserWorkOp` objects (32 unsigned integers).
    /// Also accepts a wrapper object containing a `"browser_work_op": { ... }` sub-object.
    pub fn from_json(input: &str) -> Result<Self, String> {
        let trimmed = input.trim();
        let slice = if let Some(idx) = trimmed.find("\"browser_work_op\"") {
            let after = trimmed[idx + "\"browser_work_op\"".len()..].trim_start();
            let after = after
                .strip_prefix(':')
                .ok_or_else(|| "missing ':' after browser_work_op".to_string())?
                .trim_start();
            if !after.starts_with('{') {
                return Err("missing '{' after browser_work_op".into());
            }
            let sub = after;
            let mut depth = 0usize;
            let mut in_str = false;
            let mut esc = false;
            let mut end = None;
            for (pos, ch) in sub.char_indices() {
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
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(pos + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let e = end.ok_or_else(|| "unterminated browser_work_op object".to_string())?;
            &sub[..e]
        } else {
            trimmed
        };

        if !slice.starts_with('{') || !slice.ends_with('}') {
            return Err("expected JSON object for BrowserWorkOp".into());
        }
        let inner = slice[1..slice.len() - 1].trim();
        let mut words = [0u64; 32];
        let mut seen = [false; 32];
        if inner.is_empty() {
            return Err("empty BrowserWorkOp JSON object".into());
        }
        for pair in inner.split(',') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let (k_raw, v_raw) = pair
                .split_once(':')
                .ok_or_else(|| err_bwop_malformed(pair))?;
            let k = k_raw.trim();
            if !k.starts_with('"') || !k.ends_with('"') || k.len() < 2 {
                return Err(err_bwop_quoted(k));
            }
            let key = &k[1..k.len() - 1];
            let idx = Self::FIELD_NAMES
                .iter()
                .position(|&name| name == key)
                .ok_or_else(|| err_bwop_unknown(key))?;
            if seen[idx] {
                return Err(err_bwop_dup(key));
            }
            let v_str = v_raw.trim();
            if v_str.starts_with('-') || v_str.contains('.') {
                return Err(err_bwop_uint(key, v_str));
            }
            let val = v_str
                .parse::<u64>()
                .map_err(|_| err_bwop_u64(key, v_str))?;
            words[idx] = val;
            seen[idx] = true;
        }
        for (i, was_seen) in seen.iter().enumerate() {
            if !was_seen {
                return Err(err_bwop_missing(Self::FIELD_NAMES[i]));
            }
        }
        Ok(Self::from_words(words))
    }
}

fn is_simd_fp_op(sub: u32) -> bool {
    matches!(
        sub,
        65..=76     // f32x4 / f64x2 compares
        | 224..=227 // f32x4.abs/neg/sqrt/add (sqrt checked separately)
        | 228..=235 // f32x4.add/sub/mul/div/min/max/pmin/pmax
        | 236..=247 // f64x2.abs/neg/sqrt/add/sub/mul/div/min/max/pmin/pmax
    )
}

fn is_simd_fp_trans(sub: u32) -> bool {
    matches!(sub, 227 | 231 | 239 | 243) // f32x4.sqrt, f32x4.div, f64x2.sqrt, f64x2.div
}

/// Static instruction-mix scan over a WebAssembly module's Code section (id = 10),
/// returning both the frozen 96-byte scalar `WorkOp` and `WasmExtendedStats`
/// (including `10^depth` loop-weighted counts, SIMD, atomics, local/global traffic).
pub fn analyze_wasm_work_op_extended(wasm: &[u8]) -> Result<(WorkOp, WasmExtendedStats), String> {
    if wasm.len() < 8 || &wasm[0..8] != b"\x00asm\x01\x00\x00\x00" {
        return Err("invalid WebAssembly magic/version header".into());
    }
    let mut op = WorkOp::default();
    let mut ext = WasmExtendedStats::default();
    let mut i = 8usize;
    let mut cf_is_loop: Vec<bool> = Vec::with_capacity(16);

    while i < wasm.len() {
        let sid = wasm[i];
        i += 1;
        let slen = read_uleb32(wasm, &mut i)? as usize;
        if slen > wasm.len().saturating_sub(i) {
            return Err(err_wop_sec_trunc(sid));
        }
        let end = i + slen;
        if sid == 10 {
            let fn_count = read_uleb32(wasm, &mut i)?;
            for _ in 0..fn_count {
                let body_len = read_uleb32(wasm, &mut i)? as usize;
                if body_len > end.saturating_sub(i) {
                    return Err("function body truncated".into());
                }
                let body_end = i + body_len;
                let body = &wasm[..body_end];
                let local_decls = read_uleb32(body, &mut i)?;
                for _ in 0..local_decls {
                    let _cnt = read_uleb32(body, &mut i)?;
                    if i >= body_end {
                        return Err("local type truncated".into());
                    }
                    i += 1; // valtype
                }

                cf_is_loop.clear();
                let mut loop_depth: u32 = 0;

                while i < body_end {
                    let b = body[i];
                    i += 1;
                    ext.total_insns += 1;
                    let w = 10u64.saturating_pow(loop_depth.min(6));

                    match b {
                        0x02..=0x04 => {
                            // block (0x02), loop (0x03), if (0x04)
                            if i >= body_end {
                                return Err("blocktype truncated".into());
                            }
                            let bt = body[i];
                            if bt == 0x40 || (0x70..=0x7F).contains(&bt) || bt == 0x6F {
                                i += 1;
                            } else {
                                let _ = read_sleb64(body, &mut i)?;
                            }
                            let is_loop = b == 0x03;
                            cf_is_loop.push(is_loop);
                            if is_loop {
                                loop_depth += 1;
                                ext.loop_blocks += 1;
                                if (loop_depth as u64) > ext.max_loop_depth {
                                    ext.max_loop_depth = loop_depth as u64;
                                }
                            }
                        }
                        0x0B => {
                            // end
                            if let Some(was_loop) = cf_is_loop.pop() {
                                if was_loop && loop_depth > 0 {
                                    loop_depth -= 1;
                                }
                            }
                        }
                        0x0C | 0x0D => {
                            // br / br_if
                            op.branches += 1;
                            ext.weighted_branches = ext.weighted_branches.saturating_add(w);
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x0E => {
                            // br_table
                            op.branches += 1;
                            ext.weighted_branches = ext.weighted_branches.saturating_add(w);
                            let n = read_uleb32(body, &mut i)?;
                            if (n as usize) >= body_end.saturating_sub(i) {
                                return Err("truncated br_table targets".into());
                            }
                            for _ in 0..=n {
                                let _ = read_uleb32(body, &mut i)?;
                            }
                        }
                        0x10 => {
                            // call
                            op.calls += 1;
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x11 => {
                            // call_indirect
                            op.calls += 1;
                            let _ = read_uleb32(body, &mut i)?;
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x1C => {
                            // select_t
                            let n = read_uleb32(body, &mut i)? as usize;
                            if n > body_end.saturating_sub(i) {
                                return Err("truncated select_t immediates".into());
                            }
                            i += n;
                        }
                        0x20..=0x22 => {
                            // local.get / local.set / local.tee
                            ext.local_ops += 1;
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x23..=0x24 => {
                            // global.get / global.set
                            ext.global_ops += 1;
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x25..=0x26 => {
                            // table.get / table.set
                            ext.table_ops += 1;
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x28..=0x3E => {
                            // loads & stores
                            op.mem_ops += 1;
                            ext.weighted_mem_ops = ext.weighted_mem_ops.saturating_add(w);
                            let _ = read_uleb32(body, &mut i)?; // align
                            let _ = read_uleb64(body, &mut i)?; // offset (memory64-safe)
                        }
                        0x3F => {
                            // memory.size
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x40 => {
                            // memory.grow
                            op.alloc_ops += 1;
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0x41 => {
                            let _ = read_sleb64(body, &mut i)?;
                        }
                        0x42 => {
                            let _ = read_sleb64(body, &mut i)?;
                        }
                        0x43 => {
                            if 4 > body_end.saturating_sub(i) {
                                return Err("truncated f32.const".into());
                            }
                            i += 4;
                        }
                        0x44 => {
                            if 8 > body_end.saturating_sub(i) {
                                return Err("truncated f64.const".into());
                            }
                            i += 8;
                        }
                        0x6D..=0x70 | 0x7F..=0x82 => {
                            // i32/i64 div_s, div_u, rem_s, rem_u
                            op.int_divs += 1;
                        }
                        0x5B..=0x66
                        | 0x8B..=0x90
                        | 0x92..=0x94
                        | 0x96..=0x98
                        | 0x99..=0x9E
                        | 0xA0..=0xA2
                        | 0xA4..=0xA6 => {
                            // f32/f64 compares & arithmetic (excluding sqrt 0x91/0x9F & div 0x95/0xA3)
                            op.fp_ops += 1;
                            ext.weighted_fp_ops = ext.weighted_fp_ops.saturating_add(w);
                        }
                        0x91 | 0x95 | 0x9F | 0xA3 => {
                            // f32.sqrt / f32.div / f64.sqrt / f64.div
                            op.fp_trans += 1;
                            ext.weighted_fp_ops = ext.weighted_fp_ops.saturating_add(w);
                        }
                        0xD0 => {
                            // ref.null heaptype
                            let _ = read_sleb64(body, &mut i)?;
                        }
                        0xD2 => {
                            // ref.func funcidx
                            let _ = read_uleb32(body, &mut i)?;
                        }
                        0xFC => {
                            // Saturation truncs (0..=7), bulk memory (8..=11), table ops (12..=17)
                            let sub = read_uleb32(body, &mut i)?;
                            match sub {
                                0..=7 => {}
                                8 | 10 => {
                                    // memory.init / memory.copy (2 uleb32 immediates)
                                    op.mem_ops += 1;
                                    ext.bulk_mem_ops += 1;
                                    ext.weighted_mem_ops = ext.weighted_mem_ops.saturating_add(w);
                                    let _ = read_uleb32(body, &mut i)?;
                                    let _ = read_uleb32(body, &mut i)?;
                                }
                                11 => {
                                    // memory.fill (1 uleb32 immediate)
                                    op.mem_ops += 1;
                                    ext.bulk_mem_ops += 1;
                                    ext.weighted_mem_ops = ext.weighted_mem_ops.saturating_add(w);
                                    let _ = read_uleb32(body, &mut i)?;
                                }
                                9 => {
                                    // data.drop (1 uleb32 immediate)
                                    ext.bulk_mem_ops += 1;
                                    let _ = read_uleb32(body, &mut i)?;
                                }
                                12 | 14 => {
                                    // table.init / table.copy (2 uleb32 immediates)
                                    ext.table_ops += 1;
                                    let _ = read_uleb32(body, &mut i)?;
                                    let _ = read_uleb32(body, &mut i)?;
                                }
                                13 | 15..=17 => {
                                    // elem.drop / table.grow / table.size / table.fill (1 uleb32 immediate)
                                    ext.table_ops += 1;
                                    let _ = read_uleb32(body, &mut i)?;
                                }
                                _ => {}
                            }
                        }
                        0xFD => {
                            // SIMD prefix
                            let sub = read_uleb32(body, &mut i)?;
                            ext.simd_ops += 1;
                            ext.weighted_simd_ops = ext.weighted_simd_ops.saturating_add(w);
                            if is_simd_fp_trans(sub) {
                                ext.simd_fp_trans += 1;
                            } else if is_simd_fp_op(sub) {
                                ext.simd_fp_ops += 1;
                            }
                            match sub {
                                0..=11 | 92 | 93 => {
                                    // v128 load / store
                                    op.mem_ops += 1;
                                    ext.weighted_mem_ops = ext.weighted_mem_ops.saturating_add(w);
                                    let _ = read_uleb32(body, &mut i)?;
                                    let _ = read_uleb64(body, &mut i)?;
                                }
                                84..=91 => {
                                    // v128 load/store lane
                                    op.mem_ops += 1;
                                    ext.weighted_mem_ops = ext.weighted_mem_ops.saturating_add(w);
                                    let _ = read_uleb32(body, &mut i)?;
                                    let _ = read_uleb64(body, &mut i)?;
                                    if i >= body_end {
                                        return Err("truncated v128 load/store lane index".into());
                                    }
                                    i += 1;
                                }
                                12 | 13 => {
                                    // v128.const / i8x16.shuffle (16-byte immediate)
                                    if 16 > body_end.saturating_sub(i) {
                                        return Err("truncated v128.const/shuffle immediate".into());
                                    }
                                    i += 16;
                                }
                                21..=34 => {
                                    // lane extract/replace
                                    if i >= body_end {
                                        return Err("truncated v128 lane index".into());
                                    }
                                    i += 1;
                                }
                                _ => {}
                            }
                        }
                        0xFE => {
                            // Atomics prefix
                            let sub = read_uleb32(body, &mut i)?;
                            op.mem_ops += 1;
                            ext.atomic_ops += 1;
                            ext.weighted_mem_ops = ext.weighted_mem_ops.saturating_add(w);
                            if sub == 0x03 {
                                // atomic.fence has a single 0x00 reserved byte and NO memarg
                                if i >= body_end {
                                    return Err("truncated atomic.fence reserved byte".into());
                                }
                                i += 1;
                            } else {
                                let _ = read_uleb32(body, &mut i)?; // align
                                let _ = read_uleb64(body, &mut i)?; // offset
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        i = end;
    }
    Ok((op, ext))
}

/// Static instruction-mix scan over a WebAssembly module's Code section (id = 10).
/// Zero runtime overhead: does not modify or instrument the binary.
pub fn analyze_wasm_work_op(wasm: &[u8]) -> Result<WorkOp, String> {
    analyze_wasm_work_op_extended(wasm).map(|(op, _)| op)
}

/// Zero-execution static HTML + CSS + JS structural work-op analyzer (`<10 ms`, zero Chrome).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct StaticWebWorkOp {
    // HTML static structure
    pub html_elements: u64,
    pub html_max_depth: u64,
    pub html_inline_styles: u64,
    pub html_inline_handlers: u64,
    // CSS static complexity
    pub css_rules: u64,
    pub css_selectors: u64,
    pub css_declarations: u64,
    pub css_combinator_cost: u64,
    pub css_paint_props: u64,
    // JS static DOM/SVG/Layout/rAF sink inventory
    pub js_el_calls: u64,
    pub js_el_static_attrs: u64,
    pub js_svg_filter_primitives: u64,
    pub js_create_element_ns: u64,
    pub js_create_element: u64,
    pub js_set_attribute: u64,
    pub js_append_child: u64,
    pub js_classlist_ops: u64,
    pub js_forced_layout_reads: u64,
    pub js_raf_calls: u64, // Hard 0 invariant for Zero-rAF
    pub js_listener_calls: u64,
    pub js_inner_html_writes: u64,
    pub js_text_content_writes: u64,
}

impl StaticWebWorkOp {
    pub fn to_words(&self) -> [u64; 22] {
        [
            self.html_elements,
            self.html_max_depth,
            self.html_inline_styles,
            self.html_inline_handlers,
            self.css_rules,
            self.css_selectors,
            self.css_declarations,
            self.css_combinator_cost,
            self.css_paint_props,
            self.js_el_calls,
            self.js_el_static_attrs,
            self.js_svg_filter_primitives,
            self.js_create_element_ns,
            self.js_create_element,
            self.js_set_attribute,
            self.js_append_child,
            self.js_classlist_ops,
            self.js_forced_layout_reads,
            self.js_raf_calls,
            self.js_listener_calls,
            self.js_inner_html_writes,
            self.js_text_content_writes,
        ]
    }

    pub fn compare(&self, baseline: &Self) -> WorkOpVerdict {
        compare_words(&self.to_words(), &baseline.to_words())
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"html_elements\":{},\"html_max_depth\":{},\"html_inline_styles\":{},\"html_inline_handlers\":{},\"css_rules\":{},\"css_selectors\":{},\"css_declarations\":{},\"css_combinator_cost\":{},\"css_paint_props\":{},\"js_el_calls\":{},\"js_el_static_attrs\":{},\"js_svg_filter_primitives\":{},\"js_create_element_ns\":{},\"js_create_element\":{},\"js_set_attribute\":{},\"js_append_child\":{},\"js_classlist_ops\":{},\"js_forced_layout_reads\":{},\"js_raf_calls\":{},\"js_listener_calls\":{},\"js_inner_html_writes\":{},\"js_text_content_writes\":{}}}",
            self.html_elements,
            self.html_max_depth,
            self.html_inline_styles,
            self.html_inline_handlers,
            self.css_rules,
            self.css_selectors,
            self.css_declarations,
            self.css_combinator_cost,
            self.css_paint_props,
            self.js_el_calls,
            self.js_el_static_attrs,
            self.js_svg_filter_primitives,
            self.js_create_element_ns,
            self.js_create_element,
            self.js_set_attribute,
            self.js_append_child,
            self.js_classlist_ops,
            self.js_forced_layout_reads,
            self.js_raf_calls,
            self.js_listener_calls,
            self.js_inner_html_writes,
            self.js_text_content_writes,
        )
    }
}

fn is_html_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn count_ident_calls(src: &str, ident: &str) -> u64 {
    let bytes = src.as_bytes();
    let needle = ident.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return 0;
    }
    let mut count = 0u64;
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let next_ok = i + needle.len() == bytes.len() || !is_ident_byte(bytes[i + needle.len()]);
            if prev_ok && next_ok {
                count += 1;
            }
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

pub(crate) fn scan_css_block(css: &str, out: &mut StaticWebWorkOp) {
    // Strip /* ... */ comments on raw UTF-8 bytes so multi-byte sequences (>= 0x80) are preserved verbatim
    let mut clean_bytes = Vec::with_capacity(css.len());
    let b = css.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            clean_bytes.push(b[i]);
            i += 1;
        }
    }
    let clean = String::from_utf8_lossy(&clean_bytes);

    let mut depth = 0usize;
    let mut buf = String::new();
    for ch in clean.chars() {
        match ch {
            '{' => {
                let header = buf.trim();
                if !header.is_empty() && !header.starts_with('@') {
                    out.css_rules += 1;
                    for sel in header.split(',') {
                        let s = sel.trim();
                        if s.is_empty() {
                            continue;
                        }
                        out.css_selectors += 1;
                        let mut cost = 1u64;
                        if s.contains('*') {
                            cost += 3;
                        }
                        cost += s.split_whitespace().count().saturating_sub(1) as u64;
                        cost += s.matches('>').count() as u64;
                        cost += s.matches('[').count() as u64;
                        cost += s.matches(':').count() as u64;
                        out.css_combinator_cost += cost;
                    }
                }
                buf.clear();
                depth += 1;
            }
            '}' => {
                if depth > 0 {
                    // Count declarations in leaf rule block
                    for decl in buf.split(';') {
                        let d = decl.trim();
                        if let Some((prop, _)) = d.split_once(':') {
                            let p = prop.trim().to_ascii_lowercase();
                            if !p.is_empty() {
                                out.css_declarations += 1;
                                if matches!(
                                    p.as_str(),
                                    "filter"
                                        | "backdrop-filter"
                                        | "box-shadow"
                                        | "will-change"
                                        | "transform"
                                        | "transition"
                                        | "opacity"
                                        | "overflow"
                                        | "overflow-x"
                                        | "overflow-y"
                                        | "border-radius"
                                ) {
                                    out.css_paint_props += 1;
                                }
                            }
                        }
                    }
                    depth -= 1;
                }
                buf.clear();
            }
            _ => buf.push(ch),
        }
    }
}

pub(crate) fn scan_js_block(js: &str, out: &mut StaticWebWorkOp) {
    // Strip JS comments (`// ...` and `/* ... */`) on raw UTF-8 bytes so multi-byte glyphs stay intact
    let b = js.as_bytes();
    let mut code_bytes = Vec::with_capacity(js.len());
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\'' || c == b'"' || c == b'`' {
            let q = c;
            code_bytes.push(c);
            i += 1;
            while i < b.len() {
                let ch = b[i];
                code_bytes.push(ch);
                i += 1;
                if ch == b'\\' && i < b.len() {
                    code_bytes.push(b[i]);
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
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            code_bytes.push(c);
            i += 1;
        }
    }
    let code = String::from_utf8_lossy(&code_bytes);

    out.js_create_element_ns += count_ident_calls(&code, "createElementNS");
    out.js_create_element += count_ident_calls(&code, "createElement");
    out.js_set_attribute += count_ident_calls(&code, "setAttribute");
    out.js_append_child += count_ident_calls(&code, "appendChild");
    out.js_classlist_ops += count_ident_calls(&code, "classList");
    out.js_forced_layout_reads += count_ident_calls(&code, "getBoundingClientRect")
        + count_ident_calls(&code, "getBBox")
        + count_ident_calls(&code, "getComputedTextLength");
    out.js_raf_calls += count_ident_calls(&code, "requestAnimationFrame");
    out.js_listener_calls += count_ident_calls(&code, "addEventListener");
    out.js_inner_html_writes += count_ident_calls(&code, "innerHTML");
    out.js_text_content_writes += count_ident_calls(&code, "textContent");

    // Scan literal `el('tag', { ... })` sites for exact static attr & filter counts
    let cb = code.as_bytes();
    let mut pos = 0usize;
    while pos + 3 < cb.len() {
        if cb[pos] == b'e'
            && cb[pos + 1] == b'l'
            && cb[pos + 2] == b'('
            && (pos == 0 || (!is_ident_byte(cb[pos - 1]) && cb[pos - 1] != b'.'))
        {
            // Skip `function el(`
            let before = code[..pos].trim_end();
            if !before.ends_with("function") {
                out.js_el_calls += 1;
                // Check first argument literal tag
                let mut k = pos + 3;
                while k < cb.len() && cb[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < cb.len() && (cb[k] == b'\'' || cb[k] == b'"') {
                    let q = cb[k];
                    k += 1;
                    let tstart = k;
                    while k < cb.len() && cb[k] != q {
                        k += 1;
                    }
                    let tag = &code[tstart..k];
                    if matches!(
                        tag,
                        "filter" | "feTurbulence" | "feColorMatrix" | "feComponentTransfer" | "feGaussianBlur"
                    ) {
                        out.js_svg_filter_primitives += 1;
                    }
                    if k < cb.len() {
                        k += 1;
                    }
                    // Skip to comma then optional `{ ... }` literal
                    while k < cb.len() && cb[k] != b',' && cb[k] != b')' {
                        k += 1;
                    }
                    if k < cb.len() && cb[k] == b',' {
                        k += 1;
                        while k < cb.len() && cb[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if k < cb.len() && cb[k] == b'{' {
                            // Count top-level `key:` entries in `{ ... }`
                            let mut brace = 0usize;
                            let mut paren = 0usize;
                            let mut bracket = 0usize;
                            while k < cb.len() {
                                let ch = cb[k];
                                if ch == b'\'' || ch == b'"' || ch == b'`' {
                                    let sq = ch;
                                    k += 1;
                                    while k < cb.len() {
                                        if cb[k] == b'\\' {
                                            k += 2;
                                            continue;
                                        }
                                        if cb[k] == sq {
                                            k += 1;
                                            break;
                                        }
                                        k += 1;
                                    }
                                    continue;
                                }
                                match ch {
                                    b'{' => brace += 1,
                                    b'}' => {
                                        brace -= 1;
                                        if brace == 0 {
                                            break;
                                        }
                                    }
                                    b'(' => paren += 1,
                                    b')' => paren = paren.saturating_sub(1),
                                    b'[' => bracket += 1,
                                    b']' => bracket = bracket.saturating_sub(1),
                                    b':' if brace == 1 && paren == 0 && bracket == 0 => {
                                        out.js_el_static_attrs += 1;
                                    }
                                    _ => {}
                                }
                                k += 1;
                            }
                        }
                    }
                }
            }
            pos += 3;
        } else {
            pos += 1;
        }
    }
}

/// Single-pass zero-dependency static HTML/CSS/JS ops analyzer.
/// Extracts `<style>` blocks, `<script>` blocks, and all HTML markup regions
/// (including markup placed after `</script>`).
pub fn analyze_web_static(html: &str) -> StaticWebWorkOp {
    let mut out = StaticWebWorkOp::default();
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let mut i = 0usize;
    let mut depth = 0u64;

    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        // HTML comment <!-- ... -->
        if html[i..].starts_with("<!--") {
            if let Some(end_rel) = html[i + 4..].find("-->") {
                i += 4 + end_rel + 3;
                continue;
            }
            break;
        }
        // <!DOCTYPE ...>
        if html[i..].starts_with("<!") {
            if let Some(end_rel) = html[i..].find('>') {
                i += end_rel + 1;
                continue;
            }
            break;
        }
        let close_gt = match html[i..].find('>') {
            Some(rel) => i + rel,
            None => break,
        };
        let raw_tag = &html[i + 1..close_gt];
        let trimmed = raw_tag.trim();
        if let Some(rest) = trimmed.strip_prefix('/') {
            let _tag = rest.split_whitespace().next().unwrap_or("");
            depth = depth.saturating_sub(1);
            i = close_gt + 1;
            continue;
        }
        let self_closing = trimmed.ends_with('/');
        let tag_lower = trimmed
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();

        if !tag_lower.is_empty() && tag_lower.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
            out.html_elements += 1;
            let lower_attr = &lower[i + 1..close_gt];
            if lower_attr.contains(" style=") {
                out.html_inline_styles += 1;
            }
            for ev in [" onclick=", " onchange=", " oninput=", " onload=", " onsubmit="] {
                if lower_attr.contains(ev) {
                    out.html_inline_handlers += 1;
                }
            }
            if !self_closing && !is_html_void_tag(&tag_lower) {
                depth += 1;
                if depth > out.html_max_depth {
                    out.html_max_depth = depth;
                }
            }
        }

        i = close_gt + 1;
        if tag_lower == "style" && !self_closing {
            if let Some(end_rel) = lower[i..].find("</style>") {
                scan_css_block(&html[i..i + end_rel], &mut out);
                i += end_rel + "</style>".len();
                depth = depth.saturating_sub(1);
            }
        } else if tag_lower == "script" && !self_closing {
            if let Some(end_rel) = lower[i..].find("</script>") {
                scan_js_block(&html[i..i + end_rel], &mut out);
                i += end_rel + "</script>".len();
                depth = depth.saturating_sub(1);
            }
        }
    }
    out
}

#[cold] fn err_bwop_malformed(p: &str) -> String { format!("malformed JSON entry: {p}") }
#[cold] fn err_bwop_quoted(k: &str) -> String { format!("expected quoted key, got: {k}") }
#[cold] fn err_bwop_unknown(k: &str) -> String { format!("unknown BrowserWorkOp field: {k}") }
#[cold] fn err_bwop_dup(k: &str) -> String { format!("duplicate BrowserWorkOp field: {k}") }
#[cold] fn err_bwop_uint(k: &str, v: &str) -> String { format!("invalid unsigned integer for {k}: {v}") }
#[cold] fn err_bwop_u64(k: &str, v: &str) -> String { format!("invalid u64 for {k}: {v}") }
#[cold] fn err_bwop_missing(k: &str) -> String { format!("missing BrowserWorkOp field: {k}") }
#[cold] fn err_wop_sec_trunc(sid: u8) -> String { format!("section {sid} truncated") }

#[cfg(test)]
mod sr_compare_tests {
    use super::*;

    #[test]
    fn compare_sr_treats_div_to_mul_as_dominates_and_reverse_as_regressed() {
        let base = WorkOp { fp_ops: 745, fp_trans: 54, ..WorkOp::default() };
        let cand = WorkOp { fp_ops: 773, fp_trans: 26, ..WorkOp::default() };

        // Raw coordinate comparison sees a spurious Tradeoff
        assert_eq!(cand.compare(&base), WorkOpVerdict::Tradeoff);
        assert!(!cand.non_regressing(&base));

        // Strength-reduction basis Phi(f, t) = (f + t, t) sees strict Dominance
        assert_eq!(cand.compare_sr(&base), WorkOpVerdict::Dominates);
        assert!(cand.dominates_sr(&base));
        assert!(cand.non_regressing_sr(&base));

        // Flip symmetry: reverse de-optimization is strictly Regressed
        assert_eq!(base.compare_sr(&cand), WorkOpVerdict::Regressed);
        assert!(!base.non_regressing_sr(&cand));

        // Antisymmetry: identical vectors are Equal
        assert_eq!(base.compare_sr(&base), WorkOpVerdict::Equal);
    }

    #[test]
    fn compare_sr_reports_honest_tradeoff_when_div_costs_two_muls() {
        let base = WorkOp { fp_ops: 10, fp_trans: 4, ..WorkOp::default() };
        let cand = WorkOp { fp_ops: 12, fp_trans: 3, ..WorkOp::default() };
        assert_eq!(cand.compare_sr(&base), WorkOpVerdict::Tradeoff);
        assert_eq!(base.compare_sr(&cand), WorkOpVerdict::Tradeoff);
    }

    #[test]
    fn compare_sr_preserves_raw_dominance_and_handles_u64_max_without_overflow() {
        let base = WorkOp { branches: 5, fp_ops: u64::MAX - 1, fp_trans: 10, ..WorkOp::default() };
        let cand = WorkOp { branches: 5, fp_ops: u64::MAX, fp_trans: 9, ..WorkOp::default() };
        assert_eq!(cand.compare_sr(&base), WorkOpVerdict::Dominates);

        let reg = WorkOp { branches: 5, fp_ops: u64::MAX, fp_trans: 10, ..WorkOp::default() };
        assert_eq!(reg.compare_sr(&base), WorkOpVerdict::Regressed);

        let raw_dom = WorkOp { branches: 4, fp_ops: 1, fp_trans: 2, ..WorkOp::default() };
        let raw_base = WorkOp { branches: 5, fp_ops: 1, fp_trans: 2, ..WorkOp::default() };
        assert_eq!(raw_dom.compare(&raw_base), WorkOpVerdict::Dominates);
        assert_eq!(raw_dom.compare_sr(&raw_base), WorkOpVerdict::Dominates);
    }
}
