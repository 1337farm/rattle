//! `WP-5g` format slice `w5g_i14`: Kahn deterministic topological sort.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice14 { pub index: u32 }
impl FormatSlice14 { pub const fn new() -> Self { Self { index: 14 } } }
impl Default for FormatSlice14 { fn default() -> Self { Self::new() } }

use std::collections::BinaryHeap;
use std::cmp::Reverse;

#[must_use]
pub fn topo_sort_lex(adj: &[Vec<usize>]) -> Option<Vec<usize>> {
    let n = adj.len();
    let mut indeg = vec![0usize; n];
    for edges in adj {
        for &v in edges {
            if v < n { indeg[v] += 1; }
        }
    }
    let mut heap = BinaryHeap::new();
    for (i, &d) in indeg.iter().enumerate() {
        if d == 0 { heap.push(Reverse(i)); }
    }
    let mut out = Vec::with_capacity(n);
    while let Some(Reverse(u)) = heap.pop() {
        out.push(u);
        for &v in &adj[u] {
            if v < n {
                indeg[v] -= 1;
                if indeg[v] == 0 { heap.push(Reverse(v)); }
            }
        }
    }
    if out.len() == n { Some(out) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn topo_sort_returns_lex_order_or_none_on_cycle() {
        assert_eq!(topo_sort_lex(&[vec![2], vec![2], vec![]]), Some(vec![0, 1, 2]));
        assert_eq!(topo_sort_lex(&[vec![1], vec![0]]), None);
    }
}
