//! `WP-5e` text slice `w5e_i39`: CharCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice39 { pub index: u32 }
impl TextSlice39 { pub const fn new() -> Self { Self { index: 39 } } }
impl Default for TextSlice39 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn utf8_char_count(s: &str) -> usize {
    s.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i39() {
        assert_eq!(TextSlice39::new().index, 39);
        assert_eq!(utf8_char_count("αβγ"), 3);
    }
}
