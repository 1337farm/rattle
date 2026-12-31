use std::sync::RwLock;

use crate::w1_i07::{DedupIndex, EntryMeta};
use crate::w1_i08::Published;
use crate::w1_i13::{ArenaError, checked_add_usize};
use crate::w1_i14::ArenaStats;

pub const MAX_PERSISTENT_ENTRIES: u32 = i32::MAX as u32;
pub const DEFAULT_CHUNK_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PersistentId(pub u32);

impl PersistentId {
    #[inline]
    pub fn as_u32(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistentConfig {
    pub max_bytes: usize,
    pub max_entries: u32,
    pub initial_hash_cap: usize,
    pub chunk_bytes: usize,
    pub hash_seed: u64,
}

impl Default for PersistentConfig {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
            max_entries: 1_000_000,
            initial_hash_cap: 1024,
            chunk_bytes: DEFAULT_CHUNK_BYTES,
            hash_seed: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

#[derive(Debug)]
pub(crate) struct SessionState {
    pub(crate) chunks: Vec<Vec<u8>>,
    pub(crate) entries: Vec<EntryMeta>,
    pub(crate) index: DedupIndex,
    pub(crate) total_bytes: usize,
    pub(crate) dedup_hits: u64,
    pub(crate) promotions: u64,
}

impl SessionState {
    pub(crate) fn slice_for(&self, meta: EntryMeta) -> Result<&[u8], ArenaError> {
        let chunk = self
            .chunks
            .get(meta.chunk as usize)
            .ok_or(ArenaError::HandleOutOfBounds {
                offset: meta.offset,
                len: meta.len,
                used: 0,
            })?;
        let start = meta.offset as usize;
        let end = checked_add_usize(start, meta.len as usize)?;
        chunk.get(start..end).ok_or(ArenaError::HandleOutOfBounds {
            offset: meta.offset,
            len: meta.len,
            used: chunk.len(),
        })
    }

    pub(crate) fn append_bytes(
        &mut self,
        bytes: &[u8],
        max_bytes: usize,
        chunk_bytes: usize,
    ) -> Result<(u32, u32), ArenaError> {
        let new_total = checked_add_usize(self.total_bytes, bytes.len())?;
        if new_total > max_bytes {
            return Err(ArenaError::CapacityExceeded {
                requested: new_total,
                cap: max_bytes,
            });
        }
        let need_new_chunk = match self.chunks.last() {
            None => true,
            Some(c) => {
                let avail = c.capacity().saturating_sub(c.len());
                avail < bytes.len()
            }
        };
        if need_new_chunk {
            let cap = if bytes.len() > chunk_bytes {
                bytes.len()
            } else {
                chunk_bytes
            };
            self.chunks.push(Vec::with_capacity(cap));
        }
        let chunk_idx_usize = self.chunks.len().checked_sub(1).ok_or(ArenaError::Overflow)?;
        let chunk_idx = u32::try_from(chunk_idx_usize).map_err(|_| ArenaError::Overflow)?;
        let chunk = self.chunks.get_mut(chunk_idx_usize).ok_or(ArenaError::Overflow)?;
        let offset = u32::try_from(chunk.len()).map_err(|_| ArenaError::Overflow)?;
        chunk.extend_from_slice(bytes);
        self.total_bytes = new_total;
        Ok((chunk_idx, offset))
    }
}

#[derive(Debug)]
pub struct PersistentSessionArena {
    published: Published,
    state: RwLock<SessionState>,
    config: PersistentConfig,
}

impl PersistentSessionArena {
    pub fn new(config: PersistentConfig) -> Result<Self, ArenaError> {
        if config.max_entries == 0
            || config.max_entries > MAX_PERSISTENT_ENTRIES
            || config.chunk_bytes == 0
            || config.initial_hash_cap == 0
            || !config.initial_hash_cap.is_power_of_two()
        {
            return Err(ArenaError::InvalidConfig);
        }
        let index = DedupIndex::with_capacity(config.initial_hash_cap, config.hash_seed)?;
        Ok(Self {
            published: Published::new(0),
            state: RwLock::new(SessionState {
                chunks: Vec::new(),
                entries: Vec::new(),
                index,
                total_bytes: 0,
                dedup_hits: 0,
                promotions: 0,
            }),
            config,
        })
    }

    pub fn intern(&self, bytes: &[u8]) -> Result<PersistentId, ArenaError> {
        let mut guard = self.state.write().map_err(|_| ArenaError::LockPoisoned)?;
        let state = &mut *guard;
        let hash = state.index.hash_bytes(bytes);
        if let Some(existing_id) = state.index.find_matching(hash, bytes, &state.entries, &state.chunks)? {
            state.dedup_hits = state.dedup_hits.saturating_add(1);
            return Ok(existing_id);
        }
        let cur_len = state.entries.len();
        if cur_len >= self.config.max_entries as usize {
            return Err(ArenaError::IdSpaceExhausted {
                max: self.config.max_entries,
            });
        }
        let id_u32 = u32::try_from(cur_len).map_err(|_| ArenaError::IdSpaceExhausted {
            max: self.config.max_entries,
        })?;
        let len_u32 = u32::try_from(bytes.len()).map_err(|_| ArenaError::Overflow)?;

        state.index.ensure_load_factor(cur_len, &state.entries, &state.chunks)?;
        let (chunk_idx, offset) =
            state.append_bytes(bytes, self.config.max_bytes, self.config.chunk_bytes)?;
        let meta = EntryMeta {
            chunk: chunk_idx,
            offset,
            len: len_u32,
            hash64: hash,
        };
        state.entries.push(meta);
        state.index.insert_unique(hash, id_u32)?;
        state.promotions = state.promotions.saturating_add(1);
        let new_len = state.entries.len();
        self.published.store_release(new_len)?;
        Ok(PersistentId(id_u32))
    }

    pub fn intern_batch(&self, items: &[&[u8]]) -> Result<Vec<PersistentId>, ArenaError> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.intern(item)?);
        }
        Ok(out)
    }

    pub fn get(&self, id: PersistentId) -> Result<Vec<u8>, ArenaError> {
        self.with_bytes(id, |b| b.to_vec())
    }

    pub fn with_bytes<R>(
        &self,
        id: PersistentId,
        f: impl FnOnce(&[u8]) -> R,
    ) -> Result<R, ArenaError> {
        let visible = self.published.load_acquire();
        if (id.0 as usize) >= visible {
            return Err(ArenaError::UnpublishedId {
                id: id.0,
                published: visible,
            });
        }
        let guard = self.state.read().map_err(|_| ArenaError::LockPoisoned)?;
        let meta = *guard
            .entries
            .get(id.0 as usize)
            .ok_or(ArenaError::UnpublishedId {
                id: id.0,
                published: visible,
            })?;
        let slice = guard.slice_for(meta)?;
        Ok(f(slice))
    }

    #[inline]
    pub fn published_len(&self) -> usize {
        self.published.load_acquire()
    }

    pub fn is_published(&self, id: PersistentId) -> bool {
        (id.0 as usize) < self.published.load_acquire()
    }

    pub fn byte_len(&self) -> Result<usize, ArenaError> {
        let guard = self.state.read().map_err(|_| ArenaError::LockPoisoned)?;
        Ok(guard.total_bytes)
    }

    pub fn stats(&self) -> Result<ArenaStats, ArenaError> {
        let guard = self.state.read().map_err(|_| ArenaError::LockPoisoned)?;
        Ok(ArenaStats {
            published_entries: self.published.load_acquire(),
            total_bytes: guard.total_bytes,
            chunk_count: guard.chunks.len(),
            dedup_hits: guard.dedup_hits,
            promotions: guard.promotions,
            table_capacity: guard.index.capacity(),
        })
    }

    pub fn config(&self) -> PersistentConfig {
        self.config
    }
}
