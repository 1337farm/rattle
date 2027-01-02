//! `WP-5e` text slice `w5e_i43`: BlankLineFilter.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice43 { pub index: u32 }
impl TextSlice43 { pub const fn new() -> Self { Self { index: 43 } } }
impl Default for TextSlice43 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn non_blank_lines(s: &str) -> Vec<&str> {
    s.lines().filter(|l| !l.trim().is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i43() {
        assert_eq!(TextSlice43::new().index, 43);
        assert_eq!(non_blank_lines("a\n  \nb"), vec!["a", "b"]);
    }
}
