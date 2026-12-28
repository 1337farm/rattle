// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust procedural ABC notation source generator covering
// all 9 STRESS_BUCKETS (including pickup measure 0 and 3 multi-part topologies).
// Compiles with bare `rustc --edition 2021 -O -D warnings`.

use std::env;
use std::fs;
use std::process;

pub const STRESS_BUCKETS: [&str; 9] = [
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

pub fn build_abc_source(bucket: &str, seed: u64) -> Result<String, String> {
    let idx = (seed as usize) % 5;
    let clef = ["treble", "alto", "tenor", "bass", "treble"][idx];
    let body = match bucket {
        "rhythm_dots_tuplets" => format!(
            "M:4/4\nL:1/8\nK:C clef={clef}\n(3EFG A>B c2 z2 | (3dcB A2 G4 |]"
        ),
        "clefs_keys_accidentals" => format!(
            "M:4/4\nL:1/4\nK:E clef={clef}\nC ^C =C _D | E ^^F __G A |]"
        ),
        "extreme_meter_changes" => format!(
            "M:7/8\nL:1/8\nK:C clef={clef}\nG | ABc defg | M:5/4 A2 G2 F2 E2 D2 |]"
        ),
        "adversarial_stems_polyphony" => format!(
            "M:4/4\nL:1/4\nK:C clef={clef}\nV:1 stem=up\nc d e f | g2 f2 |]\nV:2 stem=down\nC B, C D | E2 D2 |]"
        ),
        "ornaments_dynamics" => format!(
            "M:4/4\nL:1/4\nK:C clef={clef}\n!pp! C !sfz! D !trill! !fermata! E !accent! F | !tenuto! G2 z2 |]"
        ),
        "lyrics_tempo_repeats" => format!(
            "M:4/4\nL:1/4\nQ:\"Allegro\" 1/4=120\nK:C clef={clef}\n|: C D E F | G2 E2 :|\nw: Ky-ri-e e-lei-son."
        ),
        "grand_staff_piano" => "%%score {1 | 2}\nM:4/4\nL:1/4\nK:C\nV:1 clef=treble\nG | c e g c' |]\nV:2 clef=bass\nz | C, G, C E |]".to_string(),
        "satb_choir_bracket" => "%%score [1 2 3 4]\nM:4/4\nL:1/4\nK:C\nV:1 clef=treble\nG | A B c2 |\nw: A-men.\nV:2 clef=treble\nE | F G G2 |\nV:3 clef=treble-8\nC | C D E2 |\nV:4 clef=bass\nC, | F, G, C,2 |]".to_string(),
        "trio_organ_mixed" => "%%score [1 {2 | 3}]\nM:4/4\nL:1/4\nK:C\nV:1 clef=treble\nE | F G A2 |\nV:2 clef=treble\nC | D E F2 |\nV:3 clef=bass\nC, | B,, C, F,,2 |]".to_string(),
        other => return Err(format!("Unknown stress bucket: {}", other)),
    };
    Ok(format!("X:{seed}\n{body}\n"))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut bucket = "grand_staff_piano".to_string();
    let mut seed: u64 = 40;
    let mut out_path: Option<String> = None;
    let mut check_all = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--bucket" => { i += 1; if let Some(v) = args.get(i) { bucket = v.clone(); } }
            "--seed" => {
                i += 1;
                let v = args.get(i).unwrap_or_else(|| { eprintln!("--seed requires a value"); process::exit(2); });
                seed = v.parse().unwrap_or_else(|e| { eprintln!("invalid --seed '{v}': {e}"); process::exit(2); });
            }
            "--out" => { i += 1; out_path = args.get(i).cloned(); }
            "--check-all" => check_all = true,
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }
    if check_all {
        for (idx, b) in STRESS_BUCKETS.iter().enumerate() {
            let s = build_abc_source(b, 40 + idx as u64).unwrap_or_else(|e| {
                eprintln!("FAIL: {}", e);
                process::exit(1);
            });
            assert!(s.starts_with("X:"));
        }
        println!("ABC_SOURCE_RS_OK: {}/{} STRESS_BUCKETS generated", STRESS_BUCKETS.len(), STRESS_BUCKETS.len());
        return;
    }
    let src = match build_abc_source(&bucket, seed) {
        Ok(s) => s,
        Err(e) => { eprintln!("FAIL: {}", e); process::exit(1); }
    };
    if let Some(op) = out_path {
        if let Err(e) = fs::write(&op, src) {
            eprintln!("FAIL: cannot write {}: {}", op, e);
            process::exit(1);
        }
    } else {
        print!("{}", src);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_all_9_abc_buckets() {
        for b in STRESS_BUCKETS {
            let s = build_abc_source(b, 40).unwrap();
            assert!(s.contains("K:"), "missing key header in {}", b);
        }
        assert!(build_abc_source("grand_staff_piano", 40).unwrap().contains("{1 | 2}"));
        assert!(build_abc_source("satb_choir_bracket", 42).unwrap().contains("[1 2 3 4]"));
        assert!(build_abc_source("trio_organ_mixed", 40).unwrap().contains("[1 {2 | 3}]"));
    }
}
