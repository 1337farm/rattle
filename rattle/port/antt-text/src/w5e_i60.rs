//! `WP-5e` text slice `w5e_i60`: TextSurfaceAudit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice60 { pub index: u32 }
impl TextSlice60 { pub const fn new() -> Self { Self { index: 60 } } }
impl Default for TextSlice60 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn text_surface_valid() -> bool {
    crate::w5e_i01::DEEPEST == 48 && crate::w5e_i11::is_balanced_delims("()")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i60() {
        assert_eq!(TextSlice60::new().index, 60);
        assert!(text_surface_valid());
    }
}
