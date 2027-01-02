//! `WP-5e` text slice `w5e_i53`: ColonSplit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice53 { pub index: u32 }
impl TextSlice53 { pub const fn new() -> Self { Self { index: 53 } } }
impl Default for TextSlice53 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_type_ann(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.split_once(':')?; Some((a.trim(), b.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i53() {
        assert_eq!(TextSlice53::new().index, 53);
        assert_eq!(split_type_ann("x : Nat"), Some(("x", "Nat")));
    }
}
