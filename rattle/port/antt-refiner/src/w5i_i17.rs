//! `WP-5i` refiner slice `w5i_i17`: LinearSpine.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice17 { pub index: u32 }
impl RefinerSlice17 { pub const fn new() -> Self { Self { index: 17 } } }
impl Default for RefinerSlice17 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_pattern_spine(vars: &[u32]) -> bool {
    let mut s = vars.to_vec(); s.sort_unstable(); s.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i17() {
        assert_eq!(RefinerSlice17::new().index, 17);
        assert!(is_pattern_spine(&[0, 2, 1])); assert!(!is_pattern_spine(&[1, 1]));
    }
}
