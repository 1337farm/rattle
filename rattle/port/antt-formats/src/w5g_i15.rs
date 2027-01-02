//! `WP-5g` format slice `w5g_i15`: Canonical 64-bit FNV-1a checksum.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice15 { pub index: u32 }
impl FormatSlice15 { pub const fn new() -> Self { Self { index: 15 } } }
impl Default for FormatSlice15 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fnv1a_is_deterministic() {
        assert_eq!(fnv1a_64(b"rattle"), fnv1a_64(b"rattle"));
        assert_ne!(fnv1a_64(b"rattle"), fnv1a_64(b"rant"));
    }
}
