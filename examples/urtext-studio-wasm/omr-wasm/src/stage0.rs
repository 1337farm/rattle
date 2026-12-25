//! Zero-alloc `#![no_std]` Stage 0 canonicalization kernels for `omr-wasm`.
//!
//! Mirrors `examples/urtext-studio-wasm/src/omr_stage0_core.rt` and
//! `examples/urtext-studio-wasm/omr/OMR_STAGE0_DIRECTIVE.md`:
//!   - Single-pass clamped Lanczos-3 resampling (zero Gibbs ringing, zero chained warps)
//!   - Lossless dihedral pixel-index permutation (`0° / 90° / 180° / 270° / flip_h / flip_v`)
//!   - Soft-knee cubic Hermite verso bleed-through lift via 256-entry LUT
//!   - Zero-mean 5-line periodic comb scorer (`0°/180°` vs `90°/270°`)

#[inline]
fn fast_sin_f32(mut x: f32) -> f32 {
    const PI: f32 = core::f32::consts::PI;
    const TWO_PI: f32 = 2.0 * PI;
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    if x > 0.5 * PI {
        x = PI - x;
    } else if x < -0.5 * PI {
        x = -PI - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 * (0.16666667 - x2 * (0.008333334 - x2 * 0.0001984127)))
}

#[inline]
pub fn lanczos3_f32(t: f32) -> f32 {
    let at = if t < 0.0 { -t } else { t };
    if at < 1e-6 {
        return 1.0;
    }
    if at >= 3.0 {
        return 0.0;
    }
    let px = core::f32::consts::PI * at;
    let px3 = px / 3.0;
    (fast_sin_f32(px) / px) * (fast_sin_f32(px3) / px3)
}

#[inline]
fn lanczos3_weights_f32(frac: f32) -> [f32; 6] {
    let mut w = [0.0f32; 6];
    let mut sum = 0.0f32;
    let mut i = 0usize;
    while i < 6 {
        let v = lanczos3_f32((i as f32) - 2.0 - frac);
        w[i] = v;
        sum += v;
        i += 1;
    }
    if sum > 1e-6 || sum < -1e-6 {
        let inv = 1.0 / sum;
        let mut j = 0usize;
        while j < 6 {
            w[j] *= inv;
            j += 1;
        }
    }
    w
}

/// Sample one pixel at `(sx, sy)` from `src[src_h, src_w]` using separable 6x6 Lanczos-3
/// with strict `2x2` central neighborhood `[min_nb, max_nb]` overshoot clamping.
#[inline]
pub fn sample_lanczos3_clamped_u8(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    sx: f32,
    sy: f32,
) -> u8 {
    if sx < 0.0 || sy < 0.0 || sx > (src_w - 1) as f32 || sy > (src_h - 1) as f32 {
        return 0;
    }
    let x0 = sx as isize;
    let y0 = sy as isize;
    let fx = sx - (x0 as f32);
    let fy = sy - (y0 as f32);
    let wx = lanczos3_weights_f32(fx);
    let wy = lanczos3_weights_f32(fy);

    // 2x2 central neighborhood bounds for Gibbs ringing suppression
    let cx0 = x0.clamp(0, (src_w - 1) as isize) as usize;
    let cx1 = (x0 + 1).clamp(0, (src_w - 1) as isize) as usize;
    let cy0 = y0.clamp(0, (src_h - 1) as isize) as usize;
    let cy1 = (y0 + 1).clamp(0, (src_h - 1) as isize) as usize;
    let p00 = src[cy0 * src_w + cx0];
    let p01 = src[cy0 * src_w + cx1];
    let p10 = src[cy1 * src_w + cx0];
    let p11 = src[cy1 * src_w + cx1];
    let min_nb = p00.min(p01).min(p10).min(p11) as f32;
    let max_nb = p00.max(p01).max(p10).max(p11) as f32;

    let mut acc = 0.0f32;
    let mut ky = 0usize;
    while ky < 6 {
        let yy = (y0 + (ky as isize) - 2).clamp(0, (src_h - 1) as isize) as usize;
        let row = yy * src_w;
        let mut row_acc = 0.0f32;
        let mut kx = 0usize;
        while kx < 6 {
            let xx = (x0 + (kx as isize) - 2).clamp(0, (src_w - 1) as isize) as usize;
            row_acc += wx[kx] * (src[row + xx] as f32);
            kx += 1;
        }
        acc += wy[ky] * row_acc;
        ky += 1;
    }

    let clamped = if acc < min_nb {
        min_nb
    } else if acc > max_nb {
        max_nb
    } else {
        acc
    };
    let rounded = (clamped + 0.5) as i32;
    if rounded < 0 {
        0
    } else if rounded > 255 {
        255
    } else {
        rounded as u8
    }
}

/// Single-pass composed backward resample from dense `(map_x, map_y)` arrays.
pub fn resample_lanczos3_clamped_u8(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    map_x: &[f32],
    map_y: &[f32],
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
) -> i32 {
    let n = dst_w * dst_h;
    if src_w == 0
        || src_h == 0
        || src.len() < src_w * src_h
        || map_x.len() < n
        || map_y.len() < n
        || dst.len() < n
    {
        return -1;
    }
    let mut i = 0usize;
    while i < n {
        dst[i] = sample_lanczos3_clamped_u8(src, src_w, src_h, map_x[i], map_y[i]);
        i += 1;
    }
    0
}

/// Lossless dihedral pixel-index permutation (`mode`: 0=id, 1=rot180, 2=flip_h, 3=flip_v).
pub fn permute_dihedral_u8(src: &[u8], dst: &mut [u8], w: usize, h: usize, mode: u32) -> i32 {
    let n = w * h;
    if w == 0 || h == 0 || src.len() < n || dst.len() < n {
        return -1;
    }
    let mut y = 0usize;
    while y < h {
        let mut x = 0usize;
        while x < w {
            let (sx, sy) = match mode {
                0 => (x, y),
                1 => (w - 1 - x, h - 1 - y),
                2 => (w - 1 - x, y),
                3 => (x, h - 1 - y),
                _ => return -2,
            };
            dst[y * w + x] = src[sy * w + sx];
            x += 1;
        }
        y += 1;
    }
    0
}

/// Soft-knee cubic Hermite verso bleed-through lift via a 256-entry stack LUT (zero per-pixel FP).
pub fn bleed_lift_hermite_u8(ink: &mut [u8], tau_lo: f32, tau_hi: f32) {
    if tau_hi <= tau_lo + 1e-3 {
        return;
    }
    let mut lut = [0u8; 256];
    let inv = 1.0 / (tau_hi - tau_lo);
    let mut v = 0usize;
    while v < 256 {
        let f = v as f32;
        let mut t = (tau_hi - f) * inv;
        if t < 0.0 {
            t = 0.0;
        } else if t > 1.0 {
            t = 1.0;
        }
        let alpha = t * t * (3.0 - 2.0 * t);
        let out = (f * (1.0 - alpha) + 0.5) as i32;
        lut[v] = if out < 0 { 0 } else if out > 255 { 255 } else { out as u8 };
        v += 1;
    }
    let mut i = 0usize;
    while i < ink.len() {
        ink[i] = lut[ink[i] as usize];
        i += 1;
    }
}

/// Zero-mean 5-line periodic comb scorer (`proj` length >= `5 * sp + 2`).
pub fn score_5line_comb_f32(proj: &[f32], sp: usize) -> f32 {
    if sp < 3 || proj.len() < 5 * sp + 2 {
        return 0.0;
    }
    let half = sp / 2;
    let limit = proj.len() - 4 * sp - 1;
    let mut best = 0.0f32;
    let mut y0 = half;
    while y0 < limit {
        let mut arr = [
            proj[y0],
            proj[y0 + sp],
            proj[y0 + 2 * sp],
            proj[y0 + 3 * sp],
            proj[y0 + 4 * sp],
        ];
        let mut a = 0usize;
        while a < 5 {
            let mut b = a + 1;
            while b < 5 {
                if arr[b] < arr[a] {
                    let tmp = arr[a];
                    arr[a] = arr[b];
                    arr[b] = tmp;
                }
                b += 1;
            }
            a += 1;
        }
        if arr[2] > 1e-5 && arr[0] > 0.25 * arr[2] {
            let line_avg = (arr[0] + arr[1] + arr[2] + arr[3] + arr[4]) * 0.2;
            let gap_avg = (proj[y0 + half]
                + proj[y0 + sp + half]
                + proj[y0 + 2 * sp + half]
                + proj[y0 + 3 * sp + half])
                * 0.25;
            let sc = line_avg - gap_avg;
            if sc > best {
                best = sc;
            }
        }
        y0 += 1;
    }
    best
}

#[inline]
fn point_seg_dist_sq_f32(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        let ex = px - ax;
        let ey = py - ay;
        return ex * ex + ey * ey;
    }
    let mut t = ((px - ax) * dx + (py - ay) * dy) / len_sq;
    if t < 0.0 {
        t = 0.0;
    } else if t > 1.0 {
        t = 1.0;
    }
    let ex = px - (ax + t * dx);
    let ey = py - (ay + t * dy);
    ex * ex + ey * ey
}

/// Iterative stack-bounded Ramer-Douglas-Peucker simplification (zero heap, zero recursion).
/// Writes 1/0 into `keep[0..n]` and returns number of kept vertices.
pub fn rdp_mark_iterative_f32(xs: &[f32], ys: &[f32], eps: f32, keep: &mut [u8]) -> usize {
    let n = xs.len();
    if n == 0 || ys.len() < n || keep.len() < n {
        return 0;
    }
    let mut i = 0usize;
    while i < n {
        keep[i] = 0;
        i += 1;
    }
    keep[0] = 1;
    if n == 1 {
        return 1;
    }
    keep[n - 1] = 1;
    if n == 2 {
        return 2;
    }
    let eps_sq = eps * eps;
    let mut stack = [(0usize, 0usize); 64];
    let mut sp = 0usize;
    stack[sp] = (0, n - 1);
    sp += 1;
    while sp > 0 {
        sp -= 1;
        let (a, b) = stack[sp];
        if b <= a + 1 {
            continue;
        }
        let mut max_d2 = -1.0f32;
        let mut max_idx = a;
        let mut k = a + 1;
        while k < b {
            let d2 = point_seg_dist_sq_f32(xs[k], ys[k], xs[a], ys[a], xs[b], ys[b]);
            if d2 > max_d2 {
                max_d2 = d2;
                max_idx = k;
            }
            k += 1;
        }
        if max_d2 > eps_sq && max_idx > a && max_idx < b {
            keep[max_idx] = 1;
            if sp + 2 <= 64 {
                stack[sp] = (a, max_idx);
                sp += 1;
                stack[sp] = (max_idx, b);
                sp += 1;
            }
        }
    }
    let mut kept = 0usize;
    let mut j = 0usize;
    while j < n {
        if keep[j] != 0 {
            kept += 1;
        }
        j += 1;
    }
    kept
}

/// Classify a traced contour strictly from staff-relative (`sp`) invariants.
/// Codes: 0=unknown, 1=staff_line, 2=stem_or_barline, 3=beam, 4=slur_or_tie, 5=notehead, 6=dot.
#[inline]
pub fn classify_stroke_sp_u32(
    width_sp: f32,
    height_sp: f32,
    area_sp2: f32,
    sagitta_ratio: f32,
    fill_ratio: f32,
) -> u32 {
    if width_sp <= 0.45 && height_sp <= 0.45 && area_sp2 >= 0.015 && area_sp2 <= 0.28 {
        return 6;
    }
    if width_sp >= 6.0 && height_sp <= 0.40 {
        return 1;
    }
    if height_sp >= 1.8 && width_sp <= 0.35 {
        return 2;
    }
    if width_sp >= 0.55
        && width_sp <= 1.85
        && height_sp >= 0.45
        && height_sp <= 1.45
        && fill_ratio >= 0.45
    {
        return 5;
    }
    if width_sp >= 1.4 && sagitta_ratio >= 0.08 && fill_ratio < 0.45 {
        return 4;
    }
    if width_sp >= 1.4 && height_sp <= 1.6 && sagitta_ratio < 0.08 {
        return 3;
    }
    0
}
