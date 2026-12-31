use crate::w5p_i01::{WideError, arith};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WideProofWitness {
    pub canonical_no_trailing_zero: bool,
    pub zero_panics_verified: bool,
}

pub fn discharge_wide_witness() -> Result<WideProofWitness, WideError> {
    let r = arith(1, &[0, 0], &[0, 0])?;
    let canonical = !matches!(r.last(), Some(&0));
    let oob_shift = arith(13, &[1], &[u64::MAX]).is_err();
    Ok(WideProofWitness {
        canonical_no_trailing_zero: canonical,
        zero_panics_verified: oob_shift,
    })
}
