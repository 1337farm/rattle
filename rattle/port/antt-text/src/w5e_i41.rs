//! `WP-5e` text slice `w5e_i41`: LineWidthCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice41 { pub index: u32 }
impl TextSlice41 { pub const fn new() -> Self { Self { index: 41 } } }
impl Default for TextSlice41 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn all_lines_within(s: &str, max_cols: usize) -> bool {
    s.lines().all(|l| l.chars().count() <= max_cols)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i41() {
        assert_eq!(TextSlice41::new().index, 41);
        assert!(all_lines_within("ab\ncd", 2)); assert!(!all_lines_within("abc", 2));
    }
}
