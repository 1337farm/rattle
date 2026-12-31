//! W3-I01: Core pure-`std` `AppendVec<T>`, single-writer `Writer<T>`, and wait-free `Reader<T>`.

use std::fmt;
use std::sync::{Arc, OnceLock, RwLock};

use crate::w3_i03::Published;
use crate::w3_i04::ReservationModel;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppendVecError {
    ZeroChunkLen,
    ZeroSpineLen,
    CapacityOverflow,
    CapacityExhausted { capacity: usize },
    LockPoisoned,
    ChunkAlreadySealed { chunk_idx: usize },
}

impl fmt::Display for AppendVecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroChunkLen => write!(f, "chunk_len must be > 0"),
            Self::ZeroSpineLen => write!(f, "max_chunks must be > 0"),
            Self::CapacityOverflow => write!(f, "chunk_len * max_chunks overflowed usize"),
            Self::CapacityExhausted { capacity } => {
                write!(f, "appendvec capacity exhausted at {capacity} elements")
            }
            Self::LockPoisoned => write!(f, "internal tail RwLock poisoned"),
            Self::ChunkAlreadySealed { chunk_idx } => {
                write!(f, "chunk {chunk_idx} was already sealed")
            }
        }
    }
}

impl std::error::Error for AppendVecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppendVecConfig {
    pub chunk_len: usize,
    pub max_chunks: usize,
    pub elem_bytes: usize,
}

impl AppendVecConfig {
    pub const fn new(chunk_len: usize, max_chunks: usize, elem_bytes: usize) -> Self {
        Self {
            chunk_len,
            max_chunks,
            elem_bytes,
        }
    }

    pub fn validate(&self) -> Result<usize, AppendVecError> {
        if self.chunk_len == 0 {
            return Err(AppendVecError::ZeroChunkLen);
        }
        if self.max_chunks == 0 {
            return Err(AppendVecError::ZeroSpineLen);
        }
        self.chunk_len
            .checked_mul(self.max_chunks)
            .ok_or(AppendVecError::CapacityOverflow)
    }
}

#[derive(Debug)]
pub(crate) struct TailState<T> {
    pub(crate) chunk_idx: usize,
    pub(crate) items: Vec<T>,
}

#[derive(Debug)]
pub(crate) struct Inner<T> {
    pub(crate) chunk_len: usize,
    pub(crate) capacity: usize,
    pub(crate) chunks: Box<[OnceLock<Box<[T]>>]>,
    pub(crate) tail: RwLock<TailState<T>>,
    pub(crate) published: Published,
    pub(crate) reservation: RwLock<ReservationModel>,
}

/// Pure-`std` append-only vector supporting a single writer and wait-free concurrent readers.
#[derive(Debug)]
pub struct AppendVec<T> {
    inner: Arc<Inner<T>>,
}

/// Exclusive single-writer handle (intentionally non-`Clone`).
#[derive(Debug)]
pub struct Writer<T> {
    inner: Arc<Inner<T>>,
}

/// Wait-free concurrent reader handle (`Clone + Send + Sync` when `T: Send + Sync`).
#[derive(Debug)]
pub struct Reader<T> {
    inner: Arc<Inner<T>>,
}

impl<T> Clone for Reader<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T> AppendVec<T> {
    pub fn with_config(cfg: AppendVecConfig) -> Result<Self, AppendVecError> {
        let capacity = cfg.validate()?;
        let mut chunks_vec = Vec::with_capacity(cfg.max_chunks);
        for _ in 0..cfg.max_chunks {
            chunks_vec.push(OnceLock::new());
        }
        let elem_bytes = cfg.elem_bytes.max(1);
        let chunk_bytes = cfg.chunk_len.saturating_mul(elem_bytes);
        let reservation = ReservationModel::new(chunk_bytes, cfg.max_chunks);
        let inner = Arc::new(Inner {
            chunk_len: cfg.chunk_len,
            capacity,
            chunks: chunks_vec.into_boxed_slice(),
            tail: RwLock::new(TailState {
                chunk_idx: 0,
                items: Vec::with_capacity(cfg.chunk_len),
            }),
            published: Published::new(0),
            reservation: RwLock::new(reservation),
        });
        Ok(Self { inner })
    }

    pub fn new(chunk_len: usize, max_chunks: usize) -> Result<Self, AppendVecError> {
        Self::with_config(AppendVecConfig::new(
            chunk_len,
            max_chunks,
            std::mem::size_of::<T>().max(1),
        ))
    }

    pub fn split(self) -> (Writer<T>, Reader<T>) {
        let reader = Reader {
            inner: Arc::clone(&self.inner),
        };
        let writer = Writer { inner: self.inner };
        (writer, reader)
    }

    pub fn reader(&self) -> Reader<T> {
        Reader {
            inner: Arc::clone(&self.inner),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.inner.published.load_acquire()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    #[inline]
    pub fn chunk_len(&self) -> usize {
        self.inner.chunk_len
    }

    #[inline]
    pub fn max_chunks(&self) -> usize {
        self.inner.chunks.len()
    }

    pub fn sealed_chunk_count(&self) -> usize {
        self.len() / self.inner.chunk_len
    }

    pub fn reservation_snapshot(&self) -> Result<(usize, usize, usize), AppendVecError> {
        let guard = self
            .inner
            .reservation
            .read()
            .map_err(|_| AppendVecError::LockPoisoned)?;
        Ok((
            guard.committed_chunks(),
            guard.committed_bytes(),
            guard.reserved_bytes(),
        ))
    }
}

impl<T> Writer<T> {
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.published.load_relaxed()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    #[inline]
    pub fn reader(&self) -> Reader<T> {
        Reader {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Appends a value, sealing the active chunk into `OnceLock` BEFORE clearing `tail`
    /// and BEFORE releasing the updated length via `Published::store_release`.
    pub fn push(&mut self, value: T) -> Result<usize, AppendVecError> {
        let cur_len = self.inner.published.load_relaxed();
        if cur_len >= self.inner.capacity {
            return Err(AppendVecError::CapacityExhausted {
                capacity: self.inner.capacity,
            });
        }
        let mut tail = self
            .inner
            .tail
            .write()
            .map_err(|_| AppendVecError::LockPoisoned)?;

        if tail.items.is_empty() {
            let mut res = self
                .inner
                .reservation
                .write()
                .map_err(|_| AppendVecError::LockPoisoned)?;
            res.commit_chunk_if_needed(tail.chunk_idx);
        }

        tail.items.push(value);
        if tail.items.len() == self.inner.chunk_len {
            let seal_idx = tail.chunk_idx;
            let next_cap = if seal_idx + 1 < self.inner.chunks.len() {
                self.inner.chunk_len
            } else {
                0
            };
            let full_vec = std::mem::replace(&mut tail.items, Vec::with_capacity(next_cap));
            let boxed = full_vec.into_boxed_slice();
            if self.inner.chunks[seal_idx].set(boxed).is_err() {
                return Err(AppendVecError::ChunkAlreadySealed {
                    chunk_idx: seal_idx,
                });
            }
            tail.chunk_idx = seal_idx + 1;
        }
        drop(tail);
        self.inner.published.store_release(cur_len + 1);
        Ok(cur_len)
    }

    pub fn push_batch<I: IntoIterator<Item = T>>(
        &mut self,
        iter: I,
    ) -> Result<(usize, usize), AppendVecError> {
        let start = self.len();
        let mut count = 0usize;
        for item in iter {
            self.push(item)?;
            count += 1;
        }
        Ok((start, count))
    }

    pub fn reservation_snapshot(&self) -> Result<(usize, usize, usize), AppendVecError> {
        let guard = self
            .inner
            .reservation
            .read()
            .map_err(|_| AppendVecError::LockPoisoned)?;
        Ok((
            guard.committed_chunks(),
            guard.committed_bytes(),
            guard.reserved_bytes(),
        ))
    }
}

impl<T: Clone> Reader<T> {
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.published.load_acquire()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    /// Candidate B (wait-free fast path): reads sealed chunks directly via `OnceLock::get()`
    /// without acquiring any lock; falls back to `tail.read()` only for the active tail chunk.
    #[inline]
    pub fn try_get(&self, idx: usize) -> Option<T> {
        let len = self.inner.published.load_acquire();
        if idx >= len {
            return None;
        }
        let chunk_idx = idx / self.inner.chunk_len;
        let offset = idx % self.inner.chunk_len;
        if let Some(chunk) = self.inner.chunks[chunk_idx].get() {
            return chunk.get(offset).cloned();
        }
        let tail = self.inner.tail.read().ok()?;
        if tail.chunk_idx == chunk_idx {
            tail.items.get(offset).cloned()
        } else {
            drop(tail);
            self.inner.chunks[chunk_idx]
                .get()
                .and_then(|c| c.get(offset).cloned())
        }
    }

    /// Candidate A (ABBA baseline): always acquires `tail.read()` before reading the chunk.
    #[inline]
    pub fn try_get_locked_baseline(&self, idx: usize) -> Option<T> {
        let len = self.inner.published.load_acquire();
        if idx >= len {
            return None;
        }
        let chunk_idx = idx / self.inner.chunk_len;
        let offset = idx % self.inner.chunk_len;
        let tail = self.inner.tail.read().ok()?;
        if tail.chunk_idx == chunk_idx {
            tail.items.get(offset).cloned()
        } else {
            self.inner.chunks[chunk_idx]
                .get()
                .and_then(|c| c.get(offset).cloned())
        }
    }

    /// Wait-free direct borrow for sealed chunks (zero-copy).
    #[inline]
    pub fn sealed_chunk(&self, chunk_idx: usize) -> Option<&[T]> {
        self.inner.chunks.get(chunk_idx)?.get().map(|b| b.as_ref())
    }
}
