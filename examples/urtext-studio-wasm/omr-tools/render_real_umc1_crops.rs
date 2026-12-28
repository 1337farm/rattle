// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency, #![forbid(unsafe_code)] pure Rust real-engraving UMC1 builder.
// Drives real music engravers (LilyPond, MuseScore, abcm2ps) into binary P5 PGM
// glyph crops for all 32 exact Urtext Studio OMR classes (0..31), separates real
// ink vs. staff-line masks, applies physical print/scan degradations, and packs
// balanced UMC1 (64x48x2) shards ready for `t2a_metal_trainer`.

#![forbid(unsafe_code)]

use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process;

const UMC1_MAGIC: u32 = 0x3143_4D55; // "UMC1" LE
const H: usize = 64;
const W: usize = 48;
const C: usize = 2;
const NUM_CLASSES: usize = 32;
const PIX_COUNT: usize = H * W;
const PIX_BYTES: usize = H * W * C;
const REC_BYTES: usize = 4 + PIX_BYTES;
const HDR_BYTES: usize = 32;

/// Exact 32-class LilyPond engraving specs (Emmentaler/Feta real music font).
pub const CLASS_LY_SPECS: [(u8, &str, &str); NUM_CLASSES] = [
    (0, "clef_treble", "\\clef treble s4"),
    (1, "clef_bass", "\\clef bass s4"),
    (2, "clef_alto", "\\clef alto s4"),
    (3, "clef_tenor", "\\clef tenor s4"),
    (4, "acc_sharp", "\\clef treble cis'4"),
    (5, "acc_flat", "\\clef treble ces'4"),
    (6, "acc_natural", "\\clef treble \\key g \\major f'4"),
    (7, "acc_double_sharp", "\\clef treble cisis'4"),
    (8, "acc_double_flat", "\\clef treble ceses'4"),
    (9, "nh_solid", "\\clef treble c'4"),
    (10, "nh_half", "\\clef treble c'2"),
    (11, "nh_whole", "\\clef treble c'1"),
    (12, "rest_1_2", "\\clef treble r2"),
    (13, "rest_4", "\\clef treble r4"),
    (14, "rest_8", "\\clef treble r8"),
    (15, "rest_16_plus", "\\clef treble r16"),
    (16, "flag_8", "\\clef treble c'8"),
    (17, "flag_16", "\\clef treble c'16"),
    (18, "flag_32_plus", "\\clef treble c'32"),
    (19, "digit_2", "\\clef treble \\time 2/4 s4"),
    (20, "digit_3", "\\clef treble \\time 3/4 s4"),
    (21, "digit_4", "\\clef treble \\numericTimeSignature \\time 4/4 s4"),
    (22, "digit_6", "\\clef treble \\time 6/8 s4"),
    (23, "digit_8", "\\clef treble \\time 8/8 s4"),
    (24, "time_C", "\\clef treble \\defaultTimeSignature \\time 4/4 s4"),
    (25, "dyn_p", "\\clef treble c'4\\p"),
    (26, "dyn_f", "\\clef treble c'4\\f"),
    (27, "dyn_mp_mf", "\\clef treble c'4\\mf"),
    (28, "dyn_pp_ff", "\\clef treble c'4\\ff"),
    (29, "NONE_DUST_STAFF", "\\omit Staff.Clef \\omit Staff.TimeSignature s1"),
    (30, "TEXT_LYRIC", "\\new Voice = \"v\" { \\clef treble c'4 } \\new Lyrics \\lyricsto \"v\" { La }"),
    (31, "OTHER_SYMBOL", "\\clef treble c'4\\fermata"),
];

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        let s = seed ^ 0x9E37_79B9_7F4A_7C15;
        Self {
            state: if s == 0 { 0x9E37_79B9_7F4A_7C15 } else { s },
        }
    }

    #[inline]
    fn next_u(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        let scaled = x.wrapping_mul(2_685_821_657_736_338_717) >> 40;
        (scaled as f32) * (1.0 / ((1u64 << 24) as f32))
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_u()
    }

    fn normal(&mut self) -> f32 {
        let u1 = self.next_u().max(1e-6);
        (-2.0 * u1.ln()).sqrt() * (6.283_185_3 * self.next_u()).cos()
    }
}

#[derive(Clone)]
pub struct GrayImage {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// Parses binary PGM (P5, maxval 255) with optional `#` comment lines.
pub fn parse_pgm(bytes: &[u8]) -> Result<GrayImage, String> {
    let mut i = 0usize;
    let skip_ws_comments = |idx: &mut usize| {
        while *idx < bytes.len() {
            let b = bytes[*idx];
            if b.is_ascii_whitespace() {
                *idx += 1;
            } else if b == b'#' {
                while *idx < bytes.len() && bytes[*idx] != b'\n' {
                    *idx += 1;
                }
            } else {
                break;
            }
        }
    };
    let next_tok = |idx: &mut usize| -> Result<String, String> {
        skip_ws_comments(idx);
        let start = *idx;
        while *idx < bytes.len() && !bytes[*idx].is_ascii_whitespace() && bytes[*idx] != b'#' {
            *idx += 1;
        }
        if *idx == start {
            return Err("unexpected EOF in PGM header".to_string());
        }
        Ok(String::from_utf8_lossy(&bytes[start..*idx]).to_string())
    };
    let magic = next_tok(&mut i)?;
    if magic != "P5" {
        return Err(format!("unsupported PGM magic: {magic} (expected P5)"));
    }
    let w: usize = next_tok(&mut i)?.parse().map_err(|_| "invalid PGM width")?;
    let h: usize = next_tok(&mut i)?.parse().map_err(|_| "invalid PGM height")?;
    let maxval: u32 = next_tok(&mut i)?.parse().map_err(|_| "invalid PGM maxval")?;
    if maxval != 255 || w == 0 || h == 0 {
        return Err(format!("unsupported PGM geometry w={w} h={h} maxval={maxval}"));
    }
    if i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let expected = w.checked_mul(h).ok_or("PGM size overflow")?;
    if bytes.len().saturating_sub(i) < expected {
        return Err(format!("truncated PGM pixels: got {}, need {expected}", bytes.len().saturating_sub(i)));
    }
    Ok(GrayImage {
        w,
        h,
        data: bytes[i..i + expected].to_vec(),
    })
}

pub fn encode_pgm(img: &GrayImage) -> Vec<u8> {
    let mut out = format!("P5\n{} {}\n255\n", img.w, img.h).into_bytes();
    out.extend_from_slice(&img.data);
    out
}

/// Bilinear resize + auto-invert (ensures dark ink on white paper -> [0=paper, 1=ink]).
pub fn resize_to_crop(src: &GrayImage) -> [f32; PIX_COUNT] {
    let mut out = [0.0f32; PIX_COUNT];
    let mut sum = 0.0f64;
    for &p in &src.data {
        sum += p as f64;
    }
    let mean = sum / (src.data.len() as f64);
    let white_bg = mean > 127.5;
    // Uniform aspect-preserving scale + centered white-paper padding (prevents glyph distortion).
    let scale = (W as f32 / src.w as f32).min(H as f32 / src.h as f32);
    let draw_w = (src.w as f32 * scale).max(1.0);
    let draw_h = (src.h as f32 * scale).max(1.0);
    let pad_x = (W as f32 - draw_w) * 0.5;
    let pad_y = (H as f32 - draw_h) * 0.5;
    for y in 0..H {
        let py = y as f32 + 0.5 - pad_y;
        if py < 0.0 || py >= draw_h { continue; }
        let sy = (py / scale - 0.5).clamp(0.0, (src.h - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(src.h - 1);
        let wy = sy - y0 as f32;
        for x in 0..W {
            let px = x as f32 + 0.5 - pad_x;
            if px < 0.0 || px >= draw_w { continue; }
            let sx = (px / scale - 0.5).clamp(0.0, (src.w - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(src.w - 1);
            let wx = sx - x0 as f32;
            let v00 = src.data[y0 * src.w + x0] as f32;
            let v01 = src.data[y0 * src.w + x1] as f32;
            let v10 = src.data[y1 * src.w + x0] as f32;
            let v11 = src.data[y1 * src.w + x1] as f32;
            let v0 = v00 + (v01 - v00) * wx;
            let v1 = v10 + (v11 - v10) * wx;
            let gray = (v0 + (v1 - v0) * wy) / 255.0;
            out[y * W + x] = if white_bg { 1.0 - gray } else { gray }.clamp(0.0, 1.0);
        }
    }
    out
}

/// Estimates horizontal staff-line mask directly from real engraved pixel rows.
pub fn extract_staff_mask(ink: &[f32; PIX_COUNT]) -> [f32; PIX_COUNT] {
    let mut staff = [0.0f32; PIX_COUNT];
    for y in 0..H {
        let mut row_hits = 0usize;
        for x in 0..W {
            if ink[y * W + x] > 0.25 {
                row_hits += 1;
            }
        }
        if row_hits * 100 >= W * 55 {
            for x in 0..W {
                staff[y * W + x] = ink[y * W + x].max(0.5);
            }
        }
    }
    staff
}

fn augment_real_crop(ink: &mut [f32; PIX_COUNT], art_rate: f32, rng: &mut Rng) {
    // 1) Fade / toner dropout
    if rng.next_u() < art_rate * 0.40 {
        let fade = rng.range(0.55, 0.95);
        for px in ink.iter_mut() {
            *px *= fade;
        }
    }
    // 2) Mild ink bleed (4-neighbor max dilation)
    if rng.next_u() < art_rate * 0.35 {
        let tmp = *ink;
        let strength = rng.range(0.20, 0.60);
        for y in 1..(H - 1) {
            for x in 1..(W - 1) {
                let m = tmp[(y - 1) * W + x]
                    .max(tmp[(y + 1) * W + x])
                    .max(tmp[y * W + x - 1])
                    .max(tmp[y * W + x + 1]);
                let idx = y * W + x;
                if m * strength > ink[idx] {
                    ink[idx] = m * strength;
                }
            }
        }
    }
    // 3) Page-curl lighting gradient
    if rng.next_u() < art_rate * 0.50 {
        let gx = rng.range(-0.18, 0.18);
        let gy = rng.range(-0.18, 0.18);
        for y in 0..H {
            let sy = gy * ((y as f32) / (H as f32) - 0.5);
            for x in 0..W {
                let sx = gx * ((x as f32) / (W as f32) - 0.5);
                ink[y * W + x] = (ink[y * W + x] + sx + sy).clamp(0.0, 1.0);
            }
        }
    }
    // 4) Scanner noise
    if rng.next_u() < art_rate * 0.65 {
        let sig = rng.range(0.015, 0.06);
        for px in ink.iter_mut() {
            *px = (*px + rng.normal() * sig).clamp(0.0, 1.0);
        }
    }
}

fn tool_exists(bin: &str) -> bool {
    if bin.is_empty() || bin.contains('/') {
        return Path::new(bin).is_file();
    }
    let Some(path_var) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

fn emit_ly_manifest(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    for &(cls, name, body) in &CLASS_LY_SPECS {
        let ly = format!(
            "\\version \"2.24.0\"\n#(set-global-staff-size 26)\n\\paper {{\n  indent = 0\\mm\n  line-width = 48\\mm\n  paper-width = 48\\mm\n  paper-height = 36\\mm\n  top-margin = 2\\mm\n  bottom-margin = 2\\mm\n  left-margin = 2\\mm\n  right-margin = 2\\mm\n  page-breaking = #ly:one-line-breaking\n}}\n\\header {{ tagline = ##f }}\n\\score {{\n  \\new Staff {{ {body} }}\n  \\layout {{ \\context {{ \\Score \\omit BarNumber }} }}\n}}\n"
        );
        let path = dir.join(format!("c{cls:02}_{name}.ly"));
        fs::write(&path, ly).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    println!("LY_MANIFEST_OK dir={} classes={NUM_CLASSES}", dir.display());
    Ok(())
}

fn parse_class_from_name(name: &str) -> Option<u8> {
    let b = name.as_bytes();
    if b.len() >= 3 && b[0] == b'c' && b[1].is_ascii_digit() && b[2].is_ascii_digit() {
        let v = (b[1] - b'0') * 10 + (b[2] - b'0');
        if (v as usize) < NUM_CLASSES {
            return Some(v);
        }
    }
    None
}

pub fn pack_balanced_from_pools(
    pools: &[Vec<GrayImage>; NUM_CLASSES],
    out_path: &Path,
    count: u32,
    seed: u64,
    art_rate: f32,
) -> Result<usize, String> {
    if !art_rate.is_finite() || !(0.0..=1.0).contains(&art_rate) {
        return Err("artifact_rate must be finite and in [0.0, 1.0]".to_string());
    }
    for cls in 0..NUM_CLASSES {
        if pools[cls].is_empty() {
            return Err(format!("missing real crop(s) for class {cls} ({})", CLASS_LY_SPECS[cls].1));
        }
    }
    let f = File::create(out_path).map_err(|e| format!("create {}: {e}", out_path.display()))?;
    let mut w = BufWriter::with_capacity(1024 * 1024, f);
    let hdr: [u32; 8] = [UMC1_MAGIC, 1, count, H as u32, W as u32, C as u32, NUM_CLASSES as u32, 0];
    for word in hdr {
        w.write_all(&word.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    let mut rng = Rng::new(seed);
    let mut pix = [0u8; PIX_BYTES];
    for i in 0..count {
        let cls = (i as usize) % NUM_CLASSES;
        let pool = &pools[cls];
        let pick = ((rng.next_u() * (pool.len() as f32)) as usize).min(pool.len() - 1);
        let mut ink = resize_to_crop(&pool[pick]);
        let staff = extract_staff_mask(&ink);
        augment_real_crop(&mut ink, art_rate, &mut rng);
        for (dst, (&iv, &sv)) in pix.chunks_exact_mut(2).zip(ink.iter().zip(staff.iter())) {
            dst[0] = (iv.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            dst[1] = (sv.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        w.write_all(&[cls as u8, 0, 0, 0]).map_err(|e| e.to_string())?;
        w.write_all(&pix).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(HDR_BYTES + (count as usize) * REC_BYTES)
}

fn load_pgm_pools(dir: &Path) -> Result<[Vec<GrayImage>; NUM_CLASSES], String> {
    let mut pools: [Vec<GrayImage>; NUM_CLASSES] = std::array::from_fn(|_| Vec::new());
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("pgm") {
            continue;
        }
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if let Some(cls) = parse_class_from_name(fname) {
            let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
            let img = parse_pgm(&bytes)?;
            pools[cls as usize].push(img);
        }
    }
    Ok(pools)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        let tools = ["node", "chromium", "google-chrome", "chromium-browser", "verovio", "lilypond", "musescore3", "mscore3", "musescore4", "mscore", "musescore", "abcm2ps", "abc2svg", "rsvg-convert", "pdftoppm", "gs", "magick", "convert"];
        for t in tools {
            println!("TOOL {t}={}", if tool_exists(t) { "yes" } else { "no" });
        }
        return;
    }
    if args.iter().any(|a| a == "--self-test") {
        let mut pools: [Vec<GrayImage>; NUM_CLASSES] = std::array::from_fn(|_| Vec::new());
        for cls in 0..NUM_CLASSES {
            let mut data = vec![255u8; 48 * 64];
            // Draw horizontal staff lines + class-dependent ink bar
            for sy in [16usize, 23, 30, 37, 44] {
                for x in 0..48 {
                    data[sy * 48 + x] = 90;
                }
            }
            let x0 = 8 + (cls % 24);
            for y in 14..46 {
                data[y * 48 + x0] = 10;
            }
            let encoded = encode_pgm(&GrayImage { w: 48, h: 64, data });
            let parsed = parse_pgm(&encoded).expect("valid P5 PGM");
            pools[cls].push(parsed);
        }
        let tmp = env::temp_dir().join(format!("umc1_real_self_test_{}.umc1", process::id()));
        let bytes = pack_balanced_from_pools(&pools, &tmp, 256, 42, 0.85).expect("pack ok");
        let _ = fs::remove_file(&tmp);
        assert_eq!(bytes, HDR_BYTES + 256 * REC_BYTES);
        println!("RENDER_REAL_UMC1_SELF_TEST_OK classes={NUM_CLASSES} count=256 bytes={bytes} unsafe=forbidden");
        return;
    }

    let mut emit_dir: Option<PathBuf> = None;
    let mut pgm_dir: Option<PathBuf> = None;
    let mut out_path = PathBuf::from("real_train.umc1");
    let mut count: u32 = 100_032;
    let mut seed: u64 = 1337;
    let mut art_rate: f32 = 0.85;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--emit-ly-manifest" if i + 1 < args.len() => { emit_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--import-pgm-dir" if i + 1 < args.len() => { pgm_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--out" if i + 1 < args.len() => { out_path = PathBuf::from(&args[i + 1]); i += 2; }
            "--count" if i + 1 < args.len() => {
                count = args[i + 1].parse().unwrap_or_else(|e| { eprintln!("invalid --count '{}': {e}", args[i + 1]); process::exit(2); });
                i += 2;
            }
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or_else(|e| { eprintln!("invalid --seed '{}': {e}", args[i + 1]); process::exit(2); });
                i += 2;
            }
            "--artifact-rate" if i + 1 < args.len() => {
                art_rate = args[i + 1].parse().unwrap_or_else(|e| { eprintln!("invalid --artifact-rate '{}': {e}", args[i + 1]); process::exit(2); });
                i += 2;
            }
            other => { eprintln!("unknown arg: {other}"); process::exit(2); }
        }
    }

    if let Some(d) = emit_dir {
        if let Err(e) = emit_ly_manifest(&d) {
            eprintln!("FAIL: {e}");
            process::exit(1);
        }
        return;
    }
    if let Some(d) = pgm_dir {
        let pools = load_pgm_pools(&d).unwrap_or_else(|e| { eprintln!("FAIL: {e}"); process::exit(1); });
        let bytes = pack_balanced_from_pools(&pools, &out_path, count, seed, art_rate)
            .unwrap_or_else(|e| { eprintln!("FAIL: {e}"); process::exit(1); });
        println!("REAL_UMC1_PACK_OK path={} count={count} bytes={bytes} classes={NUM_CLASSES}", out_path.display());
        return;
    }
    eprintln!("Usage: render_real_umc1_crops --probe | --self-test | --emit-ly-manifest <dir> | --import-pgm-dir <dir> --out <shard.umc1>");
    process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pgm_roundtrip_and_class_manifest_complete() {
        assert_eq!(CLASS_LY_SPECS.len(), 32);
        for (idx, &(cls, _, _)) in CLASS_LY_SPECS.iter().enumerate() {
            assert_eq!(cls as usize, idx);
        }
        let img = GrayImage { w: 4, h: 2, data: vec![0, 64, 128, 255, 255, 128, 64, 0] };
        let parsed = parse_pgm(&encode_pgm(&img)).expect("roundtrip");
        assert_eq!(parsed.w, 4);
        assert_eq!(parsed.h, 2);
        assert_eq!(parsed.data, img.data);
        assert_eq!(parse_class_from_name("c00_clef_treble.pgm"), Some(0));
        assert_eq!(parse_class_from_name("c31_OTHER_SYMBOL.pgm"), Some(31));
        assert_eq!(parse_class_from_name("c32_bad.pgm"), None);
    }
}
