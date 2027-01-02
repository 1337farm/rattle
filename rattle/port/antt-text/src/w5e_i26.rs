//! `WP-5e` text slice `w5e_i26`: EscapeBackslash.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice26 { pub index: u32 }
impl TextSlice26 { pub const fn new() -> Self { Self { index: 26 } } }
impl Default for TextSlice26 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn escape_basic(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i26() {
        assert_eq!(TextSlice26::new().index, 26);
        assert_eq!(escape_basic("a\"b"), "a\\\"b");
    }
}
