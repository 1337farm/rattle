//! `WP-6 T2` proved-kernel slice `w6_i33`: Dependency cone set difference.

use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice33 { pub index: u32 }
impl ProvedKernelSlice33 { pub const fn new() -> Self { Self { index: 33 } } }
impl Default for ProvedKernelSlice33 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConeDiff {
    pub added: Vec<u32>,
    pub removed: Vec<u32>,
}

#[must_use]
pub fn diff_cones(before: &[u32], after: &[u32]) -> ConeDiff {
    let b: BTreeSet<u32> = before.iter().copied().collect();
    let a: BTreeSet<u32> = after.iter().copied().collect();
    ConeDiff {
        added: a.difference(&b).copied().collect(),
        removed: b.difference(&a).copied().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cone_diff_identifies_added_and_removed() {
        let d = diff_cones(&[1, 2, 3], &[2, 3, 4]);
        assert_eq!(d.added, vec![4]);
        assert_eq!(d.removed, vec![1]);
    }
}
