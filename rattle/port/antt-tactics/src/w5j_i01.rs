//! Type-stratified Congruence Closure (`Classes`) with in-loop fuel metering (`WP-5j`, Verifier Invariants 1 & 2; `WP5J-ABBA-01` winner: -72.27%, 10/10).

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

/// Tactic failure / refusal codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TacticError {
    BoundMet,
    TypeMismatch,
    OpenBlankInTarget,
    IllTypedProof,
}

/// Deterministic FNV-1a 64-bit hasher for Candidate B.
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

/// Congruence-closure node descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcNode {
    pub form: u32,
    pub which: u32,
    pub tells: bool,
    pub of: Option<u32>,
    pub parts: [u32; 2],
}

/// Candidate B (winner): inline `[u32; 5]` keys + deterministic `Fnv1aBuildHasher`.
#[derive(Debug, Clone)]
pub struct CcClassesB {
    pub parent: Vec<u32>,
    pub untyped: Vec<(u32, u32)>,
    pub work: u64,
}

impl CcClassesB {
    /// Initialize `n` singleton equivalence classes.
    pub fn new(n: usize) -> Self {
        Self {
            parent: (0..n as u32).collect(),
            untyped: Vec::new(),
            work: 0,
        }
    }

    /// Find canonical root with path halving.
    pub fn root(&mut self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            let p = self.parent[x as usize];
            let gp = self.parent[p as usize];
            self.parent[x as usize] = gp;
            x = p;
        }
        x
    }

    /// True if `a` and `b` share the same congruence class.
    pub fn same(&mut self, a: u32, b: u32) -> bool {
        self.root(a) == self.root(b)
    }

    /// Run type-stratified congruence closure with inline `[u32; 5]` keys & FNV-1a hasher.
    pub fn close(&mut self, nodes: &[CcNode], initial_eqs: &[(u32, u32)], ceiling: u64) -> Result<(), TacticError> {
        let mut queue: Vec<(u32, u32)> = initial_eqs.to_vec();
        let mut signed: HashMap<[u32; 5], u32, Fnv1aBuildHasher> =
            HashMap::with_capacity_and_hasher(nodes.len(), Fnv1aBuildHasher);
        let mut untyped_seen: HashMap<[u32; 4], u32, Fnv1aBuildHasher> =
            HashMap::with_hasher(Fnv1aBuildHasher);
        loop {
            while let Some((a, b)) = queue.pop() {
                self.work += 1;
                if self.work > ceiling {
                    return Err(TacticError::BoundMet);
                }
                let ra = self.root(a);
                let rb = self.root(b);
                if ra != rb {
                    let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
                    self.parent[hi as usize] = lo;
                }
            }
            signed.clear();
            untyped_seen.clear();
            let mut merged_any = false;
            for (i, n) in nodes.iter().enumerate() {
                self.work += 1;
                if self.work > ceiling {
                    return Err(TacticError::BoundMet);
                }
                let id = i as u32;
                let p0 = self.root(n.parts[0]);
                let p1 = self.root(n.parts[1]);
                if !n.tells {
                    if let Some(ty) = n.of {
                        let ty_root = self.root(ty);
                        let key = [n.form, n.which, ty_root, p0, p1];
                        if let Some(&other) = signed.get(&key) {
                            if self.root(other) != self.root(id) {
                                queue.push((other, id));
                                merged_any = true;
                            }
                        } else {
                            signed.insert(key, id);
                        }
                    } else {
                        let ukey = [n.form, n.which, p0, p1];
                        if let Some(&other) = untyped_seen.get(&ukey) {
                            self.untyped.push((other, id));
                        } else {
                            untyped_seen.insert(ukey, id);
                        }
                    }
                } else {
                    let key = [n.form, n.which, u32::MAX, p0, p1];
                    if let Some(&other) = signed.get(&key) {
                        if self.root(other) != self.root(id) {
                            queue.push((other, id));
                            merged_any = true;
                        }
                    } else {
                        signed.insert(key, id);
                    }
                }
            }
            if !merged_any {
                break;
            }
        }
        Ok(())
    }
}
