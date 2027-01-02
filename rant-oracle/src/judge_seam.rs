//! Wires `rattle-judge-kernel`'s deterministic `RJT2` binary verifier into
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
    use rattle_judge_kernel::{encode_rjt2, TermNode, Tm};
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

    fn rjt2_nat_eq(a: u64, b: u64) -> Vec<u8> {
        encode_rjt2(
            1_000,
            &[TermNode::NatTy, TermNode::NatLit(a), TermNode::NatLit(b)],
            0,
            1,
            2,
        )
        .expect("encode nat_eq")
    }

    fn rjt2_beta_redex(val: u64) -> Vec<u8> {
        let nodes = [
            TermNode::NatTy,             // 0: Nat
            TermNode::Pi(Tm(0), Tm(0)),  // 1: Nat -> Nat
            TermNode::Var(0),            // 2: x
            TermNode::Lam(Tm(2)),        // 3: λx. x
            TermNode::Ann(Tm(3), Tm(1)), // 4: (λx. x) : Nat -> Nat
            TermNode::NatLit(val),       // 5: val
            TermNode::App(Tm(4), Tm(5)), // 6: ((λx. x) : Nat -> Nat) val
        ];
        encode_rjt2(10_000, &nodes, 0, 6, 5).expect("encode beta_redex")
    }

    fn rjt2_unbound_var() -> Vec<u8> {
        encode_rjt2(1_000, &[TermNode::NatTy, TermNode::Var(0)], 0, 1, 1).expect("encode unbound")
    }

    fn rjt2_ill_typed_app() -> Vec<u8> {
        encode_rjt2(
            10_000,
            &[
                TermNode::NatTy,
                TermNode::NatLit(1),
                TermNode::NatLit(2),
                TermNode::App(Tm(1), Tm(2)),
            ],
            0,
            3,
            3,
        )
        .expect("encode ill_typed_app")
    }

    fn rjt2_dag_blowup_41() -> Vec<u8> {
        let mut nodes = Vec::with_capacity(42);
        nodes.push(TermNode::NatTy);
        nodes.push(TermNode::NatLit(0));
        for i in 1..=40u32 {
            nodes.push(TermNode::App(Tm(i), Tm(i)));
        }
        encode_rjt2(1, &nodes, 0, 41, 41).expect("encode dag")
    }

    #[test]
    fn oracle_server_admits_valid_and_rejects_invalid_rjt2() {
        let mut server = match open_default_oracle_server(test_config()) {
            Ok(s) => s,
            Err(e) => panic!("server init failed: {:?}", e),
        };
        let clock = MockClock::new(Instant::now());

        let cases: &[(u8, Vec<u8>, Verdict)] = &[
            (1, rjt2_nat_eq(42, 42), Verdict::Admitted),
            (2, rjt2_beta_redex(99), Verdict::Admitted),
            (3, rjt2_nat_eq(1, 2), Verdict::Rejected),
            (4, rjt2_unbound_var(), Verdict::Rejected),
            (5, rjt2_ill_typed_app(), Verdict::Rejected),
            (6, rjt2_dag_blowup_41(), Verdict::Rejected),
            (7, b"BAD!".to_vec(), Verdict::Rejected),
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
