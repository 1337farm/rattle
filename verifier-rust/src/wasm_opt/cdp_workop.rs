// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Zero-dependency pure-Rust Chromium DevTools Protocol (CDP) client,
//! 7-layer `BrowserWorkOp` (256 B) profiler (WASM -> JS/V8 -> DOM/HTML/SVG ->
//! CSS -> LayoutNG -> Paint/Skia -> Compositor/Raster), and weighted Ridge
//! LOO-CV calibrator. Zero external crates, zero Python.

use super::platform_workop::PlatformWorkOp;
use super::work_op::{analyze_wasm_work_op, BrowserWorkOp};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// =============================================================================
// 1. Minimal Zero-Dependency JSON Parser (`JsonVal`)
// =============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(Vec<(String, JsonVal)>),
}

impl JsonVal {
    pub fn get(&self, key: &str) -> Option<&JsonVal> {
        match self {
            JsonVal::Obj(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            JsonVal::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            JsonVal::Num(n) if n.is_finite() && *n >= 0.0 && *n <= (u64::MAX as f64) => {
                Some(*n as u64)
            }
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonVal::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            JsonVal::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
}

const MAX_JSON_DEPTH: usize = 128;

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn parse_val(&mut self) -> Result<JsonVal, String> {
        enum Frame {
            Arr(Vec<JsonVal>),
            Obj { entries: Vec<(String, JsonVal)>, key: String },
        }

        let mut stack: Vec<Frame> = Vec::new();
        let mut expect_value = true;
        let mut completed: Option<JsonVal> = None;

        loop {
            if expect_value {
                self.skip_ws();
                if self.i >= self.b.len() {
                    return Err("unexpected EOF in JSON".into());
                }
                let val = match self.b[self.i] {
                    b'n' => {
                        if self.b[self.i..].starts_with(b"null") {
                            self.i += 4;
                            JsonVal::Null
                        } else {
                            return Err("invalid null token".into());
                        }
                    }
                    b't' => {
                        if self.b[self.i..].starts_with(b"true") {
                            self.i += 4;
                            JsonVal::Bool(true)
                        } else {
                            return Err("invalid true token".into());
                        }
                    }
                    b'f' => {
                        if self.b[self.i..].starts_with(b"false") {
                            self.i += 5;
                            JsonVal::Bool(false)
                        } else {
                            return Err("invalid false token".into());
                        }
                    }
                    b'"' => JsonVal::Str(self.parse_str()?),
                    b'-' | b'0'..=b'9' => self.parse_num()?,
                    b'[' => {
                        if stack.len() >= MAX_JSON_DEPTH {
                            return Err(format!("JSON nesting depth limit ({MAX_JSON_DEPTH}) exceeded"));
                        }
                        self.i += 1;
                        self.skip_ws();
                        if self.b.get(self.i) == Some(&b']') {
                            self.i += 1;
                            JsonVal::Arr(Vec::with_capacity(0))
                        } else {
                            stack.push(Frame::Arr(Vec::with_capacity(4)));
                            continue;
                        }
                    }
                    b'{' => {
                        if stack.len() >= MAX_JSON_DEPTH {
                            return Err(format!("JSON nesting depth limit ({MAX_JSON_DEPTH}) exceeded"));
                        }
                        self.i += 1;
                        self.skip_ws();
                        if self.b.get(self.i) == Some(&b'}') {
                            self.i += 1;
                            JsonVal::Obj(Vec::with_capacity(0))
                        } else {
                            let k = self.parse_str()?;
                            self.skip_ws();
                            if self.b.get(self.i) != Some(&b':') {
                                return Err("expected ':' in JSON object".into());
                            }
                            self.i += 1;
                            stack.push(Frame::Obj { entries: Vec::with_capacity(4), key: k });
                            continue;
                        }
                    }
                    c => return Err(format!("unexpected JSON byte: {}", c as char)),
                };
                completed = Some(val);
                expect_value = false;
            }

            let val = completed.take().ok_or_else(|| "internal JSON parser state error".to_string())?;
            let Some(frame) = stack.pop() else {
                return Ok(val);
            };
            self.skip_ws();
            match frame {
                Frame::Arr(mut items) => {
                    items.push(val);
                    match self.b.get(self.i) {
                        Some(&b',') => {
                            self.i += 1;
                            stack.push(Frame::Arr(items));
                            expect_value = true;
                        }
                        Some(&b']') => {
                            self.i += 1;
                            completed = Some(JsonVal::Arr(items));
                        }
                        _ => return Err("expected ',' or ']' in JSON array".into()),
                    }
                }
                Frame::Obj { mut entries, key } => {
                    entries.push((key, val));
                    match self.b.get(self.i) {
                        Some(&b',') => {
                            self.i += 1;
                            self.skip_ws();
                            let next_key = self.parse_str()?;
                            self.skip_ws();
                            if self.b.get(self.i) != Some(&b':') {
                                return Err("expected ':' in JSON object".into());
                            }
                            self.i += 1;
                            stack.push(Frame::Obj { entries, key: next_key });
                            expect_value = true;
                        }
                        Some(&b'}') => {
                            self.i += 1;
                            completed = Some(JsonVal::Obj(entries));
                        }
                        _ => return Err("expected ',' or '}' in JSON object".into()),
                    }
                }
            }
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        if self.b.get(self.i) != Some(&b'"') {
            return Err("expected '\"'".into());
        }
        self.i += 1;
        let mut out = String::new();
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            if c == b'"' {
                return Ok(out);
            }
            if c == b'\\' {
                if self.i >= self.b.len() {
                    return Err("unterminated escape".into());
                }
                let esc = self.b[self.i];
                self.i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0C'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.i + 4 > self.b.len() {
                            return Err("truncated \\u escape".into());
                        }
                        let hex = std::str::from_utf8(&self.b[self.i..self.i + 4])
                            .map_err(|_| "invalid utf8 in \\u")?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid hex in \\u")?;
                        self.i += 4;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.i + 6 <= self.b.len()
                            && self.b[self.i] == b'\\'
                            && self.b[self.i + 1] == b'u'
                        {
                            let lo_hex = std::str::from_utf8(&self.b[self.i + 2..self.i + 6])
                                .map_err(|_| "invalid utf8 in low surrogate \\u")?;
                            if let Ok(lo) = u32::from_str_radix(lo_hex, 16) {
                                if (0xDC00..=0xDFFF).contains(&lo) {
                                    self.i += 6;
                                    let cp = 0x10000 + ((code - 0xD800) << 10) + (lo - 0xDC00);
                                    if let Some(ch) = char::from_u32(cp) {
                                        out.push(ch);
                                    }
                                    continue;
                                }
                            }
                        }
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    other => out.push(other as char),
                }
            } else if c < 0x80 {
                out.push(c as char);
            } else {
                // Multi-byte UTF-8 sequence
                let start = self.i - 1;
                let mut end = self.i;
                while end < self.b.len() && (self.b[end] & 0xC0) == 0x80 {
                    end += 1;
                }
                let s = std::str::from_utf8(&self.b[start..end])
                    .map_err(|_| "invalid UTF-8 in JSON string")?;
                out.push_str(s);
                self.i = end;
            }
        }
        Err("unterminated JSON string".into())
    }

    fn parse_num(&mut self) -> Result<JsonVal, String> {
        let start = self.i;
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'-' | b'+' | b'0'..=b'9' | b'.' | b'e' | b'E'
            )
        {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "bad number utf8")?;
        let n = s.parse::<f64>().map_err(|_| format!("invalid JSON number: {s}"))?;
        Ok(JsonVal::Num(n))
    }

}

pub fn parse_json(s: &str) -> Result<JsonVal, String> {
    let mut p = JsonParser {
        b: s.as_bytes(),
        i: 0,
    };
    let val = p.parse_val()?;
    p.skip_ws();
    if p.i != p.b.len() {
        return Err(format!("trailing bytes in JSON at offset {}", p.i));
    }
    Ok(val)
}

fn push_json_escape(out: &mut String, s: &str) {
    use std::fmt::Write;
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    push_json_escape(&mut out, s);
    out
}

// =============================================================================
// 2. Pure-Rust SHA-1 (RFC 3174) + Base64 + RFC 6455 WebSocket Client
// =============================================================================

pub fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (idx, h) in [h0, h1, h2, h3, h4].iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&h.to_be_bytes());
    }
    out
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn ws_accept_key(client_key: &str) -> String {
    let mut combined = String::with_capacity(client_key.len() + 36);
    combined.push_str(client_key);
    combined.push_str("258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64_encode(&sha1_digest(combined.as_bytes()))
}

struct WsCdpClient {
    stream: TcpStream,
    buf: Vec<u8>,
    msg_id: u64,
    trace_events: Vec<JsonVal>,
    latest_layers: Vec<JsonVal>,
    tracing_complete: bool,
    mask_seed: u32,
}

impl WsCdpClient {
    fn connect(host: &str, port: u16, path: &str) -> Result<Self, String> {
        let mut stream = TcpStream::connect((host, port))
            .map_err(|e| format!("WebSocket TCP connect failed: {e}"))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        let expected_accept = ws_accept_key(key);
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("WebSocket handshake write failed: {e}"))?;

        let mut buf = Vec::with_capacity(4096);
        let mut tmp = [0u8; 1024];
        let header_end = loop {
            let n = stream
                .read(&mut tmp)
                .map_err(|e| format!("WebSocket handshake read failed: {e}"))?;
            if n == 0 {
                return Err("EOF during WebSocket handshake".into());
            }
            buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let header_str = String::from_utf8_lossy(&buf[..header_end]);
        if !header_str.starts_with("HTTP/1.1 101") {
            return Err(format!("WebSocket upgrade rejected: {header_str}"));
        }
        if !header_str.contains(&expected_accept) {
            return Err("WebSocket Sec-WebSocket-Accept mismatch".into());
        }
        let leftover = buf[header_end..].to_vec();
        Ok(Self {
            stream,
            buf: leftover,
            msg_id: 0,
            trace_events: Vec::new(),
            latest_layers: Vec::new(),
            tracing_complete: false,
            mask_seed: 0x1337_F42A,
        })
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), String> {
        self.mask_seed = self.mask_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let mask = self.mask_seed.to_le_bytes();
        let mut frame = Vec::with_capacity(14 + payload.len());
        frame.push(0x80 | (opcode & 0x0F));
        let len = payload.len();
        if len < 126 {
            frame.push(0x80 | (len as u8));
        } else if len <= 0xFFFF {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        frame.extend_from_slice(&mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i & 3]);
        }
        self.stream
            .write_all(&frame)
            .map_err(|e| format!("WebSocket write failed: {e}"))
    }

    fn read_exact_buffered(&mut self, n: usize) -> Result<Vec<u8>, std::io::Error> {
        let mut tmp = [0u8; 8192];
        while self.buf.len() < n {
            let k = self.stream.read(&mut tmp)?;
            if k == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "WebSocket EOF",
                ));
            }
            self.buf.extend_from_slice(&tmp[..k]);
        }
        let rest = self.buf.split_off(n);
        let out = std::mem::replace(&mut self.buf, rest);
        Ok(out)
    }

    fn recv_text(&mut self) -> Result<String, std::io::Error> {
        let mut message = Vec::new();
        loop {
            let hdr = self.read_exact_buffered(2)?;
            let fin = (hdr[0] & 0x80) != 0;
            let opcode = hdr[0] & 0x0F;
            let masked = (hdr[1] & 0x80) != 0;
            let mut len = (hdr[1] & 0x7F) as u64;
            if len == 126 {
                let ext = self.read_exact_buffered(2)?;
                len = u16::from_be_bytes([ext[0], ext[1]]) as u64;
            } else if len == 127 {
                let ext = self.read_exact_buffered(8)?;
                len = u64::from_be_bytes([
                    ext[0], ext[1], ext[2], ext[3], ext[4], ext[5], ext[6], ext[7],
                ]);
                // RFC 6455 section 5.2: MSB of 64-bit payload length MUST be 0
                if (len & (1u64 << 63)) != 0 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Invalid RFC 6455 64-bit length (MSB set)",
                    ));
                }
            }
            const MAX_WS_FRAME_BYTES: u64 = 256 * 1024 * 1024;
            if len > MAX_WS_FRAME_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "WebSocket frame exceeds 256 MiB safety cap",
                ));
            }
            let mask = if masked {
                let m = self.read_exact_buffered(4)?;
                Some([m[0], m[1], m[2], m[3]])
            } else {
                None
            };
            let mut payload = self.read_exact_buffered(len as usize)?;
            if let Some(m) = mask {
                for (i, b) in payload.iter_mut().enumerate() {
                    *b ^= m[i & 3];
                }
            }
            match opcode {
                0x9 => {
                    // Ping -> Pong
                    let _ = self.send_frame(0xA, &payload);
                }
                0xA => {} // Pong
                0x8 => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::ConnectionAborted,
                        "WebSocket closed",
                    ));
                }
                0x0 | 0x1 => {
                    message.extend_from_slice(&payload);
                    if fin {
                        return String::from_utf8(message).map_err(|_| {
                            std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "Invalid UTF-8 in WebSocket text frame",
                            )
                        });
                    }
                }
                _ => {
                    // Ignore unexpected binary/reserved frames without corrupting text reassembly
                }
            }
        }
    }

    fn handle_event(&mut self, val: &JsonVal) {
        let Some(method) = val.get("method").and_then(|v| v.as_str()) else {
            return;
        };
        match method {
            "Tracing.dataCollected" => {
                if let Some(arr) = val
                    .get("params")
                    .and_then(|p| p.get("value"))
                    .and_then(|v| v.as_arr())
                {
                    self.trace_events.extend(arr.iter().cloned());
                }
            }
            "Tracing.tracingComplete" => {
                self.tracing_complete = true;
            }
            "LayerTree.layerTreeDidChange" => {
                if let Some(arr) = val
                    .get("params")
                    .and_then(|p| p.get("layers"))
                    .and_then(|v| v.as_arr())
                {
                    self.latest_layers = arr.to_vec();
                }
            }
            _ => {}
        }
    }

    fn call(&mut self, method: &str, params_json: &str) -> Result<JsonVal, String> {
        self.msg_id += 1;
        let cid = self.msg_id;
        let payload = format!(
            "{{\"id\":{cid},\"method\":{},\"params\":{params_json}}}",
            json_escape(method)
        );
        self.send_frame(0x1, payload.as_bytes())?;
        loop {
            let raw = self
                .recv_text()
                .map_err(|e| format!("CDP recv error in {method}: {e}"))?;
            let msg = parse_json(&raw)?;
            if msg.get("method").is_some() {
                self.handle_event(&msg);
            }
            if msg.get("id").and_then(|v| v.as_u64()) == Some(cid) {
                if let Some(err) = msg.get("error") {
                    return Err(format!("CDP error in {method}: {err:?}"));
                }
                return Ok(msg.get("result").cloned().unwrap_or(JsonVal::Null));
            }
        }
    }

    fn eval_js(&mut self, expr: &str, await_promise: bool) -> Result<JsonVal, String> {
        let params = format!(
            "{{\"expression\":{},\"returnByValue\":true,\"awaitPromise\":{}}}",
            json_escape(expr),
            if await_promise { "true" } else { "false" }
        );
        let res = self.call("Runtime.evaluate", &params)?;
        if let Some(ex) = res.get("exceptionDetails") {
            return Err(format!("JS exception: {ex:?}"));
        }
        Ok(res
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(JsonVal::Null))
    }

    fn enable_auto_attach(&mut self) {
        // Attach to Workers, AudioWorklets, and OOPIFs in flattened CDP mode.
        let _ = self.call(
            "Target.setAutoAttach",
            "{\"autoAttach\":true,\"waitForDebuggerOnStart\":false,\"flatten\":true}",
        );
    }

    fn start_tracing(&mut self, categories: &str) -> Result<(), String> {
        self.enable_auto_attach();
        self.trace_events.clear();
        self.tracing_complete = false;
        let params = format!(
            "{{\"categories\":{},\"transferMode\":\"ReportEvents\"}}",
            json_escape(categories)
        );
        let _ = self.call("Tracing.start", &params)?;
        Ok(())
    }

    fn end_tracing(&mut self, timeout_secs: u64) -> Result<Vec<JsonVal>, String> {
        let _ = self.call("Tracing.end", "{}")?;
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        let _ = self
            .stream
            .set_read_timeout(Some(Duration::from_millis(500)));
        while !self.tracing_complete && Instant::now() < deadline {
            match self.recv_text() {
                Ok(raw) => {
                    if let Ok(msg) = parse_json(&raw) {
                        self.handle_event(&msg);
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(_) => break,
            }
        }
        let _ = self.stream.set_read_timeout(Some(Duration::from_secs(60)));
        Ok(self.trace_events.clone())
    }
}

// =============================================================================
// 3. Pure-Rust Weighted Ridge Regression + Closed-Form LOO-CV (Zero Crates)
// =============================================================================

#[derive(Debug, Clone)]
pub struct RidgeFit {
    pub lambda: f64,
    pub r2: f64,
    pub loo_mape_pct: f64,
    pub beta: Vec<f64>,
}

pub fn fit_ridge_loocv(x: &[Vec<f64>], y: &[f64]) -> Option<RidgeFit> {
    let n = x.len();
    if n < 3 || x[0].is_empty() || y.len() != n {
        return None;
    }
    let p = x[0].len();
    if x.iter().any(|r| r.len() != p)
        || x.iter().flatten().chain(y.iter()).any(|v| !v.is_finite())
    {
        return None;
    }
    let mut means = vec![0.0f64; p];
    let mut stds = vec![1.0f64; p];
    for j in 1..p {
        let mu = x.iter().map(|r| r[j]).sum::<f64>() / (n as f64);
        let var = x.iter().map(|r| (r[j] - mu).powi(2)).sum::<f64>() / (n as f64);
        means[j] = mu;
        stds[j] = if var > 1e-12 { var.sqrt() } else { 1.0 };
    }
    let mut xs = vec![vec![1.0f64; p]; n];
    for i in 0..n {
        for j in 1..p {
            xs[i][j] = (x[i][j] - means[j]) / stds[j];
        }
    }
    let w: Vec<f64> = y.iter().map(|&yi| 1.0 / yi.abs().max(1.0)).collect();

    fn solve_gauss_jordan(a: &[Vec<f64>], b: &[f64]) -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
        let m = a.len();
        let mut aug = vec![vec![0.0f64; 2 * m + 1]; m];
        for r in 0..m {
            for c in 0..m {
                aug[r][c] = a[r][c];
            }
            aug[r][m + r] = 1.0;
            aug[r][2 * m] = b[r];
        }
        for col in 0..m {
            let mut piv = col;
            for r in (col + 1)..m {
                if aug[r][col].abs() > aug[piv][col].abs() {
                    piv = r;
                }
            }
            if aug[piv][col].abs() < 1e-12 {
                return None;
            }
            aug.swap(col, piv);
            let div = aug[col][col];
            for c in 0..(2 * m + 1) {
                aug[col][c] /= div;
            }
            for r in 0..m {
                if r != col {
                    let f = aug[r][col];
                    for c in 0..(2 * m + 1) {
                        aug[r][c] -= f * aug[col][c];
                    }
                }
            }
        }
        let inv: Vec<Vec<f64>> = aug.iter().map(|row| row[m..2 * m].to_vec()).collect();
        let beta: Vec<f64> = aug.iter().map(|row| row[2 * m]).collect();
        Some((beta, inv))
    }

    let lambdas = [0.0, 1e-3, 1e-2, 0.1, 1.0, 10.0];
    let mut best: Option<(f64, RidgeFit)> = None;
    for &lam in &lambdas {
        let mut a = vec![vec![0.0f64; p]; p];
        let mut b = vec![0.0f64; p];
        for i in 0..n {
            for j in 0..p {
                b[j] += w[i] * xs[i][j] * y[i];
                for k in 0..p {
                    a[j][k] += w[i] * xs[i][j] * xs[i][k];
                }
            }
        }
        for j in 1..p {
            a[j][j] += lam;
        }
        let Some((beta_s, a_inv)) = solve_gauss_jordan(&a, &b) else {
            continue;
        };
        let mut loo_sq = 0.0f64;
        let mut ape_sum = 0.0f64;
        let mut ape_n = 0usize;
        for i in 0..n {
            let pred: f64 = (0..p).map(|j| xs[i][j] * beta_s[j]).sum();
            let mut h_ii = 0.0;
            for j in 0..p {
                let mut inner = 0.0;
                for k in 0..p {
                    inner += a_inv[j][k] * xs[i][k];
                }
                h_ii += xs[i][j] * inner;
            }
            h_ii *= w[i];
            let e_loo = (y[i] - pred) / (1.0 - h_ii).max(1e-6);
            loo_sq += w[i] * e_loo * e_loo;
            if y[i].abs() > 1e-6 {
                ape_sum += e_loo.abs() / y[i].abs();
                ape_n += 1;
            }
        }
        let loo_mse = loo_sq / (n as f64);
        if best.as_ref().map_or(true, |(bm, _)| loo_mse < *bm) {
            let mut beta = vec![0.0f64; p];
            for j in 1..p {
                beta[j] = beta_s[j] / stds[j];
            }
            beta[0] = beta_s[0] - (1..p).map(|j| beta[j] * means[j]).sum::<f64>();
            let y_bar = y.iter().sum::<f64>() / (n as f64);
            let ss_tot: f64 = y.iter().map(|&yi| (yi - y_bar).powi(2)).sum();
            let ss_res: f64 = (0..n)
                .map(|i| {
                    let pred: f64 = (0..p).map(|j| x[i][j] * beta[j]).sum();
                    (y[i] - pred).powi(2)
                })
                .sum();
            let r2 = if ss_tot > 1e-12 {
                1.0 - ss_res / ss_tot
            } else {
                1.0
            };
            let loo_mape_pct = 100.0 * (ape_sum / (ape_n.max(1) as f64));
            best = Some((
                loo_mse,
                RidgeFit {
                    lambda: lam,
                    r2,
                    loo_mape_pct,
                    beta,
                },
            ));
        }
    }
    best.map(|(_, f)| f)
}

// =============================================================================
// 4. Full-Stack 7-Layer Chrome CDP Profiler Runner
// =============================================================================

const JS_HOOK_INSTALL: &str = r#"
(() => {
  if (window.__workOpHookActive) return;
  window.__workOpHookActive = true;
  const st = {
    svgAlloc: 0, htmlAlloc: 0, nodeOther: 0,
    attrOps: 0, attrBytes: 0, treeOps: 0, textOps: 0,
    queryOps: 0, listenerOps: 0, cssStyleOps: 0,
    forcedLayoutOps: 0, rafOps: 0, wasmCalls: 0,
  };
  let _in = false;
  const orig = {
    createElementNS: document.createElementNS,
    createElement: document.createElement,
    createTextNode: document.createTextNode,
    createDocumentFragment: document.createDocumentFragment,
    cloneNode: Node.prototype.cloneNode,
    setAttribute: Element.prototype.setAttribute,
    removeAttribute: Element.prototype.removeAttribute,
    appendChild: Node.prototype.appendChild,
    insertBefore: Node.prototype.insertBefore,
    removeChild: Node.prototype.removeChild,
    replaceChildren: Element.prototype.replaceChildren,
    textDesc: Object.getOwnPropertyDescriptor(Node.prototype, 'textContent'),
    innerDesc: Object.getOwnPropertyDescriptor(Element.prototype, 'innerHTML'),
    qs: Document.prototype.querySelector,
    qsa: Document.prototype.querySelectorAll,
    eqs: Element.prototype.querySelector,
    eqsa: Element.prototype.querySelectorAll,
    gebi: document.getElementById,
    addEv: EventTarget.prototype.addEventListener,
    clAdd: DOMTokenList.prototype.add,
    clRem: DOMTokenList.prototype.remove,
    clTog: DOMTokenList.prototype.toggle,
    cssSetProp: CSSStyleDeclaration.prototype.setProperty,
    gbcr: Element.prototype.getBoundingClientRect,
    gcr: Element.prototype.getClientRects,
    getBBox: window.SVGGraphicsElement ? SVGGraphicsElement.prototype.getBBox : null,
    raf: window.requestAnimationFrame,
    wasmFns: {},
  };
  document.createElementNS = function(ns, tag) { if (!_in) { _in = true; st.svgAlloc++; _in = false; } return orig.createElementNS.call(this, ns, tag); };
  document.createElement = function(tag, opts) { if (!_in) { _in = true; st.htmlAlloc++; _in = false; } return orig.createElement.call(this, tag, opts); };
  document.createTextNode = function(data) { if (!_in) { _in = true; st.nodeOther++; st.textOps++; _in = false; } return orig.createTextNode.call(this, data); };
  document.createDocumentFragment = function() { if (!_in) { _in = true; st.nodeOther++; _in = false; } return orig.createDocumentFragment.call(this); };
  Node.prototype.cloneNode = function(deep) { if (!_in) { _in = true; st.nodeOther++; _in = false; } return orig.cloneNode.call(this, deep); };
  Element.prototype.setAttribute = function(k, v) { if (!_in) { _in = true; st.attrOps++; st.attrBytes += String(k).length + String(v).length; _in = false; } return orig.setAttribute.call(this, k, v); };
  Element.prototype.removeAttribute = function(k) { if (!_in) { _in = true; st.attrOps++; _in = false; } return orig.removeAttribute.call(this, k); };
  Node.prototype.appendChild = function(child) { if (!_in) { _in = true; st.treeOps++; _in = false; } return orig.appendChild.call(this, child); };
  Node.prototype.insertBefore = function(n, ref) { if (!_in) { _in = true; st.treeOps++; _in = false; } return orig.insertBefore.call(this, n, ref); };
  Node.prototype.removeChild = function(child) { if (!_in) { _in = true; st.treeOps++; _in = false; } return orig.removeChild.call(this, child); };
  if (orig.replaceChildren) { Element.prototype.replaceChildren = function(...nodes) { if (!_in) { _in = true; st.treeOps++; _in = false; } return orig.replaceChildren.apply(this, nodes); }; }
  if (orig.textDesc && orig.textDesc.set) { Object.defineProperty(Node.prototype, 'textContent', { configurable: true, enumerable: orig.textDesc.enumerable, get: orig.textDesc.get, set(val) { if (!_in) { _in = true; st.textOps++; _in = false; } return orig.textDesc.set.call(this, val); } }); }
  if (orig.innerDesc && orig.innerDesc.set) { Object.defineProperty(Element.prototype, 'innerHTML', { configurable: true, enumerable: orig.innerDesc.enumerable, get: orig.innerDesc.get, set(val) { if (!_in) { _in = true; st.textOps++; _in = false; } return orig.innerDesc.set.call(this, val); } }); }
  Document.prototype.querySelector = function(s) { if (!_in) st.queryOps++; return orig.qs.call(this, s); };
  Document.prototype.querySelectorAll = function(s) { if (!_in) st.queryOps++; return orig.qsa.call(this, s); };
  Element.prototype.querySelector = function(s) { if (!_in) st.queryOps++; return orig.eqs.call(this, s); };
  Element.prototype.querySelectorAll = function(s) { if (!_in) st.queryOps++; return orig.eqsa.call(this, s); };
  document.getElementById = function(id) { if (!_in) st.queryOps++; return orig.gebi.call(this, id); };
  EventTarget.prototype.addEventListener = function(t, l, o) { if (!_in) st.listenerOps++; return orig.addEv.call(this, t, l, o); };
  DOMTokenList.prototype.add = function(...a) { if (!_in) st.cssStyleOps++; return orig.clAdd.apply(this, a); };
  DOMTokenList.prototype.remove = function(...a) { if (!_in) st.cssStyleOps++; return orig.clRem.apply(this, a); };
  DOMTokenList.prototype.toggle = function(...a) { if (!_in) st.cssStyleOps++; return orig.clTog.apply(this, a); };
  CSSStyleDeclaration.prototype.setProperty = function(...a) { if (!_in) st.cssStyleOps++; return orig.cssSetProp.apply(this, a); };
  Element.prototype.getBoundingClientRect = function() { if (!_in) st.forcedLayoutOps++; return orig.gbcr.call(this); };
  Element.prototype.getClientRects = function() { if (!_in) st.forcedLayoutOps++; return orig.gcr.call(this); };
  if (orig.getBBox) { SVGGraphicsElement.prototype.getBBox = function() { if (!_in) st.forcedLayoutOps++; return orig.getBBox.call(this); }; }
  window.requestAnimationFrame = function(cb) { if (!_in) st.rafOps++; return orig.raf.call(window, cb); };
  const uw = window.__urtextAudit && window.__urtextAudit.urtextWasm;
  if (uw) {
    for (const k of ['solveKnuthPlass', 'solveGuitarViterbi', 'realizePerformance', 'detectPitchYin', 'detectPitchYinFromSab', 'stepEkfTempo', 'pgClear', 'pgMarkRect', 'pgCheckRect']) {
      if (typeof uw[k] === 'function') {
        orig.wasmFns[k] = uw[k];
        uw[k] = function(...args) { st.wasmCalls++; return orig.wasmFns[k].apply(this, args); };
      }
    }
  }
  window.__workOpState = st;
  window.__workOpOrig = orig;
})();
"#;

const JS_HOOK_TEARDOWN: &str = r#"
(() => {
  if (!window.__workOpHookActive) return null;
  const st = window.__workOpState;
  const orig = window.__workOpOrig;
  document.createElementNS = orig.createElementNS;
  document.createElement = orig.createElement;
  document.createTextNode = orig.createTextNode;
  document.createDocumentFragment = orig.createDocumentFragment;
  Node.prototype.cloneNode = orig.cloneNode;
  Element.prototype.setAttribute = orig.setAttribute;
  Element.prototype.removeAttribute = orig.removeAttribute;
  Node.prototype.appendChild = orig.appendChild;
  Node.prototype.insertBefore = orig.insertBefore;
  Node.prototype.removeChild = orig.removeChild;
  if (orig.replaceChildren) Element.prototype.replaceChildren = orig.replaceChildren;
  if (orig.textDesc) Object.defineProperty(Node.prototype, 'textContent', orig.textDesc);
  if (orig.innerDesc) Object.defineProperty(Element.prototype, 'innerHTML', orig.innerDesc);
  Document.prototype.querySelector = orig.qs;
  Document.prototype.querySelectorAll = orig.qsa;
  Element.prototype.querySelector = orig.eqs;
  Element.prototype.querySelectorAll = orig.eqsa;
  document.getElementById = orig.gebi;
  EventTarget.prototype.addEventListener = orig.addEv;
  DOMTokenList.prototype.add = orig.clAdd;
  DOMTokenList.prototype.remove = orig.clRem;
  DOMTokenList.prototype.toggle = orig.clTog;
  CSSStyleDeclaration.prototype.setProperty = orig.cssSetProp;
  Element.prototype.getBoundingClientRect = orig.gbcr;
  Element.prototype.getClientRects = orig.gcr;
  if (orig.getBBox) SVGGraphicsElement.prototype.getBBox = orig.getBBox;
  window.requestAnimationFrame = orig.raf;
  const uw = window.__urtextAudit && window.__urtextAudit.urtextWasm;
  if (uw) { for (const k of Object.keys(orig.wasmFns)) uw[k] = orig.wasmFns[k]; }
  window.__workOpHookActive = false;
  return st;
})();
"#;


const JS_PLATFORM_HOOK_INSTALL: &str = r#"
(() => {
  if (window.__platWorkOpActive) return;
  window.__platWorkOpActive = true;
  const p = {
    c2dDraw: 0, c2dRead: 0, glDraw: 0, glState: 0, glBytes: 0, glStall: 0,
    gpuCmd: 0, gpuBytes: 0, gpuSync: 0, wasmRt: 0, atomics: 0, workerIpc: 0,
    audioOps: 0, midiOps: 0, serOps: 0, timerOps: 0, shadowOps: 0, obsOps: 0,
    evDispOps: 0, svgGeomOps: 0, cssomOps: 0, waapiOps: 0, reflowGetOps: 0,
    fontOps: 0, fetchOps: 0, rtNetOps: 0, streamOps: 0, storageOps: 0,
    idbOps: 0, cacheOps: 0, cryptoOps: 0, mediaOps: 0
  };
  const rest = [];
  const wrap = (obj, k, fn) => {
    if (!obj || typeof obj[k] !== 'function') return;
    const orig = obj[k];
    rest.push(() => { obj[k] = orig; });
    obj[k] = function(...a) { fn.apply(this, a); return orig.apply(this, a); };
  };
  const wrapGet = (proto, k, fn) => {
    if (!proto) return;
    const d = Object.getOwnPropertyDescriptor(proto, k);
    if (!d || !d.get || !d.configurable) return;
    rest.push(() => Object.defineProperty(proto, k, d));
    Object.defineProperty(proto, k, {
      configurable: true, enumerable: d.enumerable, set: d.set,
      get() { fn(); return d.get.call(this); }
    });
  };
  // Canvas 2D
  if (window.CanvasRenderingContext2D) {
    const P = CanvasRenderingContext2D.prototype;
    for (const k of ['fillRect','strokeRect','clearRect','fill','stroke','drawImage','fillText','strokeText','measureText','save','restore']) wrap(P, k, () => p.c2dDraw++);
    for (const k of ['getImageData','putImageData']) wrap(P, k, () => p.c2dRead++);
  }
  if (window.HTMLCanvasElement) {
    for (const k of ['toDataURL','toBlob']) wrap(HTMLCanvasElement.prototype, k, () => p.c2dRead++);
  }
  // WebGL / WebGL2
  for (const C of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    if (!C) continue;
    const P = C.prototype;
    for (const k of ['drawArrays','drawElements','drawArraysInstanced','drawElementsInstanced']) wrap(P, k, () => p.glDraw++);
    for (const k of ['useProgram','bindBuffer','bindTexture','bindVertexArray','compileShader','linkProgram']) wrap(P, k, () => p.glState++);
    wrap(P, 'bufferData', (...a) => { p.glState++; const d = a[1]; p.glBytes += (d && d.byteLength) ? d.byteLength : (typeof d === 'number' ? d : 0); });
    wrap(P, 'bufferSubData', (...a) => { p.glState++; const d = a[2]; p.glBytes += (d && d.byteLength) ? d.byteLength : 0; });
    for (const k of ['texImage2D','texSubImage2D']) wrap(P, k, () => p.glState++);
    for (const k of ['readPixels','finish','flush']) wrap(P, k, () => p.glStall++);
  }
  // WebGPU
  if (window.GPUDevice) {
    for (const k of ['createBuffer','createTexture','createRenderPipeline','createComputePipeline']) wrap(GPUDevice.prototype, k, () => p.gpuCmd++);
  }
  if (window.GPUQueue) {
    wrap(GPUQueue.prototype, 'submit', () => p.gpuCmd++);
    wrap(GPUQueue.prototype, 'writeBuffer', (...a) => { p.gpuCmd++; const d = a[2]; p.gpuBytes += (d && d.byteLength) ? d.byteLength : 0; });
    wrap(GPUQueue.prototype, 'onSubmittedWorkDone', () => p.gpuSync++);
  }
  if (window.GPURenderPassEncoder) { for (const k of ['draw','drawIndexed']) wrap(GPURenderPassEncoder.prototype, k, () => p.gpuCmd++); }
  if (window.GPUComputePassEncoder) wrap(GPUComputePassEncoder.prototype, 'dispatchWorkgroups', () => p.gpuCmd++);
  if (window.GPUBuffer) wrap(GPUBuffer.prototype, 'mapAsync', () => p.gpuSync++);
  // WASM Runtime & Atomics & Workers
  if (window.WebAssembly) {
    for (const k of ['compile','compileStreaming','instantiate','instantiateStreaming']) wrap(WebAssembly, k, () => p.wasmRt++);
    if (WebAssembly.Memory) wrap(WebAssembly.Memory.prototype, 'grow', () => p.wasmRt++);
  }
  if (window.Atomics) {
    for (const k of ['wait','waitAsync','notify','load','store','add','sub','compareExchange']) wrap(Atomics, k, () => p.atomics++);
  }
  if (window.Worker) wrap(Worker.prototype, 'postMessage', () => p.workerIpc++);
  if (window.MessagePort) wrap(MessagePort.prototype, 'postMessage', () => p.workerIpc++);
  if (window.BroadcastChannel) wrap(BroadcastChannel.prototype, 'postMessage', () => p.workerIpc++);
  // Audio & MIDI
  if (window.BaseAudioContext) {
    for (const k of ['createOscillator','createGain','createBiquadFilter','createBufferSource','decodeAudioData']) wrap(BaseAudioContext.prototype, k, () => p.audioOps++);
  }
  if (navigator && navigator.requestMIDIAccess) wrap(navigator, 'requestMIDIAccess', () => p.midiOps++);
  // Serialization & Timers
  wrap(JSON, 'parse', () => p.serOps++);
  wrap(JSON, 'stringify', () => p.serOps++);
  if (window.structuredClone) wrap(window, 'structuredClone', () => p.serOps++);
  if (window.TextEncoder) wrap(TextEncoder.prototype, 'encode', () => p.serOps++);
  if (window.TextDecoder) wrap(TextDecoder.prototype, 'decode', () => p.serOps++);
  wrap(window, 'setTimeout', () => p.timerOps++);
  wrap(window, 'setInterval', () => p.timerOps++);
  if (window.queueMicrotask) wrap(window, 'queueMicrotask', () => p.timerOps++);
  // Extended DOM / Observers / SVG Geom / CSSOM / WAAPI / Forced Reflow Getters / Fonts
  wrap(Element.prototype, 'attachShadow', () => p.shadowOps++);
  if (window.customElements) wrap(customElements, 'define', () => p.shadowOps++);
  if (window.DOMParser) wrap(DOMParser.prototype, 'parseFromString', () => p.shadowOps++);
  for (const O of [window.MutationObserver, window.ResizeObserver, window.IntersectionObserver, window.PerformanceObserver]) {
    if (O) wrap(O.prototype, 'observe', () => p.obsOps++);
  }
  wrap(EventTarget.prototype, 'dispatchEvent', () => p.evDispOps++);
  wrap(EventTarget.prototype, 'removeEventListener', () => p.evDispOps++);
  if (window.SVGGeometryElement) {
    for (const k of ['getTotalLength','getPointAtLength']) wrap(SVGGeometryElement.prototype, k, () => p.svgGeomOps++);
  }
  if (window.SVGTextContentElement) wrap(SVGTextContentElement.prototype, 'getComputedTextLength', () => p.svgGeomOps++);
  wrap(window, 'getComputedStyle', () => p.cssomOps++);
  wrap(window, 'matchMedia', () => p.cssomOps++);
  if (window.CSSStyleSheet) { for (const k of ['insertRule','deleteRule','replaceSync']) wrap(CSSStyleSheet.prototype, k, () => p.cssomOps++); }
  wrap(Element.prototype, 'animate', () => p.waapiOps++);
  if (window.HTMLElement) {
    for (const k of ['offsetWidth','offsetHeight']) wrapGet(HTMLElement.prototype, k, () => p.reflowGetOps++);
  }
  for (const k of ['clientWidth','clientHeight','scrollWidth','scrollHeight','scrollTop','scrollLeft']) wrapGet(Element.prototype, k, () => p.reflowGetOps++);
  if (window.FontFace) wrap(FontFace.prototype, 'load', () => p.fontOps++);
  // Network, Streams, Storage, IDB, Cache/OPFS, Crypto, Media/Codecs
  if (window.fetch) wrap(window, 'fetch', () => p.fetchOps++);
  if (window.XMLHttpRequest) wrap(XMLHttpRequest.prototype, 'send', () => p.fetchOps++);
  if (window.WebSocket) wrap(WebSocket.prototype, 'send', () => p.rtNetOps++);
  if (window.RTCPeerConnection) wrap(RTCPeerConnection.prototype, 'createDataChannel', () => p.rtNetOps++);
  if (window.ReadableStream) { for (const k of ['getReader','pipeTo','pipeThrough']) wrap(ReadableStream.prototype, k, () => p.streamOps++); }
  if (window.WritableStream) wrap(WritableStream.prototype, 'getWriter', () => p.streamOps++);
  if (window.Storage) { for (const k of ['getItem','setItem','removeItem']) wrap(Storage.prototype, k, () => p.storageOps++); }
  if (window.IDBFactory) wrap(IDBFactory.prototype, 'open', () => p.idbOps++);
  if (window.IDBDatabase) wrap(IDBDatabase.prototype, 'transaction', () => p.idbOps++);
  if (window.CacheStorage) { for (const k of ['open','match']) wrap(CacheStorage.prototype, k, () => p.cacheOps++); }
  if (window.StorageManager) wrap(StorageManager.prototype, 'getDirectory', () => p.cacheOps++);
  if (window.SubtleCrypto) { for (const k of ['digest','encrypt','decrypt','sign','verify']) wrap(SubtleCrypto.prototype, k, () => p.cryptoOps++); }
  if (window.crypto) wrap(window.crypto, 'getRandomValues', () => p.cryptoOps++);
  if (window.createImageBitmap) wrap(window, 'createImageBitmap', () => p.mediaOps++);
  if (window.HTMLMediaElement) wrap(HTMLMediaElement.prototype, 'play', () => p.mediaOps++);
  for (const C of [window.VideoEncoder, window.AudioEncoder]) { if (C) wrap(C.prototype, 'encode', () => p.mediaOps++); }
  for (const C of [window.VideoDecoder, window.AudioDecoder]) { if (C) wrap(C.prototype, 'decode', () => p.mediaOps++); }
  window.__platWorkOpState = p;
  window.__platWorkOpRestore = rest;
})();
"#;

const JS_PLATFORM_HOOK_TEARDOWN: &str = r#"
(() => {
  if (!window.__platWorkOpActive) return null;
  const p = window.__platWorkOpState;
  for (const fn of (window.__platWorkOpRestore || []).reverse()) { try { fn(); } catch (_) {} }
  window.__platWorkOpActive = false;
  return p;
})();
"#;

const JS_RIDGE_SAMPLES: &str = r#"
(() => {
  const A = window.__urtextAudit;
  const scenarios = A.ENGRAVER_LAB_SCENARIOS || [];
  const pickIdx = [0, 3, 12, 25, 42, 65, 88, 110, 135, 160, 180, Math.max(0, scenarios.length - 1)];
  const seen = new Set();
  const samples = [];
  const scratch = document.createElement('div');
  const _orig = document.createElementNS.bind(document);
  const _sa = Element.prototype.setAttribute;
  for (const idx of pickIdx) {
    const sc = scenarios[idx];
    if (!sc || seen.has(sc.id)) continue;
    seen.add(sc.id);
    const score = A.parseScoreDSL(sc.dsl, 0);
    let notes = 0, chords = 0, voices = 0;
    const measures = score.measureCount || 0;
    for (const v of [score.v1, score.v1b, score.v2, score.v2b, score.v3, score.v4]) {
      if (!v || !v.measures) continue;
      voices++;
      for (const m of v.measures) {
        for (const ev of (m || [])) {
          if (!ev || ev.isRest) continue;
          const np = Array.isArray(ev.pitches) ? ev.pitches.length : (Array.isArray(ev.notes) ? ev.notes.length : 1);
          notes += np;
          if (np > 1) chords++;
        }
      }
    }
    let ops = 0, attrs = 0;
    document.createElementNS = (ns, tag) => { ops++; return _orig(ns, tag); };
    Element.prototype.setAttribute = function(k, v) { attrs++; return _sa.call(this, k, v); };
    A.engraver.engrave(score, { targetContainer: scratch, viewportWidth: 768 });
    document.createElementNS = _orig;
    Element.prototype.setAttribute = _sa;
    samples.push({ x: [1, notes, chords, measures, voices], dom_ops: ops, attr_ops: attrs });
  }
  return samples;
})()
"#;

struct ChromeGuard {
    child: Child,
    profile_dir: PathBuf,
}

impl Drop for ChromeGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.profile_dir);
    }
}

fn find_chrome_binary() -> Result<String, String> {
    for cand in [
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ] {
        if Path::new(cand).exists() {
            return Ok(cand.to_owned());
        }
    }
    Err("No headless Chrome/Chromium binary found in /usr/bin".into())
}

fn http_get_json_list(port: u16) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            use std::fmt::Write as _;
        let mut req = String::with_capacity(80);
        let _ = write!(req, "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
            if stream.write_all(req.as_bytes()).is_ok() {
                let mut buf = Vec::with_capacity(4096);
                let mut tmp = [0u8; 2048];
                let mut header_end: Option<usize> = None;
                let mut content_len: Option<usize> = None;
                loop {
                    match stream.read(&mut tmp) {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&tmp[..n]);
                            if header_end.is_none() {
                                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                    header_end = Some(pos + 4);
                                    let hdr = String::from_utf8_lossy(&buf[..pos]);
                                    for line in hdr.lines() {
                                        if let Some((k, v)) = line.split_once(':') {
                                            if k.eq_ignore_ascii_case("content-length") {
                                                content_len = v.trim().parse::<usize>().ok();
                                            }
                                        }
                                    }
                                }
                            }
                            if let (Some(he), Some(cl)) = (header_end, content_len) {
                                if buf.len() >= he + cl {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                if let Some(he) = header_end {
                    let body_bytes = if let Some(cl) = content_len {
                        &buf[he..(he + cl).min(buf.len())]
                    } else {
                        &buf[he..]
                    };
                    let body = String::from_utf8_lossy(body_bytes);
                    {
                        if let Ok(JsonVal::Arr(tabs)) = parse_json(body.trim()) {
                            for t in tabs {
                                if t.get("type").and_then(|v| v.as_str()) == Some("page") {
                                    if let Some(ws) =
                                        t.get("webSocketDebuggerUrl").and_then(|v| v.as_str())
                                    {
                                        return Ok(ws.to_owned());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    Err(format!("Timed out waiting for CDP /json/list on port {port}"))
}

fn metrics_map(cdp: &mut WsCdpClient) -> Result<BTreeMap<String, f64>, String> {
    let res = cdp.call("Performance.getMetrics", "{}")?;
    let mut map = BTreeMap::new();
    if let Some(arr) = res.get("metrics").and_then(|v| v.as_arr()) {
        for m in arr {
            if let (Some(k), Some(v)) = (
                m.get("name").and_then(|x| x.as_str()),
                m.get("value").and_then(|x| x.as_f64()),
            ) {
                map.insert(k.to_owned(), v);
            }
        }
    }
    Ok(map)
}

fn count_trace_events(events: &[JsonVal]) -> BTreeMap<&'static str, u64> {
    let names = [
        "ScheduleStyleRecalculation",
        "PrePaint",
        "Paint",
        "Commit",
        "CompositeLayers",
        "RasterTask",
        "MinorGC",
        "MajorGC",
    ];
    let mut out: BTreeMap<&'static str, u64> = names.iter().map(|&n| (n, 0)).collect();
    for ev in events {
        let ph = ev.get("ph").and_then(|v| v.as_str()).unwrap_or("");
        if matches!(ph, "B" | "E" | "M") {
            continue;
        }
        if let Some(name) = ev.get("name").and_then(|v| v.as_str()) {
            if let Some(slot) = out.get_mut(name) {
                *slot += 1;
            }
        }
    }
    out
}

pub struct CdpProfileReport {
    pub passed: u64,
    pub total: u64,
    pub elapsed_ms: f64,
    pub browser_work_op: BrowserWorkOp,
    pub platform_work_op: PlatformWorkOp,
    pub css_rules_used: u64,
    pub layout_objects_delta: i64,
    pub layer_tree_layers: u64,
    pub skia_top: Vec<(String, u64)>,
    pub ridge_dom: Option<RidgeFit>,
    pub ridge_attr: Option<RidgeFit>,
}

pub fn run_cdp_workop_profile(
    html_path: &Path,
    port: u16,
    live_probe: bool,
    calibrate_model: bool,
) -> Result<CdpProfileReport, String> {
    let chrome = find_chrome_binary()?;
    let abs_html = fs::canonicalize(html_path)
        .map_err(|e| format!("Failed to resolve {}: {e}", html_path.display()))?;
    let wasm_path = abs_html.with_file_name("urtext_engine.wasm");
    let (wasm_op, wasm_bytes_len) = if let Ok(wb) = fs::read(&wasm_path) {
        (analyze_wasm_work_op(&wb).unwrap_or_default(), wb.len() as u64)
    } else {
        (Default::default(), 0)
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let profile_dir = std::env::temp_dir().join(format!("rattle_cdp_workop_{port}_{nonce}"));
    fs::create_dir_all(&profile_dir).map_err(|e| format!("mkdir temp profile failed: {e}"))?;

    let url = format!("file://{}", abs_html.display());
    let child = Command::new(&chrome)
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--allow-file-access-from-files",
            &format!("--remote-debugging-port={port}"),
            &format!("--user-data-dir={}", profile_dir.display()),
            &url,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn Chrome: {e}"))?;
    let _guard = ChromeGuard { child, profile_dir };

    let ws_url = http_get_json_list(port)?;
    let ws_path = ws_url
        .split_once(&format!("127.0.0.1:{port}"))
        .map(|(_, p)| p)
        .ok_or_else(|| format!("unexpected ws url: {ws_url}"))?;
    let mut cdp = WsCdpClient::connect("127.0.0.1", port, ws_path)?;

    for dom in [
        "Runtime.enable",
        "Performance.enable",
        "Profiler.enable",
        "HeapProfiler.enable",
        "DOM.enable",
        "CSS.enable",
        "LayerTree.enable",
    ] {
        let _ = cdp.call(dom, "{}")?;
    }

    // Wait for __urtextAudit
    let wait_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < wait_deadline {
        if cdp
            .eval_js(
                "Boolean(window.__urtextAudit && typeof window.__urtextAudit.runEngraverAudit === 'function')",
                false,
            )?
            .as_bool()
            == Some(true)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    // ---- Phase A: Detached 1818/1818 Audit ----
    let _ = cdp.call(
        "Profiler.startPreciseCoverage",
        "{\"callCount\":true,\"detailed\":false}",
    )?;
    let _ = cdp.call("HeapProfiler.startSampling", "{\"samplingInterval\":32768}")?;
    cdp.start_tracing("devtools.timeline,v8.execute,v8.wasm,disabled-by-default-v8.gc,disabled-by-default-v8.ic_stats")?;

    let heap_pre = cdp.call("Runtime.getHeapUsage", "{}")?;
    let pre = metrics_map(&mut cdp)?;
    let _ = cdp.eval_js(JS_HOOK_INSTALL, false)?;
    let _ = cdp.eval_js(JS_PLATFORM_HOOK_INSTALL, false)?;
    let audit_val = cdp.eval_js(
        "(() => { const r = window.__urtextAudit.runEngraverAudit(); return { passed: r.passedRuns, total: r.totalRuns, elapsedMs: r.elapsedMs }; })()",
        false,
    )?;
    let plat_a = cdp.eval_js(JS_PLATFORM_HOOK_TEARDOWN, false)?;
    let hook_a = cdp.eval_js(JS_HOOK_TEARDOWN, false)?;
    let post = metrics_map(&mut cdp)?;
    let heap_post = cdp.call("Runtime.getHeapUsage", "{}")?;
    let trace_a = count_trace_events(&cdp.end_tracing(10)?);
    let cov_a = cdp.call("Profiler.takePreciseCoverage", "{}")?;
    let _ = cdp.call("Profiler.stopPreciseCoverage", "{}")?;
    let samp_a = cdp.call("HeapProfiler.stopSampling", "{}")?;

    let passed = audit_val.get("passed").and_then(|v| v.as_u64()).unwrap_or(0);
    let total = audit_val.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
    let elapsed_ms = audit_val
        .get("elapsedMs")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let mut js_func_calls = 0u64;
    if let Some(scripts) = cov_a.get("result").and_then(|v| v.as_arr()) {
        for sc in scripts {
            if let Some(fns) = sc.get("functions").and_then(|v| v.as_arr()) {
                for f in fns {
                    if let Some(r0) = f.get("ranges").and_then(|v| v.as_arr()).and_then(|a| a.first())
                    {
                        js_func_calls += r0.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                    }
                }
            }
        }
    }
    let mut js_sampled_bytes = 0u64;
    if let Some(samps) = samp_a
        .get("profile")
        .and_then(|p| p.get("samples"))
        .and_then(|v| v.as_arr())
    {
        for s in samps {
            js_sampled_bytes += s.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        }
    }

    let heap_delta = (post.get("JSHeapUsedSize").copied().unwrap_or(0.0)
        - pre.get("JSHeapUsedSize").copied().unwrap_or(0.0))
    .max(0.0) as u64;
    let backing_delta = (heap_post
        .get("backingStorageSize")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        - heap_pre
            .get("backingStorageSize")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0))
    .max(0.0) as u64;
    let nodes_delta = (post.get("Nodes").copied().unwrap_or(0.0)
        - pre.get("Nodes").copied().unwrap_or(0.0))
    .max(0.0) as u64;

    // ---- Phase B: Live Mounted Render into #pages-container (L3-L6 + Skia) ----
    let mut css_recalc_ops = (post.get("RecalcStyleCount").copied().unwrap_or(0.0)
        - pre.get("RecalcStyleCount").copied().unwrap_or(0.0))
    .max(0.0) as u64;
    let mut css_style_ops = hook_a.get("cssStyleOps").and_then(|v| v.as_u64()).unwrap_or(0);
    let mut layout_count = (post.get("LayoutCount").copied().unwrap_or(0.0)
        - pre.get("LayoutCount").copied().unwrap_or(0.0))
    .max(0.0) as u64;
    let mut paint_ops = trace_a["PrePaint"] + trace_a["Paint"];
    let mut skia_command_ops = 0u64;
    let mut compositor_commit_ops = 0u64;
    let mut raster_task_ops = 0u64;
    let mut css_rules_used = 0u64;
    let mut layout_objects_delta = 0i64;
    let mut layer_tree_layers = 0u64;
    let mut skia_hist: BTreeMap<String, u64> = BTreeMap::new();

    if live_probe {
        let _ = cdp.call("CSS.startRuleUsageTracking", "{}")?;
        cdp.start_tracing("devtools.timeline,blink,cc,v8.wasm,disabled-by-default-v8.gc,disabled-by-default-v8.ic_stats")?;
        let pre_b = metrics_map(&mut cdp)?;
        let _ = cdp.eval_js(JS_HOOK_INSTALL, false)?;
        let _ = cdp.eval_js(
            "new Promise(resolve => { const btn = document.getElementById('btn-dsl-apply'); if (btn) btn.click(); const pc = document.getElementById('pages-container'); if (pc) void pc.getBoundingClientRect(); setTimeout(() => resolve(true), 180); })",
            true,
        )?;
        let hook_b = cdp.eval_js(JS_HOOK_TEARDOWN, false)?;
        let post_b = metrics_map(&mut cdp)?;
        let trace_b = count_trace_events(&cdp.end_tracing(10)?);
        let css_usage = cdp.call("CSS.stopRuleUsageTracking", "{}")?;
        if let Some(arr) = css_usage.get("ruleUsage").and_then(|v| v.as_arr()) {
            css_rules_used = arr
                .iter()
                .filter(|r| r.get("used").and_then(|v| v.as_bool()) == Some(true))
                .count() as u64;
        }
        css_recalc_ops = (post_b.get("RecalcStyleCount").copied().unwrap_or(0.0)
            - pre_b.get("RecalcStyleCount").copied().unwrap_or(0.0))
        .max(0.0) as u64;
        css_style_ops = hook_b.get("cssStyleOps").and_then(|v| v.as_u64()).unwrap_or(0)
            + trace_b["ScheduleStyleRecalculation"];
        layout_count = (post_b.get("LayoutCount").copied().unwrap_or(0.0)
            - pre_b.get("LayoutCount").copied().unwrap_or(0.0))
        .max(0.0) as u64;
        layout_objects_delta = (post_b.get("LayoutObjects").copied().unwrap_or(0.0)
            - pre_b.get("LayoutObjects").copied().unwrap_or(0.0)) as i64;
        paint_ops = trace_b["PrePaint"] + trace_b["Paint"];
        compositor_commit_ops = trace_b["Commit"] + trace_b["CompositeLayers"];
        raster_task_ops = trace_b["RasterTask"];
        let layers = std::mem::take(&mut cdp.latest_layers);
        layer_tree_layers = layers.len() as u64;
        let mut snap_params = String::new();
        let mut log_params = String::new();
        for layer in &layers {
            if layer.get("drawsContent").and_then(|v| v.as_bool()) != Some(true) {
                continue;
            }
            let Some(lid) = layer.get("layerId").and_then(|v| v.as_str()) else {
                continue;
            };
            snap_params.clear();
            snap_params.push_str("{\"layerId\":");
            push_json_escape(&mut snap_params, lid);
            snap_params.push('}');
            if let Ok(snap) = cdp.call("LayerTree.makeSnapshot", &snap_params) {
                if let Some(sid) = snap.get("snapshotId").and_then(|v| v.as_str()) {
                    log_params.clear();
                    log_params.push_str("{\"snapshotId\":");
                    push_json_escape(&mut log_params, sid);
                    log_params.push('}');
                    if let Ok(log) = cdp.call("LayerTree.snapshotCommandLog", &log_params) {
                        if let Some(cmds) = log.get("commandLog").and_then(|v| v.as_arr()) {
                            skia_command_ops += cmds.len() as u64;
                            for c in cmds {
                                let m = c
                                    .get("method")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("unknown");
                                if let Some(cnt) = skia_hist.get_mut(m) {
                                    *cnt += 1;
                                } else {
                                    skia_hist.insert(m.to_owned(), 1);
                                }
                            }
                        }
                    }
                    let _ = cdp.call("LayerTree.releaseSnapshot", &log_params);
                }
            }
        }
    }

    // ---- Tier-1 Pure-Rust Weighted Ridge Calibration ----
    let mut ridge_dom = None;
    let mut ridge_attr = None;
    if calibrate_model {
        if let Ok(JsonVal::Arr(samples)) = cdp.eval_js(JS_RIDGE_SAMPLES, false) {
            let mut xs = Vec::new();
            let mut y_dom = Vec::new();
            let mut y_attr = Vec::new();
            for s in samples {
                if let (Some(xarr), Some(d), Some(a)) = (
                    s.get("x").and_then(|v| v.as_arr()),
                    s.get("dom_ops").and_then(|v| v.as_f64()),
                    s.get("attr_ops").and_then(|v| v.as_f64()),
                ) {
                    let row: Vec<f64> = xarr.iter().filter_map(|v| v.as_f64()).collect();
                    if row.len() == 5 {
                        xs.push(row);
                        y_dom.push(d);
                        y_attr.push(a);
                    }
                }
            }
            if xs.len() >= 6 {
                ridge_dom = fit_ridge_loocv(&xs, &y_dom);
                ridge_attr = fit_ridge_loocv(&xs, &y_attr);
            }
        }
    }

    let mut skia_top: Vec<(String, u64)> = skia_hist.into_iter().collect();
    skia_top.sort_by(|a, b| b.1.cmp(&a.1));
    skia_top.truncate(8);

    let browser_work_op = BrowserWorkOp {
        wasm_branches: wasm_op.branches,
        wasm_mem_ops: wasm_op.mem_ops,
        wasm_int_divs: wasm_op.int_divs,
        wasm_fp_ops: wasm_op.fp_ops,
        wasm_fp_trans: wasm_op.fp_trans,
        wasm_calls: hook_a.get("wasmCalls").and_then(|v| v.as_u64()).unwrap_or(0),
        wasm_alloc_ops: wasm_op.alloc_ops,
        wasm_alloc_bytes: wasm_bytes_len,
        js_func_calls,
        js_alloc_bytes: heap_delta.max(js_sampled_bytes),
        js_gc_minor_ops: trace_a["MinorGC"],
        js_gc_major_ops: trace_a["MajorGC"],
        js_backing_bytes: backing_delta,
        raf_ops: hook_a.get("rafOps").and_then(|v| v.as_u64()).unwrap_or(0),
        svg_alloc_ops: hook_a.get("svgAlloc").and_then(|v| v.as_u64()).unwrap_or(0),
        html_alloc_ops: hook_a.get("htmlAlloc").and_then(|v| v.as_u64()).unwrap_or(0),
        node_other_ops: hook_a.get("nodeOther").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_attr_ops: hook_a.get("attrOps").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_attr_bytes: hook_a.get("attrBytes").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_tree_ops: hook_a.get("treeOps").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_text_ops: hook_a.get("textOps").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_query_ops: hook_a.get("queryOps").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_listener_ops: hook_a.get("listenerOps").and_then(|v| v.as_u64()).unwrap_or(0),
        dom_nodes_live: nodes_delta,
        css_recalc_ops,
        css_style_ops,
        layout_forced_sync_ops: hook_a
            .get("forcedLayoutOps")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        layout_count,
        paint_ops,
        skia_command_ops,
        compositor_commit_ops,
        raster_task_ops,
    };


    let g = |k: &str| plat_a.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
    let platform_work_op = PlatformWorkOp {
        canvas2d_draw_ops: g("c2dDraw"),
        canvas2d_readback_ops: g("c2dRead"),
        webgl_draw_ops: g("glDraw"),
        webgl_state_ops: g("glState"),
        webgl_upload_bytes: g("glBytes"),
        webgl_stall_ops: g("glStall"),
        webgpu_cmd_ops: g("gpuCmd"),
        webgpu_upload_bytes: g("gpuBytes"),
        webgpu_sync_ops: g("gpuSync"),
        wasm_runtime_ops: g("wasmRt"),
        atomics_ops: g("atomics"),
        worker_ipc_ops: g("workerIpc"),
        audio_node_ops: g("audioOps"),
        midi_ops: g("midiOps"),
        serialization_ops: g("serOps"),
        timer_and_microtask_ops: g("timerOps"),
        shadow_and_custom_el_ops: g("shadowOps"),
        observer_ops: g("obsOps"),
        event_dispatch_ops: g("evDispOps"),
        svg_geom_read_ops: g("svgGeomOps"),
        cssom_sheet_ops: g("cssomOps"),
        waapi_animation_ops: g("waapiOps"),
        reflow_getter_ops: g("reflowGetOps"),
        font_load_ops: g("fontOps"),
        fetch_and_xhr_ops: g("fetchOps"),
        realtime_net_ops: g("rtNetOps"),
        stream_ops: g("streamOps"),
        web_storage_sync_ops: g("storageOps"),
        indexeddb_ops: g("idbOps"),
        cache_and_opfs_ops: g("cacheOps"),
        crypto_ops: g("cryptoOps"),
        media_codec_ops: g("mediaOps"),
    };

    Ok(CdpProfileReport {
        passed,
        total,
        elapsed_ms,
        browser_work_op,
        platform_work_op,
        css_rules_used,
        layout_objects_delta,
        layer_tree_layers,
        skia_top,
        ridge_dom,
        ridge_attr,
    })
}
