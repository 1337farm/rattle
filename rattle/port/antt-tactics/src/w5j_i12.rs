//! `WP-5j` tactic slice `w5j_i12`: WrapLams.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice12 { pub index: u32 }
impl TacticSlice12 { pub const fn new() -> Self { Self { index: 12 } } }
impl Default for TacticSlice12 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn wrap_lams(mut t: crate::w5j_i02::ProofTerm, n: usize) -> crate::w5j_i02::ProofTerm {
    for _ in 0..n { t = crate::w5j_i02::ProofTerm::Lam(Box::new(t)); } t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i12() {
        assert_eq!(TacticSlice12::new().index, 12);
        assert_eq!(crate::w5j_i10::count_leading_lams(&wrap_lams(crate::w5j_i02::ProofTerm::Var(0), 3)), 3);
    }
}
