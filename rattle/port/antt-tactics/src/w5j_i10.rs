//! `WP-5j` tactic slice `w5j_i10`: LamArity.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice10 { pub index: u32 }
impl TacticSlice10 { pub const fn new() -> Self { Self { index: 10 } } }
impl Default for TacticSlice10 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_leading_lams(mut t: &crate::w5j_i02::ProofTerm) -> usize {
    let mut n = 0; while let crate::w5j_i02::ProofTerm::Lam(b) = t { n += 1; t = b; } n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i10() {
        assert_eq!(TacticSlice10::new().index, 10);
        assert_eq!(count_leading_lams(&crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(0)))), 1);
    }
}
