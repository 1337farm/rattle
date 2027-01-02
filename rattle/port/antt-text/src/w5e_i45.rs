//! `WP-5e` text slice `w5e_i45`: QuotedCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice45 { pub index: u32 }
impl TextSlice45 { pub const fn new() -> Self { Self { index: 45 } } }
impl Default for TextSlice45 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_double_quoted(s: &str) -> bool {
    s.len() >= 2 && s.starts_with('"') && s.ends_with('"')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i45() {
        assert_eq!(TextSlice45::new().index, 45);
        assert!(is_double_quoted("\"hi\""));
    }
}
