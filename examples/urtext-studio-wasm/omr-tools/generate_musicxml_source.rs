// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust procedural MusicXML 3.1 generator for Urtext Studio OMR v2.
// Covers all 9 STRESS_BUCKETS (including pickup measure 0 anacrusis and all 3 multi-part
// topologies: grand_staff_piano, satb_choir_bracket, trio_organ_mixed) and 5 C-clefs.

use std::env;
use std::fs;
use std::process;

const STRESS_BUCKETS: &[&str] = &[
    "clefs_keys_accidentals",
    "rhythm_dots_tuplets",
    "ornaments_dynamics",
    "extreme_meter_changes",
    "lyrics_tempo_repeats",
    "pickup_anacrusis",
    "grand_staff_piano",
    "satb_choir_bracket",
    "trio_organ_mixed",
];

const C_CLEF_LINES: &[(u8, &str)] = &[
    (1, "soprano"),
    (2, "mezzo"),
    (3, "alto"),
    (4, "tenor"),
    (5, "baritone"),
];

const SAMPLE_DYNAMICS: &[&str] = &["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "sfz", "fp"];
const SAMPLE_TEMPOS: &[&str] = &[
    "Allegro",
    "Andante",
    "Adagio",
    "Presto",
    "Moderato",
    "Largo",
];
const SAMPLE_SYLLABLES: &[&str] = &["la", "do", "re", "mi", "fa", "sol", "ti", "Ky", "ri", "e"];
const STEPS: &[&str] = &["C", "D", "E", "F", "G", "A", "B"];
const ALTERS: &[Option<i8>] = &[None, Some(1), Some(-1), Some(0), Some(2), Some(-2)];
const METERS: &[(u8, u8)] = &[(4, 4), (3, 4), (6, 8), (2, 4), (5, 4), (7, 8)];
const DURS: &[(u8, &str)] = &[
    (16, "whole"),
    (8, "half"),
    (4, "quarter"),
    (2, "eighth"),
    (1, "16th"),
];

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let s = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        Self(s)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound
    }

    fn range_i8(&mut self, lo: i8, hi: i8) -> i8 {
        let span = (hi - lo + 1) as usize;
        lo + (self.usize(span) as i8)
    }

    fn chance_pct(&mut self, pct: usize) -> bool {
        self.usize(100) < pct
    }
}

fn accidental_name(alt: i8) -> Option<&'static str> {
    match alt {
        1 => Some("sharp"),
        -1 => Some("flat"),
        0 => Some("natural"),
        2 => Some("double-sharp"),
        -2 => Some("flat-flat"),
        _ => None,
    }
}

fn build_part_measures(
    bucket: &str,
    rng: &mut Rng,
    default_clef_sign: &str,
    default_clef_line: u8,
    staves: u8,
    measure_count: u8,
) -> String {
    let fifths = rng.range_i8(-5, 5);
    let (beats, beat_type) = METERS[rng.usize(METERS.len())];
    let mut out = String::new();

    // Pickup measure 0 (anacrusis) when requested; first full measure is always 1.
    if bucket == "pickup_anacrusis" {
        let st = STEPS[rng.usize(STEPS.len())];
        let oct = rng.range_i8(3, 5);
        out.push_str(&format!(
            "<measure number=\"0\" implicit=\"yes\">\
             <attributes><divisions>4</divisions>\
             <key><fifths>{fifths}</fifths></key>\
             <time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>\
             <clef><sign>{default_clef_sign}</sign><line>{default_clef_line}</line></clef></attributes>\
             <note><pitch><step>{st}</step><octave>{oct}</octave></pitch>\
             <duration>4</duration><type>quarter</type></note></measure>"
        ));
    }

    for m in 1..=measure_count {
        let mut attrs = String::new();
        if m == 1 && bucket != "pickup_anacrusis" {
            let staves_xml = if staves > 1 {
                format!("<staves>{staves}</staves>")
            } else {
                String::new()
            };
            let clef_xml = if staves == 2 {
                "<clef number=\"1\"><sign>G</sign><line>2</line></clef>\
                 <clef number=\"2\"><sign>F</sign><line>4</line></clef>"
                    .to_string()
            } else {
                format!("<clef><sign>{default_clef_sign}</sign><line>{default_clef_line}</line></clef>")
            };
            attrs.push_str(&format!(
                "<attributes><divisions>4</divisions>\
                 <key><fifths>{fifths}</fifths></key>\
                 <time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>\
                 {staves_xml}{clef_xml}</attributes>"
            ));
        } else if bucket == "clefs_keys_accidentals" && m % 3 == 0 {
            let sign = ["G", "F", "C"][rng.usize(3)];
            let line = match sign {
                "G" => 2,
                "F" => 4,
                _ => rng.range_i8(1, 5) as u8,
            };
            attrs.push_str(&format!(
                "<attributes><clef><sign>{sign}</sign><line>{line}</line></clef></attributes>"
            ));
        } else if bucket == "extreme_meter_changes" && m % 2 == 0 {
            let (b2, bt2) = METERS[rng.usize(METERS.len())];
            attrs.push_str(&format!(
                "<attributes><time><beats>{b2}</beats><beat-type>{bt2}</beat-type></time></attributes>"
            ));
        }

        let mut dir_xml = String::new();
        if bucket == "ornaments_dynamics" {
            let dyn_tok = SAMPLE_DYNAMICS[rng.usize(SAMPLE_DYNAMICS.len())];
            dir_xml.push_str(&format!(
                "<direction><direction-type><dynamics><{dyn_tok}/></dynamics></direction-type></direction>"
            ));
        } else if bucket == "lyrics_tempo_repeats" && m == 1 {
            let tw = SAMPLE_TEMPOS[rng.usize(SAMPLE_TEMPOS.len())];
            dir_xml.push_str(&format!(
                "<direction><direction-type><words>{tw}</words></direction-type></direction>"
            ));
        }

        let mut notes_xml = String::new();
        for ni in 0..4 {
            let (dur_val, dur_type) = DURS[rng.usize(DURS.len())];
            let staff_tag = if staves > 1 {
                let s = 1 + (ni % (staves as usize));
                format!("<staff>{s}</staff>")
            } else {
                String::new()
            };
            if rng.chance_pct(22) {
                notes_xml.push_str(&format!(
                    "<note><rest/><duration>{dur_val}</duration><type>{dur_type}</type>{staff_tag}</note>"
                ));
                continue;
            }
            let st = STEPS[rng.usize(STEPS.len())];
            let oct = rng.range_i8(2, 6);
            let alt = ALTERS[rng.usize(ALTERS.len())];
            let alt_xml = alt
                .map(|a| format!("<alter>{a}</alter>"))
                .unwrap_or_default();
            let acc_xml = alt
                .and_then(accidental_name)
                .map(|name| format!("<accidental>{name}</accidental>"))
                .unwrap_or_default();
            let dot_xml = if bucket == "rhythm_dots_tuplets" && rng.chance_pct(40) {
                "<dot/><dot/>"
            } else {
                ""
            };
            let slur_xml = if ni == 0 && rng.chance_pct(35) {
                "<notations><slur type=\"start\" number=\"1\"/></notations>"
            } else if ni == 3 && rng.chance_pct(35) {
                "<notations><slur type=\"stop\" number=\"1\"/></notations>"
            } else {
                ""
            };
            let lyr_xml = if bucket == "lyrics_tempo_repeats" {
                format!(
                    "<lyric><text>{}</text></lyric>",
                    SAMPLE_SYLLABLES[rng.usize(SAMPLE_SYLLABLES.len())]
                )
            } else {
                String::new()
            };
            notes_xml.push_str(&format!(
                "<note><pitch><step>{st}</step>{alt_xml}<octave>{oct}</octave></pitch>\
                 <duration>{dur_val}</duration><type>{dur_type}</type>{dot_xml}{acc_xml}{staff_tag}{slur_xml}{lyr_xml}</note>"
            ));
        }

        out.push_str(&format!(
            "<measure number=\"{m}\">{attrs}{dir_xml}{notes_xml}</measure>"
        ));
    }

    out
}

pub fn generate_musicxml(bucket: &str, seed: u64) -> Result<String, String> {
    if !STRESS_BUCKETS.contains(&bucket) {
        return Err(format!("unknown bucket: {bucket}"));
    }
    let mut rng = Rng::new(seed);
    let (c_line, _c_name) = C_CLEF_LINES[rng.usize(C_CLEF_LINES.len())];

    let (part_list, parts_xml) = match bucket {
        "grand_staff_piano" => {
            let p = build_part_measures(bucket, &mut rng, "G", 2, 2, 8);
            (
                "<score-part id=\"P1\"><part-name>Piano</part-name></score-part>".to_string(),
                format!("<part id=\"P1\">{p}</part>"),
            )
        }
        "satb_choir_bracket" => {
            let specs = [
                ("P1", "Soprano", "G", 2),
                ("P2", "Alto", "C", 3),
                ("P3", "Tenor", "C", 4),
                ("P4", "Bass", "F", 4),
            ];
            let mut pl = String::from("<part-group type=\"start\" number=\"1\"><group-symbol>bracket</group-symbol></part-group>");
            let mut ps = String::new();
            for (id, name, sign, line) in specs {
                pl.push_str(&format!(
                    "<score-part id=\"{id}\"><part-name>{name}</part-name></score-part>"
                ));
                let m = build_part_measures(bucket, &mut rng, sign, line, 1, 6);
                ps.push_str(&format!("<part id=\"{id}\">{m}</part>"));
            }
            pl.push_str("<part-group type=\"stop\" number=\"1\"/>");
            (pl, ps)
        }
        "trio_organ_mixed" => {
            let p1 = build_part_measures(bucket, &mut rng, "G", 2, 2, 6);
            let p2 = build_part_measures(bucket, &mut rng, "F", 4, 1, 6);
            (
                "<part-group type=\"start\" number=\"1\"><group-symbol>brace</group-symbol></part-group>\
                 <score-part id=\"P1\"><part-name>Manuals</part-name></score-part>\
                 <part-group type=\"stop\" number=\"1\"/>\
                 <score-part id=\"P2\"><part-name>Pedal</part-name></score-part>"
                    .to_string(),
                format!("<part id=\"P1\">{p1}</part><part id=\"P2\">{p2}</part>"),
            )
        }
        _ => {
            let p = build_part_measures(bucket, &mut rng, "C", c_line, 1, 8);
            (
                "<score-part id=\"P1\"><part-name>Score</part-name></score-part>".to_string(),
                format!("<part id=\"P1\">{p}</part>"),
            )
        }
    };

    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <score-partwise version=\"3.1\">\n\
         \x20 <part-list>{part_list}</part-list>\n\
         \x20 {parts_xml}\n\
         </score-partwise>\n"
    ))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut bucket: Option<String> = None;
    let mut seed: u64 = 42;
    let mut out_path: Option<String> = None;
    let mut check_all = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bucket" if i + 1 < args.len() => {
                bucket = Some(args[i + 1].clone());
                i += 2;
            }
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or_else(|e| { eprintln!("invalid --seed '{}': {e}", args[i + 1]); process::exit(2); });
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--check-all" => {
                check_all = true;
                i += 1;
            }
            other => {
                eprintln!("unknown argument: {other}");
                process::exit(2);
            }
        }
    }

    if check_all {
        for (idx, b) in STRESS_BUCKETS.iter().enumerate() {
            let xml = match generate_musicxml(b, 100 + idx as u64) {
                Ok(x) => x,
                Err(e) => {
                    eprintln!("FAILED bucket {b}: {e}");
                    process::exit(1);
                }
            };
            if !xml.contains("<score-partwise") || !xml.contains("<measure number=\"1\"") {
                eprintln!("INVALID XML for bucket {b}");
                process::exit(1);
            }
        }
        println!(
            "MUSICXML_SOURCE_RS_OK: {}/{} STRESS_BUCKETS generated",
            STRESS_BUCKETS.len(),
            STRESS_BUCKETS.len()
        );
        return;
    }

    let b = bucket.unwrap_or_else(|| "clefs_keys_accidentals".to_string());
    let xml = generate_musicxml(&b, seed).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
    if let Some(path) = out_path {
        fs::write(&path, xml).unwrap_or_else(|e| {
            eprintln!("failed to write {path}: {e}");
            process::exit(1);
        });
    } else {
        print!("{xml}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_all_nine_buckets_with_conventions() {
        for (idx, b) in STRESS_BUCKETS.iter().enumerate() {
            let xml = generate_musicxml(b, 7 + idx as u64).expect("valid bucket");
            assert!(xml.contains("<?xml version=\"1.0\""));
            assert!(xml.contains("<score-partwise version=\"3.1\">"));
            assert!(xml.contains("<measure number=\"1\""));
            if *b == "pickup_anacrusis" {
                assert!(xml.contains("<measure number=\"0\" implicit=\"yes\""));
            }
            if *b == "grand_staff_piano" {
                assert!(xml.contains("<staves>2</staves>"));
            }
            if *b == "satb_choir_bracket" {
                assert!(xml.contains("<group-symbol>bracket</group-symbol>"));
                assert!(xml.contains("<part id=\"P4\">"));
            }
            if *b == "trio_organ_mixed" {
                assert!(xml.contains("<group-symbol>brace</group-symbol>"));
                assert!(xml.contains("<part-name>Pedal</part-name>"));
            }
        }
        assert!(generate_musicxml("not_a_bucket", 1).is_err());
    }
}
