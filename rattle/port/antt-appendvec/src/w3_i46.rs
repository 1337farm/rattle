//! W3-I46: Append-only obligation: Sealed chunks in OnceLock are write-once and immutable for lifetime of AppendVec.

use crate::w3_i01::AppendVec;

pub const OBLIGATION_ID: &str = "W3-I46";
pub const OBLIGATION_DESC: &str = "Append-only obligation: Sealed chunks in OnceLock are write-once and immutable for lifetime of AppendVec";

pub fn verify_proof_append_only() -> bool {
    let Ok(av) = AppendVec::<u32>::new(4, 4) else { return false; };
    let (mut w, r) = av.split();
    for i in 0..4u32 { if w.push(i + 100).is_err() { return false; } }
    let snap0 = match r.sealed_chunk(0) {
        Some(s) => s.to_vec(),
        None => return false,
    };
    for i in 4..10u32 { if w.push(i + 100).is_err() { return false; } }
    r.sealed_chunk(0) == Some(snap0.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_append_only() {
        assert_eq!(OBLIGATION_ID, "W3-I46");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_append_only());
    }
}
