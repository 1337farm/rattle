#![forbid(unsafe_code)]

use std::hash::{BuildHasher, Hasher};

/// Scratch handle boundary (`1 << 30`, Verifier Invariant 2).
pub const SCRATCH: u32 = 1 << 30;
/// Published item ID upper bound (`1 << 31`, Verifier Invariant 4).
pub const IDS_END: u32 = 1 << 31;
/// Maximum valid ID (`u32::MAX - 1`, Verifier Invariant 2).
pub const MAX_IDS: u32 = u32::MAX - 1;
/// Maximum valid universe level constant (`1 << 62`, Verifier Invariant 3).
pub const LEVEL_LIMIT: u64 = 1u64 << 62;

/// Execution mode for `WP4-ABBA-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermsMode {
    /// Candidate A: RefCell-guarded table + unspecialized interning & validation.
    Baseline,
    /// Candidate B: flat const_levels[32] fast-path + zero-RefCell snapshot reads + hot-variant validation.
    FastIntern,
}

/// Resource / soundness refusal error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Ids,
    Stack,
    LevelOverflow,
    IndexOverflow,
    CycleOrDangling,
}

/// Compact 4-byte handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TmId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ix(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LevelId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DefId(pub u32);

/// Checked De Bruijn arithmetic (Verifier Invariant 1: never wraps in debug or release).
pub fn raised(i: u32, by: u32) -> Result<u32, Resource> {
    i.checked_add(by).ok_or(Resource::IndexOverflow)
}

pub fn ix_at(depth: u32, level: u32) -> Result<u32, Resource> {
    if level >= depth {
        return Err(Resource::IndexOverflow);
    }
    Ok(depth - 1 - level)
}

/// Deterministic length-framed Fx-style hasher (Verifier Invariant 5: `[1]` != `[1, 0]`).
#[derive(Debug, Clone)]
pub struct FixedHasher {
    hash: u64,
}

impl FixedHasher {
    pub fn new() -> Self {
        Self { hash: 0 }
    }

    #[inline]
    fn mix(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Default for FixedHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Hasher for FixedHasher {
    fn finish(&self) -> u64 {
        self.hash
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.mix(u64::from_le_bytes([
                c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7],
            ]));
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            let mut tail = [0u8; 8];
            tail[..rem.len()].copy_from_slice(rem);
            self.mix(u64::from_le_bytes(tail));
        }
        // Length framing prevents `[1]` colliding with `[1, 0]` (Verifier Invariant 5).
        self.mix(bytes.len() as u64);
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FixedState;

impl BuildHasher for FixedState {
    type Hasher = FixedHasher;

    fn build_hasher(&self) -> Self::Hasher {
        FixedHasher::new()
    }
}

/// Bounded non-aborting stack budget probe (Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackBudget {
    pub current: usize,
    pub limit: usize,
    pub unlimited: bool,
}

impl StackBudget {
    pub const UNLIMITED: Self = Self {
        current: 0,
        limit: usize::MAX,
        unlimited: true,
    };

    pub fn new(limit: usize) -> Self {
        Self {
            current: 0,
            limit,
            unlimited: false,
        }
    }

    pub fn exhausted(&self) -> bool {
        !self.unlimited && self.current >= self.limit
    }

    pub fn enter(&mut self) -> Result<(), Resource> {
        if self.unlimited {
            return Ok(());
        }
        self.current = self.current.saturating_add(1);
        if self.current > self.limit {
            Err(Resource::Stack)
        } else {
            Ok(())
        }
    }

    pub fn leave(&mut self) {
        if !self.unlimited {
            self.current = self.current.saturating_sub(1);
        }
    }
}
