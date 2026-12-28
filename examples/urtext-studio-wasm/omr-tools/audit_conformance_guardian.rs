// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust replacement for `audit_conformance_guardian.py`
// (`--strict-json` and `--manifest-jsonl` census gates).
// Compiles cleanly with bare `rustc --edition 2021 -O -D warnings`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::process;

const STRESS_BUCKETS: [&str; 9] = [
    "rhythm_dots_tuplets",
    "clefs_keys_accidentals",
    "extreme_meter_changes",
    "adversarial_stems_polyphony",
    "ornaments_dynamics",
    "lyrics_tempo_repeats",
    "grand_staff_piano",
    "satb_choir_bracket",
    "trio_organ_mixed",
];

#[derive(Debug, Clone, PartialEq)]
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
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self { bytes: s.as_bytes(), pos: 0 }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_obj(),
            Some(b'[') => self.parse_arr(),
            Some(b'"') => self.parse_str().map(Json::Str),
            Some(b't') => self.expect_lit(b"true", Json::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", Json::Bool(false)),
            Some(b'n') => self.expect_lit(b"null", Json::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_num(),
            Some(c) => Err(format!("Unexpected byte 0x{:02x} at {}", c, self.pos)),
            None => Err("Unexpected EOF".to_string()),
        }
    }

    fn expect_lit(&mut self, lit: &[u8], val: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("Invalid literal at {}", self.pos))
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("Truncated \\uXXXX escape".to_string());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|e| e.to_string())?;
        self.pos += 4;
        u32::from_str_radix(s, 16).map_err(|e| e.to_string())
    }

    fn parse_str(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("Expected '\"' at {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = *self.bytes.get(self.pos).ok_or("Truncated escape")?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let cp = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&cp)
                            && self.pos + 2 <= self.bytes.len()
                            && self.bytes[self.pos] == b'\\'
                            && self.bytes[self.pos + 1] == b'u'
                        {
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            let full = 0x10000 + (((cp - 0xD800) << 10) | (low - 0xDC00));
                            if let Some(ch) = char::from_u32(full) {
                                out.push(ch);
                            }
                        } else if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        }
                    }
                    _ => return Err(format!("Bad escape '\\{}' at {}", esc as char, self.pos)),
                }
            } else if b < 0x80 {
                out.push(b as char);
            } else {
                // Multi-byte UTF-8 sequence
                let start = self.pos - 1;
                let width = if b & 0xE0 == 0xC0 {
                    2
                } else if b & 0xF0 == 0xE0 {
                    3
                } else {
                    4
                };
                let end = start + width;
                if end > self.bytes.len() {
                    return Err("Truncated UTF-8 sequence".to_string());
                }
                let s = std::str::from_utf8(&self.bytes[start..end]).map_err(|e| e.to_string())?;
                out.push_str(s);
                self.pos = end;
            }
        }
        Err("Unterminated string".to_string())
    }

    fn parse_num(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9' => self.pos += 1,
                _ => break,
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        s.parse::<f64>().map(Json::Num).map_err(|e| e.to_string())
    }

    fn parse_arr(&mut self) -> Result<Json, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err(format!("Expected ',' or ']' at {}", self.pos)),
            }
        }
    }

    fn parse_obj(&mut self) -> Result<Json, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("Expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(entries));
                }
                _ => return Err(format!("Expected ',' or '}}' at {}", self.pos)),
            }
        }
    }
}

struct AuditReport {
    total_items: usize,
    status_counts: BTreeMap<String, usize>,
    rubber_stamped_gaps: Vec<String>,
    rubber_stamped_partials: Vec<String>,
}

fn audit_conformance_json(doc: &Json) -> AuditReport {
    let mut total_items = 0usize;
    let mut status_counts = BTreeMap::new();
    let mut rubber_stamped_gaps = Vec::new();
    let mut rubber_stamped_partials = Vec::new();

    if let Some(cats) = doc.get("categories").and_then(Json::as_arr) {
        for cat in cats {
            if let Some(items) = cat.get("items").and_then(Json::as_arr) {
                for item in items {
                    total_items += 1;
                    let st = item.get("status").and_then(Json::as_str).unwrap_or("missing");
                    let tg = item.get("training_gen").and_then(Json::as_str).unwrap_or("missing");
                    let id = item.get("id").and_then(Json::as_str).unwrap_or("?");
                    *status_counts.entry(st.to_string()).or_insert(0) += 1;
                    if tg == "implemented" && st == "gap" {
                        rubber_stamped_gaps.push(id.to_string());
                    } else if tg == "implemented" && st == "partial" {
                        rubber_stamped_partials.push(id.to_string());
                    }
                }
            }
        }
    }
    AuditReport {
        total_items,
        status_counts,
        rubber_stamped_gaps,
        rubber_stamped_partials,
    }
}

fn audit_manifest_jsonl(content: &str, min_pages: usize) -> (bool, usize, BTreeMap<String, usize>, Vec<String>) {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    let mut failures = Vec::new();

    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match Parser::new(trimmed).parse_value() {
            Ok(val) => {
                total += 1;
                if let Some(b) = val.get("bucket").and_then(Json::as_str) {
                    if !b.is_empty() {
                        *counts.entry(b.to_string()).or_insert(0) += 1;
                    }
                }
            }
            Err(e) => failures.push(format!("JSONL parse error line {}: {}", idx + 1, e)),
        }
    }
    for b in STRESS_BUCKETS {
        let c = counts.get(b).copied().unwrap_or(0);
        if c < min_pages {
            failures.push(format!("BUCKET_COUNT_DROP: '{}' has {} pages (< min {})", b, c, min_pages));
        }
    }
    (failures.is_empty(), total, counts, failures)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut conf_path = "examples/urtext-studio-wasm/omr/OMR_CONFORMANCE.json".to_string();
    let mut strict_json = false;
    let mut manifest_path: Option<String> = None;
    let mut min_pages_per_bucket: usize = 1;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--conformance-json" => {
                i += 1;
                if let Some(v) = args.get(i) { conf_path = v.clone(); }
            }
            "--strict-json" => strict_json = true,
            "--manifest-jsonl" => {
                i += 1;
                manifest_path = args.get(i).cloned();
            }
            "--min-pages-per-bucket" => {
                i += 1;
                let v = args.get(i).unwrap_or_else(|| { eprintln!("--min-pages-per-bucket requires a value"); process::exit(2); });
                min_pages_per_bucket = v.parse().unwrap_or_else(|e| { eprintln!("invalid --min-pages-per-bucket '{v}': {e}"); process::exit(2); });
            }
            other => {
                eprintln!("Unknown flag: {}", other);
                process::exit(2);
            }
        }
        i += 1;
    }

    let raw = match fs::read_to_string(&conf_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FAIL: cannot read {}: {}", conf_path, e);
            process::exit(1);
        }
    };
    let doc = match Parser::new(&raw).parse_value() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("FAIL: JSON parse error in {}: {}", conf_path, e);
            process::exit(1);
        }
    };
    let rep = audit_conformance_json(&doc);
    let mut ok = true;

    println!(
        "[AUDIT-RS] OMR_CONFORMANCE.json: {} items | implemented={} partial={} gap={} | rubber_stamped_gap={} | rubber_stamped_partial={}",
        rep.total_items,
        rep.status_counts.get("implemented").copied().unwrap_or(0),
        rep.status_counts.get("partial").copied().unwrap_or(0),
        rep.status_counts.get("gap").copied().unwrap_or(0),
        rep.rubber_stamped_gaps.len(),
        rep.rubber_stamped_partials.len(),
    );

    if strict_json && !rep.rubber_stamped_gaps.is_empty() {
        eprintln!(
            "  FAIL: {} status='gap' items claim training_gen='implemented' (sample: {:?})",
            rep.rubber_stamped_gaps.len(),
            &rep.rubber_stamped_gaps[..rep.rubber_stamped_gaps.len().min(8)]
        );
        ok = false;
    }

    if let Some(mp) = manifest_path {
        let mf_raw = match fs::read_to_string(&mp) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("FAIL: cannot read manifest {}: {}", mp, e);
                process::exit(1);
            }
        };
        let (mf_ok, total, _counts, failures) = audit_manifest_jsonl(&mf_raw, min_pages_per_bucket);
        println!("[AUDIT-RS] Manifest census ({}): ok={} total_pages={}", mp, mf_ok, total);
        for f in failures {
            eprintln!("  FAIL: {}", f);
        }
        if !mf_ok {
            ok = false;
        }
    }

    if !ok {
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rubber_stamped_gap() {
        let j = r#"{"categories":[{"items":[{"id":"A-1","status":"gap","training_gen":"implemented"},{"id":"A-2","status":"implemented","training_gen":"implemented"}]}]}"#;
        let doc = Parser::new(j).parse_value().unwrap();
        let rep = audit_conformance_json(&doc);
        assert_eq!(rep.total_items, 2);
        assert_eq!(rep.rubber_stamped_gaps, vec!["A-1"]);
    }

    #[test]
    fn manifest_census_checks_all_9_buckets() {
        let lines: Vec<String> = STRESS_BUCKETS.iter().map(|b| format!("{{\"bucket\":\"{}\"}}", b)).collect();
        let (ok, total, _, failures) = audit_manifest_jsonl(&lines.join("\n"), 1);
        assert!(ok, "unexpected failures: {:?}", failures);
        assert_eq!(total, 9);

        let (ok_missing, _, _, mf_fail) = audit_manifest_jsonl("{\"bucket\":\"grand_staff_piano\"}\n", 1);
        assert!(!ok_missing);
        assert_eq!(mf_fail.len(), 8);
    }
}
