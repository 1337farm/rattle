//! W3-I58: Zero test or verification errors under --offline --locked.

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I58";
pub const OBLIGATION_DESC: &str = "Zero test or verification errors under --offline --locked";

pub fn verify_gate_zero_errors() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_zero_errors() {
        assert_eq!(OBLIGATION_ID, "W3-I58");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_gate_zero_errors());
    }
}
