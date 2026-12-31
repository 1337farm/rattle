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
            // Filter out shadowed binder from substitution before recursing
            if subst.lookup(*binder).is_some() {
                let filtered: Vec<(u32, DimTarget)> = subst
                    .entries()
                    .iter()
                    .copied()
                    .filter(|(a, _)| a != binder)
                    .collect();
                let sub2 = Subst::new(filtered);
                let b2 = subst_restrict(body, &sub2, mode, meter)?;
                Ok(Tm::lam(*binder, b2))
            } else {
                let b2 = subst_restrict(body, subst, mode, meter)?;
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
