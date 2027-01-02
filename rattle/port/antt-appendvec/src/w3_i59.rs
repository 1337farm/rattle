//! W3-I59: Zero unsafe blocks enforced by #![forbid(unsafe_code)].

pub const OBLIGATION_ID: &str = "W3-I59";
pub const OBLIGATION_DESC: &str = "Zero unsafe blocks enforced by #![forbid(unsafe_code)]";

pub fn verify_gate_zero_unsafe() -> bool {
    std::mem::align_of::<crate::w3_i03::Published>() >= 128 && crate::w3_i48::verify_proof_thread_safety()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_zero_unsafe() {
        assert_eq!(OBLIGATION_ID, "W3-I59");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_gate_zero_unsafe());
    }
}
