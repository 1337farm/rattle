//! `WP-5e` text slice `w5e_i58`: SourceDigest.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice58 { pub index: u32 }
impl TextSlice58 { pub const fn new() -> Self { Self { index: 58 } } }
impl Default for TextSlice58 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn source_fingerprint(s: &str) -> u64 {
    crate::w5e_i27::hash_text_fnv64(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i58() {
        assert_eq!(TextSlice58::new().index, 58);
        assert_eq!(source_fingerprint("x"), source_fingerprint("x"));
    }
}
