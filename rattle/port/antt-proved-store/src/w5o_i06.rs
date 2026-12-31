//! W5o-I06: Pure-std `raw` module — safe generational handle `T(u64)`, `Arena`, `Cells`, and `StoreError`.

use std::fmt;

pub const FULL_BIT: u64 = 1 << 13;
pub const TASK_BIT: u64 = 1 << 14;
pub const SHORT_BIT: u64 = 1 << 15;
pub const NODE_BITS: u64 = FULL_BIT | SHORT_BIT;
pub const OPEN_FLAG: u8 = 8;
pub const PARAMS_FLAG: u8 = 16;
pub const BUT_OPEN: u8 = 23;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    ArenaFull { limit_bytes: usize },
    StaleGeneration { expected: u16, got: u16 },
    CrossHeapViolation,
    InvalidBvarAux { aux: u64 },
    InvalidBvarKids { len: usize },
    ResetLastingForbidden,
    IndexOutOfBounds { idx: usize, len: usize },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArenaFull { limit_bytes } => write!(f, "arena full at {limit_bytes} bytes"),
            Self::StaleGeneration { expected, got } => {
                write!(f, "stale handle generation: expected {expected}, got {got}")
            }
            Self::CrossHeapViolation => write!(f, "lasting node cannot reference task or draft handle"),
            Self::InvalidBvarAux { aux } => write!(f, "BVAR aux {aux} exceeds 0xFFFF_FFFE"),
            Self::InvalidBvarKids { len } => write!(f, "BVAR cannot have {len} kids"),
            Self::ResetLastingForbidden => write!(f, "cannot reset a lasting non-draft heap"),
            Self::IndexOutOfBounds { idx, len } => write!(f, "index {idx} out of bounds for len {len}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// Safe 64-bit handle `T`:
/// - Leaves (`NODE_BITS == 0`): `(aux << 16) | ((flags as u64) << 8) | (tag as u64)`
/// - Nodes  (`NODE_BITS != 0`): `((generation as u64) << 48) | ((node_idx as u64) << 16) | ((flags_and_bits as u64) << 8) | (tag as u64)`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct T(pub u64);

impl T {
    pub const NONE: Self = Self(0);

    #[inline]
    pub const fn leaf(tag: u8, flags: u8, aux: u64) -> Self {
        Self((aux << 16) | ((flags as u64) << 8) | (tag as u64))
    }

    #[inline]
    pub const fn node(tag: u8, flags: u8, is_task: bool, node_idx: u32, generation: u16) -> Self {
        let task_bit = if is_task { TASK_BIT } else { 0 };
        Self(
            ((generation as u64) << 48)
                | ((node_idx as u64) << 16)
                | FULL_BIT
                | task_bit
                | ((flags as u64) << 8)
                | (tag as u64),
        )
    }

    #[inline]
    pub const fn tag(self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    #[inline]
    pub const fn flags(self) -> u8 {
        ((self.0 >> 8) & 0x1F) as u8
    }

    #[inline]
    pub const fn marks(self) -> u8 {
        ((self.0 >> 8) & 0x07) as u8
    }

    #[inline]
    pub const fn is_node(self) -> bool {
        (self.0 & NODE_BITS) != 0
    }

    #[inline]
    pub const fn is_task(self) -> bool {
        (self.0 & TASK_BIT) != 0
    }

    #[inline]
    pub const fn closed(self) -> bool {
        (self.flags() & OPEN_FLAG) == 0
    }

    #[inline]
    pub const fn has_params(self) -> bool {
        (self.flags() & PARAMS_FLAG) != 0
    }

    #[inline]
    pub const fn lasting(self) -> bool {
        !self.is_task()
    }

    #[inline]
    pub const fn node_index(self) -> usize {
        ((self.0 >> 16) & 0xFFFF_FFFF) as usize
    }

    #[inline]
    pub const fn generation(self) -> u16 {
        (self.0 >> 48) as u16
    }

    #[inline]
    pub const fn leaf_aux(self) -> u64 {
        self.0 >> 16
    }

    #[inline]
    pub const fn word(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone)]
pub struct NodeRecord {
    pub tag: u8,
    pub flags: u8,
    pub aux: u64,
    pub kids: Vec<T>,
    pub loose: usize,
    pub mask: u64,
    pub listed: Vec<usize>,
    pub top: u64,
    pub weight: u8,
    pub is_draft: bool,
    pub cell_epoch: u64,
    pub cell_key: T,
    pub cells: [T; 2],
}

#[derive(Debug)]
pub struct Arena {
    pub records: Vec<NodeRecord>,
    pub used_bytes: usize,
    pub limit_bytes: usize,
    pub is_task: bool,
    pub is_draft: bool,
    pub generation: u16,
}

impl Arena {
    pub fn new(lasting: bool, is_draft: bool, limit_bytes: usize) -> Self {
        Self {
            records: Vec::new(),
            used_bytes: 0,
            limit_bytes: limit_bytes.max(1024),
            is_task: !lasting,
            is_draft,
            generation: 1,
        }
    }

    pub fn push_record(&mut self, rec: NodeRecord) -> Result<T, StoreError> {
        let est_bytes = 64 + rec.kids.len() * 8 + rec.listed.len() * 8;
        if self.used_bytes.saturating_add(est_bytes) > self.limit_bytes {
            return Err(StoreError::ArenaFull {
                limit_bytes: self.limit_bytes,
            });
        }
        let idx = self.records.len();
        let tag = rec.tag;
        let flags = rec.flags;
        self.records.push(rec);
        self.used_bytes = self.used_bytes.saturating_add(est_bytes);
        Ok(T::node(tag, flags, self.is_task, idx as u32, self.generation))
    }

    #[inline]
    pub fn get_record(&self, t: T) -> Result<&NodeRecord, StoreError> {
        if !t.is_node() {
            return Err(StoreError::IndexOutOfBounds {
                idx: 0,
                len: self.records.len(),
            });
        }
        if t.generation() != self.generation {
            return Err(StoreError::StaleGeneration {
                expected: self.generation,
                got: t.generation(),
            });
        }
        let idx = t.node_index();
        self.records.get(idx).ok_or(StoreError::IndexOutOfBounds {
            idx,
            len: self.records.len(),
        })
    }

    #[inline]
    pub fn get_record_mut(&mut self, t: T) -> Result<&mut NodeRecord, StoreError> {
        if !t.is_node() {
            return Err(StoreError::IndexOutOfBounds {
                idx: 0,
                len: self.records.len(),
            });
        }
        if t.generation() != self.generation {
            return Err(StoreError::StaleGeneration {
                expected: self.generation,
                got: t.generation(),
            });
        }
        let idx = t.node_index();
        let len = self.records.len();
        self.records
            .get_mut(idx)
            .ok_or(StoreError::IndexOutOfBounds { idx, len })
    }

    pub fn reset(&mut self, limit_bytes: usize) -> Result<(), StoreError> {
        if !self.is_task && !self.is_draft {
            return Err(StoreError::ResetLastingForbidden);
        }
        self.records.clear();
        self.used_bytes = 0;
        self.limit_bytes = limit_bytes.max(1024);
        self.generation = self.generation.wrapping_add(1).max(1);
        Ok(())
    }
}

/// O(1) epoch-based watermark for inline `Cells` invalidation on `forget()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cells {
    pub epoch: u64,
}

impl Default for Cells {
    fn default() -> Self {
        Self { epoch: 1 }
    }
}

impl Cells {
    pub fn forget(&mut self) {
        self.epoch = self.epoch.wrapping_add(1).max(1);
    }
}
