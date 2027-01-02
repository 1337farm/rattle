//! `WP-5e` text slice `w5e_i34`: DefHeader.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice34 { pub index: u32 }
impl TextSlice34 { pub const fn new() -> Self { Self { index: 34 } } }
impl Default for TextSlice34 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn parse_def_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix("def ")?.split_whitespace().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i34() {
        assert_eq!(TextSlice34::new().index, 34);
        assert_eq!(parse_def_name("def add : Nat"), Some("add"));
    }
}
