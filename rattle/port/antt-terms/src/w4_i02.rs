#![forbid(unsafe_code)]

use std::hash::{Hash, Hasher};

use crate::w4_i01::LEVEL_LIMIT;

/// Universe level parameter handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LevelParam(pub u32);

/// Inline-or-spilled storage for `(LevelParam, u64)` summands (Verifier Invariant 3).
#[derive(Debug, Clone)]
pub enum InlineBuf {
    Inline {
        len: u8,
        first: (LevelParam, u64),
    },
    Spilled(Vec<(LevelParam, u64)>),
}

impl InlineBuf {
    pub fn as_slice(&self) -> &[(LevelParam, u64)] {
        match self {
            InlineBuf::Inline { len: 0, .. } => &[],
            InlineBuf::Inline { first, .. } => core::slice::from_ref(first),
            InlineBuf::Spilled(v) => v.as_slice(),
        }
    }
}

/// Saturated max-plus universe level normal form `max(constant, α₁ + k₁, ..., αₘ + kₘ)`
/// enforcing Verifier Invariant 3:
/// - `params` strictly sorted ascending by `LevelParam`
/// - `k <= constant` for every `(α, k)`
/// - `constant <= LEVEL_LIMIT` (non-wrapping `plus`)
/// - identical `PartialEq`/`Eq`/`Hash` across `InlineBuf::Inline` and `InlineBuf::Spilled`.
#[derive(Debug, Clone)]
pub struct Level {
    pub constant: u64,
    pub params: InlineBuf,
}

impl PartialEq for Level {
    fn eq(&self, other: &Self) -> bool {
        self.constant == other.constant && self.params.as_slice() == other.params.as_slice()
    }
}

impl Eq for Level {}

impl Hash for Level {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.constant.hash(state);
        self.params.as_slice().hash(state);
    }
}

impl Level {
    pub fn constant(n: u64) -> Option<Self> {
        if n > LEVEL_LIMIT {
            return None;
        }
        Some(Self {
            constant: n,
            params: InlineBuf::Inline {
                len: 0,
                first: (LevelParam(0), 0),
            },
        })
    }

    /// Normalize arbitrary unordered/duplicate summands into saturated max-plus normal form.
    pub fn from_summands(mut constant: u64, raw_params: &[(LevelParam, u64)]) -> Option<Self> {
        if constant > LEVEL_LIMIT {
            return None;
        }
        let mut sorted: Vec<(LevelParam, u64)> = raw_params.to_vec();
        sorted.sort_by_key(|(p, _)| *p);
        let mut merged: Vec<(LevelParam, u64)> = Vec::with_capacity(sorted.len());
        for (p, k) in sorted {
            if k > LEVEL_LIMIT {
                return None;
            }
            if k > constant {
                constant = k;
            }
            if let Some(last) = merged.last_mut() {
                if last.0 == p {
                    if k > last.1 {
                        last.1 = k;
                    }
                    continue;
                }
            }
            merged.push((p, k));
        }
        let params = match merged.len() {
            0 => InlineBuf::Inline {
                len: 0,
                first: (LevelParam(0), 0),
            },
            1 => InlineBuf::Inline {
                len: 1,
                first: merged[0],
            },
            _ => InlineBuf::Spilled(merged),
        };
        Some(Self { constant, params })
    }

    pub fn plus(&self, k: u64) -> Option<Self> {
        let new_c = self.constant.checked_add(k)?;
        if new_c > LEVEL_LIMIT {
            return None;
        }
        let mut next = Vec::with_capacity(self.params.as_slice().len());
        for &(p, off) in self.params.as_slice() {
            let new_off = off.checked_add(k)?;
            if new_off > LEVEL_LIMIT {
                return None;
            }
            next.push((p, new_off));
        }
        Self::from_summands(new_c, &next)
    }

    pub fn is_normal_form(&self) -> bool {
        let ps = self.params.as_slice();
        self.constant <= LEVEL_LIMIT
            && ps.windows(2).all(|w| w[0].0 < w[1].0)
            && ps.iter().all(|&(_, k)| k <= self.constant)
    }
}
