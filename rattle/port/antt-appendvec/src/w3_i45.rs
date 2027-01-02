//! W3-I45: Correctness obligation: Every published index i < len resolves to the exact value written at push(i).

use crate::w3_i01::AppendVec;

pub const OBLIGATION_ID: &str = "W3-I45";
pub const OBLIGATION_DESC: &str = "Correctness obligation: Every published index i < len resolves to the exact value written at push(i)";

pub fn verify_proof_correctness() -> bool {
    let Ok(av) = AppendVec::<u64>::new(4, 4) else { return false; };
    let (mut w, r) = av.split();
    for i in 0..12u64 {
        if w.push(i * 13 + 7) != Ok(i as usize) { return false; }
    }
    if r.len() != 12 { return false; }
    (0..12usize).all(|i| r.try_get(i) == Some((i as u64) * 13 + 7)) && r.try_get(12).is_none()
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
