#![forbid(unsafe_code)]

use crate::w5k_i01::{ConId, EngineMode, Meter, Pat, PatPlace, Slot, Stop, TypeInfo, Why};
use crate::w5k_i02::Alive;

/// Sorted constructor case bucket returned by `cases::sort`.
#[derive(Debug, Clone)]
pub struct SortedCases {
    pub constructors: Vec<ConId>,
    pub has_wildcard_fallback: bool,
}

/// Collect and deterministically sort constructor heads for `slot`.
pub fn sort_cases(
    rows: &[Alive],
    slot: Slot,
    ty: &TypeInfo,
    mode: EngineMode,
    meter: &mut Meter,
) -> Result<SortedCases, Why> {
    meter.tick()?;
    let mut constructors: Vec<ConId> = Vec::new();
    let mut has_wildcard_fallback = false;

    for row in rows {
        meter.tick()?;
        match row.get_pat(slot, mode) {
            Some(Pat::Con { con, .. }) => {
                if !constructors.contains(con) {
                    constructors.push(*con);
                }
            }
            Some(Pat::Tuple { .. }) => {
                let c = ConId(0);
                if !constructors.contains(&c) {
                    constructors.push(c);
                }
            }
            Some(Pat::Wild) | Some(Pat::Var(_)) | Some(Pat::Forced(_)) | None => {
                has_wildcard_fallback = true;
            }
            Some(Pat::Absurd) => {}
        }
    }

    constructors.sort();
    // Ensure completeness check knows whether all constructors of `ty` are explicitly covered.
    if (constructors.len() as u32) < ty.con_count && !has_wildcard_fallback {
        // Leave `has_wildcard_fallback = false` so caller detects missing cases.
    }
    Ok(SortedCases {
        constructors,
        has_wildcard_fallback,
    })
}

/// Specialize the matrix for constructor `con` at `slot`, allocating fresh sub-slots starting at `next_slot`.
pub fn specialize_constructor(
    rows: &[Alive],
    slot: Slot,
    con: ConId,
    arity: u32,
    next_slot: u32,
    mode: EngineMode,
    meter: &mut Meter,
) -> Result<Vec<Alive>, Why> {
    meter.tick()?;
    let mut out = Vec::new();
    for row in rows {
        meter.tick()?;
        let pat_opt = row.get_pat(slot, mode).cloned();
        let (matches_con, sub_pats) = match pat_opt {
            Some(Pat::Con { con: c, args }) if c == con => (true, args),
            Some(Pat::Tuple { fields, .. }) if con == ConId(0) => (true, fields),
            Some(Pat::Wild) | Some(Pat::Var(_)) | Some(Pat::Forced(_)) | None => {
                (true, vec![Pat::Wild; arity as usize])
            }
            Some(Pat::Con { .. }) | Some(Pat::Absurd) | Some(Pat::Tuple { .. }) => {
                (false, Vec::new())
            }
        };

        if !matches_con {
            continue;
        }

        let mut new_open: Vec<(Slot, Pat, PatPlace)> = Vec::with_capacity(row.open.len() + arity as usize);
        for (s, p, place) in &row.open {
            if *s != slot {
                new_open.push((*s, p.clone(), *place));
            }
        }
        for (idx, sub) in sub_pats.into_iter().take(arity as usize).enumerate() {
            let sub_slot = Slot(next_slot + idx as u32);
            new_open.push((
                sub_slot,
                sub,
                PatPlace {
                    clause: row.clause,
                    offset: idx as u32,
                },
            ));
        }
        out.push(Alive::with_shared_tally(
            row.clause,
            row.tally.clone(),
            new_open,
            mode,
        ));
    }
    Ok(out)
}

/// Handle trailing rows behind an already-matched `first_match` leaf (Verifier Invariant 1):
/// - Copied clauses (`is_a_copy()`) are stripped silently;
/// - Non-copied clauses raise `Why::Overlap(clause)` and set sticky `Stop::Halted`.
pub fn check_shadowed_rows(trailing: &[Alive], stop: &mut Stop) -> Result<(), Why> {
    for row in trailing {
        if row.is_a_copy() {
            continue;
        }
        row.tally.borrow_mut().record_overlap();
        let why = Why::Overlap(row.clause);
        stop.merge(Stop::Halted(why));
        return Err(why);
    }
    Ok(())
}
