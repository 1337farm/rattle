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
    if !x.is_finite() {
        return 0.0;
    }
    // O(1) range reduction so huge finite inputs (e.g. 1e30) never hang in a loop
    let k = (x / TWO_PI) as i64;
    if k != 0 && x.abs() < 1e9 {
        x -= (k as f32) * TWO_PI;
    } else if x.abs() >= 1e9 {
        return 0.0;
    }
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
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
    if src_w == 0
        || src_h == 0
        || !sx.is_finite()
        || !sy.is_finite()
        || sx < 0.0
        || sy < 0.0
        || sx > (src_w - 1) as f32
        || sy > (src_h - 1) as f32
    {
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
    let (Some(src_n), Some(n)) = (src_w.checked_mul(src_h), dst_w.checked_mul(dst_h)) else {
        return -1;
    };
    if src_w == 0
        || src_h == 0
        || src.len() < src_n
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
    let Some(n) = w.checked_mul(h) else {
        return -1;
    };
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
    if !tau_lo.is_finite() || !tau_hi.is_finite() || tau_hi <= tau_lo + 1e-3 {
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
    if n == 0 || ys.len() < n || keep.len() < n || !eps.is_finite() || eps < 0.0 {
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

/// Quadrant-folded zero-`libm` `(sin(deg), cos(deg))` accurate to <= 2.5e-8 rad at all angles
/// (exact {0, +-1} at 0, +-90, +-180 deg).
#[inline]
pub fn sin_cos_deg_f32(deg: f32) -> (f32, f32) {
    const PI: f32 = core::f32::consts::PI;
    const INV_90: f32 = 1.0 / 90.0;
    const DEG_TO_RAD: f32 = PI / 180.0;
    if !deg.is_finite() {
        return (0.0, 1.0);
    }
    let q_f = deg * INV_90;
    let k = if q_f >= 0.0 {
        (q_f + 0.5) as i32
    } else {
        (q_f - 0.5) as i32
    };
    let r = (deg - (k as f32) * 90.0) * DEG_TO_RAD;
    let r2 = r * r;
    let sin_r = r * (1.0 - r2 * (1.0 / 6.0 - r2 * (1.0 / 120.0 - r2 * (1.0 / 5040.0))));
    let cos_r = 1.0 - r2 * (0.5 - r2 * (1.0 / 24.0 - r2 * (1.0 / 720.0 - r2 * (1.0 / 40320.0))));
    match k & 3 {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

/// Safe bilinear lookup of 1D vertical curl `delta_y[0..n]` (guards n==0, n==1, NaN, OOB).
#[inline]
pub fn sample_delta_y_f32(delta_y: &[f32], sx: f32) -> f32 {
    let n = delta_y.len();
    if n == 0 || !sx.is_finite() {
        return 0.0;
    }
    if n == 1 {
        let v = delta_y[0];
        return if v.is_finite() { v } else { 0.0 };
    }
    let max_x = (n - 1) as f32;
    let mut xc = sx;
    if xc < 0.0 {
        xc = 0.0;
    } else if xc > max_x {
        xc = max_x;
    }
    let mut x0 = xc as usize;
    if x0 > n - 2 {
        x0 = n - 2;
    }
    let mut t = xc - (x0 as f32);
    if t < 0.0 {
        t = 0.0;
    } else if t > 1.0 {
        t = 1.0;
    }
    let y0 = delta_y[x0];
    let y1 = delta_y[x0 + 1];
    if !y0.is_finite() || !y1.is_finite() {
        return 0.0;
    }
    y0 + (y1 - y0) * t
}

/// Single-pass fused affine (scale + inverse cv2 rotation) + 1D vertical curl -> clamped Lanczos-3.
/// Zero heap/map_x/map_y buffers (`0 B` scratch).
pub fn warp_affine_curl_lanczos3_u8(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    scale: f32,
    rot_deg: f32,
    curl_dy: &[f32],
    border_val: u8,
) -> i32 {
    let (Some(src_n), Some(dst_n)) = (src_w.checked_mul(src_h), dst_w.checked_mul(dst_h)) else {
        return -2;
    };
    if src_w == 0
        || src_h == 0
        || dst_w == 0
        || dst_h == 0
        || !scale.is_finite()
        || scale <= 1e-6
        || !rot_deg.is_finite()
        || src.len() < src_n
        || dst.len() < dst_n
    {
        return -2;
    }
    let (sin_t, cos_t) = sin_cos_deg_f32(rot_deg);
    let inv_s = 1.0 / scale;
    let icx = ((src_w - 1) as f32) * 0.5;
    let icy = ((src_h - 1) as f32) * 0.5;
    let ocx = ((dst_w - 1) as f32) * 0.5;
    let ocy = ((dst_h - 1) as f32) * 0.5;
    let max_sx = (src_w - 1) as f32;
    let max_sy = (src_h - 1) as f32;
    let has_curl = !curl_dy.is_empty();

    let mut v = 0usize;
    while v < dst_h {
        let dv = (v as f32) - ocy;
        let row_off = v * dst_w;
        let mut u = 0usize;
        while u < dst_w {
            let du = (u as f32) - ocx;
            // Inverse cv2.getRotationMatrix2D: M^-1 maps (du, dv) -> (sx, sy_aff)
            let sx = icx + inv_s * (cos_t * du - sin_t * dv);
            let sy_aff = icy + inv_s * (sin_t * du + cos_t * dv);
            let sy = if has_curl {
                sy_aff + sample_delta_y_f32(curl_dy, sx)
            } else {
                sy_aff
            };
            dst[row_off + u] = if !sx.is_finite() || !sy.is_finite() || sx < 0.0 || sx > max_sx || sy < 0.0 || sy > max_sy {
                border_val
            } else {
                sample_lanczos3_clamped_u8(src, src_w, src_h, sx, sy)
            };
            u += 1;
        }
        v += 1;
    }
    0
}

/// Canonical `#![no_std]` interior polarity check (white ink on dark/colored paper).
/// Returns `1` if inverted, `0` otherwise, `-1` on invalid input.
pub fn detect_polarity_inverted_u8(h: usize, w: usize, gray: &[u8]) -> i32 {
    if h < 16 || w < 16 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n {
        return -1;
    }
    let y0 = h / 10;
    let y1 = (h * 9) / 10;
    let x0 = w / 10;
    let x1 = (w * 9) / 10;
    let mut sum = 0u64;
    let mut cnt = 0u64;
    let mut dark = 0u64;
    let mut bright = 0u64;
    let sy = if (y1 - y0) > 64 { (y1 - y0) / 64 } else { 1 };
    let sx = if (x1 - x0) > 64 { (x1 - x0) / 64 } else { 1 };
    let mut y = y0;
    while y < y1 {
        let row = y * w;
        let mut x = x0;
        while x < x1 {
            let v = gray[row + x];
            sum += v as u64;
            cnt += 1;
            if v < 110 { dark += 1; }
            if v > 180 { bright += 1; }
            x += sx;
        }
        y += sy;
    }
    if cnt == 0 {
        return 0;
    }
    let mean = (sum as f32) / (cnt as f32);
    let dark_frac = (dark as f32) / (cnt as f32);
    let bright_frac = (bright as f32) / (cnt as f32);
    if mean < 105.0 && dark_frac > 0.60 && bright_frac < 0.25 { 1 } else { 0 }
}

/// Canonical `#![no_std]` active bright-page bounding box detector (`[x0, y0, w, h]`).
/// Returns `0` on success, `-1` on invalid input.
pub fn detect_active_page_bounds_u8(h: usize, w: usize, gray: &[u8], thr: u8, out_xywh: &mut [i32]) -> i32 {
    if h == 0 || w == 0 || out_xywh.len() < 4 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n {
        return -1;
    }
    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    let mut found = false;
    let mut y = 0usize;
    while y < h {
        let row = y * w;
        let mut x = 0usize;
        while x < w {
            if gray[row + x] >= thr {
                if !found {
                    min_x = x; max_x = x; min_y = y; max_y = y;
                    found = true;
                } else {
                    if x < min_x { min_x = x; }
                    if x > max_x { max_x = x; }
                    if y < min_y { min_y = y; }
                    if y > max_y { max_y = y; }
                }
            }
            x += 1;
        }
        y += 1;
    }
    if !found {
        out_xywh[0] = 0; out_xywh[1] = 0; out_xywh[2] = w as i32; out_xywh[3] = h as i32;
    } else {
        out_xywh[0] = min_x as i32;
        out_xywh[1] = min_y as i32;
        out_xywh[2] = (max_x - min_x + 1) as i32;
        out_xywh[3] = (max_y - min_y + 1) as i32;
    }
    0
}

/// Canonical `#![no_std]` vertical fold/crease suppressor preserving horizontal staff lines.
/// Returns count of suppressed columns (`>= 0`) on success, or `-1` on invalid input.
pub fn suppress_fold_creases_u8(h: usize, w: usize, gray: &[u8], out_gray: &mut [u8]) -> i32 {
    if h < 16 || w < 8 {
        return -1;
    }
    let Some(n) = h.checked_mul(w) else { return -1; };
    if gray.len() < n || out_gray.len() < n {
        return -1;
    }
    out_gray[..n].copy_from_slice(&gray[..n]);
    let step = if h > 32 { h / 32 } else { 1 };
    let mut suppressed = 0i32;
    let mut x = 3usize;
    while x + 3 < w {
        let mut sum_nb = 0i32;
        let mut sum_c = 0i32;
        let mut consistent = 0i32;
        let mut total = 0i32;
        let mut y = 0usize;
        while y < h {
            let row = y * w;
            let p_nb = ((gray[row + x - 3] as i32) + (gray[row + x + 3] as i32)) / 2;
            let p_c = gray[row + x] as i32;
            sum_nb += p_nb;
            sum_c += p_c;
            if p_nb - p_c >= 12 {
                consistent += 1;
            }
            total += 1;
            y += step;
        }
        if total > 0 {
            let dip = (sum_nb - sum_c) / total;
            if dip >= 18 && dip <= 120 && consistent * 100 >= total * 65 {
                suppressed += 1;
                let mut y2 = 0usize;
                while y2 < h {
                    let row = y2 * w;
                    let p_nb = ((gray[row + x - 3] as i32) + (gray[row + x + 3] as i32)) / 2;
                    if p_nb >= 160 {
                        out_gray[row + x] = p_nb as u8;
                    }
                    y2 += 1;
                }
            }
        }
        x += 1;
    }
    suppressed
}
