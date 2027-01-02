//! `WP-5g` format slice `w5g_i18`: Sorted unique u32 table validator & builder.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice18 { pub index: u32 }
impl FormatSlice18 { pub const fn new() -> Self { Self { index: 18 } } }
impl Default for FormatSlice18 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_strictly_sorted_u32(slice: &[u32]) -> bool {
    slice.windows(2).all(|w| w[0] < w[1])
}

#[must_use]
pub fn canonicalize_u32_set(mut vals: Vec<u32>) -> Vec<u32> {
    vals.sort_unstable();
    vals.dedup();
    vals
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonicalize_produces_strictly_sorted_set() {
        let v = canonicalize_u32_set(vec![3, 1, 2, 1]);
        assert_eq!(v, vec![1, 2, 3]);
        assert!(is_strictly_sorted_u32(&v));
    }
}
