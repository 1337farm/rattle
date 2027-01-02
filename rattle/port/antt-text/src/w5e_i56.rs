//! `WP-5e` text slice `w5e_i56`: TokenCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice56 { pub index: u32 }
impl TextSlice56 { pub const fn new() -> Self { Self { index: 56 } } }
impl Default for TextSlice56 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_tokens(s: &str) -> usize {
    s.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i56() {
        assert_eq!(TextSlice56::new().index, 56);
        assert_eq!(count_tokens("a b c"), 3);
    }
}
