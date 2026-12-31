#![forbid(unsafe_code)]

use crate::w5f_i01::{put_u64, BytesMode, Reader};
use crate::w5f_i02::{test_pattern, xxh64_oneshot, Xxh64};

/// Pre-built workload for `WP5F-ABBA-01`:
/// 100,000 ATB2 level-table reads + 100,000 items::Reader::uint decodes (85% < 128) + 100,003-byte XXH64.
#[derive(Debug, Clone)]
pub struct BytesWorkload {
    pub levels_blob: Vec<u8>,
    pub uints_blob: Vec<u8>,
    pub hash_buf: Vec<u8>,
    pub count: usize,
}

impl BytesWorkload {
    pub fn generate() -> Self {
        let count = 100_000usize;
        let mut levels_blob = Vec::with_capacity(count * 2);
        let mut uints_blob = Vec::with_capacity(count * 2);
        for i in 0..count {
            let lv = if i % 5 == 0 {
                (i as u64) * 13 + 200
            } else {
                (i as u64) % 120
            };
            put_u64(&mut levels_blob, lv);
            let u = if i % 20 < 17 {
                (i as u64) % 127
            } else {
                (i as u64) * 257 + 128
            };
            put_u64(&mut uints_blob, u);
        }
        let hash_buf = test_pattern(100_003);
        Self {
            levels_blob,
            uints_blob,
            hash_buf,
            count,
        }
    }

    pub fn run(&self, mode: BytesMode) -> u64 {
        let mut fold = Xxh64::new(0);
        let mut r1 = Reader::new(&self.levels_blob);
        for _ in 0..self.count {
            if let Ok(slice) = r1.read_level_slice(mode) {
                fold.update(slice, mode);
            }
        }
        let mut r2 = Reader::new(&self.uints_blob);
        let mut acc_u = 0u64;
        for _ in 0..self.count {
            if let Ok(v) = r2.uint(mode) {
                acc_u = acc_u.wrapping_add(v);
            }
        }
        let h_buf = xxh64_oneshot(&self.hash_buf, mode);
        fold.update(&acc_u.to_le_bytes(), mode);
        fold.update(&h_buf.to_le_bytes(), mode);
        fold.finish()
    }
}
