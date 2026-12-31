use crate::w2_i06::{ExitCode, OracleError};
use crate::w2_i07::clamp_timeout_ms;

/// Chaos timeout bounds: rejects `< 100` and `> 300_000` with exit code 5; clamps to harness cap.
pub fn run_chaos_timeout() -> Result<usize, OracleError> {
    match clamp_timeout_ms(99, 5000) {
        Err(e @ OracleError::Timeout) if e.exit_code() == ExitCode::ExitTimeout => {}
        _ => return Err(OracleError::InvalidConfig),
    }
    match clamp_timeout_ms(300_001, 5000) {
        Err(e @ OracleError::Timeout) if e.exit_code() == ExitCode::ExitTimeout => {}
        _ => return Err(OracleError::InvalidConfig),
    }
    if clamp_timeout_ms(30_000, 5000)? != 5000 {
        return Err(OracleError::InvalidConfig);
    }
    Ok(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_timeout_bounds() {
        assert_eq!(run_chaos_timeout().unwrap(), 3);
    }
}
