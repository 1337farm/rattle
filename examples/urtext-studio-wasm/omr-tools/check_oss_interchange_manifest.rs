// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust validator for web/oss_interchange_manifest.json.
// Enforces schema version, pinned commits, zero wildcards, zero duplicates, and exact totals.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::process;

#[allow(dead_code)]
#[derive(Debug, Clone)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n) if *n >= 0.0 => Some(*n as u64),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self { bytes: s.as_bytes(), i: 0 }
    }
    fn skip_ws(&mut self) {
        while self.i < self.bytes.len() && matches!(self.bytes[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }
    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        if self.i >= self.bytes.len() {
            return Err("unexpected EOF".into());
        }
        match self.bytes[self.i] {
            b'"' => Ok(Json::Str(self.parse_str()?)),
            b'{' => {
                self.i += 1;
                let mut entries = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(entries));
                }
                loop {
                    self.skip_ws();
                    let k = self.parse_str()?;
                    self.skip_ws();
                    self.expect(b':')?;
                    let v = self.parse_value()?;
                    entries.push((k, v));
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => { self.i += 1; break; }
                        _ => return Err("expected ',' or '}'".into()),
                    }
                }
                Ok(Json::Obj(entries))
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => { self.i += 1; break; }
                        _ => return Err("expected ',' or ']'".into()),
                    }
                }
                Ok(Json::Arr(items))
            }
            b't' => { self.expect_lit(b"true")?; Ok(Json::Bool(true)) }
            b'f' => { self.expect_lit(b"false")?; Ok(Json::Bool(false)) }
            b'n' => { self.expect_lit(b"null")?; Ok(Json::Null) }
            b'-' | b'0'..=b'9' => {
                let start = self.i;
                while self.i < self.bytes.len() && matches!(self.bytes[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                let s = std::str::from_utf8(&self.bytes[start..self.i]).map_err(|_| "bad utf8")?;
                Ok(Json::Num(s.parse::<f64>().map_err(|_| format!("bad number {s}"))?))
            }
            other => Err(format!("unexpected byte {}", other as char)),
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.i).copied()
    }
    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) { self.i += 1; Ok(()) } else { Err(format!("expected {}", b as char)) }
    }
    fn expect_lit(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes[self.i..].starts_with(lit) { self.i += lit.len(); Ok(()) } else { Err("bad literal".into()) }
    }
    fn parse_str(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.i < self.bytes.len() {
            let b = self.bytes[self.i];
            self.i += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.i >= self.bytes.len() { return Err("truncated escape".into()); }
                    let esc = self.bytes[self.i];
                    self.i += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' if self.i + 4 <= self.bytes.len() => {
                            let hex = std::str::from_utf8(&self.bytes[self.i..self.i + 4]).map_err(|_| "bad u escape")?;
                            self.i += 4;
                            if let Ok(code) = u32::from_str_radix(hex, 16) {
                                if let Some(ch) = char::from_u32(code) { out.push(ch); }
                            }
                        }
                        _ => out.push(esc as char),
                    }
                }
                _ => out.push(b as char),
            }
        }
        Err("unterminated string".into())
    }
}

pub fn validate_manifest(text: &str) -> Result<(u64, Vec<String>), String> {
    let data = Parser::new(text).parse_value()?;
    let mut errors = Vec::new();
    let schema = data.get("schema").and_then(|v| v.as_str()).unwrap_or("");
    if schema != "urtext.oss_interchange_manifest.v1" {
        errors.push(format!("unexpected schema {schema}"));
    }
    let mut grand_total: u64 = 0;
    if let Some(Json::Obj(sources)) = data.get("sources") {
        for (name, src) in sources {
            let has_commit = src.get("commit").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
            let has_repo = src.get("repo").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
            if !has_commit || !has_repo {
                errors.push(format!("{name}: missing repo or pinned commit"));
            }
            for kind in ["musicxml", "mei"] {
                if let Some(paths) = src.get(kind).and_then(|v| v.as_arr()) {
                    let mut seen = BTreeSet::new();
                    for item in paths {
                        let p = item.as_str().unwrap_or("");
                        if p.is_empty() || p.chars().any(|c| matches!(c, '*' | '?' | '[' | ']')) {
                            errors.push(format!("{name}.{kind}: invalid/wildcard path '{p}'"));
                        }
                        if !seen.insert(p.to_string()) {
                            errors.push(format!("{name}.{kind}: duplicate path '{p}'"));
                        }
                    }
                    grand_total += paths.len() as u64;
                }
            }
        }
    }
    let expected = data.get("totals").and_then(|t| t.get("grand_total")).and_then(|v| v.as_u64()).unwrap_or(0);
    if grand_total != expected {
        errors.push(format!("totals.grand_total mismatch: declared={expected} actual={grand_total}"));
    }
    Ok((grand_total, errors))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = if args.len() == 2 && args[0] == "--manifest" {
        args[1].clone()
    } else {
        "examples/urtext-studio-wasm/web/oss_interchange_manifest.json".to_string()
    };
    let text = fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("failed to read {path}: {e}");
        process::exit(1);
    });
    let (total, errors) = validate_manifest(&text).unwrap_or_else(|e| {
        eprintln!("parse error: {e}");
        process::exit(1);
    });
    if !errors.is_empty() {
        for e in errors.iter().take(20) {
            eprintln!("FAIL: {e}");
        }
        process::exit(1);
    }
    println!("OSS_INTERCHANGE_MANIFEST_RS_OK: {total} exact paths | 0 wildcards | 0 duplicates");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wildcards_and_duplicates() {
        let bad = r#"{
          "schema": "urtext.oss_interchange_manifest.v1",
          "sources": {
            "ms": { "repo": "https://x", "commit": "abc", "musicxml": ["a/*.xml", "dup.xml", "dup.xml"], "mei": [] }
          },
          "totals": { "grand_total": 2 }
        }"#;
        let (_, errs) = validate_manifest(bad).unwrap();
        assert!(errs.iter().any(|e| e.contains("wildcard")));
        assert!(errs.iter().any(|e| e.contains("duplicate")));
        assert!(errs.iter().any(|e| e.contains("mismatch")));
    }

    #[test]
    fn accepts_valid_manifest() {
        let ok = r#"{
          "schema": "urtext.oss_interchange_manifest.v1",
          "sources": {
            "ms": { "repo": "https://x", "commit": "abc", "musicxml": ["a.xml"], "mei": ["b.mei"] }
          },
          "totals": { "grand_total": 2 }
        }"#;
        let (total, errs) = validate_manifest(ok).unwrap();
        assert_eq!(total, 2);
        assert!(errs.is_empty());
    }
}
