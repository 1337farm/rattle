//! `WP-5e` text slice `w5e_i48`: LowerStart.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice48 { pub index: u32 }
impl TextSlice48 { pub const fn new() -> Self { Self { index: 48 } } }
impl Default for TextSlice48 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_value_ident(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i48() {
        assert_eq!(TextSlice48::new().index, 48);
        assert!(is_value_ident("add")); assert!(!is_value_ident("Nat"));
    }
}
