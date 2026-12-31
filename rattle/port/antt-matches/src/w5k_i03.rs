#![forbid(unsafe_code)]

use crate::w5k_i01::{EngineMode, Meter, Pat, Slot, TypeInfo, Why};
use crate::w5k_i02::{Alive, SlotMask};

/// Outcome of `column::next` splitting heuristic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextColumn {
    Leaf(u32),
    Split(Slot),
    Absurd(Slot),
}

/// Select the next column to split, enforcing Verifier Invariant 2:
/// - `has_no_part` (unlabeled empty tuple `()`) defers and sorts last;
/// - labeled empty records `{}` are NOT `has_no_part`;
/// - `within_tuples` inspects aligned nested tuple columns;
/// - guarded by hard `Meter` step limit (charged deterministically per call/column).
pub fn select_next_column(
    rows: &[Alive],
    slots: &[Slot],
    types: &[TypeInfo],
    mode: EngineMode,
    meter: &mut Meter,
) -> Result<NextColumn, Why> {
    meter.tick()?;
    let first = match rows.first() {
        Some(r) => r,
        None => return Err(Why::MissingCase(0)),
    };

    if first.is_fully_matched(mode) {
        return Ok(NextColumn::Leaf(first.clause));
    }

    // Check direct empty ADT absurd split first (Verifier Invariant 4).
    for (col_idx, &slot) in slots.iter().enumerate() {
        meter.tick()?;
        if let Some(ty) = types.get(col_idx) {
            if ty.con_count == 0 && !ty.is_record && ty.direct {
                if let Some(Pat::Absurd) = first.get_pat(slot, mode) {
                    return Ok(NextColumn::Absurd(slot));
                }
            }
        }
    }

    // Single-pass bitset fast path (Candidate B) vs linear scan (Candidate A).
    let mut best: Option<(u8, u32, usize, Slot)> = None;
    let combined_mask = if mode == EngineMode::SlotBitset {
        let mut m = SlotMask::empty();
        for row in rows {
            m = m.union(row.mask);
        }
        Some(m)
    } else {
        None
    };

    for (col_idx, &slot) in slots.iter().enumerate() {
        meter.tick()?;
        if let Some(mask) = combined_mask {
            if slot.0 < 128 && !mask.contains(slot) {
                continue;
            }
        }

        let first_pat = first.get_pat(slot, mode);
        let first_demands = first_pat.map(|p| !p.is_irrefutable()).unwrap_or(false);
        let defer_no_part = first_pat.map(Pat::has_no_part).unwrap_or(false);
        let is_labeled_rec = first_pat.map(Pat::is_labeled).unwrap_or(false)
            || types.get(col_idx).map(|t| t.labeled).unwrap_or(false);

        let mut needed_count = 0u32;
        for row in rows {
            let refutable = match mode {
                EngineMode::Linear => row
                    .get_pat(slot, EngineMode::Linear)
                    .map(|p| !p.is_irrefutable() || within_tuples_refutable(p))
                    .unwrap_or(false),
                EngineMode::SlotBitset => {
                    if slot.0 < 128 {
                        row.mask.contains(slot)
                    } else {
                        row.get_pat(slot, EngineMode::SlotBitset)
                            .map(|p| !p.is_irrefutable() || within_tuples_refutable(p))
                            .unwrap_or(false)
                    }
                }
            };
            if refutable {
                needed_count = needed_count.saturating_add(1);
            }
        }

        if needed_count == 0 {
            continue;
        }

        // Priority tier (lower is better):
        // 0 = first row demands this slot & not `has_no_part` (labeled `{}` stays here)
        // 1 = other row demands this slot & not `has_no_part`
        // 2 = deferred `has_no_part` (unlabeled empty tuple `()`)
        let tier = if defer_no_part && !is_labeled_rec {
            2u8
        } else if first_demands {
            0u8
        } else {
            1u8
        };

        let key = (tier, u32::MAX - needed_count, col_idx, slot);
        match best {
            None => best = Some(key),
            Some(prev) => {
                if key < prev {
                    best = Some(key);
                }
            }
        }
    }

    match best {
        Some((_, _, _, slot)) => Ok(NextColumn::Split(slot)),
        None => Ok(NextColumn::Leaf(first.clause)),
    }
}

/// Inspect aligned nested tuple columns (`within_tuples`).
pub fn within_tuples_refutable(pat: &Pat) -> bool {
    match pat {
        Pat::Tuple { fields, .. } => fields
            .iter()
            .any(|f| !f.is_irrefutable() || within_tuples_refutable(f)),
        Pat::Con { .. } | Pat::Absurd => true,
        Pat::Wild | Pat::Var(_) | Pat::Forced(_) => false,
    }
}
