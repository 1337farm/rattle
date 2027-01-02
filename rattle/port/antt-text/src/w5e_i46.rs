//! `WP-5e` text slice `w5e_i46`: SingleQuoteCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice46 { pub index: u32 }
impl TextSlice46 { pub const fn new() -> Self { Self { index: 46 } } }
impl Default for TextSlice46 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_single_quoted(s: &str) -> bool {
    s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i46() {
        assert_eq!(TextSlice46::new().index, 46);
        assert!(is_single_quoted("'a'"));
    }
}
