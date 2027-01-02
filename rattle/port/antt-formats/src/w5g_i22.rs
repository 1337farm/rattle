//! `WP-5g` format slice `w5g_i22`: Checked prefix-sum offset table builder.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice22 { pub index: u32 }
impl FormatSlice22 { pub const fn new() -> Self { Self { index: 22 } } }
impl Default for FormatSlice22 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn build_offsets(lengths: &[usize]) -> Option<Vec<usize>> {
    let mut out = Vec::with_capacity(lengths.len() + 1);
    let mut acc = 0usize;
    out.push(0);
    for &len in lengths {
        acc = acc.checked_add(len)?;
        out.push(acc);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offsets_accumulate_and_guard_overflow() {
        assert_eq!(build_offsets(&[2, 3, 4]), Some(vec![0, 2, 5, 9]));
        assert_eq!(build_offsets(&[usize::MAX, 1]), None);
    }
}
