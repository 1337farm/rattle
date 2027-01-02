//! `WP-5e` text slice `w5e_i03`: IdentStart.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice03 { pub index: u32 }
impl TextSlice03 { pub const fn new() -> Self { Self { index: 3 } } }
impl Default for TextSlice03 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i03() {
        assert_eq!(TextSlice03::new().index, 3);
        assert!(is_ident_start('a')); assert!(!is_ident_start('9'));
    }
}
