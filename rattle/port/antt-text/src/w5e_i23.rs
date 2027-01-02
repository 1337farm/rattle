//! `WP-5e` text slice `w5e_i23`: ParenWrap.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice23 { pub index: u32 }
impl TextSlice23 { pub const fn new() -> Self { Self { index: 23 } } }
impl Default for TextSlice23 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn wrap_parens(inner: &str, need: bool) -> String {
    if need { format!("({inner})") } else { inner.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i23() {
        assert_eq!(TextSlice23::new().index, 23);
        assert_eq!(wrap_parens("x", true), "(x)");
    }
}
