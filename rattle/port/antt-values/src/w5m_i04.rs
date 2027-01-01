#![forbid(unsafe_code)]

use crate::w5m_i01::{AtomFlags, EvalMode, Limit, Meter};
use crate::w5m_i02::{DimTarget, Subst};

/// Core syntax / readback term AST with embedded `AtomFlags` summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tm {
    Var(u32),
    ClosedId(u32),
    Atom(u32),
    DimZero,
    DimOne,
    Nat(u64),
    Lam {
        binder: u32,
        body: Box<Tm>,
        flags: AtomFlags,
    },
    App {
        fun: Box<Tm>,
        arg: Box<Tm>,
        flags: AtomFlags,
    },
    Pair {
        fst: Box<Tm>,
        snd: Box<Tm>,
        flags: AtomFlags,
    },
}

impl Tm {
    pub fn flags(&self) -> AtomFlags {
        match self {
            Tm::Atom(a) => AtomFlags::from_atom(*a),
            Tm::Lam { flags, .. } | Tm::App { flags, .. } | Tm::Pair { flags, .. } => *flags,
            Tm::Var(_) | Tm::ClosedId(_) | Tm::DimZero | Tm::DimOne | Tm::Nat(_) => {
                AtomFlags::EMPTY
            }
        }
    }

    pub fn lam(binder: u32, body: Tm) -> Self {
        let mut flags = body.flags();
        // Binder only binds its exact atom if `< EXACT_ATOMS`; for `>= EXACT_ATOMS` keep overflow summary bit.
        if binder < crate::w5m_i01::EXACT_ATOMS {
            flags = AtomFlags(flags.0 & !(1u64 << binder));
        }
        Tm::Lam {
            binder,
            body: Box::new(body),
            flags,
        }
    }

    pub fn app(fun: Tm, arg: Tm) -> Self {
        let flags = fun.flags().union(arg.flags());
        Tm::App {
            fun: Box::new(fun),
            arg: Box::new(arg),
            flags,
        }
    }

    pub fn pair(fst: Tm, snd: Tm) -> Self {
        let flags = fst.flags().union(snd.flags());
        Tm::Pair {
            fst: Box::new(fst),
            snd: Box::new(snd),
            flags,
        }
    }
}

/// Compute exact sorted free atoms in `tm` under full binder stack (Verifier Invariant 1:
/// tracks full `bound: &[u32]` stack rather than only `bound.last()`, fixing the `[a, b]` vs `[c, b]` shadowing bug).
pub fn atoms_in(tm: &Tm, bound: &[u32]) -> Vec<u32> {
    let mut stack = bound.to_vec();
    let mut out = Vec::new();
    atoms_in_rec(tm, &mut stack, &mut out);
    out.sort_unstable();
    out.dedup();
    out
}

fn atoms_in_rec(tm: &Tm, bound: &mut Vec<u32>, out: &mut Vec<u32>) {
    match tm {
        Tm::Atom(a) => {
            if !bound.contains(a) {
                out.push(*a);
            }
        }
        Tm::Lam { binder, body, .. } => {
            bound.push(*binder);
            atoms_in_rec(body, bound, out);
            bound.pop();
        }
        Tm::App { fun, arg, .. } => {
            atoms_in_rec(fun, bound, out);
            atoms_in_rec(arg, bound, out);
        }
        Tm::Pair { fst, snd, .. } => {
            atoms_in_rec(fst, bound, out);
            atoms_in_rec(snd, bound, out);
        }
        Tm::Var(_) | Tm::ClosedId(_) | Tm::DimZero | Tm::DimOne | Tm::Nat(_) => {}
    }
}

/// Apply dimension substitution `subst` to `tm`.
/// Candidate B (`EvalMode::SkipMemoMask`) short-circuits O(1) when `!subst.dom.intersects(tm.flags())`.
/// Candidate A (`EvalMode::Naive`) traverses unconditionally.
pub fn subst_restrict(
    tm: &Tm,
    subst: &Subst,
    mode: EvalMode,
    meter: &mut Meter,
) -> Result<Tm, Limit> {
    if mode == EvalMode::SkipMemoMask && !subst.dom.intersects(tm.flags()) {
        return Ok(tm.clone());
    }
    meter.enter()?;
    let res = match tm {
        Tm::Atom(a) => match subst.lookup(*a) {
            Some(DimTarget::Zero) => Ok(Tm::DimZero),
            Some(DimTarget::One) => Ok(Tm::DimOne),
            Some(DimTarget::Atom(b)) => Ok(Tm::Atom(b)),
            None => Ok(Tm::Atom(*a)),
        },
        Tm::Lam { binder, body, .. } => {
            // Filter out shadowed binder from substitution before recursing, and alpha-rename
            // if any active target maps to `DimTarget::Atom(*binder)` to avoid variable capture.
            let filtered_sub;
            let active = if subst.lookup(*binder).is_some() {
                let filtered: Vec<(u32, DimTarget)> = subst
                    .entries()
                    .iter()
                    .copied()
                    .filter(|(a, _)| a != binder)
                    .collect();
                filtered_sub = Subst::new(filtered);
                &filtered_sub
            } else {
                subst
            };
            let captures = active
                .entries()
                .iter()
                .any(|(_, t)| *t == DimTarget::Atom(*binder));
            if captures {
                let fresh = choose_fresh_atom(body, *binder, active)?;
                let rename = Subst::new(vec![(*binder, DimTarget::Atom(fresh))]);
                let renamed = subst_restrict(body, &rename, mode, meter)?;
                let b2 = subst_restrict(&renamed, active, mode, meter)?;
                Ok(Tm::lam(fresh, b2))
            } else {
                let b2 = subst_restrict(body, active, mode, meter)?;
                Ok(Tm::lam(*binder, b2))
            }
        }
        Tm::App { fun, arg, .. } => {
            let f2 = subst_restrict(fun, subst, mode, meter)?;
            let a2 = subst_restrict(arg, subst, mode, meter)?;
            Ok(Tm::app(f2, a2))
        }
        Tm::Pair { fst, snd, .. } => {
            let p1 = subst_restrict(fst, subst, mode, meter)?;
            let p2 = subst_restrict(snd, subst, mode, meter)?;
            Ok(Tm::pair(p1, p2))
        }
        Tm::Var(v) => Ok(Tm::Var(*v)),
        Tm::ClosedId(c) => Ok(Tm::ClosedId(*c)),
        Tm::DimZero => Ok(Tm::DimZero),
        Tm::DimOne => Ok(Tm::DimOne),
        Tm::Nat(n) => Ok(Tm::Nat(*n)),
    };
    meter.leave();
    res
}

fn choose_fresh_atom(body: &Tm, binder: u32, active: &Subst) -> Result<u32, Limit> {
    let mut used = std::collections::BTreeSet::new();
    used.insert(binder);
    for &(k, target) in active.entries() {
        used.insert(k);
        if let DimTarget::Atom(a) = target {
            used.insert(a);
        }
    }
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        match node {
            Tm::Atom(a) => {
                used.insert(*a);
            }
            Tm::Lam { binder: b, body: inner, .. } => {
                used.insert(*b);
                stack.push(inner);
            }
            Tm::App { fun, arg, .. } => {
                stack.push(fun);
                stack.push(arg);
            }
            Tm::Pair { fst, snd, .. } => {
                stack.push(fst);
                stack.push(snd);
            }
            Tm::Var(_) | Tm::ClosedId(_) | Tm::DimZero | Tm::DimOne | Tm::Nat(_) => {}
        }
    }
    let mut cand: u32 = 0;
    loop {
        if !used.contains(&cand) {
            return Ok(cand);
        }
        cand = cand.checked_add(1).ok_or(Limit::StepBudget)?;
    }
}
