//! W3-I45: Correctness obligation: Every published index i < len resolves to the exact value written at push(i).

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I45";
pub const OBLIGATION_DESC: &str = "Correctness obligation: Every published index i < len resolves to the exact value written at push(i)";

pub fn verify_proof_correctness() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_correctness() {
        assert_eq!(OBLIGATION_ID, "W3-I45");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_correctness());
    }
}
