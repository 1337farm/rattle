// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust validator and HTML renderer replacing
// `render_conformance_html.py` (`--check` and default render).
// Compiles with bare `rustc --edition 2021 -O -D warnings`.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::process;

const VALID_STATUSES: [&str; 3] = ["implemented", "partial", "gap"];
const VALID_SUBSTATUSES: [&str; 4] = ["implemented", "partial", "gap", "n/a"];
const VALID_TIERS: [&str; 4] = ["P0-core", "P1-pro", "P2-specialized", "P3-stretch"];

#[derive(Debug, Clone)]
#[allow(dead_code)]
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
            Json::Obj(e) => e.iter().find(|(k, _)| k == key).map(|(_, v)| v),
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
    fn new(s: &'a str) -> Self { Self { bytes: s.as_bytes(), pos: 0 } }
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }
    fn peek(&self) -> Option<u8> { self.bytes.get(self.pos).copied() }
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
            None => Err("Unexpected EOF".into()),
        }
    }
    fn expect_lit(&mut self, lit: &[u8], val: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(lit) { self.pos += lit.len(); Ok(val) }
        else { Err(format!("Invalid literal at {}", self.pos)) }
    }
    fn parse_hex4(&mut self) -> Result<u32, String> {
        if self.pos + 4 > self.bytes.len() { return Err("Truncated \\uXXXX".into()); }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).map_err(|e| e.to_string())?;
        self.pos += 4;
        u32::from_str_radix(s, 16).map_err(|e| e.to_string())
    }
    fn parse_str(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') { return Err("Expected '\"'".into()); }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' { return Ok(out); }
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
                            if let Some(ch) = char::from_u32(full) { out.push(ch); }
                        } else if let Some(ch) = char::from_u32(cp) { out.push(ch); }
                    }
                    _ => return Err("Bad escape".into()),
                }
            } else if b < 0x80 {
                out.push(b as char);
            } else {
                let start = self.pos - 1;
                let width = if b & 0xE0 == 0xC0 { 2 } else if b & 0xF0 == 0xE0 { 3 } else { 4 };
                let end = start + width;
                if end > self.bytes.len() { return Err("Truncated UTF-8".into()); }
                out.push_str(std::str::from_utf8(&self.bytes[start..end]).map_err(|e| e.to_string())?);
                self.pos = end;
            }
        }
        Err("Unterminated string".into())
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
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') { self.pos += 1; return Ok(Json::Arr(items)); }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => { self.pos += 1; return Ok(Json::Arr(items)); }
                _ => return Err("Expected ',' or ']'".into()),
            }
        }
    }
    fn parse_obj(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') { self.pos += 1; return Ok(Json::Obj(entries)); }
        loop {
            self.skip_ws();
            let k = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') { return Err("Expected ':'".into()); }
            self.pos += 1;
            let v = self.parse_value()?;
            entries.push((k, v));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => { self.pos += 1; return Ok(Json::Obj(entries)); }
                _ => return Err("Expected ',' or '}'".into()),
            }
        }
    }
}

fn esc_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

fn validate_conformance(doc: &Json) -> Vec<String> {
    let mut errs = Vec::new();
    for k in ["schema_version", "title", "updated_at", "categories"] {
        if doc.get(k).is_none() {
            errs.push(format!("Missing top-level key: {}", k));
        }
    }
    let Some(cats) = doc.get("categories").and_then(Json::as_arr) else {
        errs.push("`categories` must be a non-empty array".into());
        return errs;
    };
    if cats.is_empty() {
        errs.push("`categories` must be non-empty".into());
        return errs;
    }
    let mut seen_cats = BTreeSet::new();
    let mut seen_items = BTreeSet::new();
    for (ci, cat) in cats.iter().enumerate() {
        let cid = cat.get("id").and_then(Json::as_str).unwrap_or("");
        if cid.is_empty() { errs.push(format!("Category #{} missing id", ci)); }
        else if !seen_cats.insert(cid.to_string()) { errs.push(format!("Duplicate category id: {}", cid)); }
        if cat.get("name").and_then(Json::as_str).unwrap_or("").is_empty() {
            errs.push(format!("Category {} missing name", cid));
        }
        let Some(items) = cat.get("items").and_then(Json::as_arr) else {
            errs.push(format!("Category {} missing items array", cid));
            continue;
        };
        for (ii, it) in items.iter().enumerate() {
            let iid = it.get("id").and_then(Json::as_str).unwrap_or("");
            if iid.is_empty() { errs.push(format!("Item #{} in {} missing id", ii, cid)); }
            else if !seen_items.insert(iid.to_string()) { errs.push(format!("Duplicate item id: {}", iid)); }
            if it.get("name").and_then(Json::as_str).unwrap_or("").is_empty() {
                errs.push(format!("Item {} missing name", iid));
            }
            let st = it.get("status").and_then(Json::as_str).unwrap_or("");
            if !VALID_STATUSES.contains(&st) {
                errs.push(format!("Item {} invalid status={:?}", iid, st));
            }
            let tier = it.get("tier").and_then(Json::as_str).unwrap_or("");
            if !VALID_TIERS.contains(&tier) {
                errs.push(format!("Item {} invalid tier={:?}", iid, tier));
            }
            for subk in ["v2_runner", "training_gen"] {
                let sv = it.get(subk).and_then(Json::as_str).unwrap_or("");
                if !VALID_SUBSTATUSES.contains(&sv) {
                    errs.push(format!("Item {} invalid {}={:?}", iid, subk, sv));
                }
            }
        }
    }
    errs
}

fn render_html(doc: &Json) -> (String, usize, BTreeMap<String, usize>, f64) {
    let title = esc_html(doc.get("title").and_then(Json::as_str).unwrap_or("OMR Conformance"));
    let updated = esc_html(doc.get("updated_at").and_then(Json::as_str).unwrap_or(""));
    let mut total = 0usize;
    let mut by_status: BTreeMap<String, usize> = BTreeMap::new();
    let mut rows = String::new();
    if let Some(cats) = doc.get("categories").and_then(Json::as_arr) {
        for cat in cats {
            let cname = esc_html(cat.get("name").and_then(Json::as_str).unwrap_or(""));
            let cid = esc_html(cat.get("id").and_then(Json::as_str).unwrap_or(""));
            rows.push_str(&format!("<section id=\"cat-{}\"><h2>{}</h2><table><thead><tr><th>ID</th><th>Feature</th><th>Tier</th><th>Status</th><th>v2_runner</th><th>training_gen</th></tr></thead><tbody>", cid, cname));
            if let Some(items) = cat.get("items").and_then(Json::as_arr) {
                for it in items {
                    total += 1;
                    let st = it.get("status").and_then(Json::as_str).unwrap_or("gap");
                    *by_status.entry(st.to_string()).or_insert(0) += 1;
                    rows.push_str(&format!(
                        "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        esc_html(it.get("id").and_then(Json::as_str).unwrap_or("")),
                        esc_html(it.get("name").and_then(Json::as_str).unwrap_or("")),
                        esc_html(it.get("tier").and_then(Json::as_str).unwrap_or("")),
                        esc_html(st),
                        esc_html(it.get("v2_runner").and_then(Json::as_str).unwrap_or("")),
                        esc_html(it.get("training_gen").and_then(Json::as_str).unwrap_or("")),
                    ));
                }
            }
            rows.push_str("</tbody></table></section>\n");
        }
    }
    let imp = by_status.get("implemented").copied().unwrap_or(0);
    let part = by_status.get("partial").copied().unwrap_or(0);
    let score = if total > 0 { ((imp as f64 + 0.5 * part as f64) / total as f64) * 100.0 } else { 0.0 };
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{t}</title><style>body{{font:13px/1.4 system-ui,sans-serif;background:#11151a;color:#e6edf3;padding:16px}}table{{width:100%;border-collapse:collapse;margin-bottom:18px}}th,td{{border:1px solid #2b3440;padding:6px 8px;text-align:left}}th{{background:#1c232d}}</style></head><body><h1>{t}</h1><p>Updated: {u} | Total: {tot} | Implemented: {imp} | Partial: {part} | Score: {sc:.1}%</p>{rows}</body></html>\n",
        t = title, u = updated, tot = total, imp = imp, part = part, sc = score, rows = rows,
    );
    (html, total, by_status, score)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut json_path = "examples/urtext-studio-wasm/omr/OMR_CONFORMANCE.json".to_string();
    let mut out_html: Option<String> = None;
    let mut check_only = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => { i += 1; if let Some(v) = args.get(i) { json_path = v.clone(); } }
            "--out" => { i += 1; out_html = args.get(i).cloned(); }
            "--check" => check_only = true,
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }
    let raw = match fs::read_to_string(&json_path) {
        Ok(s) => s,
        Err(e) => { eprintln!("FAIL: cannot read {}: {}", json_path, e); process::exit(1); }
    };
    let doc = match Parser::new(&raw).parse_value() {
        Ok(v) => v,
        Err(e) => { eprintln!("FAIL: JSON parse error in {}: {}", json_path, e); process::exit(1); }
    };
    let errs = validate_conformance(&doc);
    if !errs.is_empty() {
        for e in &errs { eprintln!("  SCHEMA_FAIL: {}", e); }
        process::exit(1);
    }
    let (html, total, by_status, score) = render_html(&doc);
    if let Some(op) = out_html {
        if check_only {
            match fs::read_to_string(&op) {
                Ok(existing) if existing == html => {}
                Ok(_) => {
                    eprintln!("FAIL: {} is out of sync with {} (regenerate without --check)", op, json_path);
                    process::exit(1);
                }
                Err(e) => {
                    eprintln!("FAIL: cannot read {} for --check: {}", op, e);
                    process::exit(1);
                }
            }
        } else if let Err(e) = fs::write(&op, html) {
            eprintln!("FAIL: cannot write {}: {}", op, e);
            process::exit(1);
        }
    }
    println!(
        "CONFORMANCE_HTML_RS_OK: {} items | implemented={} partial={} gap={} | score={:.1}%",
        total,
        by_status.get("implemented").copied().unwrap_or(0),
        by_status.get("partial").copied().unwrap_or(0),
        by_status.get("gap").copied().unwrap_or(0),
        score,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_schema_and_computes_score() {
        let j = r#"{"schema_version":"2.0","title":"T","updated_at":"2026-12-27","categories":[{"id":"C","name":"Cat","items":[{"id":"I-1","name":"A","status":"implemented","tier":"P0-core","v2_runner":"implemented","training_gen":"implemented"},{"id":"I-2","name":"B","status":"partial","tier":"P1-pro","v2_runner":"partial","training_gen":"gap"}]}]}"#;
        let doc = Parser::new(j).parse_value().unwrap();
        assert!(validate_conformance(&doc).is_empty());
        let (html, total, _, score) = render_html(&doc);
        assert_eq!(total, 2);
        assert!((score - 75.0).abs() < 0.01);
        assert!(html.contains("I-1") && html.contains("I-2"));
    }
}
