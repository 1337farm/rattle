//! `WP-6 T2` proved-kernel slice `w6_i24`: Topological DAG cycle & height verifier over `CertNode`.

use crate::w6_i23::CertNode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice24 { pub index: u32 }
impl ProvedKernelSlice24 { pub const fn new() -> Self { Self { index: 24 } } }
impl Default for ProvedKernelSlice24 { fn default() -> Self { Self::new() } }

/// Verify every node's height is strictly greater than all its dependency heights and all deps exist.
#[must_use]
pub fn verify_height_dag(nodes: &[CertNode]) -> bool {
    for n in nodes {
        for &dep_id in &n.deps {
            let Some(dep) = nodes.iter().find(|c| c.id == dep_id) else {
                return false;
            };
            if n.height <= dep.height {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn height_dag_rejects_cycles_and_missing_deps() {
        let ok = [CertNode { id: 0, height: 1, deps: vec![] }, CertNode { id: 1, height: 2, deps: vec![0] }];
        assert!(verify_height_dag(&ok));
        let bad = [CertNode { id: 0, height: 2, deps: vec![1] }, CertNode { id: 1, height: 2, deps: vec![0] }];
        assert!(!verify_height_dag(&bad));
    }
}
