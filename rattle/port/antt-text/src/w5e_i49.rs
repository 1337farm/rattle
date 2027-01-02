//! `WP-5e` text slice `w5e_i49`: HoleSyntax.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice49 { pub index: u32 }
impl TextSlice49 { pub const fn new() -> Self { Self { index: 49 } } }
impl Default for TextSlice49 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_hole_token(s: &str) -> bool {
    s == "_" || s.starts_with('?')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i49() {
        assert_eq!(TextSlice49::new().index, 49);
        assert!(is_hole_token("?goal")); assert!(is_hole_token("_"));
    }
}
