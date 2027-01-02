//! `WP-5e` text slice `w5e_i19`: SplitQualified.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice19 { pub index: u32 }
impl TextSlice19 { pub const fn new() -> Self { Self { index: 19 } } }
impl Default for TextSlice19 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_qualified_name(name: &str) -> Vec<&str> {
    name.split('.').filter(|p| !p.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i19() {
        assert_eq!(TextSlice19::new().index, 19);
        assert_eq!(split_qualified_name("A.B.c"), vec!["A", "B", "c"]);
    }
}
