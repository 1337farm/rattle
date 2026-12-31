#![forbid(unsafe_code)]

use crate::w5f_i01::BytesMode;

const P1: u64 = 0x9e37_79b1_85eb_ca87;
const P2: u64 = 0xc2b2_ae3d_27d4_eb4f;
const P3: u64 = 0x1656_67b1_9e37_79f9;
const P4: u64 = 0x85eb_ca77_c2b2_ae63;
const P5: u64 = 0x27d4_eb2f_1656_67c5;

#[inline]
fn round(acc: u64, lane: u64) -> u64 {
    acc.wrapping_add(lane.wrapping_mul(P2))
        .rotate_left(31)
        .wrapping_mul(P1)
}

#[inline]
fn merge_round(acc: u64, val: u64) -> u64 {
    (acc ^ round(0, val))
        .wrapping_mul(P1)
        .wrapping_add(P4)
}

/// Pure-Rust XXH64 streaming hasher (seed 0) supporting Candidate A (lane-loop) and Candidate B (register-hoisted).
#[derive(Debug, Clone)]
pub struct Xxh64 {
    total: u64,
    lanes: [u64; 4],
    tail: [u8; 32],
    held: usize,
}

impl Xxh64 {
    pub fn new(seed: u64) -> Self {
        Self {
            total: 0,
            lanes: [
                seed.wrapping_add(P1).wrapping_add(P2),
                seed.wrapping_add(P2),
                seed,
                seed.wrapping_sub(P1),
            ],
            tail: [0u8; 32],
            held: 0,
        }
    }

    pub fn update(&mut self, mut bytes: &[u8], mode: BytesMode) {
        self.total = self.total.wrapping_add(bytes.len() as u64);
        if self.held + bytes.len() < 32 {
            self.tail[self.held..self.held + bytes.len()].copy_from_slice(bytes);
            self.held += bytes.len();
            return;
        }
        if self.held > 0 {
            let need = 32 - self.held;
            self.tail[self.held..32].copy_from_slice(&bytes[..need]);
            let block = self.tail;
            self.stripe_baseline(&block);
            self.held = 0;
            bytes = &bytes[need..];
        }
        match mode {
            BytesMode::Baseline => {
                while bytes.len() >= 32 {
                    let mut block = [0u8; 32];
                    block.copy_from_slice(&bytes[..32]);
                    self.stripe_baseline(&block);
                    bytes = &bytes[32..];
                }
            }
            BytesMode::FastPath => {
                let [mut v0, mut v1, mut v2, mut v3] = self.lanes;
                let mut chunks = bytes.chunks_exact(32);
                for c in &mut chunks {
                    let l0 = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
                    let l1 = u64::from_le_bytes([c[8], c[9], c[10], c[11], c[12], c[13], c[14], c[15]]);
                    let l2 = u64::from_le_bytes([c[16], c[17], c[18], c[19], c[20], c[21], c[22], c[23]]);
                    let l3 = u64::from_le_bytes([c[24], c[25], c[26], c[27], c[28], c[29], c[30], c[31]]);
                    v0 = round(v0, l0);
                    v1 = round(v1, l1);
                    v2 = round(v2, l2);
                    v3 = round(v3, l3);
                }
                self.lanes = [v0, v1, v2, v3];
                bytes = chunks.remainder();
            }
        }
        if !bytes.is_empty() {
            self.tail[..bytes.len()].copy_from_slice(bytes);
            self.held = bytes.len();
        }
    }

    fn stripe_baseline(&mut self, block: &[u8; 32]) {
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            let off = i * 8;
            let val = u64::from_le_bytes([
                block[off],
                block[off + 1],
                block[off + 2],
                block[off + 3],
                block[off + 4],
                block[off + 5],
                block[off + 6],
                block[off + 7],
            ]);
            *lane = round(*lane, val);
        }
    }

    pub fn finish(&self) -> u64 {
        let mut h = if self.total >= 32 {
            let mut acc = self.lanes[0]
                .rotate_left(1)
                .wrapping_add(self.lanes[1].rotate_left(7))
                .wrapping_add(self.lanes[2].rotate_left(12))
                .wrapping_add(self.lanes[3].rotate_left(18));
            for &v in &self.lanes {
                acc = merge_round(acc, v);
            }
            acc
        } else {
            self.lanes[2].wrapping_add(P5)
        };
        h = h.wrapping_add(self.total);
        let mut rem = &self.tail[..self.held];
        while rem.len() >= 8 {
            let k1 = round(
                0,
                u64::from_le_bytes([
                    rem[0], rem[1], rem[2], rem[3], rem[4], rem[5], rem[6], rem[7],
                ]),
            );
            h ^= k1;
            h = h.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
            rem = &rem[8..];
        }
        if rem.len() >= 4 {
            let k = u32::from_le_bytes([rem[0], rem[1], rem[2], rem[3]]) as u64;
            h ^= k.wrapping_mul(P1);
            h = h.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
            rem = &rem[4..];
        }
        for &b in rem {
            h ^= u64::from(b).wrapping_mul(P5);
            h = h.rotate_left(11).wrapping_mul(P1);
        }
        h ^= h >> 33;
        h = h.wrapping_mul(P2);
        h ^= h >> 29;
        h = h.wrapping_mul(P3);
        h ^= h >> 32;
        h
    }
}

pub fn xxh64_oneshot(bytes: &[u8], mode: BytesMode) -> u64 {
    let mut h = Xxh64::new(0);
    h.update(bytes, mode);
    h.finish()
}

/// Deterministic LCG test pattern (`100_003` bytes -> `0xaa3d_6e1c_838c_3726`).
pub fn test_pattern(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s: u64 = 0x9e37_79b1_85eb_ca87;
    for _ in 0..n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        out.push((s >> 56) as u8);
    }
    out
}
