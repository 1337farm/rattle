use crate::w1_i13::ArenaError;
use crate::w1_i29::run_chaos_fault_injection;
use crate::w1_i30::run_chaos_races;

pub fn verify_chaos_suite() -> Result<usize, ArenaError> {
    let mut total = 0usize;
    total += run_chaos_fault_injection()?;
    total += run_chaos_races()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_chaos_coverage_complete() {
        assert_eq!(verify_chaos_suite().unwrap(), 206);
    }
}
