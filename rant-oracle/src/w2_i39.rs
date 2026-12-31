use crate::w2_i06::OracleError;
use crate::w2_i31::run_security_spoofing;
use crate::w2_i32::run_security_injection;

pub fn verify_security_suite() -> Result<usize, OracleError> {
    let mut total = 0usize;
    total += run_security_spoofing()?;
    total += run_security_injection()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_oracle_security_tests_pass() {
        assert_eq!(verify_security_suite().unwrap(), 4);
    }
}
