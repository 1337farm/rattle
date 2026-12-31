use std::time::Instant;

use crate::w2_i01::OracleServer;
use crate::w2_i04::Verdict;
use crate::w2_i06::OracleError;
use crate::w2_i11::verify_response_envelope;
use crate::w2_i16::MockClock;
use crate::w2_i17::build_verify_request;
use crate::w2_i21::{test_config, test_oracle_sha};

/// AnTT oracle soundness obligation:
/// A rejected obligation NEVER produces Verdict::Admitted, and an admitted obligation
/// ALWAYS carries a receipt matching the pinned oracle_binary_sha256.
pub fn check_oracle_soundness() -> Result<(), OracleError> {
    let mut srv = OracleServer::new(test_config(None), |b| b == b"good")?;
    let clock = MockClock::new(Instant::now());
    let req_bad = build_verify_request(
        "550e8400-e29b-41d4-a716-446655440020".to_string(),
        "1".repeat(64),
        1000,
        b"bad",
    )?;
    let resp_bad = srv.process_request(&req_bad, &clock);
    if resp_bad.verdict != Verdict::Rejected {
        return Err(OracleError::InvalidConfig);
    }
    verify_response_envelope(&req_bad, &resp_bad, &test_oracle_sha())?;

    let req_good = build_verify_request(
        "550e8400-e29b-41d4-a716-446655440021".to_string(),
        "2".repeat(64),
        1000,
        b"good",
    )?;
    let resp_good = srv.process_request(&req_good, &clock);
    if resp_good.verdict != Verdict::Admitted {
        return Err(OracleError::InvalidConfig);
    }
    verify_response_envelope(&req_good, &resp_good, &test_oracle_sha())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_obligation_oracle_soundness() {
        assert!(check_oracle_soundness().is_ok());
    }
}
