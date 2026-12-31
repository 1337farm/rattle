#![forbid(unsafe_code)]

use crate::w5k_i01::{Meter, Slot, Stop, TypeInfo, Why};

/// Result of attempting an absurd split (`elim y [ ]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsurdDecision {
    SplitAbsurd(Slot),
    StayLeaf,
}

/// Direct-only absurd split rule (Verifier Invariant 4):
/// Indirect slots (`!ty.direct`) stay `StayLeaf` instead of emitting `elim y [ ]`.
pub fn decide_absurd_split(slot: Slot, ty: &TypeInfo) -> AbsurdDecision {
    if ty.con_count == 0 && !ty.is_record && ty.direct {
        AbsurdDecision::SplitAbsurd(slot)
    } else {
        AbsurdDecision::StayLeaf
    }
}

/// Cube equation representation for HIT `rotate_left(1)` retry (Verifier Invariant 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CubeEquation {
    pub dim: u32,
    pub endpoints: (u32, u32),
    pub satisfied: bool,
}

/// Retry cube equations via `rotate_left(1)` up to `eqs.len()` rotations until the active
/// head equation is satisfiable or all rotations are exhausted.
pub fn resolve_hit_cube_equations(
    eqs: &mut [CubeEquation],
    meter: &mut Meter,
) -> Result<bool, Why> {
    if eqs.is_empty() {
        return Ok(true);
    }
    for _ in 0..eqs.len() {
        meter.tick()?;
        if eqs[0].satisfied || eqs[0].endpoints.0 == eqs[0].endpoints.1 {
            return Ok(true);
        }
        eqs.rotate_left(1);
    }
    Ok(false)
}

/// `kept_at` is disabled under `path_constructors` (Verifier Invariant 4).
pub fn resolve_kept_at(clause: u32, ty: &TypeInfo) -> Option<u32> {
    if ty.has_path_constructors {
        None
    } else {
        Some(clause)
    }
}

/// Propagate sticky `Stop` across branch compilation.
pub fn propagate_stop(acc: &mut Stop, branch: Stop) {
    acc.merge(branch);
}
