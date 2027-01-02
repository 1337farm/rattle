//! `WP-5e` text slice `w5e_i59`: DepthGuard.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice59 { pub index: u32 }
impl TextSlice59 { pub const fn new() -> Self { Self { index: 59 } } }
impl Default for TextSlice59 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn check_nesting_limit(depth: u32) -> bool {
    depth <= crate::w5e_i01::DEEPEST
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i59() {
        assert_eq!(TextSlice59::new().index, 59);
        assert!(check_nesting_limit(48)); assert!(!check_nesting_limit(49));
    }
}
