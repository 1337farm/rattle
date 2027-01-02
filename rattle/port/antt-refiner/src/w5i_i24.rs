//! `WP-5i` refiner slice `w5i_i24`: StageOrder.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice24 { pub index: u32 }
impl RefinerSlice24 { pub const fn new() -> Self { Self { index: 24 } } }
impl Default for RefinerSlice24 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn stage_rank(s: crate::w5i_i02::Stage) -> u8 {
    s as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i24() {
        assert_eq!(RefinerSlice24::new().index, 24);
        assert!(stage_rank(crate::w5i_i02::Stage::Walk) < stage_rank(crate::w5i_i02::Stage::Last));
    }
}
