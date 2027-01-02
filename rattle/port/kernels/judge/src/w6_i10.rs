//! W6-I10: Data/record declaration info, application `spine`, and DAG-memoized `any_node`
//! (pure-`std` implementation corresponding to `antt/kernels/judge/src/data.rs`).

use std::collections::HashSet;

use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i18::LevelId;
use crate::w6_i20::{JudgeStop, Meter};

pub const JUDGE_SLICE_ID: &str = "W6-I10";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortInfo {
    pub former_ty: Tm,
    pub elim_ty: Option<Tm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConInfo {
    pub fields: Vec<Tm>,
    pub dependent: Vec<bool>,
    pub named: Vec<bool>,
    pub target: Vec<Tm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataInfo {
    pub sorts: Vec<SortInfo>,
    pub cons: Vec<ConInfo>,
    pub plain: bool,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordInfo {
    pub former_ty: Tm,
}

/// Flattens left-nested `App` nodes into `(head, [arg0, arg1, ...])` in application order.
pub fn spine(arena: &TermArena, mut tm: Tm) -> (Tm, Vec<Tm>) {
    let mut args = Vec::new();
    while let TermNode::App(f, a) = arena.get(tm) {
        args.push(*a);
        tm = *f;
    }
    args.reverse();
    (tm, args)
}

/// DAG-memoized, metered predicate search across all reachable nodes of `tm`.
pub fn any_node<F: FnMut(&TermNode) -> bool>(
    arena: &TermArena,
    tm: Tm,
    meter: &mut Meter,
    mut test: F,
) -> Result<bool, JudgeStop> {
    let mut visited = HashSet::new();
    let mut stack = vec![tm];
    while let Some(cur) = stack.pop() {
        if !visited.insert(cur) {
            continue;
        }
        meter.tick(1)?;
        let node = arena.get(cur);
        if test(node) {
            return Ok(true);
        }
        match node {
            TermNode::Var(_) | TermNode::Type(_) | TermNode::NatLit(_) | TermNode::BigNatLit(_) | TermNode::NatTy | TermNode::EmptyTy => {}
            TermNode::Pi(d, c) | TermNode::App(d, c) | TermNode::Let(d, c) | TermNode::Ann(d, c) | TermNode::NatBin(_, d, c) => {
                stack.push(*d);
                stack.push(*c);
            }
            TermNode::Lam(b) | TermNode::Proj(b, _) | TermNode::InS(b) | TermNode::OutS(b) => {
                stack.push(*b);
            }
            TermNode::RecTy(fields) | TermNode::RecVal(fields) => {
                for (_, ft) in fields {
                    stack.push(*ft);
                }
            }
            TermNode::Sub(ty, _, val) => {
                stack.push(*ty);
                stack.push(*val);
            }
        }
    }
    Ok(false)
}

/// Folds `params` right-to-left into nested `Pi` nodes terminating at `Type(universe)`.
pub fn derive_record_info(
    arena: &mut TermArena,
    params: &[Tm],
    universe: LevelId,
) -> Result<RecordInfo, JudgeStop> {
    let mut cur = arena.intern(TermNode::Type(universe))?;
    for &p in params.iter().rev() {
        cur = arena.intern(TermNode::Pi(p, cur))?;
    }
    Ok(RecordInfo { former_ty: cur })
}

pub fn verify_judge_slice_10() -> bool {
    let mut arena = TermArena::new(0);
    let Ok(f) = arena.intern(TermNode::Var(0)) else { return false; };
    let Ok(a) = arena.intern(TermNode::NatLit(1)) else { return false; };
    let Ok(b) = arena.intern(TermNode::NatLit(2)) else { return false; };
    let Ok(fa) = arena.intern(TermNode::App(f, a)) else { return false; };
    let Ok(fab) = arena.intern(TermNode::App(fa, b)) else { return false; };
    spine(&arena, fab) == (f, vec![a, b])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w6_i20::Limit;

    #[test]
    fn gate_judge_slice_10() {
        assert!(verify_judge_slice_10());
        let mut arena = TermArena::new(0);
        let nat = arena.intern(TermNode::NatTy).expect("nat");
        let empty = arena.intern(TermNode::EmptyTy).expect("empty");
        let pi = arena.intern(TermNode::Pi(nat, empty)).expect("pi");
        let mut m = Meter::new(100, 16);
        assert!(any_node(&arena, pi, &mut m, |n| matches!(n, TermNode::EmptyTy)).expect("any"));
        let mut zero = Meter::new(0, 16);
        assert_eq!(
            any_node(&arena, pi, &mut zero, |_| false),
            Err(JudgeStop::Limit(Limit::Steps))
        );
    }
}
