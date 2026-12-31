use crate::w1_i13::ArenaError;
use crate::w1_i21::run_unit_persistent;
use crate::w1_i22::run_unit_scratch;
use crate::w1_i23::run_unit_epoch;
use crate::w1_i24::run_unit_trap;
use crate::w1_i25::run_unit_promotion;

pub fn verify_unit_suite() -> Result<usize, ArenaError> {
    let mut total = 0usize;
    total += run_unit_persistent()?;
    total += run_unit_scratch()?;
    total += run_unit_epoch()?;
    total += run_unit_trap()?;
    total += run_unit_promotion()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_unit_coverage_complete() {
        assert_eq!(verify_unit_suite().unwrap(), 20);
    }
}
