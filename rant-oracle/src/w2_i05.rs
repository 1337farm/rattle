use std::collections::BTreeMap;
use std::io::Read;

use crate::w2_i04::{
    MAX_FRAME_LEN, MIN_FRAME_LEN, OracleRequest, OracleResponse, RequestType, Verdict,
};
use crate::w2_i06::{ErrorCode, OracleError};
use crate::w2_i07::{MAX_TIMEOUT_MS, MIN_TIMEOUT_MS};
use crate::w2_i11::{is_valid_sha256_hex, is_valid_uuid_v4};

const READ_CHUNK_BYTES: usize = 64 * 1024;
const MAX_REASON_LEN: usize = 1024;

/// Reads a 4-byte BE length-prefixed frame, validating `[1, max_len]` BEFORE allocation
/// and reading incrementally in bounded 64 KiB chunks to prevent stalled-peer OOM DoS.
pub fn read_frame<R: Read>(reader: &mut R, max_len: usize) -> Result<Vec<u8>, OracleError> {
    let mut hdr = [0u8; 4];
    reader.read_exact(&mut hdr).map_err(|e| match e.kind() {
        std::io::ErrorKind::WouldBlock => OracleError::TransientIo,
        std::io::ErrorKind::Interrupted => OracleError::TransientIo,
        std::io::ErrorKind::TimedOut => OracleError::Timeout,
        _ => OracleError::FrameInvalid,
    })?;
    let declared = u32::from_be_bytes(hdr) as usize;
    let effective_max = if max_len > MAX_FRAME_LEN {
        MAX_FRAME_LEN
    } else {
        max_len
    };
    if declared < MIN_FRAME_LEN || declared > effective_max {
        return Err(OracleError::FrameInvalid);
    }

    let mut out = Vec::with_capacity(declared.min(READ_CHUNK_BYTES));
    let mut remaining = declared;
    let mut chunk = [0u8; READ_CHUNK_BYTES];
    while remaining > 0 {
        let to_read = remaining.min(READ_CHUNK_BYTES);
        let slice = chunk.get_mut(..to_read).ok_or(OracleError::FrameInvalid)?;
        reader.read_exact(slice).map_err(|e| match e.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted => {
                OracleError::TransientIo
            }
            std::io::ErrorKind::TimedOut => OracleError::Timeout,
            _ => OracleError::FrameInvalid,
        })?;
        out.extend_from_slice(slice);
        remaining -= to_read;
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonVal {
    Null,
    U64(u64),
    Str(String),
    Obj(BTreeMap<String, JsonVal>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    max_depth: usize,
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8], max_depth: usize) -> Self {
        Self {
            bytes,
            pos: 0,
            max_depth,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_root(&mut self) -> Result<BTreeMap<String, JsonVal>, OracleError> {
        self.skip_ws();
        let obj = self.parse_object(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(OracleError::JsonInvalid);
        }
        Ok(obj)
    }

    fn parse_object(&mut self, depth: usize) -> Result<BTreeMap<String, JsonVal>, OracleError> {
        if depth >= self.max_depth {
            return Err(OracleError::JsonInvalid);
        }
        if self.peek() != Some(b'{') {
            return Err(OracleError::JsonInvalid);
        }
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            // Strict duplicate-key rejection (even after \uXXXX decoding)
            if map.contains_key(&key) {
                return Err(OracleError::JsonInvalid);
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(OracleError::JsonInvalid);
            }
            self.pos += 1;
            self.skip_ws();
            let val = self.parse_value(depth + 1)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(OracleError::JsonInvalid),
            }
        }
        Ok(map)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonVal, OracleError> {
        if depth > self.max_depth {
            return Err(OracleError::JsonInvalid);
        }
        match self.peek() {
            Some(b'"') => Ok(JsonVal::Str(self.parse_string()?)),
            Some(b'n') => {
                let end = self.pos.checked_add(4).ok_or(OracleError::JsonInvalid)?;
                if self.bytes.get(self.pos..end) == Some(b"null") {
                    self.pos = end;
                    Ok(JsonVal::Null)
                } else {
                    Err(OracleError::JsonInvalid)
                }
            }
            Some(b'0'..=b'9') => Ok(JsonVal::U64(self.parse_u64()?)),
            Some(b'{') => Ok(JsonVal::Obj(self.parse_object(depth)?)),
            _ => Err(OracleError::JsonInvalid),
        }
    }

    fn parse_u64(&mut self) -> Result<u64, OracleError> {
        let start = self.pos;
        if self.peek() == Some(b'0') {
            self.pos += 1;
            if matches!(self.peek(), Some(b'0'..=b'9' | b'.' | b'e' | b'E')) {
                return Err(OracleError::JsonInvalid);
            }
            return Ok(0);
        }
        let mut val: u64 = 0;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                val = val
                    .checked_mul(10)
                    .and_then(|v| v.checked_add((b - b'0') as u64))
                    .ok_or(OracleError::JsonInvalid)?;
                self.pos += 1;
            } else if matches!(b, b'.' | b'e' | b'E') {
                return Err(OracleError::JsonInvalid);
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(OracleError::JsonInvalid);
        }
        Ok(val)
    }

    fn parse_hex4(&mut self) -> Result<u16, OracleError> {
        let end = self.pos.checked_add(4).ok_or(OracleError::JsonInvalid)?;
        let slice = self.bytes.get(self.pos..end).ok_or(OracleError::JsonInvalid)?;
        let mut acc: u16 = 0;
        for &b in slice {
            let d = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => return Err(OracleError::JsonInvalid),
            };
            acc = (acc << 4) | d;
        }
        self.pos = end;
        Ok(acc)
    }

    fn parse_string(&mut self) -> Result<String, OracleError> {
        if self.peek() != Some(b'"') {
            return Err(OracleError::JsonInvalid);
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b < 0x20 {
                // Unescaped control characters forbidden by RFC 8259
                return Err(OracleError::JsonInvalid);
            }
            if b == b'\\' {
                self.pos += 1;
                match self.peek() {
                    Some(b'"') => {
                        out.push('"');
                        self.pos += 1;
                    }
                    Some(b'\\') => {
                        out.push('\\');
                        self.pos += 1;
                    }
                    Some(b'/') => {
                        out.push('/');
                        self.pos += 1;
                    }
                    Some(b'b') => {
                        out.push('\u{0008}');
                        self.pos += 1;
                    }
                    Some(b'f') => {
                        out.push('\u{000C}');
                        self.pos += 1;
                    }
                    Some(b'n') => {
                        out.push('\n');
                        self.pos += 1;
                    }
                    Some(b'r') => {
                        out.push('\r');
                        self.pos += 1;
                    }
                    Some(b't') => {
                        out.push('\t');
                        self.pos += 1;
                    }
                    Some(b'u') => {
                        self.pos += 1;
                        let u1 = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&u1) {
                            // High surrogate MUST be followed by \u<low surrogate>
                            let end = self.pos.checked_add(2).ok_or(OracleError::JsonInvalid)?;
                            if self.bytes.get(self.pos..end) != Some(b"\\u") {
                                return Err(OracleError::JsonInvalid);
                            }
                            self.pos = end;
                            let u2 = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&u2) {
                                return Err(OracleError::JsonInvalid);
                            }
                            let cp = 0x10000
                                + (((u1 as u32 - 0xD800) << 10) | (u2 as u32 - 0xDC00));
                            let ch = char::from_u32(cp).ok_or(OracleError::JsonInvalid)?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&u1) {
                            // Lone low surrogate forbidden
                            return Err(OracleError::JsonInvalid);
                        } else {
                            let ch = char::from_u32(u1 as u32).ok_or(OracleError::JsonInvalid)?;
                            out.push(ch);
                        }
                    }
                    _ => return Err(OracleError::JsonInvalid),
                }
            } else {
                // Valid UTF-8 already checked at frame entry
                let rest = self.bytes.get(self.pos..).ok_or(OracleError::JsonInvalid)?;
                let s = std::str::from_utf8(rest).map_err(|_| OracleError::FrameInvalid)?;
                let ch = s.chars().next().ok_or(OracleError::JsonInvalid)?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(OracleError::JsonInvalid)
    }
}

fn take_required_str(
    map: &mut BTreeMap<String, JsonVal>,
    key: &str,
) -> Result<String, OracleError> {
    match map.remove(key) {
        Some(JsonVal::Str(s)) => Ok(s),
        _ => Err(OracleError::JsonInvalid),
    }
}

pub fn decode_request_json(bytes: &[u8], max_depth: usize) -> Result<OracleRequest, OracleError> {
    let _ = std::str::from_utf8(bytes).map_err(|_| OracleError::FrameInvalid)?;
    let mut parser = Parser::new(bytes, max_depth);
    let mut map = parser.parse_root()?;

    let version_u64 = match map.remove("version") {
        Some(JsonVal::U64(v)) => v,
        _ => return Err(OracleError::JsonInvalid),
    };
    if version_u64 != 1 {
        return Err(OracleError::VersionUnsupported);
    }

    let request_id = take_required_str(&mut map, "request_id")?;
    if !is_valid_uuid_v4(&request_id) {
        return Err(OracleError::JsonInvalid);
    }

    let nonce = take_required_str(&mut map, "nonce")?;
    if !is_valid_sha256_hex(&nonce) {
        return Err(OracleError::JsonInvalid);
    }

    let req_type = match take_required_str(&mut map, "type")?.as_str() {
        "VERIFY" => RequestType::Verify,
        "PING" => RequestType::Ping,
        _ => return Err(OracleError::JsonInvalid),
    };

    let timeout_ms = match map.remove("timeout_ms") {
        Some(JsonVal::U64(v)) => v,
        _ => return Err(OracleError::JsonInvalid),
    };
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(OracleError::Timeout);
    }

    let (payload_sha256, obligation) = match req_type {
        RequestType::Verify => {
            let h = take_required_str(&mut map, "payload_sha256")?;
            if !is_valid_sha256_hex(&h) {
                return Err(OracleError::JsonInvalid);
            }
            let ob = take_required_str(&mut map, "obligation")?;
            if ob.is_empty() {
                return Err(OracleError::JsonInvalid);
            }
            (Some(h), Some(ob))
        }
        RequestType::Ping => {
            match map.remove("payload_sha256") {
                None | Some(JsonVal::Null) => {}
                _ => return Err(OracleError::JsonInvalid),
            }
            match map.remove("obligation") {
                None | Some(JsonVal::Null) => {}
                _ => return Err(OracleError::JsonInvalid),
            }
            (None, None)
        }
    };

    // Enforce `additionalProperties: false`
    if !map.is_empty() {
        return Err(OracleError::JsonInvalid);
    }

    Ok(OracleRequest {
        version: 1,
        request_id,
        nonce,
        req_type,
        timeout_ms,
        payload_sha256,
        obligation,
    })
}

pub fn decode_response_json(bytes: &[u8], max_depth: usize) -> Result<OracleResponse, OracleError> {
    let _ = std::str::from_utf8(bytes).map_err(|_| OracleError::FrameInvalid)?;
    let mut parser = Parser::new(bytes, max_depth);
    let mut map = parser.parse_root()?;

    let version_u64 = match map.remove("version") {
        Some(JsonVal::U64(v)) => v,
        _ => return Err(OracleError::JsonInvalid),
    };
    if version_u64 != 1 {
        return Err(OracleError::VersionUnsupported);
    }

    let request_id = take_required_str(&mut map, "request_id")?;
    if !is_valid_uuid_v4(&request_id) {
        return Err(OracleError::JsonInvalid);
    }

    let nonce = take_required_str(&mut map, "nonce")?;
    if !is_valid_sha256_hex(&nonce) {
        return Err(OracleError::JsonInvalid);
    }

    let verdict = match take_required_str(&mut map, "verdict")?.as_str() {
        "ADMITTED" => Verdict::Admitted,
        "REJECTED" => Verdict::Rejected,
        "ERROR" => Verdict::Error,
        _ => return Err(OracleError::JsonInvalid),
    };

    let error_code = match map.remove("error_code") {
        Some(JsonVal::Null) => None,
        Some(JsonVal::Str(s)) => Some(ErrorCode::from_str(&s).ok_or(OracleError::JsonInvalid)?),
        _ => return Err(OracleError::JsonInvalid),
    };

    let reason = match map.remove("reason") {
        Some(JsonVal::Null) => None,
        Some(JsonVal::Str(s)) => {
            if s.len() > MAX_REASON_LEN {
                return Err(OracleError::JsonInvalid);
            }
            Some(s)
        }
        _ => return Err(OracleError::JsonInvalid),
    };

    let proof_receipt_sha256 = take_required_str(&mut map, "proof_receipt_sha256")?;
    if !is_valid_sha256_hex(&proof_receipt_sha256) {
        return Err(OracleError::JsonInvalid);
    }

    let oracle_binary_sha256 = take_required_str(&mut map, "oracle_binary_sha256")?;
    if !is_valid_sha256_hex(&oracle_binary_sha256) {
        return Err(OracleError::JsonInvalid);
    }

    if !map.is_empty() {
        return Err(OracleError::JsonInvalid);
    }

    // Schema oneOf invariants: Admitted requires null error_code & null reason; Rejected/Error requires non-null error_code.
    match verdict {
        Verdict::Admitted => {
            if error_code.is_some() || reason.is_some() {
                return Err(OracleError::JsonInvalid);
            }
        }
        Verdict::Rejected | Verdict::Error => {
            if error_code.is_none() {
                return Err(OracleError::JsonInvalid);
            }
        }
    }

    Ok(OracleResponse {
        version: 1,
        request_id,
        nonce,
        verdict,
        error_code,
        reason,
        proof_receipt_sha256,
        oracle_binary_sha256,
    })
}
