use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::w2_i03::{PeerCredProvider, bind_secure_socket, validate_peer_uid};
use crate::w2_i04::{
    OracleRequest, OracleResponse, RequestType, Verdict, encode_response_json, write_frame,
};
use crate::w2_i05::{decode_request_json, read_frame};
use crate::w2_i06::{ErrorCode, OracleError};
use crate::w2_i07::apply_stream_timeout;
use crate::w2_i09::parse_nonce_hex;
use crate::w2_i10::FastReplayTable;
use crate::w2_i11::{compute_proof_receipt_sha256, decode_base64_strict};
use crate::w2_i12::DosLimits;
use crate::w2_i13::{AuditEntry, AuditTrail};
use crate::w2_i14::sha256_hex;
use crate::w2_i15::build_fail_closed_response;
use crate::w2_i16::Clock;
use crate::w2_i17::OracleConfig;
use crate::w2_i19::SocketGuard;

/// Function evaluating a decoded canonical obligation payload -> admitted (true) or rejected (false).
pub type VerifierFn = fn(&[u8]) -> bool;

#[derive(Debug)]
pub struct OracleServer {
    config: OracleConfig,
    replay: FastReplayTable,
    audit: AuditTrail,
    verifier: VerifierFn,
}

impl OracleServer {
    pub fn new(config: OracleConfig, verifier: VerifierFn) -> Result<Self, OracleError> {
        config.validate()?;
        let audit_cap = config.audit_capacity;
        let replay = FastReplayTable::new(
            config.replay_capacity,
            config.replay_ttl,
            config.hash_seed,
        )?;
        Ok(Self {
            config,
            replay,
            audit: AuditTrail::new(audit_cap),
            verifier,
        })
    }

    pub fn audit(&self) -> &AuditTrail {
        &self.audit
    }

    pub fn replay_len(&self) -> usize {
        self.replay.len()
    }

    /// Binds a `0600` Unix socket inside a `0700` non-symlink directory (`< 104` byte path).
    pub fn bind_socket(dir: &Path, sock_name: &str) -> Result<(UnixListener, SocketGuard), OracleError> {
        let sock_path: PathBuf = dir.join(sock_name);
        let listener = bind_secure_socket(dir, &sock_path)?;
        Ok((listener, SocketGuard::new(sock_path)))
    }

    /// Serves a single request on an already-connected `UnixStream` (e.g. `UnixStream::pair()` fd 3).
    pub fn handle_stream<C: Clock, P: PeerCredProvider>(
        &mut self,
        stream: &mut UnixStream,
        clock: &C,
        peer_auth: &P,
    ) -> Result<OracleResponse, OracleError> {
        let _ = apply_stream_timeout(stream, Duration::from_millis(self.config.harness_cap_ms));

        if let Some(expected_uid) = self.config.expected_peer_uid {
            validate_peer_uid(peer_auth, stream, expected_uid)?;
        }

        let limits = DosLimits::default();
        let frame_bytes = read_frame(stream, limits.max_frame_bytes)?;
        let req = match decode_request_json(&frame_bytes, limits.max_json_depth) {
            Ok(r) => r,
            Err(err) => {
                let fallback = build_fail_closed_response(
                    "00000000-0000-4000-8000-000000000000",
                    &"0".repeat(64),
                    None,
                    err.error_code(),
                    "request_parse_failed",
                    &self.config.oracle_binary_sha256,
                );
                let _ = write_frame(stream, encode_response_json(&fallback).as_bytes());
                return Err(err);
            }
        };

        let resp = self.process_request(&req, clock);
        let encoded = encode_response_json(&resp);
        write_frame(stream, encoded.as_bytes())?;
        Ok(resp)
    }

    pub fn process_request<C: Clock>(&mut self, req: &OracleRequest, clock: &C) -> OracleResponse {
        let payload_ref = req.payload_sha256.as_deref();
        let nonce_bytes = match parse_nonce_hex(&req.nonce) {
            Ok(n) => n,
            Err(_) => {
                return build_fail_closed_response(
                    &req.request_id,
                    &req.nonce,
                    payload_ref,
                    ErrorCode::ErrJsonInvalid,
                    "invalid_nonce",
                    &self.config.oracle_binary_sha256,
                );
            }
        };

        let now = clock.now();
        if let Err(err) = self.replay.check_and_insert(nonce_bytes, now) {
            let resp = build_fail_closed_response(
                &req.request_id,
                &req.nonce,
                payload_ref,
                err.error_code(),
                "nonce_replay_or_full",
                &self.config.oracle_binary_sha256,
            );
            self.audit.record(AuditEntry {
                request_id: req.request_id.clone(),
                verdict: resp.verdict,
                error_code: resp.error_code,
            });
            return resp;
        }

        let (verdict, error_code, reason) = match req.req_type {
            RequestType::Ping => (Verdict::Admitted, None, None),
            RequestType::Verify => {
                let b64 = match &req.obligation {
                    Some(s) => s.as_str(),
                    None => {
                        return build_fail_closed_response(
                            &req.request_id,
                            &req.nonce,
                            payload_ref,
                            ErrorCode::ErrJsonInvalid,
                            "missing_obligation",
                            &self.config.oracle_binary_sha256,
                        );
                    }
                };
                let expected_hash = match &req.payload_sha256 {
                    Some(h) => h.as_str(),
                    None => {
                        return build_fail_closed_response(
                            &req.request_id,
                            &req.nonce,
                            payload_ref,
                            ErrorCode::ErrJsonInvalid,
                            "missing_payload_sha256",
                            &self.config.oracle_binary_sha256,
                        );
                    }
                };
                let decoded = match decode_base64_strict(b64) {
                    Ok(d) => d,
                    Err(_) => {
                        return build_fail_closed_response(
                            &req.request_id,
                            &req.nonce,
                            payload_ref,
                            ErrorCode::ErrJsonInvalid,
                            "invalid_base64",
                            &self.config.oracle_binary_sha256,
                        );
                    }
                };
                let actual_hash = sha256_hex(&decoded);
                if actual_hash != expected_hash {
                    return build_fail_closed_response(
                        &req.request_id,
                        &req.nonce,
                        payload_ref,
                        ErrorCode::ErrHashMismatch,
                        "payload_sha256_mismatch",
                        &self.config.oracle_binary_sha256,
                    );
                }
                if (self.verifier)(&decoded) {
                    (Verdict::Admitted, None, None)
                } else {
                    (
                        Verdict::Rejected,
                        Some(ErrorCode::ErrOracleInternal),
                        Some("obligation_rejected".to_string()),
                    )
                }
            }
        };

        let receipt = compute_proof_receipt_sha256(
            &req.request_id,
            &req.nonce,
            payload_ref,
            verdict,
            &self.config.oracle_binary_sha256,
        );
        let resp = OracleResponse {
            version: 1,
            request_id: req.request_id.clone(),
            nonce: req.nonce.clone(),
            verdict,
            error_code,
            reason,
            proof_receipt_sha256: receipt,
            oracle_binary_sha256: self.config.oracle_binary_sha256.clone(),
        };
        self.audit.record(AuditEntry {
            request_id: req.request_id.clone(),
            verdict: resp.verdict,
            error_code: resp.error_code,
        });
        resp
    }
}
