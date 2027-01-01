//! W5o-I05: Pure-std sharded concurrent `Pool` (non-packed `Slot`, 80% load grow guard).

use std::sync::{Arc, Mutex};

use crate::w5o_i06::T;

const SHARDS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub hash: u16,
    pub node: T,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            hash: 0,
            node: T::NONE,
        }
    }
}

#[derive(Debug)]
struct Shard {
    slots: Vec<Slot>,
    count: usize,
}

impl Shard {
    fn new() -> Self {
        Self {
            slots: vec![Slot::default(); 16],
            count: 0,
        }
    }

    fn grow(&mut self) {
        let new_len = self.slots.len().saturating_mul(2);
        let mut next = vec![Slot::default(); new_len];
        for s in &self.slots {
            if s.node != T::NONE {
                let mut at = ((s.hash as usize) * new_len) >> 16;
                while next[at].node != T::NONE {
                    at = (at + 1) % new_len;
                }
                next[at] = *s;
            }
        }
        self.slots = next;
    }

    fn share<F>(&mut self, hash: u16, candidate: T, mut eq_node: F) -> T
    where
        F: FnMut(T) -> bool,
    {
        if candidate == T::NONE {
            return T::NONE;
        }
        if self.count.saturating_mul(5) >= self.slots.len().saturating_mul(4) {
            self.grow();
        }
        let len = self.slots.len();
        let mut at = ((hash as usize) * len) >> 16;
        while self.slots[at].node != T::NONE {
            if self.slots[at].hash == hash && eq_node(self.slots[at].node) {
                return self.slots[at].node;
            }
            at = (at + 1) % len;
        }
        self.slots[at] = Slot {
            hash,
            node: candidate,
        };
        self.count += 1;
        candidate
    }
}

#[derive(Clone, Debug)]
pub struct Pool {
    shards: Arc<[Mutex<Shard>]>,
}

impl Default for Pool {
    fn default() -> Self {
        Self::open()
    }
}

impl Pool {
    pub fn open() -> Self {
        let mut v = Vec::with_capacity(SHARDS);
        for _ in 0..SHARDS {
            v.push(Mutex::new(Shard::new()));
        }
        Self {
            shards: v.into_boxed_slice().into(),
        }
    }

    pub fn share<F>(&self, hash: u32, candidate: T, eq_node: F) -> T
    where
        F: FnMut(T) -> bool,
    {
        let shard_idx = (hash as usize) % self.shards.len();
        let h16 = (hash >> 16) as u16;
        match self.shards[shard_idx].lock() {
            Ok(mut guard) => guard.share(h16, candidate, eq_node),
            Err(_) => candidate,
        }
    }
}
