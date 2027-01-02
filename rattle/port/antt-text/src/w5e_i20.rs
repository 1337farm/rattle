//! `WP-5e` text slice `w5e_i20`: JoinQualified.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice20 { pub index: u32 }
impl TextSlice20 { pub const fn new() -> Self { Self { index: 20 } } }
impl Default for TextSlice20 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn join_qualified_name(parts: &[&str]) -> String {
    parts.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i20() {
        assert_eq!(TextSlice20::new().index, 20);
        assert_eq!(join_qualified_name(&["A", "b"]), "A.b");
    }
}
