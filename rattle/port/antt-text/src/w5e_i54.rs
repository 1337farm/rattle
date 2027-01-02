//! `WP-5e` text slice `w5e_i54`: EqualsSplit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice54 { pub index: u32 }
impl TextSlice54 { pub const fn new() -> Self { Self { index: 54 } } }
impl Default for TextSlice54 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_eq_binding(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.split_once('=')?; Some((a.trim(), b.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i54() {
        assert_eq!(TextSlice54::new().index, 54);
        assert_eq!(split_eq_binding("x = 42"), Some(("x", "42")));
    }
}
