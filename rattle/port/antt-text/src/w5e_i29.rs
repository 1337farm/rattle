//! `WP-5e` text slice `w5e_i29`: SpanExcerpt.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice29 { pub index: u32 }
impl TextSlice29 { pub const fn new() -> Self { Self { index: 29 } } }
impl Default for TextSlice29 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn safe_excerpt(s: &str, start: usize, end: usize) -> &str {
    let a = start.min(s.len()); let b = end.min(s.len()).max(a); if s.is_char_boundary(a) && s.is_char_boundary(b) { &s[a..b] } else { "" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i29() {
        assert_eq!(TextSlice29::new().index, 29);
        assert_eq!(safe_excerpt("hello", 1, 4), "ell");
    }
}
