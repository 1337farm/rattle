use crate::w1_i13::ArenaError;
use crate::w1_i31::run_variant_edge_cases;
use crate::w1_i32::run_variant_boundaries;

pub fn verify_variant_suite() -> Result<usize, ArenaError> {
    let mut total = 0usize;
    total += run_variant_edge_cases()?;
    total += run_variant_boundaries()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_variant_coverage_complete() {
        assert_eq!(verify_variant_suite().unwrap(), 8);
    }
}
