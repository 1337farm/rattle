//! `WP-5e` text slice `w5e_i04`: IdentContinue.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice04 { pub index: u32 }
impl TextSlice04 { pub const fn new() -> Self { Self { index: 4 } } }
impl Default for TextSlice04 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '\'' | '-')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i04() {
        assert_eq!(TextSlice04::new().index, 4);
        assert!(is_ident_continue('9')); assert!(!is_ident_continue(' '));
    }
}
