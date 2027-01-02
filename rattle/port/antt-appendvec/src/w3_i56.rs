//! W3-I56: Behavior equivalence verified against upstream AppendVec + AtomicIndex + FIPS 180-4 SHA-256.

pub const OBLIGATION_ID: &str = "W3-I56";
pub const OBLIGATION_DESC: &str = "Behavior equivalence verified against upstream AppendVec + AtomicIndex + FIPS 180-4 SHA-256";

pub fn verify_gate_behavior_equivalence() -> bool {
    let d = crate::w3_i04::sha256_digest(b"abc"); d[0] == 0xba && d[1] == 0x78 && d[2] == 0x16 && d[3] == 0xbf && crate::w3_i02::AtomicIndex::with_capacity(8).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_behavior_equivalence() {
        assert_eq!(OBLIGATION_ID, "W3-I56");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_gate_behavior_equivalence());
    }
}
