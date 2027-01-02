//! W6-I16: Proposition symbols, acyclic entailment order, and minimal assumption spans
//! (pure-`std` implementation corresponding to `antt/kernels/judge/src/held.rs`).

use std::collections::BTreeMap;

use crate::w6_i14::SymId;
use crate::w6_i20::{JudgeStop, Limit, Meter, No};

pub const JUDGE_SLICE_ID: &str = "W6-I16";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Held(pub u32);

impl Held {
    pub const NONE: Held = Held(0);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolInfo {
    pub id: SymId,
    /// Sorted `(word_idx, bitmask)` rows representing all symbols entailed by `id` (including self).
    pub below: BTreeMap<u32, u32>,
}

#[derive(Debug, Default)]
pub struct SymbolTable {
    infos: Vec<SymbolInfo>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn install_symbol(&mut self, bound: &[SymId], meter: &mut Meter) -> Result<SymId, JudgeStop> {
        meter.tick(1)?;
        let raw = self.infos.len();
        if raw >= u32::MAX as usize {
            return Err(JudgeStop::Limit(Limit::Ids));
        }
        let mut below: BTreeMap<u32, u32> = BTreeMap::new();
        // Self-entailment (reflexive)
        let word = (raw as u32) / 32;
        let bit = 1u32 << ((raw as u32) % 32);
        below.insert(word, bit);

        // Strictly acyclic: bound symbols must already exist (`q.0 < raw`).
        for &q in bound {
            meter.tick(1)?;
            let Some(info) = self.infos.get(q.0 as usize) else {
                return Err(JudgeStop::Refusal(No::ExtBoundaryScope));
            };
            for (&w, &mask) in &info.below {
                let entry = below.entry(w).or_insert(0);
                *entry |= mask;
            }
        }
        let id = SymId(raw as u32);
        self.infos.push(SymbolInfo { id, below });
        Ok(id)
    }

    pub fn entails(&self, p: SymId, q: SymId) -> bool {
        let Some(info) = self.infos.get(p.0 as usize) else {
            return false;
        };
        let word = q.0 / 32;
        let bit = 1u32 << (q.0 % 32);
        info.below.get(&word).is_some_and(|m| (*m & bit) != 0)
    }

    pub fn assumes_all(&self, held: &[SymId], q: SymId, meter: &mut Meter) -> Result<bool, JudgeStop> {
        for &h in held {
            meter.tick(1)?;
            if self.entails(h, q) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Returns only maximal elements not already entailed by a greater symbol in `syms`.
    pub fn minimize(&self, mut syms: Vec<SymId>) -> Vec<SymId> {
        syms.sort_unstable_by(|a, b| b.cmp(a));
        syms.dedup();
        let mut kept: Vec<SymId> = Vec::with_capacity(syms.len());
        for s in syms {
            if !kept.iter().any(|&k| self.entails(k, s)) {
                kept.push(s);
            }
        }
        kept
    }
}

pub fn verify_judge_slice_16() -> bool {
    let mut t = SymbolTable::new();
    let mut m = Meter::new(100, 16);
    let Ok(p0) = t.install_symbol(&[], &mut m) else { return false; };
    let Ok(p1) = t.install_symbol(&[p0], &mut m) else { return false; };
    let Ok(p2) = t.install_symbol(&[p1], &mut m) else { return false; };
    t.entails(p2, p0) && !t.entails(p0, p2) && t.minimize(vec![p0, p2]) == vec![p2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_16() {
        assert!(verify_judge_slice_16());
        let mut t = SymbolTable::new();
        let mut m = Meter::new(100, 16);
        assert_eq!(
            t.install_symbol(&[SymId(9)], &mut m),
            Err(JudgeStop::Refusal(No::ExtBoundaryScope))
        );
    }
}
