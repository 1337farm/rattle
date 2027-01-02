//! `WP-5e` text slice `w5e_i47`: UpperStart.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice47 { pub index: u32 }
impl TextSlice47 { pub const fn new() -> Self { Self { index: 47 } } }
impl Default for TextSlice47 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_type_ident(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i47() {
        assert_eq!(TextSlice47::new().index, 47);
        assert!(is_type_ident("Nat")); assert!(!is_type_ident("nat"));
    }
}
