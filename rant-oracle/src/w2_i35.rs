use std::os::unix::net::UnixStream;

use crate::w2_i03::{StaticPeerCred, validate_peer_uid};
use crate::w2_i06::OracleError;

/// AnTT authentication obligation:
/// Peer UID mismatch MUST fail closed with `OracleError::AuthUid` (exit 3).
pub fn check_auth_obligation() -> Result<(), OracleError> {
    let (s1, _s2) = UnixStream::pair().map_err(|_| OracleError::OracleInternal)?;
    validate_peer_uid(&StaticPeerCred { uid: 42 }, &s1, 42)?;
    if validate_peer_uid(&StaticPeerCred { uid: 43 }, &s1, 42) != Err(OracleError::AuthUid) {
        return Err(OracleError::InvalidConfig);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_obligation_authentication() {
        assert!(check_auth_obligation().is_ok());
    }
}
