#![forbid(unsafe_code)]

use std::collections::HashSet;

use crate::w5l_i01::{Name, TreeMode};

/// Binding origin for `Task::in_reach` (Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Written,
    Given,
    Blank,
    Generated,
    Inserted,
}

/// Context entry metadata for `Task`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextEntry {
    pub instance: bool,
}

/// Written variable metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenVar {
    pub entry_idx: u32,
    pub slot: u32,
    pub name: Name,
    pub origin: Origin,
}

/// Tactic call task with bounds-safe `in_reach` (Verifier Invariant 5).
#[derive(Debug, Clone, Default)]
pub struct Task {
    pub entries: Vec<ContextEntry>,
    pub written: Vec<WrittenVar>,
    pub barred: Vec<u32>,
}

impl Task {
    /// Compute strictly increasing, duplicate-free reachable entry indices enforcing Verifier Invariant 5:
    /// - Out-of-bounds `barred` indices ignored safely (zero panics);
    /// - `Written`/`Given` deduplicated by `name` keeping highest-`slot` non-barred entry;
    /// - `Blank` ignored without shadowing earlier bindings;
    /// - `Generated`/`Inserted` kept without name deduplication;
    /// - Unwritten `instance` entries interleaved in ascending index order.
    pub fn in_reach(&self, mode: TreeMode) -> Vec<u32> {
        let max_written = self
            .written
            .iter()
            .map(|w| w.entry_idx as usize + 1)
            .max()
            .unwrap_or(0);
        let count = self.entries.len().max(max_written);

        // Flags: bit 0 = barred/taken, bit 1 = named/seen
        let mut flags = vec![0u8; count];
        for &b in &self.barred {
            if let Some(slot) = flags.get_mut(b as usize) {
                *slot |= 1;
            }
        }

        let mut sorted = self.written.clone();
        sorted.sort_by_key(|w| (w.slot, w.entry_idx));

        let mut kept: Vec<u32> = Vec::new();
        match mode {
            TreeMode::Baseline => {
                let mut seen_names: HashSet<Name> = HashSet::new();
                for w in sorted.iter().rev() {
                    let idx = w.entry_idx as usize;
                    if idx >= count || (flags[idx] & 1) != 0 {
                        continue;
                    }
                    match w.origin {
                        Origin::Blank => {}
                        Origin::Written | Origin::Given => {
                            if seen_names.insert(w.name) {
                                flags[idx] |= 2;
                                kept.push(w.entry_idx);
                            }
                        }
                        Origin::Generated | Origin::Inserted => {
                            flags[idx] |= 2;
                            kept.push(w.entry_idx);
                        }
                    }
                }
            }
            TreeMode::HoistedBitset => {
                if sorted.len() <= 32 {
                    let mut seen_small: Vec<Name> = Vec::with_capacity(sorted.len());
                    for w in sorted.iter().rev() {
                        let idx = w.entry_idx as usize;
                        if idx >= count || (flags[idx] & 1) != 0 {
                            continue;
                        }
                        match w.origin {
                            Origin::Blank => {}
                            Origin::Written | Origin::Given => {
                                if !seen_small.contains(&w.name) {
                                    seen_small.push(w.name);
                                    flags[idx] |= 2;
                                    kept.push(w.entry_idx);
                                }
                            }
                            Origin::Generated | Origin::Inserted => {
                                flags[idx] |= 2;
                                kept.push(w.entry_idx);
                            }
                        }
                    }
                } else {
                    let mut seen_names: HashSet<Name> = HashSet::with_capacity(sorted.len());
                    for w in sorted.iter().rev() {
                        let idx = w.entry_idx as usize;
                        if idx >= count || (flags[idx] & 1) != 0 {
                            continue;
                        }
                        match w.origin {
                            Origin::Blank => {}
                            Origin::Written | Origin::Given => {
                                if seen_names.insert(w.name) {
                                    flags[idx] |= 2;
                                    kept.push(w.entry_idx);
                                }
                            }
                            Origin::Generated | Origin::Inserted => {
                                flags[idx] |= 2;
                                kept.push(w.entry_idx);
                            }
                        }
                    }
                }
            }
        }

        for (i, entry) in self.entries.iter().enumerate() {
            if entry.instance && (flags[i] & 1) == 0 && (flags[i] & 2) == 0 {
                kept.push(i as u32);
            }
        }
        kept.sort_unstable();
        kept.dedup();
        kept
    }
}
