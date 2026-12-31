use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Instant;

use crate::w2_i01::OracleServer;
use crate::w2_i02::OracleClient;
use crate::w2_i03::StaticPeerCred;
use crate::w2_i04::Verdict;
use crate::w2_i06::OracleError;
use crate::w2_i09::generate_nonce_hex;
use crate::w2_i16::MockClock;
use crate::w2_i17::build_ping_request;
use crate::w2_i21::{test_config, test_oracle_sha};

pub fn run_unit_client() -> Result<usize, OracleError> {
    let (mut srv_stream, cli_stream) = UnixStream::pair().map_err(|_| OracleError::OracleInternal)?;
    let mut server = OracleServer::new(test_config(None), |_| true)?;
    let clock = MockClock::new(Instant::now());
    let auth = StaticPeerCred { uid: 1000 };

    let jh = thread::spawn(move || server.handle_stream(&mut srv_stream, &clock, &auth));

    let mut client = OracleClient::from_stream(cli_stream, test_oracle_sha(), 5000);
    let req = build_ping_request(
        "550e8400-e29b-41d4-a716-446655440001".to_string(),
        generate_nonce_hex()?,
        500,
    )?;
    let resp = client.send_request(&req)?;
    let _ = jh.join().map_err(|_| OracleError::OracleInternal)??;
    if resp.verdict != Verdict::Admitted || resp.error_code.is_some() || resp.reason.is_some() {
        return Err(OracleError::ReceiptInvalid);
    }
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_unix_socket_client_ping() {
        assert_eq!(run_unit_client().unwrap(), 2);
    }
}
