use crate::w2_i06::{ExitCode, OracleError};
use crate::w2_i08::retry_transient_io;

/// Verifies exact 7-code fail-closed exit mapping and `<= 2` transient retry policy.
pub fn run_unit_errors() -> Result<usize, OracleError> {
    let checks = [
        (OracleError::Rejected, ExitCode::ExitRejected, 1),
        (OracleError::FrameInvalid, ExitCode::ExitFraming, 2),
        (OracleError::VersionUnsupported, ExitCode::ExitFraming, 2),
        (OracleError::AuthUid, ExitCode::ExitAuthFailed, 3),
        (OracleError::BinaryHashMismatch, ExitCode::ExitAuthFailed, 3),
        (OracleError::ReplayNonce, ExitCode::ExitReplayOrHash, 4),
        (OracleError::ReceiptInvalid, ExitCode::ExitReplayOrHash, 4),
        (OracleError::Timeout, ExitCode::ExitTimeout, 5),
        (OracleError::OracleInternal, ExitCode::ExitOracleError, 6),
    ];
    for (err, expected, num) in checks {
        if err.exit_code() != expected || expected.code() != num {
            return Err(OracleError::InvalidConfig);
        }
    }
    if ExitCode::OkAdmitted.code() != 0 {
        return Err(OracleError::InvalidConfig);
    }

    // Transient retry succeeds on 3rd attempt (2 retries)
    let mut tries = 0usize;
    let ok = retry_transient_io(|| {
        tries += 1;
        if tries < 3 {
            Err(OracleError::TransientIo)
        } else {
            Ok(42usize)
        }
    })?;
    if ok != 42 || tries != 3 {
        return Err(OracleError::InvalidConfig);
    }

    // Non-transient error gets 0 retries
    let mut non_transient_tries = 0usize;
    let res: Result<(), OracleError> = retry_transient_io(|| {
        non_transient_tries += 1;
        Err(OracleError::Rejected)
    });
    if res != Err(OracleError::Rejected) || non_transient_tries != 1 {
        return Err(OracleError::InvalidConfig);
    }
    Ok(11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_error_and_exit_code_table() {
        assert_eq!(run_unit_errors().unwrap(), 11);
    }
}
