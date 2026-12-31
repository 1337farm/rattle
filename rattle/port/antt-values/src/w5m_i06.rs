#![forbid(unsafe_code)]

use crate::w5m_i01::{EvalMode, Meter, Val};
use crate::w5m_i02::{DimTarget, Subst};
use crate::w5m_i04::Tm;
use crate::w5m_i05::EvalEngine;

/// Pre-built workload for `WP5M-ABBA-01`:
/// `N = 4_096` iterations over depth-64 binder chains with 128 closed subterms & 64 dimension substitutions.
#[derive(Debug, Clone)]
pub struct ValuesWorkload {
    pub terms: Vec<Tm>,
    pub substs: Vec<Subst>,
}

impl ValuesWorkload {
    pub fn generate() -> Self {
        // Build 128 reusable closed subterms plus deep trees with sparse atoms
        let mut terms = Vec::with_capacity(128);
        for i in 0..128u32 {
            // Mix deep De Bruijn variable lookups (indices 32..63), closed subterms, and sparse atoms
            let deep_var = Tm::Var(32 + (i % 32));
            let closed = Tm::ClosedId(i % 64);
            let atom_tree = if i % 8 == 0 {
                // Only 1 in 8 trees contains an active atom in 0..12; the rest are disjoint from subst
                Tm::pair(Tm::Atom(i % 12), Tm::Nat(i as u64))
            } else {
                Tm::pair(
                    Tm::pair(Tm::Nat(i as u64), Tm::ClosedId((i + 7) % 64)),
                    Tm::pair(Tm::Var(40 + (i % 24)), Tm::ClosedId((i + 13) % 64)),
                )
            };
            let full = Tm::app(
                Tm::app(deep_var, closed),
                Tm::pair(atom_tree.clone(), atom_tree),
            );
            terms.push(full);
        }

        let mut substs = Vec::with_capacity(64);
        for s in 0..64u32 {
            let pairs = vec![
                (s % 12, DimTarget::One),
                ((s + 3) % 12, DimTarget::Atom((s + 5) % 12)),
            ];
            substs.push(Subst::new(pairs));
        }

        Self { terms, substs }
    }

    /// Execute `iters` evaluations (default `4_096`) over a depth-64 binder chain and return
    /// the exact canonical FNV-1a parity checksum over the readback stream.
    pub fn run(&self, mode: EvalMode, iters: usize) -> u64 {
        let mut engine = EvalEngine::new();
        let mut scope = None;
        for depth in 0..64u64 {
            let id = engine.scopes.push(scope, Val::new(2, depth * 17 + 3));
            scope = Some(id);
        }
        let mut meter = Meter::new(10_000_000, 128);
        let mut combined: u64 = 0xcbf29ce484222325;
        for i in 0..iters {
            let tm = &self.terms[i % self.terms.len()];
            let sub = &self.substs[i % self.substs.len()];
            if let Ok(h) = engine.eval_and_readback(tm, scope, sub, mode, &mut meter) {
                combined ^= h;
                combined = combined.wrapping_mul(0x100000001b3);
            }
        }
        combined
    }
}
