use std::os::unix::net::UnixStream;
use std::thread;
use std::time::{Duration, Instant};

use crate::w2_i01::OracleServer;
use crate::w2_i02::OracleClient;
use crate::w2_i03::StaticPeerCred;
use crate::w2_i04::Verdict;
use crate::w2_i06::OracleError;
use crate::w2_i09::generate_nonce_hex;
use crate::w2_i14::sha256_hex;
use crate::w2_i16::MockClock;
use crate::w2_i17::{OracleConfig, build_verify_request};

pub fn test_oracle_sha() -> String {
    sha256_hex(b"pinned_upstream_rust_judge_binary_v1")
}

pub fn test_config(uid: Option<u32>) -> OracleConfig {
    OracleConfig {
        oracle_binary_sha256: test_oracle_sha(),
        expected_peer_uid: uid,
        replay_capacity: 64,
        replay_ttl: Duration::from_secs(60),
        harness_cap_ms: 5000,
        audit_capacity: 32,
        hash_seed: 0xDEAD_BEEF_CAFE_BABE,
    }
}

pub fn run_unit_server() -> Result<usize, OracleError> {
    let (mut srv_stream, cli_stream) = UnixStream::pair().map_err(|_| OracleError::OracleInternal)?;
    let cfg = test_config(Some(1000));
    let mut server = OracleServer::new(cfg, |bytes| bytes == b"valid_proof")?;
    let clock = MockClock::new(Instant::now());
    let auth = StaticPeerCred { uid: 1000 };

    let handle = thread::spawn(move || server.handle_stream(&mut srv_stream, &clock, &auth));

    let mut client = OracleClient::from_stream(cli_stream, test_oracle_sha(), 5000);
    let nonce = generate_nonce_hex()?;
    let req = build_verify_request(
        "550e8400-e29b-41d4-a716-446655440000".to_string(),
        nonce,
        1000,
        b"valid_proof",
    )?;
    let resp = client.send_request(&req)?;
    let srv_resp = handle.join().map_err(|_| OracleError::OracleInternal)??;
    if resp.verdict != Verdict::Admitted || srv_resp.proof_receipt_sha256 != resp.proof_receipt_sha256 {
        return Err(OracleError::ReceiptInvalid);
    }
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_unix_socket_server() {
        assert_eq!(run_unit_server().unwrap(), 2);
    }
}
