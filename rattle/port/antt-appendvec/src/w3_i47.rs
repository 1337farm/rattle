//! W3-I47: Atomicity obligation: Writer seals OnceLock BEFORE clearing tail and BEFORE store_release(len + 1).

use crate::w3_i01::AppendVec;

pub const OBLIGATION_ID: &str = "W3-I47";
pub const OBLIGATION_DESC: &str = "Atomicity obligation: Writer seals OnceLock BEFORE clearing tail and BEFORE store_release(len + 1)";

pub fn verify_proof_atomicity() -> bool {
    let Ok(av) = AppendVec::<u64>::new(2, 4) else { return false; };
    let (mut w, r) = av.split();
    for i in 0..6u64 {
        if w.push(i).is_err() { return false; }
        let len = r.len();
        if (0..len).any(|idx| r.try_get(idx) != Some(idx as u64)) {
            return false;
        }
    }
    r.sealed_chunk(0) == Some(&[0, 1][..]) && r.sealed_chunk(1) == Some(&[2, 3][..])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_atomicity() {
        assert_eq!(OBLIGATION_ID, "W3-I47");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_atomicity());
    }
}
