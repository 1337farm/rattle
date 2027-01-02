//! `WP-5e` text slice `w5e_i21`: BlockCommentDepth.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice21 { pub index: u32 }
impl TextSlice21 { pub const fn new() -> Self { Self { index: 21 } } }
impl Default for TextSlice21 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn has_balanced_block_comments(s: &str) -> bool {
    let b = s.as_bytes(); let (mut i, mut d) = (0usize, 0usize); while i + 1 < b.len() { if b[i] == b'{' && b[i+1] == b'-' { d += 1; i += 2; } else if b[i] == b'-' && b[i+1] == b'}' { if d == 0 { return false; } d -= 1; i += 2; } else { i += 1; } } d == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i21() {
        assert_eq!(TextSlice21::new().index, 21);
        assert!(has_balanced_block_comments("{- {- ok -} -}")); assert!(!has_balanced_block_comments("{- unclosed"));
    }
}
