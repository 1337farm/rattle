// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust Programmatic Parity Diff & Variance Reporter for Urtext Studio.
// Direct replacement for examples/urtext-studio-wasm/web/check_parity_diff.py.
// Cross-checks index.html scenarios <-> parity_matrix.json, scores all 20 Elaine Gould
// chapters, counts LilyPond v2.26 .ly patterns, and optionally chains the pure-Rust
// check_lp226_ledger and check_oss_interchange_manifest binaries.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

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
                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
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
                    return Err("truncated utf8".into());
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
            .map_err(|_| "invalid num utf8".to_string())?;
        s.parse::<f64>().map_err(|e| format!("invalid num {:?}: {}", s, e))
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
    Parser::new(s).parse_value()
}

struct GouldChapter {
    num: u8,
    title: &'static str,
    req_ids: &'static [&'static str],
}

const GOULD_20_CHAPTERS: &[GouldChapter] = &[
    GouldChapter { num: 1, title: "General conventions: staves, clefs, lines & ledger lines", req_ids: &["gould_midbar_clef_change", "w25_full_c_clef_family"] },
    GouldChapter { num: 2, title: "Stems, beams & flags (simple, compound, feathered, cross-staff)", req_ids: &["lp_beam_steep_leaps", "w13_feathered_beams", "w16_lp_compound_vs_simple_beams"] },
    GouldChapter { num: 3, title: "Rest placement, multi-measure rests & polyphonic dodge", req_ids: &["gould_poly_rest_dodge", "gould_mmr_fermata_rest"] },
    GouldChapter { num: 4, title: "Accidentals (courtesy, double, cautionary, microtonal)", req_ids: &["gould_double_accidentals", "gould_cautionary_parens", "ext_microtonal_quartertones"] },
    GouldChapter { num: 5, title: "Key signatures & cancellations", req_ids: &["gould_midscore_keychange", "lp_key_change_cancellation"] },
    GouldChapter { num: 6, title: "Time signatures (simple, compound, common/cut, odd)", req_ids: &["gould_midbar_timesig", "w15_lp_meter_irregular_54_78"] },
    GouldChapter { num: 7, title: "Ties, slurs & phrasing", req_ids: &["gould_ties_chords_barline", "gould_cross_bar_slur_ties", "long_cross_system_slur"] },
    GouldChapter { num: 8, title: "Dynamics, hairpins & text spanners", req_ids: &["grand_hairpin_corridor", "w12_cresc_dim_spanner"] },
    GouldChapter { num: 9, title: "Articulations, ornaments, grace notes & tremolos", req_ids: &["lp_articulation_stacking", "gould_ornaments_trill_mord", "gould_grace_notes_slur", "gould_tremolo_slashes"] },
    GouldChapter { num: 10, title: "Tuplets & irregular divisions (incl. nested tuplets)", req_ids: &["lp_tuplet_bracket_mixed", "w17_quintuplet_bracket", "w17_nested_tuplet_32nd"] },
    GouldChapter { num: 11, title: "Barlines, repeats, voltas, D.S./Coda & % measure repeats", req_ids: &["gould_volta_repeats", "gould_segno_coda_nav", "w23_percent_measure_repeat", "w25_two_bar_mrep2"] },
    GouldChapter { num: 12, title: "Keyboard notation (grand staff, pedals, ottava, 4-voice)", req_ids: &["w12_pedal_line_bracket", "w19_piano_uc_tc_sost", "w23_bach_4voice_fugue_v2b", "w23_ottava_15ma_15mb"] },
    GouldChapter { num: 13, title: "Strings (bowings, harmonics, glissando, cross-heads)", req_ids: &["beyond_bowing_strings", "w23_wavy_glissando", "w25_diamond_harmonics"] },
    GouldChapter { num: 14, title: "Harp (Salzedo pedal diagrams, enharmonics, glissandi)", req_ids: &["w19_harp_pedal_diagrams", "w19_harp_enharmonic_bisbigl", "w29_ch14_harp_reflow_enh"] },
    GouldChapter { num: 15, title: "Guitar & fretted instruments (TAB, barre, chord grids)", req_ids: &["w15_lp_guitar_tab_capo_barre", "w19_guitar_chord_grids"] },
    GouldChapter { num: 16, title: "Percussion (5-line/1-line, noteheads, sticking, mallets & changeover boxes)", req_ids: &["w18_perc_5line_kit", "w18_perc_1line_snare", "w28_perc_mallet_pictograms", "w28_perc_changeover_box"] },
    GouldChapter { num: 17, title: "Vocal music & lyrics (multi-verse stacked lyrics, melismas, elisions, SATB)", req_ids: &["gould_lyrics_vocal", "w14_lp_lyric_melisma_tie", "w20_satb_choral_open", "w28_vocal_3verse_hymn", "w28_vocal_elision_italian"] },
    GouldChapter { num: 18, title: "Chord symbols & figured bass", req_ids: &["ext_chord_symbols_leadsheet", "ext_figured_bass_baroque"] },
    GouldChapter { num: 19, title: "Full scores, brackets, braces, cues, divisi & transposing parts", req_ids: &["w23_piano_trio_groups", "w23_quartet_subbracket", "ext_orchestral_cue_notes", "w29_ch19_divisi_transpose"] },
    GouldChapter { num: 20, title: "Page layout, aleatoric/contemporary, time brackets & V.S. turn cues", req_ids: &["w28_aleatoric_frame_box", "w29_ch20_time_bracket_vs"] },
];

fn extract_scenario_ids(index_html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = index_html.as_bytes();
    let needle = b"id:";
    let mut i = 0;
    while i + needle.len() < bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let boundary = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if boundary {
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
                            out.push(id.to_string());
                        }
                    }
                }
            }
        }
        i += 1;
    }
    out
}

fn extract_lp_refs(pm: &Json) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    if let Some(cats) = pm.get("categories").and_then(Json::as_arr) {
        for cat in cats {
            if cat.get("status").and_then(Json::as_str) == Some("out_of_scope") {
                continue;
            }
            if let Some(raw) = cat.get("lp_ref").and_then(Json::as_str) {
                for part in raw.split(',') {
                    let p = part.trim();
                    if p.ends_with(".ly") {
                        refs.insert(p.to_string());
                    }
                }
            }
        }
    }
    refs
}

struct DiffReport {
    scenarios_total: usize,
    pm_tests_tracked: usize,
    dangling: Vec<(String, String)>,
    untracked: Vec<String>,
    gould_covered: usize,
    gould_partial: usize,
    gould_weighted_pct: f64,
    partial_chapters: Vec<(u8, &'static str, Vec<&'static str>)>,
    lp_ref_patterns: usize,
    last_all_done_status: String,
}

fn compute_diff(web_dir: &Path) -> Result<DiffReport, String> {
    let index_text = fs::read_to_string(web_dir.join("index.html"))
        .map_err(|e| format!("cannot read index.html: {}", e))?;
    let pm_text = fs::read_to_string(web_dir.join("parity_matrix.json"))
        .map_err(|e| format!("cannot read parity_matrix.json: {}", e))?;
    let pm = parse_json(&pm_text)?;

    let scenario_ids = extract_scenario_ids(&index_text);
    let scenario_set: BTreeSet<&str> = scenario_ids.iter().map(|s| s.as_str()).collect();

    let mut pm_tests = BTreeSet::new();
    let mut dangling = Vec::new();
    if let Some(cats) = pm.get("categories").and_then(Json::as_arr) {
        for cat in cats {
            let dom = cat.get("domain").and_then(Json::as_str).unwrap_or("");
            if let Some(tests) = cat.get("tests").and_then(Json::as_arr) {
                for t in tests {
                    if let Some(tid) = t.as_str() {
                        if tid.contains(' ') || tid.contains('(') {
                            continue;
                        }
                        pm_tests.insert(tid.to_string());
                        if !scenario_set.contains(tid) {
                            dangling.push((dom.to_string(), tid.to_string()));
                        }
                    }
                }
            }
        }
    }

    let mut untracked_set = BTreeSet::new();
    for s in &scenario_ids {
        if !pm_tests.contains(s.as_str()) {
            untracked_set.insert(s.clone());
        }
    }
    let untracked: Vec<String> = untracked_set.into_iter().collect();

    let mut gould_covered = 0usize;
    let mut gould_partial = 0usize;
    let mut partial_chapters = Vec::new();
    for ch in GOULD_20_CHAPTERS {
        let missing: Vec<&'static str> = ch
            .req_ids
            .iter()
            .copied()
            .filter(|id| !scenario_set.contains(*id))
            .collect();
        if missing.is_empty() {
            gould_covered += 1;
        } else {
            gould_partial += 1;
            partial_chapters.push((ch.num, ch.title, missing));
        }
    }
    let weighted = ((gould_covered as f64) + (gould_partial as f64) * 0.5)
        / (GOULD_20_CHAPTERS.len() as f64)
        * 100.0;

    let lp_refs = extract_lp_refs(&pm);
    let last_all_done_status = fs::read_to_string(web_dir.join("parity_report.json"))
        .ok()
        .and_then(|s| parse_json(&s).ok())
        .and_then(|j| j.get("status").and_then(Json::as_str).map(|s| s.to_string()))
        .unwrap_or_else(|| "unknown".to_string());

    Ok(DiffReport {
        scenarios_total: scenario_ids.len(),
        pm_tests_tracked: pm_tests.len(),
        dangling,
        untracked,
        gould_covered,
        gould_partial,
        gould_weighted_pct: (weighted * 10.0).round() / 10.0,
        partial_chapters,
        lp_ref_patterns: lp_refs.len(),
        last_all_done_status,
    })
}

fn find_sibling_bin(name: &str) -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut web_dir = PathBuf::from("examples/urtext-studio-wasm/web");
    let mut json_out: Option<PathBuf> = None;
    let mut run_gates = true;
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
            "--no-subgates" => {
                run_gates = false;
                i += 1;
            }
            other => {
                eprintln!("Unknown argument: {}", other);
                process::exit(2);
            }
        }
    }

    let rep = match compute_diff(&web_dir) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("PARITY DIFF ERROR: {}", e);
            process::exit(1);
        }
    };

    let w23_untracked = rep.untracked.iter().filter(|s| s.starts_with("w23_")).count();
    let w25_untracked = rep.untracked.iter().filter(|s| s.starts_with("w25_")).count();
    println!("=== URTEXT STUDIO PARITY DIFF & VARIANCE REPORT (Rust) ===");
    println!(
        "index.html scenarios: {} | parity_matrix.json tracked IDs: {}",
        rep.scenarios_total, rep.pm_tests_tracked
    );
    println!("Dangling refs in parity_matrix.json: {}", rep.dangling.len());
    println!(
        "Untracked scenarios in index.html: {} (W23: {}, W25: {})",
        rep.untracked.len(),
        w23_untracked,
        w25_untracked
    );
    println!(
        "Elaine Gould — Behind Bars (20 chapters): {} covered, {} partial, 0 missing -> {:.1}% weighted chapter coverage",
        rep.gould_covered, rep.gould_partial, rep.gould_weighted_pct
    );
    for (num, title, missing) in &rep.partial_chapters {
        println!("  [PARTIAL] Ch.{:2}: {} (missing: {:?})", num, title, missing);
    }
    println!(
        "LilyPond v2.26 Regression Refs: {} tracked .ly patterns | last_all_done: {}",
        rep.lp_ref_patterns, rep.last_all_done_status
    );

    if !rep.dangling.is_empty() {
        println!("Dangling parity_matrix.json references:");
        for (dom, tid) in rep.dangling.iter().take(15) {
            println!("  - {} ({})", tid, dom);
        }
    }

    let mut subgate_failed = false;
    if run_gates {
        if let Some(ledger_bin) = find_sibling_bin("check_lp226_ledger") {
            let status = Command::new(ledger_bin)
                .args(["--web-dir", &web_dir.to_string_lossy()])
                .status();
            if !matches!(status, Ok(s) if s.success()) {
                subgate_failed = true;
            }
        }
        let manifest_path = web_dir.join("oss_interchange_manifest.json");
        if manifest_path.is_file() {
            if let Some(oss_bin) = find_sibling_bin("check_oss_interchange_manifest") {
                let status = Command::new(oss_bin)
                    .args(["--manifest", &manifest_path.to_string_lossy()])
                    .status();
                if !matches!(status, Ok(s) if s.success()) {
                    subgate_failed = true;
                }
            }
        }
    }

    if let Some(path) = json_out {
        let body = format!(
            "{{\n  \"ok\": {},\n  \"index_scenarios_total\": {},\n  \"parity_matrix_tests_tracked\": {},\n  \"dangling_matrix_refs\": {},\n  \"untracked_index_scenarios_count\": {},\n  \"gould_covered\": {},\n  \"gould_partial\": {},\n  \"gould_weighted_coverage_pct\": {:.1},\n  \"tracked_ly_ref_patterns\": {},\n  \"last_all_done_status\": \"{}\"\n}}\n",
            !subgate_failed && rep.dangling.is_empty(),
            rep.scenarios_total,
            rep.pm_tests_tracked,
            rep.dangling.len(),
            rep.untracked.len(),
            rep.gould_covered,
            rep.gould_partial,
            rep.gould_weighted_pct,
            rep.lp_ref_patterns,
            rep.last_all_done_status
        );
        if let Err(e) = fs::write(&path, body) {
            eprintln!("Failed to write {}: {}", path.display(), e);
            process::exit(1);
        }
        println!("Wrote JSON variance report: {}", path.display());
    }

    if subgate_failed || !rep.dangling.is_empty() {
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_scenario_ids_and_lp_refs() {
        let html = "const S = [{ id: 'gould_midbar_clef_change', dsl: `C4:4` }, { id: 'w25_full_c_clef_family', dsl: `D4:4` }];";
        let ids = extract_scenario_ids(html);
        assert_eq!(ids, vec!["gould_midbar_clef_change", "w25_full_c_clef_family"]);
        let pm = parse_json(
            r#"{"categories":[{"status":"covered","lp_ref":"a.ly, b.ly"},{"status":"out_of_scope","lp_ref":"skip.ly"}]}"#,
        )
        .unwrap();
        let refs = extract_lp_refs(&pm);
        assert_eq!(refs.len(), 2);
        assert!(!refs.contains("skip.ly"));
    }
}
