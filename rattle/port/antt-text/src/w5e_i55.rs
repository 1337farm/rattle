//! `WP-5e` text slice `w5e_i55`: FormatCompact.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice55 { pub index: u32 }
impl TextSlice55 { pub const fn new() -> Self { Self { index: 55 } } }
impl Default for TextSlice55 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i55() {
        assert_eq!(TextSlice55::new().index, 55);
        assert_eq!(collapse_spaces("a   b\tc"), "a b c");
    }
}
