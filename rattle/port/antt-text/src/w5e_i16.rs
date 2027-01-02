//! `WP-5e` text slice `w5e_i16`: Utf8SnapRight.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice16 { pub index: u32 }
impl TextSlice16 { pub const fn new() -> Self { Self { index: 16 } } }
impl Default for TextSlice16 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn snap_char_boundary_right(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len()); while idx < s.len() && !s.is_char_boundary(idx) { idx += 1; } idx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i16() {
        assert_eq!(TextSlice16::new().index, 16);
        assert_eq!(snap_char_boundary_right("αβ", 1), 2);
    }
}
