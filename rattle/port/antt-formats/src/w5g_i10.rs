//! `WP-5g` format slice `w5g_i10`: PartIndex byte-range slicer.

use crate::w5g_i03::PartIndex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice10 { pub index: u32 }
impl FormatSlice10 { pub const fn new() -> Self { Self { index: 10 } } }
impl Default for FormatSlice10 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn part_range(idx: &PartIndex, part: usize) -> Option<(u32, u32)> {
    let start = *idx.begins.get(part)?;
    let end = *idx.begins.get(part + 1)?;
    if start <= end { Some((start, end)) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn part_range_returns_valid_slices() {
        let idx = PartIndex::validate(vec![0, 2, 5], 5, vec!["a".into(), "b".into()], vec![1]).unwrap();
        assert_eq!(part_range(&idx, 0), Some((0, 2)));
        assert_eq!(part_range(&idx, 1), Some((2, 5)));
        assert_eq!(part_range(&idx, 2), None);
    }
}
