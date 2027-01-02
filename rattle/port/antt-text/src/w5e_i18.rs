//! `WP-5e` text slice `w5e_i18`: TrimTrailing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice18 { pub index: u32 }
impl TextSlice18 { pub const fn new() -> Self { Self { index: 18 } } }
impl Default for TextSlice18 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn trim_trailing_spaces(s: &str) -> String {
    s.lines().map(|l| l.trim_end_matches(' ')).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i18() {
        assert_eq!(TextSlice18::new().index, 18);
        assert_eq!(trim_trailing_spaces("a  \nb "), "a\nb");
    }
}
