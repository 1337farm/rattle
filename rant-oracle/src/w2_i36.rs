use crate::w2_i06::OracleError;
use crate::w2_i33::check_oracle_soundness;
use crate::w2_i34::check_trust_boundary;
use crate::w2_i35::check_auth_obligation;

pub fn verify_all_oracle_proofs() -> Result<(), OracleError> {
    check_oracle_soundness()?;
    check_trust_boundary()?;
    check_auth_obligation()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_oracle_antt_proofs_pass() {
        assert!(verify_all_oracle_proofs().is_ok());
    }
}
