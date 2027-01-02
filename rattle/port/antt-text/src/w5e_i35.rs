//! `WP-5e` text slice `w5e_i35`: ImportLine.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice35 { pub index: u32 }
impl TextSlice35 { pub const fn new() -> Self { Self { index: 35 } } }
impl Default for TextSlice35 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn parse_import_target(line: &str) -> Option<&str> {
    line.trim().strip_prefix("import ")?.split_whitespace().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i35() {
        assert_eq!(TextSlice35::new().index, 35);
        assert_eq!(parse_import_target("import Core.Nat"), Some("Core.Nat"));
    }
}
