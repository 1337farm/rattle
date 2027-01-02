//! `WP-5g` format slice `w5g_i25`: CSR reachability count helper.

use crate::w5g_i04::CsrGraph;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice25 { pub index: u32 }
impl FormatSlice25 { pub const fn new() -> Self { Self { index: 25 } } }
impl Default for FormatSlice25 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn reachable_count(csr: &CsrGraph, seeds: &[u32]) -> usize {
    let (mut st, mut wd, mut out) = (Vec::new(), Vec::new(), Vec::new());
    csr.may_rest_b(seeds, &mut st, &mut wd, &mut out);
    out.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csr_reachability_counts_nodes() {
        let csr = CsrGraph::from_adj(&[vec![1], vec![2], vec![]]);
        assert!(reachable_count(&csr, &[0]) >= 1);
    }
}
