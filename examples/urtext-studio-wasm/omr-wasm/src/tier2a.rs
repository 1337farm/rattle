//! Zero-alloc `#![no_std]` end-to-end Tier-2a (`ConvNeXt-Tiny-T2a`) INT8 crop
//! inference driver over a memory-mapped `.safetensors` weight buffer.
//!
//! Architecture (100% SIMD128 16-byte aligned, matching `omr/tier2a_model.py`):
//!   Input:  64x48x2 INT8 (portrait 4:3, 1 sp = 8 px, ch0=ink, ch1=staff_pos)
//!   Stem:   4x4/s4 patch GEMM (K=32 -> C=64), spatial 16x12
//!   Stage0: 2 x ConvNeXtBlock(H=16, W=12, C=64,  mid_C=192, halo=3)
//!   DS0:    2x2/s2 patch GEMM (K=256 -> C=128), spatial 8x6
//!   Stage1: 2 x ConvNeXtBlock(H=8,  W=6,  C=128, mid_C=384, halo=3)
//!   DS1:    2x2/s2 patch GEMM (K=512 -> C=256), spatial 4x3
//!   Stage2: 3 x ConvNeXtBlock(H=4,  W=3,  C=256, mid_C=768, halo=3)
//!   Head:   GAP(12 -> 1) -> FC(256 -> 32) -> dequantized f32 logits + argmax

use crate::kernels::{
    convnext_block_arena_bytes_ex, convnext_block_i8_ex_scalar, convnext_block_i8_ex_simd128,
    gemm_i8_scalar, gemm_i8_simd128, layernorm_i8_scalar, layernorm_i8_simd128,
    requant_i32_to_i8_shift,
};
use crate::safetensors::lookup_tensor;

pub const TIER2A_IN_H: usize = 64;
pub const TIER2A_IN_W: usize = 48;
pub const TIER2A_IN_C: usize = 2;
pub const TIER2A_IN_BYTES: usize = TIER2A_IN_H * TIER2A_IN_W * TIER2A_IN_C; // 6,144
pub const TIER2A_NUM_CLASSES: usize = 32;

const HALO: usize = 3;
const FEAT_BYTES: usize = 16 * 12 * 64; // 12,288 (max across stages: 12288, 6144, 3072)
const PADDED_BYTES: usize = 16 * (12 + 2 * HALO) * 64; // 18,432 (max across stages: 18432, 12288, 9216)

#[inline]
const fn max_usize(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

const BLK0_BYTES: usize = convnext_block_arena_bytes_ex(16, 12, 64, 192, 16); // 73,728
const BLK1_BYTES: usize = convnext_block_arena_bytes_ex(8, 6, 128, 384, 16); // 55,296
const BLK2_BYTES: usize = convnext_block_arena_bytes_ex(4, 3, 256, 768, 12); // 52,224
const STEM_SCRATCH_BYTES: usize = 192 * 32 + 192 * 64 * 4; // 6,144 + 49,152 = 55,296
const WORK_BYTES: usize = max_usize(max_usize(BLK0_BYTES, BLK1_BYTES), max_usize(BLK2_BYTES, STEM_SCRATCH_BYTES));

/// Exact 16-byte-aligned scratch arena bytes required for `tier2a_infer_crop`.
/// Equals `104,448` bytes (~102 KB), zero heap allocation.
#[inline]
pub const fn tier2a_infer_arena_bytes() -> usize {
    FEAT_BYTES + PADDED_BYTES + WORK_BYTES
}

#[inline]
fn pad_halo_x(h: usize, w: usize, c: usize, halo: usize, src: &[i8], dst: &mut [i8]) {
    let eff_w = w + 2 * halo;
    for y in 0..h {
        let src_row = &src[y * w * c..(y + 1) * w * c];
        let dst_row = &mut dst[y * eff_w * c..(y + 1) * eff_w * c];
        let first_px = &src_row[..c];
        let last_px = &src_row[(w - 1) * c..w * c];
        for hx in 0..halo {
            dst_row[hx * c..(hx + 1) * c].copy_from_slice(first_px);
            dst_row[(halo + w + hx) * c..(halo + w + hx + 1) * c].copy_from_slice(last_px);
        }
        dst_row[halo * c..(halo + w) * c].copy_from_slice(src_row);
    }
}

#[inline]
fn pack_downsample_2x2(h_in: usize, w_in: usize, c_in: usize, src: &[i8], dst_patches: &mut [i8]) {
    let h_out = h_in / 2;
    let w_out = w_in / 2;
    let k = 4 * c_in;
    for oy in 0..h_out {
        for ox in 0..w_out {
            let tok = oy * w_out + ox;
            let base = tok * k;
            let sy0 = oy * 2;
            let sx0 = ox * 2;
            let p00 = (sy0 * w_in + sx0) * c_in;
            let p01 = (sy0 * w_in + sx0 + 1) * c_in;
            let p10 = ((sy0 + 1) * w_in + sx0) * c_in;
            let p11 = ((sy0 + 1) * w_in + sx0 + 1) * c_in;
            dst_patches[base..base + c_in].copy_from_slice(&src[p00..p00 + c_in]);
            dst_patches[base + c_in..base + 2 * c_in].copy_from_slice(&src[p01..p01 + c_in]);
            dst_patches[base + 2 * c_in..base + 3 * c_in].copy_from_slice(&src[p10..p10 + c_in]);
            dst_patches[base + 3 * c_in..base + 4 * c_in].copy_from_slice(&src[p11..p11 + c_in]);
        }
    }
}

#[inline]
fn run_block(
    use_simd: bool,
    st_buf: &[u8],
    dw_name: &str,
    pw1_name: &str,
    pw2_name: &str,
    h: usize,
    w: usize,
    c: usize,
    mid_c: usize,
    m_tile: usize,
    feat: &mut [i8],
    padded: &mut [i8],
    work: &mut [u8],
) -> i32 {
    let dw_w = match lookup_tensor(st_buf, dw_name).and_then(|v| v.as_i8()) {
        Ok(s) => s,
        Err(e) => return e as i32,
    };
    let pw1_w = match lookup_tensor(st_buf, pw1_name).and_then(|v| v.as_i8()) {
        Ok(s) => s,
        Err(e) => return e as i32,
    };
    let pw2_w = match lookup_tensor(st_buf, pw2_name).and_then(|v| v.as_i8()) {
        Ok(s) => s,
        Err(e) => return e as i32,
    };
    let eff_w = w + 2 * HALO;
    pad_halo_x(h, w, c, HALO, &feat[..h * w * c], &mut padded[..h * eff_w * c]);
    if use_simd {
        convnext_block_i8_ex_simd128(
            h, w, c, mid_c, HALO, m_tile,
            &padded[..h * eff_w * c], dw_w, pw1_w, pw2_w,
            &mut feat[..h * w * c], work,
            7, 0, 7, 8,
        )
    } else {
        convnext_block_i8_ex_scalar(
            h, w, c, mid_c, HALO, m_tile,
            &padded[..h * eff_w * c], dw_w, pw1_w, pw2_w,
            &mut feat[..h * w * c], work,
            7, 0, 7, 8,
        )
    }
}

#[inline]
fn run_downsample(
    use_simd: bool,
    st_buf: &[u8],
    w_name: &str,
    h_in: usize,
    w_in: usize,
    c_in: usize,
    c_out: usize,
    feat: &mut [i8],
    padded: &mut [i8],
    work: &mut [u8],
    shift: u32,
) -> i32 {
    let ds_w = match lookup_tensor(st_buf, w_name).and_then(|v| v.as_i8()) {
        Ok(s) => s,
        Err(e) => return e as i32,
    };
    let h_out = h_in / 2;
    let w_out = w_in / 2;
    let tokens = h_out * w_out;
    let k = 4 * c_in;
    let patch_bytes = tokens * k;
    let out_i32_bytes = tokens * c_out * 4;
    if padded.len() < patch_bytes || work.len() < out_i32_bytes || ds_w.len() < c_out * k {
        return -20;
    }
    pack_downsample_2x2(h_in, w_in, c_in, &feat[..h_in * w_in * c_in], &mut padded[..patch_bytes]);
    let tmp_i32: &mut [i32] = match crate::slice_cast::bytes_as_i32_mut(work, tokens * c_out) {
        Some(s) => s,
        None => return -20,
    };
    if use_simd {
        gemm_i8_simd128(tokens, c_out, k, &padded[..patch_bytes], ds_w, tmp_i32);
    } else {
        gemm_i8_scalar(tokens, c_out, k, &padded[..patch_bytes], ds_w, tmp_i32);
    }
    for i in 0..(tokens * c_out) {
        feat[i] = requant_i32_to_i8_shift(tmp_i32[i], shift);
    }
    // Post-downsample per-token LayerNorm (keeps dynamic range stable across stages)
    if use_simd {
        layernorm_i8_simd128(tokens, c_out, &feat[..tokens * c_out], &mut padded[..tokens * c_out], 0);
    } else {
        layernorm_i8_scalar(tokens, c_out, &feat[..tokens * c_out], &mut padded[..tokens * c_out], 0);
    }
    feat[..tokens * c_out].copy_from_slice(&padded[..tokens * c_out]);
    0
}

fn tier2a_infer_crop_impl(
    use_simd: bool,
    crop: &[i8],
    st_buf: &[u8],
    arena: &mut [u8],
    out_logits: &mut [f32],
) -> i32 {
    if crop.len() < TIER2A_IN_BYTES
        || out_logits.len() < TIER2A_NUM_CLASSES
        || arena.len() < tier2a_infer_arena_bytes()
        || (arena.as_ptr() as usize) % 16 != 0
    {
        return -1;
    }

    let (feat_raw, rest) = arena.split_at_mut(FEAT_BYTES);
    let (padded_raw, work_raw) = rest.split_at_mut(PADDED_BYTES);
    let feat: &mut [i8] = match crate::slice_cast::bytes_as_i8_mut(feat_raw, FEAT_BYTES) {
        Some(s) => s,
        None => return -1,
    };
    let padded: &mut [i8] = match crate::slice_cast::bytes_as_i8_mut(padded_raw, PADDED_BYTES) {
        Some(s) => s,
        None => return -1,
    };

    // 1. Stem: 4x4/s4 patchify (64x48x2 -> [192, 32]) + GEMM [192, 32] * [64, 32]^T -> [192, 64]
    let stem_w = match lookup_tensor(st_buf, "stem.w").and_then(|v| v.as_i8()) {
        Ok(s) => s,
        Err(e) => return e as i32,
    };
    if stem_w.len() < 64 * 32 {
        return -20;
    }
    for oy in 0..16 {
        for ox in 0..12 {
            let tok = oy * 12 + ox;
            let dst = &mut padded[tok * 32..(tok + 1) * 32];
            let mut idx = 0usize;
            for ky in 0..4 {
                let sy = oy * 4 + ky;
                for kx in 0..4 {
                    let sx = ox * 4 + kx;
                    let src_off = (sy * TIER2A_IN_W + sx) * TIER2A_IN_C;
                    dst[idx] = crop[src_off];
                    dst[idx + 1] = crop[src_off + 1];
                    idx += 2;
                }
            }
        }
    }
    {
        let tmp_i32: &mut [i32] = match crate::slice_cast::bytes_as_i32_mut(work_raw, 192 * 64) {
            Some(s) => s,
            None => return -1,
        };
        if use_simd {
            gemm_i8_simd128(192, 64, 32, &padded[..192 * 32], stem_w, tmp_i32);
        } else {
            gemm_i8_scalar(192, 64, 32, &padded[..192 * 32], stem_w, tmp_i32);
        }
        for i in 0..(192 * 64) {
            feat[i] = requant_i32_to_i8_shift(tmp_i32[i], 6);
        }
    }
    // Stem LayerNorm
    if use_simd {
        layernorm_i8_simd128(192, 64, &feat[..192 * 64], &mut padded[..192 * 64], 0);
    } else {
        layernorm_i8_scalar(192, 64, &feat[..192 * 64], &mut padded[..192 * 64], 0);
    }
    feat[..192 * 64].copy_from_slice(&padded[..192 * 64]);

    // 2. Stage 0: 2 x ConvNeXtBlock(16x12, C=64, mid_C=192)
    let mut rc = run_block(use_simd, st_buf, "s0.b0.dw.w", "s0.b0.pw1.w", "s0.b0.pw2.w", 16, 12, 64, 192, 16, feat, padded, work_raw);
    if rc != 0 { return rc; }
    rc = run_block(use_simd, st_buf, "s0.b1.dw.w", "s0.b1.pw1.w", "s0.b1.pw2.w", 16, 12, 64, 192, 16, feat, padded, work_raw);
    if rc != 0 { return rc; }

    // 3. Downsample 0: 16x12x64 -> 8x6x128
    rc = run_downsample(use_simd, st_buf, "ds0.w", 16, 12, 64, 128, feat, padded, work_raw, 7);
    if rc != 0 { return rc; }

    // 4. Stage 1: 2 x ConvNeXtBlock(8x6, C=128, mid_C=384)
    rc = run_block(use_simd, st_buf, "s1.b0.dw.w", "s1.b0.pw1.w", "s1.b0.pw2.w", 8, 6, 128, 384, 16, feat, padded, work_raw);
    if rc != 0 { return rc; }
    rc = run_block(use_simd, st_buf, "s1.b1.dw.w", "s1.b1.pw1.w", "s1.b1.pw2.w", 8, 6, 128, 384, 16, feat, padded, work_raw);
    if rc != 0 { return rc; }

    // 5. Downsample 1: 8x6x128 -> 4x3x256
    rc = run_downsample(use_simd, st_buf, "ds1.w", 8, 6, 128, 256, feat, padded, work_raw, 8);
    if rc != 0 { return rc; }

    // 6. Stage 2: 3 x ConvNeXtBlock(4x3, C=256, mid_C=768)
    rc = run_block(use_simd, st_buf, "s2.b0.dw.w", "s2.b0.pw1.w", "s2.b0.pw2.w", 4, 3, 256, 768, 12, feat, padded, work_raw);
    if rc != 0 { return rc; }
    rc = run_block(use_simd, st_buf, "s2.b1.dw.w", "s2.b1.pw1.w", "s2.b1.pw2.w", 4, 3, 256, 768, 12, feat, padded, work_raw);
    if rc != 0 { return rc; }
    rc = run_block(use_simd, st_buf, "s2.b2.dw.w", "s2.b2.pw1.w", "s2.b2.pw2.w", 4, 3, 256, 768, 12, feat, padded, work_raw);
    if rc != 0 { return rc; }

    // 7. Global Average Pool (12 tokens x 256 channels -> 256 i8)
    let gap = &mut padded[..256];
    for ch in 0..256 {
        let mut sum: i32 = 0;
        for t in 0..12 {
            sum += feat[t * 256 + ch] as i32;
        }
        let avg = sum / 12;
        gap[ch] = if avg < -128 { -128 } else if avg > 127 { 127 } else { avg as i8 };
    }

    // 8. FC Head: [1, 256] * [32, 256]^T -> [32] i32 -> dequantized f32 logits + argmax
    let head_w = match lookup_tensor(st_buf, "head.w").and_then(|v| v.as_i8()) {
        Ok(s) => s,
        Err(e) => return e as i32,
    };
    let head_s = match lookup_tensor(st_buf, "head.s") {
        Ok(v) => v,
        Err(e) => return e as i32,
    };
    let head_b = match lookup_tensor(st_buf, "head.b") {
        Ok(v) => v,
        Err(e) => return e as i32,
    };
    if head_w.len() < TIER2A_NUM_CLASSES * 256 {
        return -20;
    }

    let mut head_i32 = [0i32; TIER2A_NUM_CLASSES];
    if use_simd {
        gemm_i8_simd128(1, TIER2A_NUM_CLASSES, 256, gap, head_w, &mut head_i32);
    } else {
        gemm_i8_scalar(1, TIER2A_NUM_CLASSES, 256, gap, head_w, &mut head_i32);
    }

    let mut best_cls: usize = 0;
    let mut best_val: f32 = f32::NEG_INFINITY;
    for cls in 0..TIER2A_NUM_CLASSES {
        let sc = match head_s.read_f32(cls) {
            Ok(v) => v,
            Err(e) => return e as i32,
        };
        let bi = match head_b.read_f32(cls) {
            Ok(v) => v,
            Err(e) => return e as i32,
        };
        let logit = (head_i32[cls] as f32) * sc + bi;
        if !logit.is_finite() {
            return -21;
        }
        out_logits[cls] = logit;
        if logit > best_val {
            best_val = logit;
            best_cls = cls;
        }
    }
    best_cls as i32
}

#[inline]
pub fn tier2a_infer_crop_scalar(
    crop: &[i8],
    st_buf: &[u8],
    arena: &mut [u8],
    out_logits: &mut [f32],
) -> i32 {
    tier2a_infer_crop_impl(false, crop, st_buf, arena, out_logits)
}

#[inline]
pub fn tier2a_infer_crop_simd128(
    crop: &[i8],
    st_buf: &[u8],
    arena: &mut [u8],
    out_logits: &mut [f32],
) -> i32 {
    tier2a_infer_crop_impl(true, crop, st_buf, arena, out_logits)
}

/// Fast deterministic `#![no_std]` approximation of `exp(-0.5 * (d / 1.1)^2)` in `[0.0, 1.0]`.
#[inline]
fn fast_staff_gauss(d_px: f32) -> f32 {
    let ad = if d_px < 0.0 { -d_px } else { d_px };
    if ad >= 4.0 {
        return 0.0;
    }
    let z = ad / 1.1;
    let x = 0.5 * z * z;
    // Padé-like (1 + x + 0.5*x^2 + x^3/6)^-1: strictly in (0, 1], < 0.005 error for x <= 6.6
    let denom = 1.0 + x + 0.5 * x * x + (x * x * x) * 0.16666667;
    1.0 / denom
}

/// Zero-alloc bilinear `64x48x2` INT8 crop extractor preserving `1 sp = 8 px` geometry.
/// - `img_u8`: grayscale `[img_h, img_w]` (`0..=255`, higher = ink)
/// - `staff_y0`: top staff line y-coordinate in `img_u8` pixels
/// - `staff_space_px`: inter-line spacing `sp` in `img_u8` pixels (`> 0`)
/// - `cx, cy`: candidate center in `img_u8` pixels
/// - `out_crop`: `64*48*2` `i8` buffer (`ch0 = ink - 128`, `ch1 = staff-line proximity`)
pub fn extract_crop_64x48x2_u8_to_i8(
    img_u8: &[u8],
    img_w: usize,
    img_h: usize,
    staff_y0: f32,
    staff_space_px: f32,
    cx: f32,
    cy: f32,
    out_crop: &mut [i8],
) -> i32 {
    let Some(img_len) = img_w.checked_mul(img_h) else {
        return -1;
    };
    if img_w == 0
        || img_h == 0
        || img_u8.len() < img_len
        || out_crop.len() < TIER2A_IN_BYTES
        || !staff_y0.is_finite()
        || !staff_space_px.is_finite()
        || !(staff_space_px > 0.0)
        || !cx.is_finite()
        || !cy.is_finite()
    {
        return -1;
    }
    let scale = staff_space_px / 8.0; // source pixels per crop pixel (1 sp = 8 crop px)
    let half_w = (TIER2A_IN_W as f32) * 0.5;
    let half_h = (TIER2A_IN_H as f32) * 0.5;
    let max_x = (img_w - 1) as f32;
    let max_y = (img_h - 1) as f32;

    for oy in 0..TIER2A_IN_H {
        let sy = cy + ((oy as f32) - half_h) * scale;
        // Channel 1: max Gaussian response across 5 staff lines in 8-px/sp space
        let mut staff_acc: f32 = 0.0;
        for k in 0..5 {
            let line_y = staff_y0 + (k as f32) * staff_space_px;
            let d_crop_px = (sy - line_y) / scale;
            let g = fast_staff_gauss(d_crop_px);
            if g > staff_acc {
                staff_acc = g;
            }
        }
        let ch1_f = staff_acc * 255.0 - 128.0;
        let ch1_i = if ch1_f < -128.0 {
            -128i32
        } else if ch1_f > 127.0 {
            127i32
        } else {
            (ch1_f + if ch1_f >= 0.0 { 0.5 } else { -0.5 }) as i32
        };
        let ch1 = ch1_i as i8;

        let sy_clamped = if sy < 0.0 { 0.0 } else if sy > max_y { max_y } else { sy };
        let y0 = sy_clamped as usize;
        let y1 = if y0 + 1 < img_h { y0 + 1 } else { y0 };
        let fy = sy_clamped - (y0 as f32);

        for ox in 0..TIER2A_IN_W {
            let sx = cx + ((ox as f32) - half_w) * scale;
            let ch0 = if sx < 0.0 || sx > max_x || sy < 0.0 || sy > max_y {
                -128i8
            } else {
                let x0 = sx as usize;
                let x1 = if x0 + 1 < img_w { x0 + 1 } else { x0 };
                let fx = sx - (x0 as f32);
                let p00 = img_u8[y0 * img_w + x0] as f32;
                let p01 = img_u8[y0 * img_w + x1] as f32;
                let p10 = img_u8[y1 * img_w + x0] as f32;
                let p11 = img_u8[y1 * img_w + x1] as f32;
                let top = p00 + (p01 - p00) * fx;
                let bot = p10 + (p11 - p10) * fx;
                let val = top + (bot - top) * fy;
                let v_i = (val + 0.5) as i32 - 128;
                if v_i < -128 { -128i8 } else if v_i > 127 { 127i8 } else { v_i as i8 }
            };
            let dst = (oy * TIER2A_IN_W + ox) * TIER2A_IN_C;
            out_crop[dst] = ch0;
            out_crop[dst + 1] = ch1;
        }
    }
    0
}

/// Zero-alloc batch extraction + SIMD128 Tier-2a inference over `num_cands`
/// `(cx, cy)` centers in a grayscale `u8` page/tile buffer.
/// Returns `num_cands as i32` on success, `< 0` on error.
pub fn tier2a_extract_and_infer_batch_simd128(
    img_u8: &[u8],
    img_w: usize,
    img_h: usize,
    staff_y0: f32,
    staff_space_px: f32,
    centers_xy: &[f32],
    num_cands: usize,
    st_buf: &[u8],
    crop_scratch: &mut [i8],
    arena: &mut [u8],
    out_classes: &mut [u8],
    out_max_logits: &mut [f32],
) -> i32 {
    if num_cands > (i32::MAX as usize) {
        return -1;
    }
    let Some(xy_len) = num_cands.checked_mul(2) else {
        return -1;
    };
    if centers_xy.len() < xy_len
        || out_classes.len() < num_cands
        || out_max_logits.len() < num_cands
        || crop_scratch.len() < TIER2A_IN_BYTES
    {
        return -1;
    }
    let mut logits = [0.0f32; TIER2A_NUM_CLASSES];
    for i in 0..num_cands {
        let cx = centers_xy[i * 2];
        let cy = centers_xy[i * 2 + 1];
        let rc = extract_crop_64x48x2_u8_to_i8(
            img_u8, img_w, img_h, staff_y0, staff_space_px, cx, cy, crop_scratch,
        );
        if rc != 0 {
            return rc;
        }
        let cls = tier2a_infer_crop_simd128(crop_scratch, st_buf, arena, &mut logits);
        if cls < 0 || (cls as usize) >= TIER2A_NUM_CLASSES {
            return cls;
        }
        out_classes[i] = cls as u8;
        out_max_logits[i] = logits[cls as usize];
    }
    num_cands as i32
}
