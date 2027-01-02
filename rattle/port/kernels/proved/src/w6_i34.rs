//! `WP-6 T2` proved-kernel slice `w6_i34`: Trusted-computing-base (TCB) summary report.

use crate::w6_i21::Census;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice34 { pub index: u32 }
impl ProvedKernelSlice34 { pub const fn new() -> Self { Self { index: 34 } } }
impl Default for ProvedKernelSlice34 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcbSummary {
    pub trusted_count: usize,
    pub missing_body_count: usize,
    pub clean_proof: bool,
}

#[must_use]
pub fn summarize_tcb(census: &Census) -> TcbSummary {
    let trusted_count = census.on_trust;
    let missing_body_count = census.without_a_body.len();
    TcbSummary {
        trusted_count,
        missing_body_count,
        clean_proof: trusted_count == 0 && missing_body_count == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tcb_summary_marks_clean_only_when_zero_trust_and_complete() {
        let clean = Census { on_trust: 0, without_a_body: vec![], absent: 0 };
        assert!(summarize_tcb(&clean).clean_proof);
        let dirty = Census { on_trust: 1, without_a_body: vec![], absent: 0 };
        assert!(!summarize_tcb(&dirty).clean_proof);
    }
}
