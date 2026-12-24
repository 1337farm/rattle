// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Deterministic, zero-dependency WebAssembly bottleneck profiler for
// `rattle_wasm_opt --profile-wasm <file.wasm> [--json]`.
// Measures actual irreducible op & byte distributions before rewriting:
//   - Section byte breakdown
//   - Per-function byte/insn/local/mem/fp/f32.div/simd/loop stats
//   - Syntactic repeated `[local.get base, local.get idx, i32.const k, i32.shl, i32.add]`
//     patterns vs strictly sound basic-block CSE-able `live_redundant_addr_calcs`
//   - `local.set X -> end -> local.get X` boundary-crossing reloads
//   - Sound write-once top-level (depth 0, non-parameter, written-before-read) constant
//     `f32` locals used as `f32.div` divisors (exact normal-reciprocal pow2 vs non-pow2)

use super::codec::read_uleb32;
use super::ir::{decode_insns, Insn};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
pub struct SectionStat {
    pub id: u8,
    pub name: &'static str,
    pub bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuncProfile {
    pub index: u32,
    pub name: String,
    pub code_bytes: usize,
    pub insns: usize,
    pub params: u32,
    pub locals: u32,
    pub local_ops: usize,
    pub global_ops: usize,
    pub mem_ops: usize,
    pub fp_ops: usize,
    pub f32_div_ops: usize,
    pub simd_ops: usize,
    pub loops: usize,
    pub branches: usize,
    pub repeated_addr_patterns: usize,
    pub live_redundant_addr_calcs: usize,
    pub set_end_get_same: usize,
    pub f32_div_const_local_sites: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct F32DivConstLocal {
    pub func_index: u32,
    pub func_name: String,
    pub local_index: u32,
    pub value: f32,
    pub use_count: usize,
    pub is_pow2: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpcodeStat {
    pub opcode: String,
    pub count: usize,
    pub bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WasmProfileReport {
    pub total_bytes: usize,
    pub code_bytes: usize,
    pub import_func_count: u32,
    pub function_count: usize,
    pub total_insns: usize,
    pub total_locals: u32,
    pub local_ops: usize,
    pub global_ops: usize,
    pub mem_ops: usize,
    pub fp_ops: usize,
    pub f32_div_ops: usize,
    pub simd_ops: usize,
    pub loop_blocks: usize,
    pub branches: usize,
    pub repeated_addr_patterns: usize,
    pub live_redundant_addr_calcs: usize,
    pub set_end_get_same: usize,
    pub f32_div_const_local_sites: usize,
    pub sections: Vec<SectionStat>,
    pub functions: Vec<FuncProfile>,
    pub f32_div_const_locals: Vec<F32DivConstLocal>,
    pub top_opcodes: Vec<OpcodeStat>,
}

fn section_name(id: u8) -> &'static str {
    match id {
        0 => "custom",
        1 => "type",
        2 => "import",
        3 => "function",
        4 => "table",
        5 => "memory",
        6 => "global",
        7 => "export",
        8 => "start",
        9 => "element",
        10 => "code",
        11 => "data",
        12 => "data_count",
        _ => "unknown",
    }
}

fn advance_checked(pos: &mut usize, n: usize, len: usize, msg: &'static str) -> Result<(), String> {
    let next = pos.checked_add(n).ok_or(msg)?;
    if next > len {
        return Err(msg.into());
    }
    *pos = next;
    Ok(())
}

fn read_name(data: &[u8], pos: &mut usize) -> Result<String, String> {
    let nlen = read_uleb32(data, pos)? as usize;
    let start = *pos;
    advance_checked(pos, nlen, data.len(), "truncated UTF-8 name")?;
    let s = std::str::from_utf8(&data[start..*pos])
        .map_err(|_| "invalid UTF-8 name".to_string())?
        .to_string();
    Ok(s)
}

fn parse_type_param_counts(payload: &[u8]) -> Result<Vec<u32>, String> {
    let mut pos = 0usize;
    let count = read_uleb32(payload, &mut pos)? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if pos >= payload.len() {
            return Err("truncated type entry".into());
        }
        let form = payload[pos];
        pos += 1;
        if form != 0x60 {
            return Err("unsupported type form (expected functype 0x60)".into());
        }
        let nparams = read_uleb32(payload, &mut pos)?;
        advance_checked(&mut pos, nparams as usize, payload.len(), "truncated type params")?;
        let nresults = read_uleb32(payload, &mut pos)?;
        advance_checked(&mut pos, nresults as usize, payload.len(), "truncated type results")?;
        out.push(nparams);
    }
    Ok(out)
}

fn parse_func_type_indices(payload: &[u8]) -> Result<Vec<u32>, String> {
    let mut pos = 0usize;
    let count = read_uleb32(payload, &mut pos)? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(read_uleb32(payload, &mut pos)?);
    }
    Ok(out)
}

fn parse_import_func_count(payload: &[u8]) -> Result<u32, String> {
    let mut pos = 0usize;
    let count = read_uleb32(payload, &mut pos)?;
    let mut func_imports = 0u32;
    for _ in 0..count {
        let mlen = read_uleb32(payload, &mut pos)? as usize;
        advance_checked(&mut pos, mlen, payload.len(), "truncated import module name")?;
        let flen = read_uleb32(payload, &mut pos)? as usize;
        advance_checked(&mut pos, flen, payload.len(), "truncated import field name")?;
        if pos >= payload.len() {
            return Err("truncated import desc".into());
        }
        let kind = payload[pos];
        pos += 1;
        match kind {
            0 => {
                let _ = read_uleb32(payload, &mut pos)?;
                func_imports += 1;
            }
            1 => {
                advance_checked(&mut pos, 1, payload.len(), "truncated import table reftype")?;
                let flags = read_uleb32(payload, &mut pos)?;
                let _ = read_uleb32(payload, &mut pos)?;
                if (flags & 1) != 0 {
                    let _ = read_uleb32(payload, &mut pos)?;
                }
            }
            2 => {
                let flags = read_uleb32(payload, &mut pos)?;
                let _ = read_uleb32(payload, &mut pos)?;
                if (flags & 1) != 0 {
                    let _ = read_uleb32(payload, &mut pos)?;
                }
            }
            3 => {
                advance_checked(&mut pos, 2, payload.len(), "truncated import global desc")?;
            }
            4 => {
                // Exception handling tag import: attribute byte + type index
                advance_checked(&mut pos, 1, payload.len(), "truncated import tag attr")?;
                let _ = read_uleb32(payload, &mut pos)?;
            }
            _ => return Err("unknown import kind".into()),
        }
    }
    Ok(func_imports)
}

fn parse_func_exports(payload: &[u8], out: &mut HashMap<u32, String>) -> Result<(), String> {
    let mut pos = 0usize;
    let count = read_uleb32(payload, &mut pos)?;
    for _ in 0..count {
        let name = read_name(payload, &mut pos)?;
        if pos >= payload.len() {
            return Err("truncated export desc".into());
        }
        let kind = payload[pos];
        pos += 1;
        let idx = read_uleb32(payload, &mut pos)?;
        if kind == 0 {
            out.entry(idx).or_insert(name);
        }
    }
    Ok(())
}

fn resolve_func_name(exports: &HashMap<u32, String>, fidx: u32, buf: &mut String) -> String {
    if let Some(s) = exports.get(&fidx) {
        return s.clone();
    }
    buf.clear();
    let _ = write!(buf, "func_{fidx}");
    buf.clone()
}

/// True iff `v` is a finite non-zero exact power of two whose reciprocal `1.0 / v`
/// is also an exact **normal** IEEE-754 `f32` power of two (`exp` in `1..=253`,
/// so `exp_recip = 254 - exp` stays in `1..=253`).
fn is_exact_f32_pow2(v: f32) -> bool {
    if !v.is_finite() || v == 0.0 {
        return false;
    }
    let bits = v.to_bits();
    let mantissa = bits & 0x007f_ffff;
    let exp = (bits >> 23) & 0xff;
    mantissa == 0 && exp >= 1 && exp <= 253
}

fn is_basic_block_barrier(insn: &Insn) -> bool {
    matches!(
        insn,
        Insn::Block(_, _)
            | Insn::Simple(0x00) // unreachable
            | Insn::Simple(0x05) // else
            | Insn::Simple(0x0b) // end
            | Insn::Simple(0x0f) // return
            | Insn::U32(0x0c, _) // br
            | Insn::U32(0x0d, _) // br_if
            | Insn::BrTable(_, _)
    )
}

fn insn_label(insn: &Insn) -> &'static str {
    match insn {
        Insn::Simple(0x00) => "unreachable",
        Insn::Simple(0x01) => "nop",
        Insn::Simple(0x05) => "else",
        Insn::Simple(0x0b) => "end",
        Insn::Simple(0x0f) => "return",
        Insn::Simple(0x1a) => "drop",
        Insn::Simple(0x1b) => "select",
        Insn::Simple(0x45) => "i32.eqz",
        Insn::Simple(0x46) => "i32.eq",
        Insn::Simple(0x47) => "i32.ne",
        Insn::Simple(0x48) => "i32.lt_s",
        Insn::Simple(0x49) => "i32.lt_u",
        Insn::Simple(0x4a) => "i32.gt_s",
        Insn::Simple(0x4b) => "i32.gt_u",
        Insn::Simple(0x4c) => "i32.le_s",
        Insn::Simple(0x4d) => "i32.le_u",
        Insn::Simple(0x4e) => "i32.ge_s",
        Insn::Simple(0x4f) => "i32.ge_u",
        Insn::Simple(0x5b) => "f32.eq",
        Insn::Simple(0x5c) => "f32.ne",
        Insn::Simple(0x5d) => "f32.lt",
        Insn::Simple(0x5e) => "f32.gt",
        Insn::Simple(0x5f) => "f32.le",
        Insn::Simple(0x60) => "f32.ge",
        Insn::Simple(0x61) => "f64.eq",
        Insn::Simple(0x62) => "f64.ne",
        Insn::Simple(0x63) => "f64.lt",
        Insn::Simple(0x64) => "f64.gt",
        Insn::Simple(0x65) => "f64.le",
        Insn::Simple(0x66) => "f64.ge",
        Insn::Simple(0x6a) => "i32.add",
        Insn::Simple(0x6b) => "i32.sub",
        Insn::Simple(0x6c) => "i32.mul",
        Insn::Simple(0x71) => "i32.and",
        Insn::Simple(0x72) => "i32.or",
        Insn::Simple(0x73) => "i32.xor",
        Insn::Simple(0x74) => "i32.shl",
        Insn::Simple(0x75) => "i32.shr_s",
        Insn::Simple(0x76) => "i32.shr_u",
        Insn::Simple(0x8b) => "f32.abs",
        Insn::Simple(0x8c) => "f32.neg",
        Insn::Simple(0x91) => "f32.sqrt",
        Insn::Simple(0x92) => "f32.add",
        Insn::Simple(0x93) => "f32.sub",
        Insn::Simple(0x94) => "f32.mul",
        Insn::Simple(0x95) => "f32.div",
        Insn::Simple(0x96) => "f32.min",
        Insn::Simple(0x97) => "f32.max",
        Insn::Simple(0x99) => "f64.abs",
        Insn::Simple(0x9a) => "f64.neg",
        Insn::Simple(0x9f) => "f64.sqrt",
        Insn::Simple(0xa0) => "f64.add",
        Insn::Simple(0xa1) => "f64.sub",
        Insn::Simple(0xa2) => "f64.mul",
        Insn::Simple(0xa3) => "f64.div",
        Insn::Simple(0xa8) => "i32.trunc_f32_s",
        Insn::Simple(0xa9) => "i32.trunc_f32_u",
        Insn::Simple(0xb2) => "f32.convert_i32_s",
        Insn::Simple(0xb3) => "f32.convert_i32_u",
        Insn::Simple(0xb6) => "f32.demote_f64",
        Insn::Simple(0xbb) => "f64.promote_f32",
        Insn::Simple(_) => "other_simple",
        Insn::Block(0x02, _) => "block",
        Insn::Block(0x03, _) => "loop",
        Insn::Block(0x04, _) => "if",
        Insn::Block(_, _) => "other_block",
        Insn::U32(0x0c, _) => "br",
        Insn::U32(0x0d, _) => "br_if",
        Insn::U32(0x10, _) => "call",
        Insn::U32(0x20, _) => "local.get",
        Insn::U32(0x21, _) => "local.set",
        Insn::U32(0x22, _) => "local.tee",
        Insn::U32(0x23, _) => "global.get",
        Insn::U32(0x24, _) => "global.set",
        Insn::U32(_, _) => "other_u32",
        Insn::BrTable(_, _) => "br_table",
        Insn::CallIndirect(_, _) => "call_indirect",
        Insn::Mem(0x28, _, _) => "i32.load",
        Insn::Mem(0x2a, _, _) => "f32.load",
        Insn::Mem(0x36, _, _) => "i32.store",
        Insn::Mem(0x38, _, _) => "f32.store",
        Insn::Mem(_, _, _) => "other_mem",
        Insn::MemIdx(0x3f, _) => "memory.size",
        Insn::MemIdx(0x40, _) => "memory.grow",
        Insn::MemIdx(_, _) => "other_memidx",
        Insn::I32Const(_) => "i32.const",
        Insn::I64Const(_) => "i64.const",
        Insn::F32Const(_) => "f32.const",
        Insn::F64Const(_) => "f64.const",
        Insn::AtomicMem(_, _, _) => "atomic_mem",
        Insn::SimdMem(_, _, _) => "simd_mem",
        Insn::V128Const(_) => "v128.const",
        Insn::SimdShuffle(_) => "i8x16.shuffle",
        Insn::SimdLane(_, _) => "simd_lane",
        Insn::SimdOp(_) => "simd_op",
        Insn::Raw(_) => "raw_prefix",
    }
}

fn is_fp_simple(op: u8) -> bool {
    (0x5b..=0x66).contains(&op) || (0x8b..=0xa6).contains(&op)
}

fn write_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Computes a deterministic, zero-token structural profile of a WebAssembly binary.
pub fn profile_wasm_bytes(input: &[u8]) -> Result<WasmProfileReport, String> {
    if input.len() < 8 || &input[0..8] != b"\x00asm\x01\x00\x00\x00" {
        return Err("invalid WebAssembly magic/version header".into());
    }

    let mut sections: Vec<SectionStat> = Vec::new();
    let mut exports: HashMap<u32, String> = HashMap::new();
    let mut type_param_counts: Vec<u32> = Vec::new();
    let mut func_type_indices: Vec<u32> = Vec::new();
    let mut import_func_count = 0u32;
    let mut code_payload: Option<&[u8]> = None;

    let mut pos = 8usize;
    while pos < input.len() {
        let sid = input[pos];
        pos += 1;
        let slen = read_uleb32(input, &mut pos)? as usize;
        let start = pos;
        advance_checked(&mut pos, slen, input.len(), "truncated section payload")?;
        let sdata = &input[start..pos];
        sections.push(SectionStat {
            id: sid,
            name: section_name(sid),
            bytes: slen,
        });
        match sid {
            1 => type_param_counts = parse_type_param_counts(sdata)?,
            2 => import_func_count = parse_import_func_count(sdata)?,
            3 => func_type_indices = parse_func_type_indices(sdata)?,
            7 => parse_func_exports(sdata, &mut exports)?,
            10 => code_payload = Some(sdata),
            _ => {}
        }
    }

    let mut report = WasmProfileReport {
        total_bytes: input.len(),
        code_bytes: 0,
        import_func_count,
        function_count: 0,
        total_insns: 0,
        total_locals: 0,
        local_ops: 0,
        global_ops: 0,
        mem_ops: 0,
        fp_ops: 0,
        f32_div_ops: 0,
        simd_ops: 0,
        loop_blocks: 0,
        branches: 0,
        repeated_addr_patterns: 0,
        live_redundant_addr_calcs: 0,
        set_end_get_same: 0,
        f32_div_const_local_sites: 0,
        sections,
        functions: Vec::new(),
        f32_div_const_locals: Vec::new(),
        top_opcodes: Vec::new(),
    };

    let Some(cp) = code_payload else {
        return Ok(report);
    };
    report.code_bytes = cp.len();

    let mut op_counts: HashMap<&'static str, (usize, usize)> = HashMap::new();
    let mut enc_buf: Vec<u8> = Vec::with_capacity(32);
    let mut addr_counts: HashMap<(u32, u32, i32), usize> = HashMap::new();
    let mut live_addrs: HashSet<(u32, u32, i32)> = HashSet::new();
    let mut local_writes: HashMap<u32, usize> = HashMap::new();
    let mut local_read_before_write: HashSet<u32> = HashSet::new();
    let mut f32_const_init: HashMap<u32, f32> = HashMap::new();
    let mut div_local_uses: HashMap<u32, usize> = HashMap::new();
    let mut fallback_name = String::with_capacity(24);

    let mut cpos = 0usize;
    let body_count = read_uleb32(cp, &mut cpos)? as usize;
    report.function_count = body_count;
    report.functions.reserve(body_count);

    for bi in 0..body_count {
        let blen = read_uleb32(cp, &mut cpos)? as usize;
        let bstart = cpos;
        advance_checked(&mut cpos, blen, cp.len(), "truncated code body")?;
        let body = &cp[bstart..cpos];

        let mut bpos = 0usize;
        let local_groups = read_uleb32(body, &mut bpos)?;
        let mut n_locals = 0u32;
        for _ in 0..local_groups {
            let cnt = read_uleb32(body, &mut bpos)?;
            if bpos >= body.len() {
                return Err("truncated local decl".into());
            }
            bpos += 1;
            n_locals = n_locals.checked_add(cnt).ok_or("local count overflow")?;
        }
        let code_len = body.len().saturating_sub(bpos);
        let insns = decode_insns(&body[bpos..])?;

        let param_count = func_type_indices
            .get(bi)
            .and_then(|&ti| type_param_counts.get(ti as usize))
            .copied()
            .unwrap_or(0);

        let fidx = import_func_count + bi as u32;
        let fname = resolve_func_name(&exports, fidx, &mut fallback_name);

        let mut fp = FuncProfile {
            index: fidx,
            name: fname,
            code_bytes: code_len,
            insns: insns.len(),
            params: param_count,
            locals: n_locals,
            local_ops: 0,
            global_ops: 0,
            mem_ops: 0,
            fp_ops: 0,
            f32_div_ops: 0,
            simd_ops: 0,
            loops: 0,
            branches: 0,
            repeated_addr_patterns: 0,
            live_redundant_addr_calcs: 0,
            set_end_get_same: 0,
            f32_div_const_local_sites: 0,
        };

        addr_counts.clear();
        live_addrs.clear();
        local_writes.clear();
        local_read_before_write.clear();
        f32_const_init.clear();
        div_local_uses.clear();
        let mut depth = 0usize;

        for i in 0..insns.len() {
            let insn = &insns[i];
            enc_buf.clear();
            insn.encode(&mut enc_buf);
            let label = insn_label(insn);
            let entry = op_counts.entry(label).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += enc_buf.len();

            if is_basic_block_barrier(insn) {
                live_addrs.clear();
            }

            match *insn {
                Insn::Block(0x03, _) => {
                    fp.loops += 1;
                    depth += 1;
                }
                Insn::Block(_, _) => depth += 1,
                Insn::Simple(0x0b) => depth = depth.saturating_sub(1),
                Insn::U32(0x20, lidx) => {
                    fp.local_ops += 1;
                    if !local_writes.contains_key(&lidx) {
                        local_read_before_write.insert(lidx);
                    }
                }
                Insn::U32(0x21, lidx) | Insn::U32(0x22, lidx) => {
                    fp.local_ops += 1;
                    *local_writes.entry(lidx).or_insert(0) += 1;
                    // Invalidate any live address expression that depends on `lidx`.
                    live_addrs.retain(|&(b, ix, _)| b != lidx && ix != lidx);
                    // Only treat as sound const init if non-param, at top-level (depth 0),
                    // and never read before this write.
                    if lidx >= param_count
                        && depth == 0
                        && !local_read_before_write.contains(&lidx)
                        && i > 0
                    {
                        if let Insn::F32Const(bytes) = insns[i - 1] {
                            f32_const_init.insert(lidx, f32::from_le_bytes(bytes));
                        }
                    }
                }
                Insn::U32(0x23, _) | Insn::U32(0x24, _) => fp.global_ops += 1,
                Insn::Mem(_, _, _) | Insn::AtomicMem(_, _, _) => fp.mem_ops += 1,
                Insn::SimdMem(_, _, _) => {
                    fp.mem_ops += 1;
                    fp.simd_ops += 1;
                }
                Insn::V128Const(_)
                | Insn::SimdShuffle(_)
                | Insn::SimdLane(_, _)
                | Insn::SimdOp(_) => fp.simd_ops += 1,
                Insn::U32(0x0c, _) | Insn::U32(0x0d, _) | Insn::BrTable(_, _) => fp.branches += 1,
                Insn::Simple(0x95) => {
                    fp.fp_ops += 1;
                    fp.f32_div_ops += 1;
                    if i > 0 {
                        if let Insn::U32(0x20, lidx) = insns[i - 1] {
                            *div_local_uses.entry(lidx).or_insert(0) += 1;
                        }
                    }
                }
                Insn::Simple(op) if is_fp_simple(op) => fp.fp_ops += 1,
                _ => {}
            }

            // Pattern: [local.get base, local.get idx, i32.const k, i32.shl, i32.add]
            if i + 4 < insns.len() {
                if let (
                    Insn::U32(0x20, base),
                    Insn::U32(0x20, idx),
                    Insn::I32Const(sh),
                    Insn::Simple(0x74),
                    Insn::Simple(0x6a),
                ) = (
                    &insns[i],
                    &insns[i + 1],
                    &insns[i + 2],
                    &insns[i + 3],
                    &insns[i + 4],
                ) {
                    let key = (*base, *idx, *sh);
                    *addr_counts.entry(key).or_insert(0) += 1;
                    if !live_addrs.insert(key) {
                        fp.live_redundant_addr_calcs += 1;
                    }
                }
            }

            // Pattern: local.set X -> end -> local.get X
            if i + 2 < insns.len() {
                if let (Insn::U32(0x21, w), Insn::Simple(0x0b), Insn::U32(0x20, r)) =
                    (&insns[i], &insns[i + 1], &insns[i + 2])
                {
                    if w == r {
                        fp.set_end_get_same += 1;
                    }
                }
            }
        }

        for &cnt in addr_counts.values() {
            if cnt > 1 {
                fp.repeated_addr_patterns += cnt - 1;
            }
        }

        for (&lidx, &uses) in &div_local_uses {
            if lidx >= param_count
                && local_writes.get(&lidx).copied().unwrap_or(0) == 1
                && !local_read_before_write.contains(&lidx)
            {
                if let Some(&val) = f32_const_init.get(&lidx) {
                    fp.f32_div_const_local_sites += uses;
                    report.f32_div_const_locals.push(F32DivConstLocal {
                        func_index: fidx,
                        func_name: resolve_func_name(&exports, fidx, &mut fallback_name),
                        local_index: lidx,
                        value: val,
                        use_count: uses,
                        is_pow2: is_exact_f32_pow2(val),
                    });
                }
            }
        }

        report.total_insns += fp.insns;
        report.total_locals += fp.locals;
        report.local_ops += fp.local_ops;
        report.global_ops += fp.global_ops;
        report.mem_ops += fp.mem_ops;
        report.fp_ops += fp.fp_ops;
        report.f32_div_ops += fp.f32_div_ops;
        report.simd_ops += fp.simd_ops;
        report.loop_blocks += fp.loops;
        report.branches += fp.branches;
        report.repeated_addr_patterns += fp.repeated_addr_patterns;
        report.live_redundant_addr_calcs += fp.live_redundant_addr_calcs;
        report.set_end_get_same += fp.set_end_get_same;
        report.f32_div_const_local_sites += fp.f32_div_const_local_sites;
        report.functions.push(fp);
    }

    report
        .functions
        .sort_by(|a, b| b.code_bytes.cmp(&a.code_bytes).then_with(|| a.index.cmp(&b.index)));
    report.f32_div_const_locals.sort_by(|a, b| {
        b.use_count
            .cmp(&a.use_count)
            .then_with(|| a.func_index.cmp(&b.func_index))
            .then_with(|| a.local_index.cmp(&b.local_index))
    });

    let mut ops_vec: Vec<OpcodeStat> = op_counts
        .into_iter()
        .map(|(op, (count, bytes))| OpcodeStat {
            opcode: op.to_string(),
            count,
            bytes,
        })
        .collect();
    ops_vec.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.opcode.cmp(&b.opcode)));
    ops_vec.truncate(12);
    report.top_opcodes = ops_vec;

    Ok(report)
}

impl WasmProfileReport {
    pub fn format_text(&self, label: &str) -> String {
        let mut out = String::with_capacity(1024);
        let local_pct = if self.total_insns > 0 {
            self.local_ops as f64 * 100.0 / self.total_insns as f64
        } else {
            0.0
        };
        let _ = writeln!(
            out,
            "wasm_profile({label}): bytes={} code={} funcs={} (imports={}) insns={} locals={}",
            self.total_bytes,
            self.code_bytes,
            self.function_count,
            self.import_func_count,
            self.total_insns,
            self.total_locals
        );
        let _ = writeln!(
            out,
            "  totals: local_ops={} ({:.1}%) global_ops={} mem_ops={} fp_ops={} f32_div={} simd={} loops={} br={}",
            self.local_ops,
            local_pct,
            self.global_ops,
            self.mem_ops,
            self.fp_ops,
            self.f32_div_ops,
            self.simd_ops,
            self.loop_blocks,
            self.branches
        );
        let _ = writeln!(
            out,
            "  candidates: addr_repeat={} addr_live_cse={} set_end_get_same={} f32_div_const_local_sites={}",
            self.repeated_addr_patterns,
            self.live_redundant_addr_calcs,
            self.set_end_get_same,
            self.f32_div_const_local_sites
        );
        out.push_str("  top_functions:\n");
        for f in self.functions.iter().take(8) {
            let _ = writeln!(
                out,
                "    [{:2}] {:28} {:5}B {:4}ops {:2}p/{:2}l | local={} mem={} fp={} fdiv={} addr={}/{} set_end_get={}",
                f.index,
                f.name,
                f.code_bytes,
                f.insns,
                f.params,
                f.locals,
                f.local_ops,
                f.mem_ops,
                f.fp_ops,
                f.f32_div_ops,
                f.live_redundant_addr_calcs,
                f.repeated_addr_patterns,
                f.set_end_get_same
            );
        }
        if !self.f32_div_const_locals.is_empty() {
            out.push_str("  f32_div_const_locals:\n");
            for c in &self.f32_div_const_locals {
                let _ = writeln!(
                    out,
                    "    {}[{}] local={} val={} uses={} exact_pow2={}",
                    c.func_name, c.func_index, c.local_index, c.value, c.use_count, c.is_pow2
                );
            }
        }
        out.push_str("  top_opcodes:");
        for op in self.top_opcodes.iter().take(10) {
            let _ = write!(out, " {}:{}({}B)", op.opcode, op.count, op.bytes);
        }
        out.push('\n');
        out
    }

    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(2048);
        let _ = write!(
            out,
            "{{\"total_bytes\":{},\"code_bytes\":{},\"import_func_count\":{},\"function_count\":{},\"total_insns\":{},\"total_locals\":{},\"local_ops\":{},\"global_ops\":{},\"mem_ops\":{},\"fp_ops\":{},\"f32_div_ops\":{},\"simd_ops\":{},\"loop_blocks\":{},\"branches\":{},\"repeated_addr_patterns\":{},\"live_redundant_addr_calcs\":{},\"set_end_get_same\":{},\"f32_div_const_local_sites\":{},\"sections\":[",
            self.total_bytes,
            self.code_bytes,
            self.import_func_count,
            self.function_count,
            self.total_insns,
            self.total_locals,
            self.local_ops,
            self.global_ops,
            self.mem_ops,
            self.fp_ops,
            self.f32_div_ops,
            self.simd_ops,
            self.loop_blocks,
            self.branches,
            self.repeated_addr_patterns,
            self.live_redundant_addr_calcs,
            self.set_end_get_same,
            self.f32_div_const_local_sites
        );
        for (i, s) in self.sections.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"name\":\"{}\",\"bytes\":{}}}",
                s.id, s.name, s.bytes
            );
        }
        out.push_str("],\"functions\":[");
        for (i, f) in self.functions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"index\":");
            let _ = write!(out, "{}", f.index);
            out.push_str(",\"name\":");
            write_json_str(&mut out, &f.name);
            let _ = write!(
                out,
                ",\"code_bytes\":{},\"insns\":{},\"params\":{},\"locals\":{},\"local_ops\":{},\"global_ops\":{},\"mem_ops\":{},\"fp_ops\":{},\"f32_div_ops\":{},\"simd_ops\":{},\"loops\":{},\"branches\":{},\"repeated_addr_patterns\":{},\"live_redundant_addr_calcs\":{},\"set_end_get_same\":{},\"f32_div_const_local_sites\":{}}}",
                f.code_bytes,
                f.insns,
                f.params,
                f.locals,
                f.local_ops,
                f.global_ops,
                f.mem_ops,
                f.fp_ops,
                f.f32_div_ops,
                f.simd_ops,
                f.loops,
                f.branches,
                f.repeated_addr_patterns,
                f.live_redundant_addr_calcs,
                f.set_end_get_same,
                f.f32_div_const_local_sites
            );
        }
        out.push_str("],\"f32_div_const_locals\":[");
        for (i, c) in self.f32_div_const_locals.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"func_index\":");
            let _ = write!(out, "{}", c.func_index);
            out.push_str(",\"func_name\":");
            write_json_str(&mut out, &c.func_name);
            let _ = write!(
                out,
                ",\"local_index\":{},\"value\":{},\"use_count\":{},\"is_pow2\":{}}}",
                c.local_index, c.value, c.use_count, c.is_pow2
            );
        }
        out.push_str("],\"top_opcodes\":[");
        for (i, op) in self.top_opcodes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"opcode\":");
            write_json_str(&mut out, &op.opcode);
            let _ = write!(out, ",\"count\":{},\"bytes\":{}}}", op.count, op.bytes);
        }
        out.push_str("]}");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_sec(out: &mut Vec<u8>, id: u8, payload: &[u8]) {
        out.push(id);
        out.push(payload.len() as u8);
        out.extend_from_slice(payload);
    }

    #[test]
    fn profile_detects_live_vs_repeated_addr_and_sound_f32_div_const_local() {
        let mut wasm = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00];
        push_sec(&mut wasm, 1, &[1, 0x60, 0, 0]);
        push_sec(&mut wasm, 3, &[1, 0]);
        push_sec(&mut wasm, 7, &[1, 3, b'h', b'o', b't', 0, 0]);
        // 2 i32 locals (0,1), 1 f32 local (2)
        let mut body = vec![2, 2, 0x7f, 1, 0x7d];
        // depth 0: f32.const 32767.5 -> local.set 2
        body.push(0x43);
        body.extend_from_slice(&(32767.5f32).to_le_bytes());
        body.extend_from_slice(&[0x21, 2]);
        // Same basic block, no mutation -> live CSE = 1, repeated = 1
        body.extend_from_slice(&[0x20, 0, 0x20, 1, 0x41, 2, 0x74, 0x6a, 0x1a]);
        body.extend_from_slice(&[0x20, 0, 0x20, 1, 0x41, 2, 0x74, 0x6a, 0x1a]);
        // Mutate idx (local 1), then repeat -> repeated = 2, live CSE still 1
        body.extend_from_slice(&[0x41, 1, 0x21, 1]);
        body.extend_from_slice(&[0x20, 0, 0x20, 1, 0x41, 2, 0x74, 0x6a, 0x1a]);
        // local.set 0 -> end -> local.get 0 (inside block)
        body.extend_from_slice(&[0x02, 0x40, 0x41, 0, 0x21, 0, 0x0b, 0x20, 0, 0x1a]);
        // 2x f32.div by const local 2
        for _ in 0..2 {
            body.push(0x43);
            body.extend_from_slice(&(1.0f32).to_le_bytes());
            body.extend_from_slice(&[0x20, 2, 0x95, 0x1a]);
        }
        body.push(0x0b);
        let mut code = vec![1, body.len() as u8];
        code.extend_from_slice(&body);
        push_sec(&mut wasm, 10, &code);

        let rep = profile_wasm_bytes(&wasm).expect("profile should succeed");
        assert_eq!(rep.function_count, 1);
        assert_eq!(rep.functions[0].name, "hot");
        assert_eq!(rep.repeated_addr_patterns, 2);
        assert_eq!(rep.live_redundant_addr_calcs, 1);
        assert_eq!(rep.set_end_get_same, 1);
        assert_eq!(rep.f32_div_ops, 2);
        assert_eq!(rep.f32_div_const_local_sites, 2);
        assert_eq!(rep.f32_div_const_locals[0].local_index, 2);
        assert!(!rep.f32_div_const_locals[0].is_pow2);
        assert!(rep.to_json().contains("\"live_redundant_addr_calcs\":1"));
    }

    #[test]
    fn profile_rejects_param_and_nested_write_as_f32_div_const_local() {
        let mut wasm = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00];
        // Type: (f32) -> ()
        push_sec(&mut wasm, 1, &[1, 0x60, 1, 0x7d, 0]);
        push_sec(&mut wasm, 3, &[1, 0]);
        // Body: 1 f32 local (idx 1, since param is idx 0) + 1 f32 local (idx 2, read before write)
        let mut body = vec![1, 2, 0x7d];
        // Param local 0 written once at depth 0 (MUST NOT count)
        body.push(0x43);
        body.extend_from_slice(&(2.0f32).to_le_bytes());
        body.extend_from_slice(&[0x21, 0]);
        // Local 1 written once inside block (depth 1, MUST NOT count)
        body.extend_from_slice(&[0x02, 0x40, 0x43]);
        body.extend_from_slice(&(2.0f32).to_le_bytes());
        body.extend_from_slice(&[0x21, 1, 0x0b]);
        // Local 2 read BEFORE write (MUST NOT count)
        body.extend_from_slice(&[0x20, 2, 0x1a, 0x43]);
        body.extend_from_slice(&(2.0f32).to_le_bytes());
        body.extend_from_slice(&[0x21, 2]);
        // f32.div using locals 0, 1, 2
        for lidx in [0u8, 1u8, 2u8] {
            body.push(0x43);
            body.extend_from_slice(&(1.0f32).to_le_bytes());
            body.extend_from_slice(&[0x20, lidx, 0x95, 0x1a]);
        }
        body.push(0x0b);
        let mut code = vec![1, body.len() as u8];
        code.extend_from_slice(&body);
        push_sec(&mut wasm, 10, &code);

        let rep = profile_wasm_bytes(&wasm).expect("profile should succeed");
        assert_eq!(rep.functions[0].params, 1);
        assert_eq!(rep.f32_div_ops, 3);
        assert_eq!(rep.f32_div_const_local_sites, 0);
        assert!(rep.f32_div_const_locals.is_empty());
    }

    #[test]
    fn profile_rejects_truncated_import_name() {
        let mut wasm = vec![0x00, b'a', b's', b'm', 0x01, 0x00, 0x00, 0x00];
        // Import section claims 1 import with module name length 50, but only 2 bytes follow
        push_sec(&mut wasm, 2, &[1, 50, b'a', b'b']);
        assert!(profile_wasm_bytes(&wasm).is_err());
    }

    #[test]
    fn exact_f32_pow2_edge_cases() {
        assert!(is_exact_f32_pow2(32768.0));
        assert!(is_exact_f32_pow2(-2.0));
        assert!(is_exact_f32_pow2(f32::from_bits((253u32) << 23))); // 2^126
        assert!(!is_exact_f32_pow2(f32::from_bits((254u32) << 23))); // 2^127 (subnormal recip)
        assert!(!is_exact_f32_pow2(32767.5));
        assert!(!is_exact_f32_pow2(0.0));
        assert!(!is_exact_f32_pow2(f32::INFINITY));
        assert!(!is_exact_f32_pow2(f32::NAN));
    }
}
