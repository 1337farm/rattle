#![forbid(unsafe_code)]

use crate::w5m_i01::{AtomFlags, Limit};

/// Endpoint or atom target in a dimension substitution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DimTarget {
    Zero,
    One,
    Atom(u32),
}

/// Dimension substitution with strictly sorted ascending entries and folded `dom` bitmask
/// (Verifier Invariant 2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subst {
    entries: Vec<(u32, DimTarget)>,
    pub dom: AtomFlags,
}

impl Subst {
    pub fn new(mut pairs: Vec<(u32, DimTarget)>) -> Self {
        pairs.sort_by_key(|(a, _)| *a);
        pairs.dedup_by_key(|(a, _)| *a);
        let mut dom = AtomFlags::EMPTY;
        for (a, _) in &pairs {
            dom = dom.union(AtomFlags::from_atom(*a));
        }
        Self {
            entries: pairs,
            dom,
        }
    }

    pub fn entries(&self) -> &[(u32, DimTarget)] {
        &self.entries
    }

    pub fn lookup(&self, atom: u32) -> Option<DimTarget> {
        self.entries
            .binary_search_by_key(&atom, |(a, _)| *a)
            .ok()
            .map(|idx| self.entries[idx].1)
    }

    pub fn is_sorted_strictly(&self) -> bool {
        self.entries.windows(2).all(|w| w[0].0 < w[1].0)
    }
}

/// Exact-key direct-mapped / open-addressed fixed-width memo table `Exact<N>`
/// (Verifier Invariant 3: uses explicit `occupied` flag so `key[0] == 0` never corrupts slots,
/// and verifies full `[u64; N]` key equality on every lookup — zero unverified hash collisions).
#[derive(Debug, Clone)]
pub struct Exact<const N: usize> {
    slots: Vec<ExactSlot<N>>,
    mask: usize,
}

#[derive(Debug, Clone, Copy)]
struct ExactSlot<const N: usize> {
    occupied: bool,
    key: [u64; N],
    val: u64,
}

impl<const N: usize> Exact<N> {
    pub fn with_power_of_two(cap: usize) -> Self {
        let size = cap.next_power_of_two().max(16);
        Self {
            slots: vec![
                ExactSlot {
                    occupied: false,
                    key: [0; N],
                    val: 0,
                };
                size
            ],
            mask: size - 1,
        }
    }

    #[inline]
    fn hash_key(key: &[u64; N]) -> usize {
        let mut h: u64 = 0xcbf29ce484222325;
        for &word in key {
            h ^= word;
            h = h.wrapping_mul(0x100000001b3);
        }
        (h ^ (h >> 32)) as usize
    }

    #[inline]
    pub fn get(&self, key: &[u64; N]) -> Option<u64> {
        let mut idx = Self::hash_key(key) & self.mask;
        for _ in 0..8 {
            let slot = &self.slots[idx];
            if !slot.occupied {
                return None;
            }
            if slot.key == *key {
                return Some(slot.val);
            }
            idx = (idx + 1) & self.mask;
        }
        None
    }

    #[inline]
    pub fn insert(&mut self, key: [u64; N], val: u64) {
        let mut idx = Self::hash_key(&key) & self.mask;
        for _ in 0..8 {
            let slot = &mut self.slots[idx];
            if !slot.occupied || slot.key == key {
                slot.occupied = true;
                slot.key = key;
                slot.val = val;
                return;
            }
            idx = (idx + 1) & self.mask;
        }
        // Evict home slot deterministically if probe window is full
        let home = Self::hash_key(&key) & self.mask;
        self.slots[home] = ExactSlot {
            occupied: true,
            key,
            val,
        };
    }

    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            slot.occupied = false;
        }
    }
}

/// Safe `Vec<u64>` backing arena replacing `libc::mmap` with transactional checkpoint rollback
/// (Verifier Invariant 5).
#[derive(Debug, Clone)]
pub struct ValArena {
    words: Vec<u64>,
    max_words: usize,
}

impl ValArena {
    pub fn new(max_words: usize) -> Self {
        Self {
            words: Vec::with_capacity(1024),
            max_words,
        }
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn push_words(&mut self, slice: &[u64]) -> Result<usize, Limit> {
        if slice.len() > self.max_words.saturating_sub(self.words.len()) {
            return Err(Limit::ArenaFull);
        }
        let base = self.words.len();
        self.words.extend_from_slice(slice);
        Ok(base)
    }

    pub fn get_word(&self, idx: usize) -> Option<u64> {
        self.words.get(idx).copied()
    }

    pub fn checkpoint(&self) -> usize {
        self.words.len()
    }

    pub fn rollback(&mut self, mark: usize) {
        self.words.truncate(mark);
    }
}
