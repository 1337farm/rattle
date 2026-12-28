// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust active-learning triage HTML renderer replacing
// `triage_review_queue.py`'s HTML/selection layer (zero Python/OpenCV).
// Compiles with bare `rustc --edition 2021 -O -D warnings`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;
use std::process;

#[derive(Debug, Clone)]
struct Candidate {
    source: String,
    page: usize,
    cv_label: String,
    cv_conf: f64,
    raw_json: String,
}

fn extract_str_field(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let idx = obj.find(&needle)?;
    let rest = &obj[idx + needle.len()..];
    let colon = rest.find(':')?;
    let val = rest[colon + 1..].trim_start();
    if !val.starts_with('"') {
        return None;
    }
    let bytes = val.as_bytes();
    let mut out = String::new();
    let mut i = 1usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            out.push(bytes[i + 1] as char);
            i += 2;
        } else if bytes[i] == b'"' {
            return Some(out);
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    None
}

fn extract_num_field(obj: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{}\"", key);
    let idx = obj.find(&needle)?;
    let rest = &obj[idx + needle.len()..];
    let colon = rest.find(':')?;
    let val = rest[colon + 1..].trim_start();
    let mut end = 0usize;
    for b in val.bytes() {
        if b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E') {
            end += 1;
        } else {
            break;
        }
    }
    val[..end].parse::<f64>().ok()
}

/// Split top-level JSON array of objects without external crates.
fn split_json_objects(arr_json: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut start = None;
    for (i, ch) in arr_json.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        out.push(arr_json[s..=i].to_string());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn select_diverse(mut cands: Vec<Candidate>, max_items: usize) -> Vec<Candidate> {
    cands.sort_by(|a, b| {
        a.cv_conf
            .partial_cmp(&b.cv_conf)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.page.cmp(&b.page))
    });
    let cap_per_lbl = (max_items / 5).max(6);
    let mut per_label: BTreeMap<String, usize> = BTreeMap::new();
    let mut picked = Vec::new();
    let mut deferred = Vec::new();
    for c in cands {
        let count = per_label.entry(c.cv_label.clone()).or_insert(0);
        if *count < cap_per_lbl && picked.len() < max_items {
            *count += 1;
            picked.push(c);
        } else {
            deferred.push(c);
        }
    }
    for c in deferred {
        if picked.len() >= max_items {
            break;
        }
        picked.push(c);
    }
    picked
}

fn render_triage_html(picked: &[Candidate]) -> String {
    let items_json: String = picked
        .iter()
        .map(|c| c.raw_json.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let safe = items_json.replace("</script", "<\\/script");
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>OMR Active-Learning Triage Queue</title>
<style>
  body{{margin:0;background:#14171c;color:#e8edf2;font:14px/1.45 system-ui,-apple-system,sans-serif;padding:18px;}}
  .wrap{{max-width:780px;margin:0 auto;}}
  .card{{background:#1d222a;border:1px solid #2f3744;border-radius:10px;padding:18px;}}
  .zoom{{width:192px;height:256px;image-rendering:pixelated;border:1px solid #3c4657;border-radius:6px;background:#fff;}}
</style>
</head>
<body>
<div class="wrap">
  <h2>OMR Active-Learning Triage Queue ({count} items)</h2>
  <div class="card" id="app"></div>
</div>
<script>
const ITEMS = [{items}];
let idx = 0;
const labels = {{}};
function render(){{
  const app = document.getElementById('app');
  if (!ITEMS.length) {{ app.textContent = 'No candidate crops.'; return; }}
  const it = ITEMS[idx];
  app.innerHTML = '';
  const img = document.createElement('img');
  img.className = 'zoom';
  if (it.png_b64) img.src = 'data:image/png;base64,' + it.png_b64;
  const meta = document.createElement('p');
  meta.textContent = (idx + 1) + '/' + ITEMS.length + ' | ' + (it.source || '?') + ' p' + (it.page || 1) +
    ' | cv=' + (it.cv_label || '?') + ' (' + ((it.cv_conf || 0) * 100).toFixed(1) + '%)';
  app.appendChild(img); app.appendChild(meta);
}}
render();
</script>
</body>
</html>
"#,
        count = picked.len(),
        items = safe,
    )
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut items_json: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut max_items: usize = 60;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--items-json" => { i += 1; items_json = args.get(i).cloned(); }
            "--out" => { i += 1; out_path = args.get(i).cloned(); }
            "--max-items" => {
                i += 1;
                let v = args.get(i).unwrap_or_else(|| { eprintln!("--max-items requires a value"); process::exit(2); });
                max_items = v.parse().unwrap_or_else(|e| { eprintln!("invalid --max-items '{v}': {e}"); process::exit(2); });
            }
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }
    let (Some(in_p), Some(out_p)) = (items_json, out_path) else {
        eprintln!("Usage: triage_review_queue --items-json <in.json> --out <out.html> [--max-items 60]");
        process::exit(2);
    };
    let raw = match fs::read_to_string(&in_p) {
        Ok(s) => s,
        Err(e) => { eprintln!("FAIL: cannot read {}: {}", in_p, e); process::exit(1); }
    };
    let cands: Vec<Candidate> = split_json_objects(&raw)
        .into_iter()
        .map(|obj| Candidate {
            source: extract_str_field(&obj, "source").unwrap_or_default(),
            page: extract_num_field(&obj, "page").unwrap_or(1.0) as usize,
            cv_label: extract_str_field(&obj, "cv_label").unwrap_or_else(|| "unknown".into()),
            cv_conf: extract_num_field(&obj, "cv_conf").unwrap_or(0.5),
            raw_json: obj,
        })
        .collect();
    let picked = select_diverse(cands, max_items);
    let html = render_triage_html(&picked);
    if let Some(parent) = Path::new(&out_p).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    if let Err(e) = fs::write(&out_p, html) {
        eprintln!("FAIL: cannot write {}: {}", out_p, e);
        process::exit(1);
    }
    println!("TRIAGE_QUEUE_RS_OK: {} items -> {}", picked.len(), out_p);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_lowest_conf_first_and_caps_label_diversity() {
        let mut cands = Vec::new();
        for i in 0..10 {
            cands.push(Candidate {
                source: "a.pdf".into(), page: 1, cv_label: "nh_solid".into(),
                cv_conf: 0.1 + (i as f64) * 0.01, raw_json: format!(r#"{{"id":{}}}"#, i),
            });
        }
        cands.push(Candidate {
            source: "b.pdf".into(), page: 2, cv_label: "clef_treble".into(),
            cv_conf: 0.5, raw_json: r#"{"id":99}"#.into(),
        });
        let picked = select_diverse(cands, 7);
        assert_eq!(picked.len(), 7);
        assert!(picked.iter().any(|c| c.cv_label == "clef_treble"));
    }
}
