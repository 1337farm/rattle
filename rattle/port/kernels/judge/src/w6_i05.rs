//! W6-I05: Pure-std bytecode lowering IR (`Reg`, `Entry`, `Op`, `Lowered`) with fuel-bounded fallback.

use crate::w6_i15::WordsHasher;

pub const JUDGE_SLICE_ID: &str = "W6-I05";

/// Virtual register index in lowered judge code.
pub type Reg = u32;

/// Maximum register slots permitted in a single lowered frame.
pub const MOST_SLOTS: usize = 4096;

/// Default lowering fuel before falling back to `Op::Tree`.
pub const FUEL: u32 = 2000;

/// Entry kind for a lowered code block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Thunk,
    Closure,
    Cases,
    Body,
}

/// Abstract lowering instruction for the pure-std judge evaluator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Load a constant slot into `dst`.
    Const { dst: Reg, slot: u32 },
    /// Copy register `src` into `dst`.
    Move { dst: Reg, src: Reg },
    /// Apply `callee` to `arg`, storing the result into `dst`.
    App { dst: Reg, callee: Reg, arg: Reg },
    /// Return register `src`.
    Ret { src: Reg },
    /// Fuel-exhausted fallback delegating directly to the tree evaluator.
    Tree { node: u32 },
}

/// Lowered instruction buffer with fuel tracking and hot-entry hit counting.
#[derive(Debug, Clone)]
pub struct Lowered {
    pub entry: Entry,
    pub ops: Vec<Op>,
    pub slots: usize,
    pub fuel_left: u32,
    pub hits: u64,
    pub fell_back: bool,
}

impl Lowered {
    /// Create a fresh lowered buffer for `entry` with default `FUEL`.
    #[must_use]
    pub fn new(entry: Entry) -> Self {
        Self {
            entry,
            ops: Vec::new(),
            slots: 0,
            fuel_left: FUEL,
            hits: 0,
            fell_back: false,
        }
    }

    /// Reset instructions, slot count, fuel, and fallback flag while preserving `entry`.
    pub fn reset(&mut self) {
        self.ops.clear();
        self.slots = 0;
        self.fuel_left = FUEL;
        self.hits = 0;
        self.fell_back = false;
    }

    /// Record an execution hit against this lowered block.
    pub fn record_hit(&mut self) {
        self.hits = self.hits.saturating_add(1);
    }

    /// Allocate a register slot if below `MOST_SLOTS`.
    pub fn alloc_slot(&mut self) -> Option<Reg> {
        if self.slots >= MOST_SLOTS {
            return None;
        }
        let reg = self.slots as Reg;
        self.slots += 1;
        Some(reg)
    }

    /// Emit `op` while fuel and slot limits hold; otherwise emit `Op::Tree { node }` and mark fallback.
    pub fn lower(&mut self, op: Op, fallback_node: u32) -> bool {
        if self.fell_back {
            return false;
        }
        if self.fuel_left == 0 || self.slots > MOST_SLOTS {
            self.ops.push(Op::Tree {
                node: fallback_node,
            });
            self.fell_back = true;
            return false;
        }
        self.fuel_left -= 1;
        self.ops.push(op);
        true
    }
}

pub fn verify_judge_slice_05() -> bool {
    let mut lowered = Lowered::new(Entry::Body);
    let r0 = lowered.alloc_slot();
    let emitted = r0.is_some()
        && lowered.lower(
            Op::Const {
                dst: r0.unwrap_or(0),
                slot: 1,
            },
            42,
        );
    lowered.record_hit();
    lowered.fuel_left = 0;
    let fallback_triggered = !lowered.lower(
        Op::Ret {
            src: r0.unwrap_or(0),
        },
        99,
    ) && lowered.fell_back
        && matches!(lowered.ops.last(), Some(Op::Tree { node: 99 }));
    lowered.reset();
    let reset_ok = lowered.ops.is_empty() && lowered.fuel_left == FUEL && !lowered.fell_back;
    let mut h = WordsHasher::new(0x5750_364A);
    h.mix(5u64);
    h.mix(u64::from(emitted && fallback_triggered && reset_ok));
    emitted && fallback_triggered && reset_ok && h.finish() != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_05() {
        assert_eq!(JUDGE_SLICE_ID, "W6-I05");
        assert!(verify_judge_slice_05());
    }

    #[test]
    fn slot_cap_enforced() {
        let mut lowered = Lowered::new(Entry::Thunk);
        lowered.slots = MOST_SLOTS;
        assert_eq!(lowered.alloc_slot(), None);
    }
}
