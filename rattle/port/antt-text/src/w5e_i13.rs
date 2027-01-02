//! `WP-5e` text slice `w5e_i13`: TabCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice13 { pub index: u32 }
impl TextSlice13 { pub const fn new() -> Self { Self { index: 13 } } }
impl Default for TextSlice13 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn contains_tabs(s: &str) -> bool {
    s.as_bytes().contains(&b'\t')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i13() {
        assert_eq!(TextSlice13::new().index, 13);
        assert!(contains_tabs("a\tb")); assert!(!contains_tabs("a b"));
    }
}
