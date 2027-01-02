//! `WP-6 T2` proved-kernel slice `w6_i37`: Iterative transitive dependency closure over `CertNode`.

use std::collections::BTreeSet;
use crate::w6_i23::CertNode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice37 { pub index: u32 }
impl ProvedKernelSlice37 { pub const fn new() -> Self { Self { index: 37 } } }
impl Default for ProvedKernelSlice37 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn dependency_closure(nodes: &[CertNode], roots: &[u32]) -> Vec<u32> {
    let mut visited = BTreeSet::new();
    let mut stack = roots.to_vec();
    while let Some(id) = stack.pop() {
        if !visited.insert(id) { continue; }
        if let Some(n) = nodes.iter().find(|c| c.id == id) {
            for &d in &n.deps {
                stack.push(d);
            }
        }
    }
    visited.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitive_closure_collects_all_ancestors() {
        let nodes = [
            CertNode { id: 0, height: 1, deps: vec![] },
            CertNode { id: 1, height: 2, deps: vec![0] },
            CertNode { id: 2, height: 3, deps: vec![1] },
        ];
        assert_eq!(dependency_closure(&nodes, &[2]), vec![0, 1, 2]);
    }
}
