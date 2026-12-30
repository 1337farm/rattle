//! Minimal strict JSON parser and serializer (zero external dependencies).

use crate::error::{Error, Result};
use std::collections::BTreeMap;

const MAX_JSON_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Uint(u) => Some(*u),
            Self::Int(i) if *i >= 0 => Some(*i as u64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Self::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Self::Obj(o) => Some(o),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        self.as_obj()?.get(key)
    }

    pub fn to_json_string(&self) -> String {
        let mut out = String::new();
        self.write_to(&mut out);
        out
    }

    fn write_to(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(true) => out.push_str("true"),
            Self::Bool(false) => out.push_str("false"),
            Self::Int(i) => out.push_str(&i.to_string()),
            Self::Uint(u) => out.push_str(&u.to_string()),
            Self::Str(s) => write_escaped_string(s, out),
            Self::Arr(items) => {
                out.push('[');
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        out.push(',');
                    }
                    item.write_to(out);
                }
                out.push(']');
            }
            Self::Obj(map) => {
                out.push('{');
                for (idx, (k, v)) in map.iter().enumerate() {
                    if idx > 0 {
                        out.push(',');
                    }
                    write_escaped_string(k, out);
                    out.push(':');
                    v.write_to(out);
                }
                out.push('}');
            }
        }
    }
}

pub fn write_escaped_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn parse_json(input: &str) -> Result<Json> {
    let mut p = Parser {
        bytes: input.as_bytes(),
        pos: 0,
        depth: 0,
    };
    let val = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(Error::Config(format!(
            "trailing JSON bytes at offset {}",
            p.pos
        )));
    }
    Ok(val)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json> {
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.expect_lit(b"null", Json::Null),
            Some(b't') => self.expect_lit(b"true", Json::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", Json::Bool(false)),
            Some(b'"') => self.parse_string().map(Json::Str),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(b) => Err(Error::Config(format!(
                "unexpected JSON byte '{}' at offset {}",
                b as char, self.pos
            ))),
            None => Err(Error::Config("unexpected end of JSON".to_string())),
        }
    }

    fn expect_lit(&mut self, lit: &[u8], val: Json) -> Result<Json> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(Error::Config(format!(
                "invalid JSON literal at offset {}",
                self.pos
            )))
        }
    }

    fn parse_hex4(&mut self) -> Result<u32> {
        if self.pos + 4 > self.bytes.len() {
            return Err(Error::Config("short \\u escape".to_string()));
        }
        let slice = &self.bytes[self.pos..self.pos + 4];
        if !slice.iter().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Config("invalid \\u hex".to_string()));
        }
        let hex = std::str::from_utf8(slice)
            .map_err(|_| Error::Config("invalid \\u escape".to_string()))?;
        let code = u32::from_str_radix(hex, 16)
            .map_err(|_| Error::Config("invalid \\u hex".to_string()))?;
        self.pos += 4;
        Ok(code)
    }

    fn parse_string(&mut self) -> Result<String> {
        self.pos += 1; // opening '"'
        let mut s = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(s),
                b'\\' => {
                    let esc = self
                        .peek()
                        .ok_or_else(|| Error::Config("unterminated JSON escape".to_string()))?;
                    self.pos += 1;
                    match esc {
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        b'/' => s.push('/'),
                        b'b' => s.push('\u{0008}'),
                        b'f' => s.push('\u{000c}'),
                        b'n' => s.push('\n'),
                        b'r' => s.push('\r'),
                        b't' => s.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&code) {
                                if self.pos + 2 > self.bytes.len()
                                    || &self.bytes[self.pos..self.pos + 2] != b"\\u"
                                {
                                    return Err(Error::Config(
                                        "unpaired high surrogate in JSON string".to_string(),
                                    ));
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(Error::Config(
                                        "invalid low surrogate value in JSON string".to_string(),
                                    ));
                                }
                                let combined =
                                    0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                char::from_u32(combined).ok_or_else(|| {
                                    Error::Config("invalid scalar value".to_string())
                                })?
                            } else {
                                char::from_u32(code).ok_or_else(|| {
                                    Error::Config("invalid scalar value".to_string())
                                })?
                            };
                            s.push(ch);
                        }
                        _ => {
                            return Err(Error::Config(format!(
                                "unknown JSON escape '\\{}'",
                                esc as char
                            )))
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(Error::Config("unescaped control char in JSON".to_string()));
                }
                _ => {
                    // Decode a single UTF-8 char starting at self.pos - 1 in O(1)
                    let start = self.pos - 1;
                    let width = match b {
                        0x00..=0x7F => 1,
                        0xC2..=0xDF => 2,
                        0xE0..=0xEF => 3,
                        0xF0..=0xF4 => 4,
                        _ => return Err(Error::Config("invalid UTF-8 lead byte".to_string())),
                    };
                    if start + width > self.bytes.len() {
                        return Err(Error::Config("truncated UTF-8 in JSON string".to_string()));
                    }
                    let seq = std::str::from_utf8(&self.bytes[start..start + width])
                        .map_err(|_| Error::Config("invalid UTF-8 in JSON string".to_string()))?;
                    let ch = seq
                        .chars()
                        .next()
                        .ok_or_else(|| Error::Config("empty UTF-8 slice".to_string()))?;
                    s.push(ch);
                    self.pos += width - 1;
                }
            }
        }
        Err(Error::Config("unterminated JSON string".to_string()))
    }

    fn parse_number(&mut self) -> Result<Json> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let digits = &self.bytes[digits_start..self.pos];
        if digits.is_empty() {
            return Err(Error::Config("invalid JSON number".to_string()));
        }
        if digits.len() > 1 && digits[0] == b'0' {
            return Err(Error::Config("leading zero in JSON number".to_string()));
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| Error::Config("invalid number".to_string()))?;
        if s.starts_with('-') {
            let v: i64 = s
                .parse()
                .map_err(|_| Error::Config(format!("invalid JSON int `{s}`")))?;
            Ok(Json::Int(v))
        } else {
            let v: u64 = s
                .parse()
                .map_err(|_| Error::Config(format!("invalid JSON uint `{s}`")))?;
            Ok(Json::Uint(v))
        }
    }

    fn parse_array(&mut self) -> Result<Json> {
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            return Err(Error::Config("JSON nesting depth exceeded".to_string()));
        }
        self.pos += 1;
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Json::Arr(arr));
        }
        loop {
            arr.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(Json::Arr(arr));
                }
                _ => return Err(Error::Config("expected ',' or ']' in JSON array".to_string())),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json> {
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            return Err(Error::Config("JSON nesting depth exceeded".to_string()));
        }
        self.pos += 1;
        let mut obj = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Json::Obj(obj));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(Error::Config("expected JSON object key string".to_string()));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(Error::Config("expected ':' after JSON key".to_string()));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            if obj.contains_key(&key) {
                return Err(Error::Config(format!("duplicate JSON key `{key}`")));
            }
            obj.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(Json::Obj(obj));
                }
                _ => return Err(Error::Config("expected ',' or '}' in JSON object".to_string())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let raw = r#"{"schema_version":1,"target_triple":"wasm32-unknown-unknown","axioms":[],"proof_holes":null,"ok":true}"#;
        let parsed = parse_json(raw).expect("parse ok");
        assert_eq!(parsed.get("schema_version").and_then(Json::as_u64), Some(1));
        assert_eq!(
            parsed.get("target_triple").and_then(Json::as_str),
            Some("wasm32-unknown-unknown")
        );
        assert!(parsed.get("proof_holes").is_some_and(Json::is_null));
        assert_eq!(parsed.get("ok").and_then(Json::as_bool), Some(true));
        let re = parsed.to_json_string();
        assert_eq!(parse_json(&re).expect("reparse ok"), parsed);
    }
}
