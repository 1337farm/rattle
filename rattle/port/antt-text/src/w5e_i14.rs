//! `WP-5e` text slice `w5e_i14`: LineCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice14 { pub index: u32 }
impl TextSlice14 { pub const fn new() -> Self { Self { index: 14 } } }
impl Default for TextSlice14 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_lines(s: &str) -> usize {
    if s.is_empty() { 0 } else { s.bytes().filter(|&b| b == b'\n').count() + 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i14() {
        assert_eq!(TextSlice14::new().index, 14);
        assert_eq!(count_lines("a\nb\nc"), 3);
    }
}
