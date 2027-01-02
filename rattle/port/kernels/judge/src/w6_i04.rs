//! W6-I04: Free-variable bitsets, DAG-memoized `free_vars`, and environment capture
//! (pure-`std` implementation corresponding to `antt/kernels/judge/src/close.rs`).

use std::collections::{BTreeSet, HashSet};

use crate::w6_i12::Val;
use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i20::{JudgeStop, Limit, Meter, No};

pub const JUDGE_SLICE_ID: &str = "W6-I04";
pub const LIGHT: u8 = 24;

/// Compact lowest-first bitset iterator over `u64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bits(pub u64);

impl Iterator for Bits {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.0 == 0 {
            return None;
        }
        let tz = self.0.trailing_zeros();
        self.0 &= self.0 - 1;
        Some(tz)
    }
}

/// Pure-`std` free-variable set for arbitrary binder depths.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FreeSet {
    vars: BTreeSet<u32>,
}

impl FreeSet {
    pub fn contains(&self, ix: u32) -> bool {
        self.vars.contains(&ix)
    }

    pub fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        self.vars.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.vars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }
}

/// Computes all free De Bruijn variables in `tm` (DAG-memoized and metered).
/// When `under == true`, shifts down by 1 binder (drops var `0`, subtracts `1` from higher vars).
pub fn free_vars(
    arena: &TermArena,
    tm: Tm,
    under: bool,
    meter: &mut Meter,
) -> Result<FreeSet, JudgeStop> {
    let mut visited: HashSet<(Tm, u32)> = HashSet::new();
    let mut vars: BTreeSet<u32> = BTreeSet::new();
    let mut stack = vec![(tm, u32::from(under))];
    while let Some((cur, depth)) = stack.pop() {
        if !visited.insert((cur, depth)) {
            continue;
        }
        meter.tick(1)?;
        match arena.get(cur) {
            TermNode::Var(ix) => {
                if *ix >= depth {
                    vars.insert(*ix - depth);
                }
            }
            TermNode::Type(_) | TermNode::NatLit(_) | TermNode::BigNatLit(_) | TermNode::NatTy | TermNode::EmptyTy => {}
            TermNode::Pi(dom, cod) => {
                let next = depth.checked_add(1).ok_or(JudgeStop::Limit(Limit::Stack))?;
                stack.push((*dom, depth));
                stack.push((*cod, next));
            }
            TermNode::Lam(body) => {
                let next = depth.checked_add(1).ok_or(JudgeStop::Limit(Limit::Stack))?;
                stack.push((*body, next));
            }
            TermNode::App(f, a) | TermNode::Ann(f, a) | TermNode::NatBin(_, f, a) => {
                stack.push((*f, depth));
                stack.push((*a, depth));
            }
            TermNode::Let(def, body) => {
                let next = depth.checked_add(1).ok_or(JudgeStop::Limit(Limit::Stack))?;
                stack.push((*def, depth));
                stack.push((*body, next));
            }
            TermNode::RecTy(fields) | TermNode::RecVal(fields) => {
                for (_, ft) in fields {
                    stack.push((*ft, depth));
                }
            }
            TermNode::Proj(base, _) | TermNode::InS(base) | TermNode::OutS(base) => {
                stack.push((*base, depth));
            }
            TermNode::Sub(ty, _, val) => {
                stack.push((*ty, depth));
                stack.push((*val, depth));
            }
        }
    }
    Ok(FreeSet { vars })
}

/// Counts free variables strictly `< x` in `tm`.
pub fn free_place(arena: &TermArena, tm: Tm, x: u32, meter: &mut Meter) -> Result<u32, JudgeStop> {
    let fv = free_vars(arena, tm, false, meter)?;
    Ok(fv.vars.range(..x).count() as u32)
}

/// Captures only the free variables referenced by `tm` from `env`, failing closed on unbound indices.
pub fn capture_env(
    arena: &TermArena,
    env: &[Val],
    tm: Tm,
    meter: &mut Meter,
) -> Result<Vec<(u32, Val)>, JudgeStop> {
    let fv = free_vars(arena, tm, false, meter)?;
    let mut out = Vec::with_capacity(fv.len());
    for ix in fv.iter() {
        let idx = ix as usize;
        if idx >= env.len() {
            return Err(JudgeStop::Refusal(No::UnboundVariable));
        }
        out.push((ix, env[env.len() - 1 - idx].clone()));
    }
    Ok(out)
}

pub fn verify_judge_slice_04() -> bool {
    let bits: Vec<u32> = Bits(0b10110).collect();
    bits == vec![1, 2, 4]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_04() {
        assert!(verify_judge_slice_04());
        let mut arena = TermArena::new(0);
        let mut meter = Meter::new(1_000, 64);
        let v0 = arena.intern(TermNode::Var(0)).expect("v0");
        let v2 = arena.intern(TermNode::Var(2)).expect("v2");
        let app = arena.intern(TermNode::App(v0, v2)).expect("app");
        let lam = arena.intern(TermNode::Lam(app)).expect("lam");
        let fv = free_vars(&arena, lam, false, &mut meter).expect("fv");
        assert!(!fv.contains(0));
        assert!(fv.contains(1));
        assert_eq!(free_place(&arena, lam, 2, &mut meter).expect("place"), 1);

        // Negative: env too short fails closed.
        assert_eq!(
            capture_env(&arena, &[Val::NatLit(7)], lam, &mut meter),
            Err(JudgeStop::Refusal(No::UnboundVariable))
        );
    }
}
