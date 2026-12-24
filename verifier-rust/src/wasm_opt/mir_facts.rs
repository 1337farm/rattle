// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Attribution & License: https://github.com/1337farm/licensing
//
// Compiler-truth Rust MIR fact extractor (`rattle_wasm_opt --mir-facts <file.mir>`).
// Parses stable `rustc --emit=mir` output directly — zero external dependencies,
// zero `.unwrap()`, zero recursion, zero loop heap churn. Computes exact natural
// loop bodies via iterative CFG dominators, then extracts monomorphized clone,
// `.cloned()`, `to_vec()`, heap allocation, and normal-path `drop()` facts with
// exact `in_loop` classification directly from `rustc`'s type-checked MIR.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use super::build_op::json_esc;

pub const MIR_FACTS_SCHEMA: &str = "rattle.mir_facts.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirFactKind {
    CloneCall,
    ClonedCall,
    ToVecCall,
    AllocCall,
    DropSite,
}

impl MirFactKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            MirFactKind::CloneCall => "clone_call",
            MirFactKind::ClonedCall => "cloned_call",
            MirFactKind::ToVecCall => "to_vec_call",
            MirFactKind::AllocCall => "alloc_call",
            MirFactKind::DropSite => "drop_site",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirFact {
    pub fn_name: String,
    pub bb: usize,
    pub kind: MirFactKind,
    pub in_loop: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirFuncSummary {
    pub name: String,
    pub bb_count: usize,
    pub local_count: usize,
    pub natural_loop_count: usize,
    pub loop_blocks: usize,
    pub clone_calls: u64,
    pub clone_in_loop: u64,
    pub cloned_calls: u64,
    pub cloned_in_loop: u64,
    pub to_vec_calls: u64,
    pub to_vec_in_loop: u64,
    pub alloc_calls: u64,
    pub alloc_in_loop: u64,
    pub drop_sites: u64,
    pub drop_in_loop: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirFactsReport {
    pub source: String,
    pub func_count: u64,
    pub functions_with_loops: u64,
    pub total_clone_calls: u64,
    pub total_clone_in_loop: u64,
    pub total_cloned_calls: u64,
    pub total_cloned_in_loop: u64,
    pub total_to_vec_calls: u64,
    pub total_to_vec_in_loop: u64,
    pub total_alloc_calls: u64,
    pub total_alloc_in_loop: u64,
    pub total_drop_sites: u64,
    pub total_drop_in_loop: u64,
    pub functions: Vec<MirFuncSummary>,
    pub facts: Vec<MirFact>,
}

struct PendingFact {
    bb: usize,
    kind: MirFactKind,
    detail: String,
}

fn parse_bb_id(s: &str) -> Option<usize> {
    let rest = s.strip_prefix("bb")?;
    let mut end = 0usize;
    let bytes = rest.as_bytes();
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 {
        return None;
    }
    rest[..end].parse::<usize>().ok()
}

fn extract_fn_name(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("fn ")?;
    let paren = rest.find('(')?;
    let name = rest[..paren].trim();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn collect_bb_targets(line: &str, out: &mut Vec<usize>) {
    let b = line.as_bytes();
    let mut i = 0usize;
    while i + 2 < b.len() {
        if b[i] == b'b' && b[i + 1] == b'b' && b[i + 2].is_ascii_digit() {
            let prev_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            if prev_ok {
                if let Some(id) = parse_bb_id(&line[i..]) {
                    out.push(id);
                }
            }
            i += 2;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
}

fn is_heap_alloc_callee(callee: &str) -> bool {
    callee.contains("Vec::<")
        && (callee.contains(">::new") || callee.contains(">::with_capacity"))
        || callee.contains("HashMap::<")
            && (callee.contains(">::new") || callee.contains(">::with_capacity"))
        || callee.contains("HashSet::<")
            && (callee.contains(">::new") || callee.contains(">::with_capacity"))
        || callee.contains("BTreeMap::<") && callee.contains(">::new")
        || callee.contains("BTreeSet::<") && callee.contains(">::new")
        || callee.contains("String::from")
        || callee.contains("String::new")
        || callee.contains("String::with_capacity")
        || callee.contains("Box::<") && callee.contains(">::new")
        || callee.contains("ToString::to_string")
        || callee.contains("ToOwned::to_owned")
}

fn extract_callee_from_line(trimmed: &str) -> Option<&str> {
    let arrow = trimmed.find(" -> [")?;
    let call_part = trimmed[..arrow].trim();
    let rhs = if let Some(eq) = call_part.find(" = ") {
        call_part[eq + 3..].trim()
    } else {
        call_part
    };
    let lp = rhs.find('(')?;
    let callee = rhs[..lp].trim();
    if callee.is_empty() {
        None
    } else {
        Some(callee)
    }
}

fn classify_call_line(trimmed: &str) -> Option<(MirFactKind, &str)> {
    // Skip duplicate panic/cleanup unwind drop edges.
    if trimmed.starts_with("drop(") {
        if trimmed.contains("terminate(cleanup)") {
            return None;
        }
        let rp = trimmed.find(')')?;
        let target = trimmed[5..rp].trim();
        return Some((MirFactKind::DropSite, target));
    }
    let callee = extract_callee_from_line(trimmed)?;
    if callee.contains("as Clone>::clone") || callee.ends_with("::clone") {
        return Some((MirFactKind::CloneCall, callee));
    }
    if callee.ends_with("::cloned") {
        return Some((MirFactKind::ClonedCall, callee));
    }
    if callee.ends_with("::to_vec") {
        return Some((MirFactKind::ToVecCall, callee));
    }
    if is_heap_alloc_callee(callee) {
        return Some((MirFactKind::AllocCall, callee));
    }
    None
}

/// Computes natural-loop block membership via iterative CFG dominators.
/// Returns `(natural_loop_count, in_loop_flags)`.
fn compute_natural_loops(bb_count: usize, succs: &[Vec<usize>]) -> (usize, Vec<bool>) {
    if bb_count == 0 {
        return (0, Vec::new());
    }
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); bb_count];
    for (u, edges) in succs.iter().enumerate() {
        for &v in edges {
            if v < bb_count {
                preds[v].push(u);
            }
        }
    }

    // Compute reachable blocks from bb0 iteratively.
    let mut reachable = vec![false; bb_count];
    let mut stack: Vec<usize> = Vec::with_capacity(bb_count.min(64));
    reachable[0] = true;
    stack.push(0);
    while let Some(u) = stack.pop() {
        for &v in &succs[u] {
            if v < bb_count && !reachable[v] {
                reachable[v] = true;
                stack.push(v);
            }
        }
    }

    // Word-packed bitset dominators (zero external deps, O(words) intersection).
    let words = (bb_count + 63) / 64;
    let mut dom = vec![!0u64; bb_count * words];
    let last_mask = if bb_count % 64 == 0 {
        !0u64
    } else {
        (1u64 << (bb_count % 64)) - 1
    };
    for u in 0..bb_count {
        dom[u * words + (words - 1)] &= last_mask;
    }
    // Entry block bb0 is dominated only by {0}.
    for w in 0..words {
        dom[w] = 0;
    }
    dom[0] = 1;

    let mut scratch = vec![0u64; words];
    let mut changed = true;
    let mut iter_cap = bb_count.saturating_mul(2).max(16);
    while changed && iter_cap > 0 {
        changed = false;
        iter_cap -= 1;
        for u in 1..bb_count {
            if !reachable[u] {
                continue;
            }
            let mut initialized = false;
            for &p in &preds[u] {
                if !reachable[p] {
                    continue;
                }
                if !initialized {
                    for w in 0..words {
                        scratch[w] = dom[p * words + w];
                    }
                    initialized = true;
                } else {
                    for w in 0..words {
                        scratch[w] &= dom[p * words + w];
                    }
                }
            }
            if !initialized {
                continue;
            }
            scratch[u / 64] |= 1u64 << (u % 64);
            let mut diff = false;
            for w in 0..words {
                if dom[u * words + w] != scratch[w] {
                    dom[u * words + w] = scratch[w];
                    diff = true;
                }
            }
            if diff {
                changed = true;
            }
        }
    }

    // Back-edges u -> h where h dominates u define natural loop headers.
    let mut headers: BTreeSet<usize> = BTreeSet::new();
    let mut in_loop = vec![false; bb_count];
    for u in 0..bb_count {
        if !reachable[u] {
            continue;
        }
        for &h in &succs[u] {
            if h >= bb_count || !reachable[h] {
                continue;
            }
            let h_dom_u = (dom[u * words + (h / 64)] & (1u64 << (h % 64))) != 0;
            if h_dom_u {
                headers.insert(h);
                in_loop[h] = true;
                if u != h {
                    in_loop[u] = true;
                    stack.clear();
                    stack.push(u);
                    while let Some(cur) = stack.pop() {
                        for &p in &preds[cur] {
                            if p < bb_count && !in_loop[p] && p != h {
                                in_loop[p] = true;
                                stack.push(p);
                            }
                        }
                    }
                }
            }
        }
    }
    (headers.len(), in_loop)
}

fn push_pending_fact(out: &mut Vec<PendingFact>, bb: usize, kind: MirFactKind, detail: &str) {
    out.push(PendingFact {
        bb,
        kind,
        detail: detail.to_string(),
    });
}

fn push_mir_fact(out: &mut Vec<MirFact>, fn_name: &str, pf: PendingFact, in_loop: bool) {
    out.push(MirFact {
        fn_name: fn_name.to_string(),
        bb: pf.bb,
        kind: pf.kind,
        in_loop,
        detail: pf.detail,
    });
}

fn finalize_function(
    name: String,
    local_count: usize,
    succs: &[Vec<usize>],
    pending: &mut Vec<PendingFact>,
    report: &mut MirFactsReport,
) {
    let bb_count = succs.len();
    let (natural_loop_count, in_loop_flags) = compute_natural_loops(bb_count, succs);
    let loop_blocks = in_loop_flags.iter().filter(|&&f| f).count();
    let mut fs = MirFuncSummary {
        name: name.clone(),
        bb_count,
        local_count,
        natural_loop_count,
        loop_blocks,
        clone_calls: 0,
        clone_in_loop: 0,
        cloned_calls: 0,
        cloned_in_loop: 0,
        to_vec_calls: 0,
        to_vec_in_loop: 0,
        alloc_calls: 0,
        alloc_in_loop: 0,
        drop_sites: 0,
        drop_in_loop: 0,
    };

    for pf in pending.drain(..) {
        let in_loop = in_loop_flags.get(pf.bb).copied().unwrap_or(false);
        match pf.kind {
            MirFactKind::CloneCall => {
                fs.clone_calls += 1;
                if in_loop {
                    fs.clone_in_loop += 1;
                }
            }
            MirFactKind::ClonedCall => {
                fs.cloned_calls += 1;
                if in_loop {
                    fs.cloned_in_loop += 1;
                }
            }
            MirFactKind::ToVecCall => {
                fs.to_vec_calls += 1;
                if in_loop {
                    fs.to_vec_in_loop += 1;
                }
            }
            MirFactKind::AllocCall => {
                fs.alloc_calls += 1;
                if in_loop {
                    fs.alloc_in_loop += 1;
                }
            }
            MirFactKind::DropSite => {
                fs.drop_sites += 1;
                if in_loop {
                    fs.drop_in_loop += 1;
                }
            }
        }
        push_mir_fact(&mut report.facts, &name, pf, in_loop);
    }

    report.func_count += 1;
    if natural_loop_count > 0 {
        report.functions_with_loops += 1;
    }
    report.total_clone_calls += fs.clone_calls;
    report.total_clone_in_loop += fs.clone_in_loop;
    report.total_cloned_calls += fs.cloned_calls;
    report.total_cloned_in_loop += fs.cloned_in_loop;
    report.total_to_vec_calls += fs.to_vec_calls;
    report.total_to_vec_in_loop += fs.to_vec_in_loop;
    report.total_alloc_calls += fs.alloc_calls;
    report.total_alloc_in_loop += fs.alloc_in_loop;
    report.total_drop_sites += fs.drop_sites;
    report.total_drop_in_loop += fs.drop_in_loop;
    report.functions.push(fs);
}

fn ensure_succ_len(succs: &mut Vec<Vec<usize>>, bb: usize) {
    if succs.len() <= bb {
        succs.resize_with(bb + 1, Vec::new);
    }
}

fn start_function(line: &str) -> Option<String> {
    extract_fn_name(line).map(|s| s.to_string())
}

pub fn analyze_mir_source(src: &str, source_label: &str) -> MirFactsReport {
    let mut report = MirFactsReport {
        source: source_label.to_string(),
        func_count: 0,
        functions_with_loops: 0,
        total_clone_calls: 0,
        total_clone_in_loop: 0,
        total_cloned_calls: 0,
        total_cloned_in_loop: 0,
        total_to_vec_calls: 0,
        total_to_vec_in_loop: 0,
        total_alloc_calls: 0,
        total_alloc_in_loop: 0,
        total_drop_sites: 0,
        total_drop_in_loop: 0,
        functions: Vec::new(),
        facts: Vec::new(),
    };

    let mut cur_fn: Option<String> = None;
    let mut cur_bb: Option<usize> = None;
    let mut local_count = 0usize;
    let mut succs: Vec<Vec<usize>> = Vec::with_capacity(32);
    let mut pending: Vec<PendingFact> = Vec::with_capacity(32);
    let mut targets: Vec<usize> = Vec::with_capacity(8);

    for raw in src.lines() {
        let t = raw.trim();
        if raw.starts_with("fn ") && raw.ends_with('{') {
            if let Some(prev_name) = cur_fn.take() {
                finalize_function(prev_name, local_count, &succs, &mut pending, &mut report);
            }
            cur_fn = start_function(raw);
            cur_bb = None;
            local_count = 0;
            succs.clear();
            pending.clear();
            continue;
        }
        if cur_fn.is_none() {
            continue;
        }
        if raw == "}" {
            if let Some(prev_name) = cur_fn.take() {
                finalize_function(prev_name, local_count, &succs, &mut pending, &mut report);
            }
            cur_bb = None;
            succs.clear();
            pending.clear();
            continue;
        }
        if t.starts_with("let mut _") || t.starts_with("let _") {
            local_count += 1;
            continue;
        }
        if t.starts_with("bb") && t.ends_with(": {") {
            if let Some(bb) = parse_bb_id(t) {
                cur_bb = Some(bb);
                ensure_succ_len(&mut succs, bb);
            }
            continue;
        }
        if let Some(bb) = cur_bb {
            if t == "}" {
                cur_bb = None;
                continue;
            }
            if t.starts_with("goto -> ")
                || t.starts_with("switchInt(")
                || t.starts_with("assert(")
                || t.contains(" -> [")
            {
                targets.clear();
                collect_bb_targets(t, &mut targets);
                for &dst in &targets {
                    ensure_succ_len(&mut succs, dst);
                    if !succs[bb].contains(&dst) {
                        succs[bb].push(dst);
                    }
                }
            }
            if let Some((kind, detail)) = classify_call_line(t) {
                push_pending_fact(&mut pending, bb, kind, detail);
            }
        }
    }

    if let Some(prev_name) = cur_fn.take() {
        finalize_function(prev_name, local_count, &succs, &mut pending, &mut report);
    }

    report
}

pub fn analyze_mir_file(path: &Path) -> Result<MirFactsReport, String> {
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return Err(format!("read {} failed: {e}", path.display())),
    };
    let label = path.to_string_lossy().replace('\\', "/");
    Ok(analyze_mir_source(&raw, &label))
}

impl MirFactsReport {
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(1024 + self.facts.len() * 128);
        let _ = write!(
            out,
            "{{\"schema\":\"{}\",\"source\":{},\"func_count\":{},\"functions_with_loops\":{},\"totals\":{{\"clone_calls\":{},\"clone_in_loop\":{},\"cloned_calls\":{},\"cloned_in_loop\":{},\"to_vec_calls\":{},\"to_vec_in_loop\":{},\"alloc_calls\":{},\"alloc_in_loop\":{},\"drop_sites\":{},\"drop_in_loop\":{}}},\"facts\":[",
            MIR_FACTS_SCHEMA,
            json_esc(&self.source),
            self.func_count,
            self.functions_with_loops,
            self.total_clone_calls,
            self.total_clone_in_loop,
            self.total_cloned_calls,
            self.total_cloned_in_loop,
            self.total_to_vec_calls,
            self.total_to_vec_in_loop,
            self.total_alloc_calls,
            self.total_alloc_in_loop,
            self.total_drop_sites,
            self.total_drop_in_loop,
        );
        for (i, f) in self.facts.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"fn\":{},\"bb\":{},\"kind\":{},\"in_loop\":{},\"detail\":{}}}",
                json_esc(&f.fn_name),
                f.bb,
                json_esc(f.kind.as_str()),
                f.in_loop,
                json_esc(&f.detail),
            );
        }
        out.push_str("]}");
        out
    }

    pub fn format_text(&self, top: usize) -> String {
        let mut out = String::with_capacity(1024);
        let _ = writeln!(
            out,
            "mir-facts source={} funcs={} with_loops={}",
            self.source, self.func_count, self.functions_with_loops
        );
        let _ = writeln!(
            out,
            "  totals: clone={} (loop={}) cloned={} (loop={}) to_vec={} (loop={}) alloc={} (loop={}) drop={} (loop={})",
            self.total_clone_calls,
            self.total_clone_in_loop,
            self.total_cloned_calls,
            self.total_cloned_in_loop,
            self.total_to_vec_calls,
            self.total_to_vec_in_loop,
            self.total_alloc_calls,
            self.total_alloc_in_loop,
            self.total_drop_sites,
            self.total_drop_in_loop,
        );
        let mut ranked: Vec<&MirFuncSummary> = self.functions.iter().collect();
        ranked.sort_by(|a, b| {
            let sa = a.clone_in_loop + a.cloned_in_loop + a.to_vec_in_loop + a.alloc_in_loop;
            let sb = b.clone_in_loop + b.cloned_in_loop + b.to_vec_in_loop + b.alloc_in_loop;
            sb.cmp(&sa).then_with(|| b.drop_in_loop.cmp(&a.drop_in_loop))
        });
        let lim = top.min(ranked.len());
        if lim > 0 {
            let _ = writeln!(out, "  top {lim} hot functions (by in-loop clone/alloc):");
            for f in ranked.iter().take(lim) {
                let hot = f.clone_in_loop + f.cloned_in_loop + f.to_vec_in_loop + f.alloc_in_loop;
                if hot == 0 && f.drop_in_loop == 0 {
                    break;
                }
                let _ = writeln!(
                    out,
                    "    {} [loops={} bbs={}] clone={}/{} cloned={}/{} to_vec={}/{} alloc={}/{} drop={}/{}",
                    f.name,
                    f.natural_loop_count,
                    f.bb_count,
                    f.clone_in_loop,
                    f.clone_calls,
                    f.cloned_in_loop,
                    f.cloned_calls,
                    f.to_vec_in_loop,
                    f.to_vec_calls,
                    f.alloc_in_loop,
                    f.alloc_calls,
                    f.drop_in_loop,
                    f.drop_sites,
                );
            }
        }
        out
    }
}
