//! `WP-5e` text slice `w5e_i38`: CommaSplit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice38 { pub index: u32 }
impl TextSlice38 { pub const fn new() -> Self { Self { index: 38 } } }
impl Default for TextSlice38 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_csv_trimmed(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).filter(|p| !p.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i38() {
        assert_eq!(TextSlice38::new().index, 38);
        assert_eq!(split_csv_trimmed("a, b, c"), vec!["a", "b", "c"]);
    }
}
