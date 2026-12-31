use std::os::unix::net::UnixStream;

use crate::w2_i03::{StaticPeerCred, validate_peer_uid};
use crate::w2_i06::{ExitCode, OracleError};

pub fn run_unit_auth() -> Result<usize, OracleError> {
    let (s1, _s2) = UnixStream::pair().map_err(|_| OracleError::OracleInternal)?;
    let ok_auth = StaticPeerCred { uid: 501 };
    validate_peer_uid(&ok_auth, &s1, 501)?;

    let bad_auth = StaticPeerCred { uid: 502 };
    match validate_peer_uid(&bad_auth, &s1, 501) {
        Err(err @ OracleError::AuthUid) if err.exit_code() == ExitCode::ExitAuthFailed => {}
        _ => return Err(OracleError::InvalidConfig),
    }
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_peer_uid_authentication() {
        assert_eq!(run_unit_auth().unwrap(), 2);
    }
}
