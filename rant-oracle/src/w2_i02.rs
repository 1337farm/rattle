use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use crate::w2_i04::{OracleRequest, OracleResponse, Verdict, encode_request_json, write_frame};
use crate::w2_i05::{decode_response_json, read_frame};
use crate::w2_i06::OracleError;
use crate::w2_i07::{apply_stream_timeout, clamp_timeout_ms};
use crate::w2_i08::retry_transient_io;
use crate::w2_i11::verify_response_envelope;
use crate::w2_i12::DosLimits;

#[derive(Debug)]
pub struct OracleClient {
    stream: UnixStream,
    expected_oracle_sha256: String,
    harness_cap_ms: u64,
}

impl OracleClient {
    pub fn connect(
        sock_path: &Path,
        expected_oracle_sha256: String,
        harness_cap_ms: u64,
    ) -> Result<Self, OracleError> {
        let stream = UnixStream::connect(sock_path).map_err(|_| OracleError::OracleInternal)?;
        Ok(Self {
            stream,
            expected_oracle_sha256,
            harness_cap_ms,
        })
    }

    pub fn from_stream(
        stream: UnixStream,
        expected_oracle_sha256: String,
        harness_cap_ms: u64,
    ) -> Self {
        Self {
            stream,
            expected_oracle_sha256,
            harness_cap_ms,
        }
    }

    pub fn send_request(&mut self, req: &OracleRequest) -> Result<OracleResponse, OracleError> {
        let effective_ms = clamp_timeout_ms(req.timeout_ms, self.harness_cap_ms)?;
        apply_stream_timeout(&self.stream, Duration::from_millis(effective_ms))?;

        let payload = encode_request_json(req);
        retry_transient_io(|| write_frame(&mut self.stream, payload.as_bytes()))?;

        let limits = DosLimits::default();
        let raw = retry_transient_io(|| read_frame(&mut self.stream, limits.max_frame_bytes))?;
        let resp = decode_response_json(&raw, limits.max_json_depth)?;

        verify_response_envelope(req, &resp, &self.expected_oracle_sha256)?;
        if resp.verdict != Verdict::Admitted {
            return match resp.verdict {
                Verdict::Rejected => Err(OracleError::Rejected),
                Verdict::Error => Err(OracleError::OracleInternal),
                Verdict::Admitted => Ok(resp),
            };
        }
        Ok(resp)
    }
}
