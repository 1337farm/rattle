//! Iteration-order-independent `FxMap`, reusable scratch `ReadRecorder` (`WP5A-ABBA-01` winner: -10.17%, 10/10),
//! sorted/deduped `stands` rows, and strictly monotonic `unfold_rank` (`WP-5a`, Verifier Invariant 5).

use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};

/// Deterministic fixed-seed Fx build hasher (no per-process SipHash randomization).
#[derive(Debug, Clone, Copy, Default)]
pub struct FxBuildHasher;

/// Deterministic fixed-seed Fx hasher.
#[derive(Debug, Clone, Copy, Default)]
pub struct FxHasher(u64);

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(5) ^ (b as u64);
            self.0 = self.0.wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

impl BuildHasher for FxBuildHasher {
    type Hasher = FxHasher;

    fn build_hasher(&self) -> Self::Hasher {
        FxHasher(0)
    }
}

/// Non-iterable deterministic map preventing iteration-order nondeterminism.
#[derive(Debug, Clone)]
pub struct FxMap<K, V> {
    inner: HashMap<K, V, FxBuildHasher>,
}

impl<K: Eq + Hash, V> Default for FxMap<K, V> {
    fn default() -> Self {
        Self {
            inner: HashMap::with_hasher(FxBuildHasher),
        }
    }
}

impl<K: Eq + Hash, V> FxMap<K, V> {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            inner: HashMap::with_capacity_and_hasher(cap, FxBuildHasher),
        }
    }

    pub fn insert(&mut self, k: K, v: V) -> Option<V> {
        self.inner.insert(k, v)
    }

    pub fn get<Q: ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq,
    {
        self.inner.get(k)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InternedRead {
    name_id: u32,
    kind: u8,
    hash: u64,
}

/// Session-owned reusable scratch `ReadRecorder` (`WP5A-ABBA-01` Candidate B).
#[derive(Debug, Default)]
pub struct ReadRecorder {
    intern_map: FxMap<String, u32>,
    intern_vec: Vec<String>,
    scratch_reads: Vec<InternedRead>,
    scratch_buf: Vec<u8>,
}

impl ReadRecorder {
    pub fn with_capacity(names: usize, reads: usize, buf_bytes: usize) -> Self {
        Self {
            intern_map: FxMap::with_capacity(names),
            intern_vec: Vec::with_capacity(names),
            scratch_reads: Vec::with_capacity(reads),
            scratch_buf: Vec::with_capacity(buf_bytes),
        }
    }

    pub fn begin_group(&mut self) {
        self.scratch_reads.clear();
    }

    pub fn record(&mut self, name: &str, kind: u8, hash: u64) {
        let id = if let Some(&existing) = self.intern_map.get(name) {
            existing
        } else {
            let new_id = self.intern_vec.len() as u32;
            self.intern_vec.push(name.to_string());
            self.intern_map.insert(name.to_string(), new_id);
            new_id
        };
        self.scratch_reads.push(InternedRead {
            name_id: id,
            kind,
            hash,
        });
    }

    /// Seal and serialize the current group into the reusable byte buffer in canonical sorted/deduped order.
    pub fn seal_group(&mut self, mod_name: &str) -> &[u8] {
        let names = &self.intern_vec;
        self.scratch_reads.sort_unstable_by(|a, b| {
            names[a.name_id as usize]
                .cmp(&names[b.name_id as usize])
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.hash.cmp(&b.hash))
        });
        self.scratch_reads.dedup();
        self.scratch_buf.clear();
        self.scratch_buf
            .extend_from_slice(&(mod_name.len() as u32).to_le_bytes());
        self.scratch_buf.extend_from_slice(mod_name.as_bytes());
        self.scratch_buf
            .extend_from_slice(&(self.scratch_reads.len() as u32).to_le_bytes());
        for r in &self.scratch_reads {
            let name = &self.intern_vec[r.name_id as usize];
            self.scratch_buf.push(r.kind);
            self.scratch_buf
                .extend_from_slice(&(name.len() as u32).to_le_bytes());
            self.scratch_buf.extend_from_slice(name.as_bytes());
            self.scratch_buf.extend_from_slice(&r.hash.to_le_bytes());
        }
        &self.scratch_buf
    }
}

/// Canonicalize `stands` rows (sorted and deduplicated for determinism).
pub fn canonicalize_stands(mut rows: Vec<(String, String)>) -> Vec<(String, String)> {
    rows.sort_unstable();
    rows.dedup();
    rows
}

/// Verify strictly monotonic `unfold_rank` across all entries in an artifact body.
pub fn verify_strict_unfold_ranks(ranks: &[u64]) -> bool {
    ranks.windows(2).all(|w| w[0] < w[1])
}
