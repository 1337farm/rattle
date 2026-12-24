// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Theorem-backed intra-function bytecode optimization passes for `rattle_wasm_opt`.

use std::collections::{HashMap, HashSet};
use super::OptReport;
use super::codec::*;
use super::ir::*;

pub(super) fn is_pure_plus_one_span(insns: &[Insn], start: usize, end: usize) -> bool {
    if start >= end {
        return false;
    }
    let mut depth: isize = 0;
    for insn in &insns[start..end] {
        let Some((pops, pushes)) = insn.pure_stack_io() else {
            return false;
        };
        if depth < pops as isize {
            return false;
        }
        depth = depth - pops as isize + pushes as isize;
        if depth <= 0 {
            return false;
        }
    }
    depth == 1
}

/// Locate matching `else` (if any) and `end` for an `Insn::Block(0x04, _)` at `if_pos`.
pub(super) fn find_if_bounds(insns: &[Insn], if_pos: usize) -> Option<(Option<usize>, usize)> {
    let mut depth = 0usize;
    let mut else_pos: Option<usize> = None;
    for k in (if_pos + 1)..insns.len() {
        match insns[k] {
            Insn::Block(_, _) => depth += 1,
            Insn::Simple(0x05) if depth == 0 => {
                if else_pos.is_some() {
                    return None;
                }
                else_pos = Some(k);
            }
            Insn::Simple(0x0B) => {
                if depth == 0 {
                    return Some((else_pos, k));
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// Returns true if any branch inside `arm` targets the immediately enclosing `if` label (`depth == inner`).
pub(super) fn arm_targets_enclosing_if(arm: &[Insn]) -> bool {
    let mut inner = 0u32;
    for insn in arm {
        match insn {
            Insn::Block(_, _) => inner += 1,
            Insn::Simple(0x0B) => inner = inner.saturating_sub(1),
            Insn::U32(0x0C | 0x0D, d) if *d == inner => return true,
            Insn::BrTable(ts, def) if ts.contains(&inner) || *def == inner => return true,
            _ => {}
        }
    }
    false
}

/// Emit `arm` with all escaping branch labels (`d > inner`) decremented by 1
/// (BytecodeOpt.antt::unwrap_escape_depth_sound).
pub(super) fn push_unwrapped_arm(arm: &mut [Insn], out: &mut Vec<Insn>) {
    let mut inner = 0u32;
    for insn in arm.iter_mut() {
        let moved = std::mem::replace(insn, Insn::Simple(0x01));
        match moved {
            Insn::Block(op, bt) => {
                inner += 1;
                out.push(Insn::Block(op, bt));
            }
            Insn::Simple(0x0B) => {
                inner = inner.saturating_sub(1);
                out.push(Insn::Simple(0x0B));
            }
            Insn::U32(op @ (0x0C | 0x0D), d) => {
                let nd = if d > inner { d - 1 } else { d };
                out.push(Insn::U32(op, nd));
            }
            Insn::BrTable(mut ts, def) => {
                for d in ts.iter_mut() {
                    if *d > inner {
                        *d -= 1;
                    }
                }
                let ndef = if def > inner { def - 1 } else { def };
                out.push(Insn::BrTable(ts, ndef));
            }
            other => out.push(other),
        }
    }
}

pub(super) fn bytecode_rewrite_pass(insns: &mut Vec<Insn>, memarg_fold_nowrap: bool, report: &mut OptReport) -> bool {
    let mut changed = false;
    let mut out = Vec::with_capacity(insns.len());
    let mut i = 0usize;
    let n = insns.len();

    while i < n {
        // 0. Strip explicit `nop` (0x01)
        if matches!(insns[i], Insn::Simple(0x01)) {
            report.nops_removed += 1;
            changed = true;
            i += 1;
            continue;
        }

        // 1. BytecodeOpt.antt::dead_push_drop_sound: `<pure push>; drop` -> nothing
        if i + 1 < n && insns[i].is_pure_push() && matches!(insns[i + 1], Insn::Simple(0x1A)) {
            report.dead_push_drops += 1;
            changed = true;
            i += 2;
            continue;
        }

        // 2. BytecodeOpt.antt::self_copy_elim_sound: `local.get X; local.set X` -> nothing
        if i + 1 < n {
            if let (Insn::U32(0x20, x), Insn::U32(0x21, y)) = (&insns[i], &insns[i + 1]) {
                if x == y {
                    report.self_copies_removed += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }

        // 3. BytecodeOpt.antt::tee_drop_to_set_sound: `local.tee X; drop` -> `local.set X`
        if i + 1 < n {
            if let (Insn::U32(0x22, x), Insn::Simple(0x1A)) = (&insns[i], &insns[i + 1]) {
                out.push(Insn::U32(0x21, *x));
                report.tee_drop_to_set += 1;
                changed = true;
                i += 2;
                continue;
            }
        }

        // 4. BytecodeOpt.antt::local_set_get_to_tee_sound: `local.set X; local.get X` -> `local.tee X`
        if i + 1 < n {
            if let (Insn::U32(0x21, x), Insn::U32(0x20, y)) = (&insns[i], &insns[i + 1]) {
                if x == y {
                    out.push(Insn::U32(0x22, *x));
                    report.set_get_to_tee += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }

        // 4b. BytecodeOpt.antt::get_tee_is_get_sound & tee_set_is_set_sound
        if i + 1 < n {
            match (&insns[i], &insns[i + 1]) {
                (Insn::U32(0x20, x), Insn::U32(0x22, y)) if x == y => {
                    out.push(Insn::U32(0x20, *x));
                    report.self_copies_removed += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::U32(0x22, x), Insn::U32(0x21, y)) if x == y => {
                    out.push(Insn::U32(0x21, *x));
                    report.self_copies_removed += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }

        // 4c. Empty control-flow stripping: `if (void) end` -> `drop`, `else; end` -> `end`
        if i + 1 < n {
            match (&insns[i], &insns[i + 1]) {
                (Insn::Block(0x04, bt), Insn::Simple(0x0B)) if bt.as_slice() == [0x40] => {
                    out.push(Insn::Simple(0x1A)); // drop condition
                    report.empty_cf_elims += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::Simple(0x05), Insn::Simple(0x0B)) => {
                    out.push(Insn::Simple(0x0B)); // drop empty else
                    report.empty_cf_elims += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }

        // 4c2. BytecodeOpt.antt::if_eqz_swap_zero / if_eqz_swap_nonzero:
        //      `i32.eqz; if(bt) A else B end` -> `if(bt) B else A end`
        if i + 1 < n {
            if matches!((&insns[i], &insns[i + 1]), (Insn::Simple(0x45), Insn::Block(0x04, _))) {
                if let Some((Some(else_pos), end_pos)) = find_if_bounds(insns, i + 1) {
                    if let Insn::Block(0x04, v) = &mut insns[i + 1] {
                        out.push(Insn::Block(0x04, std::mem::take(v)));
                    }
                    out.extend_from_slice(&insns[(else_pos + 1)..end_pos]);
                    out.push(Insn::Simple(0x05));
                    out.extend_from_slice(&insns[(i + 2)..else_pos]);
                    out.push(Insn::Simple(0x0B));
                    report.cf_folds += 1;
                    changed = true;
                    i = end_pos + 1;
                    continue;
                }
            }
        }

        // 4c3. BytecodeOpt.antt::if_const_true_sound / if_const_false_sound / unwrap_escape_depth_sound:
        //      `i32.const C; if(bt) A [else B] end` -> live arm (unwrapped if no self-branch, else `block(bt)`)
        if i + 1 < n {
            let const_if = match (&insns[i], &insns[i + 1]) {
                (Insn::I32Const(c), Insn::Block(0x04, bt))
                    if bt.len() == 1 && matches!(bt[0], 0x40 | 0x7B..=0x7F) =>
                {
                    Some(*c)
                }
                _ => None,
            };
            if let Some(c) = const_if {
                if let Some((else_pos, end_pos)) = find_if_bounds(insns, i + 1) {
                        let (arm_s, arm_e) = if c != 0 {
                            match else_pos {
                                Some(ep) => (i + 2, ep),
                                None => (i + 2, end_pos),
                            }
                        } else {
                            match else_pos {
                                Some(ep) => (ep + 1, end_pos),
                                None => (end_pos, end_pos),
                            }
                        };
                        if arm_targets_enclosing_if(&insns[arm_s..arm_e]) {
                            if let Insn::Block(0x04, v) = &mut insns[i + 1] {
                                out.push(Insn::Block(0x02, std::mem::take(v)));
                            }
                            out.extend_from_slice(&insns[arm_s..arm_e]);
                            out.push(Insn::Simple(0x0B));
                        } else {
                            push_unwrapped_arm(&mut insns[arm_s..arm_e], &mut out);
                        }
                        report.cf_folds += 1;
                        changed = true;
                        i = end_pos + 1;
                        continue;
                }
            }
        }

        // 4c4. BytecodeOpt.antt::br_table_index_partition:
        //      Constant-index `br_table` folding & uniform/empty `br_table` simplification
        if i + 1 < n {
            if let (Insn::I32Const(k), Insn::BrTable(targets, default)) = (&insns[i], &insns[i + 1]) {
                let idx = (*k as u32) as usize;
                let target = if idx < targets.len() { targets[idx] } else { *default };
                out.push(Insn::U32(0x0C, target));
                report.cf_folds += 1;
                changed = true;
                i += 2;
                continue;
            }
        }
        if let Insn::BrTable(targets, default) = &insns[i] {
            if targets.iter().all(|t| *t == *default) {
                out.push(Insn::Simple(0x1A)); // drop selector index
                out.push(Insn::U32(0x0C, *default));
                report.cf_folds += 1;
                changed = true;
                i += 1;
                continue;
            }
        }

        // 4d. BytecodeOpt.antt::eq_neg_is_ne / ne_neg_is_eq: integer comparison negation folding
        // Strictly i32 (0x46..=0x4F) and i64 (0x51..=0x5A) only — never f32/f64 (IEEE-754 NaN safety).
        if i + 1 < n {
            if let (Insn::Simple(cmp_op), Insn::Simple(0x45)) = (&insns[i], &insns[i + 1]) {
                let inv = match *cmp_op {
                    0x46 => Some(0x47), 0x47 => Some(0x46),
                    0x48 => Some(0x4E), 0x4E => Some(0x48),
                    0x49 => Some(0x4F), 0x4F => Some(0x49),
                    0x4A => Some(0x4C), 0x4C => Some(0x4A),
                    0x4B => Some(0x4D), 0x4D => Some(0x4B),
                    0x51 => Some(0x52), 0x52 => Some(0x51),
                    0x53 => Some(0x59), 0x59 => Some(0x53),
                    0x54 => Some(0x5A), 0x5A => Some(0x54),
                    0x55 => Some(0x57), 0x57 => Some(0x55),
                    0x56 => Some(0x58), 0x58 => Some(0x56),
                    _ => None,
                };
                if let Some(inv_op) = inv {
                    out.push(Insn::Simple(inv_op));
                    report.cmp_neg_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }

        // 4e. BytecodeOpt.antt::select_const_zero_sound / select_const_nonzero_sound
        if i + 3 < n
            && insns[i].is_pure_push()
            && insns[i + 1].is_pure_push()
            && matches!(insns[i + 3], Insn::Simple(0x1B))
        {
            if let Insn::I32Const(c) = insns[i + 2] {
                let pick = if c != 0 { i } else { i + 1 };
                out.push(std::mem::replace(&mut insns[pick], Insn::Simple(0x01)));
                report.select_folds += 1;
                changed = true;
                i += 4;
                continue;
            }
        }

        // 5a. BytecodeOpt.antt::double_eqz_branch_sound: `i32.eqz; i32.eqz; if/br_if` -> `if/br_if`
        if i + 2 < n
            && matches!(insns[i], Insn::Simple(0x45))
            && matches!(insns[i + 1], Insn::Simple(0x45))
            && matches!(insns[i + 2], Insn::Block(0x04, _) | Insn::U32(0x0D, _))
        {
            out.push(std::mem::replace(&mut insns[i + 2], Insn::Simple(0x01)));
            report.branch_cond_opts += 1;
            changed = true;
            i += 3;
            continue;
        }

        // 5b. BytecodeOpt.antt::ne_zero_branch_sound: `i32.const 0; i32.ne; if/br_if` -> `if/br_if`
        if i + 2 < n
            && matches!(insns[i], Insn::I32Const(0))
            && matches!(insns[i + 1], Insn::Simple(0x47))
            && matches!(insns[i + 2], Insn::Block(0x04, _) | Insn::U32(0x0D, _))
        {
            out.push(std::mem::replace(&mut insns[i + 2], Insn::Simple(0x01)));
            report.branch_cond_opts += 1;
            changed = true;
            i += 3;
            continue;
        }

        // 5c. BytecodeOpt.antt::const0_eq_to_eqz_sound: `i32.const 0; i32.eq` -> `i32.eqz`
        if i + 1 < n {
            if let (Insn::I32Const(0), Insn::Simple(0x46)) = (&insns[i], &insns[i + 1]) {
                out.push(Insn::Simple(0x45));
                report.eqz_rewrites += 1;
                changed = true;
                i += 2;
                continue;
            }
        }

        // 5d. BytecodeOpt.antt::mul_two_is_double / mul_four_is_shift2 / mul_eight_is_shift3
        if i + 1 < n {
            if let (Insn::I32Const(c), Insn::Simple(0x6C)) = (&insns[i], &insns[i + 1]) {
                let shift = match *c {
                    2 => Some(1),
                    4 => Some(2),
                    8 => Some(3),
                    16 => Some(4),
                    _ => None,
                };
                if let Some(sh) = shift {
                    out.push(Insn::I32Const(sh));
                    out.push(Insn::Simple(0x74)); // i32.shl
                    report.mul_pow2_to_shl += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            // 5d2. BytecodeOpt.antt::div_u_shift_bound_32 / rem_u_mask_strict_bound
            if let (Insn::I32Const(c), Insn::Simple(0x6E)) = (&insns[i], &insns[i + 1]) {
                let u = *c as u32;
                if u.is_power_of_two() && u != 1 {
                    out.push(Insn::I32Const(u.trailing_zeros() as i32));
                    out.push(Insn::Simple(0x76)); // i32.shr_u
                    report.div_pow2_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            if let (Insn::I32Const(c), Insn::Simple(0x70)) = (&insns[i], &insns[i + 1]) {
                let u = *c as u32;
                if u.is_power_of_two() {
                    out.push(Insn::I32Const((u - 1) as i32));
                    out.push(Insn::Simple(0x71)); // i32.and
                    report.div_pow2_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            // 5d2b. BytecodeOpt.antt::sqrt_zero_square_exact / sqrt_one_square_exact
            if let (Insn::F32Const(bytes), Insn::Simple(0x91)) = (&insns[i], &insns[i + 1]) {
                let v = f32::from_le_bytes(*bytes);
                if v >= 0.0 && v.is_finite() {
                    out.push(Insn::F32Const(v.sqrt().to_le_bytes()));
                    report.const_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            if let (Insn::F64Const(bytes), Insn::Simple(0x9F)) = (&insns[i], &insns[i + 1]) {
                let v = f64::from_le_bytes(*bytes);
                if v >= 0.0 && v.is_finite() {
                    out.push(Insn::F64Const(v.sqrt().to_le_bytes()));
                    report.const_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            // 5d2c. BytecodeOpt.antt::f32_mul_neg_one_shrinks / f64_mul_neg_one_shrinks
            //       Exact IEEE-754 unit, neg-one, and signed-zero additive identities.
            if let (Insn::F32Const(bytes), Insn::Simple(op)) = (&insns[i], &insns[i + 1]) {
                let bits = u32::from_le_bytes(*bytes);
                match (bits, *op) {
                    (0xBF80_0000, 0x94) => { // -1.0 * x -> -x
                        out.push(Insn::Simple(0x8C)); // f32.neg
                        report.float_sign_opts += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    (0x3F80_0000, 0x94 | 0x95) // x * 1.0 | x / 1.0 -> x
                    | (0x8000_0000, 0x92)      // x + (-0.0) -> x (bit-exact IEEE-754)
                    | (0x0000_0000, 0x93) => { // x - (+0.0) -> x (bit-exact IEEE-754)
                        report.identity_elims += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    _ => {}
                }
            }
            if let (Insn::F64Const(bytes), Insn::Simple(op)) = (&insns[i], &insns[i + 1]) {
                let bits = u64::from_le_bytes(*bytes);
                match (bits, *op) {
                    (0xBFF0_0000_0000_0000, 0xA2) => { // -1.0 * x -> -x
                        out.push(Insn::Simple(0x9A)); // f64.neg
                        report.float_sign_opts += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    (0x3FF0_0000_0000_0000, 0xA2 | 0xA3) // x * 1.0 | x / 1.0 -> x
                    | (0x8000_0000_0000_0000, 0xA0)      // x + (-0.0) -> x
                    | (0x0000_0000_0000_0000, 0xA1) => { // x - (+0.0) -> x
                        report.identity_elims += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    _ => {}
                }
            }
            // 5d2d. BytecodeOpt.antt::nat_lt_zero_absurd / nat_ge_zero_taut (i32 & i64)
            if let (Insn::I32Const(c), Insn::Simple(op)) = (&insns[i], &insns[i + 1]) {
                let res = match (*c, *op) {
                    (0, 0x49) | (-1, 0x4B) => Some(0), // x <u 0 -> false; x >u MAX -> false
                    (0, 0x4F) | (-1, 0x4D) => Some(1), // x >=u 0 -> true; x <=u MAX -> true
                    _ => None,
                };
                if let Some(val) = res {
                    out.push(Insn::Simple(0x1A)); // drop operand
                    out.push(Insn::I32Const(val));
                    report.const_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            if let (Insn::I64Const(c), Insn::Simple(op)) = (&insns[i], &insns[i + 1]) {
                let res = match (*c, *op) {
                    (0, 0x53) | (-1, 0x55) => Some(0), // x <u 0 -> false; x >u MAX -> false
                    (0, 0x59) | (-1, 0x57) => Some(1), // x >=u 0 -> true; x <=u MAX -> true
                    _ => None,
                };
                if let Some(val) = res {
                    out.push(Insn::Simple(0x1A)); // drop operand
                    out.push(Insn::I32Const(val));
                    report.const_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            // 5d3. BytecodeOpt.antt::f32_pow2_recip_exp_safe / f64_pow2_recip_exp_safe
            if let (Insn::F32Const(bytes), Insn::Simple(0x95)) = (&insns[i], &insns[i + 1]) {
                let bits = u32::from_le_bytes(*bytes);
                let exp = (bits >> 23) & 0xFF;
                let mant = bits & 0x7F_FFFF;
                if mant == 0 && (1..=253).contains(&exp) && exp != 127 {
                    let sign = bits & 0x8000_0000;
                    let recip_bits = sign | ((254 - exp) << 23);
                    out.push(Insn::F32Const(recip_bits.to_le_bytes()));
                    out.push(Insn::Simple(0x94)); // f32.mul
                    report.fdiv_pow2_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
            if let (Insn::F64Const(bytes), Insn::Simple(0xA3)) = (&insns[i], &insns[i + 1]) {
                let bits = u64::from_le_bytes(*bytes);
                let exp = (bits >> 52) & 0x7FF;
                let mant = bits & 0x000F_FFFF_FFFF_FFFF;
                if mant == 0 && (1..=2045).contains(&exp) && exp != 1023 {
                    let sign = bits & 0x8000_0000_0000_0000;
                    let recip_bits = sign | ((2046 - exp) << 52);
                    out.push(Insn::F64Const(recip_bits.to_le_bytes()));
                    out.push(Insn::Simple(0xA2)); // f64.mul
                    report.fdiv_pow2_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }

        // 5e. BytecodeOpt.antt::br_if_const_zero_never_taken & br_if_const_nonzero_always_taken
        if i + 1 < n {
            if let (Insn::I32Const(c), Insn::U32(0x0D, label)) = (&insns[i], &insns[i + 1]) {
                if *c == 0 {
                    report.const_branch_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                } else {
                    out.push(Insn::U32(0x0C, *label)); // unconditional br
                    report.const_branch_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }

        // 6. BytecodeOpt.antt::add_zero_elim_right, sub_zero_elim, mul_one_elim & unit div/and
        if i + 1 < n {
            match (&insns[i], &insns[i + 1]) {
                (Insn::I32Const(0), Insn::Simple(0x6A | 0x6B | 0x72 | 0x73 | 0x74 | 0x75 | 0x76 | 0x77 | 0x78))
                | (Insn::I32Const(1), Insn::Simple(0x6C | 0x6D | 0x6E))
                | (Insn::I32Const(-1), Insn::Simple(0x71)) => {
                    report.identity_elims += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }

        // 6b. BytecodeOpt.antt::self_eq_const_one & self-operand algebraic rules (i32 & i64):
        //     `local.get X; local.get X; sub/xor/ne` -> `const 0`
        //     `local.get X; local.get X; and/or`     -> `local.get X`
        //     `local.get X; local.get X; eq`         -> `i32.const 1`
        if i + 2 < n {
            if let (Insn::U32(0x20, x), Insn::U32(0x20, y), Insn::Simple(op)) =
                (&insns[i], &insns[i + 1], &insns[i + 2])
            {
                if x == y {
                    let repl = match *op {
                        0x6B | 0x73 | 0x47 | 0x52 => Some(Insn::I32Const(0)),
                        0x46 | 0x51 => Some(Insn::I32Const(1)),
                        0x7D | 0x85 => Some(Insn::I64Const(0)),
                        0x71 | 0x72 | 0x83 | 0x84 | 0x96 | 0x97 | 0x98 | 0xA4 | 0xA5 | 0xA6 => {
                            Some(Insn::U32(0x20, *x))
                        }
                        _ => None,
                    };
                    if let Some(r) = repl {
                        out.push(r);
                        report.self_op_elims += 1;
                        changed = true;
                        i += 3;
                        continue;
                    }
                }
            }
        }

        // 6c. BytecodeOpt.antt::mul_zero_absorb_right / absorbing-element rules (i32 & i64):
        //     `<pure_push>; const 0; mul/and` -> `const 0`
        //     `<pure_push>; const -1; or`     -> `const -1`
        if i + 2 < n && insns[i].is_pure_push() {
            let absorb = match (&insns[i + 1], &insns[i + 2]) {
                (Insn::I32Const(0), Insn::Simple(0x6C | 0x71)) => Some(Insn::I32Const(0)),
                (Insn::I32Const(-1), Insn::Simple(0x72)) => Some(Insn::I32Const(-1)),
                (Insn::I64Const(0), Insn::Simple(0x7E | 0x83)) => Some(Insn::I64Const(0)),
                (Insn::I64Const(-1), Insn::Simple(0x84)) => Some(Insn::I64Const(-1)),
                _ => None,
            };
            if let Some(r) = absorb {
                out.push(r);
                report.self_op_elims += 1;
                changed = true;
                i += 3;
                continue;
            }
        }

        // 7. BytecodeOpt.antt::const_fold_add_comm / const_fold_mul_comm: constant arithmetic folding
        if i + 2 < n {
            if let (Insn::I32Const(a), Insn::I32Const(b), Insn::Simple(op)) =
                (&insns[i], &insns[i + 1], &insns[i + 2])
            {
                let folded = match *op {
                    0x6A => Some(a.wrapping_add(*b)),
                    0x6B => Some(a.wrapping_sub(*b)),
                    0x6C => Some(a.wrapping_mul(*b)),
                    0x71 => Some(*a & *b),
                    0x72 => Some(*a | *b),
                    0x73 => Some(*a ^ *b),
                    0x74 => Some(a.wrapping_shl((*b & 31) as u32)),
                    0x76 => Some(((*a as u32).wrapping_shr((*b & 31) as u32)) as i32),
                    _ => None,
                };
                if let Some(res) = folded {
                    out.push(Insn::I32Const(res));
                    report.const_folds += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
            }
        }

        // 7b. WASM64 / i64 generic identities, eqz, pow2 mul->shl & constant folding
        if i + 1 < n {
            match (&insns[i], &insns[i + 1]) {
                (Insn::I64Const(0), Insn::Simple(0x51)) => {
                    out.push(Insn::Simple(0x50)); // i64.eqz
                    report.eqz_rewrites += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::I64Const(0), Insn::Simple(0x7C | 0x7D | 0x84 | 0x85 | 0x86 | 0x87 | 0x88 | 0x89 | 0x8A))
                | (Insn::I64Const(1), Insn::Simple(0x7E | 0x7F | 0x80))
                | (Insn::I64Const(-1), Insn::Simple(0x83)) => {
                    report.identity_elims += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::I64Const(c), Insn::Simple(0x7E)) if matches!(*c, 2 | 4 | 8 | 16) => {
                    let sh = match *c { 2 => 1, 4 => 2, 8 => 3, _ => 4 };
                    out.push(Insn::I64Const(sh));
                    out.push(Insn::Simple(0x86)); // i64.shl
                    report.mul_pow2_to_shl += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::I64Const(c), Insn::Simple(0x80)) if (*c as u64).is_power_of_two() && *c != 1 => {
                    out.push(Insn::I64Const((*c as u64).trailing_zeros() as i64));
                    out.push(Insn::Simple(0x88)); // i64.shr_u
                    report.div_pow2_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::I64Const(c), Insn::Simple(0x82)) if (*c as u64).is_power_of_two() => {
                    out.push(Insn::I64Const(((*c as u64) - 1) as i64));
                    out.push(Insn::Simple(0x83)); // i64.and
                    report.div_pow2_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        if i + 2 < n {
            if let (Insn::I64Const(a), Insn::I64Const(b), Insn::Simple(op)) =
                (&insns[i], &insns[i + 1], &insns[i + 2])
            {
                let folded = match *op {
                    0x7C => Some(a.wrapping_add(*b)),
                    0x7D => Some(a.wrapping_sub(*b)),
                    0x7E => Some(a.wrapping_mul(*b)),
                    0x83 => Some(*a & *b),
                    0x84 => Some(*a | *b),
                    0x85 => Some(*a ^ *b),
                    0x86 => Some(a.wrapping_shl((*b & 63) as u32)),
                    0x88 => Some(((*a as u64).wrapping_shr((*b & 63) as u32)) as i64),
                    _ => None,
                };
                if let Some(res) = folded {
                    out.push(Insn::I64Const(res));
                    report.const_folds += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
            }
        }

        // 7b2. BytecodeOpt.antt::add_const_assoc_sound / mul_const_assoc_sound / shift_combine_bound_32/64:
        //      Associative constant reassociation & shift combining for i32 and i64.
        if i + 3 < n {
            match (&insns[i], &insns[i + 1], &insns[i + 2], &insns[i + 3]) {
                (Insn::I32Const(c1), Insn::Simple(op1), Insn::I32Const(c2), Insn::Simple(op2)) => {
                    let comb: Option<(i32, u8)> = match (*op1, *op2) {
                        (0x6A, 0x6A) => Some((c1.wrapping_add(*c2), 0x6A)),
                        (0x6A, 0x6B) => Some((c1.wrapping_sub(*c2), 0x6A)),
                        (0x6B, 0x6B) => Some((c1.wrapping_add(*c2), 0x6B)),
                        (0x6B, 0x6A) => Some((c2.wrapping_sub(*c1), 0x6A)),
                        (0x6C, 0x6C) => Some((c1.wrapping_mul(*c2), 0x6C)),
                        (0x71, 0x71) => Some((*c1 & *c2, 0x71)),
                        (0x72, 0x72) => Some((*c1 | *c2, 0x72)),
                        (0x73, 0x73) => Some((*c1 ^ *c2, 0x73)),
                        (0x74, 0x74) | (0x76, 0x76) => {
                            let s1 = *c1 & 31;
                            let s2 = *c2 & 31;
                            if s1 + s2 < 32 { Some((s1 + s2, *op1)) } else { None }
                        }
                        _ => None,
                    };
                    if let Some((nc, nop)) = comb {
                        out.push(Insn::I32Const(nc));
                        out.push(Insn::Simple(nop));
                        report.assoc_folds += 1;
                        changed = true;
                        i += 4;
                        continue;
                    }
                }
                (Insn::I64Const(c1), Insn::Simple(op1), Insn::I64Const(c2), Insn::Simple(op2)) => {
                    let comb: Option<(i64, u8)> = match (*op1, *op2) {
                        (0x7C, 0x7C) => Some((c1.wrapping_add(*c2), 0x7C)),
                        (0x7C, 0x7D) => Some((c1.wrapping_sub(*c2), 0x7C)),
                        (0x7D, 0x7D) => Some((c1.wrapping_add(*c2), 0x7D)),
                        (0x7D, 0x7C) => Some((c2.wrapping_sub(*c1), 0x7C)),
                        (0x7E, 0x7E) => Some((c1.wrapping_mul(*c2), 0x7E)),
                        (0x83, 0x83) => Some((*c1 & *c2, 0x83)),
                        (0x84, 0x84) => Some((*c1 | *c2, 0x84)),
                        (0x85, 0x85) => Some((*c1 ^ *c2, 0x85)),
                        (0x86, 0x86) | (0x88, 0x88) => {
                            let s1 = *c1 & 63;
                            let s2 = *c2 & 63;
                            if s1 + s2 < 64 { Some((s1 + s2, *op1)) } else { None }
                        }
                        _ => None,
                    };
                    if let Some((nc, nop)) = comb {
                        out.push(Insn::I64Const(nc));
                        out.push(Insn::Simple(nop));
                        report.assoc_folds += 1;
                        changed = true;
                        i += 4;
                        continue;
                    }
                }
                _ => {}
            }
        }

        // Wave 4 (BytecodeOpt.antt §14): i32/i64 const comparison folding & double-eqz select
        if i + 2 < n {
            match (&insns[i], &insns[i + 1], &insns[i + 2]) {
                (Insn::I32Const(a), Insn::I32Const(b), Insn::Simple(op)) => {
                    let res: Option<i32> = match *op {
                        0x46 => Some((a == b) as i32),
                        0x47 => Some((a != b) as i32),
                        0x48 => Some((a < b) as i32),
                        0x49 => Some(((*a as u32) < (*b as u32)) as i32),
                        0x4A => Some((a > b) as i32),
                        0x4B => Some(((*a as u32) > (*b as u32)) as i32),
                        0x4C => Some((a <= b) as i32),
                        0x4D => Some(((*a as u32) <= (*b as u32)) as i32),
                        0x4E => Some((a >= b) as i32),
                        0x4F => Some(((*a as u32) >= (*b as u32)) as i32),
                        0x77 => Some(a.rotate_left((*b & 31) as u32)),
                        0x78 => Some(a.rotate_right((*b & 31) as u32)),
                        _ => None,
                    };
                    if let Some(v) = res {
                        out.push(Insn::I32Const(v));
                        report.const_folds += 1;
                        changed = true;
                        i += 3;
                        continue;
                    }
                }
                (Insn::I64Const(a), Insn::I64Const(b), Insn::Simple(op)) => {
                    let res: Option<Insn> = match *op {
                        0x51 => Some(Insn::I32Const((a == b) as i32)),
                        0x52 => Some(Insn::I32Const((a != b) as i32)),
                        0x53 => Some(Insn::I32Const(((*a as u64) < (*b as u64)) as i32)),
                        0x54 => Some(Insn::I32Const((a < b) as i32)),
                        0x55 => Some(Insn::I32Const(((*a as u64) > (*b as u64)) as i32)),
                        0x56 => Some(Insn::I32Const((a > b) as i32)),
                        0x57 => Some(Insn::I32Const(((*a as u64) <= (*b as u64)) as i32)),
                        0x58 => Some(Insn::I32Const((a <= b) as i32)),
                        0x59 => Some(Insn::I32Const(((*a as u64) >= (*b as u64)) as i32)),
                        0x5A => Some(Insn::I32Const((a >= b) as i32)),
                        0x89 => Some(Insn::I64Const(a.rotate_left((*b & 63) as u32))),
                        0x8A => Some(Insn::I64Const(a.rotate_right((*b & 63) as u32))),
                        _ => None,
                    };
                    if let Some(r) = res {
                        out.push(r);
                        report.const_folds += 1;
                        changed = true;
                        i += 3;
                        continue;
                    }
                }
                (Insn::Simple(0x45), Insn::Simple(0x45), Insn::Simple(0x1B)) => {
                    out.push(Insn::Simple(0x1B)); // eqz; eqz; select -> select
                    report.branch_cond_opts += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
                _ => {}
            }
        }
        // Wave 5 (BytecodeOpt.antt §15): unary bit-count, conversion folding & reinterpret round-trips
        if i + 1 < n {
            match (&insns[i], &insns[i + 1]) {
                // Reinterpret & extend/wrap round-trip involutions
                (Insn::Simple(0xBC), Insn::Simple(0xBE))
                | (Insn::Simple(0xBE), Insn::Simple(0xBC))
                | (Insn::Simple(0xBD), Insn::Simple(0xBF))
                | (Insn::Simple(0xBF), Insn::Simple(0xBD))
                | (Insn::Simple(0xAC | 0xAD), Insn::Simple(0xA7)) => {
                    report.identity_elims += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::I32Const(c), Insn::Simple(op)) => {
                    let res: Option<Insn> = match *op {
                        0x45 => Some(Insn::I32Const((*c == 0) as i32)),
                        0x67 => Some(Insn::I32Const(c.leading_zeros() as i32)),
                        0x68 => Some(Insn::I32Const(c.trailing_zeros() as i32)),
                        0x69 => Some(Insn::I32Const(c.count_ones() as i32)),
                        0xAC => Some(Insn::I64Const(*c as i64)),
                        0xAD => Some(Insn::I64Const((*c as u32) as i64)),
                        0xB2 => Some(Insn::F32Const((*c as f32).to_le_bytes())),
                        0xB3 => Some(Insn::F32Const(((*c as u32) as f32).to_le_bytes())),
                        0xB7 => Some(Insn::F64Const((*c as f64).to_le_bytes())),
                        0xB8 => Some(Insn::F64Const(((*c as u32) as f64).to_le_bytes())),
                        0xBE => Some(Insn::F32Const(c.to_le_bytes())),
                        _ => None,
                    };
                    if let Some(r) = res {
                        out.push(r);
                        report.const_folds += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                }
                (Insn::I64Const(c), Insn::Simple(op)) => {
                    let res: Option<Insn> = match *op {
                        0x50 => Some(Insn::I32Const((*c == 0) as i32)),
                        0x79 => Some(Insn::I64Const(c.leading_zeros() as i64)),
                        0x7A => Some(Insn::I64Const(c.trailing_zeros() as i64)),
                        0x7B => Some(Insn::I64Const(c.count_ones() as i64)),
                        0xA7 => Some(Insn::I32Const(*c as i32)),
                        0xBF => Some(Insn::F64Const(c.to_le_bytes())),
                        _ => None,
                    };
                    if let Some(r) = res {
                        out.push(r);
                        report.const_folds += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                }
                (Insn::F32Const(b), Insn::Simple(0xBB)) => {
                    let v = f32::from_le_bytes(*b);
                    if v.is_finite() {
                        out.push(Insn::F64Const((v as f64).to_le_bytes()));
                        report.const_folds += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                }
                (Insn::F64Const(b), Insn::Simple(0xB6)) => {
                    let v = f64::from_le_bytes(*b);
                    if v.is_finite() {
                        let d = v as f32;
                        if d.is_finite() {
                            out.push(Insn::F32Const(d.to_le_bytes()));
                            report.const_folds += 1;
                            changed = true;
                            i += 2;
                            continue;
                        }
                    }
                }
                (Insn::F32Const(b), Insn::Simple(0xBC)) => {
                    out.push(Insn::I32Const(i32::from_le_bytes(*b)));
                    report.const_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::F64Const(b), Insn::Simple(0xBD)) => {
                    out.push(Insn::I64Const(i64::from_le_bytes(*b)));
                    report.const_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        // 7b2c. BytecodeOpt.antt::select_same_arm_* & select_eqz_swap_*
        if i + 3 < n && matches!(insns[i + 3], Insn::Simple(0x1B)) {
            if insns[i].is_pure_push()
                && insns[i] == insns[i + 1]
                && matches!(insns[i + 2], Insn::U32(0x20, _) | Insn::I32Const(_))
            {
                out.push(std::mem::replace(&mut insns[i], Insn::Simple(0x01)));
                report.select_folds += 1;
                changed = true;
                i += 4;
                continue;
            }
        }
        // Safe 5-insn select-eqz swap: `<pure_a>; <pure_b>; <pure_cond>; i32.eqz; select`
        if i + 4 < n
            && matches!(insns[i + 3], Insn::Simple(0x45))
            && matches!(insns[i + 4], Insn::Simple(0x1B))
            && insns[i].is_pure_push()
            && insns[i + 1].is_pure_push()
            && insns[i + 2].is_pure_push()
        {
            out.push(std::mem::replace(&mut insns[i + 1], Insn::Simple(0x01)));
            out.push(std::mem::replace(&mut insns[i], Insn::Simple(0x01)));
            out.push(std::mem::replace(&mut insns[i + 2], Insn::Simple(0x01)));
            out.push(Insn::Simple(0x1B));
            report.select_folds += 1;
            changed = true;
            i += 5;
            continue;
        }
        // 7b3. BytecodeOpt.antt::neg_mul_fold_shrinks & f32/f64 `x * 2.0 -> x + x`
        if i + 2 < n {
            match (&insns[i], &insns[i + 1], &insns[i + 2]) {
                (Insn::Simple(0x8C), Insn::F32Const(bytes), Insn::Simple(op @ (0x94 | 0x95))) => {
                    let bits = u32::from_le_bytes(*bytes) ^ 0x8000_0000;
                    out.push(Insn::F32Const(bits.to_le_bytes()));
                    out.push(Insn::Simple(*op));
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
                (Insn::Simple(0x9A), Insn::F64Const(bytes), Insn::Simple(op @ (0xA2 | 0xA3))) => {
                    let bits = u64::from_le_bytes(*bytes) ^ 0x8000_0000_0000_0000;
                    out.push(Insn::F64Const(bits.to_le_bytes()));
                    out.push(Insn::Simple(*op));
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
                (Insn::U32(0x20, x), Insn::F32Const(bytes), Insn::Simple(0x94))
                    if u32::from_le_bytes(*bytes) == 0x4000_0000 && uleb32_len(*x) <= 3 =>
                {
                    out.push(Insn::U32(0x20, *x));
                    out.push(Insn::U32(0x20, *x));
                    out.push(Insn::Simple(0x92)); // f32.add
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
                (Insn::U32(0x20, x), Insn::F64Const(bytes), Insn::Simple(0xA2))
                    if u64::from_le_bytes(*bytes) == 0x4000_0000_0000_0000 && uleb32_len(*x) <= 7 =>
                {
                    out.push(Insn::U32(0x20, *x));
                    out.push(Insn::U32(0x20, *x));
                    out.push(Insn::Simple(0xA0)); // f64.add
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
                _ => {}
            }
        }
        // 7b4. BytecodeOpt.antt::shl_shr_u_pair_reduces: `(x << c) >>u c -> x & (MAX >> c)`
        if i + 3 < n {
            match (&insns[i], &insns[i + 1], &insns[i + 2], &insns[i + 3]) {
                (Insn::I32Const(c1), Insn::Simple(0x74), Insn::I32Const(c2), Insn::Simple(0x76))
                    if c1 == c2 && *c1 > 0 && *c1 < 32 =>
                {
                    let mask = (u32::MAX >> (*c1 as u32)) as i32;
                    out.push(Insn::I32Const(mask));
                    out.push(Insn::Simple(0x71)); // i32.and
                    report.assoc_folds += 1;
                    changed = true;
                    i += 4;
                    continue;
                }
                (Insn::I64Const(c1), Insn::Simple(0x86), Insn::I64Const(c2), Insn::Simple(0x88))
                    if c1 == c2 && *c1 > 0 && *c1 < 64 =>
                {
                    let mask = (u64::MAX >> (*c1 as u32)) as i64;
                    out.push(Insn::I64Const(mask));
                    out.push(Insn::Simple(0x83)); // i64.and
                    report.assoc_folds += 1;
                    changed = true;
                    i += 4;
                    continue;
                }
                _ => {}
            }
        }

        // 7c. BytecodeOpt.antt::neg_neg_involution / abs_abs_idempotent / neg_abs_is_abs
        // & finite IEEE-754 f32/f64 unary/binary constant folding
        if i + 1 < n {
            match (&insns[i], &insns[i + 1]) {
                (Insn::Simple(0x8C), Insn::Simple(0x8C)) | (Insn::Simple(0x9A), Insn::Simple(0x9A)) => {
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::Simple(0x8B | 0x8C), Insn::Simple(0x8B)) => {
                    out.push(Insn::Simple(0x8B));
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::Simple(0x99 | 0x9A), Insn::Simple(0x99)) => {
                    out.push(Insn::Simple(0x99));
                    report.float_sign_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                (Insn::F32Const(bits), Insn::Simple(op)) => {
                    let v = f32::from_le_bytes(*bits);
                    if v.is_finite() {
                        let res = match *op {
                            0x8B => Some(v.abs()),
                            0x8C => Some(-v),
                            0x8D => Some(v.ceil()),
                            0x8E => Some(v.floor()),
                            0x8F => Some(v.trunc()),
                            0x90 => Some(f32_nearest_even(v)),
                            0x91 if v >= 0.0 => Some(v.sqrt()),
                            _ => None,
                        };
                        if let Some(r) = res {
                            if r.is_finite() {
                                out.push(Insn::F32Const(r.to_le_bytes()));
                                report.const_folds += 1;
                                changed = true;
                                i += 2;
                                continue;
                            }
                        }
                    }
                }
                (Insn::F64Const(bits), Insn::Simple(op)) => {
                    let v = f64::from_le_bytes(*bits);
                    if v.is_finite() {
                        let res = match *op {
                            0x99 => Some(v.abs()),
                            0x9A => Some(-v),
                            0x9B => Some(v.ceil()),
                            0x9C => Some(v.floor()),
                            0x9D => Some(v.trunc()),
                            0x9E => Some(f64_nearest_even(v)),
                            0x9F if v >= 0.0 => Some(v.sqrt()),
                            _ => None,
                        };
                        if let Some(r) = res {
                            if r.is_finite() {
                                out.push(Insn::F64Const(r.to_le_bytes()));
                                report.const_folds += 1;
                                changed = true;
                                i += 2;
                                continue;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if i + 2 < n {
            match (&insns[i], &insns[i + 1], &insns[i + 2]) {
                (Insn::F32Const(ab), Insn::F32Const(bb), Insn::Simple(op)) => {
                    let (a, b) = (f32::from_le_bytes(*ab), f32::from_le_bytes(*bb));
                    if a.is_finite() && b.is_finite() {
                        let res = match *op {
                            0x92 => Some(a + b),
                            0x93 => Some(a - b),
                            0x94 => Some(a * b),
                            0x95 if b != 0.0 => Some(a / b),
                            0x96 => Some(if a < b || (a == 0.0 && b == 0.0 && a.is_sign_negative()) { a } else { b }),
                            0x97 => Some(if a > b || (a == 0.0 && b == 0.0 && b.is_sign_negative()) { a } else { b }),
                            0x98 => Some(a.copysign(b)),
                            _ => None,
                        };
                        if let Some(r) = res {
                            if r.is_finite() {
                                out.push(Insn::F32Const(r.to_le_bytes()));
                                report.const_folds += 1;
                                changed = true;
                                i += 3;
                                continue;
                            }
                        }
                    }
                }
                (Insn::F64Const(ab), Insn::F64Const(bb), Insn::Simple(op)) => {
                    let (a, b) = (f64::from_le_bytes(*ab), f64::from_le_bytes(*bb));
                    if a.is_finite() && b.is_finite() {
                        let res = match *op {
                            0xA0 => Some(a + b),
                            0xA1 => Some(a - b),
                            0xA2 => Some(a * b),
                            0xA3 if b != 0.0 => Some(a / b),
                            0xA4 => Some(if a < b || (a == 0.0 && b == 0.0 && a.is_sign_negative()) { a } else { b }),
                            0xA5 => Some(if a > b || (a == 0.0 && b == 0.0 && b.is_sign_negative()) { a } else { b }),
                            0xA6 => Some(a.copysign(b)),
                            _ => None,
                        };
                        if let Some(r) = res {
                            if r.is_finite() {
                                out.push(Insn::F64Const(r.to_le_bytes()));
                                report.const_folds += 1;
                                changed = true;
                                i += 3;
                                continue;
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // 8. BytecodeOpt.antt::memarg_fold_right_sound (Loads & Atomic Loads):
        if memarg_fold_nowrap && i + 2 < n {
            if let (Insn::I32Const(c), Insn::Simple(0x6A)) = (&insns[i], &insns[i + 1]) {
                if *c >= 0 {
                    match insns[i + 2] {
                        Insn::Mem(op, align, off) if (0x28..=0x35).contains(&op) => {
                            if let Some(new_off) = off.checked_add(*c as u64) {
                                if new_off <= u32::MAX as u64 {
                                    out.push(Insn::Mem(op, align, new_off));
                                    report.memarg_folds += 1;
                                    changed = true;
                                    i += 3;
                                    continue;
                                }
                            }
                        }
                        Insn::AtomicMem(sub, align, off) if (0x10..=0x16).contains(&sub) => {
                            if let Some(new_off) = off.checked_add(*c as u64) {
                                if new_off <= u32::MAX as u64 {
                                    out.push(Insn::AtomicMem(sub, align, new_off));
                                    report.memarg_folds += 1;
                                    changed = true;
                                    i += 3;
                                    continue;
                                }
                            }
                        }
                        Insn::SimdMem(sub, align, off) if sub != 11 => {
                            if let Some(new_off) = off.checked_add(*c as u64) {
                                if new_off <= u32::MAX as u64 {
                                    out.push(Insn::SimdMem(sub, align, new_off));
                                    report.memarg_folds += 1;
                                    report.simd_memarg_folds += 1;
                                    changed = true;
                                    i += 3;
                                    continue;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // 9. BytecodeOpt.antt::memarg_fold_left_sound (Loads & Stores):
        //    `i32.const BASE; <pure +1 idx expr>; i32.add; load(off)`
        //    `i32.const BASE; <pure +1 idx expr>; i32.add; <pure +1 val expr>; store(off)`
        if memarg_fold_nowrap { if let Insn::I32Const(base) = insns[i] {
            if base > 0 {
                let mut folded = false;
                for add_pos in (i + 2)..n.min(i + 12) {
                    if matches!(insns[add_pos], Insn::Simple(0x6A)) && add_pos + 1 < n {
                        if !is_pure_plus_one_span(insns, i + 1, add_pos) {
                            continue;
                        }
                        if let Insn::Mem(op, align, off) = insns[add_pos + 1] {
                            if (0x28..=0x35).contains(&op) {
                                if let Some(new_off) = off.checked_add(base as u64) {
                                    if new_off <= u32::MAX as u64 {
                                        out.extend_from_slice(&insns[i + 1..add_pos]);
                                        out.push(Insn::Mem(op, align, new_off));
                                        report.memarg_folds += 1;
                                        changed = true;
                                        i = add_pos + 2;
                                        folded = true;
                                        break;
                                    }
                                }
                            }
                        } else if let Insn::SimdMem(sub, align, off) = insns[add_pos + 1] {
                            if sub != 11 {
                                if let Some(new_off) = off.checked_add(base as u64) {
                                    if new_off <= u32::MAX as u64 {
                                        out.extend_from_slice(&insns[i + 1..add_pos]);
                                        out.push(Insn::SimdMem(sub, align, new_off));
                                        report.memarg_folds += 1;
                                        report.simd_memarg_folds += 1;
                                        changed = true;
                                        i = add_pos + 2;
                                        folded = true;
                                        break;
                                    }
                                }
                            }
                        }
                        if !folded {
                            for st_pos in (add_pos + 2)..n.min(add_pos + 16) {
                                if let Insn::Mem(op, align, off) = insns[st_pos] {
                                    if (0x36..=0x3E).contains(&op)
                                        && is_pure_plus_one_span(insns, add_pos + 1, st_pos)
                                    {
                                        if let Some(new_off) = off.checked_add(base as u64) {
                                            if new_off <= u32::MAX as u64 {
                                                out.extend_from_slice(&insns[i + 1..add_pos]);
                                                out.extend_from_slice(&insns[add_pos + 1..st_pos]);
                                                out.push(Insn::Mem(op, align, new_off));
                                                report.memarg_folds += 1;
                                                changed = true;
                                                i = st_pos + 1;
                                                folded = true;
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if folded {
                            break;
                        }
                    }
                }
                if folded {
                    continue;
                }
            }
        } }

        // 10. BytecodeOpt.antt::memarg_fold_right_sound (Stores):
        //    `i32.const C; i32.add; <pure +1 val expr>; store(align, off)`
        if memarg_fold_nowrap && i + 2 < n {
            if let (Insn::I32Const(c), Insn::Simple(0x6A)) = (&insns[i], &insns[i + 1]) {
                if *c > 0 {
                    let mut folded = false;
                    for st_pos in (i + 3)..n.min(i + 16) {
                        if let Insn::Mem(op, align, off) = insns[st_pos] {
                            if (0x36..=0x3E).contains(&op)
                                && is_pure_plus_one_span(insns, i + 2, st_pos)
                            {
                                if let Some(new_off) = off.checked_add(*c as u64) {
                                    if new_off <= u32::MAX as u64 {
                                        out.extend_from_slice(&insns[i + 2..st_pos]);
                                        out.push(Insn::Mem(op, align, new_off));
                                        report.memarg_folds += 1;
                                        changed = true;
                                        i = st_pos + 1;
                                        folded = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if folded {
                        continue;
                    }
                }
            }
        }

        // 11. BytecodeOpt.antt::dead_tail_strip_non_increasing:
        // Strip unreachable instructions immediately after `unreachable`, `br`, `br_table`, or `return`
        // up to the matching `else` (0x05) or `end` (0x0B) at the current block depth.
        if matches!(
            insns[i],
            Insn::Simple(0x00 | 0x0F) | Insn::U32(0x0C, _) | Insn::BrTable(_, _)
        ) {
            out.push(std::mem::replace(&mut insns[i], Insn::Simple(0x01)));
            i += 1;
            let mut depth = 0usize;
            while i < n {
                match insns[i] {
                    Insn::Block(_, _) => {
                        depth += 1;
                        report.dead_tail_insns_removed += 1;
                        changed = true;
                        i += 1;
                    }
                    Insn::Simple(0x05) if depth == 0 => break, // matching else
                    Insn::Simple(0x0B) => {
                        if depth == 0 {
                            break; // matching end
                        }
                        depth -= 1;
                        report.dead_tail_insns_removed += 1;
                        changed = true;
                        i += 1;
                    }
                    _ => {
                        report.dead_tail_insns_removed += 1;
                        changed = true;
                        i += 1;
                    }
                }
            }
            continue;
        }

        out.push(std::mem::replace(&mut insns[i], Insn::Simple(0x01)));
        i += 1;
    }

    *insns = out;
    changed
}

/// BytecodeOpt.antt::dead_store_overwrite_sound:
/// Intra-block dead local store elimination. Within any straight-line basic block
/// (bounded by control-flow or call instructions), if `local.set X` is overwritten
/// by a later `local.set X` or `local.tee X` with no intervening `local.get X`,
/// rewrite the dead `local.set X` to `drop` (which cascades with `dead_push_drop`
/// and `compact_dead_locals` on subsequent fixpoint iterations).
pub(super) fn is_cf_or_call_barrier(insn: &Insn) -> bool {
    matches!(
        insn,
        Insn::Block(_, _)
            | Insn::Simple(0x00 | 0x05 | 0x0B | 0x0F)
            | Insn::U32(0x0C | 0x0D | 0x10, _)
            | Insn::BrTable(_, _)
            | Insn::CallIndirect(_, _)
    )
}

pub(super) fn dead_store_elim_pass(insns: &mut [Insn], report: &mut OptReport) -> bool {
    let n = insns.len();
    let mut changed = false;
    let mut i = 0usize;
    while i < n {
        if let Insn::U32(0x21, x) = insns[i] {
            let mut j = i + 1;
            let mut overwritten = false;
            while j < n {
                if is_cf_or_call_barrier(&insns[j]) {
                    break;
                }
                match insns[j] {
                    Insn::U32(0x20, y) if y == x => break, // live read of x
                    Insn::U32(0x21 | 0x22, y) if y == x => {
                        overwritten = true;
                        break;
                    }
                    _ => {}
                }
                j += 1;
            }
            if overwritten {
                insns[i] = Insn::Simple(0x1A); // drop
                report.dead_stores_removed += 1;
                changed = true;
            }
        }
        i += 1;
    }
    changed
}

/// BytecodeOpt.antt::local_copy_chain_sound & local_const_prop_fold_non_increasing:
/// Intra-block local copy & constant propagation. Resets all tracked bindings at
/// control-flow/call barriers and invalidates dependent copies on any local mutation.
pub(super) fn const_insn_len(insn: &Insn) -> Option<usize> {
    match insn {
        Insn::I32Const(v) => Some(1 + sleb32_len(*v)),
        Insn::I64Const(v) => Some(1 + sleb64_len(*v)),
        Insn::F32Const(_) => Some(5),
        Insn::F64Const(_) => Some(9),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum ConstVal {
    I32(i32),
    I64(i64),
    F32([u8; 4]),
    F64([u8; 8]),
    V128([u8; 16]),
}

impl ConstVal {
    fn from_insn(insn: &Insn) -> Option<Self> {
        match *insn {
            Insn::I32Const(v) => Some(Self::I32(v)),
            Insn::I64Const(v) => Some(Self::I64(v)),
            Insn::F32Const(v) => Some(Self::F32(v)),
            Insn::F64Const(v) => Some(Self::F64(v)),
            Insn::V128Const(v) => Some(Self::V128(v)),
            _ => None,
        }
    }
    fn encoded_len(self) -> usize {
        match self {
            Self::I32(v) => 1 + sleb32_len(v),
            Self::I64(v) => 1 + sleb64_len(v),
            Self::F32(_) => 5,
            Self::F64(_) => 9,
            Self::V128(_) => 18,
        }
    }
    fn to_insn(self) -> Insn {
        match self {
            Self::I32(v) => Insn::I32Const(v),
            Self::I64(v) => Insn::I64Const(v),
            Self::F32(v) => Insn::F32Const(v),
            Self::F64(v) => Insn::F64Const(v),
            Self::V128(v) => Insn::V128Const(v),
        }
    }
}

pub(super) fn local_value_prop_pass(insns: &mut [Insn], report: &mut OptReport) -> bool {
    let n = insns.len();
    let mut known_const: HashMap<u32, ConstVal> = HashMap::new();
    let mut known_copy: HashMap<u32, u32> = HashMap::new();
    let mut changed = false;

    for i in 0..n {
        if is_cf_or_call_barrier(&insns[i]) {
            known_const.clear();
            known_copy.clear();
            continue;
        }
        match insns[i] {
            Insn::U32(0x20, x) => {
                // 1. Try constant propagation when non-size-increasing or directly foldable
                if let Some(&c) = known_const.get(&x) {
                    let c_len = c.encoded_len();
                    let get_len = 1 + uleb32_len(x);
                    let next_foldable = i + 1 < n
                        && matches!(
                            insns[i + 1],
                            Insn::Simple(0x45 | 0x50 | 0x8B | 0x8C | 0x91 | 0x99 | 0x9A | 0x9F | 0x1B)
                                | Insn::U32(0x0D, _)
                        );
                    let bin_const_foldable = i > 0
                        && i + 1 < n
                        && const_insn_len(&insns[i - 1]).is_some()
                        && matches!(
                            insns[i + 1],
                            Insn::Simple(
                                0x6A..=0x6C | 0x71..=0x74 | 0x76
                                | 0x7C..=0x7E | 0x83..=0x86 | 0x88
                                | 0x92..=0x95 | 0xA0..=0xA3
                            )
                        );
                    if c_len <= get_len || next_foldable || bin_const_foldable {
                        insns[i] = c.to_insn();
                        report.local_props += 1;
                        changed = true;
                        continue;
                    }
                }
                // 2. Try copy propagation when encoded length does not increase
                if let Some(&root) = known_copy.get(&x) {
                    if root != x && uleb32_len(root) <= uleb32_len(x) {
                        insns[i] = Insn::U32(0x20, root);
                        report.local_props += 1;
                        changed = true;
                    }
                }
            }
            Insn::U32(0x21 | 0x22, x) => {
                // Determine incoming value from immediately preceding pure producer (if any)
                let mut new_const: Option<ConstVal> = None;
                let mut new_copy: Option<u32> = None;
                let mut keep_existing = false;
                if i > 0 && !is_cf_or_call_barrier(&insns[i - 1]) {
                    if const_insn_len(&insns[i - 1]).is_some() {
                        new_const = ConstVal::from_insn(&insns[i - 1]);
                    } else if let Insn::U32(0x20, y) = insns[i - 1] {
                        if y == x {
                            keep_existing = true;
                        } else if let Some(&c) = known_const.get(&y) {
                            new_const = Some(c);
                        } else {
                            let root = known_copy.get(&y).copied().unwrap_or(y);
                            if root != x {
                                new_copy = Some(root);
                            }
                        }
                    }
                }
                if !keep_existing {
                    // Invalidate any local z whose copy target was x
                    known_copy.retain(|_, v| *v != x);
                    known_const.remove(&x);
                    known_copy.remove(&x);
                    if let Some(c) = new_const {
                        known_const.insert(x, c);
                    } else if let Some(r) = new_copy {
                        known_copy.insert(x, r);
                    }
                }
            }
            _ => {}
        }
    }
    changed
}

/// Whole-function write-only local elimination:
/// If a local `x` is never read (`local.get x`) anywhere in the function body,
/// every `local.set x` is rewritten to `drop` and every `local.tee x` is erased
/// (since the value remains on the stack), cascading into `dead_push_drop` and
/// `compact_dead_locals`.
pub(super) fn write_only_local_elim_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    let mut read_locals: HashSet<u32> = HashSet::new();
    let mut has_write = false;
    for insn in insns.iter() {
        match *insn {
            Insn::U32(0x20, x) => { read_locals.insert(x); }
            Insn::U32(0x21 | 0x22, _) => { has_write = true; }
            _ => {}
        }
    }
    if !has_write {
        return false;
    }
    let mut changed = false;
    let mut write_idx = 0usize;
    for read_idx in 0..insns.len() {
        match insns[read_idx] {
            Insn::U32(0x21, x) if !read_locals.contains(&x) => {
                insns[write_idx] = Insn::Simple(0x1A); // drop
                write_idx += 1;
                report.dead_stores_removed += 1;
                changed = true;
            }
            Insn::U32(0x22, x) if !read_locals.contains(&x) => {
                // tee without any reader leaves the value on the stack as a no-op
                report.dead_stores_removed += 1;
                changed = true;
            }
            _ => {
                if write_idx != read_idx {
                    insns.swap(write_idx, read_idx);
                }
                write_idx += 1;
            }
        }
    }
    if changed {
        insns.truncate(write_idx);
    }
    changed
}

/// BytecodeOpt.antt::const_pool_readonly_sound & const_pool_zero_init_sound:
/// Pools repeated constants into read-only locals (zero-initialized for free for exact +0.0)
/// whenever the exact encoded byte count strictly decreases.
pub(super) fn pool_constants(
    param_count: u32,
    locals: &mut Vec<(u32, u8)>,
    insns: &mut Vec<Insn>,
    report: &mut OptReport,
) {
    let mut counts: HashMap<ConstKey, usize> = HashMap::new();
    for insn in insns.iter() {
        if let Some(k) = insn.as_const_key() {
            *counts.entry(k).or_insert(0) += 1;
        }
    }

    // Track total declared locals to compute exact new local indices
    let mut next_local: u32 = param_count + locals.iter().map(|(c, _)| *c).sum::<u32>();

    // Collect potentially profitable constants, ordered by (valtype, estimated savings desc)
    // Grouping by valtype ensures newly added locals coalesce into minimal local-run headers!
    let mut candidates: Vec<(ConstKey, usize)> = counts
        .into_iter()
        .filter(|(k, cnt)| {
            let c_len = k.encoded_len();
            if c_len <= 2 {
                return false;
            }
            let get_len = 1 + uleb32_len(next_local);
            if k.is_exact_zero() {
                *cnt * c_len > *cnt * get_len + 2
            } else {
                *cnt * c_len > c_len + get_len + *cnt * get_len + 2
            }
        })
        .collect();

    if candidates.is_empty() {
        return;
    }

    // Sort by valtype first so same-type locals merge into a single (count, vt) run,
    // then by highest byte savings first.
    candidates.sort_by(|a, b| {
        a.0.valtype()
            .cmp(&b.0.valtype())
            .then_with(|| (b.1 * b.0.encoded_len()).cmp(&(a.1 * a.0.encoded_len())))
    });

    let mut pooled_map: HashMap<ConstKey, u32> = HashMap::new();
    let mut prologue: Vec<Insn> = Vec::new();

    for (key, cnt) in candidates {
        let vt = key.valtype();
        let c_len = key.encoded_len();
        let get_len = 1 + uleb32_len(next_local);
        let run_header_extra = match locals.last() {
            Some((_, last_vt)) if *last_vt == vt => 0,
            _ => 2,
        };
        let prologue_cost = if key.is_exact_zero() {
            0
        } else {
            c_len + get_len
        };
        let old_cost = cnt * c_len;
        let new_cost = run_header_extra + prologue_cost + cnt * get_len;
        if new_cost >= old_cost {
            continue;
        }

        let local_idx = next_local;
        next_local += 1;
        if let Some((last_cnt, last_vt)) = locals.last_mut() {
            if *last_vt == vt {
                *last_cnt += 1;
            } else {
                locals.push((1, vt));
            }
        } else {
            locals.push((1, vt));
        }

        if key.is_exact_zero() {
            report.zero_init_pooled += 1;
        } else {
            prologue.push(key.to_insn());
            prologue.push(Insn::U32(0x21, local_idx)); // local.set
        }
        report.consts_pooled += 1;
        pooled_map.insert(key, local_idx);
    }

    if pooled_map.is_empty() {
        return;
    }

    let mut new_insns = Vec::with_capacity(prologue.len() + insns.len());
    new_insns.extend(prologue);
    for insn in insns.drain(..) {
        if let Some(k) = insn.as_const_key() {
            if let Some(&lidx) = pooled_map.get(&k) {
                new_insns.push(Insn::U32(0x20, lidx)); // local.get
                continue;
            }
        }
        new_insns.push(insn);
    }
    *insns = new_insns;
}

/// Removes unreferenced non-parameter locals and compacts higher local indices downward.
pub(super) fn compact_dead_locals(
    param_count: u32,
    locals: &mut Vec<(u32, u8)>,
    insns: &mut [Insn],
    report: &mut OptReport,
) {
    let mut expanded: Vec<u8> = Vec::new();
    for (cnt, vt) in locals.iter() {
        for _ in 0..*cnt {
            expanded.push(*vt);
        }
    }
    if expanded.is_empty() {
        return;
    }

    let mut used: HashSet<u32> = HashSet::new();
    for insn in insns.iter() {
        if let Insn::U32(0x20 | 0x21 | 0x22, idx) = insn {
            used.insert(*idx);
        }
    }

    let mut remap: HashMap<u32, u32> = HashMap::new();
    for p in 0..param_count {
        remap.insert(p, p);
    }
    let mut kept_types: Vec<u8> = Vec::with_capacity(expanded.len());
    let mut next_idx = param_count;
    let mut removed = 0usize;

    for (offset, vt) in expanded.into_iter().enumerate() {
        let old_idx = param_count + offset as u32;
        if used.contains(&old_idx) {
            remap.insert(old_idx, next_idx);
            kept_types.push(vt);
            next_idx += 1;
        } else {
            removed += 1;
        }
    }

    if removed == 0 {
        return;
    }

    report.dead_locals_removed += removed;
    for insn in insns.iter_mut() {
        if let Insn::U32(0x20 | 0x21 | 0x22, idx) = insn {
            if let Some(&mapped) = remap.get(idx) {
                *idx = mapped;
            }
        }
    }

    // Re-encode coalesced local runs
    let mut new_runs: Vec<(u32, u8)> = Vec::new();
    for vt in kept_types {
        if let Some((cnt, last_vt)) = new_runs.last_mut() {
            if *last_vt == vt {
                *cnt += 1;
                continue;
            }
        }
        new_runs.push((1, vt));
    }
    *locals = new_runs;
}


/// Theorem-backed WebAssembly SIMD128 optimization pass (`SimdVector.antt`).
/// Performs only bit-exact, cross-engine deterministic rewrites:
/// - `v128.not(v128.not(x))` -> `x` (`v128_not_not_zero`/`one`)
/// - `v128.const` folding for `not`, `and`, `or`, `xor`, `andnot`, `bitselect`
/// - Bitwise identities (`| 0`, `^ 0`, `& ~0`, `andnot 0`, `^ ~0 -> not`)
/// - Self-idempotence / cancellation (`local.get X; local.get X; and/or/xor`)
/// - Exact IEEE-754 sign-bit involution & idempotence on `f32x4` / `f64x2` (`neg`/`abs`)
/// - `extract_lane(splat(x), i)` -> `x` (`simd_extract_splat_sound`)
/// - Identity `i8x16.shuffle([0..15])` / `([16..31])` on duplicate local
pub(super) fn simd_rewrite_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    const ALL_ZERO: [u8; 16] = [0u8; 16];
    const ALL_ONES: [u8; 16] = [0xFFu8; 16];

    let is_id_shuffle = |lanes: &[u8; 16]| -> bool {
        (0..16).all(|k| lanes[k] == k as u8) || (0..16).all(|k| lanes[k] == (16 + k) as u8)
    };
    let fold_f32x4_sign = |mut b: [u8; 16], sub: u32| -> [u8; 16] {
        for lane in 0..4 {
            let msb = lane * 4 + 3;
            match sub {
                160 => b[msb] &= 0x7F, // f32x4.abs
                161 => b[msb] ^= 0x80, // f32x4.neg
                _ => {}
            }
        }
        b
    };
    let fold_f64x2_sign = |mut b: [u8; 16], sub: u32| -> [u8; 16] {
        for lane in 0..2 {
            let msb = lane * 8 + 7;
            match sub {
                224 => b[msb] &= 0x7F, // f64x2.abs
                225 => b[msb] ^= 0x80, // f64x2.neg
                _ => {}
            }
        }
        b
    };

    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut changed = false;
    let mut i = 0usize;

    while i < insns.len() {
        // 1. Ternary `v128.const a; v128.const b; v128.const c; v128.bitselect`
        if i + 3 < insns.len() {
            if let (
                Insn::V128Const(a),
                Insn::V128Const(b),
                Insn::V128Const(c),
                Insn::SimdOp(82),
            ) = (&insns[i], &insns[i + 1], &insns[i + 2], &insns[i + 3])
            {
                let mut r = [0u8; 16];
                for k in 0..16 {
                    r[k] = (a[k] & c[k]) | (b[k] & !c[k]);
                }
                out.push(Insn::V128Const(r));
                report.simd_const_folds += 1;
                changed = true;
                i += 4;
                continue;
            }
        }

        // 2. Binary `v128.const a; v128.const b; v128.{and,andnot,or,xor}`
        if i + 2 < insns.len() {
            if let (Insn::V128Const(a), Insn::V128Const(b), Insn::SimdOp(sub @ 78..=81)) =
                (&insns[i], &insns[i + 1], &insns[i + 2])
            {
                let mut r = [0u8; 16];
                for k in 0..16 {
                    r[k] = match *sub {
                        78 => a[k] & b[k],   // v128.and
                        79 => a[k] & !b[k],  // v128.andnot
                        80 => a[k] | b[k],   // v128.or
                        81 => a[k] ^ b[k],   // v128.xor
                        _ => unreachable!(),
                    };
                }
                out.push(Insn::V128Const(r));
                report.simd_const_folds += 1;
                changed = true;
                i += 3;
                continue;
            }

            // 3. Self-idempotence / self-cancellation: `local.get X; local.get X; v128.{and,or,xor}`
            if let (
                Insn::U32(0x20, x1),
                Insn::U32(0x20, x2),
                Insn::SimdOp(sub @ (78 | 80 | 81)),
            ) = (&insns[i], &insns[i + 1], &insns[i + 2])
            {
                if x1 == x2 {
                    match *sub {
                        78 | 80 => out.push(Insn::U32(0x20, *x1)),
                        81 => out.push(Insn::V128Const(ALL_ZERO)),
                        _ => unreachable!(),
                    }
                    report.simd_logic_opts += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
            }

            // 4. Identity `i8x16.shuffle([0..15] | [16..31])` on duplicate local
            if let (Insn::U32(0x20, x1), Insn::U32(0x20, x2), Insn::SimdShuffle(lanes)) =
                (&insns[i], &insns[i + 1], &insns[i + 2])
            {
                if x1 == x2 && is_id_shuffle(lanes) {
                    out.push(Insn::U32(0x20, *x1));
                    report.simd_shuffle_elims += 1;
                    changed = true;
                    i += 3;
                    continue;
                }
            }
        }

        // 5. Two-instruction SIMD patterns
        if i + 1 < insns.len() {
            // `v128.const(a); v128.not` -> `v128.const(!a)`
            if let (Insn::V128Const(a), Insn::SimdOp(77)) = (&insns[i], &insns[i + 1]) {
                let mut r = [0u8; 16];
                for k in 0..16 {
                    r[k] = !a[k];
                }
                out.push(Insn::V128Const(r));
                report.simd_const_folds += 1;
                changed = true;
                i += 2;
                continue;
            }

            // `v128.not; v128.not` -> nothing
            if let (Insn::SimdOp(77), Insn::SimdOp(77)) = (&insns[i], &insns[i + 1]) {
                report.simd_logic_opts += 1;
                changed = true;
                i += 2;
                continue;
            }

            // Bitwise right identities & xor-all-ones -> not
            if let (Insn::V128Const(c), Insn::SimdOp(sub @ 78..=81)) = (&insns[i], &insns[i + 1]) {
                let is_ident = (*sub == 78 && *c == ALL_ONES)
                    || ((*sub == 79 || *sub == 80 || *sub == 81) && *c == ALL_ZERO);
                if is_ident {
                    report.simd_ident_elims += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
                if *sub == 81 && *c == ALL_ONES {
                    out.push(Insn::SimdOp(77)); // v128.not (saves 18 bytes)
                    report.simd_logic_opts += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }

            // Exact IEEE-754 sign-bit involution & idempotence on `f32x4` / `f64x2`
            if let (Insn::SimdOp(a), Insn::SimdOp(b)) = (&insns[i], &insns[i + 1]) {
                match (*a, *b) {
                    (161, 161) | (225, 225) => {
                        report.simd_sign_opts += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    (160, 160) | (161, 160) => {
                        out.push(Insn::SimdOp(160));
                        report.simd_sign_opts += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    (224, 224) | (225, 224) => {
                        out.push(Insn::SimdOp(224));
                        report.simd_sign_opts += 1;
                        changed = true;
                        i += 2;
                        continue;
                    }
                    _ => {}
                }
            }

            // `v128.const(a); f32x4.{abs,neg} / f64x2.{abs,neg}` -> bitwise exact constant fold
            if let (Insn::V128Const(a), Insn::SimdOp(sub @ (160 | 161))) =
                (&insns[i], &insns[i + 1])
            {
                out.push(Insn::V128Const(fold_f32x4_sign(*a, *sub)));
                report.simd_sign_opts += 1;
                changed = true;
                i += 2;
                continue;
            }
            if let (Insn::V128Const(a), Insn::SimdOp(sub @ (224 | 225))) =
                (&insns[i], &insns[i + 1])
            {
                out.push(Insn::V128Const(fold_f64x2_sign(*a, *sub)));
                report.simd_sign_opts += 1;
                changed = true;
                i += 2;
                continue;
            }

            // `extract_lane(splat(x), i)` -> `x` (`SimdVector.antt::simd_extract_splat_sound`)
            if let (Insn::SimdOp(splat), Insn::SimdLane(ext, _)) = (&insns[i], &insns[i + 1]) {
                let matched = matches!(
                    (*splat, *ext),
                    (17, 27) | (18, 29) | (19, 31) | (20, 33)
                );
                if matched {
                    report.simd_splat_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }

        out.push(std::mem::replace(&mut insns[i], Insn::Simple(0x01)));
        i += 1;
    }

    *insns = out;
    changed
}

/// Shrink any remaining singleton `v128.const 0` (18 bytes) to `i32.const 0; i32x4.splat` (4 bytes)
/// after constant pooling (`SimdVector.antt::v128_zero_splat_shrinks`).
pub(super) fn shrink_singleton_v128_zeros(insns: &mut Vec<Insn>, report: &mut OptReport) {
    const ALL_ZERO: [u8; 16] = [0u8; 16];
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    for insn in insns.drain(..) {
        if let Insn::V128Const(b) = insn {
            if b == ALL_ZERO {
                out.push(Insn::I32Const(0));
                out.push(Insn::SimdOp(17)); // i32x4.splat
                report.simd_splat_folds += 1;
                continue;
            }
            out.push(Insn::V128Const(b));
        } else {
            out.push(insn);
        }
    }
    *insns = out;
}

/// Eliminates empty-blocktype `block ... end` wrappers that have zero internal branches
/// targeting their depth, decrementing escaping branch depths (`BytecodeOpt.antt::unwrap_escape_depth_sound`).
pub(super) fn unused_block_elim_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    let n = insns.len();
    let mut out: Vec<Insn> = Vec::with_capacity(n);
    let mut changed = false;
    let mut i = 0usize;

    while i < n {
        if let Insn::Block(0x02, bt) = &insns[i] {
            if bt.len() == 1 && bt[0] == 0x40 {
                // Find matching end and check if any branch targets this block (depth == current nesting)
                let mut depth = 0usize;
                let mut end_idx: Option<usize> = None;
                let mut targeted = false;
                for j in (i + 1)..n {
                    match &insns[j] {
                        Insn::Block(_, _) => depth += 1,
                        Insn::Simple(0x0B) => {
                            if depth == 0 {
                                end_idx = Some(j);
                                break;
                            }
                            depth -= 1;
                        }
                        Insn::U32(0x0C | 0x0D, d) => {
                            if *d as usize == depth {
                                targeted = true;
                                break;
                            }
                        }
                        Insn::BrTable(targets, def) => {
                            if *def as usize == depth || targets.iter().any(|&t| t as usize == depth) {
                                targeted = true;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(end) = end_idx {
                    if !targeted {
                        push_unwrapped_arm(&mut insns[i + 1..end], &mut out);
                        report.unused_blocks_removed += 1;
                        changed = true;
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        out.push(std::mem::replace(&mut insns[i], Insn::Simple(0x01)));
        i += 1;
    }

    *insns = out;
    changed
}

fn local_runs_encoded_len(runs: &[(u32, u8)]) -> usize {
    let mut total = uleb32_len(runs.len() as u32);
    for (cnt, _) in runs {
        total += uleb32_len(*cnt) + 1;
    }
    total
}

/// Frequency-ordered bijective permutation of non-parameter locals
/// (`BytecodeOpt.antt::hot_local_renumber_non_increasing`).
/// Assigns the hottest locals to low 1-byte ULEB128 indices (< 128), applying
/// the permutation only when total encoded bytes (run headers + accesses) strictly decrease.
pub(super) fn hot_local_renumber(
    param_count: u32,
    locals: &mut Vec<(u32, u8)>,
    insns: &mut [Insn],
    report: &mut OptReport,
) {
    let mut expanded: Vec<u8> = Vec::new();
    for (cnt, vt) in locals.iter() {
        for _ in 0..*cnt {
            expanded.push(*vt);
        }
    }
    if expanded.len() <= 1 || (param_count as usize + expanded.len()) <= 128 {
        return;
    }

    let mut freq: Vec<usize> = vec![0; expanded.len()];
    for insn in insns.iter() {
        if let Insn::U32(0x20 | 0x21 | 0x22, idx) = insn {
            if *idx >= param_count {
                let off = (*idx - param_count) as usize;
                if off < freq.len() {
                    freq[off] += 1;
                }
            }
        }
    }

    let old_cost = local_runs_encoded_len(locals)
        + freq
            .iter()
            .enumerate()
            .map(|(off, &c)| c * uleb32_len(param_count + off as u32))
            .sum::<usize>();

    let mut order: Vec<usize> = (0..expanded.len()).collect();
    order.sort_by(|&a, &b| {
        freq[b]
            .cmp(&freq[a])
            .then_with(|| expanded[a].cmp(&expanded[b]))
            .then_with(|| a.cmp(&b))
    });
    // Within each ULEB128 width bucket (<128, <16384, >=16384), group by valtype
    // so local-run headers collapse without changing any access instruction's byte width.
    let mut bucket_start = 0usize;
    let total = order.len();
    while bucket_start < total {
        let w = uleb32_len(param_count + bucket_start as u32);
        let mut bucket_end = bucket_start + 1;
        while bucket_end < total && uleb32_len(param_count + bucket_end as u32) == w {
            bucket_end += 1;
        }
        order[bucket_start..bucket_end].sort_by(|&a, &b| {
            expanded[a]
                .cmp(&expanded[b])
                .then_with(|| freq[b].cmp(&freq[a]))
                .then_with(|| a.cmp(&b))
        });
        bucket_start = bucket_end;
    }

    let mut remap: Vec<u32> = vec![0; expanded.len()];
    let mut new_runs: Vec<(u32, u8)> = Vec::new();
    let mut new_access_cost = 0usize;
    for (rank, &old_off) in order.iter().enumerate() {
        let new_idx = param_count + rank as u32;
        remap[old_off] = new_idx;
        new_access_cost += freq[old_off] * uleb32_len(new_idx);
        let vt = expanded[old_off];
        if let Some((cnt, last_vt)) = new_runs.last_mut() {
            if *last_vt == vt {
                *cnt += 1;
                continue;
            }
        }
        new_runs.push((1, vt));
    }

    let new_cost = local_runs_encoded_len(&new_runs) + new_access_cost;
    if new_cost >= old_cost {
        return;
    }

    for insn in insns.iter_mut() {
        if let Insn::U32(0x20 | 0x21 | 0x22, idx) = insn {
            if *idx >= param_count {
                let off = (*idx - param_count) as usize;
                if off < remap.len() {
                    *idx = remap[off];
                }
            }
        }
    }
    let moved = order
        .iter()
        .enumerate()
        .filter(|&(rank, &old_off)| rank != old_off)
        .count();
    *locals = new_runs;
    report.locals_renumbered += moved;
    report.renumber_bytes_saved += old_cost - new_cost;
}

/// Canonicalizes `f32.const -c; f32.add` to `f32.const +c; f32.sub` (and `f64`)
/// whenever `+c` also exists in the same function, so `pool_constants` shares a single local.

fn f32_nearest_even(v: f32) -> f32 {
    let f = v.floor();
    let diff = v - f;
    if diff < 0.5 {
        f
    } else if diff > 0.5 {
        f + 1.0
    } else if (f % 2.0) == 0.0 {
        f
    } else {
        f + 1.0
    }
}

fn f64_nearest_even(v: f64) -> f64 {
    let f = v.floor();
    let diff = v - f;
    if diff < 0.5 {
        f
    } else if diff > 0.5 {
        f + 1.0
    } else if (f % 2.0) == 0.0 {
        f
    } else {
        f + 1.0
    }
}

pub(super) fn canonicalize_neg_fp_adds(insns: &mut [Insn], report: &mut OptReport) {
    let mut pos_f32: HashSet<u32> = HashSet::new();
    let mut pos_f64: HashSet<u64> = HashSet::new();
    for insn in insns.iter() {
        match insn {
            Insn::F32Const(b) => {
                let bits = u32::from_le_bytes(*b);
                if (bits & 0x8000_0000) == 0 {
                    pos_f32.insert(bits);
                }
            }
            Insn::F64Const(b) => {
                let bits = u64::from_le_bytes(*b);
                if (bits & 0x8000_0000_0000_0000) == 0 {
                    pos_f64.insert(bits);
                }
            }
            _ => {}
        }
    }
    if pos_f32.is_empty() && pos_f64.is_empty() {
        return;
    }
    for i in 0..insns.len().saturating_sub(1) {
        match (&insns[i], &insns[i + 1]) {
            (Insn::F32Const(b), Insn::Simple(op @ (0x92 | 0x93))) => {
                let bits = u32::from_le_bytes(*b);
                if (bits & 0x8000_0000) != 0 {
                    let abs_bits = bits & 0x7FFF_FFFF;
                    if pos_f32.contains(&abs_bits) {
                        let new_op = if *op == 0x92 { 0x93 } else { 0x92 };
                        insns[i] = Insn::F32Const(abs_bits.to_le_bytes());
                        insns[i + 1] = Insn::Simple(new_op);
                        report.float_sign_opts += 1;
                    }
                }
            }
            (Insn::F64Const(b), Insn::Simple(op @ (0xA0 | 0xA1))) => {
                let bits = u64::from_le_bytes(*b);
                if (bits & 0x8000_0000_0000_0000) != 0 {
                    let abs_bits = bits & 0x7FFF_FFFF_FFFF_FFFF;
                    if pos_f64.contains(&abs_bits) {
                        let new_op = if *op == 0xA0 { 0xA1 } else { 0xA0 };
                        insns[i] = Insn::F64Const(abs_bits.to_le_bytes());
                        insns[i + 1] = Insn::Simple(new_op);
                        report.float_sign_opts += 1;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Wave 6 (`BytecodeOpt.antt` §16):
/// - Strips redundant `br 0` immediately before the closing `end` of a `block` (never a `loop`).
/// - Strips redundant `return` immediately before the function's final `end`.
pub(super) fn tail_branch_cleanup_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    let mut stack: Vec<u8> = Vec::new(); // enclosing block opcode (0x02, 0x03, 0x04)
    let mut changed = false;
    let n = insns.len();
    let mut write_idx = 0usize;

    for read_idx in 0..n {
        match insns[read_idx] {
            Insn::Block(op, _) => {
                stack.push(op);
            }
            Insn::Simple(0x0B) => {
                // If previous emitted instruction was `br 0` and top of stack is `block` (0x02) or `if` (0x04), drop it
                if matches!(stack.last(), Some(0x02 | 0x04))
                    && write_idx > 0
                    && matches!(insns[write_idx - 1], Insn::U32(0x0C, 0))
                {
                    write_idx -= 1;
                    report.cf_folds += 1;
                    changed = true;
                } else if stack.is_empty()
                    && read_idx + 1 == n
                    && write_idx > 0
                    && matches!(insns[write_idx - 1], Insn::Simple(0x0F))
                {
                    // Final `return; end` at function exit
                    write_idx -= 1;
                    report.cf_folds += 1;
                    changed = true;
                }
                stack.pop();
            }
            _ => {}
        }
        if write_idx != read_idx {
            insns.swap(write_idx, read_idx);
        }
        write_idx += 1;
    }

    if changed {
        insns.truncate(write_idx);
    }
    changed
}

/// Wave 7 (`BytecodeOpt.antt` §17):
/// - `if (bt) <A> else <empty> end` -> `if (bt) <A> end`
/// - `if (0x40) <empty> else <B> end` -> `i32.eqz; if (0x40) <B> end`
pub(super) fn if_empty_arm_cleanup_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    let mut changed = false;
    let mut i = 0usize;
    while i < insns.len() {
        if let Insn::Block(0x04, ref bt) = insns[i] {
            let mut depth = 1usize;
            let mut else_pos: Option<usize> = None;
            let mut end_pos: Option<usize> = None;
            for j in (i + 1)..insns.len() {
                match insns[j] {
                    Insn::Block(_, _) => depth += 1,
                    Insn::Simple(0x05) if depth == 1 => else_pos = Some(j),
                    Insn::Simple(0x0B) => {
                        depth -= 1;
                        if depth == 0 {
                            end_pos = Some(j);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let (Some(ep), Some(endp)) = (else_pos, end_pos) {
                if ep + 1 == endp {
                    // Empty `else` arm: remove `0x05`
                    insns.remove(ep);
                    report.cf_folds += 1;
                    changed = true;
                    continue;
                } else if bt.as_slice() == [0x40] && ep == i + 1 {
                    // Empty `then` arm with void blocktype: `if {} else B end` -> `eqz; if B end`
                    insns.remove(ep);
                    insns.insert(i, Insn::Simple(0x45));
                    report.cf_folds += 1;
                    changed = true;
                    i += 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    changed
}

/// Wave 7 (`BytecodeOpt.antt` §17):
/// Drops pure unary/binary instructions whose value is immediately discarded by `drop`.
pub(super) fn pure_drop_cleanup_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    fn is_pure_val(op: &Insn) -> bool {
        matches!(
            op,
            Insn::I32Const(_)
                | Insn::I64Const(_)
                | Insn::F32Const(_)
                | Insn::F64Const(_)
                | Insn::U32(0x20, _)
                | Insn::U32(0x23, _)
        )
    }
    fn is_pure_unop(op: &Insn) -> bool {
        matches!(
            op,
            Insn::Simple(
                0x45 | 0x50 | 0x67..=0x69 | 0x79..=0x7B | 0x8B..=0x91 | 0x99..=0x9F
                    | 0xA7 | 0xAC | 0xAD | 0xB2..=0xBF | 0xC0..=0xC4
            )
        )
    }
    fn is_pure_binop(op: &Insn) -> bool {
        matches!(
            op,
            Insn::Simple(
                0x46..=0x4F | 0x51..=0x66 | 0x6A..=0x6C | 0x71..=0x78 | 0x7C..=0x7E
                    | 0x83..=0x8A | 0x92..=0x98 | 0xA0..=0xA6
            )
        )
    }

    let mut changed = false;
    let mut i = 0usize;
    while i < insns.len() {
        // `<pure_val>; <pure_val>; <pure_binop>; drop` -> nothing
        if i + 3 < insns.len()
            && is_pure_val(&insns[i])
            && is_pure_val(&insns[i + 1])
            && is_pure_binop(&insns[i + 2])
            && matches!(insns[i + 3], Insn::Simple(0x1A))
        {
            insns.drain(i..i + 4);
            report.dead_stores_removed += 1;
            changed = true;
            i = i.saturating_sub(2);
            continue;
        }
        // `<pure_val>; <pure_unop>; drop` -> nothing
        if i + 2 < insns.len()
            && is_pure_val(&insns[i])
            && is_pure_unop(&insns[i + 1])
            && matches!(insns[i + 2], Insn::Simple(0x1A))
        {
            insns.drain(i..i + 3);
            report.dead_stores_removed += 1;
            changed = true;
            i = i.saturating_sub(2);
            continue;
        }
        i += 1;
    }
    changed
}

/// Wave 9 (`BytecodeOpt.antt` §19):
/// Boolean normalization & redundant comparison elimination:
/// - `i32.const 0; i32.eq` -> `i32.eqz` (-2 B, -1 op)
/// - `i32.const 0; i32.ne; (br_if | if | select)` -> `(br_if | if | select)` (-3 B, -2 ops)
/// - `<bool_prod>; i32.const 0; i32.ne` -> `<bool_prod>` (-3 B, -2 ops)
/// - `<bool_prod>; i32.eqz; i32.eqz` -> `<bool_prod>` (-2 B, -2 ops)
pub(super) fn bool_norm_cleanup_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    fn is_bool_prod(op: &Insn) -> bool {
        matches!(
            op,
            Insn::Simple(0x45 | 0x50 | 0x46..=0x4F | 0x51..=0x5A | 0x5B..=0x60 | 0x61..=0x66)
        )
    }

    let mut changed = false;
    let mut i = 0usize;
    while i < insns.len() {
        // `i32.const 0; i32.ne; (br_if | if | select)` -> `(br_if | if | select)`
        if i + 2 < insns.len()
            && matches!(insns[i], Insn::I32Const(0))
            && matches!(insns[i + 1], Insn::Simple(0x47))
            && matches!(
                insns[i + 2],
                Insn::U32(0x0D, _) | Insn::Block(0x04, _) | Insn::Simple(0x1B)
            )
        {
            insns.drain(i..i + 2);
            report.eqz_rewrites += 1;
            changed = true;
            i = i.saturating_sub(1);
            continue;
        }
        // `<bool_prod>; i32.const 0; i32.ne` -> `<bool_prod>`
        if i + 2 < insns.len()
            && is_bool_prod(&insns[i])
            && matches!(insns[i + 1], Insn::I32Const(0))
            && matches!(insns[i + 2], Insn::Simple(0x47))
        {
            insns.drain(i + 1..i + 3);
            report.eqz_rewrites += 1;
            changed = true;
            continue;
        }
        // `<bool_prod>; i32.eqz; i32.eqz` -> `<bool_prod>`
        if i + 2 < insns.len()
            && is_bool_prod(&insns[i])
            && matches!(insns[i + 1], Insn::Simple(0x45))
            && matches!(insns[i + 2], Insn::Simple(0x45))
        {
            insns.drain(i + 1..i + 3);
            report.eqz_rewrites += 1;
            changed = true;
            continue;
        }
        // `i32.const 0; i32.eq` -> `i32.eqz`
        if i + 1 < insns.len()
            && matches!(insns[i], Insn::I32Const(0))
            && matches!(insns[i + 1], Insn::Simple(0x46))
        {
            insns[i] = Insn::Simple(0x45);
            insns.remove(i + 1);
            report.eqz_rewrites += 1;
            changed = true;
            continue;
        }
        i += 1;
    }
    changed
}

/// Bit-exact branchless clamp lowering: rewrites 1-arm void-`if` single-local
/// assignments guarded by a pure comparison into `select` + `local.tee`:
///
/// 1. Negated comparison (eliminates `i32.eqz`, `if`, `end`, trailing `local.get`):
///    `local.get X; <rhs>; <cmp>; i32.eqz; if(void); <then>; local.set X; end; local.get X`
///    -> `local.get X; <then>; local.get X; <rhs>; <cmp>; select; local.tee X`
///    (-2 B, -2 ops, -1 branch; NaN-safe for IEEE-754 `f32`/`f64`!)
///
/// 2. Direct comparison with `local.get X` prefix:
///    `local.get X; <rhs>; <cmp>; if(void); <then>; local.set X; end; local.get X`
///    -> `<then>; local.get X; local.get X; <rhs>; <cmp>; select; local.tee X`
///    (-2 B, -1 op, -1 branch; exact for all i32/i64/f32/f64 values including NaN)
///
/// 3. Direct comparison with `local.tee X` prefix:
///    `local.tee X; <rhs>; <cmp>; if(void); <then>; local.set X; end; local.get X`
///    -> `local.set X; <then>; local.get X; local.get X; <rhs>; <cmp>; select; local.tee X`
///    (0 B, 0 ops, -1 branch; eliminates conditional branch in hot loops)
pub(super) fn if_clamp_to_select_pass(insns: &mut Vec<Insn>, report: &mut OptReport) -> bool {
    #[inline]
    fn copy_pure_val(op: &Insn) -> Option<Insn> {
        match *op {
            Insn::I32Const(v) => Some(Insn::I32Const(v)),
            Insn::I64Const(v) => Some(Insn::I64Const(v)),
            Insn::F32Const(b) => Some(Insn::F32Const(b)),
            Insn::F64Const(b) => Some(Insn::F64Const(b)),
            Insn::U32(0x20, idx) => Some(Insn::U32(0x20, idx)),
            _ => None,
        }
    }

    #[inline]
    fn is_pure_cmp(op: &Insn) -> Option<u8> {
        match *op {
            Insn::Simple(b @ (0x46..=0x4F | 0x51..=0x5A | 0x5B..=0x60 | 0x61..=0x66)) => Some(b),
            _ => None,
        }
    }

    let mut changed = false;
    let mut i = 0usize;
    while i + 7 < insns.len() {
        // Rule 1: `local.get X; <rhs>; <cmp>; i32.eqz; if(void); <then>; local.set X; end; local.get X`
        if i + 8 < insns.len() {
            if let (
                Insn::U32(0x20, x0),
                Some(rhs),
                Some(cmp),
                Insn::Simple(0x45),
                Insn::Block(0x04, bt),
                Some(then_val),
                Insn::U32(0x21, x1),
                Insn::Simple(0x0B),
                Insn::U32(0x20, x2),
            ) = (
                &insns[i],
                copy_pure_val(&insns[i + 1]),
                is_pure_cmp(&insns[i + 2]),
                &insns[i + 3],
                &insns[i + 4],
                copy_pure_val(&insns[i + 5]),
                &insns[i + 6],
                &insns[i + 7],
                &insns[i + 8],
            ) {
                if bt.as_slice() == [0x40] && *x0 == *x1 && *x1 == *x2 {
                    let x = *x0;
                    insns[i] = Insn::U32(0x20, x);
                    insns[i + 1] = then_val;
                    insns[i + 2] = Insn::U32(0x20, x);
                    insns[i + 3] = rhs;
                    insns[i + 4] = Insn::Simple(cmp);
                    insns[i + 5] = Insn::Simple(0x1B); // select
                    insns[i + 6] = Insn::U32(0x22, x); // local.tee X
                    insns.drain(i + 7..i + 9);
                    report.if_clamps_to_select += 1;
                    changed = true;
                    continue;
                }
            }
        }

        // Rule 2: `local.get X; <rhs>; <cmp>; if(void); <then>; local.set X; end; local.get X`
        if let (
            Insn::U32(0x20, x0),
            Some(rhs),
            Some(cmp),
            Insn::Block(0x04, bt),
            Some(then_val),
            Insn::U32(0x21, x1),
            Insn::Simple(0x0B),
            Insn::U32(0x20, x2),
        ) = (
            &insns[i],
            copy_pure_val(&insns[i + 1]),
            is_pure_cmp(&insns[i + 2]),
            &insns[i + 3],
            copy_pure_val(&insns[i + 4]),
            &insns[i + 5],
            &insns[i + 6],
            &insns[i + 7],
        ) {
            if bt.as_slice() == [0x40] && *x0 == *x1 && *x1 == *x2 {
                let x = *x0;
                insns[i] = then_val;
                insns[i + 1] = Insn::U32(0x20, x);
                insns[i + 2] = Insn::U32(0x20, x);
                insns[i + 3] = rhs;
                insns[i + 4] = Insn::Simple(cmp);
                insns[i + 5] = Insn::Simple(0x1B); // select
                insns[i + 6] = Insn::U32(0x22, x); // local.tee X
                insns.remove(i + 7);
                report.if_clamps_to_select += 1;
                changed = true;
                continue;
            }
        }

        // Rule 3: `local.tee X; <rhs>; <cmp>; if(void); <then>; local.set X; end; local.get X`
        if let (
            Insn::U32(0x22, x0),
            Some(rhs),
            Some(cmp),
            Insn::Block(0x04, bt),
            Some(then_val),
            Insn::U32(0x21, x1),
            Insn::Simple(0x0B),
            Insn::U32(0x20, x2),
        ) = (
            &insns[i],
            copy_pure_val(&insns[i + 1]),
            is_pure_cmp(&insns[i + 2]),
            &insns[i + 3],
            copy_pure_val(&insns[i + 4]),
            &insns[i + 5],
            &insns[i + 6],
            &insns[i + 7],
        ) {
            if bt.as_slice() == [0x40] && *x0 == *x1 && *x1 == *x2 {
                let x = *x0;
                insns[i] = Insn::U32(0x21, x); // local.set X
                insns[i + 1] = then_val;
                insns[i + 2] = Insn::U32(0x20, x);
                insns[i + 3] = Insn::U32(0x20, x);
                insns[i + 4] = rhs;
                insns[i + 5] = Insn::Simple(cmp);
                insns[i + 6] = Insn::Simple(0x1B); // select
                insns[i + 7] = Insn::U32(0x22, x); // local.tee X
                report.if_clamps_to_select += 1;
                changed = true;
                continue;
            }
        }

        i += 1;
    }
    changed
}

/// Rewrites `f32.div` by a sound write-once top-level constant `f32` local `L`
/// to `f32.mul` by `1.0 / c` **in place** (0 extra locals, 0 extra bytes) when:
///   1. `L >= param_count` (not a function parameter)
///   2. `L` is written exactly once at top level (`depth == 0`) with `f32.const c; local.set L`
///   3. `L` is never read before that write
///   4. **100%** of reads of `L` (`local.get L`) are immediately followed by `f32.div`
///   5. Either `c` is an exact normal IEEE-754 power of two (always bit-exact, `exp` in `1..=253`),
///      or `allow_f32_recip == true` and `1.0f32 / c` is finite & non-zero.
pub(super) fn fdiv_const_local_recip_pass(
    param_count: u32,
    insns: &mut [Insn],
    allow_f32_recip: bool,
    report: &mut OptReport,
) -> bool {
    let mut depth = 0usize;
    let mut writes: HashMap<u32, usize> = HashMap::new();
    let mut read_before_write: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut init_site: HashMap<u32, (usize, f32)> = HashMap::new();
    let mut total_reads: HashMap<u32, usize> = HashMap::new();
    let mut div_reads: HashMap<u32, usize> = HashMap::new();

    for i in 0..insns.len() {
        match insns[i] {
            Insn::Block(_, _) => depth += 1,
            Insn::Simple(0x0b) => depth = depth.saturating_sub(1),
            Insn::U32(0x20, lidx) => {
                if !writes.contains_key(&lidx) {
                    read_before_write.insert(lidx);
                }
                *total_reads.entry(lidx).or_insert(0) += 1;
                if i + 1 < insns.len() && matches!(insns[i + 1], Insn::Simple(0x95)) {
                    *div_reads.entry(lidx).or_insert(0) += 1;
                }
            }
            Insn::U32(0x21, lidx) => {
                *writes.entry(lidx).or_insert(0) += 1;
                if lidx >= param_count
                    && depth == 0
                    && !read_before_write.contains(&lidx)
                    && i > 0
                {
                    if let Insn::F32Const(bytes) = insns[i - 1] {
                        init_site.insert(lidx, (i - 1, f32::from_le_bytes(bytes)));
                    }
                }
            }
            Insn::U32(0x22, lidx) => {
                *writes.entry(lidx).or_insert(0) += 1;
            }
            _ => {}
        }
    }

    let mut rewrite_locals: HashMap<u32, f32> = HashMap::new();
    for (&lidx, &(const_pos, val)) in &init_site {
        if writes.get(&lidx).copied().unwrap_or(0) != 1 {
            continue;
        }
        if read_before_write.contains(&lidx) {
            continue;
        }
        let tread = total_reads.get(&lidx).copied().unwrap_or(0);
        let dread = div_reads.get(&lidx).copied().unwrap_or(0);
        if tread == 0 || tread != dread {
            continue;
        }
        if !val.is_finite() || val == 0.0 {
            continue;
        }
        let bits = val.to_bits();
        let mantissa = bits & 0x007f_ffff;
        let exp = (bits >> 23) & 0xff;
        let is_exact_pow2 = mantissa == 0 && (1..=253).contains(&exp);
        if !is_exact_pow2 && !allow_f32_recip {
            continue;
        }
        let recip = 1.0f32 / val;
        if !recip.is_finite() || recip == 0.0 {
            continue;
        }
        insns[const_pos] = Insn::F32Const(recip.to_le_bytes());
        rewrite_locals.insert(lidx, recip);
    }

    if rewrite_locals.is_empty() {
        return false;
    }

    let mut changed = false;
    for i in 0..insns.len().saturating_sub(1) {
        if let Insn::U32(0x20, lidx) = insns[i] {
            if rewrite_locals.contains_key(&lidx) && matches!(insns[i + 1], Insn::Simple(0x95)) {
                insns[i + 1] = Insn::Simple(0x94); // f32.mul
                report.fdiv_const_local_opts += 1;
                changed = true;
            }
        }
    }
    changed
}

#[cfg(test)]
mod fdiv_const_local_tests {
    use super::*;

    #[test]
    fn rewrites_exact_pow2_by_default_and_gates_non_pow2() {
        let mk = |c: f32| {
            vec![
                Insn::F32Const(c.to_le_bytes()),
                Insn::U32(0x21, 1), // local.set 1 (non-param)
                Insn::U32(0x20, 0), // param 0
                Insn::U32(0x20, 1),
                Insn::Simple(0x95), // f32.div
                Insn::Simple(0x0b),
            ]
        };
        // Exact pow2 (32768.0): rewritten even with allow_f32_recip=false
        let mut insns = mk(32768.0);
        let mut rep = OptReport::default();
        assert!(fdiv_const_local_recip_pass(1, &mut insns, false, &mut rep));
        assert_eq!(rep.fdiv_const_local_opts, 1);
        assert_eq!(insns[0], Insn::F32Const((1.0f32 / 32768.0).to_le_bytes()));
        assert_eq!(insns[4], Insn::Simple(0x94));

        // Non-pow2 (32767.5): NOT rewritten when allow_f32_recip=false
        let mut insns2 = mk(32767.5);
        let mut rep2 = OptReport::default();
        assert!(!fdiv_const_local_recip_pass(1, &mut insns2, false, &mut rep2));
        assert_eq!(rep2.fdiv_const_local_opts, 0);
        assert_eq!(insns2[4], Insn::Simple(0x95));

        // Non-pow2 (32767.5): rewritten when allow_f32_recip=true
        let mut rep3 = OptReport::default();
        assert!(fdiv_const_local_recip_pass(1, &mut insns2, true, &mut rep3));
        assert_eq!(rep3.fdiv_const_local_opts, 1);
        assert_eq!(insns2[0], Insn::F32Const((1.0f32 / 32767.5).to_le_bytes()));
        assert_eq!(insns2[4], Insn::Simple(0x94));
    }

    #[test]
    fn skips_local_with_non_div_read_or_nested_write_or_param() {
        // Mixed read (f32.add + f32.div) must NOT mutate constant local in place
        let mut mixed = vec![
            Insn::F32Const(32768.0f32.to_le_bytes()),
            Insn::U32(0x21, 0),
            Insn::U32(0x20, 0),
            Insn::U32(0x20, 0),
            Insn::Simple(0x92), // f32.add
            Insn::U32(0x20, 0),
            Insn::Simple(0x95), // f32.div
            Insn::Simple(0x0b),
        ];
        let mut rep = OptReport::default();
        assert!(!fdiv_const_local_recip_pass(0, &mut mixed, true, &mut rep));
        assert_eq!(rep.fdiv_const_local_opts, 0);

        // Nested write (depth 1) must NOT rewrite
        let mut nested = vec![
            Insn::Block(0x02, vec![0x40]),
            Insn::F32Const(32768.0f32.to_le_bytes()),
            Insn::U32(0x21, 0),
            Insn::Simple(0x0b),
            Insn::F32Const(1.0f32.to_le_bytes()),
            Insn::U32(0x20, 0),
            Insn::Simple(0x95),
            Insn::Simple(0x0b),
        ];
        assert!(!fdiv_const_local_recip_pass(0, &mut nested, true, &mut rep));

        // Param local (0 < param_count=1) must NOT rewrite
        let mut param = vec![
            Insn::F32Const(32768.0f32.to_le_bytes()),
            Insn::U32(0x21, 0),
            Insn::F32Const(1.0f32.to_le_bytes()),
            Insn::U32(0x20, 0),
            Insn::Simple(0x95),
            Insn::Simple(0x0b),
        ];
        assert!(!fdiv_const_local_recip_pass(1, &mut param, true, &mut rep));
    }
}
