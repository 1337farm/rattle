//! ABBA Candidate A (`HashSet` per call) vs Candidate B (epoch-stamped dense array) cone verifier (`WP6P-ABBA-01`).

use std::collections::HashSet;

/// Compact DAG node for cross-module certificate cone verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertNode {
    pub id: u32,
    pub height: u64,
    pub deps: Vec<u32>,
}

/// Candidate A: per-call `HashSet<u32>` cone walk + FNV-1a digest.
pub fn verify_cone_a(nodes: &[CertNode], roots: &[u32]) -> u64 {
    let mut seen: HashSet<u32> = HashSet::new();
    let mut stack: Vec<u32> = roots.to_vec();
    let mut visited: Vec<u32> = Vec::new();
    while let Some(u) = stack.pop() {
        if !seen.insert(u) {
            continue;
        }
        visited.push(u);
        if let Some(node) = nodes.get(u as usize) {
            for &d in &node.deps {
                stack.push(d);
            }
        }
    }
    visited.sort_unstable();
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for id in visited {
        let height = nodes.get(id as usize).map_or(0, |n| n.height);
        for b in ((id as u64) ^ height.rotate_left(13)).to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// Reusable epoch-stamped dense scratch buffer for Candidate B.
#[derive(Debug, Default, Clone)]
pub struct DenseConeScratch {
    pub seen_epoch: Vec<u32>,
    pub epoch: u32,
    pub stack: Vec<u32>,
    pub visited: Vec<u32>,
}

impl DenseConeScratch {
    /// Candidate B: O(1) epoch-stamped dense array cone walk (zero per-call HashSet allocation).
    pub fn verify_cone_b(&mut self, nodes: &[CertNode], roots: &[u32]) -> u64 {
        if self.seen_epoch.len() < nodes.len() {
            self.seen_epoch.resize(nodes.len(), 0);
        }
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.seen_epoch.fill(0);
            self.epoch = 1;
        }
        let ep = self.epoch;
        self.stack.clear();
        self.visited.clear();
        self.stack.extend_from_slice(roots);
        while let Some(u) = self.stack.pop() {
            let idx = u as usize;
            if idx >= nodes.len() || self.seen_epoch[idx] == ep {
                continue;
            }
            self.seen_epoch[idx] = ep;
            self.visited.push(u);
            self.stack.extend_from_slice(&nodes[idx].deps);
        }
        self.visited.sort_unstable();
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for &id in &self.visited {
            let height = nodes[id as usize].height;
            for b in ((id as u64) ^ height.rotate_left(13)).to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
        h
    }
}
