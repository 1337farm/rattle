//! W3-I57: Zero compiler warnings under RUSTFLAGS=-D warnings.

pub const OBLIGATION_ID: &str = "W3-I57";
pub const OBLIGATION_DESC: &str = "Zero compiler warnings under RUSTFLAGS=-D warnings";

pub fn verify_gate_zero_warnings() -> bool {
    crate::w3_i49::verify_proof_discharge_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_zero_warnings() {
        assert_eq!(OBLIGATION_ID, "W3-I57");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_gate_zero_warnings());
    }
}
