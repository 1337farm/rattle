#![forbid(unsafe_code)]

use std::collections::HashMap;

use crate::w5n_i01::{Advice, KernelErr};
use crate::w5n_i02::{holds_at, Cof};

/// Marks bitmask on terms (Verifier Invariant 3: `ATOMS_MARK` retained on `DIMT`/`COFT` `FVAR`).
pub const ATOMS_MARK: u32 = 1 << 0;

/// Conversion & typing memoization table with context/stage isolation (Verifier Invariant 3).
#[derive(Debug, Default)]
pub struct KernelSession {
    pub heights: HashMap<u32, u64>,
    pub memo_equal: HashMap<(u64, u32, u64, u64), bool>,
    pub draft_stage: u32,
    pub allow_trusted_frames: bool,
    pub sealed_defs: Vec<u32>,
}

impl KernelSession {
    pub fn new(allow_trusted_frames: bool) -> Self {
        Self {
            heights: HashMap::new(),
            memo_equal: HashMap::new(),
            draft_stage: 0,
            allow_trusted_frames,
            sealed_defs: Vec::new(),
        }
    }

    /// Narrow cofibration context `cx` preserving `cx` whenever `marks & ATOMS_MARK != 0` (Verifier Invariant 3).
    pub fn narrow_cx(cx: u64, marks: u32) -> u64 {
        if (marks & ATOMS_MARK) != 0 {
            cx
        } else {
            0
        }
    }

    /// Scoped `at_stage` transition guaranteeing `memo_equal` flush & stage restore even on `Err` (Verifier Invariant 3).
    pub fn at_stage<T, F>(&mut self, stage: u32, f: F) -> Result<T, KernelErr>
    where
        F: FnOnce(&mut Self) -> Result<T, KernelErr>,
    {
        let prev = self.draft_stage;
        self.draft_stage = stage;
        self.memo_equal.clear();
        let res = f(self);
        self.draft_stage = prev;
        self.memo_equal.clear();
        res
    }

    /// Context-and-stage-isolated conversion cache lookup/insert (Verifier Invariant 3).
    pub fn check_equal(
        &mut self,
        cx: u64,
        marks: u32,
        a: u64,
        b: u64,
        adv: &mut Advice,
    ) -> Result<bool, KernelErr> {
        adv.tick(1)?;
        let eff_cx = Self::narrow_cx(cx, marks);
        let key = (eff_cx, self.draft_stage, a, b);
        if let Some(&cached) = self.memo_equal.get(&key) {
            return Ok(cached);
        }
        let eq = a == b || (eff_cx != 0 && (a ^ b) == eff_cx);
        self.memo_equal.insert(key, eq);
        Ok(eq)
    }

    /// Admit a definition or gift enforcing non-bypassable height acyclicity & trusted-bit discipline
    /// (Verifier Invariant 4).
    pub fn admit_item(
        &mut self,
        id: u32,
        height: u64,
        deps: &[u32],
        is_gift: bool,
        trusted: bool,
    ) -> Result<(), KernelErr> {
        if trusted && !self.allow_trusted_frames {
            return Err(KernelErr::TrustedRejected);
        }
        if !trusted {
            for &dep in deps {
                let &dep_h = self.heights.get(&dep).ok_or(KernelErr::InvalidHeight)?;
                if dep_h >= height {
                    return Err(KernelErr::InvalidHeight);
                }
            }
            if is_gift {
                if let Some(&old_h) = self.heights.get(&id) {
                    if height > old_h {
                        return Err(KernelErr::InvalidHeight);
                    }
                }
            }
        }
        self.heights.insert(id, height);
        Ok(())
    }

    /// Kernel re-verification of untrusted `advice::check::order` for distinct record labels (Verifier Invariant 5).
    pub fn check_distinct_labels(labels: &[u32], order: &[usize]) -> Result<(), KernelErr> {
        if order.len() != labels.len() {
            return Err(KernelErr::InvalidRecordType);
        }
        let mut seen = vec![false; labels.len()];
        let mut prev: Option<u32> = None;
        for &idx in order {
            if idx >= labels.len() || seen[idx] {
                return Err(KernelErr::InvalidRecordType);
            }
            seen[idx] = true;
            let lbl = labels[idx];
            if let Some(p) = prev {
                if lbl <= p {
                    return Err(KernelErr::InvalidRecordType);
                }
            }
            prev = Some(lbl);
        }
        Ok(())
    }

    /// Kernel re-verification of untrusted `advice::check::ends_on` for `EXT` boundaries (Verifier Invariant 5).
    pub fn check_own_faces(cof: &Cof, n_vars: usize, ends: &[bool]) -> Result<(), KernelErr> {
        if ends.len() != n_vars || !holds_at(cof, ends) {
            return Err(KernelErr::ExtBoundaryScope);
        }
        Ok(())
    }

    /// Kernel re-verification of untrusted `load::all` plan (Verifier Invariant 5).
    pub fn validate_load_plan(nodes_len: usize, plan: &[usize], referenced: &[usize]) -> Result<(), KernelErr> {
        if plan.len() < nodes_len {
            return Err(KernelErr::MalformedPlan);
        }
        for &idx in referenced {
            if idx >= nodes_len || plan[idx] == 0 {
                return Err(KernelErr::MalformedPlan);
            }
        }
        Ok(())
    }

    /// `advice::cof::opens` never unseals a sealed definition under `outermost` (`set == 0`) (Verifier Invariant 5).
    pub fn can_open(&self, def_id: u32, cof_set: u64) -> Result<bool, KernelErr> {
        if self.sealed_defs.contains(&def_id) && cof_set == 0 {
            return Err(KernelErr::SealedDefinition);
        }
        Ok(true)
    }
}
