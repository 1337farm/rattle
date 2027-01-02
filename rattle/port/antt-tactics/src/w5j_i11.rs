//! `WP-5j` tactic slice `w5j_i11`: AppCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice11 { pub index: u32 }
impl TacticSlice11 { pub const fn new() -> Self { Self { index: 11 } } }
impl Default for TacticSlice11 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn count_apps(t: &crate::w5j_i02::ProofTerm) -> usize {
    match t { crate::w5j_i02::ProofTerm::Var(_) => 0, crate::w5j_i02::ProofTerm::Lam(b) => count_apps(b), crate::w5j_i02::ProofTerm::App(a, b) => 1 + count_apps(a) + count_apps(b) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i11() {
        assert_eq!(TacticSlice11::new().index, 11);
        assert_eq!(count_apps(&crate::w5j_i02::ProofTerm::Var(0)), 0);
    }
}
