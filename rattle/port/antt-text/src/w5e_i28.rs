//! `WP-5e` text slice `w5e_i28`: LineSlice.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice28 { pub index: u32 }
impl TextSlice28 { pub const fn new() -> Self { Self { index: 28 } } }
impl Default for TextSlice28 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn line_at(s: &str, zero_based: usize) -> Option<&str> {
    s.lines().nth(zero_based)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i28() {
        assert_eq!(TextSlice28::new().index, 28);
        assert_eq!(line_at("a\nb\nc", 1), Some("b"));
    }
}
