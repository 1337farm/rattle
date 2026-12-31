//! W5o-I01: Pure-std `hint` module — hashing, `HintIndexBaseline` (Candidate A), and
//! `FlatTable`-backed `HintIndex` (Candidate B) for `WP5O-ABBA-01`.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::w5o_i06::T;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRoom;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexMode {
    BaselineHashMap,
    FlatOpenAddressed,
}

#[derive(Debug, Default)]
pub struct TwiceHasher(u64);

impl Hasher for TwiceHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        for &b in bytes {
            h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(b as u64);
        }
        self.0 = h;
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.0 = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// Candidate B: Flat open-addressed linear-probe table packing `(hash_u32 << 32) | n_u32`
/// with 50% load factor and compact reset.
#[derive(Debug, Clone)]
pub struct FlatTable {
    slots: Vec<u64>,
    len: usize,
}

impl Default for FlatTable {
    fn default() -> Self {
        Self::with_capacity(2048)
    }
}

impl FlatTable {
    pub fn with_capacity(min_cap: usize) -> Self {
        let cap = min_cap.next_power_of_two().max(64);
        Self {
            slots: vec![0u64; cap],
            len: 0,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        if self.slots.len() > 8192 {
            self.slots.truncate(2048);
        }
        self.slots.fill(0);
        self.len = 0;
    }

    fn grow(&mut self) {
        let new_cap = self.slots.len().saturating_mul(2);
        let mask = new_cap - 1;
        let mut next = vec![0u64; new_cap];
        for &entry in &self.slots {
            if entry != 0 {
                let h = (entry >> 32) as usize;
                let mut idx = h & mask;
                while next[idx] != 0 {
                    idx = (idx + 1) & mask;
                }
                next[idx] = entry;
            }
        }
        self.slots = next;
    }

    #[inline]
    pub fn find_with<F>(&self, hash: u32, mut matches: F) -> Option<u32>
    where
        F: FnMut(u32) -> bool,
    {
        let mask = self.slots.len() - 1;
        let mut idx = (hash as usize) & mask;
        loop {
            let entry = self.slots[idx];
            if entry == 0 {
                return None;
            }
            if (entry >> 32) as u32 == hash {
                let n = entry as u32;
                if matches(n) {
                    return Some(n);
                }
            }
            idx = (idx + 1) & mask;
        }
    }

    #[inline]
    pub fn insert(&mut self, hash: u32, n_one_based: u32) {
        if self.len.saturating_mul(2) >= self.slots.len() {
            self.grow();
        }
        let mask = self.slots.len() - 1;
        let mut idx = (hash as usize) & mask;
        while self.slots[idx] != 0 {
            idx = (idx + 1) & mask;
        }
        self.slots[idx] = ((hash as u64) << 32) | (n_one_based as u64);
        self.len += 1;
    }
}

/// Candidate A: Upstream-faithful `HashMap<u32, u32, BuildHasherDefault<TwiceHasher>>` linear-probe index.
#[derive(Debug, Default)]
pub struct HintIndexBaseline {
    table: HashMap<u32, u32, BuildHasherDefault<TwiceHasher>>,
}

impl HintIndexBaseline {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            table: HashMap::with_capacity_and_hasher(cap, BuildHasherDefault::default()),
        }
    }

    pub fn clear(&mut self) {
        self.table.clear();
    }

    #[inline]
    pub fn find_with<F>(&self, mut hash: u32, mut matches: F) -> Option<u32>
    where
        F: FnMut(u32) -> bool,
    {
        loop {
            match self.table.get(&hash) {
                None => return None,
                Some(&n) => {
                    if matches(n) {
                        return Some(n);
                    }
                    hash = hash.wrapping_add(1);
                }
            }
        }
    }

    #[inline]
    pub fn insert(&mut self, mut hash: u32, n_one_based: u32) {
        while self.table.contains_key(&hash) {
            hash = hash.wrapping_add(1);
        }
        self.table.insert(hash, n_one_based);
    }
}

#[derive(Debug)]
pub enum HintIndex {
    Baseline(HintIndexBaseline),
    Flat(FlatTable),
}

impl HintIndex {
    pub fn new(mode: IndexMode) -> Self {
        match mode {
            IndexMode::BaselineHashMap => Self::Baseline(HintIndexBaseline::with_capacity(2048)),
            IndexMode::FlatOpenAddressed => Self::Flat(FlatTable::with_capacity(2048)),
        }
    }

    #[inline]
    pub fn is_flat(&self) -> bool {
        matches!(self, Self::Flat(_))
    }

    pub fn clear(&mut self) {
        match self {
            Self::Baseline(b) => b.clear(),
            Self::Flat(f) => f.clear(),
        }
    }

    #[inline]
    pub fn find_with<F>(&self, hash: u32, matches: F) -> Option<u32>
    where
        F: FnMut(u32) -> bool,
    {
        match self {
            Self::Baseline(b) => b.find_with(hash, matches),
            Self::Flat(f) => f.find_with(hash, matches),
        }
    }

    #[inline]
    pub fn insert(&mut self, hash: u32, n_one_based: u32) {
        match self {
            Self::Baseline(b) => b.insert(hash, n_one_based),
            Self::Flat(f) => f.insert(hash, n_one_based),
        }
    }
}

#[inline]
pub fn node_hash_t(tag: u8, aux: u64, kids: &[T]) -> u32 {
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15 ^ (tag as u64) ^ ((kids.len() as u64) << 8);
    h = (h ^ aux).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    for &k in kids {
        h = (h ^ k.word()).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
    }
    let folded = (h ^ (h >> 32)) as u32;
    if folded == 0 { 1 } else { folded }
}

#[inline]
pub fn node_hash(tag: u8, aux: u64, kids_words: &[u64]) -> u32 {
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15 ^ (tag as u64) ^ ((kids_words.len() as u64) << 8);
    h = (h ^ aux).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    for &k in kids_words {
        h = (h ^ k).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
    }
    let folded = (h ^ (h >> 32)) as u32;
    if folded == 0 { 1 } else { folded }
}

#[inline]
pub fn row_hash(kind: u8, cx: u64, a: u64, b: u64, c: u64) -> u64 {
    let mut h = (kind as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for v in [cx, a, b, c] {
        h = (h ^ v).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 29;
    }
    h
}

#[inline]
pub fn near_slot(kind: u8, cx: u64, a: u64) -> usize {
    let h = row_hash(kind, cx, a, 0, 0);
    (h as usize) & 511
}

#[inline]
pub fn compute_weight(tag: u8, kid_weights: &[u8]) -> u8 {
    if tag == 5 || tag == 6 {
        return 1;
    }
    let mut total: u16 = 1;
    for &w in kid_weights {
        total = total.saturating_add(w as u16);
    }
    total.min(255) as u8
}
