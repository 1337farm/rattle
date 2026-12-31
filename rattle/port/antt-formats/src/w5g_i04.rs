//! Varint encoding & `may_rest` graph reachability — ABBA Candidate A vs Candidate B (`WP5GH-ABBA-01`).

/// Candidate A: per-varint `Vec::new()` encoding.
pub fn encode_varint_a(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
            out.push(b);
        } else {
            out.push(b);
            break;
        }
    }
    out
}

/// Candidate B: stack `[u8; 10]` varint encoding appended directly into target buffer.
pub fn encode_varint_b(mut v: u64, dst: &mut Vec<u8>) {
    let mut tmp = [0u8; 10];
    let mut n = 0usize;
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            tmp[n] = b | 0x80;
            n += 1;
        } else {
            tmp[n] = b;
            n += 1;
            break;
        }
    }
    dst.extend_from_slice(&tmp[..n]);
}

/// Candidate A: adjacency-list `Vec<Vec<u32>>` + `Vec<bool>` visited for `may_rest` reachability.
pub fn may_rest_a(adj: &[Vec<u32>], seeds: &[u32]) -> Vec<u32> {
    let n = adj.len();
    let mut seen = vec![false; n];
    let mut stack = Vec::new();
    for &s in seeds {
        let idx = s as usize;
        if idx < n && !seen[idx] {
            seen[idx] = true;
            stack.push(idx);
        }
    }
    while let Some(u) = stack.pop() {
        for &v in &adj[u] {
            let vi = v as usize;
            if vi < n && !seen[vi] {
                seen[vi] = true;
                stack.push(vi);
            }
        }
    }
    let mut out = Vec::new();
    for (i, &flag) in seen.iter().enumerate() {
        if flag {
            out.push(i as u32);
        }
    }
    out
}

/// Flat CSR graph for Candidate B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsrGraph {
    pub offsets: Vec<u32>,
    pub edges: Vec<u32>,
}

impl CsrGraph {
    /// Build flat CSR from adjacency lists.
    pub fn from_adj(adj: &[Vec<u32>]) -> Self {
        let mut offsets = Vec::with_capacity(adj.len() + 1);
        let mut edges = Vec::new();
        offsets.push(0);
        for row in adj {
            edges.extend_from_slice(row);
            offsets.push(edges.len() as u32);
        }
        Self { offsets, edges }
    }

    /// Candidate B: flat CSR + `Vec<u64>` bitset visited for `may_rest` reachability.
    pub fn may_rest_b(&self, seeds: &[u32], stack: &mut Vec<u32>, words: &mut Vec<u64>, out: &mut Vec<u32>) {
        let n = self.offsets.len().saturating_sub(1);
        let word_len = (n + 63) / 64;
        words.clear();
        words.resize(word_len, 0);
        stack.clear();
        out.clear();
        for &s in seeds {
            let idx = s as usize;
            if idx < n {
                let w = idx >> 6;
                let mask = 1u64 << (idx & 63);
                if (words[w] & mask) == 0 {
                    words[w] |= mask;
                    stack.push(s);
                }
            }
        }
        while let Some(u) = stack.pop() {
            let ui = u as usize;
            let start = self.offsets[ui] as usize;
            let end = self.offsets[ui + 1] as usize;
            for &v in &self.edges[start..end] {
                let vi = v as usize;
                if vi < n {
                    let w = vi >> 6;
                    let mask = 1u64 << (vi & 63);
                    if (words[w] & mask) == 0 {
                        words[w] |= mask;
                        stack.push(v);
                    }
                }
            }
        }
        for (wi, &word) in words.iter().enumerate() {
            let mut rem = word;
            while rem != 0 {
                let tz = rem.trailing_zeros() as usize;
                out.push(((wi << 6) + tz) as u32);
                rem &= rem - 1;
            }
        }
    }
}
