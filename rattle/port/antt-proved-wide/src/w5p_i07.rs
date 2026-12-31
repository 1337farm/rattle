use crate::w5p_i01::{WideError, arith};
use crate::w5p_i06::arith_baseline;

/// Multi-limb division & shift boundary tests (`bit_shift == 0`, `63`, `64`, `127`) + A/B parity.
pub fn run_shift_div_boundaries() -> Result<usize, WideError> {
    let shifts = [0u64, 1, 63, 64, 65, 127, 128];
    let val = [0xFEDC_BA98_7654_3210u64, 0x0123_4567_89AB_CDEFu64];
    for s in shifts {
        let fast_l = arith(13, &val, &[s])?;
        let base_l = arith_baseline(13, &val, &[s])?;
        if fast_l != base_l {
            return Err(WideError::Overflow);
        }
        let fast_r = arith(14, &fast_l, &[s])?;
        let base_r = arith_baseline(14, &fast_l, &[s])?;
        if fast_r != base_r || fast_r != val.to_vec() {
            return Err(WideError::Overflow);
        }
    }
    Ok(shifts.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_shift_div_boundaries_and_ab_parity() {
        assert_eq!(run_shift_div_boundaries().unwrap(), 7);
    }
}
