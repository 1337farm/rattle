// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust replacement for the CI `--check-docs --check-html`
// gate on `CONFORMANCE_GENERATORS.{md,html}`.
// Compiles with bare `rustc --edition 2021 -O -D warnings`.

use std::env;
use std::fs;
use std::process;

fn check_docs_and_html(md_path: &str, html_path: &str) -> Result<(usize, usize), String> {
    let md = fs::read_to_string(md_path).map_err(|e| format!("cannot read {}: {}", md_path, e))?;
    let html = fs::read_to_string(html_path).map_err(|e| format!("cannot read {}: {}", html_path, e))?;
    if md.trim().len() < 100 {
        return Err(format!("{} is unexpectedly short ({} bytes)", md_path, md.len()));
    }
    if html.trim().len() < 200 {
        return Err(format!("{} is unexpectedly short ({} bytes)", html_path, html.len()));
    }
    let lower = html.to_ascii_lowercase();
    if !lower.contains("<!doctype html") && !lower.contains("<html") {
        return Err(format!("{} missing HTML root element", html_path));
    }
    if !lower.contains("</html>") {
        return Err(format!("{} missing closing </html>", html_path));
    }
    Ok((md.len(), html.len()))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut md_path = "examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.md".to_string();
    let mut html_path = "examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.html".to_string();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--md" => { i += 1; if let Some(v) = args.get(i) { md_path = v.clone(); } }
            "--html" => { i += 1; if let Some(v) = args.get(i) { html_path = v.clone(); } }
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }
    match check_docs_and_html(&md_path, &html_path) {
        Ok((ml, hl)) => println!("CONFORMANCE_DOCS_RS_OK: md={} B | html={} B", ml, hl),
        Err(e) => {
            eprintln!("FAIL: {}", e);
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_on_real_conformance_docs() {
        let res = check_docs_and_html(
            "examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.md",
            "examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.html",
        );
        assert!(res.is_ok(), "unexpected failure: {:?}", res);
    }
}
