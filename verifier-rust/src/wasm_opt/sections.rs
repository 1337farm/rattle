// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Module-level section parsing, type deduplication/compaction, and function DCE.

use std::collections::{HashMap, HashSet};
use super::{OptConfig, OptReport};
use super::codec::*;
use super::ir::*;
use super::passes::*;

pub(super) fn remap_call_indirect(insns: &mut [Insn], type_map: &[u32]) {
    for insn in insns {
        if let Insn::CallIndirect(tidx, _) = insn {
            if (*tidx as usize) < type_map.len() {
                *tidx = type_map[*tidx as usize];
            }
        }
    }
}

pub(super) fn optimize_code_section(
    payload: &[u8],
    cfg: &OptConfig,
    type_map: Option<&[u32]>,
    func_param_counts: &[u32],
    _intrinsic_map: &HashMap<u32, u8>,
    report: &mut OptReport,
) -> Result<Vec<u8>, String> {
    let mut i = 0usize;
    let count = read_uleb32(payload, &mut i)? as usize;
    let mut out = Vec::with_capacity(payload.len());
    write_uleb32(count as u32, &mut out);

    for fidx in 0..count {
        let body_len = read_uleb32(payload, &mut i)? as usize;
        if i + body_len > payload.len() {
            return Err("EOF in function body".into());
        }
        let body = &payload[i..i + body_len];
        i += body_len;

        let mut p = 0usize;
        let n_runs = read_uleb32(body, &mut p)? as usize;
        let mut locals: Vec<(u32, u8)> = Vec::with_capacity(n_runs);
        for _ in 0..n_runs {
            let cnt = read_uleb32(body, &mut p)?;
            if p >= body.len() {
                return Err("EOF in local valtype".into());
            }
            let vt = body[p];
            p += 1;
            if cfg.coalesce_locals {
                if let Some(last) = locals.last_mut() {
                    if last.1 == vt {
                        last.0 += cnt;
                        report.local_runs_coalesced += 1;
                        continue;
                    }
                }
            }
            locals.push((cnt, vt));
        }

        let mut insns = decode_insns(&body[p..])?;
        if let Some(tm) = type_map {
            remap_call_indirect(&mut insns, tm);
        }
        if cfg.bytecode_opt {
            for _ in 0..10 {
                let c1 = bytecode_rewrite_pass(&mut insns, cfg.memarg_fold_nowrap, report);
                let c2 = local_value_prop_pass(&mut insns, report);
                let c3 = dead_store_elim_pass(&mut insns, report);
                let c4 = write_only_local_elim_pass(&mut insns, report);
                let c5 = simd_rewrite_pass(&mut insns, report);
                let c6 = unused_block_elim_pass(&mut insns, report);
                let c7 = tail_branch_cleanup_pass(&mut insns, report);
                let c8 = if_empty_arm_cleanup_pass(&mut insns, report);
                let c9 = pure_drop_cleanup_pass(&mut insns, report);
                let c10 = bool_norm_cleanup_pass(&mut insns, report);
                let c11 = if_clamp_to_select_pass(&mut insns, report);
                if !c1 && !c2 && !c3 && !c4 && !c5 && !c6 && !c7 && !c8 && !c9 && !c10 && !c11 {
                    break;
                }
            }
        }
        let param_count = func_param_counts.get(fidx).copied();
        if let Some(pc) = param_count {
            if cfg.compact_dead_locals {
                compact_dead_locals(pc, &mut locals, &mut insns, report);
            }
            if cfg.const_pool {
                if cfg.bytecode_opt {
                    canonicalize_neg_fp_adds(&mut insns, report);
                }
                pool_constants(pc, &mut locals, &mut insns, report);
            }
            if cfg.bytecode_opt {
                fdiv_const_local_recip_pass(pc, &mut insns, cfg.allow_f32_recip, report);
            }
            if cfg.bytecode_opt {
                shrink_singleton_v128_zeros(&mut insns, report);
            }
            if cfg.compact_dead_locals {
                hot_local_renumber(pc, &mut locals, &mut insns, report);
            }
        }

        let mut new_body = Vec::with_capacity(body_len);
        write_uleb32(locals.len() as u32, &mut new_body);
        for (cnt, vt) in locals {
            write_uleb32(cnt, &mut new_body);
            new_body.push(vt);
        }
        for insn in &insns {
            insn.encode(&mut new_body);
        }
        write_uleb32(new_body.len() as u32, &mut out);
        out.extend_from_slice(&new_body);
    }

    Ok(out)
}

pub(super) fn parse_type_param_counts(payload: &[u8]) -> Result<Vec<u32>, String> {
    let mut i = 0usize;
    let count = read_uleb32(payload, &mut i)? as usize;
    let mut params = Vec::with_capacity(count);
    for _ in 0..count {
        if i >= payload.len() || payload[i] != 0x60 {
            return Err("expected 0x60 functype".into());
        }
        i += 1;
        let np = read_uleb32(payload, &mut i)?;
        i += np as usize;
        let nr = read_uleb32(payload, &mut i)? as usize;
        i += nr;
        if i > payload.len() {
            return Err("EOF in functype".into());
        }
        params.push(np);
    }
    Ok(params)
}

pub(super) fn dedup_type_section(payload: &[u8], report: &mut OptReport) -> Result<(Vec<u8>, Vec<u32>), String> {
    let mut i = 0usize;
    let count = read_uleb32(payload, &mut i)? as usize;
    let mut unique: Vec<&[u8]> = Vec::new();
    let mut seen: HashMap<&[u8], u32> = HashMap::new();
    let mut remap: Vec<u32> = Vec::with_capacity(count);

    for _ in 0..count {
        let start = i;
        if i >= payload.len() || payload[i] != 0x60 {
            return Err("expected 0x60 functype".into());
        }
        i += 1;
        let np = read_uleb32(payload, &mut i)? as usize;
        i += np;
        let nr = read_uleb32(payload, &mut i)? as usize;
        i += nr;
        if i > payload.len() {
            return Err("EOF in functype".into());
        }
        let raw = &payload[start..i];
        if let Some(&existing) = seen.get(raw) {
            remap.push(existing);
            report.types_deduped += 1;
        } else {
            let new_idx = unique.len() as u32;
            seen.insert(raw, new_idx);
            unique.push(raw);
            remap.push(new_idx);
        }
    }

    let mut out = Vec::new();
    write_uleb32(unique.len() as u32, &mut out);
    for t in unique {
        out.extend_from_slice(t);
    }
    Ok((out, remap))
}

pub(super) fn remap_function_section(
    payload: &[u8],
    type_map: Option<&[u32]>,
    type_param_counts: &[u32],
) -> Result<(Vec<u8>, Vec<u32>), String> {
    let mut i = 0usize;
    let count = read_uleb32(payload, &mut i)? as usize;
    let mut out = Vec::new();
    let mut func_params = Vec::with_capacity(count);
    write_uleb32(count as u32, &mut out);
    for _ in 0..count {
        let tidx = read_uleb32(payload, &mut i)? as usize;
        let mapped = match type_map {
            Some(tm) => *tm.get(tidx).ok_or("function typeidx out of range")?,
            None => tidx as u32,
        };
        write_uleb32(mapped, &mut out);
        let pc = *type_param_counts
            .get(mapped as usize)
            .ok_or("mapped typeidx out of range")?;
        func_params.push(pc);
    }
    Ok((out, func_params))
}

pub(super) fn remap_import_section(payload: &[u8], type_map: &[u32]) -> Result<Vec<u8>, String> {
    let mut i = 0usize;
    let count = read_uleb32(payload, &mut i)? as usize;
    let mut out = Vec::with_capacity(payload.len());
    write_uleb32(count as u32, &mut out);
    for _ in 0..count {
        let mod_len = read_uleb32(payload, &mut i)? as usize;
        write_uleb32(mod_len as u32, &mut out);
        out.extend_from_slice(&payload[i..i + mod_len]);
        i += mod_len;

        let nm_len = read_uleb32(payload, &mut i)? as usize;
        write_uleb32(nm_len as u32, &mut out);
        out.extend_from_slice(&payload[i..i + nm_len]);
        i += nm_len;

        let kind = payload[i];
        i += 1;
        out.push(kind);
        match kind {
            0x00 => {
                let tidx = read_uleb32(payload, &mut i)? as usize;
                let mapped = *type_map.get(tidx).ok_or("import typeidx out of range")?;
                write_uleb32(mapped, &mut out);
            }
            0x01 => {
                out.push(payload[i]);
                i += 1;
                let flags = payload[i];
                out.push(flags);
                i += 1;
                let min = read_uleb64(payload, &mut i)?;
                write_uleb64(min, &mut out);
                if flags & 0x01 != 0 {
                    let max = read_uleb64(payload, &mut i)?;
                    write_uleb64(max, &mut out);
                }
            }
            0x02 => {
                let flags = payload[i];
                out.push(flags);
                i += 1;
                let min = read_uleb64(payload, &mut i)?;
                write_uleb64(min, &mut out);
                if flags & 0x01 != 0 {
                    let max = read_uleb64(payload, &mut i)?;
                    write_uleb64(max, &mut out);
                }
            }
            0x03 => {
                out.extend_from_slice(&payload[i..i + 2]);
                i += 2;
            }
            _ => return Err(format!("unknown import kind {kind}")),
        }
    }
    Ok(out)
}


pub(super) fn count_imported_funcs(payload: &[u8]) -> Result<u32, String> {
    let mut i = 0usize;
    let count = read_uleb32(payload, &mut i)? as usize;
    let mut n_imp = 0u32;
    for _ in 0..count {
        let mod_len = read_uleb32(payload, &mut i)? as usize;
        i += mod_len;
        let nm_len = read_uleb32(payload, &mut i)? as usize;
        i += nm_len;
        if i >= payload.len() {
            return Err("EOF in import kind".into());
        }
        let kind = payload[i];
        i += 1;
        match kind {
            0x00 => {
                let _ = read_uleb32(payload, &mut i)?;
                n_imp += 1;
            }
            0x01 => {
                i += 1; // reftype
                let flags = payload[i];
                i += 1;
                let _ = read_uleb64(payload, &mut i)?;
                if flags & 0x01 != 0 {
                    let _ = read_uleb64(payload, &mut i)?;
                }
            }
            0x02 => {
                let flags = payload[i];
                i += 1;
                let _ = read_uleb64(payload, &mut i)?;
                if flags & 0x01 != 0 {
                    let _ = read_uleb64(payload, &mut i)?;
                }
            }
            0x03 => i += 2,
            _ => return Err(format!("unknown import kind {kind}")),
        }
    }
    Ok(n_imp)
}

/// BytecodeOpt.antt::dead_func_dce_non_increasing, dce_import_index_preserved, dce_remapped_index_in_bounds:
/// Whole-module reachability tree-shaking for defined functions.
pub(super) fn dce_unused_functions(sections: &mut [(u8, Vec<u8>)], report: &mut OptReport) -> Result<(), String> {
    // Check if globals contain ref.func (0xD2) — conservatively bail out if so
    for (sid, payload) in sections.iter() {
        if *sid == 6 && payload.contains(&0xD2) {
            return Ok(());
        }
    }

    let mut num_imported_funcs = 0u32;
    let mut func_sec_idx: Option<usize> = None;
    let mut export_sec_idx: Option<usize> = None;
    let mut start_sec_idx: Option<usize> = None;
    let mut elem_sec_idx: Option<usize> = None;
    let mut code_sec_idx: Option<usize> = None;

    for (idx, (sid, payload)) in sections.iter().enumerate() {
        match *sid {
            2 => num_imported_funcs = count_imported_funcs(payload)?,
            3 => func_sec_idx = Some(idx),
            7 => export_sec_idx = Some(idx),
            8 => start_sec_idx = Some(idx),
            9 => elem_sec_idx = Some(idx),
            10 => code_sec_idx = Some(idx),
            _ => {}
        }
    }

    let (Some(f_si), Some(c_si)) = (func_sec_idx, code_sec_idx) else {
        return Ok(());
    };

    // Parse Function section type indices
    let func_types: Vec<u32> = {
        let payload = &sections[f_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(read_uleb32(payload, &mut p)?);
        }
        out
    };
    let n_def = func_types.len();
    if n_def == 0 {
        return Ok(());
    }

    // Collect roots from Exports (7), Start (8), and active flags==0 Elements (9)
    let mut roots: Vec<u32> = Vec::new();
    if let Some(e_si) = export_sec_idx {
        let payload = &sections[e_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        for _ in 0..count {
            let nlen = read_uleb32(payload, &mut p)? as usize;
            p += nlen;
            if p >= payload.len() {
                return Err("EOF in export".into());
            }
            let kind = payload[p];
            p += 1;
            let idx = read_uleb32(payload, &mut p)?;
            if kind == 0x00 {
                roots.push(idx);
            }
        }
    }
    if let Some(s_si) = start_sec_idx {
        let mut p = 0usize;
        let idx = read_uleb32(&sections[s_si].1, &mut p)?;
        roots.push(idx);
    }
    // Parse standard active (flags == 0) Element segments; bail out conservatively on exotic elem flags
    let mut parsed_elems: Option<Vec<((usize, usize), Vec<u32>)>> = None;
    if let Some(el_si) = elem_sec_idx {
        let payload = &sections[el_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        let mut segs = Vec::with_capacity(count);
        for _ in 0..count {
            let flags = read_uleb32(payload, &mut p)?;
            if flags != 0 {
                return Ok(());
            }
            let expr_start = p;
            // Read constant offset expr up to 0x0B
            while p < payload.len() && payload[p] != 0x0B {
                let op = payload[p];
                p += 1;
                match op {
                    0x41 => { let _ = read_sleb32(payload, &mut p)?; }
                    0x42 => { let _ = read_sleb64(payload, &mut p)?; }
                    0x23 => { let _ = read_uleb32(payload, &mut p)?; }
                    _ => return Ok(()),
                }
            }
            if p >= payload.len() {
                return Err("EOF in elem offset expr".into());
            }
            p += 1; // consume 0x0B
            let expr_range = (expr_start, p);
            let n_funcs = read_uleb32(payload, &mut p)? as usize;
            let mut fidxs = Vec::with_capacity(n_funcs);
            for _ in 0..n_funcs {
                let fi = read_uleb32(payload, &mut p)?;
                roots.push(fi);
                fidxs.push(fi);
            }
            segs.push((expr_range, fidxs));
        }
        parsed_elems = Some(segs);
    }

    // Parse Code section into (locals_raw, insns)
    let mut bodies: Vec<((usize, usize), Vec<Insn>)> = Vec::with_capacity(n_def);
    {
        let payload = &sections[c_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        if count != n_def {
            return Err("Function/Code section count mismatch".into());
        }
        for _ in 0..count {
            let blen = read_uleb32(payload, &mut p)? as usize;
            let body_start = p;
            let body = &payload[p..p + blen];
            p += blen;
            let mut bp = 0usize;
            let n_runs = read_uleb32(body, &mut bp)? as usize;
            for _ in 0..n_runs {
                let _ = read_uleb32(body, &mut bp)?;
                bp += 1;
            }
            let locals_range = (body_start, body_start + bp);
            let insns = decode_insns(&body[bp..])?;
            bodies.push((locals_range, insns));
        }
    }

    // BFS reachability over defined functions
    let mut reachable: HashSet<u32> = HashSet::new();
    let mut worklist: Vec<u32> = Vec::new();
    for r in roots {
        if r >= num_imported_funcs && reachable.insert(r) {
            worklist.push(r);
        }
    }
    while let Some(fidx) = worklist.pop() {
        let def_i = (fidx - num_imported_funcs) as usize;
        if def_i >= bodies.len() {
            continue;
        }
        for insn in &bodies[def_i].1 {
            if let Insn::U32(0x10 | 0xD2, callee) = insn {
                if *callee >= num_imported_funcs && reachable.insert(*callee) {
                    worklist.push(*callee);
                }
            }
        }
    }

    if reachable.len() == n_def {
        return Ok(());
    }

    // Build old_func_idx -> new_func_idx map preserving imported indices 0..num_imported_funcs
    let mut remap: HashMap<u32, u32> = HashMap::new();
    for imp in 0..num_imported_funcs {
        remap.insert(imp, imp);
    }
    let mut new_func_types: Vec<u32> = Vec::with_capacity(reachable.len());
    let mut new_bodies: Vec<((usize, usize), Vec<Insn>)> = Vec::with_capacity(reachable.len());
    let mut next_idx = num_imported_funcs;
    for (def_i, (tidx, body)) in func_types.into_iter().zip(bodies.into_iter()).enumerate() {
        let old_idx = num_imported_funcs + def_i as u32;
        if reachable.contains(&old_idx) {
            remap.insert(old_idx, next_idx);
            next_idx += 1;
            new_func_types.push(tidx);
            new_bodies.push(body);
        }
    }
    let removed = n_def - new_func_types.len();
    report.dead_funcs_removed += removed;

    // Rewrite Function section (3)
    let mut s3 = Vec::new();
    write_uleb32(new_func_types.len() as u32, &mut s3);
    for tidx in new_func_types {
        write_uleb32(tidx, &mut s3);
    }
    sections[f_si].1 = s3;

    // Rewrite Code section (10) with remapped call / ref.func indices
    let old_c = &sections[c_si].1;
    let mut s10 = Vec::with_capacity(old_c.len());
    let mut b: Vec<u8> = Vec::new();
    write_uleb32(new_bodies.len() as u32, &mut s10);
    for ((ls, le), mut insns) in new_bodies {
        for insn in &mut insns {
            if let Insn::U32(0x10 | 0xD2, callee) = insn {
                if let Some(&mapped) = remap.get(callee) {
                    *callee = mapped;
                }
            }
        }
        b.clear();
        b.extend_from_slice(&old_c[ls..le]);
        for insn in &insns {
            insn.encode(&mut b);
        }
        write_uleb32(b.len() as u32, &mut s10);
        s10.extend_from_slice(&b);
    }
    sections[c_si].1 = s10;

    // Rewrite Export section (7)
    if let Some(e_si) = export_sec_idx {
        let payload = &sections[e_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        let mut s7 = Vec::with_capacity(payload.len());
        write_uleb32(count as u32, &mut s7);
        for _ in 0..count {
            let nlen = read_uleb32(payload, &mut p)? as usize;
            write_uleb32(nlen as u32, &mut s7);
            s7.extend_from_slice(&payload[p..p + nlen]);
            p += nlen;
            let kind = payload[p];
            p += 1;
            s7.push(kind);
            let idx = read_uleb32(payload, &mut p)?;
            let mapped = if kind == 0x00 {
                *remap.get(&idx).ok_or("exported func missing from remap")?
            } else {
                idx
            };
            write_uleb32(mapped, &mut s7);
        }
        sections[e_si].1 = s7;
    }

    // Rewrite Start section (8)
    if let Some(s_si) = start_sec_idx {
        let mut p = 0usize;
        let idx = read_uleb32(&sections[s_si].1, &mut p)?;
        let mapped = *remap.get(&idx).ok_or("start func missing from remap")?;
        let mut s8 = Vec::new();
        write_uleb32(mapped, &mut s8);
        sections[s_si].1 = s8;
    }

    // Rewrite Element section (9)
    if let (Some(el_si), Some(segs)) = (elem_sec_idx, parsed_elems) {
        let old_el = &sections[el_si].1;
        let mut s9 = Vec::with_capacity(old_el.len());
        write_uleb32(segs.len() as u32, &mut s9);
        for ((es, ee), fidxs) in segs {
            write_uleb32(0, &mut s9);
            s9.extend_from_slice(&old_el[es..ee]);
            write_uleb32(fidxs.len() as u32, &mut s9);
            for fi in fidxs {
                let mapped = *remap.get(&fi).ok_or("elem func missing from remap")?;
                write_uleb32(mapped, &mut s9);
            }
        }
        sections[el_si].1 = s9;
    }

    Ok(())
}


/// BytecodeOpt.antt::dce_type_compaction_non_increasing:
/// Strips unused functype entries from Section 1 after function DCE and compacts type indices.
pub(super) fn compact_unused_types(sections: &mut [(u8, Vec<u8>)], report: &mut OptReport) -> Result<(), String> {
    let mut type_si: Option<usize> = None;
    let mut imp_si: Option<usize> = None;
    let mut func_si: Option<usize> = None;
    let mut code_si: Option<usize> = None;
    for (idx, (sid, _)) in sections.iter().enumerate() {
        match *sid {
            1 => type_si = Some(idx),
            2 => imp_si = Some(idx),
            3 => func_si = Some(idx),
            10 => code_si = Some(idx),
            _ => {}
        }
    }
    let Some(t_si) = type_si else { return Ok(()); };

    // Parse raw functypes
    let raw_types: Vec<(usize, usize)> = {
        let payload = &sections[t_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let start = p;
            if p >= payload.len() || payload[p] != 0x60 {
                return Ok(());
            }
            p += 1;
            let np = read_uleb32(payload, &mut p)? as usize;
            p += np;
            let nr = read_uleb32(payload, &mut p)? as usize;
            p += nr;
            if p > payload.len() {
                return Err("EOF in functype".into());
            }
            out.push((start, p));
        }
        out
    };
    if raw_types.is_empty() {
        return Ok(());
    }

    let mut used: HashSet<u32> = HashSet::new();
    // Collect from Import section (2)
    if let Some(i_si) = imp_si {
        let payload = &sections[i_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        for _ in 0..count {
            let ml = read_uleb32(payload, &mut p)? as usize;
            p += ml;
            let nl = read_uleb32(payload, &mut p)? as usize;
            p += nl;
            let kind = payload[p];
            p += 1;
            match kind {
                0x00 => { used.insert(read_uleb32(payload, &mut p)?); }
                0x01 => {
                    p += 1;
                    let flags = payload[p]; p += 1;
                    let _ = read_uleb64(payload, &mut p)?;
                    if flags & 0x01 != 0 { let _ = read_uleb64(payload, &mut p)?; }
                }
                0x02 => {
                    let flags = payload[p]; p += 1;
                    let _ = read_uleb64(payload, &mut p)?;
                    if flags & 0x01 != 0 { let _ = read_uleb64(payload, &mut p)?; }
                }
                0x03 => p += 2,
                _ => return Ok(()),
            }
        }
    }
    // Collect from Function section (3)
    if let Some(f_si) = func_si {
        let payload = &sections[f_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        for _ in 0..count {
            used.insert(read_uleb32(payload, &mut p)?);
        }
    }
    // Collect from Code section (10) call_indirect; conservatively bail on multi-value indexed blocktypes
    if let Some(c_si) = code_si {
        let payload = &sections[c_si].1;
        let mut p = 0usize;
        let count = read_uleb32(payload, &mut p)? as usize;
        for _ in 0..count {
            let blen = read_uleb32(payload, &mut p)? as usize;
            let body = &payload[p..p + blen];
            p += blen;
            let mut bp = 0usize;
            let n_runs = read_uleb32(body, &mut bp)? as usize;
            for _ in 0..n_runs {
                let _ = read_uleb32(body, &mut bp)?;
                bp += 1;
            }
            let insns = decode_insns(&body[bp..])?;
            for insn in &insns {
                match insn {
                    Insn::CallIndirect(tidx, _) => { used.insert(*tidx); }
                    Insn::Block(_, bt) if bt.len() > 1 || (bt.len() == 1 && (bt[0] & 0x40) == 0) => {
                        return Ok(());
                    }
                    _ => {}
                }
            }
        }
    }

    if used.len() >= raw_types.len() {
        return Ok(());
    }

    let mut remap: Vec<u32> = vec![0; raw_types.len()];
    let mut kept: Vec<(usize, usize)> = Vec::with_capacity(used.len());
    for (old_i, raw) in raw_types.into_iter().enumerate() {
        if used.contains(&(old_i as u32)) {
            remap[old_i] = kept.len() as u32;
            kept.push(raw);
        }
    }
    let removed = remap.len() - kept.len();
    if removed == 0 {
        return Ok(());
    }
    report.dead_types_removed += removed;

    // Rewrite Section 1
    let old_t = &sections[t_si].1;
    let mut s1 = Vec::with_capacity(old_t.len());
    write_uleb32(kept.len() as u32, &mut s1);
    for (ts, te) in kept {
        s1.extend_from_slice(&old_t[ts..te]);
    }
    sections[t_si].1 = s1;

    apply_type_remap(sections, &remap)
}

/// Applies a type-index remap across Section 2 (Import), Section 3 (Function),
/// and Section 10 (Code `call_indirect`) so all sections remain mutually consistent.
pub(super) fn apply_type_remap(sections: &mut [(u8, Vec<u8>)], remap: &[u32]) -> Result<(), String> {
    let mut scratch = Vec::new();
    let mut nb = Vec::new();
    for (sid, payload) in sections.iter_mut() {
        match *sid {
            2 => {
                *payload = remap_import_section(payload, remap)?;
            }
            3 => {
                let mut p = 0usize;
                let count = read_uleb32(payload, &mut p)? as usize;
                scratch.clear();
                write_uleb32(count as u32, &mut scratch);
                for _ in 0..count {
                    let tidx = read_uleb32(payload, &mut p)? as usize;
                    write_uleb32(remap[tidx], &mut scratch);
                }
                payload.clear();
                payload.extend_from_slice(&scratch);
            }
            10 => {
                let mut p = 0usize;
                let count = read_uleb32(payload, &mut p)? as usize;
                scratch.clear();
                write_uleb32(count as u32, &mut scratch);
                for _ in 0..count {
                    let blen = read_uleb32(payload, &mut p)? as usize;
                    let body = &payload[p..p + blen];
                    p += blen;
                    let mut bp = 0usize;
                    let n_runs = read_uleb32(body, &mut bp)? as usize;
                    for _ in 0..n_runs {
                        let _ = read_uleb32(body, &mut bp)?;
                        bp += 1;
                    }
                    let locals_raw = &body[..bp];
                    let mut insns = decode_insns(&body[bp..])?;
                    remap_call_indirect(&mut insns, remap);
                    nb.clear();
                    nb.extend_from_slice(locals_raw);
                    for insn in &insns {
                        insn.encode(&mut nb);
                    }
                    write_uleb32(nb.len() as u32, &mut scratch);
                    scratch.extend_from_slice(&nb);
                }
                payload.clear();
                payload.extend_from_slice(&scratch);
            }
            _ => {}
        }
    }
    Ok(())
}


/// Maps generic `__rattle_f32_*` / `__rattle_f64_*` (or `rattle_*`) math intrinsic names
/// to single-byte IEEE-754 WebAssembly hardware opcodes.
pub(super) fn intrinsic_name_to_opcode(name: &str) -> Option<u8> {
    let bare = name
        .strip_prefix("__rattle_")
        .or_else(|| name.strip_prefix("rattle_"))?;
    match bare {
        "f32_abs" => Some(0x8B),
        "f32_ceil" => Some(0x8D),
        "f32_floor" => Some(0x8E),
        "f32_trunc" => Some(0x8F),
        "f32_nearest" => Some(0x90),
        "f32_sqrt" => Some(0x91),
        "f32_min" => Some(0x96),
        "f32_max" => Some(0x97),
        "f32_copysign" => Some(0x98),
        "f64_abs" => Some(0x99),
        "f64_ceil" => Some(0x9B),
        "f64_floor" => Some(0x9C),
        "f64_trunc" => Some(0x9D),
        "f64_nearest" => Some(0x9E),
        "f64_sqrt" => Some(0x9F),
        "f64_min" => Some(0xA4),
        "f64_max" => Some(0xA5),
        "f64_copysign" => Some(0xA6),
        _ => None,
    }
}

pub(super) fn collect_intrinsics_from_name_section(payload: &[u8], out: &mut HashMap<u32, u8>) {
    let mut i = 0usize;
    let Ok(name_len) = read_uleb32(payload, &mut i) else { return; };
    let name_len = name_len as usize;
    if i + name_len > payload.len() || &payload[i..i + name_len] != b"name" {
        return;
    }
    i += name_len;
    while i < payload.len() {
        let sub_id = payload[i];
        i += 1;
        let Ok(sub_len) = read_uleb32(payload, &mut i) else { return; };
        let sub_end = i + sub_len as usize;
        if sub_end > payload.len() {
            return;
        }
        if sub_id == 1 {
            // Subsection 1: function names map
            let mut p = i;
            if let Ok(cnt) = read_uleb32(payload, &mut p) {
                for _ in 0..cnt {
                    let Ok(fidx) = read_uleb32(payload, &mut p) else { break; };
                    let Ok(nlen) = read_uleb32(payload, &mut p) else { break; };
                    let nend = p + nlen as usize;
                    if nend > sub_end {
                        break;
                    }
                    if let Ok(nm) = std::str::from_utf8(&payload[p..nend]) {
                        if let Some(op) = intrinsic_name_to_opcode(nm) {
                            out.insert(fidx, op);
                        }
                    }
                    p = nend;
                }
            }
        }
        i = sub_end;
    }
}

pub(super) fn collect_intrinsics_from_export_section(payload: &[u8], out: &mut HashMap<u32, u8>) {
    let mut i = 0usize;
    let Ok(cnt) = read_uleb32(payload, &mut i) else { return; };
    for _ in 0..cnt {
        let Ok(nlen) = read_uleb32(payload, &mut i) else { return; };
        let nend = i + nlen as usize;
        if nend >= payload.len() {
            return;
        }
        let nm = std::str::from_utf8(&payload[i..nend]).ok();
        i = nend;
        let kind = payload[i];
        i += 1;
        let Ok(idx) = read_uleb32(payload, &mut i) else { return; };
        if kind == 0x00 {
            if let Some(name) = nm {
                if let Some(op) = intrinsic_name_to_opcode(name) {
                    out.insert(idx, op);
                }
            }
        }
    }
}

fn count_imported_functions(sections: &[(u8, Vec<u8>)]) -> u32 {
    for (sid, payload) in sections {
        if *sid != 2 {
            continue;
        }
        let mut i = 0usize;
        let Ok(cnt) = read_uleb32(payload, &mut i) else { return 0; };
        let mut fn_imports = 0u32;
        for _ in 0..cnt {
            let Ok(mlen) = read_uleb32(payload, &mut i) else { return fn_imports; };
            i += mlen as usize;
            let Ok(nlen) = read_uleb32(payload, &mut i) else { return fn_imports; };
            i += nlen as usize;
            if i >= payload.len() {
                return fn_imports;
            }
            let kind = payload[i];
            i += 1;
            match kind {
                0x00 => {
                    fn_imports += 1;
                    let _ = read_uleb32(payload, &mut i);
                }
                0x01 => {
                    i += 1;
                    if i >= payload.len() { return fn_imports; }
                    let flags = payload[i]; i += 1;
                    let _ = read_uleb64(payload, &mut i);
                    if flags & 1 != 0 { let _ = read_uleb64(payload, &mut i); }
                }
                0x02 => {
                    if i >= payload.len() { return fn_imports; }
                    let flags = payload[i]; i += 1;
                    let _ = read_uleb64(payload, &mut i);
                    if flags & 1 != 0 { let _ = read_uleb64(payload, &mut i); }
                }
                0x03 => { i += 2; }
                _ => return fn_imports,
            }
        }
        return fn_imports;
    }
    0
}

pub(super) fn lower_intrinsics_in_code_section(
    sections: &mut [(u8, Vec<u8>)],
    intrinsic_map: &HashMap<u32, u8>,
    report: &mut OptReport,
) -> Result<(), String> {
    let import_funcs = count_imported_functions(sections);
    for (sid, payload) in sections.iter_mut() {
        if *sid != 10 {
            continue;
        }
        let mut i = 0usize;
        let count = read_uleb32(payload, &mut i)? as usize;
        let mut out = Vec::with_capacity(payload.len());
        write_uleb32(count as u32, &mut out);
        for local_fi in 0..count {
            let abs_fi = import_funcs + local_fi as u32;
            let body_len = read_uleb32(payload, &mut i)? as usize;
            let body = &payload[i..i + body_len];
            i += body_len;
            let mut p = 0usize;
            let n_runs = read_uleb32(body, &mut p)? as usize;
            for _ in 0..n_runs {
                let _ = read_uleb32(body, &mut p)?;
                p += 1;
            }
            let local_hdr = &body[..p];
            let mut insns = decode_insns(&body[p..])?;
            let mut changed = false;
            if !intrinsic_map.contains_key(&abs_fi) {
                for insn in insns.iter_mut() {
                    if let Insn::U32(0x10, target) = *insn {
                        if let Some(&op) = intrinsic_map.get(&target) {
                            *insn = Insn::Simple(op);
                            report.intrinsics_lowered += 1;
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                write_uleb32(body_len as u32, &mut out);
                out.extend_from_slice(body);
            } else {
                let mut new_body = Vec::with_capacity(body_len);
                new_body.extend_from_slice(local_hdr);
                for insn in &insns {
                    insn.encode(&mut new_body);
                }
                write_uleb32(new_body.len() as u32, &mut out);
                out.extend_from_slice(&new_body);
            }
        }
        *payload = out;
        break;
    }
    Ok(())
}

/// Wave 7 (`BytecodeOpt.antt` §17):
/// Hoists repeated constants (across one or many functions) into immutable module globals
/// in Section 6 whenever `entry_cost + uses * global_get_len < uses * const_len`.
/// Appending new immutable globals never shifts existing global indices.
pub(super) fn pool_module_globals(
    sections: &mut Vec<(u8, Vec<u8>)>,
    report: &mut OptReport,
) -> Result<(), String> {
    // Count imported globals (section 2, kind == 0x03)
    let mut base_globals: u32 = 0;
    for (sid, payload) in sections.iter() {
        if *sid == 2 {
            let mut p = 0usize;
            let n = read_uleb32(payload, &mut p)? as usize;
            for _ in 0..n {
                let mlen = read_uleb32(payload, &mut p)? as usize;
                p += mlen;
                let nlen = read_uleb32(payload, &mut p)? as usize;
                p += nlen;
                if p >= payload.len() {
                    return Err("EOF in import kind".into());
                }
                let kind = payload[p];
                p += 1;
                match kind {
                    0x00 => { let _ = read_uleb32(payload, &mut p)?; }
                    0x01 => {
                        p += 1;
                        let flags = payload[p]; p += 1;
                        let _ = read_uleb32(payload, &mut p)?;
                        if flags & 0x01 != 0 { let _ = read_uleb32(payload, &mut p)?; }
                    }
                    0x02 => {
                        let flags = payload[p]; p += 1;
                        let _ = read_uleb32(payload, &mut p)?;
                        if flags & 0x01 != 0 { let _ = read_uleb32(payload, &mut p)?; }
                    }
                    0x03 => {
                        p += 2; // valtype + mutability
                        base_globals += 1;
                    }
                    _ => return Err(format!("unknown import kind {kind}")),
                }
            }
        }
    }

    // Parse existing section 6 global entries (raw bytes after count)
    let mut existing_global_count: u32 = 0;
    let mut existing_global_body: Vec<u8> = Vec::new();
    let mut sec6_pos: Option<usize> = None;
    for (idx, (sid, payload)) in sections.iter().enumerate() {
        if *sid == 6 {
            let mut p = 0usize;
            existing_global_count = read_uleb32(payload, &mut p)?;
            existing_global_body = payload[p..].to_vec();
            sec6_pos = Some(idx);
            break;
        }
    }
    let next_global_start = base_globals + existing_global_count;
    if next_global_start >= 128 {
        return Ok(());
    }

    // Decode code section and count module-wide constant occurrences
    let sec10_pos = match sections.iter().position(|(sid, _)| *sid == 10) {
        Some(pos) => pos,
        None => return Ok(()),
    };
    let code_payload = &sections[sec10_pos].1;
    let mut i = 0usize;
    let nfuncs = read_uleb32(code_payload, &mut i)? as usize;
    let mut decoded_funcs: Vec<(Vec<(u32, u8)>, Vec<Insn>)> = Vec::with_capacity(nfuncs);
    let mut counts: HashMap<ConstKey, usize> = HashMap::new();

    for _ in 0..nfuncs {
        let body_len = read_uleb32(code_payload, &mut i)? as usize;
        if i + body_len > code_payload.len() {
            return Err("EOF in function body".into());
        }
        let body = &code_payload[i..i + body_len];
        i += body_len;

        let mut p = 0usize;
        let n_runs = read_uleb32(body, &mut p)? as usize;
        let mut locals: Vec<(u32, u8)> = Vec::with_capacity(n_runs);
        for _ in 0..n_runs {
            let cnt = read_uleb32(body, &mut p)?;
            let vt = body[p];
            p += 1;
            locals.push((cnt, vt));
        }
        let insns = decode_insns(&body[p..])?;
        for insn in &insns {
            if let Some(k) = insn.as_const_key() {
                if k.encoded_len() >= 4 {
                    *counts.entry(k).or_insert(0) += 1;
                }
            }
        }
        decoded_funcs.push((locals, insns));
    }

    // Select profitable constants (keeping global index < 128 so global.get is 2 bytes)
    let mut cands: Vec<(ConstKey, usize)> = counts
        .into_iter()
        .filter(|(k, cnt)| {
            let c_len = k.encoded_len();
            let entry_cost = 1 + 1 + c_len + 1;
            *cnt * c_len > entry_cost + *cnt * 2
        })
        .collect();
    if cands.is_empty() {
        return Ok(());
    }
    // Sort by highest savings descending
    cands.sort_by(|a, b| {
        let sa = (a.1 * a.0.encoded_len()) as isize - (3 + a.0.encoded_len() + a.1 * 2) as isize;
        let sb = (b.1 * b.0.encoded_len()) as isize - (3 + b.0.encoded_len() + b.1 * 2) as isize;
        sb.cmp(&sa)
    });

    let max_add = (128u32 - next_global_start) as usize;
    if cands.len() > max_add {
        cands.truncate(max_add);
    }

    // Verify total net byte savings accounts for section header if section 6 is newly created
    let total_saved: usize = cands
        .iter()
        .map(|(k, cnt)| {
            let c_len = k.encoded_len();
            (*cnt * c_len) - (3 + c_len + *cnt * 2)
        })
        .sum();
    let header_overhead = if sec6_pos.is_none() { 3 } else { 0 };
    if total_saved <= header_overhead {
        return Ok(());
    }

    let mut global_map: HashMap<&ConstKey, u32> = HashMap::new();
    let mut new_globals_body = existing_global_body;
    let mut next_g = next_global_start;
    for (k, _) in &cands {
        new_globals_body.push(k.valtype());
        new_globals_body.push(0x00); // immutable
        k.to_insn().encode(&mut new_globals_body);
        new_globals_body.push(0x0B); // end
        global_map.insert(k, next_g);
        next_g += 1;
        report.consts_pooled += 1;
    }

    let mut new_sec6 = Vec::with_capacity(new_globals_body.len() + 4);
    write_uleb32(existing_global_count + cands.len() as u32, &mut new_sec6);
    new_sec6.extend_from_slice(&new_globals_body);

    if let Some(pos) = sec6_pos {
        sections[pos].1 = new_sec6;
    } else {
        // Insert section 6 in canonical WebAssembly section order (before first sid > 6)
        let insert_at = sections
            .iter()
            .position(|(sid, _)| *sid > 6)
            .unwrap_or(sections.len());
        sections.insert(insert_at, (6, new_sec6));
    }

    // Rewrite code section replacing pooled constants with `global.get g`
    let mut new_code = Vec::with_capacity(sections.iter().find(|(s, _)| *s == 10).map(|(_, p)| p.len()).unwrap_or(0));
    write_uleb32(nfuncs as u32, &mut new_code);
    let mut body = Vec::new();
    for (locals, insns) in decoded_funcs {
        body.clear();
        write_uleb32(locals.len() as u32, &mut body);
        for (cnt, vt) in locals {
            write_uleb32(cnt, &mut body);
            body.push(vt);
        }
        for insn in &insns {
            if let Some(k) = insn.as_const_key() {
                if let Some(&gidx) = global_map.get(&k) {
                    Insn::U32(0x23, gidx).encode(&mut body);
                    continue;
                }
            }
            insn.encode(&mut body);
        }
        write_uleb32(body.len() as u32, &mut new_code);
        new_code.extend_from_slice(&body);
    }

    if let Some(pos) = sections.iter().position(|(sid, _)| *sid == 10) {
        sections[pos].1 = new_code;
    }

    Ok(())
}

/// Wave 8 (`BytecodeOpt.antt` §18):
/// For each function, finds non-param locals written exactly once in the straight-line
/// entry prologue via `global.get g; local.set L` where `g` is an immutable global (`mut == 0`).
/// Replaces every `local.get L` with `global.get g`, removes the redundant copy pair,
/// and re-runs `compact_dead_locals` + `hot_local_renumber` to reclaim freed local slots.
pub(super) fn propagate_immutable_global_copies(
    sections: &mut Vec<(u8, Vec<u8>)>,
    func_param_counts: &[u32],
    cfg: &OptConfig,
    report: &mut OptReport,
) -> Result<(), String> {
    let mut imm_globals: HashSet<u32> = HashSet::new();
    let mut g_idx: u32 = 0;

    // Imported globals (section 2)
    for (sid, payload) in sections.iter() {
        if *sid == 2 {
            let mut p = 0usize;
            let n = read_uleb32(payload, &mut p)? as usize;
            for _ in 0..n {
                let mlen = read_uleb32(payload, &mut p)? as usize;
                p += mlen;
                let nlen = read_uleb32(payload, &mut p)? as usize;
                p += nlen;
                let kind = payload[p];
                p += 1;
                match kind {
                    0x00 => { let _ = read_uleb32(payload, &mut p)?; }
                    0x01 => {
                        p += 1;
                        let flags = payload[p]; p += 1;
                        let _ = read_uleb32(payload, &mut p)?;
                        if flags & 0x01 != 0 { let _ = read_uleb32(payload, &mut p)?; }
                    }
                    0x02 => {
                        let flags = payload[p]; p += 1;
                        let _ = read_uleb32(payload, &mut p)?;
                        if flags & 0x01 != 0 { let _ = read_uleb32(payload, &mut p)?; }
                    }
                    0x03 => {
                        let _vt = payload[p];
                        let mutability = payload[p + 1];
                        p += 2;
                        if mutability == 0 {
                            imm_globals.insert(g_idx);
                        }
                        g_idx += 1;
                    }
                    _ => return Err(format!("unknown import kind {kind}")),
                }
            }
        }
    }

    // Defined globals (section 6)
    for (sid, payload) in sections.iter() {
        if *sid == 6 {
            let mut p = 0usize;
            let n = read_uleb32(payload, &mut p)? as usize;
            for _ in 0..n {
                if p + 2 > payload.len() {
                    return Err("EOF in global header".into());
                }
                let _vt = payload[p];
                let mutability = payload[p + 1];
                p += 2;
                if mutability == 0 {
                    imm_globals.insert(g_idx);
                }
                g_idx += 1;
                // Skip init expr until top-level 0x0B
                while p < payload.len() {
                    let op = payload[p];
                    p += 1;
                    match op {
                        0x0B => break,
                        0x41 => { let _ = read_sleb32(payload, &mut p)?; }
                        0x42 => { let _ = read_sleb64(payload, &mut p)?; }
                        0x43 => { p += 4; }
                        0x44 => { p += 8; }
                        0x23 => { let _ = read_uleb32(payload, &mut p)?; }
                        0xFD => {
                            let sub = read_uleb32(payload, &mut p)?;
                            if sub == 12 { p += 16; }
                        }
                        _ => return Err(format!("unexpected opcode 0x{op:02x} in global init")),
                    }
                }
            }
        }
    }

    if imm_globals.is_empty() {
        return Ok(());
    }

    let sec10_pos = match sections.iter().position(|(sid, _)| *sid == 10) {
        Some(pos) => pos,
        None => return Ok(()),
    };
    let code_payload = sections[sec10_pos].1.clone();
    let mut i = 0usize;
    let nfuncs = read_uleb32(&code_payload, &mut i)? as usize;
    let mut out = Vec::with_capacity(code_payload.len());
    write_uleb32(nfuncs as u32, &mut out);

    for fidx in 0..nfuncs {
        let body_len = read_uleb32(&code_payload, &mut i)? as usize;
        let body = &code_payload[i..i + body_len];
        i += body_len;

        let mut p = 0usize;
        let n_runs = read_uleb32(body, &mut p)? as usize;
        let mut locals: Vec<(u32, u8)> = Vec::with_capacity(n_runs);
        for _ in 0..n_runs {
            let cnt = read_uleb32(body, &mut p)?;
            let vt = body[p];
            p += 1;
            locals.push((cnt, vt));
        }
        let mut insns = decode_insns(&body[p..])?;
        let param_count = func_param_counts.get(fidx).copied().unwrap_or(0);

        // Count all writes to every local across the whole function
        let mut write_counts: HashMap<u32, usize> = HashMap::new();
        for insn in &insns {
            if let Insn::U32(0x21 | 0x22, l) = insn {
                *write_counts.entry(*l).or_insert(0) += 1;
            }
        }

        // Scan straight-line entry prefix for `global.get g; local.set L`
        let mut sub_map: HashMap<u32, u32> = HashMap::new();
        let mut read_before: HashSet<u32> = HashSet::new();
        let mut kill_indices: HashSet<usize> = HashSet::new();
        let mut k = 0usize;
        while k < insns.len() {
            match &insns[k] {
                Insn::Block(_, _)
                | Insn::Simple(0x00 | 0x05 | 0x0B | 0x0F)
                | Insn::U32(0x0C | 0x0D, _)
                | Insn::BrTable(_, _) => break,
                Insn::U32(0x20, l) => {
                    read_before.insert(*l);
                    k += 1;
                }
                Insn::U32(0x23, g) if k + 1 < insns.len() && imm_globals.contains(g) => {
                    if let Insn::U32(0x21, l) = insns[k + 1] {
                        if l >= param_count
                            && write_counts.get(&l).copied() == Some(1)
                            && !read_before.contains(&l)
                            && uleb32_len(*g) <= uleb32_len(l)
                        {
                            sub_map.insert(l, *g);
                            kill_indices.insert(k);
                            kill_indices.insert(k + 1);
                            report.local_props += 1;
                            k += 2;
                            continue;
                        }
                    }
                    k += 1;
                }
                _ => {
                    k += 1;
                }
            }
        }

        if !sub_map.is_empty() {
            let mut new_insns = Vec::with_capacity(insns.len() - kill_indices.len());
            for (idx, insn) in insns.into_iter().enumerate() {
                if kill_indices.contains(&idx) {
                    continue;
                }
                if let Insn::U32(0x20, l) = insn {
                    if let Some(&g) = sub_map.get(&l) {
                        new_insns.push(Insn::U32(0x23, g));
                        continue;
                    }
                }
                new_insns.push(insn);
            }
            insns = new_insns;
            if cfg.compact_dead_locals {
                compact_dead_locals(param_count, &mut locals, &mut insns, report);
                hot_local_renumber(param_count, &mut locals, &mut insns, report);
            }
        }

        let mut new_body = Vec::with_capacity(body_len);
        write_uleb32(locals.len() as u32, &mut new_body);
        for (cnt, vt) in locals {
            write_uleb32(cnt, &mut new_body);
            new_body.push(vt);
        }
        for insn in &insns {
            insn.encode(&mut new_body);
        }
        write_uleb32(new_body.len() as u32, &mut out);
        out.extend_from_slice(&new_body);
    }

    sections[sec10_pos].1 = out;
    Ok(())
}
