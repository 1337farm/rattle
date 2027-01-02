//! `WP-5j` tactic slice `w5j_i17`: ProofHash.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice17 { pub index: u32 }
impl TacticSlice17 { pub const fn new() -> Self { Self { index: 17 } } }
impl Default for TacticSlice17 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn hash_proof(t: &crate::w5j_i02::ProofTerm) -> u64 {
    match t { crate::w5j_i02::ProofTerm::Var(i) => 0x101u64.wrapping_mul(u64::from(*i) + 1), crate::w5j_i02::ProofTerm::Lam(b) => hash_proof(b).rotate_left(7) ^ 0x9e37_79b9, crate::w5j_i02::ProofTerm::App(a, b) => hash_proof(a).wrapping_mul(31) ^ hash_proof(b) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i17() {
        assert_eq!(TacticSlice17::new().index, 17);
        assert_ne!(hash_proof(&crate::w5j_i02::ProofTerm::Var(0)), hash_proof(&crate::w5j_i02::ProofTerm::Var(1)));
    }
}
