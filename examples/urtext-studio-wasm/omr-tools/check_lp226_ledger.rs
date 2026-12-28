// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust strict 1-to-1 validator for
// examples/urtext-studio-wasm/web/lp226_manifest.json <-> lp226_ledger.json.
// Direct replacement for web/check_lp226_ledger.py.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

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
    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
    fn as_obj(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Obj(o) => Some(o.as_slice()),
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
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.i).copied()
    }
    fn skip_ws(&mut self) {
        while self.i < self.bytes.len()
            && matches!(self.bytes[self.i], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.i += 1;
        }
    }
    fn expect(&mut self, b: u8) -> Result<(), String> {
        self.skip_ws();
        match self.peek() {
            Some(c) if c == b => {
                self.i += 1;
                Ok(())
            }
            other => Err(format!("expected {:?}, got {:?} at {}", b as char, other, self.i)),
        }
    }
    fn parse_str(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.i < self.bytes.len() {
            let b = self.bytes[self.i];
            self.i += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                if self.i >= self.bytes.len() {
                    return Err("unterminated escape".into());
                }
                let esc = self.bytes[self.i];
                self.i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.i + 4 > self.bytes.len() {
                            return Err("short \\u escape".into());
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.i..self.i + 4])
                            .map_err(|_| "invalid utf8 in \\u escape".to_string())?;
                        let cp = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid hex in \\u escape".to_string())?;
                        self.i += 4;
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        } else {
                            out.push('\u{FFFD}');
                        }
                    }
                    _ => out.push(esc as char),
                }
            } else {
                let start = self.i - 1;
                let width = if b < 0x80 {
                    1
                } else if b & 0xE0 == 0xC0 {
                    2
                } else if b & 0xF0 == 0xE0 {
                    3
                } else {
                    4
                };
                if start + width > self.bytes.len() {
                    return Err("truncated utf8 sequence".into());
                }
                let s = std::str::from_utf8(&self.bytes[start..start + width])
                    .map_err(|_| "invalid utf8".to_string())?;
                out.push_str(s);
                self.i = start + width;
            }
        }
        Err("unterminated string".into())
    }
    fn parse_num(&mut self) -> Result<f64, String> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while self.i < self.bytes.len() && self.bytes[self.i].is_ascii_digit() {
            self.i += 1;
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            while self.i < self.bytes.len() && self.bytes[self.i].is_ascii_digit() {
                self.i += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.i += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.i += 1;
            }
            while self.i < self.bytes.len() && self.bytes[self.i].is_ascii_digit() {
                self.i += 1;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.i])
            .map_err(|_| "invalid number utf8".to_string())?;
        s.parse::<f64>().map_err(|e| format!("invalid number {:?}: {}", s, e))
    }
    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        let b = self.peek().ok_or_else(|| "unexpected EOF".to_string())?;
        match b {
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
                    let k = self.parse_str()?;
                    self.expect(b':')?;
                    let v = self.parse_value()?;
                    entries.push((k, v));
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Obj(entries));
                        }
                        other => return Err(format!("expected ',' or '}}', got {:?}", other)),
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut arr = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(Json::Arr(arr));
                }
                loop {
                    arr.push(self.parse_value()?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(arr));
                        }
                        other => return Err(format!("expected ',' or ']', got {:?}", other)),
                    }
                }
            }
            b't' if self.bytes[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(Json::Bool(true))
            }
            b'f' if self.bytes[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(Json::Bool(false))
            }
            b'n' if self.bytes[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(Json::Null)
            }
            b'-' | b'0'..=b'9' => Ok(Json::Num(self.parse_num()?)),
            _ => Err(format!("unexpected char {:?} at {}", b as char, self.i)),
        }
    }
}

fn parse_json(s: &str) -> Result<Json, String> {
    let mut p = Parser::new(s);
    p.parse_value()
}

fn extract_valid_test_ids(index_html: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let bytes = index_html.as_bytes();
    let needle = b"id:";
    let mut i = 0;
    while i + needle.len() < bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let is_word_boundary = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if is_word_boundary {
                let mut j = i + needle.len();
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'\'' {
                    j += 1;
                    let start = j;
                    while j < bytes.len()
                        && (bytes[j].is_ascii_lowercase()
                            || bytes[j].is_ascii_digit()
                            || bytes[j] == b'_')
                    {
                        j += 1;
                    }
                    if j > start && j < bytes.len() && bytes[j] == b'\'' {
                        if let Ok(id) = std::str::from_utf8(&bytes[start..j]) {
                            ids.insert(id.to_string());
                        }
                    }
                }
            }
        }
        i += 1;
    }
    ids
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    total_ly: u64,
    mapped: u64,
    partial: u64,
    missing: u64,
    out_of_scope: u64,
    verified_svg: u64,
}

#[derive(Debug)]
struct Summary {
    upstream_commit: String,
    upstream_branch: String,
    counts: Counts,
    legacy_non_verbatim_count: usize,
}

fn validate_dir(web_dir: &Path) -> (Vec<String>, Option<Summary>) {
    let mut errors = Vec::new();
    let manifest_path = web_dir.join("lp226_manifest.json");
    let ledger_path = web_dir.join("lp226_ledger.json");
    let index_path = web_dir.join("index.html");
    let svg_diff_path = web_dir.join("svg_parity_diff.json");
    let verbatim_path = web_dir.join("lp226_verbatim_svg_report.json");

    if !manifest_path.is_file() {
        return (vec![format!("Missing manifest: {}", manifest_path.display())], None);
    }
    if !ledger_path.is_file() {
        return (vec![format!("Missing ledger: {}", ledger_path.display())], None);
    }

    let manifest_txt = match fs::read_to_string(&manifest_path) {
        Ok(s) => s,
        Err(e) => return (vec![format!("Cannot read manifest: {}", e)], None),
    };
    let ledger_txt = match fs::read_to_string(&ledger_path) {
        Ok(s) => s,
        Err(e) => return (vec![format!("Cannot read ledger: {}", e)], None),
    };
    let manifest = match parse_json(&manifest_txt) {
        Ok(j) => j,
        Err(e) => return (vec![format!("Invalid manifest JSON: {}", e)], None),
    };
    let ledger = match parse_json(&ledger_txt) {
        Ok(j) => j,
        Err(e) => return (vec![format!("Invalid ledger JSON: {}", e)], None),
    };

    let files_arr = match manifest.get("files").and_then(Json::as_arr) {
        Some(a) if !a.is_empty() => a,
        _ => return (vec!["manifest.files must be a non-empty list".into()], None),
    };

    let mut files = Vec::with_capacity(files_arr.len());
    let mut manifest_set = BTreeSet::new();
    for item in files_arr {
        match item.as_str() {
            Some(s) => {
                files.push(s.to_string());
                manifest_set.insert(s.to_string());
            }
            None => errors.push("manifest.files contains non-string entry".into()),
        }
    }
    if files.len() != manifest_set.len() {
        errors.push("manifest.files contains duplicate entries".into());
    }
    let total_ly = manifest.get("total_ly").and_then(Json::as_u64).unwrap_or(u64::MAX);
    if total_ly != files.len() as u64 {
        errors.push(format!(
            "manifest.total_ly ({}) != len(files) ({})",
            total_ly,
            files.len()
        ));
    }

    let entries_arr = match ledger.get("entries").and_then(Json::as_obj) {
        Some(o) => o,
        None => return (vec!["ledger.entries must be an object".into()], None),
    };

    let l_commit = ledger.get("upstream_commit").and_then(Json::as_str);
    let m_commit = manifest.get("upstream_commit").and_then(Json::as_str);
    if l_commit != m_commit {
        errors.push(format!(
            "upstream_commit mismatch: ledger={:?} manifest={:?}",
            l_commit, m_commit
        ));
    }

    for f in &files {
        if f.contains('*') || f.contains('?') {
            errors.push(format!("Wildcard not allowed in manifest: {}", f));
        }
    }
    let mut ledger_set = BTreeSet::new();
    for (k, _) in entries_arr {
        if k.contains('*') || k.contains('?') {
            errors.push(format!("Wildcard not allowed in ledger: {}", k));
        }
        ledger_set.insert(k.clone());
    }

    let extra: Vec<&String> = ledger_set.difference(&manifest_set).collect();
    let missing: Vec<&String> = manifest_set.difference(&ledger_set).collect();
    if !extra.is_empty() {
        let preview: Vec<&str> = extra.iter().take(5).map(|s| s.as_str()).collect();
        errors.push(format!(
            "{} ledger keys not in manifest (e.g. {:?})",
            extra.len(),
            preview
        ));
    }
    if !missing.is_empty() {
        let preview: Vec<&str> = missing.iter().take(5).map(|s| s.as_str()).collect();
        errors.push(format!(
            "{} manifest files missing from ledger (e.g. {:?})",
            missing.len(),
            preview
        ));
    }

    let valid_test_ids = match fs::read_to_string(&index_path) {
        Ok(html) => extract_valid_test_ids(&html),
        Err(e) => {
            errors.push(format!("Cannot read index.html: {}", e));
            BTreeSet::new()
        }
    };

    let lp_svg_compared = fs::read_to_string(&svg_diff_path)
        .ok()
        .and_then(|s| parse_json(&s).ok())
        .and_then(|j| j.get("lilypond_compared").and_then(Json::as_u64))
        .unwrap_or(0);

    let mut status_counts: BTreeMap<&str, u64> = BTreeMap::new();
    let mut verified_svg_count: u64 = 0;
    let mut flagged_svg = BTreeSet::new();

    for (key, val) in entries_arr {
        if val.as_obj().is_none() {
            errors.push(format!("{}: entry must be an object", key));
            continue;
        }
        let status = match val.get("status").and_then(Json::as_str) {
            Some(s @ ("mapped" | "partial" | "missing" | "out_of_scope")) => s,
            other => {
                errors.push(format!("{}: invalid status {:?}", key, other));
                continue;
            }
        };
        *status_counts.entry(status).or_insert(0) += 1;

        let tests = match val.get("tests") {
            Some(Json::Arr(a)) => a.as_slice(),
            None => &[],
            _ => {
                errors.push(format!("{}: tests must be a list", key));
                continue;
            }
        };
        if matches!(status, "mapped" | "partial") && tests.is_empty() {
            errors.push(format!(
                "{}: status '{}' requires at least 1 linked test ID",
                key, status
            ));
        }
        for t in tests {
            if let Some(tid) = t.as_str() {
                if !valid_test_ids.contains(tid) {
                    errors.push(format!(
                        "{}: dangling test ID '{}' not found in index.html",
                        key, tid
                    ));
                }
            }
        }
        if status == "out_of_scope" {
            let reason = val.get("reason").and_then(Json::as_str).unwrap_or("");
            if reason.trim().is_empty() {
                errors.push(format!("{}: status 'out_of_scope' requires a non-empty reason", key));
            }
        }
        if val.get("verified_svg").and_then(Json::as_bool).unwrap_or(false) {
            verified_svg_count += 1;
            flagged_svg.insert(key.clone());
        }
    }

    if verbatim_path.is_file() {
        match fs::read_to_string(&verbatim_path).and_then(|s| {
            parse_json(&s).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(vrep) => {
                let mut ok_verbatim = BTreeSet::new();
                if let Some(arr) = vrep.get("entries").and_then(Json::as_arr) {
                    for r in arr {
                        let compile_ok =
                            r.get("compile_ok").and_then(Json::as_bool).unwrap_or(false);
                        let has_sha = r
                            .get("svg_sha256")
                            .and_then(Json::as_str)
                            .map(|s| !s.is_empty())
                            .unwrap_or(false);
                        if compile_ok && has_sha {
                            if let Some(file) = r.get("file").and_then(Json::as_str) {
                                ok_verbatim.insert(file.to_string());
                            }
                        }
                    }
                }
                let unbacked: Vec<&String> = flagged_svg.difference(&ok_verbatim).collect();
                if !unbacked.is_empty() {
                    let preview: Vec<&str> = unbacked.iter().take(5).map(|s| s.as_str()).collect();
                    errors.push(format!(
                        "{} verified_svg entries not backed by compile_ok+sha256 in lp226_verbatim_svg_report.json (e.g. {:?})",
                        unbacked.len(),
                        preview
                    ));
                }
            }
            Err(e) => errors.push(format!("Cannot parse verbatim SVG report: {}", e)),
        }
    } else if verified_svg_count > lp_svg_compared {
        errors.push(format!(
            "verified_svg count ({}) exceeds actual svg_parity_diff.json lilypond_compared ({})",
            verified_svg_count, lp_svg_compared
        ));
    }

    let expected = Counts {
        total_ly: files.len() as u64,
        mapped: *status_counts.get("mapped").unwrap_or(&0),
        partial: *status_counts.get("partial").unwrap_or(&0),
        missing: *status_counts.get("missing").unwrap_or(&0),
        out_of_scope: *status_counts.get("out_of_scope").unwrap_or(&0),
        verified_svg: verified_svg_count,
    };
    let tally_sum = expected.mapped + expected.partial + expected.missing + expected.out_of_scope;
    if tally_sum != files.len() as u64 {
        errors.push(format!(
            "Status tally sum ({}) != total_ly ({})",
            tally_sum,
            files.len()
        ));
    }

    if let Some(stored) = ledger.get("counts") {
        let got = Counts {
            total_ly: stored.get("total_ly").and_then(Json::as_u64).unwrap_or(u64::MAX),
            mapped: stored.get("mapped").and_then(Json::as_u64).unwrap_or(u64::MAX),
            partial: stored.get("partial").and_then(Json::as_u64).unwrap_or(u64::MAX),
            missing: stored.get("missing").and_then(Json::as_u64).unwrap_or(u64::MAX),
            out_of_scope: stored.get("out_of_scope").and_then(Json::as_u64).unwrap_or(u64::MAX),
            verified_svg: stored.get("verified_svg").and_then(Json::as_u64).unwrap_or(u64::MAX),
        };
        if got != expected {
            errors.push(format!(
                "ledger.counts mismatch: stored={:?} computed={:?}",
                got, expected
            ));
        }
    } else {
        errors.push("ledger.counts missing".into());
    }

    let summary = Summary {
        upstream_commit: manifest
            .get("upstream_commit_short")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string(),
        upstream_branch: manifest
            .get("upstream_branch")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string(),
        counts: expected,
        legacy_non_verbatim_count: ledger
            .get("legacy_non_verbatim_parity_matrix_refs")
            .and_then(Json::as_arr)
            .map(|a| a.len())
            .unwrap_or(0),
    };
    (errors, Some(summary))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut web_dir = PathBuf::from("examples/urtext-studio-wasm/web");
    let mut json_out: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--web-dir" if i + 1 < args.len() => {
                web_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--json" if i + 1 < args.len() => {
                json_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => {
                eprintln!("Unknown argument: {}", other);
                process::exit(2);
            }
        }
    }

    let (errors, summary) = validate_dir(&web_dir);
    if let Some(ref s) = summary {
        let c = &s.counts;
        let in_scope = c.total_ly.saturating_sub(c.out_of_scope);
        let pct = if in_scope > 0 {
            100.0 * (c.mapped as f64) / (in_scope as f64)
        } else {
            0.0
        };
        println!(
            "=== LILYPOND {} ({}) EXACT LEDGER (Rust) ===",
            s.upstream_branch, s.upstream_commit
        );
        println!(
            "Total .ly: {} | Mapped: {} | Partial: {} | Missing: {} | Out of scope: {} | Verified SVG: {}",
            c.total_ly, c.mapped, c.partial, c.missing, c.out_of_scope, c.verified_svg
        );
        println!(
            "In-scope mapped: {}/{} ({:.2}%) | Legacy non-verbatim refs tracked: {}",
            c.mapped, in_scope, pct, s.legacy_non_verbatim_count
        );
    }

    if !errors.is_empty() {
        println!("LP226 LEDGER VALIDATION FAILED ({} error(s)):", errors.len());
        for e in errors.iter().take(25) {
            println!("  - {}", e);
        }
        process::exit(1);
    }

    println!("LP226 LEDGER VALIDATION: PASS (0 wildcards, 0 dangling, exact 1-to-1 tally)");
    if let (Some(path), Some(s)) = (json_out, summary) {
        let c = &s.counts;
        let body = format!(
            "{{\n  \"ok\": true,\n  \"upstream_commit\": \"{}\",\n  \"upstream_branch\": \"{}\",\n  \"counts\": {{\n    \"total_ly\": {},\n    \"mapped\": {},\n    \"partial\": {},\n    \"missing\": {},\n    \"out_of_scope\": {},\n    \"verified_svg\": {}\n  }},\n  \"legacy_non_verbatim_count\": {}\n}}\n",
            json_escape(&s.upstream_commit),
            json_escape(&s.upstream_branch),
            c.total_ly,
            c.mapped,
            c.partial,
            c.missing,
            c.out_of_scope,
            c.verified_svg,
            s.legacy_non_verbatim_count
        );
        if let Err(e) = fs::write(&path, body) {
            eprintln!("Failed to write {}: {}", path.display(), e);
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("check_lp226_ledger_{}_{}", name, process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn accepts_valid_minimal_ledger() {
        let dir = temp_dir("valid");
        fs::write(
            dir.join("lp226_manifest.json"),
            r#"{"upstream_commit":"abc","upstream_commit_short":"abc","upstream_branch":"stable/2.26","total_ly":2,"files":["a.ly","b.ly"]}"#,
        )
        .unwrap();
        fs::write(
            dir.join("lp226_ledger.json"),
            r#"{"upstream_commit":"abc","counts":{"total_ly":2,"mapped":1,"partial":0,"missing":0,"out_of_scope":1,"verified_svg":0},"entries":{"a.ly":{"status":"mapped","tests":["t_one"],"verified_svg":false},"b.ly":{"status":"out_of_scope","tests":[],"reason":"historical"}}}"#,
        )
        .unwrap();
        fs::write(dir.join("index.html"), "{ id: 't_one' }").unwrap();
        let (errs, summary) = validate_dir(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert!(errs.is_empty(), "unexpected errors: {:?}", errs);
        assert_eq!(summary.unwrap().counts.mapped, 1);
    }

    #[test]
    fn rejects_wildcard_and_dangling_id() {
        let dir = temp_dir("invalid");
        fs::write(
            dir.join("lp226_manifest.json"),
            r#"{"upstream_commit":"abc","total_ly":1,"files":["a*.ly"]}"#,
        )
        .unwrap();
        fs::write(
            dir.join("lp226_ledger.json"),
            r#"{"upstream_commit":"abc","counts":{"total_ly":1,"mapped":1,"partial":0,"missing":0,"out_of_scope":0,"verified_svg":0},"entries":{"a*.ly":{"status":"mapped","tests":["missing_id"],"verified_svg":false}}}"#,
        )
        .unwrap();
        fs::write(dir.join("index.html"), "{ id: 'real_id' }").unwrap();
        let (errs, _) = validate_dir(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert!(errs.iter().any(|e| e.contains("Wildcard")), "{:?}", errs);
        assert!(errs.iter().any(|e| e.contains("dangling")), "{:?}", errs);
    }
}
