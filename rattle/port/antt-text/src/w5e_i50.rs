//! `WP-5e` text slice `w5e_i50`: UniverseSyntax.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice50 { pub index: u32 }
impl TextSlice50 { pub const fn new() -> Self { Self { index: 50 } } }
impl Default for TextSlice50 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn parse_type_level_lit(s: &str) -> Option<u32> {
    s.trim().strip_prefix("Type")?.trim().parse::<u32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i50() {
        assert_eq!(TextSlice50::new().index, 50);
        assert_eq!(parse_type_level_lit("Type 2"), Some(2));
    }
}
