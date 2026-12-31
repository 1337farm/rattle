use crate::w1_i01::PersistentId;
use crate::w1_i13::{ArenaError, checked_add_usize};

const OCCUPIED_BIT: u64 = 1u64 << 63;
const HASH_TAG_MASK: u64 = 0x7FFF_FFFF;
const ID_MASK: u64 = 0xFFFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryMeta {
    pub chunk: u32,
    pub offset: u32,
    pub len: u32,
    pub hash64: u64,
}

#[inline]
pub fn pack_slot(hash64: u64, id: u32) -> u64 {
    let tag = (hash64 >> 33) & HASH_TAG_MASK;
    OCCUPIED_BIT | (tag << 32) | (id as u64)
}

#[inline]
pub fn unpack_slot(slot: u64) -> Option<(u32, u32)> {
    if (slot & OCCUPIED_BIT) == 0 {
        return None;
    }
    let tag = ((slot >> 32) & HASH_TAG_MASK) as u32;
    let id = (slot & ID_MASK) as u32;
    Some((tag, id))
}

#[derive(Debug)]
pub struct DedupIndex {
    slots: Vec<u64>,
    seed: u64,
}

impl DedupIndex {
    pub fn with_capacity(cap: usize, seed: u64) -> Result<Self, ArenaError> {
        if cap == 0 || !cap.is_power_of_two() {
            return Err(ArenaError::InvalidConfig);
        }
        Ok(Self {
            slots: vec![0u64; cap],
            seed,
        })
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Seeded word-at-a-time 64-bit mixer (8 bytes/step + tail + SplitMix64 finalizer).
    /// Pure-std, zero-unsafe, deterministic per seed; collisions resolved by exact byte compare.
    #[inline]
    pub fn hash_bytes(&self, bytes: &[u8]) -> u64 {
        const K: u64 = 0x517C_C1B7_2722_0A95;
        let mut h = self.seed ^ (bytes.len() as u64).wrapping_mul(K);
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(c);
            let word = u64::from_le_bytes(arr);
            h = (h.rotate_left(5) ^ word).wrapping_mul(K);
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            let mut tail = [0u8; 8];
            if let Some(dst) = tail.get_mut(..rem.len()) {
                dst.copy_from_slice(rem);
            }
            let word = u64::from_le_bytes(tail);
            h = (h.rotate_left(5) ^ word).wrapping_mul(K);
        }
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        h ^ (h >> 33)
    }

    pub fn find_matching(
        &self,
        hash64: u64,
        bytes: &[u8],
        entries: &[EntryMeta],
        chunks: &[Vec<u8>],
    ) -> Result<Option<PersistentId>, ArenaError> {
        let cap = self.slots.len();
        if cap == 0 {
            return Err(ArenaError::InvalidConfig);
        }
        let mask = cap.wrapping_sub(1);
        let want_tag = ((hash64 >> 33) & HASH_TAG_MASK) as u32;
        let mut idx = (hash64 as usize) & mask;

        for _ in 0..cap {
            let raw = *self.slots.get(idx).ok_or(ArenaError::Overflow)?;
            match unpack_slot(raw) {
                None => return Ok(None),
                Some((tag, id)) => {
                    if tag == want_tag {
                        if let Some(meta) = entries.get(id as usize) {
                            if meta.len as usize == bytes.len() {
                                if let Some(chunk) = chunks.get(meta.chunk as usize) {
                                    let start = meta.offset as usize;
                                    let end = checked_add_usize(start, meta.len as usize)?;
                                    if let Some(existing) = chunk.get(start..end) {
                                        if existing == bytes {
                                            return Ok(Some(PersistentId(id)));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    idx = idx.wrapping_add(1) & mask;
                }
            }
        }
        Ok(None)
    }

    pub fn ensure_load_factor(
        &mut self,
        current_entries: usize,
        entries: &[EntryMeta],
        _chunks: &[Vec<u8>],
    ) -> Result<(), ArenaError> {
        let doubled = current_entries.checked_mul(2).ok_or(ArenaError::Overflow)?;
        if doubled < self.slots.len() {
            return Ok(());
        }
        let new_cap = self.slots.len().checked_mul(2).ok_or(ArenaError::Overflow)?;
        let mut new_slots = vec![0u64; new_cap];
        let mask = new_cap.wrapping_sub(1);

        for (id_usize, meta) in entries.iter().enumerate() {
            let id_u32 = u32::try_from(id_usize).map_err(|_| ArenaError::Overflow)?;
            let packed = pack_slot(meta.hash64, id_u32);
            let mut idx = (meta.hash64 as usize) & mask;
            let mut placed = false;
            for _ in 0..new_cap {
                let slot = new_slots.get_mut(idx).ok_or(ArenaError::Overflow)?;
                if *slot == 0 {
                    *slot = packed;
                    placed = true;
                    break;
                }
                idx = idx.wrapping_add(1) & mask;
            }
            if !placed {
                return Err(ArenaError::TableFull);
            }
        }
        self.slots = new_slots;
        Ok(())
    }

    pub fn insert_unique(&mut self, hash64: u64, id: u32) -> Result<(), ArenaError> {
        let cap = self.slots.len();
        if cap == 0 {
            return Err(ArenaError::InvalidConfig);
        }
        let mask = cap.wrapping_sub(1);
        let packed = pack_slot(hash64, id);
        let mut idx = (hash64 as usize) & mask;
        for _ in 0..cap {
            let slot = self.slots.get_mut(idx).ok_or(ArenaError::Overflow)?;
            if *slot == 0 {
                *slot = packed;
                return Ok(());
            }
            idx = idx.wrapping_add(1) & mask;
        }
        Err(ArenaError::TableFull)
    }
}
