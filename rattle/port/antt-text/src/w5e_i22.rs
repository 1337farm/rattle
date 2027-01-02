//! `WP-5e` text slice `w5e_i22`: TokenSplit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice22 { pub index: u32 }
impl TextSlice22 { pub const fn new() -> Self { Self { index: 22 } } }
impl Default for TextSlice22 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_simple_tokens(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i22() {
        assert_eq!(TextSlice22::new().index, 22);
        assert_eq!(split_simple_tokens("def x = 1"), vec!["def", "x", "=", "1"]);
    }
}
