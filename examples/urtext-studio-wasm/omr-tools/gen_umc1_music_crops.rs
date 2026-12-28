// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency, #![forbid(unsafe_code)] pure Rust Urtext Studio OMR
// music-score crop & print-artifact generator + UMC1 regression verifier.
// Exact port of `omr-train-accelerate/src/gen_umc1_music_crops.c`.
// Outputs binary UMC1 shards (64x48x2 interleaved [glyph_gray, staff_line_mask])
// for all 32 exact Urtext classes with 8 physical print & scan degradations.

#![forbid(unsafe_code)]

use std::env;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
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

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        let state = seed ^ 0x9E37_79B9_7F4A_7C15;
        Self {
            state: if state == 0 { 0x9E37_79B9_7F4A_7C15 } else { state },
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
        // Exact IEEE-754 power-of-two reciprocal: bit-identical to dividing by 2^24.
        (scaled as f32) * (1.0 / ((1u64 << 24) as f32))
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_u()
    }

    fn normal(&mut self) -> f32 {
        let mut u1 = self.next_u();
        if u1 < 1e-6 {
            u1 = 1e-6;
        }
        (-2.0 * u1.ln()).sqrt() * (6.283_185_3 * self.next_u()).cos()
    }
}

#[inline]
fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn draw_line(img: &mut [f32; PIX_COUNT], x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, val: f32) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len2 = dx * dx + dy * dy + 1e-6;
    let y_min = ((y0.min(y1) - thick).floor().max(0.0) as usize).min(H);
    let y_max = ((y0.max(y1) + thick).ceil().max(0.0) as usize).min(H);
    let x_min = ((x0.min(x1) - thick).floor().max(0.0) as usize).min(W);
    let x_max = ((x0.max(x1) + thick).ceil().max(0.0) as usize).min(W);
    for y in y_min..y_max {
        let yf = y as f32;
        for x in x_min..x_max {
            let xf = x as f32;
            let mut t = ((xf - x0) * dx + (yf - y0) * dy) / len2;
            if t < 0.0 {
                t = 0.0;
            }
            if t > 1.0 {
                t = 1.0;
            }
            let px = x0 + t * dx;
            let py = y0 + t * dy;
            let d = ((xf - px) * (xf - px) + (yf - py) * (yf - py)).sqrt();
            if d < thick {
                let a = clamp01(1.0 - (d - thick * 0.5) / (thick * 0.5 + 0.3));
                let idx = y * W + x;
                if val * a > img[idx] {
                    img[idx] = val * a;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ellipse(
    img: &mut [f32; PIX_COUNT],
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    ang: f32,
    filled: bool,
    thick: f32,
    val: f32,
) {
    let pad = if filled { 1.05 } else { 1.0 + thick };
    let axis_aligned = ang == 0.0;
    let reach_y = if axis_aligned { ry * pad + 1.0 } else { rx.max(ry) * pad + 1.0 };
    let reach_x = if axis_aligned { rx * pad + 1.0 } else { rx.max(ry) * pad + 1.0 };
    let ca = if axis_aligned { 1.0 } else { ang.cos() };
    let sa = if axis_aligned { 0.0 } else { ang.sin() };
    let y_min = ((cy - reach_y).floor().max(0.0) as usize).min(H);
    let y_max = ((cy + reach_y).ceil().max(0.0) as usize).min(H);
    let x_min = ((cx - reach_x).floor().max(0.0) as usize).min(W);
    let x_max = ((cx + reach_x).ceil().max(0.0) as usize).min(W);
    for y in y_min..y_max {
        let dy = y as f32 - cy;
        let v_const = dy / ry;
        for x in x_min..x_max {
            let dx = x as f32 - cx;
            let (u, v) = if axis_aligned {
                (dx / rx, v_const)
            } else {
                ((dx * ca + dy * sa) / rx, (-dx * sa + dy * ca) / ry)
            };
            let r = (u * u + v * v).sqrt();
            let hit = if filled {
                if r < 1.05 {
                    clamp01((1.05 - r) * 5.0)
                } else {
                    0.0
                }
            } else {
                let d = (r - 1.0).abs();
                if d < thick {
                    clamp01(1.0 - d / thick)
                } else {
                    0.0
                }
            };
            if hit > 0.0 {
                let idx = y * W + x;
                if val * hit > img[idx] {
                    img[idx] = val * hit;
                }
            }
        }
    }
}

fn render_symbol(ink: &mut [f32; PIX_COUNT], cls: u8, rng: &mut Rng) {
    let cx = 24.0 + rng.range(-2.5, 2.5);
    let cy = 32.0 + rng.range(-3.0, 3.0);
    let sc = rng.range(0.86, 1.14);
    match cls {
        0 => {
            // clef_treble
            draw_line(ink, cx, cy - 18.0 * sc, cx - 2.0 * sc, cy + 16.0 * sc, 1.4 * sc, 1.0);
            draw_ellipse(ink, cx + sc, cy - 8.0 * sc, 4.5 * sc, 7.5 * sc, -0.2, false, 0.35, 1.0);
            draw_ellipse(ink, cx, cy + 6.0 * sc, 6.5 * sc, 6.5 * sc, 0.1, false, 0.32, 1.0);
        }
        1 => {
            // clef_bass
            draw_ellipse(ink, cx - 4.0 * sc, cy - 6.0 * sc, 3.2 * sc, 3.2 * sc, 0.0, true, 0.0, 1.0);
            draw_ellipse(ink, cx - sc, cy + sc, 7.0 * sc, 8.0 * sc, 0.3, false, 0.35, 1.0);
            draw_ellipse(ink, cx + 8.0 * sc, cy - 6.0 * sc, 1.7 * sc, 1.7 * sc, 0.0, true, 0.0, 1.0);
            draw_ellipse(ink, cx + 8.0 * sc, cy + sc, 1.7 * sc, 1.7 * sc, 0.0, true, 0.0, 1.0);
        }
        2 => {
            // clef_alto
            draw_line(ink, cx - 6.0 * sc, cy - 14.0 * sc, cx - 6.0 * sc, cy + 14.0 * sc, 2.0 * sc, 1.0);
            draw_line(ink, cx - 2.0 * sc, cy - 14.0 * sc, cx - 2.0 * sc, cy + 14.0 * sc, 1.1 * sc, 1.0);
            draw_ellipse(ink, cx + 4.0 * sc, cy - 6.0 * sc, 5.0 * sc, 5.5 * sc, 0.0, false, 0.35, 1.0);
            draw_ellipse(ink, cx + 4.0 * sc, cy + 6.0 * sc, 5.0 * sc, 5.5 * sc, 0.0, false, 0.35, 1.0);
        }
        3 => {
            // clef_tenor
            draw_line(ink, cx - 6.0 * sc, cy - 18.0 * sc, cx - 6.0 * sc, cy + 10.0 * sc, 2.0 * sc, 1.0);
            draw_line(ink, cx - 2.0 * sc, cy - 18.0 * sc, cx - 2.0 * sc, cy + 10.0 * sc, 1.1 * sc, 1.0);
            draw_ellipse(ink, cx + 4.0 * sc, cy - 10.0 * sc, 5.0 * sc, 5.5 * sc, 0.0, false, 0.35, 1.0);
            draw_ellipse(ink, cx + 4.0 * sc, cy + 2.0 * sc, 5.0 * sc, 5.5 * sc, 0.0, false, 0.35, 1.0);
        }
        4 => {
            // acc_#
            draw_line(ink, cx - 3.0 * sc, cy - 12.0 * sc, cx - 3.0 * sc, cy + 12.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx + 3.0 * sc, cy - 13.0 * sc, cx + 3.0 * sc, cy + 11.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx - 7.0 * sc, cy - 3.0 * sc, cx + 7.0 * sc, cy - 5.0 * sc, 1.6 * sc, 1.0);
            draw_line(ink, cx - 7.0 * sc, cy + 5.0 * sc, cx + 7.0 * sc, cy + 3.0 * sc, 1.6 * sc, 1.0);
        }
        5 => {
            // acc_b
            draw_line(ink, cx - 3.0 * sc, cy - 15.0 * sc, cx - 3.0 * sc, cy + 9.0 * sc, 1.2 * sc, 1.0);
            draw_ellipse(ink, cx + 1.5 * sc, cy + 3.5 * sc, 4.5 * sc, 5.5 * sc, -0.25, false, 0.35, 1.0);
        }
        6 => {
            // acc_n
            draw_line(ink, cx - 3.0 * sc, cy - 14.0 * sc, cx - 3.0 * sc, cy + 6.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx + 3.0 * sc, cy - 6.0 * sc, cx + 3.0 * sc, cy + 14.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx - 3.0 * sc, cy - 4.0 * sc, cx + 3.0 * sc, cy - 6.0 * sc, 1.5 * sc, 1.0);
            draw_line(ink, cx - 3.0 * sc, cy + 6.0 * sc, cx + 3.0 * sc, cy + 4.0 * sc, 1.5 * sc, 1.0);
        }
        7 => {
            // acc_##
            draw_line(ink, cx - 6.0 * sc, cy - 6.0 * sc, cx + 6.0 * sc, cy + 6.0 * sc, 1.3 * sc, 1.0);
            draw_line(ink, cx - 6.0 * sc, cy + 6.0 * sc, cx + 6.0 * sc, cy - 6.0 * sc, 1.3 * sc, 1.0);
            draw_ellipse(ink, cx - 5.0 * sc, cy - 5.0 * sc, 2.0 * sc, 2.0 * sc, 0.0, true, 0.0, 1.0);
            draw_ellipse(ink, cx + 5.0 * sc, cy - 5.0 * sc, 2.0 * sc, 2.0 * sc, 0.0, true, 0.0, 1.0);
            draw_ellipse(ink, cx - 5.0 * sc, cy + 5.0 * sc, 2.0 * sc, 2.0 * sc, 0.0, true, 0.0, 1.0);
            draw_ellipse(ink, cx + 5.0 * sc, cy + 5.0 * sc, 2.0 * sc, 2.0 * sc, 0.0, true, 0.0, 1.0);
        }
        8 => {
            // acc_bb
            draw_line(ink, cx - 7.0 * sc, cy - 14.0 * sc, cx - 7.0 * sc, cy + 8.0 * sc, 1.1 * sc, 1.0);
            draw_ellipse(ink, cx - 3.5 * sc, cy + 3.0 * sc, 3.5 * sc, 4.5 * sc, -0.25, false, 0.35, 1.0);
            draw_line(ink, cx + sc, cy - 14.0 * sc, cx + sc, cy + 8.0 * sc, 1.1 * sc, 1.0);
            draw_ellipse(ink, cx + 4.5 * sc, cy + 3.0 * sc, 3.5 * sc, 4.5 * sc, -0.25, false, 0.35, 1.0);
        }
        9 => {
            // nh_solid: stem-up, stem-down, stemless, ledger-line & dot edge cases
            draw_ellipse(ink, cx, cy, 6.2 * sc, 4.5 * sc, -0.35, true, 0.0, 1.0);
            let sv = rng.next_u();
            if sv < 0.45 {
                draw_line(ink, cx + 5.0 * sc, cy, cx + 5.0 * sc, cy - 22.0 * sc, 1.1 * sc, 1.0);
            } else if sv < 0.80 {
                draw_line(ink, cx - 5.0 * sc, cy, cx - 5.0 * sc, cy + 22.0 * sc, 1.1 * sc, 1.0);
            }
            if rng.next_u() < 0.25 {
                draw_line(ink, cx - 10.0 * sc, cy, cx + 10.0 * sc, cy, 0.9 * sc, 0.95);
            }
            if rng.next_u() < 0.20 {
                draw_ellipse(ink, cx + 10.0 * sc, cy - 1.0 * sc, 1.4 * sc, 1.4 * sc, 0.0, true, 0.0, 1.0);
            }
        }
        10 => {
            // nh_half: stem-up or stem-down + optional ledger line / dot
            draw_ellipse(ink, cx, cy, 6.5 * sc, 4.7 * sc, -0.35, false, 0.38, 1.0);
            if rng.next_u() < 0.55 {
                draw_line(ink, cx + 5.5 * sc, cy, cx + 5.5 * sc, cy - 22.0 * sc, 1.1 * sc, 1.0);
            } else {
                draw_line(ink, cx - 5.5 * sc, cy, cx - 5.5 * sc, cy + 22.0 * sc, 1.1 * sc, 1.0);
            }
            if rng.next_u() < 0.20 {
                draw_line(ink, cx - 10.5 * sc, cy, cx + 10.5 * sc, cy, 0.9 * sc, 0.95);
            }
            if rng.next_u() < 0.20 {
                draw_ellipse(ink, cx + 10.5 * sc, cy - 1.0 * sc, 1.4 * sc, 1.4 * sc, 0.0, true, 0.0, 1.0);
            }
        }
        11 => {
            // nh_whole: oval with optional ledger line & augmentation dot
            draw_ellipse(ink, cx, cy, 7.2 * sc, 4.8 * sc, 0.0, false, 0.42, 1.0);
            if rng.next_u() < 0.25 {
                draw_line(ink, cx - 11.5 * sc, cy, cx + 11.5 * sc, cy, 0.9 * sc, 0.95);
            }
            if rng.next_u() < 0.15 {
                draw_ellipse(ink, cx + 11.0 * sc, cy - 1.0 * sc, 1.4 * sc, 1.4 * sc, 0.0, true, 0.0, 1.0);
            }
        }
        12 => {
            // rest_1_2
            let y0 = (cy - 3.0 * sc) as i32;
            let y1 = (cy + 3.0 * sc) as i32;
            let x0 = (cx - 7.0 * sc) as i32;
            let x1 = (cx + 7.0 * sc) as i32;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if y >= 0 && (y as usize) < H && x >= 0 && (x as usize) < W {
                        ink[(y as usize) * W + (x as usize)] = 1.0;
                    }
                }
            }
        }
        13 => {
            // rest_4
            draw_line(ink, cx - 3.0 * sc, cy - 11.0 * sc, cx + 3.0 * sc, cy - 4.0 * sc, 1.4 * sc, 1.0);
            draw_line(ink, cx + 3.0 * sc, cy - 4.0 * sc, cx - 3.0 * sc, cy + 3.0 * sc, 1.9 * sc, 1.0);
            draw_line(ink, cx - 3.0 * sc, cy + 3.0 * sc, cx + 3.0 * sc, cy + 10.0 * sc, 1.4 * sc, 1.0);
        }
        14 => {
            // rest_8
            draw_ellipse(ink, cx - 2.0 * sc, cy - 5.0 * sc, 2.5 * sc, 2.5 * sc, 0.0, true, 0.0, 1.0);
            draw_line(ink, cx + 4.0 * sc, cy - 6.0 * sc, cx - 2.0 * sc, cy + 10.0 * sc, 1.3 * sc, 1.0);
        }
        15 => {
            // rest_16_plus
            draw_ellipse(ink, cx - 2.0 * sc, cy - 7.0 * sc, 2.3 * sc, 2.3 * sc, 0.0, true, 0.0, 1.0);
            draw_ellipse(ink, cx - 4.0 * sc, cy - sc, 2.3 * sc, 2.3 * sc, 0.0, true, 0.0, 1.0);
            draw_line(ink, cx + 4.0 * sc, cy - 8.0 * sc, cx - 4.0 * sc, cy + 12.0 * sc, 1.2 * sc, 1.0);
        }
        16 => {
            // flag_8
            draw_line(ink, cx - 4.0 * sc, cy - 14.0 * sc, cx - 4.0 * sc, cy + 14.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx - 4.0 * sc, cy - 14.0 * sc, cx + 6.0 * sc, cy - 4.0 * sc, 1.8 * sc, 1.0);
        }
        17 => {
            // flag_16
            draw_line(ink, cx - 4.0 * sc, cy - 15.0 * sc, cx - 4.0 * sc, cy + 14.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx - 4.0 * sc, cy - 15.0 * sc, cx + 6.0 * sc, cy - 6.0 * sc, 1.6 * sc, 1.0);
            draw_line(ink, cx - 4.0 * sc, cy - 8.0 * sc, cx + 6.0 * sc, cy + sc, 1.6 * sc, 1.0);
        }
        18 => {
            // flag_32_plus
            draw_line(ink, cx - 4.0 * sc, cy - 16.0 * sc, cx - 4.0 * sc, cy + 14.0 * sc, 1.1 * sc, 1.0);
            draw_line(ink, cx - 4.0 * sc, cy - 16.0 * sc, cx + 6.0 * sc, cy - 8.0 * sc, 1.4 * sc, 1.0);
            draw_line(ink, cx - 4.0 * sc, cy - 10.0 * sc, cx + 6.0 * sc, cy - 2.0 * sc, 1.4 * sc, 1.0);
            draw_line(ink, cx - 4.0 * sc, cy - 4.0 * sc, cx + 6.0 * sc, cy + 4.0 * sc, 1.4 * sc, 1.0);
        }
        19 => {
            // digit_2: top arch, diagonal stroke, flat base
            draw_ellipse(ink, cx, cy - 5.5 * sc, 5.5 * sc, 4.5 * sc, 0.0, false, 0.36, 1.0);
            draw_line(ink, cx - 5.5 * sc, cy + 8.5 * sc, cx + 5.5 * sc, cy - 3.5 * sc, 1.5 * sc, 1.0);
            draw_line(ink, cx - 6.0 * sc, cy + 9.0 * sc, cx + 6.5 * sc, cy + 9.0 * sc, 1.8 * sc, 1.0);
        }
        20 => {
            // digit_3: two right-opening half-bowls (left side cleared)
            draw_ellipse(ink, cx - 0.5 * sc, cy - 5.0 * sc, 5.2 * sc, 4.6 * sc, 0.0, false, 0.36, 1.0);
            draw_ellipse(ink, cx, cy + 4.8 * sc, 5.8 * sc, 5.0 * sc, 0.0, false, 0.36, 1.0);
            let x_end = ((cx - 1.5 * sc) as i32).clamp(0, W as i32) as usize;
            let y0 = ((cy - 10.5 * sc) as i32).clamp(0, H as i32) as usize;
            let y1 = ((cy + 10.5 * sc) as i32).clamp(0, H as i32) as usize;
            for y in y0..y1 {
                for x in 0..x_end {
                    ink[y * W + x] *= 0.05;
                }
            }
            draw_ellipse(ink, cx - 4.0 * sc, cy - 6.5 * sc, 1.5 * sc, 1.5 * sc, 0.0, true, 0.0, 0.9);
            draw_ellipse(ink, cx - 4.2 * sc, cy + 6.5 * sc, 1.7 * sc, 1.7 * sc, 0.0, true, 0.0, 0.9);
        }
        21 => {
            // digit_4: diagonal left, horizontal crossbar, tall vertical stem
            draw_line(ink, cx + 2.5 * sc, cy - 10.0 * sc, cx - 6.5 * sc, cy + 3.0 * sc, 1.5 * sc, 1.0);
            draw_line(ink, cx - 7.0 * sc, cy + 3.0 * sc, cx + 6.5 * sc, cy + 3.0 * sc, 1.7 * sc, 1.0);
            draw_line(ink, cx + 2.5 * sc, cy - 10.0 * sc, cx + 2.5 * sc, cy + 10.0 * sc, 1.8 * sc, 1.0);
        }
        22 => {
            // digit_6: curved left spine + solid/open lower loop
            draw_line(ink, cx + 3.0 * sc, cy - 10.0 * sc, cx - 5.0 * sc, cy - 2.0 * sc, 1.5 * sc, 1.0);
            draw_line(ink, cx - 5.0 * sc, cy - 2.0 * sc, cx - 5.0 * sc, cy + 5.5 * sc, 1.7 * sc, 1.0);
            draw_ellipse(ink, cx, cy + 4.5 * sc, 5.5 * sc, 5.2 * sc, 0.0, false, 0.38, 1.0);
            draw_ellipse(ink, cx + 3.0 * sc, cy - 9.0 * sc, 1.5 * sc, 1.5 * sc, 0.0, true, 0.0, 0.9);
        }
        23 => {
            // digit_8: symmetric full closed figure-8 with pinched waist
            draw_ellipse(ink, cx, cy - 5.2 * sc, 4.9 * sc, 4.6 * sc, 0.0, false, 0.38, 1.0);
            draw_ellipse(ink, cx, cy + 4.8 * sc, 5.8 * sc, 5.2 * sc, 0.0, false, 0.40, 1.0);
        }
        24 => {
            // time_C (common time + cut-time alla breve variant)
            draw_ellipse(ink, cx, cy, 7.5 * sc, 8.5 * sc, 0.0, false, 0.36, 1.0);
            let x_start = ((cx + 2.0 * sc) as i32).max(0) as usize;
            for y in 0..H {
                for x in x_start..W {
                    ink[y * W + x] *= 0.1;
                }
            }
            if rng.next_u() < 0.35 {
                // Cut-time vertical slash
                draw_line(ink, cx - 1.0 * sc, cy - 12.0 * sc, cx - 1.0 * sc, cy + 12.0 * sc, 1.2 * sc, 1.0);
            }
        }
        25 => {
            // dynamic p: descender stem + right bowl
            draw_line(ink, cx - 3.0 * sc, cy - 6.0 * sc, cx - 5.0 * sc, cy + 13.0 * sc, 1.6 * sc, 1.0);
            draw_ellipse(ink, cx + 1.5 * sc, cy - 1.5 * sc, 4.5 * sc, 5.2 * sc, -0.2, false, 0.38, 1.0);
        }
        26 => {
            // dynamic f: tall italic hook + crossbar
            draw_line(ink, cx + 3.0 * sc, cy - 12.0 * sc, cx - 2.5 * sc, cy + 12.0 * sc, 1.7 * sc, 1.0);
            draw_line(ink, cx - 5.0 * sc, cy - 1.5 * sc, cx + 4.5 * sc, cy - 2.5 * sc, 1.4 * sc, 1.0);
            draw_ellipse(ink, cx + 4.5 * sc, cy - 11.5 * sc, 1.7 * sc, 1.7 * sc, 0.0, true, 0.0, 0.9);
        }
        27 => {
            // dynamic mp / mf: three-arch 'm' followed by 'p' or 'f'
            let mx = cx - 6.0 * sc;
            draw_line(ink, mx - 4.5 * sc, cy - 4.0 * sc, mx - 5.5 * sc, cy + 4.0 * sc, 1.3 * sc, 1.0);
            draw_line(ink, mx - 1.0 * sc, cy - 4.0 * sc, mx - 2.0 * sc, cy + 4.0 * sc, 1.3 * sc, 1.0);
            draw_line(ink, mx + 2.5 * sc, cy - 4.0 * sc, mx + 1.5 * sc, cy + 4.0 * sc, 1.3 * sc, 1.0);
            draw_line(ink, mx - 4.5 * sc, cy - 4.0 * sc, mx + 2.5 * sc, cy - 4.0 * sc, 1.2 * sc, 1.0);
            let rx = cx + 6.5 * sc;
            draw_line(ink, rx + 0.5 * sc, cy - 9.0 * sc, rx - 1.5 * sc, cy + 10.0 * sc, 1.4 * sc, 1.0);
            if rng.next_u() < 0.5 {
                draw_ellipse(ink, rx + 3.0 * sc, cy - 1.5 * sc, 3.2 * sc, 4.0 * sc, -0.2, false, 0.36, 1.0);
            } else {
                draw_line(ink, rx - 3.5 * sc, cy - 1.0 * sc, rx + 3.5 * sc, cy - 2.0 * sc, 1.3 * sc, 1.0);
            }
        }
        28 => {
            // dynamic pp / ff: double glyph
            let is_ff = rng.next_u() < 0.5;
            for k in 0..2 {
                let ox = if k == 0 { -6.0 * sc } else { 5.5 * sc };
                if is_ff {
                    draw_line(ink, cx + ox + 2.0 * sc, cy - 11.0 * sc, cx + ox - 2.5 * sc, cy + 11.0 * sc, 1.5 * sc, 1.0);
                    draw_line(ink, cx + ox - 4.0 * sc, cy - 1.5 * sc, cx + ox + 3.5 * sc, cy - 2.5 * sc, 1.3 * sc, 1.0);
                } else {
                    draw_line(ink, cx + ox - 2.0 * sc, cy - 5.0 * sc, cx + ox - 3.5 * sc, cy + 11.0 * sc, 1.4 * sc, 1.0);
                    draw_ellipse(ink, cx + ox + 1.5 * sc, cy - 1.0 * sc, 3.2 * sc, 4.0 * sc, -0.2, false, 0.36, 1.0);
                }
            }
        }
        29 => {
            // NONE_DUST_STAFF
            for _ in 0..4 {
                let dx = rng.range(4.0, 44.0);
                let dy = rng.range(4.0, 60.0);
                let rx = rng.range(0.8, 2.0);
                let ry = rng.range(0.8, 2.0);
                let v = rng.range(0.4, 1.0);
                draw_ellipse(ink, dx, dy, rx, ry, 0.0, true, 0.0, v);
            }
        }
        30 => {
            // TEXT_LYRIC
            for k in 0..3 {
                let lx = 10.0 + (k as f32) * 10.0;
                draw_line(ink, lx, cy - 4.0 * sc, lx + 6.0 * sc, cy + 4.0 * sc, 1.0, 0.9);
                draw_line(ink, lx, cy + 4.0 * sc, lx + 6.0 * sc, cy - 4.0 * sc, 1.0, 0.9);
            }
        }
        _ => {
            // OTHER_SYMBOL: hairpin, fermata, accent/tenuto, or vertical barline
            let variant = (rng.next_u() * 4.0) as u32;
            match variant {
                0 => {
                    // crescendo/decrescendo hairpin
                    draw_line(ink, cx - 11.0 * sc, cy - 5.0 * sc, cx + 11.0 * sc, cy, 1.3 * sc, 1.0);
                    draw_line(ink, cx - 11.0 * sc, cy + 5.0 * sc, cx + 11.0 * sc, cy, 1.3 * sc, 1.0);
                }
                1 => {
                    // fermata (upper arc + center dot)
                    draw_ellipse(ink, cx, cy + 2.0 * sc, 9.0 * sc, 6.5 * sc, 0.0, false, 0.30, 1.0);
                    let y_cut = ((cy + 2.0 * sc) as i32).clamp(0, H as i32) as usize;
                    for y in y_cut..H {
                        for x in 0..W {
                            ink[y * W + x] *= 0.05;
                        }
                    }
                    draw_ellipse(ink, cx, cy, 1.8 * sc, 1.8 * sc, 0.0, true, 0.0, 1.0);
                }
                2 => {
                    // marcato / accent pair
                    draw_line(ink, cx - 8.0 * sc, cy - 6.0 * sc, cx + 8.0 * sc, cy - 1.0 * sc, 1.5 * sc, 1.0);
                    draw_line(ink, cx - 8.0 * sc, cy + 4.0 * sc, cx + 8.0 * sc, cy - 1.0 * sc, 1.5 * sc, 1.0);
                }
                _ => {
                    // double barline / repeat dots
                    draw_line(ink, cx - 3.0 * sc, cy - 18.0 * sc, cx - 3.0 * sc, cy + 18.0 * sc, 1.1 * sc, 1.0);
                    draw_line(ink, cx + 3.0 * sc, cy - 18.0 * sc, cx + 3.0 * sc, cy + 18.0 * sc, 2.2 * sc, 1.0);
                }
            }
        }
    }
}

fn apply_artifacts(ink: &mut [f32; PIX_COUNT], staff: &mut [f32; PIX_COUNT], art_rate: f32, rng: &mut Rng) {
    // 1) Staff lines (tilt, variable spacing, broken segments)
    let y_base = 16.0 + rng.range(-4.0, 4.0);
    let spacing = 7.0 + rng.range(-1.2, 1.5);
    let tilt = rng.range(-0.07, 0.07);
    let sthick = rng.range(0.55, 1.15);
    let broken = rng.next_u() < art_rate * 0.35;
    for l in 0..5 {
        for x in 0..W {
            if broken && rng.next_u() < 0.08 {
                continue;
            }
            let ly = y_base + (l as f32) * spacing + (x as f32 - 24.0) * tilt;
            let y_min = ((ly - sthick).floor().max(0.0) as usize).min(H);
            let y_max = ((ly + sthick).ceil().max(0.0) as usize).min(H);
            for y in y_min..y_max {
                let d = (y as f32 - ly).abs();
                if d < sthick {
                    let a = clamp01(1.0 - d / sthick);
                    let idx = y * W + x;
                    if a > staff[idx] {
                        staff[idx] = a;
                    }
                }
            }
        }
    }

    // 2) Ink bleed / 4-neighbor dilation
    if rng.next_u() < art_rate * 0.40 {
        let tmp = *ink;
        let strength = rng.range(0.25, 0.70);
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

    // 3) Double-strike / ghosting
    if rng.next_u() < art_rate * 0.25 {
        let ox: isize = if rng.next_u() < 0.5 { 1 } else { -1 };
        let oy: isize = if rng.next_u() < 0.5 { 1 } else { 0 };
        let gval = rng.range(0.20, 0.45);
        for y in 1..(H - 1) {
            for x in 1..(W - 1) {
                let sy = (y as isize - oy) as usize;
                let sx = (x as isize - ox) as usize;
                let gv = ink[sy * W + sx] * gval;
                let idx = y * W + x;
                if gv > ink[idx] {
                    ink[idx] = gv;
                }
            }
        }
    }

    // 4) Faded toner / dropout streaks
    if rng.next_u() < art_rate * 0.35 {
        let fade = rng.range(0.45, 0.80);
        for px in ink.iter_mut() {
            *px *= fade;
        }
        if rng.next_u() < 0.5 {
            let sy = rng.range(4.0, (H - 5) as f32) as usize;
            for x in 0..W {
                ink[sy * W + x] *= rng.range(0.1, 0.4);
            }
        } else {
            let sx = rng.range(4.0, (W - 5) as f32) as usize;
            for y in 0..H {
                ink[y * W + sx] *= rng.range(0.1, 0.4);
            }
        }
    }

    // 5) Merge ink + staff
    for i in 0..PIX_COUNT {
        if staff[i] * 0.78 > ink[i] {
            ink[i] = staff[i] * 0.78;
        }
    }

    // 6) Coffee / ink spill stain with darkened drying rim
    if rng.next_u() < art_rate * 0.30 {
        let sx = rng.range(4.0, (W - 4) as f32);
        let sy = rng.range(4.0, (H - 4) as f32);
        let sr = rng.range(6.0, 18.0);
        let sstr = rng.range(0.18, 0.52);
        let reach = sr * 1.1 + 1.0;
        let y_min = ((sy - reach).floor().max(0.0) as usize).min(H);
        let y_max = ((sy + reach).ceil().max(0.0) as usize).min(H);
        let x_min = ((sx - reach).floor().max(0.0) as usize).min(W);
        let x_max = ((sx + reach).ceil().max(0.0) as usize).min(W);
        for y in y_min..y_max {
            let dy = y as f32 - sy;
            let dy2 = dy * dy;
            let row = y * W;
            for x in x_min..x_max {
                let dx = x as f32 - sx;
                let r = (dx * dx + dy2).sqrt() / sr;
                if r < 1.1 {
                    let rim = (-((r - 0.92) * (r - 0.92)) / 0.015).exp() * 1.4;
                    let fill = if r < 0.92 { 0.55 } else { 0.0 };
                    let idx = row + x;
                    ink[idx] = clamp01(ink[idx] + sstr * (fill + rim));
                }
            }
        }
    }

    // 7) Page-curl / uneven lighting gradient
    if rng.next_u() < art_rate * 0.55 {
        let gx = rng.range(-0.22, 0.22);
        let gy = rng.range(-0.22, 0.22);
        let mut sx_term = [0.0f32; W];
        for x in 0..W {
            sx_term[x] = gx * ((x as f32) / (W as f32) - 0.5);
        }
        for y in 0..H {
            let sy_term = gy * ((y as f32) / (H as f32) - 0.5);
            let row = y * W;
            for x in 0..W {
                let idx = row + x;
                ink[idx] = clamp01(ink[idx] + (sx_term[x] + sy_term));
            }
        }
    }

    // 8) Dust/flyspecks & Gaussian scanner noise
    if rng.next_u() < art_rate * 0.70 {
        let sig = rng.range(0.02, 0.08);
        for px in ink.iter_mut() {
            *px = clamp01(*px + rng.normal() * sig);
        }
        let specks = rng.range(0.0, 8.0) as usize;
        for _ in 0..specks {
            let px = rng.range(0.0, (W - 1) as f32) as usize;
            let py = rng.range(0.0, (H - 1) as f32) as usize;
            ink[py * W + px] = if rng.next_u() < 0.5 { 1.0 } else { 0.0 };
        }
    }
}

pub fn validate_art_rate(art_rate: f32) -> Result<(), String> {
    if !art_rate.is_finite() || !(0.0..=1.0).contains(&art_rate) {
        return Err(format!("invalid artifact_rate={art_rate}: must be finite and in [0.0, 1.0]"));
    }
    Ok(())
}

pub fn expected_shard_bytes(count: u32) -> Result<usize, String> {
    (count as usize)
        .checked_mul(REC_BYTES)
        .and_then(|n| n.checked_add(HDR_BYTES))
        .ok_or_else(|| format!("shard size overflow for count={count}"))
}

pub fn generate_shard_to_writer<W: Write>(out: &mut W, count: u32, seed: u64, art_rate: f32) -> std::io::Result<usize> {
    if let Err(e) = validate_art_rate(art_rate) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, e));
    }
    let total = expected_shard_bytes(count)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let hdr: [u32; 8] = [UMC1_MAGIC, 1, count, H as u32, W as u32, C as u32, NUM_CLASSES as u32, 0];
    for word in hdr {
        out.write_all(&word.to_le_bytes())?;
    }
    let mut rng = Rng::new(seed);
    let mut ink = [0.0f32; PIX_COUNT];
    let mut staff = [0.0f32; PIX_COUNT];
    let mut pix = [0u8; PIX_BYTES];
    for i in 0..count {
        let cls = (i as usize % NUM_CLASSES) as u8;
        ink.fill(0.0);
        staff.fill(0.0);
        render_symbol(&mut ink, cls, &mut rng);
        apply_artifacts(&mut ink, &mut staff, art_rate, &mut rng);
        for (dst, (&ink_v, &staff_v)) in pix.chunks_exact_mut(2).zip(ink.iter().zip(staff.iter())) {
            dst[0] = (clamp01(ink_v) * 255.0 + 0.5) as u8;
            dst[1] = (clamp01(staff_v) * 255.0 + 0.5) as u8;
        }
        out.write_all(&[cls, 0, 0, 0])?;
        out.write_all(&pix)?;
    }
    Ok(total)
}

pub fn generate_shard_bytes(count: u32, seed: u64, art_rate: f32) -> Vec<u8> {
    validate_art_rate(art_rate).expect("valid art_rate");
    let total = expected_shard_bytes(count).expect("shard size fits usize");
    let mut out = Vec::with_capacity(total);
    generate_shard_to_writer(&mut out, count, seed, art_rate).expect("vec write cannot fail");
    out
}

pub fn verify_shard_reader<R: Read>(reader: &mut R) -> Result<(u32, u32, usize), String> {
    let mut hdr = [0u8; HDR_BYTES];
    reader.read_exact(&mut hdr).map_err(|e| format!("shard header read failed: {e}"))?;
    let read_u32 = |off: usize| -> u32 {
        u32::from_le_bytes([hdr[off], hdr[off + 1], hdr[off + 2], hdr[off + 3]])
    };
    let magic = read_u32(0);
    let ver = read_u32(4);
    let count = read_u32(8);
    let h = read_u32(12) as usize;
    let w = read_u32(16) as usize;
    let c = read_u32(20) as usize;
    let classes = read_u32(24) as usize;
    let reserved = read_u32(28);
    if magic != UMC1_MAGIC || ver != 1 || h != H || w != W || c != C || classes != NUM_CLASSES || reserved != 0 {
        return Err(format!(
            "bad header magic=0x{magic:x} ver={ver} h={h} w={w} c={c} classes={classes} res={reserved}"
        ));
    }
    let expected_len = expected_shard_bytes(count)?;
    let mut hist = [0u32; NUM_CLASSES];
    let mut ink_sum = [0u64; NUM_CLASSES];
    let mut staff_sum = [0u64; NUM_CLASSES];
    let mut rec = [0u8; REC_BYTES];
    for i in 0..(count as usize) {
        reader.read_exact(&mut rec).map_err(|e| format!("truncated record {i}: {e}"))?;
        let cls = rec[0] as usize;
        if rec[1] != 0 || rec[2] != 0 || rec[3] != 0 {
            return Err(format!("non-zero reserved bytes at record {i}"));
        }
        if cls >= NUM_CLASSES {
            return Err(format!("out-of-range class {cls} at record {i}"));
        }
        hist[cls] += 1;
        for pair in rec[4..].chunks_exact(2) {
            ink_sum[cls] += pair[0] as u64;
            staff_sum[cls] += pair[1] as u64;
        }
    }
    let mut trailing = [0u8; 1];
    if reader.read(&mut trailing).map_err(|e| format!("trailing read error: {e}"))? != 0 {
        return Err(format!("shard larger than expected {expected_len} bytes"));
    }
    if count >= NUM_CLASSES as u32 && count % NUM_CLASSES as u32 == 0 {
        let per_cls = count / NUM_CLASSES as u32;
        for cls in 0..NUM_CLASSES {
            if hist[cls] != per_cls {
                return Err(format!("class {cls} count {} != {per_cls}", hist[cls]));
            }
            if ink_sum[cls] == 0 || staff_sum[cls] == 0 {
                return Err(format!("class {cls} blank plane"));
            }
        }
        return Ok((count, per_cls, expected_len));
    }
    for cls in 0..NUM_CLASSES {
        if hist[cls] > 0 && (ink_sum[cls] == 0 || staff_sum[cls] == 0) {
            return Err(format!("class {cls} blank plane"));
        }
    }
    Ok((count, count / NUM_CLASSES as u32, expected_len))
}

pub fn verify_shard_bytes(buf: &[u8]) -> Result<(u32, u32), String> {
    let mut cursor = std::io::Cursor::new(buf);
    verify_shard_reader(&mut cursor).map(|(cnt, per_cls, _)| (cnt, per_cls))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut out_path = String::from("train.umc1");
    let mut verify_path: Option<String> = None;
    let mut self_check = false;
    let mut count: u32 = 16_384;
    let mut seed: u64 = 1337;
    let mut art_rate: f32 = 0.85;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "--verify" | "--count" | "--seed" | "--artifact-rate" => {
                let flag = args[i].as_str();
                if i + 1 >= args.len() {
                    eprintln!("missing value for {flag}");
                    process::exit(2);
                }
                let val = &args[i + 1];
                match flag {
                    "--out" => out_path = val.clone(),
                    "--verify" => verify_path = Some(val.clone()),
                    "--count" => {
                        count = val.parse().unwrap_or_else(|_| {
                            eprintln!("invalid --count: {val}");
                            process::exit(2);
                        });
                    }
                    "--seed" => {
                        seed = val.parse().unwrap_or_else(|_| {
                            eprintln!("invalid --seed: {val}");
                            process::exit(2);
                        });
                    }
                    "--artifact-rate" => {
                        art_rate = val.parse().unwrap_or_else(|_| {
                            eprintln!("invalid --artifact-rate: {val}");
                            process::exit(2);
                        });
                    }
                    _ => unreachable!(),
                }
                i += 2;
            }
            "--self-check" => {
                self_check = true;
                i += 1;
            }
            other => {
                eprintln!("unknown arg: {other}");
                process::exit(2);
            }
        }
    }

    if self_check {
        let a = generate_shard_bytes(256, 1337, 0.85);
        let b = generate_shard_bytes(256, 1337, 0.85);
        let c = generate_shard_bytes(256, 1338, 0.85);
        let (cnt, per_cls) = verify_shard_bytes(&a).unwrap_or_else(|e| {
            eprintln!("FAIL: {e}");
            process::exit(1);
        });
        if a != b || a == c {
            eprintln!("FAIL: determinism/seed divergence check failed");
            process::exit(1);
        }
        println!(
            "UMC1_RUST_SELF_CHECK_OK count={cnt} bytes={} classes={NUM_CLASSES} per_class={per_cls} deterministic=yes seed_divergence=yes unsafe=forbidden",
            a.len()
        );
        return;
    }

    if let Some(vp) = verify_path {
        let mut f = std::io::BufReader::with_capacity(1024 * 1024, File::open(&vp).unwrap_or_else(|e| {
            eprintln!("FAIL open {vp}: {e}");
            process::exit(1);
        }));
        let (cnt, per_cls, total_bytes) = verify_shard_reader(&mut f).unwrap_or_else(|e| {
            eprintln!("FAIL verify {vp}: {e}");
            process::exit(1);
        });
        println!(
            "UMC1_VERIFY_OK path={vp} count={cnt} bytes={total_bytes} classes={NUM_CLASSES} per_class={per_cls}"
        );
        return;
    }

    if let Err(e) = validate_art_rate(art_rate) {
        eprintln!("{e}");
        process::exit(2);
    }
    let f = File::create(&out_path).unwrap_or_else(|e| {
        eprintln!("FAIL create {out_path}: {e}");
        process::exit(1);
    });
    let mut w = BufWriter::with_capacity(1024 * 1024, f);
    let total_bytes = generate_shard_to_writer(&mut w, count, seed, art_rate).unwrap_or_else(|e| {
        eprintln!("FAIL write {out_path}: {e}");
        process::exit(1);
    });
    w.flush().unwrap_or_else(|e| {
        eprintln!("FAIL flush {out_path}: {e}");
        process::exit(1);
    });
    println!(
        "UMC1_GEN_RS_OK path={out_path} count={count} bytes={total_bytes} classes={NUM_CLASSES} shape={H}x{W}x{C} artifact_rate={art_rate:.2}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_32_classes_balanced_non_blank_and_deterministic() {
        let a = generate_shard_bytes(1024, 1337, 0.85);
        let b = generate_shard_bytes(1024, 1337, 0.85);
        let c = generate_shard_bytes(1024, 1338, 0.85);
        let (cnt, per_cls) = verify_shard_bytes(&a).expect("valid shard a");
        assert_eq!(cnt, 1024);
        assert_eq!(per_cls, 32);
        assert_eq!(a.len(), 32 + 1024 * 6148);
        assert_eq!(a, b, "same seed must be byte-identical");
        assert_ne!(a, c, "different seeds must diverge");
    }

    #[test]
    fn test_corrupt_header_and_size_rejected() {
        let mut a = generate_shard_bytes(32, 42, 0.85);
        a[0] = 0xFF;
        assert!(verify_shard_bytes(&a).is_err());
        let b = generate_shard_bytes(32, 42, 0.85);
        assert!(verify_shard_bytes(&b[..b.len() - 1]).is_err());
        let mut c = generate_shard_bytes(32, 42, 0.85);
        c[HDR_BYTES + 1] = 1;
        assert!(verify_shard_bytes(&c).is_err(), "non-zero reserved byte must fail");
    }
}
