// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust procedural LilyPond (.ly) source generator covering
// all 9 STRESS_BUCKETS (including pickup measure 0 and 3 multi-part topologies:
// grand_staff_piano, satb_choir_bracket, trio_organ_mixed).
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

const C_CLEF_NAMES: [&str; 5] = ["soprano", "mezzosoprano", "alto", "tenor", "baritone"];
const TEMPO_CHOICES: [&str; 6] = ["Allegro", "Andante", "Adagio", "Presto", "Moderato", "Vivace"];

pub fn build_lilypond_source(bucket: &str, seed: u64) -> Result<String, String> {
    let c_ly = C_CLEF_NAMES[(seed as usize) % C_CLEF_NAMES.len()];
    let tempo = TEMPO_CHOICES[(seed as usize) % TEMPO_CHOICES.len()];
    let body = match bucket {
        "rhythm_dots_tuplets" => format!(
            "\\new Staff {{ \\clef treble \\time 4/4 \\tempo \"{tempo}\" \
c'2... d'16 | \\tuplet 3/2 {{ e'8 f' g' }} \\tuplet 5/4 {{ a'16 b' c'' b' a' }} g'4 r4 | \
f'2.. g'8 | a'1 | }}"
        ),
        "clefs_keys_accidentals" => format!(
            "\\new Staff {{ \\clef {c_ly} \\key e \\major \\time 4/4 \\tempo \"{tempo}\" \
c'4 cis'4 cisis'4 d'4 | \\clef bass e,4 ees,4 eeses,4 f,4 | \\clef treble g'4 gis'4 g'4 r4 | }}"
        ),
        "extreme_meter_changes" => format!(
            "\\new Staff {{ \\clef treble \\time 7/8 \\partial 8 \\tempo \"{tempo}\" \
g'8 | a'8 b'8 c''8 d''8 e''8 f''8 g''8 | \\time 5/4 a'4 g'4 f'4 e'4 d'4 | \\time 3/8 c'8 r8 e'8 | }}"
        ),
        "adversarial_stems_polyphony" => format!(
            "\\new Staff {{ \\clef treble \\time 4/4 \\tempo \"{tempo}\" \
<< {{ \\voiceOne c''4 d''4 e''4 f''4 | g''2 f''2 }} \\\\ {{ \\voiceTwo c'4 b4 c'4 d'4 | e'2 d'2 }} >> | }}"
        ),
        "ornaments_dynamics" => format!(
            "\\new Staff {{ \\clef treble \\time 4/4 \\tempo \"{tempo}\" \
c'4\\pp\\< d'4 e'4\\sfz f'4\\! | g'4\\trill\\fermata a'4-. b'4-> c''4-- | }}"
        ),
        "lyrics_tempo_repeats" => format!(
            "\\new Staff {{ \\new Voice = \"mel\" {{ \\clef treble \\time 4/4 \\tempo \"{tempo}\" \
\\repeat volta 2 {{ c'4 d'4 e'4 f'4 | g'2 e'2 | }} }} }} \
\\new Lyrics \\lyricsto \"mel\" {{ Ky -- ri -- e e -- lei -- son. }}"
        ),
        "grand_staff_piano" => format!(
            "\\new PianoStaff << \
\\new Staff {{ \\clef treble \\time 4/4 \\partial 4 \\tempo \"{tempo}\" g'4 | c''4 e''4 g''4 c'''4 | }} \
\\new Staff {{ \\clef bass \\time 4/4 \\partial 4 r4 | c4 g4 c'4 e'4 | }} >>"
        ),
        "satb_choir_bracket" => format!(
            "\\new ChoirStaff << \
\\new Staff {{ \\new Voice = \"s\" {{ \\clef treble \\time 4/4 \\partial 4 \\tempo \"{tempo}\" g'4 | a'4 b'4 c''2 | }} }} \
\\new Lyrics \\lyricsto \"s\" {{ A -- men, a -- men. }} \
\\new Staff {{ \\clef treble \\time 4/4 \\partial 4 e'4 | f'4 g'4 g'2 | }} \
\\new Staff {{ \\clef \"treble_8\" \\time 4/4 \\partial 4 c'4 | c'4 d'4 e'2 | }} \
\\new Staff {{ \\clef bass \\time 4/4 \\partial 4 c4 | f4 g4 c2 | }} >>"
        ),
        "trio_organ_mixed" => format!(
            "<< \
\\new Staff {{ \\clef treble \\time 4/4 \\partial 4 \\tempo \"{tempo}\" e'4 | f'4 g'4 a'2 | }} \
\\new PianoStaff << \
\\new Staff {{ \\clef treble \\time 4/4 \\partial 4 c'4 | d'4 e'4 f'2 | }} \
\\new Staff {{ \\clef bass \\time 4/4 \\partial 4 c4 | b,4 c4 f,2 | }} >> >>"
        ),
        other => return Err(format!("Unknown stress bucket: {}", other)),
    };

    Ok(format!(
        "\\version \"2.24.0\"\n\\score {{\n  {body}\n  \\layout {{ indent = 0\\mm }}\n}}\n"
    ))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut bucket = "grand_staff_piano".to_string();
    let mut seed: u64 = 40;
    let mut out_path: Option<String> = None;
    let mut list_all = false;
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
            "--check-all" => list_all = true,
            other => { eprintln!("Unknown flag: {}", other); process::exit(2); }
        }
        i += 1;
    }

    if list_all {
        for (idx, b) in STRESS_BUCKETS.iter().enumerate() {
            let src = build_lilypond_source(b, 40 + idx as u64).unwrap_or_else(|e| {
                eprintln!("FAIL: {}", e);
                process::exit(1);
            });
            assert!(src.contains("\\version \"2.24.0\""));
        }
        println!("LILYPOND_SOURCE_RS_OK: {}/{} STRESS_BUCKETS generated", STRESS_BUCKETS.len(), STRESS_BUCKETS.len());
        return;
    }

    let src = match build_lilypond_source(&bucket, seed) {
        Ok(s) => s,
        Err(e) => { eprintln!("FAIL: {}", e); process::exit(1); }
    };
    if let Some(op) = out_path {
        if let Err(e) = fs::write(&op, &src) {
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
    fn generates_all_9_buckets_and_multipart_topologies() {
        for b in STRESS_BUCKETS {
            let s = build_lilypond_source(b, 40).unwrap();
            assert!(s.contains("\\score"), "missing \\score in {}", b);
        }
        assert!(build_lilypond_source("grand_staff_piano", 40).unwrap().contains("\\new PianoStaff"));
        let satb = build_lilypond_source("satb_choir_bracket", 42).unwrap();
        assert!(satb.contains("\\new ChoirStaff") && satb.contains("\\new Lyrics"));
        let trio = build_lilypond_source("trio_organ_mixed", 40).unwrap();
        assert!(trio.contains("\\new PianoStaff") && trio.contains("\\clef bass"));
    }
}
