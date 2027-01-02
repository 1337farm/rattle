//! `WP-5e` text slice `w5e_i15`: Utf8Snap.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice15 { pub index: u32 }
impl TextSlice15 { pub const fn new() -> Self { Self { index: 15 } } }
impl Default for TextSlice15 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn snap_char_boundary_left(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len()); while idx > 0 && !s.is_char_boundary(idx) { idx -= 1; } idx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i15() {
        assert_eq!(TextSlice15::new().index, 15);
        assert_eq!(snap_char_boundary_left("αβ", 1), 0);
    }
}
