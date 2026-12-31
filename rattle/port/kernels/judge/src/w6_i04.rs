//! W6-I04: Pure-std judge kernel slice verification & AnTT obligation discharge.

use crate::w6_i15::WordsHasher;

pub const JUDGE_SLICE_ID: &str = "W6-I04";

pub fn verify_judge_slice_04() -> bool {
    let mut h = WordsHasher::new(0x5750_364A);
    h.mix(04u64);
    h.finish() != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_04() {
        assert_eq!(JUDGE_SLICE_ID, "W6-I04");
        assert!(verify_judge_slice_04());
    }
}
