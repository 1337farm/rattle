use crate::w2_i06::OracleError;
use crate::w2_i20::oracle_contract_spec;
use crate::w2_i36::verify_all_oracle_proofs;
use crate::w2_i37::verify_unit_suite;
use crate::w2_i38::verify_chaos_suite;
use crate::w2_i39::verify_security_suite;

/// Threat-model completeness gate verifying all contract invariants, proofs, unit, chaos, and security suites.
pub fn verify_threat_model_complete() -> Result<usize, OracleError> {
    let spec = oracle_contract_spec();
    if spec.protocol_version != 1
        || spec.min_frame_len != 1
        || spec.max_frame_len != 16_777_216
        || spec.min_timeout_ms != 100
        || spec.max_timeout_ms != 300_000
        || spec.max_transient_retries != 2
        || spec.exit_code_count != 7
    {
        return Err(OracleError::InvalidConfig);
    }
    verify_all_oracle_proofs()?;
    let u = verify_unit_suite()?;
    let c = verify_chaos_suite()?;
    let s = verify_security_suite()?;
    Ok(u + c + s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_threat_model_complete() {
        assert_eq!(verify_threat_model_complete().unwrap(), 53);
    }
}
