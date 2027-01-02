//! `WP-5e` text slice `w5e_i57`: ByteOffsetValid.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice57 { pub index: u32 }
impl TextSlice57 { pub const fn new() -> Self { Self { index: 57 } } }
impl Default for TextSlice57 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_valid_span(s: &str, start: usize, end: usize) -> bool {
    start <= end && end <= s.len() && s.is_char_boundary(start) && s.is_char_boundary(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i57() {
        assert_eq!(TextSlice57::new().index, 57);
        assert!(is_valid_span("abc", 0, 3)); assert!(!is_valid_span("α", 0, 1));
    }
}
