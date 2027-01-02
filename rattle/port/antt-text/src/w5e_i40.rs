//! `WP-5e` text slice `w5e_i40`: MaxLineWidth.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice40 { pub index: u32 }
impl TextSlice40 { pub const fn new() -> Self { Self { index: 40 } } }
impl Default for TextSlice40 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn max_line_width(s: &str) -> usize {
    s.lines().map(|l| l.chars().count()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i40() {
        assert_eq!(TextSlice40::new().index, 40);
        assert_eq!(max_line_width("a\nabcd\nab"), 4);
    }
}
