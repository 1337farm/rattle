//! `WP-5e` text slice `w5e_i07`: KeywordMatch.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice07 { pub index: u32 }
impl TextSlice07 { pub const fn new() -> Self { Self { index: 7 } } }
impl Default for TextSlice07 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_keyword(tok: &str) -> bool {
    matches!(tok, "def" | "let" | "in" | "fun" | "match" | "type" | "record" | "data" | "where" | "with")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i07() {
        assert_eq!(TextSlice07::new().index, 7);
        assert!(is_keyword("def")); assert!(!is_keyword("foo"));
    }
}
