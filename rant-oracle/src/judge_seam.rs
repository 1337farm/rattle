//! Wires `rattle-judge-kernel`'s deterministic `RJT1` binary verifier into
//! `rant-oracle`'s `VerifierFn = fn(&[u8]) -> bool` seam.

use crate::w2_i01::OracleServer;
use crate::w2_i06::OracleError;
use crate::w2_i17::OracleConfig;

/// Default `VerifierFn` backed directly by `rattle-judge-kernel::verify_wire_bytes`.
pub fn default_judge_verifier(bytes: &[u8]) -> bool {
    rattle_judge_kernel::verify_wire_bytes(bytes)
}

/// Constructs an `OracleServer` wired to `default_judge_verifier`.
pub fn open_default_oracle_server(config: OracleConfig) -> Result<OracleServer, OracleError> {
    OracleServer::new(config, default_judge_verifier)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w2_i04::Verdict;
    use crate::w2_i16::MockClock;
    use crate::w2_i17::build_verify_request;
    use rattle_judge_kernel::WIRE_MAGIC;
    use std::time::{Duration, Instant};

    fn test_config() -> OracleConfig {
        OracleConfig {
            oracle_binary_sha256: "a".repeat(64),
            expected_peer_uid: None,
            replay_capacity: 16,
            replay_ttl: Duration::from_secs(60),
            harness_cap_ms: 5_000,
            audit_capacity: 16,
            hash_seed: 7,
        }
    }

    fn nonce_hex(b: u8) -> String {
        format!("{:02x}", b).repeat(32)
    }

    fn encode_nat_eq(a: u64, b: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(WIRE_MAGIC);
        out.push(0);
        out.extend_from_slice(&1_000u64.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.push(2);
        out.extend_from_slice(&a.to_le_bytes());
        out.push(2);
        out.extend_from_slice(&b.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out
    }

    fn encode_beta_redex(val: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(WIRE_MAGIC);
        out.push(0);
        out.extend_from_slice(&10_000u64.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        out.push(1);
        out.extend_from_slice(&0u32.to_le_bytes()); // 0: Var(0)
        out.push(6);
        out.extend_from_slice(&0u32.to_le_bytes()); // 1: Lam(0)
        out.push(2);
        out.extend_from_slice(&val.to_le_bytes()); // 2: NatLit(val)
        out.push(7);
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes()); // 3: App(1, 2)
        out.extend_from_slice(&3u32.to_le_bytes()); // lhs
        out.extend_from_slice(&2u32.to_le_bytes()); // rhs
        out
    }

    fn encode_unbound_var() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(WIRE_MAGIC);
        out.push(0);
        out.extend_from_slice(&1_000u64.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.push(1);
        out.extend_from_slice(&0u32.to_le_bytes()); // Var(0)
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    #[test]
    fn oracle_server_admits_valid_and_rejects_invalid_rjt1() {
        let mut server = match open_default_oracle_server(test_config()) {
            Ok(s) => s,
            Err(e) => panic!("server init failed: {:?}", e),
        };
        let clock = MockClock::new(Instant::now());

        let cases: &[(u8, Vec<u8>, Verdict)] = &[
            (1, encode_nat_eq(42, 42), Verdict::Admitted),
            (2, encode_beta_redex(99), Verdict::Admitted),
            (3, encode_nat_eq(1, 2), Verdict::Rejected),
            (4, encode_unbound_var(), Verdict::Rejected),
            (5, b"BAD!".to_vec(), Verdict::Rejected),
        ];

        for (i, payload, expected) in cases {
            let req_id = format!("00000000-0000-4000-8000-{:012x}", i);
            let req = match build_verify_request(req_id, nonce_hex(*i), 1_000, payload) {
                Ok(r) => r,
                Err(e) => panic!("build_verify_request failed for case {}: {:?}", i, e),
            };
            let resp = server.process_request(&req, &clock);
            assert_eq!(resp.verdict, *expected, "case {} mismatch", i);
        }
        assert_eq!(server.replay_len(), cases.len());
    }
}
