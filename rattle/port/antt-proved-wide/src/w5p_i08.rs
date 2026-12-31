use crate::w5p_i01::{WideError, arith};
use crate::w5p_i06::arith_baseline;

/// Differential fuzz harness verifying Candidate A == Candidate B across pow2 mul/div/rem & shifts.
pub fn run_differential_fuzz() -> Result<usize, WideError> {
    let mut x = 0x55AA_1234_5678_9ABCu64;
    for i in 0usize..200 {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = [x, x.rotate_left(19)];
        let k = (i % 100) as u64;
        let pow2 = arith(13, &[1], &[k])?;
        for op in [2u8, 4u8, 5u8] {
            if arith(op, &a, &pow2)? != arith_baseline(op, &a, &pow2)? {
                return Err(WideError::Overflow);
            }
        }
    }
    Ok(600)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzz_differential_pow2_parity() {
        assert_eq!(run_differential_fuzz().unwrap(), 600);
    }
}
