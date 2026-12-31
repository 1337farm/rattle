//! W3-I02: Lock-free `AtomicIndex` (open-addressed `AtomicU64` table with CAS insert).

use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const OCCUPIED_BIT: u64 = 1u64 << 63;
const TAG_SHIFT: u32 = 32;
const TAG_MASK: u64 = 0x7FFF_FFFF;
const ID_MASK: u64 = 0xFFFF_FFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexError {
    ZeroCapacity,
    IdOutOfRange { id: usize },
    TableFull { capacity: usize },
}

impl fmt::Display for IndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCapacity => write!(f, "AtomicIndex capacity must be > 0"),
            Self::IdOutOfRange { id } => write!(f, "id {id} exceeds i32::MAX"),
            Self::TableFull { capacity } => write!(f, "AtomicIndex full at {capacity} slots"),
        }
    }
}

impl std::error::Error for IndexError {}

/// Fast 8-byte word-at-a-time mixer producing a 64-bit hash.
#[inline]
pub fn hash_bytes_u64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15 ^ (bytes.len() as u64);
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let mut word = [0u8; 8];
        word.copy_from_slice(c);
        let v = u64::from_le_bytes(word);
        h = (h ^ v).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 31;
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        let v = u64::from_le_bytes(tail);
        h = (h ^ v).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 27;
    }
    h ^ (h >> 32)
}

#[inline]
fn pack_entry(hash: u64, id: u32) -> u64 {
    let tag = (hash >> 33) & TAG_MASK;
    OCCUPIED_BIT | (tag << TAG_SHIFT) | (id as u64)
}

#[inline]
fn entry_tag(packed: u64) -> u64 {
    (packed >> TAG_SHIFT) & TAG_MASK
}

#[inline]
fn entry_id(packed: u64) -> u32 {
    (packed & ID_MASK) as u32
}

/// Pure-`std` lock-free open-addressed index mapping byte keys to `u32` IDs (`<= i32::MAX`).
#[derive(Debug)]
pub struct AtomicIndex {
    slots: Box<[AtomicU64]>,
    mask: usize,
    count: AtomicUsize,
}

impl AtomicIndex {
    pub fn with_capacity(min_slots: usize) -> Result<Self, IndexError> {
        if min_slots == 0 {
            return Err(IndexError::ZeroCapacity);
        }
        let cap = min_slots.next_power_of_two().max(16);
        let mut v = Vec::with_capacity(cap);
        for _ in 0..cap {
            v.push(AtomicU64::new(0));
        }
        Ok(Self {
            slots: v.into_boxed_slice(),
            mask: cap - 1,
            count: AtomicUsize::new(0),
        })
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Inserts `id` for `hash`, resolving collisions with `eq_id(existing_id) -> bool`.
    /// Returns `Ok(existing_or_new_id)`.
    pub fn get_or_insert_with<F>(&self, hash: u64, new_id: usize, mut eq_id: F) -> Result<u32, IndexError>
    where
        F: FnMut(u32) -> bool,
    {
        if new_id > i32::MAX as usize {
            return Err(IndexError::IdOutOfRange { id: new_id });
        }
        let target_tag = (hash >> 33) & TAG_MASK;
        let packed_new = pack_entry(hash, new_id as u32);
        let mut slot = (hash as usize) & self.mask;
        for _ in 0..self.slots.len() {
            let cur = self.slots[slot].load(Ordering::Acquire);
            if cur == 0 {
                match self.slots[slot].compare_exchange(
                    0,
                    packed_new,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => {
                        self.count.fetch_add(1, Ordering::Release);
                        return Ok(new_id as u32);
                    }
                    Err(observed) => {
                        if entry_tag(observed) == target_tag {
                            let id = entry_id(observed);
                            if eq_id(id) {
                                return Ok(id);
                            }
                        }
                    }
                }
            } else if entry_tag(cur) == target_tag {
                let id = entry_id(cur);
                if eq_id(id) {
                    return Ok(id);
                }
            }
            slot = (slot + 1) & self.mask;
        }
        Err(IndexError::TableFull {
            capacity: self.slots.len(),
        })
    }

    pub fn lookup_with<F>(&self, hash: u64, mut eq_id: F) -> Option<u32>
    where
        F: FnMut(u32) -> bool,
    {
        let target_tag = (hash >> 33) & TAG_MASK;
        let mut slot = (hash as usize) & self.mask;
        for _ in 0..self.slots.len() {
            let cur = self.slots[slot].load(Ordering::Acquire);
            if cur == 0 {
                return None;
            }
            if entry_tag(cur) == target_tag {
                let id = entry_id(cur);
                if eq_id(id) {
                    return Some(id);
                }
            }
            slot = (slot + 1) & self.mask;
        }
        None
    }
}
