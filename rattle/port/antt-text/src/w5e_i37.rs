//! `WP-5e` text slice `w5e_i37`: BracketExtract.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice37 { pub index: u32 }
impl TextSlice37 { pub const fn new() -> Self { Self { index: 37 } } }
impl Default for TextSlice37 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn strip_outer_brackets(s: &str) -> Option<&str> {
    s.trim().strip_prefix('[')?.strip_suffix(']').map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i37() {
        assert_eq!(TextSlice37::new().index, 37);
        assert_eq!(strip_outer_brackets("[1, 2]"), Some("1, 2"));
    }
}
