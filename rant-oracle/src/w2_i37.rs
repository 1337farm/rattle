use crate::w2_i06::OracleError;
use crate::w2_i21::run_unit_server;
use crate::w2_i22::run_unit_client;
use crate::w2_i23::run_unit_auth;
use crate::w2_i24::run_unit_protocol;
use crate::w2_i25::run_unit_errors;

pub fn verify_unit_suite() -> Result<usize, OracleError> {
    let mut total = 0usize;
    total += run_unit_server()?;
    total += run_unit_client()?;
    total += run_unit_auth()?;
    total += run_unit_protocol()?;
    total += run_unit_errors()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_oracle_unit_coverage() {
        assert_eq!(verify_unit_suite().unwrap(), 23);
    }
}
