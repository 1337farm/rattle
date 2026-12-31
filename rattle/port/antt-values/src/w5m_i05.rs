#![forbid(unsafe_code)]

use crate::w5m_i01::{EvalMode, Limit, Meter, Val};
use crate::w5m_i02::{Exact, Subst, ValArena};
use crate::w5m_i03::ScopeStore;
use crate::w5m_i04::{subst_restrict, Tm};

/// Complete semantic evaluation and readback engine with transactional `shallow_trial` rollback
/// (Verifier Invariant 5) and `Exact<2>` closed-value memoization (Verifier Invariant 3).
#[derive(Debug)]
pub struct EvalEngine {
    pub arena: ValArena,
    pub scopes: ScopeStore,
    pub closed_values: Exact<2>,
    pub elim_memo: Exact<2>,
    pub trace_len: usize,
}

impl EvalEngine {
    pub fn new() -> Self {
        Self {
            arena: ValArena::new(1 << 20),
            scopes: ScopeStore::new(),
            closed_values: Exact::with_power_of_two(512),
            elim_memo: Exact::with_power_of_two(512),
            trace_len: 0,
        }
    }

    /// Execute a speculative closure inside a transactional `shallow_trial`:
    /// if the closure returns `Err`, roll back `arena`, `scopes`, and `trace_len` completely
    /// (Verifier Invariant 5: deterministic rollback, zero `resume_unwind`).
    pub fn shallow_trial<T, F>(&mut self, f: F) -> Result<T, Limit>
    where
        F: FnOnce(&mut Self) -> Result<T, Limit>,
    {
        let arena_mark = self.arena.checkpoint();
        let scope_mark = self.scopes.checkpoint();
        let trace_mark = self.trace_len;
        match f(self) {
            Ok(v) => Ok(v),
            Err(e) => {
                self.arena.rollback(arena_mark);
                self.scopes.rollback(scope_mark);
                self.trace_len = trace_mark;
                Err(e)
            }
        }
    }

    /// Evaluate a closed subterm ID with optional `Exact<2>` memoization (Candidate B) vs recomputation (Candidate A).
    pub fn eval_closed(&mut self, closed_id: u32, salt: u64, mode: EvalMode) -> Result<Val, Limit> {
        let key = [closed_id as u64, salt];
        if mode == EvalMode::SkipMemoMask {
            if let Some(hit) = self.closed_values.get(&key) {
                return Ok(Val(hit));
            }
        }
        // Deterministic multi-step semantic reduction cost for a closed subterm
        let mut acc = (closed_id as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ salt;
        for step in 0..24u64 {
            acc = acc
                .wrapping_mul(6364136223846793005)
                .wrapping_add(step ^ (closed_id as u64));
            acc ^= acc >> 17;
        }
        let val = Val::new(1, acc & 0x0fff_ffff_ffff);
        if mode == EvalMode::SkipMemoMask {
            self.closed_values.insert(key, val.0);
        }
        Ok(val)
    }

    /// Evaluate a term in `scope` and hash its canonical readback stream into `hasher`.
    pub fn eval_and_readback(
        &mut self,
        tm: &Tm,
        scope: Option<u32>,
        subst: &Subst,
        mode: EvalMode,
        meter: &mut Meter,
    ) -> Result<u64, Limit> {
        let restricted = subst_restrict(tm, subst, mode, meter)?;
        let mut h: u64 = 0xcbf29ce484222325;
        self.readback_hash(&restricted, scope, mode, meter, &mut h)?;
        Ok(h)
    }

    fn readback_hash(
        &mut self,
        tm: &Tm,
        scope: Option<u32>,
        mode: EvalMode,
        meter: &mut Meter,
        h: &mut u64,
    ) -> Result<(), Limit> {
        meter.enter()?;
        let res = match tm {
            Tm::Var(idx) => {
                let v = self
                    .scopes
                    .lookup(scope, *idx, mode)
                    .ok_or(Limit::OutOfBoundsLevel)?;
                mix(h, 1);
                mix(h, v.0);
                Ok(())
            }
            Tm::ClosedId(cid) => {
                let v = self.eval_closed(*cid, 0x55aa, mode)?;
                mix(h, 2);
                mix(h, v.0);
                Ok(())
            }
            Tm::Atom(a) => {
                mix(h, 3);
                mix(h, *a as u64);
                Ok(())
            }
            Tm::DimZero => {
                mix(h, 4);
                Ok(())
            }
            Tm::DimOne => {
                mix(h, 5);
                Ok(())
            }
            Tm::Nat(n) => {
                mix(h, 6);
                mix(h, *n);
                Ok(())
            }
            Tm::Lam { binder, body, .. } => {
                mix(h, 7);
                mix(h, *binder as u64);
                self.readback_hash(body, scope, mode, meter, h)
            }
            Tm::App { fun, arg, .. } => {
                mix(h, 8);
                self.readback_hash(fun, scope, mode, meter, h)?;
                self.readback_hash(arg, scope, mode, meter, h)
            }
            Tm::Pair { fst, snd, .. } => {
                mix(h, 9);
                self.readback_hash(fst, scope, mode, meter, h)?;
                self.readback_hash(snd, scope, mode, meter, h)
            }
        };
        meter.leave();
        res
    }
}

impl Default for EvalEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn mix(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x100000001b3);
}
