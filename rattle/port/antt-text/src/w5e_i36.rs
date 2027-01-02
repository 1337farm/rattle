//! `WP-5e` text slice `w5e_i36`: BraceExtract.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice36 { pub index: u32 }
impl TextSlice36 { pub const fn new() -> Self { Self { index: 36 } } }
impl Default for TextSlice36 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn strip_outer_braces(s: &str) -> Option<&str> {
    s.trim().strip_prefix('{')?.strip_suffix('}').map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i36() {
        assert_eq!(TextSlice36::new().index, 36);
        assert_eq!(strip_outer_braces("{ x = 1 }"), Some("x = 1"));
    }
}
