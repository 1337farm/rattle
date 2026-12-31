#![forbid(unsafe_code)]

/// Number of exact low-atom bit positions before folding into `ATOMS_OVERFLOW_BIT` (Verifier Invariant 2).
pub const EXACT_ATOMS: u32 = 13;
/// Summary bit for any atom ID `>= EXACT_ATOMS` (Verifier Invariant 2).
pub const ATOMS_OVERFLOW_BIT: u64 = 1u64 << EXACT_ATOMS;

/// Bitmask tracking which dimension atoms occur free in a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AtomFlags(pub u64);

impl AtomFlags {
    pub const EMPTY: Self = Self(0);

    #[inline]
    pub fn from_atom(atom: u32) -> Self {
        if atom < EXACT_ATOMS {
            Self(1u64 << atom)
        } else {
            Self(ATOMS_OVERFLOW_BIT)
        }
    }

    #[inline]
    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

/// Pure-std arbitrary-precision non-negative integer replacing `num-bigint`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BigNat {
    /// Little-endian base-2^32 limbs, normalized with no trailing zeros.
    limbs: Vec<u32>,
}

impl BigNat {
    pub fn from_u64(v: u64) -> Self {
        if v == 0 {
            Self { limbs: Vec::new() }
        } else if v <= u32::MAX as u64 {
            Self {
                limbs: vec![v as u32],
            }
        } else {
            Self {
                limbs: vec![v as u32, (v >> 32) as u32],
            }
        }
    }

    pub fn add_u64(&self, rhs: u64) -> Self {
        let mut out = self.limbs.clone();
        let mut carry = rhs;
        let mut idx = 0;
        while carry > 0 {
            let cur = if idx < out.len() { out[idx] as u64 } else { 0 };
            let sum = cur + (carry & 0xffff_ffff);
            let digit = (sum & 0xffff_ffff) as u32;
            carry = (carry >> 32) + (sum >> 32);
            if idx < out.len() {
                out[idx] = digit;
            } else {
                out.push(digit);
            }
            idx += 1;
        }
        Self { limbs: out }
    }

    pub fn low_u64(&self) -> u64 {
        let lo = self.limbs.first().copied().unwrap_or(0) as u64;
        let hi = self.limbs.get(1).copied().unwrap_or(0) as u64;
        lo | (hi << 32)
    }
}

/// Bit-packed semantic value handle (safe index into `ValArena`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Val(pub u64);

impl Val {
    const TAG_SHIFT: u32 = 60;
    const PAYLOAD_MASK: u64 = (1u64 << 60) - 1;

    pub fn new(tag: u8, payload: u64) -> Self {
        Self(((tag as u64) << Self::TAG_SHIFT) | (payload & Self::PAYLOAD_MASK))
    }

    #[inline]
    pub fn tag(self) -> u8 {
        (self.0 >> Self::TAG_SHIFT) as u8
    }

    #[inline]
    pub fn payload(self) -> u64 {
        self.0 & Self::PAYLOAD_MASK
    }
}

/// Explicit tagged deferred argument (Verifier Invariant 4: avoids 31-bit `(env.top << 32) | tm` truncation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeferredArg {
    Immediate(Val),
    PutAside { env_top: u64, tm: u64 },
}

/// De Bruijn level and index conversion with exact boundary checks (`x = 0, 12, 13, 62, 63`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Index(pub u64);

impl Level {
    pub fn to_index(self, depth: u64) -> Option<Index> {
        if self.0 < depth {
            Some(Index(depth - 1 - self.0))
        } else {
            None
        }
    }
}

impl Index {
    pub fn to_level(self, depth: u64) -> Option<Level> {
        if self.0 < depth {
            Some(Level(depth - 1 - self.0))
        } else {
            None
        }
    }
}

/// Deterministic limit error replacing `resume_unwind` panic control flow (Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    StepBudget,
    RecursionDepth,
    ArenaFull,
    OutOfBoundsLevel,
}

/// Portable step and depth meter (Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    pub steps: u32,
    pub max_steps: u32,
    pub depth: u32,
    pub max_depth: u32,
}

impl Meter {
    pub fn new(max_steps: u32, max_depth: u32) -> Self {
        Self {
            steps: 0,
            max_steps,
            depth: 0,
            max_depth,
        }
    }

    #[inline]
    pub fn tick(&mut self) -> Result<(), Limit> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.max_steps {
            Err(Limit::StepBudget)
        } else {
            Ok(())
        }
    }

    #[inline]
    pub fn enter(&mut self) -> Result<(), Limit> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > self.max_depth {
            Err(Limit::RecursionDepth)
        } else {
            Ok(())
        }
    }

    #[inline]
    pub fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}

/// Execution mode for ABBA benchmarking (`WP5M-ABBA-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalMode {
    /// Candidate A: O(depth) linked-list Scope, no closed_values memo, unconditional recursive subst.
    Naive,
    /// Candidate B: O(log depth) binary-skip Scope, Exact<2> closed_values memo, bitmask subst short-circuit.
    SkipMemoMask,
}
