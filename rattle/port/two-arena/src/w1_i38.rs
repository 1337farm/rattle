use crate::w1_i13::ArenaError;
use crate::w1_i26::run_property_invariants;
use crate::w1_i27::run_property_epoch_safety;
use crate::w1_i28::run_property_thread_safety;

pub fn verify_property_suite() -> Result<usize, ArenaError> {
    let mut total = 0usize;
    total += run_property_invariants()?;
    total += run_property_epoch_safety()?;
    total += run_property_thread_safety()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_property_coverage_complete() {
        assert_eq!(verify_property_suite().unwrap(), 728);
    }
}
