#![forbid(unsafe_code)]

use crate::w5k_i01::{ConId, Meter, Open, TypeInfo, Why};

/// Head classification during dependent-index refutation search (Verifier Invariant 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Con(ConId),
    Var(u32),
    Projected(u32),
    Other,
}

/// Result of dependent-index search (`Found::Ended` terminates the entire search on `Head::Other`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Refuted,
    Consistent,
    Ended,
}

/// Index equation lhs = rhs under binder depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEq {
    pub lhs: Head,
    pub rhs: Head,
    pub lhs_args: Vec<u32>,
    pub rhs_args: Vec<u32>,
    pub binders: u32,
}

/// Check whether cycle-based refutation is sound for `ty` under `binders` (Verifier Invariant 3):
/// Cycle refutation is disabled when `!plain` (`no_confusion != Open::Open`), `below != Open::Open`,
/// `is_mutual`, or `binders > 0`.
pub fn cycle_refutation_allowed(ty: &TypeInfo, binders: u32) -> bool {
    ty.no_confusion == Open::Open
        && ty.below == Open::Open
        && !ty.is_mutual
        && binders == 0
}

/// Refute a list of dependent-index equations. Immediately terminates with `Found::Ended`
/// on `Head::Other` (Verifier Invariant 3).
pub fn refute_equations(
    eqs: &[IndexEq],
    ty: &TypeInfo,
    meter: &mut Meter,
) -> Result<Found, Why> {
    for eq in eqs {
        meter.tick()?;
        if matches!(eq.lhs, Head::Other) || matches!(eq.rhs, Head::Other) {
            return Ok(Found::Ended);
        }
        match (&eq.lhs, &eq.rhs) {
            (Head::Con(a), Head::Con(b)) if a != b => {
                if ty.no_confusion == Open::Open {
                    return Ok(Found::Refuted);
                }
            }
            (Head::Var(v), Head::Con(_)) if cycle_refutation_allowed(ty, eq.binders) => {
                if eq.rhs_args.contains(v) {
                    return Ok(Found::Refuted);
                }
            }
            (Head::Con(_), Head::Var(v)) if cycle_refutation_allowed(ty, eq.binders) => {
                if eq.lhs_args.contains(v) {
                    return Ok(Found::Refuted);
                }
            }
            _ => {}
        }
    }
    Ok(Found::Consistent)
}

/// Invertibility guard (`heads::invertible`, Verifier Invariant 3):
/// Rejects repeated index fields, projected paths, path-constructor types,
/// or forced fields naming free fields.
pub fn heads_invertible(
    ty: &TypeInfo,
    index_heads: &[Head],
    forced_fields: &[u32],
    free_fields: &[u32],
) -> Result<(), Why> {
    if ty.has_path_constructors {
        return Err(Why::NotInvertible(1));
    }
    let mut seen_vars: Vec<u32> = Vec::new();
    for h in index_heads {
        match h {
            Head::Projected(id) => return Err(Why::NotInvertible(*id)),
            Head::Other => return Err(Why::NotInvertible(2)),
            Head::Var(v) => {
                if seen_vars.contains(v) {
                    return Err(Why::NotInvertible(*v));
                }
                seen_vars.push(*v);
            }
            Head::Con(_) => {}
        }
    }
    for f in forced_fields {
        if free_fields.contains(f) {
            return Err(Why::NotInvertible(*f));
        }
    }
    Ok(())
}
