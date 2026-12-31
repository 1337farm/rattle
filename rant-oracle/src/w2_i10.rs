use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use crate::w2_i06::OracleError;

/// Candidate A (Baseline): `BTreeMap<[u8; 32], Instant>` TTL replay table with `O(N)` retain on full.
#[derive(Debug)]
pub struct BaselineBTreeReplayTable {
    entries: BTreeMap<[u8; 32], Instant>,
    capacity: usize,
    ttl: Duration,
}

impl BaselineBTreeReplayTable {
    pub fn new(capacity: usize, ttl: Duration) -> Result<Self, OracleError> {
        if capacity == 0 || ttl.is_zero() {
            return Err(OracleError::InvalidConfig);
        }
        Ok(Self {
            entries: BTreeMap::new(),
            capacity,
            ttl,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Strict reject-on-full: prunes entries where `now >= expires_at`; never evicts active nonces.
    pub fn check_and_insert(&mut self, nonce: [u8; 32], now: Instant) -> Result<(), OracleError> {
        if let Some(&exp) = self.entries.get(&nonce) {
            if now < exp {
                return Err(OracleError::ReplayNonce);
            }
            self.entries.remove(&nonce);
        }
        if self.entries.len() >= self.capacity {
            self.entries.retain(|_, exp| now < *exp);
            if self.entries.len() >= self.capacity {
                return Err(OracleError::ReplayNonce);
            }
        }
        let expires_at = now.checked_add(self.ttl).ok_or(OracleError::Timeout)?;
        self.entries.insert(nonce, expires_at);
        Ok(())
    }
}

/// Candidate B (Round-2 Amended): Fixed-capacity open-addressed power-of-two table indexed by
/// 32-byte seeded mixer + `VecDeque<(Instant, [u8; 32])>` FIFO expiry queue + backward-shift delete
/// by `[u8; 32]` key (immune to stale-index corruption; strict reject-on-full; never evicts active).
#[derive(Debug)]
pub struct FastReplayTable {
    slots: Vec<Option<[u8; 32]>>,
    expiry: VecDeque<(Instant, [u8; 32])>,
    len: usize,
    capacity: usize,
    ttl: Duration,
    seed: u64,
}

impl FastReplayTable {
    pub fn new(capacity: usize, ttl: Duration, seed: u64) -> Result<Self, OracleError> {
        if capacity == 0 || ttl.is_zero() {
            return Err(OracleError::InvalidConfig);
        }
        let min_slots = capacity.checked_mul(2).ok_or(OracleError::InvalidConfig)?;
        let slot_cap = min_slots.checked_next_power_of_two().ok_or(OracleError::InvalidConfig)?;
        Ok(Self {
            slots: vec![None; slot_cap],
            expiry: VecDeque::with_capacity(capacity),
            len: 0,
            capacity,
            ttl,
            seed,
        })
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Mixes all 32 bytes of `nonce` with per-instance `seed` (defeats first-8-byte prefix DoS).
    #[inline]
    fn hash_nonce(&self, nonce: &[u8; 32]) -> usize {
        const K: u64 = 0x517C_C1B7_2722_0A95;
        let mut h = self.seed;
        for chunk in nonce.chunks_exact(8) {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(chunk);
            let w = u64::from_le_bytes(arr);
            h = (h.rotate_left(7) ^ w).wrapping_mul(K);
        }
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        (h ^ (h >> 33)) as usize
    }

    fn prune_expired(&mut self, now: Instant) {
        while let Some(&(exp, _)) = self.expiry.front() {
            if now >= exp {
                if let Some((_, expired_nonce)) = self.expiry.pop_front() {
                    self.remove_key(&expired_nonce);
                }
            } else {
                break;
            }
        }
    }

    fn contains_key(&self, nonce: &[u8; 32]) -> bool {
        let cap = self.slots.len();
        let mask = cap.wrapping_sub(1);
        let mut idx = self.hash_nonce(nonce) & mask;
        for _ in 0..cap {
            match self.slots.get(idx) {
                Some(Some(existing)) if existing == nonce => return true,
                Some(Some(_)) => idx = idx.wrapping_add(1) & mask,
                _ => return false,
            }
        }
        false
    }

    fn insert_key(&mut self, nonce: [u8; 32]) -> Result<(), OracleError> {
        let cap = self.slots.len();
        let mask = cap.wrapping_sub(1);
        let mut idx = self.hash_nonce(&nonce) & mask;
        for _ in 0..cap {
            let slot = self.slots.get_mut(idx).ok_or(OracleError::OracleInternal)?;
            if slot.is_none() {
                *slot = Some(nonce);
                self.len += 1;
                return Ok(());
            }
            idx = idx.wrapping_add(1) & mask;
        }
        Err(OracleError::ReplayNonce)
    }

    /// Tombstone-free backward-shift deletion by key (safe because `expiry` stores `[u8; 32]`).
    fn remove_key(&mut self, nonce: &[u8; 32]) {
        let cap = self.slots.len();
        let mask = cap.wrapping_sub(1);
        let mut idx = self.hash_nonce(nonce) & mask;
        let mut found = None;
        for _ in 0..cap {
            match self.slots.get(idx) {
                Some(Some(existing)) if existing == nonce => {
                    found = Some(idx);
                    break;
                }
                Some(Some(_)) => idx = idx.wrapping_add(1) & mask,
                _ => return,
            }
        }
        let mut hole = match found {
            Some(i) => i,
            None => return,
        };
        if let Some(s) = self.slots.get_mut(hole) {
            *s = None;
        }
        self.len = self.len.saturating_sub(1);

        let mut scan = hole.wrapping_add(1) & mask;
        for _ in 0..cap {
            let item = match self.slots.get(scan).copied().flatten() {
                Some(v) => v,
                None => break,
            };
            let home = self.hash_nonce(&item) & mask;
            let dist_scan = scan.wrapping_sub(home) & mask;
            let dist_hole = hole.wrapping_sub(home) & mask;
            if dist_hole < dist_scan {
                if let Some(dst) = self.slots.get_mut(hole) {
                    *dst = Some(item);
                }
                if let Some(src) = self.slots.get_mut(scan) {
                    *src = None;
                }
                hole = scan;
            }
            scan = scan.wrapping_add(1) & mask;
        }
    }

    pub fn check_and_insert(&mut self, nonce: [u8; 32], now: Instant) -> Result<(), OracleError> {
        self.prune_expired(now);
        if self.contains_key(&nonce) {
            return Err(OracleError::ReplayNonce);
        }
        if self.len >= self.capacity {
            return Err(OracleError::ReplayNonce);
        }
        let expires_at = now.checked_add(self.ttl).ok_or(OracleError::Timeout)?;
        self.insert_key(nonce)?;
        self.expiry.push_back((expires_at, nonce));
        Ok(())
    }
}
