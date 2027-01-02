//! `WP-5e` text slice `w5e_i05`: WhitespaceSkip.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice05 { pub index: u32 }
impl TextSlice05 { pub const fn new() -> Self { Self { index: 5 } } }
impl Default for TextSlice05 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn skip_ascii_ws(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes(); while i < b.len() && b[i].is_ascii_whitespace() { i += 1; } i
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i05() {
        assert_eq!(TextSlice05::new().index, 5);
        assert_eq!(skip_ascii_ws("  \tfoo", 0), 3);
    }
}
