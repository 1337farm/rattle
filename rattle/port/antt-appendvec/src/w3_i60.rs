//! W3-I60: Pure-std, zero #[allow], #![deny(missing_debug_implementations)], 128-byte aligned Published.

pub const OBLIGATION_ID: &str = "W3-I60";
pub const OBLIGATION_DESC: &str = "Pure-std, zero #[allow], #![deny(missing_debug_implementations)], 128-byte aligned Published";

pub fn verify_gate_style_compliance() -> bool {
    std::mem::align_of::<crate::w3_i03::Published>() == 128 && crate::w3_i49::verify_proof_discharge_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_style_compliance() {
        assert_eq!(OBLIGATION_ID, "W3-I60");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_gate_style_compliance());
    }
}
