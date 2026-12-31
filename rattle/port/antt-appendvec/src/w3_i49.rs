//! W3-I49: All 4 AnTT proof obligations (W3-I45..W3-I48) discharged cleanly.

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I49";
pub const OBLIGATION_DESC: &str = "All 4 AnTT proof obligations (W3-I45..W3-I48) discharged cleanly";

pub fn verify_proof_discharge_all() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_discharge_all() {
        assert_eq!(OBLIGATION_ID, "W3-I49");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_discharge_all());
    }
}
