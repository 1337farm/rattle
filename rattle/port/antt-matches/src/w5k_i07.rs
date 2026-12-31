#![forbid(unsafe_code)]

use crate::w5k_i01::{ConId, DecisionTree, EngineMode, Meter, Slot, Stop, TypeInfo, Why};
use crate::w5k_i02::Alive;
use crate::w5k_i03::{select_next_column, NextColumn};
use crate::w5k_i04::{check_shadowed_rows, sort_cases, specialize_constructor};
use crate::w5k_i06::{decide_absurd_split, resolve_kept_at, AbsurdDecision};

/// Full compilation result for a pattern matrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileOutcome {
    pub tree: DecisionTree,
    pub stop: Stop,
    pub warnings_or_errors: Vec<Why>,
    pub covered_slots: Vec<Vec<Slot>>,
    pub steps: u32,
}

/// Compile a pattern matrix into a `DecisionTree`, checking exhaustiveness, overlap,
/// reachability, and all 5 Verifier Soundness Invariants.
pub fn compile_matrix(
    rows: Vec<Alive>,
    slots: Vec<Slot>,
    types: Vec<TypeInfo>,
    mode: EngineMode,
    max_steps: u32,
    max_depth: u32,
) -> CompileOutcome {
    let mut meter = Meter::new(max_steps, max_depth);
    let mut stop = Stop::Go;
    let mut diagnostics = Vec::new();
    let slot_bound = slots.iter().map(|s| s.0 as usize + 1).max().unwrap_or(1);
    let covered_slots: Vec<Vec<Slot>> = rows.iter().map(|r| r.covers(slot_bound, mode)).collect();
    let tallies: Vec<_> = rows.iter().map(|r| r.tally.clone()).collect();
    let next_slot = slot_bound as u32;

    let tree = compile_node(
        &rows,
        &slots,
        &types,
        next_slot,
        mode,
        &mut meter,
        &mut stop,
        &mut diagnostics,
    );

    if !stop.is_halted() {
        for tally in &tallies {
            if let Err(why) = tally.borrow().finalize() {
                diagnostics.push(why);
                stop.merge(Stop::Halted(why));
            }
        }
    }

    CompileOutcome {
        tree,
        stop,
        warnings_or_errors: diagnostics,
        covered_slots,
        steps: meter.steps,
    }
}

fn compile_node(
    rows: &[Alive],
    slots: &[Slot],
    types: &[TypeInfo],
    next_slot: u32,
    mode: EngineMode,
    meter: &mut Meter,
    stop: &mut Stop,
    diagnostics: &mut Vec<Why>,
) -> DecisionTree {
    if let Stop::Halted(w) = *stop {
        return DecisionTree::Fail(w);
    }
    if let Err(w) = meter.enter() {
        stop.merge(Stop::Halted(w));
        diagnostics.push(w);
        return DecisionTree::Fail(w);
    }

    if rows.is_empty() {
        meter.leave();
        let w = Why::MissingCase(0);
        stop.merge(Stop::Halted(w));
        diagnostics.push(w);
        return DecisionTree::Fail(w);
    }

    let decision = match select_next_column(rows, slots, types, mode, meter) {
        Ok(d) => d,
        Err(w) => {
            meter.leave();
            stop.merge(Stop::Halted(w));
            diagnostics.push(w);
            return DecisionTree::Fail(w);
        }
    };

    let tree = match decision {
        NextColumn::Leaf(clause) => {
            rows[0].tally.borrow_mut().record_leaf();
            if rows.len() > 1 {
                if let Err(w) = check_shadowed_rows(&rows[1..], stop) {
                    diagnostics.push(w);
                }
            }
            let kept = types
                .first()
                .and_then(|ty| resolve_kept_at(clause, ty));
            DecisionTree::Leaf {
                clause,
                kept_at: kept,
            }
        }
        NextColumn::Absurd(slot) => {
            let col_idx = slots.iter().position(|&s| s == slot).unwrap_or(0);
            let ty = &types[col_idx];
            match decide_absurd_split(slot, ty) {
                AbsurdDecision::SplitAbsurd(s) => {
                    rows[0].tally.borrow_mut().record_leaf();
                    DecisionTree::Absurd { slot: s }
                }
                AbsurdDecision::StayLeaf => {
                    rows[0].tally.borrow_mut().record_leaf();
                    DecisionTree::Leaf {
                        clause: rows[0].clause,
                        kept_at: resolve_kept_at(rows[0].clause, ty),
                    }
                }
            }
        }
        NextColumn::Split(slot) => {
            let col_idx = slots.iter().position(|&s| s == slot).unwrap_or(0);
            let ty = types
                .get(col_idx)
                .cloned()
                .unwrap_or_else(|| TypeInfo::adt(vec![0, 0]));
            let sorted = match sort_cases(rows, slot, &ty, mode, meter) {
                Ok(s) => s,
                Err(w) => {
                    meter.leave();
                    stop.merge(Stop::Halted(w));
                    diagnostics.push(w);
                    return DecisionTree::Fail(w);
                }
            };

            let mut branches = Vec::with_capacity(sorted.constructors.len());
            for con in &sorted.constructors {
                let arity = ty.con_arity(*con);
                let sub_rows = match specialize_constructor(
                    rows, slot, *con, arity, next_slot, mode, meter,
                ) {
                    Ok(r) => r,
                    Err(w) => {
                        meter.leave();
                        stop.merge(Stop::Halted(w));
                        diagnostics.push(w);
                        return DecisionTree::Fail(w);
                    }
                };
                let mut sub_slots = Vec::with_capacity(slots.len() + arity as usize);
                let mut sub_types = Vec::with_capacity(types.len() + arity as usize);
                for (i, &s) in slots.iter().enumerate() {
                    if s != slot {
                        sub_slots.push(s);
                        if let Some(t) = types.get(i) {
                            sub_types.push(t.clone());
                        }
                    }
                }
                for a in 0..arity {
                    sub_slots.push(Slot(next_slot + a));
                    sub_types.push(TypeInfo::adt(vec![0, 1]));
                }
                let sub_tree = compile_node(
                    &sub_rows,
                    &sub_slots,
                    &sub_types,
                    next_slot + arity,
                    mode,
                    meter,
                    stop,
                    diagnostics,
                );
                branches.push((*con, sub_tree));
            }

            let all_covered = (sorted.constructors.len() as u32) >= ty.con_count;
            let default = if !all_covered {
                if sorted.has_wildcard_fallback {
                    let default_rows: Vec<Alive> = rows
                        .iter()
                        .filter(|r| match r.get_pat(slot, mode) {
                            Some(p) => p.is_irrefutable(),
                            None => true,
                        })
                        .map(|r| {
                            let new_open: Vec<_> = r
                                .open
                                .iter()
                                .filter(|(s, _, _)| *s != slot)
                                .cloned()
                                .collect();
                            Alive::with_shared_tally(r.clause, r.tally.clone(), new_open, mode)
                        })
                        .collect();
                    let mut sub_slots = Vec::with_capacity(slots.len());
                    let mut sub_types = Vec::with_capacity(types.len());
                    for (i, &s) in slots.iter().enumerate() {
                        if s != slot {
                            sub_slots.push(s);
                            if let Some(t) = types.get(i) {
                                sub_types.push(t.clone());
                            }
                        }
                    }
                    Some(Box::new(compile_node(
                        &default_rows,
                        &sub_slots,
                        &sub_types,
                        next_slot,
                        mode,
                        meter,
                        stop,
                        diagnostics,
                    )))
                } else {
                    let missing = (0..ty.con_count)
                        .find(|c| !sorted.constructors.contains(&ConId(*c)))
                        .unwrap_or(0);
                    let w = Why::MissingCase(missing);
                    stop.merge(Stop::Halted(w));
                    diagnostics.push(w);
                    Some(Box::new(DecisionTree::Fail(w)))
                }
            } else {
                None
            };

            DecisionTree::Switch {
                slot,
                branches,
                default,
            }
        }
    };

    meter.leave();
    tree
}

/// Deterministic FNV-1a 64-bit checksum over `CompileOutcome` for exact ABBA parity (`WP5K-ABBA-01`).
pub fn outcome_checksum(outcome: &CompileOutcome) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mix = |acc: &mut u64, v: u64| {
        *acc ^= v;
        *acc = acc.wrapping_mul(0x100000001b3);
    };
    hash_stop(&outcome.stop, &mut h);
    hash_tree(&outcome.tree, &mut h);
    mix(&mut h, outcome.warnings_or_errors.len() as u64);
    for w in &outcome.warnings_or_errors {
        hash_why(*w, &mut h);
    }
    mix(&mut h, outcome.covered_slots.len() as u64);
    for row in &outcome.covered_slots {
        mix(&mut h, row.len() as u64);
        for s in row {
            mix(&mut h, s.0 as u64);
        }
    }
    h
}

fn hash_why(w: Why, h: &mut u64) {
    let (tag, val) = match w {
        Why::Overlap(c) => (1u64, c as u64),
        Why::Unreachable(c) => (2, c as u64),
        Why::CoversNothing(c) => (3, c as u64),
        Why::MissingCase(c) => (4, c as u64),
        Why::NonDirectAbsurd(c) => (5, c as u64),
        Why::NotInvertible(c) => (6, c as u64),
        Why::BudgetExceeded => (7, 0),
        Why::DepthExceeded => (8, 0),
    };
    *h ^= tag;
    *h = h.wrapping_mul(0x100000001b3);
    *h ^= val;
    *h = h.wrapping_mul(0x100000001b3);
}

fn hash_stop(stop: &Stop, h: &mut u64) {
    match stop {
        Stop::Go => {
            *h ^= 11;
            *h = h.wrapping_mul(0x100000001b3);
        }
        Stop::FaceCheckOnly => {
            *h ^= 12;
            *h = h.wrapping_mul(0x100000001b3);
        }
        Stop::Halted(w) => {
            *h ^= 13;
            *h = h.wrapping_mul(0x100000001b3);
            hash_why(*w, h);
        }
    }
}

fn hash_tree(tree: &DecisionTree, h: &mut u64) {
    match tree {
        DecisionTree::Leaf { clause, kept_at } => {
            *h ^= 21;
            *h = h.wrapping_mul(0x100000001b3);
            *h ^= *clause as u64;
            *h = h.wrapping_mul(0x100000001b3);
            *h ^= kept_at.map(|k| k as u64 + 1).unwrap_or(0);
            *h = h.wrapping_mul(0x100000001b3);
        }
        DecisionTree::Absurd { slot } => {
            *h ^= 22;
            *h = h.wrapping_mul(0x100000001b3);
            *h ^= slot.0 as u64;
            *h = h.wrapping_mul(0x100000001b3);
        }
        DecisionTree::Switch {
            slot,
            branches,
            default,
        } => {
            *h ^= 23;
            *h = h.wrapping_mul(0x100000001b3);
            *h ^= slot.0 as u64;
            *h = h.wrapping_mul(0x100000001b3);
            *h ^= branches.len() as u64;
            *h = h.wrapping_mul(0x100000001b3);
            for (con, sub) in branches {
                *h ^= con.0 as u64;
                *h = h.wrapping_mul(0x100000001b3);
                hash_tree(sub, h);
            }
            if let Some(d) = default {
                *h ^= 24;
                *h = h.wrapping_mul(0x100000001b3);
                hash_tree(d, h);
            }
        }
        DecisionTree::Fail(w) => {
            *h ^= 25;
            *h = h.wrapping_mul(0x100000001b3);
            hash_why(*w, h);
        }
    }
}
