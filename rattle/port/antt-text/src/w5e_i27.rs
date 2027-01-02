//! `WP-5e` text slice `w5e_i27`: HashText64.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice27 { pub index: u32 }
impl TextSlice27 { pub const fn new() -> Self { Self { index: 27 } } }
impl Default for TextSlice27 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn hash_text_fnv64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325; for b in s.bytes() { h ^= u64::from(b); h = h.wrapping_mul(0x0100_0000_01b3); } h
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i27() {
        assert_eq!(TextSlice27::new().index, 27);
        assert_ne!(hash_text_fnv64("a"), hash_text_fnv64("b"));
    }
}
