//! `WP-5g` format slice `w5g_i12`: Cluster completeness & cardinality summary.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice12 { pub index: u32 }
impl FormatSlice12 { pub const fn new() -> Self { Self { index: 12 } } }
impl Default for FormatSlice12 { fn default() -> Self { Self::new() } }

use crate::w5g_i03::Cluster;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClusterStats { pub total: usize, pub left_out: usize, pub total_items: usize }

#[must_use]
pub fn summarize_clusters(clusters: &[Cluster]) -> ClusterStats {
    ClusterStats {
        total: clusters.len(),
        left_out: clusters.iter().filter(|c| c.left_out).count(),
        total_items: clusters.iter().map(|c| c.items.len()).sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cluster_stats_counts_left_out() {
        let c = Cluster { key: "k".into(), left_out: true, needs: vec![], outside: vec![], items: vec![1, 2], rows: vec![], rests: vec![] };
        let s = summarize_clusters(&[c]);
        assert_eq!(s, ClusterStats { total: 1, left_out: 1, total_items: 2 });
    }
}
