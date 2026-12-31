#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::w5k_i01::{EngineMode, Pat, PatPlace, Slot, Why};

/// Inline 64-bit bitset for fast slot membership checks (`WP5K-ABBA-01` Candidate B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SlotMask {
    low: u64,
    high: u64,
}

impl SlotMask {
    pub fn empty() -> Self {
        Self { low: 0, high: 0 }
    }

    #[inline]
    pub fn insert(&mut self, slot: Slot) {
        let idx = slot.0;
        if idx < 64 {
            self.low |= 1u64 << idx;
        } else if idx < 128 {
            self.high |= 1u64 << (idx - 64);
        }
    }

    #[inline]
    pub fn contains(&self, slot: Slot) -> bool {
        let idx = slot.0;
        if idx < 64 {
            (self.low & (1u64 << idx)) != 0
        } else if idx < 128 {
            (self.high & (1u64 << (idx - 64))) != 0
        } else {
            false
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.low == 0 && self.high == 0
    }

    #[inline]
    pub fn union(self, other: Self) -> Self {
        Self {
            low: self.low | other.low,
            high: self.high | other.high,
        }
    }
}

/// Shared clause reachability tally (Verifier Invariant 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    pub clause: u32,
    pub copied: bool,
    pub ends: u32,
    pub overlaps: u32,
}

impl Tally {
    pub fn new(clause: u32, copied: bool) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            clause,
            copied,
            ends: 0,
            overlaps: 0,
        }))
    }

    pub fn is_a_copy(&self) -> bool {
        self.copied
    }

    pub fn record_leaf(&mut self) {
        self.ends = self.ends.saturating_add(1);
    }

    pub fn record_overlap(&mut self) {
        self.overlaps = self.overlaps.saturating_add(1);
    }

    /// Verifier Invariant 1: `every_clause_has_its_leaf` (`ends == 1 || copied` when single-leaf,
    /// and copied clauses reaching 0 leaves raise `Why::CoversNothing`, while uncopied clauses
    /// reaching 0 leaves raise `Why::Unreachable`).
    pub fn finalize(&self) -> Result<(), Why> {
        if self.ends == 0 {
            if self.copied {
                return Err(Why::CoversNothing(self.clause));
            }
            return Err(Why::Unreachable(self.clause));
        }
        Ok(())
    }
}

/// A live pattern matrix row.
#[derive(Debug, Clone)]
pub struct Alive {
    pub clause: u32,
    pub tally: Rc<RefCell<Tally>>,
    pub open: Vec<(Slot, Pat, PatPlace)>,
    pub mask: SlotMask,
    pub max_slot: u32,
}

impl Alive {
    pub fn new(
        clause: u32,
        copied: bool,
        mut open: Vec<(Slot, Pat, PatPlace)>,
        mode: EngineMode,
    ) -> Self {
        let mut mask = SlotMask::empty();
        let mut max_slot = 0u32;
        for (slot, pat, _) in &open {
            if slot.0 > max_slot {
                max_slot = slot.0;
            }
            if !pat.is_irrefutable() {
                mask.insert(*slot);
            }
        }
        if mode == EngineMode::SlotBitset {
            open.sort_by_key(|(s, _, _)| s.0);
        }
        Self {
            clause,
            tally: Tally::new(clause, copied),
            open,
            mask,
            max_slot,
        }
    }

    pub fn with_shared_tally(
        clause: u32,
        tally: Rc<RefCell<Tally>>,
        mut open: Vec<(Slot, Pat, PatPlace)>,
        mode: EngineMode,
    ) -> Self {
        let mut mask = SlotMask::empty();
        let mut max_slot = 0u32;
        for (slot, pat, _) in &open {
            if slot.0 > max_slot {
                max_slot = slot.0;
            }
            if !pat.is_irrefutable() {
                mask.insert(*slot);
            }
        }
        if mode == EngineMode::SlotBitset {
            open.sort_by_key(|(s, _, _)| s.0);
        }
        Self {
            clause,
            tally,
            open,
            mask,
            max_slot,
        }
    }

    pub fn is_a_copy(&self) -> bool {
        self.tally.borrow().is_a_copy()
    }

    /// Look up the pattern for `slot` using Candidate A (linear scan) or Candidate B (binary search).
    pub fn get_pat(&self, slot: Slot, mode: EngineMode) -> Option<&Pat> {
        match mode {
            EngineMode::Linear => self
                .open
                .iter()
                .find(|(s, _, _)| *s == slot)
                .map(|(_, p, _)| p),
            EngineMode::SlotBitset => self
                .open
                .binary_search_by_key(&slot.0, |(s, _, _)| s.0)
                .ok()
                .map(|idx| &self.open[idx].1),
        }
    }

    /// Returns whether this row has any refutable pattern remaining.
    pub fn is_fully_matched(&self, mode: EngineMode) -> bool {
        match mode {
            EngineMode::Linear => self.open.iter().all(|(_, p, _)| p.is_irrefutable()),
            EngineMode::SlotBitset => {
                if self.max_slot < 128 {
                    self.mask.is_empty()
                } else {
                    self.open.iter().all(|(_, p, _)| p.is_irrefutable())
                }
            }
        }
    }

    /// Returns the sorted set of slots constrained by refutable patterns in this row.
    /// Candidate A uses `HashSet<Slot>`, Candidate B uses `Vec<bool>` indexed by slot.
    pub fn covers(&self, slot_bound: usize, mode: EngineMode) -> Vec<Slot> {
        match mode {
            EngineMode::Linear => {
                let mut seen: HashSet<Slot> = HashSet::new();
                for (slot, pat, _) in &self.open {
                    if !pat.is_irrefutable() {
                        seen.insert(*slot);
                    }
                }
                let mut out: Vec<Slot> = seen.into_iter().collect();
                out.sort();
                out
            }
            EngineMode::SlotBitset => {
                let mut flags = vec![false; slot_bound];
                let mut overflow: Vec<Slot> = Vec::new();
                for (slot, pat, _) in &self.open {
                    if !pat.is_irrefutable() {
                        let idx = slot.0 as usize;
                        if idx < slot_bound {
                            flags[idx] = true;
                        } else {
                            overflow.push(*slot);
                        }
                    }
                }
                let mut out = Vec::new();
                for (idx, &set) in flags.iter().enumerate() {
                    if set {
                        out.push(Slot(idx as u32));
                    }
                }
                if !overflow.is_empty() {
                    overflow.sort();
                    overflow.dedup();
                    out.extend(overflow);
                }
                out
            }
        }
    }
}
