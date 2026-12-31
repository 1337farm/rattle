//! W6-I18: Canonical universe `Level` arithmetic with strict sorting/dedup and checked addition.

use std::collections::HashMap;

use crate::w6_i20::{JudgeStop, Limit};

pub const MAX_WRITTEN: u64 = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LevelId(pub u32);

/// Canonical universe level `max(constant, p_0 + k_0, p_1 + k_1, ...)`
/// maintaining strict invariants:
/// 1. `pairs` is strictly sorted by `param` with unique `param` IDs.
/// 2. `constant >= k` for every `(param, k)` in `pairs`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Level {
    pub constant: u64,
    pub pairs: Vec<(u32, u64)>,
}

#[derive(Debug, Default)]
pub struct LevelArena {
    levels: Vec<Level>,
    intern: HashMap<Level, LevelId>,
}

impl LevelArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn canonicalize(&mut self, mut constant: u64, mut pairs: Vec<(u32, u64)>) -> Result<LevelId, JudgeStop> {
        pairs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
        let mut deduped: Vec<(u32, u64)> = Vec::with_capacity(pairs.len());
        for (p, k) in pairs {
            if k > constant {
                constant = k;
            }
            if let Some(last) = deduped.last_mut() {
                if last.0 == p {
                    if k > last.1 {
                        last.1 = k;
                    }
                    continue;
                }
            }
            deduped.push((p, k));
        }
        // Drop any (p, k) dominated if needed; preserve strict invariant constant >= every k.
        let lvl = Level {
            constant,
            pairs: deduped,
        };
        if let Some(&id) = self.intern.get(&lvl) {
            return Ok(id);
        }
        if self.levels.len() >= u32::MAX as usize {
            return Err(JudgeStop::Limit(Limit::Ids));
        }
        let id = LevelId(self.levels.len() as u32);
        self.levels.push(lvl.clone());
        self.intern.insert(lvl, id);
        Ok(id)
    }

    pub fn nat(&mut self, n: u64) -> Result<LevelId, JudgeStop> {
        self.canonicalize(n, Vec::new())
    }

    pub fn param(&mut self, p: u32, offset: u64) -> Result<LevelId, JudgeStop> {
        self.canonicalize(offset, vec![(p, offset)])
    }

    pub fn get(&self, id: LevelId) -> &Level {
        &self.levels[id.0 as usize]
    }

    /// Checked successor: never wraps in release mode!
    pub fn succ(&mut self, id: LevelId) -> Result<LevelId, JudgeStop> {
        let cur = self.levels[id.0 as usize].clone();
        let next_c = cur.constant.checked_add(1).ok_or(JudgeStop::Limit(Limit::Ids))?;
        let mut next_pairs = Vec::with_capacity(cur.pairs.len());
        for (p, k) in cur.pairs {
            let nk = k.checked_add(1).ok_or(JudgeStop::Limit(Limit::Ids))?;
            next_pairs.push((p, nk));
        }
        self.canonicalize(next_c, next_pairs)
    }

    pub fn max(&mut self, a: LevelId, b: LevelId) -> Result<LevelId, JudgeStop> {
        if a == b {
            return Ok(a);
        }
        let la = self.levels[a.0 as usize].clone();
        let lb = self.levels[b.0 as usize].clone();
        let c = la.constant.max(lb.constant);
        let mut pairs = Vec::with_capacity(la.pairs.len() + lb.pairs.len());
        pairs.extend_from_slice(&la.pairs);
        pairs.extend_from_slice(&lb.pairs);
        self.canonicalize(c, pairs)
    }

    pub fn inst_level(&mut self, id: LevelId, subst: &[LevelId]) -> Result<LevelId, JudgeStop> {
        let cur = self.levels[id.0 as usize].clone();
        let mut c = cur.constant;
        let mut pairs = Vec::new();
        for (p, by) in cur.pairs {
            if let Some(&target_id) = subst.get(p as usize) {
                let target = self.levels[target_id.0 as usize].clone();
                let tc = target.constant.checked_add(by).ok_or(JudgeStop::Limit(Limit::Ids))?;
                if tc > c {
                    c = tc;
                }
                for (tp, tk) in target.pairs {
                    let nk = tk.checked_add(by).ok_or(JudgeStop::Limit(Limit::Ids))?;
                    pairs.push((tp, nk));
                }
            } else {
                pairs.push((p, by));
            }
        }
        self.canonicalize(c, pairs)
    }

    pub fn fits_in(&mut self, a: LevelId, b: LevelId) -> Result<bool, JudgeStop> {
        let m = self.max(a, b)?;
        Ok(m == b)
    }

    pub fn check_max_written(&self, id: LevelId) -> Result<(), JudgeStop> {
        if self.get(id).constant > MAX_WRITTEN {
            return Err(JudgeStop::Refusal(crate::w6_i20::No::LevelTooLarge));
        }
        Ok(())
    }
}
