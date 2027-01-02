//! `WP-5e` text slice `w5e_i30`: DocHeader.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice30 { pub index: u32 }
impl TextSlice30 { pub const fn new() -> Self { Self { index: 30 } } }
impl Default for TextSlice30 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn extract_doc_comments(s: &str) -> Vec<&str> {
    s.lines().filter_map(|l| l.trim_start().strip_prefix("--|").map(str::trim)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i30() {
        assert_eq!(TextSlice30::new().index, 30);
        assert_eq!(extract_doc_comments("--| hi\ndef x"), vec!["hi"]);
    }
}
