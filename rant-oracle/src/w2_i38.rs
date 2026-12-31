use crate::w2_i06::OracleError;
use crate::w2_i26::run_chaos_network_failure;
use crate::w2_i27::run_chaos_timeout;
use crate::w2_i28::run_chaos_malformed;
use crate::w2_i29::run_chaos_replay;
use crate::w2_i30::run_chaos_dos;

pub fn verify_chaos_suite() -> Result<usize, OracleError> {
    let mut total = 0usize;
    total += run_chaos_network_failure()?;
    total += run_chaos_timeout()?;
    total += run_chaos_malformed()?;
    total += run_chaos_replay()?;
    total += run_chaos_dos()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_oracle_chaos_coverage() {
        assert_eq!(verify_chaos_suite().unwrap(), 26);
    }
}
