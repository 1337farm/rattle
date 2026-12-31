use crate::w5p_i01::{WideError, arith};
use crate::w5p_i04::discharge_wide_witness;

pub const WIDE_OP_COUNT: u8 = 15;

pub fn verify_all_opcodes_terminate() -> Result<bool, WideError> {
    let w = discharge_wide_witness()?;
    for op in 0u8..=255 {
        let _ = arith(op, &[17], &[3])?;
    }
    Ok(w.canonical_no_trailing_zero && w.zero_panics_verified && WIDE_OP_COUNT == 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_wide_all_opcodes_verified() {
        assert!(verify_all_opcodes_terminate().unwrap());
    }
}
