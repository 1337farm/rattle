use std::io::Write;

use crate::w2_i06::{ErrorCode, OracleError};

pub const MIN_FRAME_LEN: usize = 1;
pub const MAX_FRAME_LEN: usize = 16_777_216;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestType {
    Verify,
    Ping,
}

impl RequestType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verify => "VERIFY",
            Self::Ping => "PING",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Admitted,
    Rejected,
    Error,
}

impl Verdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admitted => "ADMITTED",
            Self::Rejected => "REJECTED",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleRequest {
    pub version: u32,
    pub request_id: String,
    pub nonce: String,
    pub req_type: RequestType,
    pub timeout_ms: u64,
    pub payload_sha256: Option<String>,
    pub obligation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleResponse {
    pub version: u32,
    pub request_id: String,
    pub nonce: String,
    pub verdict: Verdict,
    pub error_code: Option<ErrorCode>,
    pub reason: Option<String>,
    pub proof_receipt_sha256: String,
    pub oracle_binary_sha256: String,
}

pub fn json_escape_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                let _ = std::fmt::Write::write_fmt(out, format_args!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn encode_request_json(req: &OracleRequest) -> String {
    let mut out = String::with_capacity(256);
    out.push_str("{\"version\":");
    out.push_str(&req.version.to_string());
    out.push_str(",\"request_id\":");
    json_escape_str(&req.request_id, &mut out);
    out.push_str(",\"nonce\":");
    json_escape_str(&req.nonce, &mut out);
    out.push_str(",\"type\":");
    json_escape_str(req.req_type.as_str(), &mut out);
    out.push_str(",\"timeout_ms\":");
    out.push_str(&req.timeout_ms.to_string());
    if let Some(h) = &req.payload_sha256 {
        out.push_str(",\"payload_sha256\":");
        json_escape_str(h, &mut out);
    } else if req.req_type == RequestType::Ping {
        out.push_str(",\"payload_sha256\":null");
    }
    if let Some(ob) = &req.obligation {
        out.push_str(",\"obligation\":");
        json_escape_str(ob, &mut out);
    } else if req.req_type == RequestType::Ping {
        out.push_str(",\"obligation\":null");
    }
    out.push('}');
    out
}

pub fn encode_response_json(resp: &OracleResponse) -> String {
    let mut out = String::with_capacity(320);
    out.push_str("{\"version\":");
    out.push_str(&resp.version.to_string());
    out.push_str(",\"request_id\":");
    json_escape_str(&resp.request_id, &mut out);
    out.push_str(",\"nonce\":");
    json_escape_str(&resp.nonce, &mut out);
    out.push_str(",\"verdict\":");
    json_escape_str(resp.verdict.as_str(), &mut out);
    out.push_str(",\"error_code\":");
    match resp.error_code {
        Some(code) => json_escape_str(code.as_str(), &mut out),
        None => out.push_str("null"),
    }
    out.push_str(",\"reason\":");
    match &resp.reason {
        Some(r) => json_escape_str(r, &mut out),
        None => out.push_str("null"),
    }
    out.push_str(",\"proof_receipt_sha256\":");
    json_escape_str(&resp.proof_receipt_sha256, &mut out);
    out.push_str(",\"oracle_binary_sha256\":");
    json_escape_str(&resp.oracle_binary_sha256, &mut out);
    out.push('}');
    out
}

pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), OracleError> {
    if payload.len() < MIN_FRAME_LEN || payload.len() > MAX_FRAME_LEN {
        return Err(OracleError::FrameInvalid);
    }
    let len_u32 = u32::try_from(payload.len()).map_err(|_| OracleError::FrameInvalid)?;
    writer.write_all(&len_u32.to_be_bytes()).map_err(OracleError::from_io)?;
    writer.write_all(payload).map_err(OracleError::from_io)?;
    writer.flush().map_err(OracleError::from_io)?;
    Ok(())
}
