// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-alloc `#![no_std]` canonical Stage-0 preprocessing, geometry, damage,
// staff-detection, and header-inference kernels shared between training slice
// generation and browser/Node inference.

#[inline(always)]
fn floor_f32_i32(x: f32) -> i32 {
    let t = x as i32;
    if (t as f32) > x { t - 1 } else { t }
}

#[inline(always)]
fn clamp_u8_i32(v: i32) -> u8 {
    if v <= 0 { 0 } else if v >= 255 { 255 } else { v as u8 }
}

#[inline(always)]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

/// Fast `#![no_std]` local-window illumination flattener using caller-provided row-integral scratch.
/// `radius`: half-window size in pixels (clamped `>= 4`).
/// Output maps local paper background near `240` while keeping dark ink crisp.
pub fn flatten_illumination_gray_u8(
    h: usize,
    w: usize,
    gray: &[u8],
    radius: usize,
    out: &mut [u8],
) -> i32 {
    if h == 0 || w == 0 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n || out.len() < n {
        return -1;
    }
    let rad = if radius < 4 { 4 } else { radius };
    let stride = if rad > 24 { rad / 6 } else { 1 };
    let mut y = 0usize;
    while y < h {
        let y0 = y.saturating_sub(rad);
        let y1 = if y + rad < h { y + rad } else { h - 1 };
        let row = y * w;
        let mut x = 0usize;
        while x < w {
            let x0 = x.saturating_sub(rad);
            let x1 = if x + rad < w { x + rad } else { w - 1 };
            let mut sum = 0u32;
            let mut cnt = 0u32;
            let mut sy = y0;
            while sy <= y1 {
                let srow = sy * w;
                let mut sx = x0;
                while sx <= x1 {
                    sum += gray[srow + sx] as u32;
                    cnt += 1;
                    sx += stride;
                }
                sy += stride;
            }
            let bg = (sum / if cnt == 0 { 1 } else { cnt }) as i32;
            let diff = (gray[row + x] as i32) - bg;
            out[row + x] = clamp_u8_i32(240 + diff);
            x += 1;
        }
        y += 1;
    }
    0
}

/// Neutralize warm yellowed cellophane tape strips (`C2 = 0.5*(R+G)-B > 18`, `Y > 120`)
/// while leaving underlying dark ink untouched. Returns count of neutralized pixels.
pub fn compensate_yellow_tape_rgba_u8(
    h: usize,
    w: usize,
    rgba: &[u8],
    out_rgba: &mut [u8],
) -> i32 {
    let Some(px) = h.checked_mul(w) else { return -1; };
    let Some(len) = px.checked_mul(4) else { return -1; };
    if rgba.len() < len || out_rgba.len() < len {
        return -1;
    }
    let mut count = 0i32;
    let mut i = 0usize;
    while i < len {
        let r = rgba[i] as i32;
        let g = rgba[i + 1] as i32;
        let b = rgba[i + 2] as i32;
        let a = rgba[i + 3];
        let y = (r * 299 + g * 587 + b * 114) / 1000;
        let c2 = ((r + g) / 2) - b;
        let rg_diff = if r >= g { r - g } else { g - r };
        if y > 120 && c2 > 18 && r > b + 20 && g > b + 12 && rg_diff <= 45 {
            let t = clamp_u8_i32((y * 106) / 100 + 8);
            out_rgba[i] = t;
            out_rgba[i + 1] = t;
            out_rgba[i + 2] = t;
            out_rgba[i + 3] = a;
            count += 1;
        } else {
            out_rgba[i] = rgba[i];
            out_rgba[i + 1] = rgba[i + 1];
            out_rgba[i + 2] = rgba[i + 2];
            out_rgba[i + 3] = a;
        }
        i += 4;
    }
    count
}

/// Suppress colored pen/pencil annotations while preserving black engraving ink.
/// Returns count of suppressed pixels.
pub fn suppress_colored_annotations_rgba_u8(
    h: usize,
    w: usize,
    rgba: &[u8],
    chroma_thr: i32,
    min_luma: i32,
    out_rgba: &mut [u8],
) -> i32 {
    let Some(px) = h.checked_mul(w) else { return -1; };
    let Some(len) = px.checked_mul(4) else { return -1; };
    if rgba.len() < len || out_rgba.len() < len {
        return -1;
    }
    let mut count = 0i32;
    let mut i = 0usize;
    while i < len {
        let r = rgba[i] as i32;
        let g = rgba[i + 1] as i32;
        let b = rgba[i + 2] as i32;
        let a = rgba[i + 3];
        let y = (r * 299 + g * 587 + b * 114) / 1000;
        let d1 = if r >= g { r - g } else { g - r };
        let m = (r + g) / 2;
        let d2 = if m >= b { m - b } else { b - m };
        if d1 + d2 >= chroma_thr && y >= min_luma {
            out_rgba[i] = 250;
            out_rgba[i + 1] = 250;
            out_rgba[i + 2] = 250;
            out_rgba[i + 3] = a;
            count += 1;
        } else {
            out_rgba[i] = rgba[i];
            out_rgba[i + 1] = rgba[i + 1];
            out_rgba[i + 2] = rgba[i + 2];
            out_rgba[i + 3] = a;
        }
        i += 4;
    }
    count
}

/// Opponent-color RGBA -> canonical grayscale (`Y, C1=R-G, C2=0.5(R+G)-B` distance to page mean).
/// Handles colored ink on tinted paper, rainbow notes, and white-on-dark polarity inversion.
/// Returns `1` if polarity was inverted, `0` otherwise, `-1` on invalid args.
pub fn flatten_opponent_color_rgba_u8(
    h: usize,
    w: usize,
    rgba: &[u8],
    out_gray: &mut [u8],
) -> i32 {
    let Some(px) = h.checked_mul(w) else { return -1; };
    let Some(len) = px.checked_mul(4) else { return -1; };
    if rgba.len() < len || out_gray.len() < px {
        return -1;
    }
    // Estimate global page median/mean from strided interior sample
    let step = if px > 4096 { px / 4096 } else { 1 };
    let mut sum_y = 0i64;
    let mut sum_c1 = 0i64;
    let mut sum_c2 = 0i64;
    let mut cnt = 0i64;
    let mut dark = 0i64;
    let mut bright = 0i64;
    let mut idx = 0usize;
    while idx < px {
        let o = idx * 4;
        let r = rgba[o] as i32;
        let g = rgba[o + 1] as i32;
        let b = rgba[o + 2] as i32;
        let y = (r * 299 + g * 587 + b * 114) / 1000;
        let c1 = r - g;
        let c2 = ((r + g) / 2) - b;
        sum_y += y as i64;
        sum_c1 += c1 as i64;
        sum_c2 += c2 as i64;
        if y < 110 { dark += 1; }
        if y > 180 { bright += 1; }
        cnt += 1;
        idx += step;
    }
    if cnt == 0 {
        return -1;
    }
    let bg_y = (sum_y / cnt) as i32;
    let bg_c1 = (sum_c1 / cnt) as i32;
    let bg_c2 = (sum_c2 / cnt) as i32;
    let inverted = if bg_y < 105 && dark * 100 > cnt * 60 && bright * 100 < cnt * 25 { 1 } else { 0 };

    let mut p = 0usize;
    while p < px {
        let o = p * 4;
        let r = rgba[o] as i32;
        let g = rgba[o + 1] as i32;
        let b = rgba[o + 2] as i32;
        let y = (r * 299 + g * 587 + b * 114) / 1000;
        let c1 = r - g;
        let c2 = ((r + g) / 2) - b;
        let dy = if inverted == 1 { y - bg_y } else { bg_y - y };
        let dy_pos = if dy > 0 { dy } else { 0 };
        let dc1 = if c1 >= bg_c1 { c1 - bg_c1 } else { bg_c1 - c1 };
        let dc2 = if c2 >= bg_c2 { c2 - bg_c2 } else { bg_c2 - c2 };
        let chroma_d = (dc1 + dc2) / 2;
        let ink = if dy_pos > chroma_d { dy_pos } else { chroma_d };
        out_gray[p] = clamp_u8_i32(250 - ink);
        p += 1;
    }
    inverted
}

/// Bilinear rotation around image center (white fill `255` outside bounds).
pub fn rotate_gray_bilinear_u8(
    h: usize,
    w: usize,
    gray: &[u8],
    cos_a: f32,
    sin_a: f32,
    out: &mut [u8],
) -> i32 {
    if h == 0 || w == 0 || !cos_a.is_finite() || !sin_a.is_finite() {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n || out.len() < n {
        return -1;
    }
    let cx = (w as f32) * 0.5;
    let cy = (h as f32) * 0.5;
    let wi = w as i32;
    let hi = h as i32;
    let mut y = 0usize;
    while y < h {
        let dy = (y as f32) - cy;
        let row = y * w;
        let mut x = 0usize;
        while x < w {
            let dx = (x as f32) - cx;
            let sx = cx + dx * cos_a + dy * sin_a;
            let sy = cy - dx * sin_a + dy * cos_a;
            let x0 = floor_f32_i32(sx);
            let y0 = floor_f32_i32(sy);
            if x0 >= 0 && x0 < wi - 1 && y0 >= 0 && y0 < hi - 1 {
                let fx = sx - (x0 as f32);
                let fy = sy - (y0 as f32);
                let r0 = (y0 as usize) * w + (x0 as usize);
                let p00 = gray[r0] as f32;
                let p10 = gray[r0 + 1] as f32;
                let p01 = gray[r0 + w] as f32;
                let p11 = gray[r0 + w + 1] as f32;
                let v = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy)
                    + (p01 * (1.0 - fx) + p11 * fx) * fy;
                out[row + x] = clamp_u8_i32(floor_f32_i32(v + 0.5));
            } else {
                out[row + x] = 255;
            }
            x += 1;
        }
        y += 1;
    }
    0
}

/// Detect active bright-page trapezoid quad corners `[tl_x, tl_y, tr_x, tr_y, br_x, br_y, bl_x, bl_y]`.
/// Returns `1` if significant trapezoid skew (`>= 4%`) detected, `0` if rectangular, `-1` on error.
pub fn detect_page_quad_corners_u8(
    h: usize,
    w: usize,
    gray: &[u8],
    thr: u8,
    out_quad_8: &mut [f32],
) -> i32 {
    if h < 16 || w < 16 || out_quad_8.len() < 8 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n {
        return -1;
    }
    let step_y = if h / 48 > 2 { h / 48 } else { 2 };
    let mut found_rows = 0usize;
    let mut top = (0usize, 0usize, 0usize);
    let mut bot = (0usize, 0usize, 0usize);
    let mut y = step_y;
    while y + step_y < h {
        let row = y * w;
        let mut lx = w;
        let mut x = 0usize;
        while x < w {
            if gray[row + x] >= thr { lx = x; break; }
            x += 1;
        }
        let mut rx = 0usize;
        let mut xr = w;
        while xr > 0 {
            xr -= 1;
            if gray[row + xr] >= thr { rx = xr; break; }
        }
        if lx < w && rx > lx && (rx - lx) * 100 > w * 35 {
            if found_rows == 0 { top = (y, lx, rx); }
            bot = (y, lx, rx);
            found_rows += 1;
        }
        y += step_y;
    }
    if found_rows < 4 {
        return 0;
    }
    out_quad_8[0] = top.1 as f32; out_quad_8[1] = top.0 as f32;
    out_quad_8[2] = top.2 as f32; out_quad_8[3] = top.0 as f32;
    out_quad_8[4] = bot.2 as f32; out_quad_8[5] = bot.0 as f32;
    out_quad_8[6] = bot.1 as f32; out_quad_8[7] = bot.0 as f32;
    let wt = (top.2 - top.1) as f32;
    let wb = (bot.2 - bot.1) as f32;
    let mx = if wt > wb { wt } else { wb };
    if mx > 1.0 && abs_f32(wt - wb) / mx >= 0.04 { 1 } else { 0 }
}

/// Bilinear quad perspective rectification from `quad_8 = [tl_x, tl_y, tr_x, tr_y, br_x, br_y, bl_x, bl_y]`.
pub fn rectify_perspective_quad_u8(
    h: usize,
    w: usize,
    gray: &[u8],
    quad_8: &[f32],
    out: &mut [u8],
) -> i32 {
    if h < 2 || w < 2 || quad_8.len() < 8 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n || out.len() < n {
        return -1;
    }
    let (tlx, tly, trx, try_, brx, bry, blx, bly) = (
        quad_8[0], quad_8[1], quad_8[2], quad_8[3],
        quad_8[4], quad_8[5], quad_8[6], quad_8[7],
    );
    let inv_h = 1.0 / ((h - 1) as f32);
    let inv_w = 1.0 / ((w - 1) as f32);
    let wi = w as i32;
    let hi = h as i32;
    let mut y = 0usize;
    while y < h {
        let v = (y as f32) * inv_h;
        let xl = tlx + (blx - tlx) * v;
        let yl = tly + (bly - tly) * v;
        let xr = trx + (brx - trx) * v;
        let yr = try_ + (bry - try_) * v;
        let row = y * w;
        let mut x = 0usize;
        while x < w {
            let u = (x as f32) * inv_w;
            let sx = xl + (xr - xl) * u;
            let sy = yl + (yr - yl) * u;
            let x0 = floor_f32_i32(sx).max(0).min(wi - 2);
            let y0 = floor_f32_i32(sy).max(0).min(hi - 2);
            let fx = (sx - (x0 as f32)).max(0.0).min(1.0);
            let fy = (sy - (y0 as f32)).max(0.0).min(1.0);
            let r0 = (y0 as usize) * w + (x0 as usize);
            let p00 = gray[r0] as f32;
            let p10 = gray[r0 + 1] as f32;
            let p01 = gray[r0 + w] as f32;
            let p11 = gray[r0 + w + 1] as f32;
            let val = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy)
                + (p01 * (1.0 - fx) + p11 * fx) * fy;
            out[row + x] = clamp_u8_i32(floor_f32_i32(val + 0.5));
            x += 1;
        }
        y += 1;
    }
    0
}

/// Detect dark book-spine split gutter near center `[0.42*w .. 0.58*w]`.
/// Returns gutter X coordinate (`>= 0`) if split detected, `-1` if single page, `-2` on error.
pub fn detect_page_gutter_u8(h: usize, w: usize, gray: &[u8]) -> i32 {
    if h < 32 || w < 64 {
        return -2;
    }
    let Some(n) = h.checked_mul(w) else { return -2; };
    if gray.len() < n {
        return -2;
    }
    let x0 = (w * 42) / 100;
    let x1 = (w * 58) / 100;
    let mut min_col = 255u32;
    let mut best_x = x0;
    let mut sum_all = 0u64;
    let mut cnt_all = 0u64;
    let mut x = x0;
    while x <= x1 {
        let mut col_sum = 0u32;
        let mut y = 0usize;
        while y < h {
            col_sum += gray[y * w + x] as u32;
            y += 1;
        }
        let col_mean = col_sum / (h as u32);
        sum_all += col_mean as u64;
        cnt_all += 1;
        if col_mean < min_col {
            min_col = col_mean;
            best_x = x;
        }
        x += 1;
    }
    let mean_all = (sum_all / if cnt_all == 0 { 1 } else { cnt_all }) as u32;
    if mean_all > min_col + 35 { best_x as i32 } else { -1 }
}

/// Estimate anisotropic X/Y stretch ratio (`median(notehead_run_w / sp)`) from detected staves.
/// Returns `1` if stretched (`|ratio - 1.30| > 0.25`), `0` otherwise, `-1` on error.
/// `out_scale_ratio_2`: `[scale_x, med_ratio]`.
pub fn estimate_anisotropic_stretch_f32(
    h: usize,
    w: usize,
    gray: &[u8],
    y0: f32,
    y4: f32,
    sp: f32,
    out_scale_ratio_2: &mut [f32],
) -> i32 {
    if h == 0 || w == 0 || sp < 4.0 || out_scale_ratio_2.len() < 2 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n {
        return -1;
    }
    let ys = floor_f32_i32(y0 - sp * 1.5).max(0) as usize;
    let ye = (floor_f32_i32(y4 + sp * 1.5).min((h - 1) as i32)) as usize;
    let step = (sp * 0.25).max(1.0) as usize;
    let min_run = sp * 0.65;
    let max_run = sp * 2.6;
    let mut sum_r = 0.0_f32;
    let mut cnt = 0usize;
    let mut y = ys;
    while y <= ye {
        let row = y * w;
        let mut run = 0usize;
        let mut x = 0usize;
        while x <= w {
            let dark = x < w && gray[row + x] < 130;
            if dark {
                run += 1;
            } else if run > 0 {
                let rf = run as f32;
                if rf >= min_run && rf <= max_run {
                    sum_r += rf / sp;
                    cnt += 1;
                }
                run = 0;
            }
            x += 1;
        }
        y += step;
    }
    if cnt < 2 {
        out_scale_ratio_2[0] = 1.0;
        out_scale_ratio_2[1] = 1.30;
        return 0;
    }
    let mean = sum_r / (cnt as f32);
    let scale = 1.30 / mean.max(0.5);
    out_scale_ratio_2[0] = scale;
    out_scale_ratio_2[1] = mean;
    if abs_f32(mean - 1.30) > 0.25 { 1 } else { 0 }
}

/// Detect 5-line horizontal staves directly from grayscale pixels using periodic comb scoring.
/// Writes up to `max_staves` entries as `[y0, y1, y2, y3, y4, sp]` (`6 * f32` each).
/// Returns number of detected staves (`>= 0`), or `-1` on invalid input.
pub fn detect_staves_from_gray_u8(
    h: usize,
    w: usize,
    gray: &[u8],
    max_staves: usize,
    out_staves_6f32: &mut [f32],
) -> i32 {
    if h < 40 || w < 32 || max_staves == 0 || out_staves_6f32.len() < max_staves * 6 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n {
        return -1;
    }
    // Coarse per-row ink fraction via strided X scan (<= 128 samples/row)
    let x_step = if w > 128 { w / 128 } else { 1 };
    let mut row_dark_cap = [0u8; 4096];
    let eff_h = if h > 4096 { 4096 } else { h };
    let mut y = 0usize;
    while y < eff_h {
        let row = y * w;
        let mut dark = 0u32;
        let mut cnt = 0u32;
        let mut x = 0usize;
        while x < w {
            if gray[row + x] < 160 { dark += 1; }
            cnt += 1;
            x += x_step;
        }
        row_dark_cap[y] = if cnt == 0 { 0 } else { ((dark * 255) / cnt) as u8 };
        y += 1;
    }

    // Find best global staff-line spacing sp in [6..=40]
    let mut best_sp = 10usize;
    let mut best_score = 0u64;
    let mut sp = 6usize;
    while sp <= 40 && sp * 4 + 2 < eff_h {
        let mut sc = 0u64;
        let mut r = 0usize;
        while r + sp * 4 < eff_h {
            let s = row_dark_cap[r] as u64
                + row_dark_cap[r + sp] as u64
                + row_dark_cap[r + sp * 2] as u64
                + row_dark_cap[r + sp * 3] as u64
                + row_dark_cap[r + sp * 4] as u64;
            if s >= 300 {
                sc += s;
            }
            r += 1;
        }
        if sc > best_score {
            best_score = sc;
            best_sp = sp;
        }
        sp += 1;
    }
    if best_score == 0 {
        return 0;
    }

    let mut found = 0usize;
    let mut r = 0usize;
    while r + best_sp * 4 < eff_h && found < max_staves {
        let line_sum = row_dark_cap[r] as u32
            + row_dark_cap[r + best_sp] as u32
            + row_dark_cap[r + best_sp * 2] as u32
            + row_dark_cap[r + best_sp * 3] as u32
            + row_dark_cap[r + best_sp * 4] as u32;
        let all_5 = row_dark_cap[r] >= 100
            && row_dark_cap[r + best_sp] >= 100
            && row_dark_cap[r + best_sp * 2] >= 100
            && row_dark_cap[r + best_sp * 3] >= 100
            && row_dark_cap[r + best_sp * 4] >= 100;
        if line_sum >= 380 && all_5 {
            let base = found * 6;
            out_staves_6f32[base] = r as f32;
            out_staves_6f32[base + 1] = (r + best_sp) as f32;
            out_staves_6f32[base + 2] = (r + best_sp * 2) as f32;
            out_staves_6f32[base + 3] = (r + best_sp * 3) as f32;
            out_staves_6f32[base + 4] = (r + best_sp * 4) as f32;
            out_staves_6f32[base + 5] = best_sp as f32;
            found += 1;
            r += best_sp * 5;
        } else {
            r += 1;
        }
    }
    found as i32
}

/// Canonical integer tear/rip offset check between left and right vertical strips.
/// Returns vertical shift `dy` in `[-max_shift..=max_shift]` if significant tear step found (`>= 4 px`), else `0`.
pub fn detect_tear_offset_u8(h: usize, w: usize, gray: &[u8], max_shift: usize) -> i32 {
    if h < 32 || w < 32 {
        return 0;
    }
    let Some(n) = h.checked_mul(w) else { return 0; };
    if gray.len() < n {
        return 0;
    }
    let ms = if max_shift == 0 { 1 } else if max_shift > h / 4 { h / 4 } else { max_shift };
    let mid = w / 2;
    let mut best_dy = 0i32;
    let mut best_score = 0u64;
    let mut zero_score = 0u64;
    let mut dy = -(ms as i32);
    while dy <= ms as i32 {
        let mut sc = 0u64;
        let mut y = 0usize;
        while y < h {
            let yr = (y as i32) + dy;
            if yr >= 0 && (yr as usize) < h {
                let d_l = (255 - gray[y * w + (mid - 4)]) as u64;
                let d_r = (255 - gray[(yr as usize) * w + (mid + 4)]) as u64;
                sc += d_l * d_r;
            }
            y += 1;
        }
        if dy == 0 { zero_score = sc; }
        if sc > best_score {
            best_score = sc;
            best_dy = dy;
        }
        dy += 1;
    }
    if best_dy.abs() >= 4 && best_score > zero_score + zero_score / 4 { best_dy } else { 0 }
}

/// Detect dark missing-wedge or blank-erased damage bands along a staff region.
/// Returns count of damaged vertical strips (`>= 0`).
pub fn detect_page_damage_strips_u8(h: usize, w: usize, gray: &[u8], y0: usize, y1: usize) -> i32 {
    if h == 0 || w < 32 || y1 <= y0 || y1 >= h {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n {
        return -1;
    }
    let strips = 8usize;
    let sw = w / strips;
    let mut bad = 0i32;
    let mut s = 0usize;
    while s < strips {
        let x0 = s * sw;
        let x1 = if s == strips - 1 { w } else { x0 + sw };
        let mut dark = 0u32;
        let mut cnt = 0u32;
        let mut y = y0;
        while y <= y1 {
            let row = y * w;
            let mut x = x0;
            while x < x1 {
                if gray[row + x] < 140 { dark += 1; }
                cnt += 1;
                x += 1;
            }
            y += 1;
        }
        if cnt > 0 && dark * 100 >= cnt * 55 {
            bad += 1;
        }
        s += 1;
    }
    bad
}

/// Canonical time-signature & key-signature vote from opening detections.
/// `class_ids`: `TIER2A_CLASSES_*` indices (`time_C=24`, `time_cut=34`, `acc_#=4`, `acc_b=5`,
/// `digit_2=19`, `digit_3=20`, `digit_4=21`, `digit_6=22`, `digit_8=23`).
/// Writes `[time_num, time_den, key_fifths]` (`key_fifths`: `+n` sharps, `-n` flats, `0` = C).
pub fn infer_header_sig_from_detections(
    class_ids: &[u8],
    confs: &[f32],
    out_sig_3: &mut [i32],
) -> i32 {
    if out_sig_3.len() < 3 || class_ids.len() != confs.len() {
        return -1;
    }
    let mut sharp_cnt = 0i32;
    let mut flat_cnt = 0i32;
    let mut time_num = 4i32;
    let mut time_den = 4i32;
    let mut saw_time = false;
    let mut seen_digit = 0i32;

    let mut i = 0usize;
    while i < class_ids.len() {
        if confs[i] >= 0.20 {
            match class_ids[i] {
                4 => sharp_cnt += 1,
                5 => flat_cnt += 1,
                24 => { time_num = 4; time_den = 4; saw_time = true; }
                34 => { time_num = 2; time_den = 2; saw_time = true; }
                19..=23 => {
                    let v = match class_ids[i] {
                        19 => 2, 20 => 3, 21 => 4, 22 => 6, _ => 8,
                    };
                    if !saw_time {
                        if seen_digit == 0 {
                            time_num = v;
                            seen_digit = 1;
                        } else if v == 2 || v == 4 || v == 8 || v == 16 {
                            time_den = v;
                            saw_time = true;
                        }
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    let key_fifths = if sharp_cnt > flat_cnt {
        sharp_cnt.min(7)
    } else if flat_cnt > sharp_cnt {
        -(flat_cnt.min(7))
    } else {
        0
    };
    out_sig_3[0] = time_num;
    out_sig_3[1] = time_den;
    out_sig_3[2] = key_fifths;
    0
}
