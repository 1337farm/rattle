//! ABBA Candidate A vs Candidate B constraint scheduler & deterministic FNV-1a-64 hasher (`WP5I-ABBA-01`).

use crate::w5i_i02::{Job, Stage};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

/// Deterministic FNV-1a 64-bit hasher for `HashMap` (Candidate B).
#[derive(Debug, Clone, Copy, Default)]
pub struct Fnv1aBuildHasher;

/// Stateful FNV-1a 64-bit hasher.
#[derive(Debug, Clone, Copy)]
pub struct Fnv1aHasher(u64);

impl Default for Fnv1aHasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv1aHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

impl BuildHasher for Fnv1aBuildHasher {
    type Hasher = Fnv1aHasher;

    fn build_hasher(&self) -> Self::Hasher {
        Fnv1aHasher::default()
    }
}

/// Candidate A: per-step `HashMap` (SipHash) + boxed closure wait queue.
pub fn refine_batch_a(jobs: &[Job]) -> u64 {
    let mut closures: Vec<(Stage, u32, u32, Box<dyn Fn(u32, u32) -> u64>)> = Vec::with_capacity(jobs.len());
    for j in jobs {
        let lhs = j.lhs;
        let rhs = j.rhs;
        closures.push((
            j.stage,
            j.posted,
            j.job_id,
            Box::new(move |a, b| ((a ^ lhs) as u64).wrapping_mul(31).wrapping_add((b ^ rhs) as u64)),
        ));
    }
    closures.sort_by_key(|(s, p, id, _)| (*s, *p, *id));
    let mut seen: HashMap<u32, u64> = HashMap::new();
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for (_, _, id, f) in &closures {
        let prev = seen.get(id).copied().unwrap_or(0);
        let val = f(*id, prev as u32);
        seen.insert(*id, val);
        for b in val.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// Candidate B: reusable flat `Vec<Job>` enum-dispatched queue + deterministic `Fnv1aBuildHasher`.
pub fn refine_batch_b(
    jobs: &[Job],
    scratch: &mut Vec<Job>,
    seen: &mut HashMap<u32, u64, Fnv1aBuildHasher>,
) -> u64 {
    scratch.clear();
    scratch.extend_from_slice(jobs);
    scratch.sort_by_key(|j| (j.stage, j.posted, j.job_id));
    seen.clear();
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for j in scratch.iter() {
        let prev = seen.get(&j.job_id).copied().unwrap_or(0);
        let val = ((j.job_id ^ j.lhs) as u64)
            .wrapping_mul(31)
            .wrapping_add(((prev as u32) ^ j.rhs) as u64);
        seen.insert(j.job_id, val);
        for b in val.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}
