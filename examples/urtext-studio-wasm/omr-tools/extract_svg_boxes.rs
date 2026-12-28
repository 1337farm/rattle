// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust semantic SVG bounding-box extractor for Urtext Studio OMR v2.
// Replaces the SVG box parsing helpers in generate_vexflow_omr_tree.py and
// generate_musescore_omr_tree.py with a single fast pure-Rust CLI.

use std::env;
use std::fs;
use std::process;

#[derive(Debug, Clone, PartialEq)]
pub struct SvgBox {
    pub cls: &'static str,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub smufl_code: &'static str,
    pub elem_id: String,
    pub ambiguous_untagged: bool,
}

fn map_vexflow_class(tok: &str) -> Option<(&'static str, &'static str)> {
    match tok {
        "vf-clef" => Some(("clef", "E050")),
        "vf-stavenote" | "vf-notehead" => Some(("note", "E0A4")),
        "vf-accidental" => Some(("accid", "E262")),
        "vf-rest" => Some(("rest", "E4E5")),
        "vf-flag" => Some(("flag", "E240")),
        "vf-timesig" => Some(("meterSig", "E084")),
        "vf-keysig" => Some(("keySig", "E262")),
        "vf-beam" => Some(("beam", "")),
        "vf-barline" => Some(("barLine", "")),
        "vf-annotation" => Some(("syl", "")),
        _ => None,
    }
}

fn map_musescore_class(tok: &str) -> Option<(&'static str, &'static str)> {
    // Only assign SMuFL codes to unambiguous single-glyph MuseScore SVG classes.
    match tok {
        "Clef" => Some(("clef", "")),
        "Note" => Some(("note", "")),
        "NoteDot" => Some(("dots", "E1E7")),
        "Accidental" => Some(("accid", "")),
        "Rest" => Some(("rest", "")),
        "Hook" => Some(("flag", "")),
        "TimeSig" => Some(("meterSig", "")),
        "KeySig" => Some(("keySig", "")),
        "Beam" => Some(("beam", "")),
        "BarLine" => Some(("barLine", "")),
        "Dynamic" => Some(("dynam", "")),
        "Articulation" => Some(("artic", "")),
        "Fermata" => Some(("fermata", "E4C0")),
        "Lyrics" => Some(("syl", "")),
        "Tempo" => Some(("tempo", "")),
        _ => None,
    }
}

fn parse_numbers(s: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let is_start = b.is_ascii_digit()
            || ((b == b'-' || b == b'+')
                && i + 1 < bytes.len()
                && (bytes[i + 1].is_ascii_digit() || bytes[i + 1] == b'.'))
            || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit());
        if !is_start {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len()
            && (bytes[i].is_ascii_digit() || bytes[i] == b'.')
        {
            i += 1;
        }
        if let Ok(v) = s[start..i].parse::<f64>() {
            if v.is_finite() {
                out.push(v);
            }
        }
    }
    out
}

fn get_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    if let Some(pos) = tag.find(&needle) {
        let rest = &tag[pos + needle.len()..];
        if let Some(end) = rest.find('"') {
            return Some(&rest[..end]);
        }
    }
    let needle_sq = format!("{name}='");
    if let Some(pos) = tag.find(&needle_sq) {
        let rest = &tag[pos + needle_sq.len()..];
        if let Some(end) = rest.find('\'') {
            return Some(&rest[..end]);
        }
    }
    None
}

fn bbox_from_nums(nums: &[f64]) -> Option<(f64, f64, f64, f64)> {
    if nums.len() < 4 {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pair in nums.chunks_exact(2) {
        min_x = min_x.min(pair[0]);
        max_x = max_x.max(pair[0]);
        min_y = min_y.min(pair[1]);
        max_y = max_y.max(pair[1]);
    }
    if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
        Some((min_x, min_y, (max_x - min_x).max(1.0), (max_y - min_y).max(1.0)))
    } else {
        None
    }
}

fn group_staff_lines(mut ys: Vec<f64>, pw: f64, margin_frac: f64, prefix: &str, boxes: &mut Vec<SvgBox>) -> usize {
    if ys.is_empty() {
        return 0;
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut dedup = vec![ys[0]];
    for y in ys.into_iter().skip(1) {
        if (y - dedup[dedup.len() - 1]).abs() > 1.0 {
            dedup.push(y);
        }
    }
    let mut count = 0usize;
    let mut i = 0usize;
    while i + 4 < dedup.len() {
        let y0 = dedup[i];
        let y4 = dedup[i + 4];
        count += 1;
        boxes.push(SvgBox {
            cls: "staff",
            x: pw * margin_frac,
            y: y0,
            w: pw * (1.0 - 2.0 * margin_frac),
            h: (y4 - y0).max(4.0),
            smufl_code: "",
            elem_id: format!("{prefix}_staff_{count}"),
            ambiguous_untagged: false,
        });
        i += 5;
    }
    count
}

pub fn extract_svg_boxes(svg: &str, mode: &str) -> Result<((f64, f64), Vec<SvgBox>, usize), String> {
    if mode != "vexflow" && mode != "musescore" {
        return Err(format!("unknown mode: {mode} (expected vexflow or musescore)"));
    }
    let (mut pw, mut ph) = if mode == "vexflow" {
        (1000.0, 1400.0)
    } else {
        (2976.0, 4209.0)
    };

    if let Some(svg_start) = svg.find("<svg") {
        if let Some(svg_end) = svg[svg_start..].find('>') {
            let head = &svg[svg_start..svg_start + svg_end + 1];
            if mode == "musescore" {
                if let Some(vb) = get_attr(head, "viewBox") {
                    let nums = parse_numbers(vb);
                    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                        pw = nums[2];
                        ph = nums[3];
                    }
                }
            } else {
                if let Some(w) = get_attr(head, "width") {
                    if let Some(&v) = parse_numbers(w).first() {
                        if v > 0.0 {
                            pw = v;
                        }
                    }
                }
                if let Some(h) = get_attr(head, "height") {
                    if let Some(&v) = parse_numbers(h).first() {
                        if v > 0.0 {
                            ph = v;
                        }
                    }
                }
            }
        }
    }

    let mut boxes = Vec::new();
    let mut staff_ys = Vec::new();
    let mut idx = 0usize;
    let mut pos = 0usize;
    while let Some(lt) = svg[pos..].find('<') {
        let start = pos + lt;
        let Some(gt) = svg[start..].find('>') else { break };
        let tag = &svg[start..start + gt + 1];
        pos = start + gt + 1;

        if tag.starts_with("</") || tag.starts_with("<?") || tag.starts_with("<!") {
            continue;
        }
        let geom = get_attr(tag, "d").or_else(|| get_attr(tag, "points"));
        let cls_attr = get_attr(tag, "class").unwrap_or("");

        if mode == "vexflow" {
            if tag.starts_with("<path") {
                if let Some(d) = get_attr(tag, "d") {
                    let nums = parse_numbers(d);
                    if nums.len() == 4 && (nums[3] - nums[1]).abs() <= 0.5 && (nums[2] - nums[0]).abs() >= pw * 0.25 {
                        staff_ys.push(nums[1]);
                    }
                }
            }
            if let Some((mapped_cls, smufl)) = cls_attr.split_whitespace().find_map(map_vexflow_class) {
                if let Some(g) = geom {
                    if let Some((x, y, w, h)) = bbox_from_nums(&parse_numbers(g)) {
                        idx += 1;
                        let exact_cls = get_attr(tag, "data-urtext-cls").unwrap_or("");
                        let ambiguous = exact_cls.is_empty()
                            && matches!(mapped_cls, "clef" | "note" | "rest" | "meterSig" | "accid");
                        boxes.push(SvgBox {
                            cls: mapped_cls,
                            x,
                            y,
                            w,
                            h,
                            smufl_code: if !exact_cls.is_empty() || ambiguous { "" } else { smufl },
                            elem_id: format!("vf_{idx}"),
                            ambiguous_untagged: ambiguous,
                        });
                    }
                }
            }
        } else {
            let tokens: Vec<&str> = cls_attr.split_whitespace().collect();
            if tokens.contains(&"StaffLines") {
                if let Some(g) = geom {
                    if let Some((_x, y, w, _h)) = bbox_from_nums(&parse_numbers(g)) {
                        if w >= pw * 0.25 {
                            staff_ys.push(y);
                        }
                    }
                }
                continue;
            }
            if let Some((mapped_cls, smufl)) = tokens.iter().copied().find_map(map_musescore_class) {
                if let Some(g) = geom {
                    if let Some((x, y, w, h)) = bbox_from_nums(&parse_numbers(g)) {
                        idx += 1;
                        boxes.push(SvgBox {
                            cls: mapped_cls,
                            x,
                            y,
                            w,
                            h,
                            smufl_code: smufl,
                            elem_id: format!("ms_{idx}"),
                            ambiguous_untagged: false,
                        });
                    }
                }
            }
        }
    }

    let staff_count = if mode == "vexflow" {
        group_staff_lines(staff_ys, pw, 0.04, "vf", &mut boxes)
    } else {
        group_staff_lines(staff_ys, pw, 0.05, "ms", &mut boxes)
    };
    Ok(((pw, ph), boxes, staff_count))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() == 1 && args[0] == "--self-check" {
        let vf = r#"<svg width="1000" height="1400"><path d="M50 100 L950 100"/><path d="M50 110 L950 110"/><path d="M50 120 L950 120"/><path d="M50 130 L950 130"/><path d="M50 140 L950 140"/><path class="vf-notehead" d="M200 120 L212 130"/></svg>"#;
        let ms = r#"<svg viewBox="0 0 2976 4209"><polyline class="StaffLines" points="100,200 2800,200"/><polyline class="StaffLines" points="100,220 2800,220"/><polyline class="StaffLines" points="100,240 2800,240"/><polyline class="StaffLines" points="100,260 2800,260"/><polyline class="StaffLines" points="100,280 2800,280"/><path class="NoteDot" d="M300 220 L306 226"/></svg>"#;
        let (_, vb, vs) = extract_svg_boxes(vf, "vexflow").unwrap();
        let (_, mb, ms_cnt) = extract_svg_boxes(ms, "musescore").unwrap();
        assert_eq!(vs, 1);
        assert_eq!(ms_cnt, 1);
        assert_eq!(vb.len(), 2);
        assert_eq!(mb.len(), 2);
        println!("EXTRACT_SVG_BOXES_RS_OK: vexflow={} boxes/{} staff | musescore={} boxes/{} staff", vb.len(), vs, mb.len(), ms_cnt);
        return;
    }

    let mut mode = String::new();
    let mut input = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" if i + 1 < args.len() => {
                mode = args[i + 1].clone();
                i += 2;
            }
            "--in" if i + 1 < args.len() => {
                input = args[i + 1].clone();
                i += 2;
            }
            other => {
                eprintln!("unknown argument: {other}");
                process::exit(2);
            }
        }
    }
    if mode.is_empty() || input.is_empty() {
        eprintln!("usage: extract_svg_boxes --mode <vexflow|musescore> --in <file.svg> | --self-check");
        process::exit(2);
    }
    let svg = fs::read_to_string(&input).unwrap_or_else(|e| {
        eprintln!("failed to read {input}: {e}");
        process::exit(1);
    });
    let ((pw, ph), boxes, staves) = extract_svg_boxes(&svg, &mode).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
    println!(
        "{{\"mode\":\"{mode}\",\"page_w\":{pw},\"page_h\":{ph},\"staff_count\":{staves},\"box_count\":{}}}",
        boxes.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vexflow_and_marks_ambiguous_untagged() {
        let svg = r#"<svg width="800" height="600">
          <path d="M40 100 L760 100"/><path d="M40 110 L760 110"/>
          <path d="M40 120 L760 120"/><path d="M40 130 L760 130"/>
          <path d="M40 140 L760 140"/>
          <path class="vf-notehead" d="M120 120 L132 132"/>
          <path class="vf-beam" d="M132 90 L180 96"/>
        </svg>"#;
        let ((pw, ph), boxes, staves) = extract_svg_boxes(svg, "vexflow").unwrap();
        assert_eq!((pw, ph, staves), (800.0, 600.0, 1));
        let note = boxes.iter().find(|b| b.cls == "note").unwrap();
        assert!(note.ambiguous_untagged);
        assert_eq!(note.smufl_code, "");
    }

    #[test]
    fn parses_musescore_unambiguous_smufl() {
        let svg = r#"<svg viewBox="0 0 2000 3000">
          <path class="NoteDot" d="M400 500 L408 508"/>
          <path class="Fermata" d="M500 400 L540 420"/>
        </svg>"#;
        let ((pw, ph), boxes, staves) = extract_svg_boxes(svg, "musescore").unwrap();
        assert_eq!((pw, ph, staves), (2000.0, 3000.0, 0));
        assert_eq!(boxes[0].smufl_code, "E1E7");
        assert_eq!(boxes[1].smufl_code, "E4C0");
    }
}
