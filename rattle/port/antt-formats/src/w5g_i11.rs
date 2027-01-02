//! `WP-5g` format slice `w5g_i11`: PartIndex binary-search name lookup.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice11 { pub index: u32 }
impl FormatSlice11 { pub const fn new() -> Self { Self { index: 11 } } }
impl Default for FormatSlice11 { fn default() -> Self { Self::new() } }

use crate::w5g_i03::PartIndex;

#[must_use]
pub fn find_part_by_name(idx: &PartIndex, name: &str) -> Option<usize> {
    idx.names.binary_search_by(|s| s.as_str().cmp(name)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn find_part_uses_sorted_names() {
        let idx = PartIndex::validate(vec![0, 2, 5], 5, vec!["alpha".into(), "beta".into()], vec![1]).unwrap();
        assert_eq!(find_part_by_name(&idx, "beta"), Some(1));
        assert_eq!(find_part_by_name(&idx, "gamma"), None);
    }
}
