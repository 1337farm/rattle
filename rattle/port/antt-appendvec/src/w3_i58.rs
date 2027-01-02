//! W3-I58: Zero test or verification errors under --offline --locked.

pub const OBLIGATION_ID: &str = "W3-I58";
pub const OBLIGATION_DESC: &str = "Zero test or verification errors under --offline --locked";

pub fn verify_gate_zero_errors() -> bool {
    crate::w3_i49::verify_proof_discharge_all() && crate::w3_i56::verify_gate_behavior_equivalence()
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
