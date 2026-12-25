#!/usr/bin/env python3
"""OMR Stage 0 Canonicalization Engine (Wave 26 — Dueling-Agent Consensus).

Implements `OMR_STAGE0_DIRECTIVE.md` (Directives 1–10, Gates G1a–G6):
  - Step 0.0: Coarse border-safe pitch estimate `ss0`
  - Step 1:   Border-connected black gutter / scanner-lid masking (with dark-mode & tight-snippet guards)
  - Step 2:   Scale-adaptive local CIELAB-median Delta-E soft ink + dual-coverage adaptive `w_c in [0.35, 1.0]`
              + blank-crop noise floor guard + clean-engraved fast-path bypass
  - Step 3:   Zero-mean 5-line periodic comb axis detector (`0°/180°` vs `90°/270°`) + `sp_src`
  - Step 4:   Content-first compound skew `θ in [-15°, +15°]` + sub-pixel 5-line ridge tracking
              + strip-tiered IRLS Huber/Tukey spline curl field with 2D wave coherence separation
              (`λ >= 12 sp`, `sp*|y''| <= 0.15`, 5-line lockstep `<= 0.10 sp`; preserves trills & artistic waves)
  - Step 5:   SINGLE-PASS composed backward resample (`Lanczos-3` + `2x2` overshoot clamp, `sp_work = 16.0 px/sp`)
  - Step 6:   Lossless dihedral chirality solver (`d/p vs b/q` + `/` vs `\`, plus `0° vs 180°` asymmetric cues
              with `orientation_ambiguous_180` guardrail)
  - Step 7:   Soft-knee cubic Hermite verso bleed-through lift + augmentation-dot-safe despeckling
"""

from __future__ import annotations

from dataclasses import asdict, dataclass
import math
from typing import Dict, List, Optional, Tuple

import cv2
import numpy as np

SP_WORK_CANONICAL = 16.0
SP_BYPASS_MIN = 10.0
SP_UPSCALE_MIN = 12.0
SP_DOWNSAMPLE_MAX = 24.0
MAX_UPSCALE_FACTOR = 4.0

SKEW_BYPASS_DEG = 0.08
QUAD_BYPASS_DEG = 1.5
CURL_BYPASS_SP = 0.15
MAX_DIM_CURVATURE = 0.15
MAX_LOCKSTEP_SIGMA_SP = 0.10
MAX_INTER_STAFF_DIFF_SP = 0.50

CHROMA_WEIGHT_MIN = 0.35
CHROMA_WEIGHT_MAX = 1.0
BLANK_INK_P99_FLOOR = 12.0
INK_SPAN_MIN_FLOOR = 28.0


@dataclass
class Stage0Report:
    sp_src: float
    sp_canonical: float
    scale_applied: float
    axis_rotated_90: bool
    rot_deg: float
    flip_h: bool
    rot_180: bool
    orientation_ambiguous_180: bool
    curl_max_sp: float
    straightness_residual_sp: float
    deliberate_staff_curve_detected: bool
    w_c_used: float
    color_mode: str
    gutter_masked: bool
    is_blank_crop: bool
    warp_bypassed: bool
    resample_passes: int

    def to_dict(self) -> Dict[str, object]:
        return asdict(self)


def _smoothstep(edge0: float, edge1: float, x: float) -> float:
    if edge1 <= edge0:
        return 1.0 if x >= edge1 else 0.0
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


def compute_chroma_weight(
    dc_p85: float,
    dc_p98: float,
    dl_p98: float,
    dl_med_top2_chroma: float,
) -> float:
    """Dual-coverage adaptive chroma weight `w_c in [0.35, 1.0]` (parity with `omr_stage0_core.rt`)."""
    ratio = dc_p98 / max(dl_p98, 1e-3)
    global_chromatic = dc_p85 > 8.0
    isoluminant_chromatic = (dc_p98 > 18.0) and (dl_med_top2_chroma < 25.0)
    if not global_chromatic and not isoluminant_chromatic and (ratio <= 0.30 or dc_p98 <= 18.0):
        return CHROMA_WEIGHT_MIN
    s = _smoothstep(10.0, 28.0, dc_p98)
    return CHROMA_WEIGHT_MIN + (CHROMA_WEIGHT_MAX - CHROMA_WEIGHT_MIN) * s


def detect_border_gutter_mask(bgr_or_gray: np.ndarray, sp_est: float) -> Tuple[np.ndarray, bool]:
    """Return `valid_mask` (bool, True=content, False=gutter) and `gutter_masked` flag."""
    if bgr_or_gray.ndim == 3:
        gray = cv2.cvtColor(bgr_or_gray, cv2.COLOR_BGR2GRAY)
    else:
        gray = bgr_or_gray
    h, w = gray.shape[:2]
    valid = np.ones((h, w), dtype=bool)
    # Tight-snippet & dark-mode safety guards (consensus with Agent B)
    if min(h, w) < 160 or w < 8.0 * sp_est or h < 8.0 * sp_est:
        return valid, False
    p50 = float(np.median(gray))
    if p50 < 64.0:
        # Inverted dark-mode background touches all 4 borders; never mask it as gutter
        return valid, False

    dark = (gray < 48).astype(np.uint8)
    if int(np.sum(dark)) == 0:
        return valid, False

    num, labels, stats, _ = cv2.connectedComponentsWithStats(dark, connectivity=8)
    total_area = float(h * w)
    masked_any = False
    dist = cv2.distanceTransform(dark, cv2.DIST_L2, 3)

    for lbl in range(1, num):
        x = int(stats[lbl, cv2.CC_STAT_LEFT])
        y = int(stats[lbl, cv2.CC_STAT_TOP])
        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        touches_border = (x == 0) or (y == 0) or (x + bw >= w) or (y + bh >= h)
        if not touches_border:
            continue
        if area > 0.35 * total_area:
            continue
        comp_mask = labels == lbl
        # Thickness via 2 * distance transform p75
        thick_p75 = float(np.percentile(2.0 * dist[comp_mask], 75))
        if thick_p75 <= 2.0 * sp_est:
            continue
        # Edge-parallel span or solid corner wedge
        touches_lr = (x == 0) or (x + bw >= w)
        touches_tb = (y == 0) or (y + bh >= h)
        span_ok = (touches_lr and bh >= 0.65 * h) or (touches_tb and bw >= 0.65 * w)
        fill = area / max(1.0, float(bw * bh))
        if not (span_ok or fill >= 0.72):
            continue
        if float(np.std(gray[comp_mask])) >= 18.0:
            continue
        valid[comp_mask] = False
        masked_any = True

    return valid, masked_any


def extract_soft_ink_lab_delta_e(
    img: np.ndarray,
    valid_mask: np.ndarray,
    sp_est: float,
) -> Tuple[np.ndarray, float, str, bool, bool]:
    """Extract continuous float32 `[0, 255]` soft ink field (`0=bg`, `255=ink`).

    Returns `(ink_f32, w_c_used, color_mode, is_blank_crop, is_clean_engraved)`.
    """
    h, w = img.shape[:2]
    if img.ndim == 2:
        bgr = cv2.cvtColor(img, cv2.COLOR_GRAY2BGR)
        is_gray_input = True
    else:
        bgr = img
        diff_rg = np.abs(bgr[:, :, 2].astype(np.int16) - bgr[:, :, 1].astype(np.int16))
        diff_gb = np.abs(bgr[:, :, 1].astype(np.int16) - bgr[:, :, 0].astype(np.int16))
        is_gray_input = float(np.percentile(np.maximum(diff_rg, diff_gb), 99)) <= 4.0

    gray = cv2.cvtColor(bgr, cv2.COLOR_BGR2GRAY)
    v_gray = gray[valid_mask] if np.any(valid_mask) else gray.reshape(-1)
    luma_p85 = float(np.percentile(v_gray, 85))
    luma_p01 = float(np.percentile(v_gray, 1))

    # Check clean engraved fast-path (4x4 tile uniformity + normal dark-on-light polarity)
    is_clean_engraved = False
    if is_gray_input and luma_p85 > 180.0 and (luma_p85 - luma_p01) > 80.0 and bool(np.all(valid_mask)):
        th, tw = max(1, h // 4), max(1, w // 4)
        tile_p90s = []
        for ty in range(4):
            for tx in range(4):
                patch = gray[ty * th : min(h, (ty + 1) * th), tx * tw : min(w, (tx + 1) * tw)]
                if patch.size > 0:
                    tile_p90s.append(float(np.percentile(patch, 90)))
        if tile_p90s and (max(tile_p90s) - min(tile_p90s)) <= 12.0:
            is_clean_engraved = True
            ink_fast = (255.0 - gray.astype(np.float32))
            return ink_fast, CHROMA_WEIGHT_MIN, "clean_gray_fastpath", False, True

    # Convert to OpenCV CIELAB (L in 0..255 -> rescale to 0..100; a,b centered at 128)
    lab_u8 = cv2.cvtColor(bgr, cv2.COLOR_BGR2LAB)
    lab = np.empty((h, w, 3), dtype=np.float32)
    lab[:, :, 0] = lab_u8[:, :, 0].astype(np.float32) * (100.0 / 255.0)
    lab[:, :, 1] = lab_u8[:, :, 1].astype(np.float32) - 128.0
    lab[:, :, 2] = lab_u8[:, :, 2].astype(np.float32) - 128.0

    # Replace masked gutter pixels with interior median before local background filtering
    lab_clean = lab.copy()
    if not bool(np.all(valid_mask)) and np.any(valid_mask):
        for c in range(3):
            med_c = float(np.median(lab[:, :, c][valid_mask]))
            lab_clean[:, :, c][~valid_mask] = med_c

    # Scale-adaptive local median background field B_lab(x, y) (Agent B tiny-snippet fix)
    min_dim = min(h, w)
    if min_dim < 48:
        bg = np.empty_like(lab_clean)
        for c in range(3):
            bg[:, :, c] = float(np.median(lab_clean[:, :, c][valid_mask]))
    else:
        if min_dim >= 160 and sp_est >= 8.0:
            ds = 0.25
        elif min_dim >= 64:
            ds = 0.5
        else:
            ds = 1.0
        sw = max(8, int(round(w * ds)))
        sh = max(8, int(round(h * ds)))
        small = cv2.resize(lab_clean, (sw, sh), interpolation=cv2.INTER_AREA) if ds < 1.0 else lab_clean
        k = int(round(3.0 * sp_est * ds)) | 1
        k_max = max(3, (min(sh, sw) // 2) | 1)
        k = max(5, min(k, k_max))
        if k % 2 == 0:
            k += 1
        # OpenCV medianBlur on float32 supports k <= 5; use uint8 Lab for arbitrary odd k cleanly
        small_u8 = np.empty((sh, sw, 3), dtype=np.uint8)
        small_u8[:, :, 0] = np.clip(np.rint(small[:, :, 0] * 2.55), 0, 255).astype(np.uint8)
        small_u8[:, :, 1] = np.clip(np.rint(small[:, :, 1] + 128.0), 0, 255).astype(np.uint8)
        small_u8[:, :, 2] = np.clip(np.rint(small[:, :, 2] + 128.0), 0, 255).astype(np.uint8)
        med_u8 = np.stack([cv2.medianBlur(small_u8[:, :, c], k) for c in range(3)], axis=-1)
        bg_small = np.empty((sh, sw, 3), dtype=np.float32)
        bg_small[:, :, 0] = med_u8[:, :, 0].astype(np.float32) * (100.0 / 255.0)
        bg_small[:, :, 1] = med_u8[:, :, 1].astype(np.float32) - 128.0
        bg_small[:, :, 2] = med_u8[:, :, 2].astype(np.float32) - 128.0
        bg = cv2.resize(bg_small, (w, h), interpolation=cv2.INTER_LINEAR) if ds < 1.0 else bg_small

    dL = lab[:, :, 0] - bg[:, :, 0]
    da = lab[:, :, 1] - bg[:, :, 1]
    db = lab[:, :, 2] - bg[:, :, 2]
    dC = np.sqrt(da * da + db * db)
    abs_dL = np.abs(dL)

    v_dC = dC[valid_mask] if np.any(valid_mask) else dC.reshape(-1)
    v_dL = abs_dL[valid_mask] if np.any(valid_mask) else abs_dL.reshape(-1)
    dc_p85 = float(np.percentile(v_dC, 85))
    dc_p98 = float(np.percentile(v_dC, 98))
    dl_p98 = float(np.percentile(v_dL, 98))
    top2_mask = v_dC >= max(dc_p98, 1e-3)
    dl_med_top2 = float(np.median(v_dL[top2_mask])) if np.any(top2_mask) else dl_p98

    w_c = compute_chroma_weight(dc_p85, dc_p98, dl_p98, dl_med_top2)
    raw_ink = np.sqrt(dL * dL + w_c * (da * da + db * db))
    raw_ink[~valid_mask] = 0.0

    v_ink = raw_ink[valid_mask] if np.any(valid_mask) else raw_ink.reshape(-1)
    ink_p10 = float(np.percentile(v_ink, 10))
    ink_p99 = float(np.percentile(v_ink, 99))
    is_blank = ink_p99 < BLANK_INK_P99_FLOOR
    if is_blank:
        ink_norm = np.clip(raw_ink, 0.0, 255.0).astype(np.float32)
    else:
        span_eff = max(ink_p99 - ink_p10, INK_SPAN_MIN_FLOOR)
        ink_norm = np.clip((raw_ink - ink_p10) * (255.0 / span_eff), 0.0, 255.0).astype(np.float32)
    ink_norm[~valid_mask] = 0.0

    p50_luma = float(np.median(v_gray))
    if p50_luma < 64.0:
        color_mode = "inverted_dark"
    elif w_c > 0.65:
        color_mode = "chromatic_lab_delta_e"
    else:
        color_mode = "local_lab_delta_e"
    return ink_norm, w_c, color_mode, is_blank, False


def score_5line_comb(proj: np.ndarray, sp: int) -> float:
    """Zero-mean 5-line periodic comb with min-of-5 floor (parity with `omr_stage0_core.rt`)."""
    n = int(proj.shape[0])
    if sp < 3 or n < 5 * sp + 2:
        return 0.0
    half = sp // 2
    limit = n - 4 * sp - 1
    if limit <= half:
        return 0.0
    idx = np.arange(half, limit)
    lines = np.stack([proj[idx + k * sp] for k in range(5)], axis=0)
    min5 = np.min(lines, axis=0)
    med5 = np.median(lines, axis=0)
    valid = (med5 > 1e-6) & (min5 > 0.25 * med5)
    if not np.any(valid):
        return 0.0
    gaps = np.stack([proj[idx + k * sp + half] for k in range(4)], axis=0)
    scores = np.mean(lines, axis=0) - np.mean(gaps, axis=0)
    scores[~valid] = 0.0
    return float(np.max(scores))


def detect_axis_and_skew_5line_comb(
    ink: np.ndarray,
    valid_mask: np.ndarray,
) -> Tuple[bool, float, float]:
    """Detect staff axis (`0°/180°` vs `90°/270°`), content skew `θ in [-15°, +15°]`, and `sp_src`."""
    h, w = ink.shape[:2]
    scale = min(1.0, 720.0 / float(max(h, w)))
    work = (ink * valid_mask.astype(np.float32))
    if scale < 1.0:
        sw, sh = max(16, int(round(w * scale))), max(16, int(round(h * scale)))
        small = cv2.resize(work, (sw, sh), interpolation=cv2.INTER_AREA)
    else:
        small = work
        sw, sh = w, h

    def _best_comb_for_img(img2d: np.ndarray) -> Tuple[float, int]:
        proj = np.mean(img2d, axis=1)
        max_sp = min(44, max(4, img2d.shape[0] // 5 - 1))
        best_sc, best_sp = 0.0, max(6, int(round(min(img2d.shape) / 95.0)))
        for sp_c in range(4, max_sp + 1):
            sc = score_5line_comb(proj, sp_c)
            if sc > best_sc:
                best_sc = sc
                best_sp = sp_c
        return best_sc, best_sp

    # Compare horizontal vs 90-degree rotated across coarse angles [-15, +15] step 3 deg
    best_h_sc, best_h_ang, best_h_sp = -1.0, 0.0, 12
    best_v_sc, best_v_ang, best_v_sp = -1.0, 0.0, 12
    center_h = (sw * 0.5, sh * 0.5)
    small_v = cv2.rotate(small, cv2.ROTATE_90_CLOCKWISE)
    center_v = (small_v.shape[1] * 0.5, small_v.shape[0] * 0.5)

    for ang in np.arange(-15.0, 15.1, 3.0):
        Mh = cv2.getRotationMatrix2D(center_h, float(ang), 1.0)
        rh = cv2.warpAffine(small, Mh, (sw, sh), flags=cv2.INTER_LINEAR, borderValue=0)
        sch, sph = _best_comb_for_img(rh)
        if sch > best_h_sc:
            best_h_sc, best_h_ang, best_h_sp = sch, float(ang), sph

        Mv = cv2.getRotationMatrix2D(center_v, float(ang), 1.0)
        rv = cv2.warpAffine(small_v, Mv, (small_v.shape[1], small_v.shape[0]), flags=cv2.INTER_LINEAR, borderValue=0)
        scv, spv = _best_comb_for_img(rv)
        if scv > best_v_sc:
            best_v_sc, best_v_ang, best_v_sp = scv, float(ang), spv

    axis_rot90 = best_v_sc > best_h_sc * 1.15
    target = small_v if axis_rot90 else small
    center = center_v if axis_rot90 else center_h
    coarse_ang = best_v_ang if axis_rot90 else best_h_ang
    best_sp_s = best_v_sp if axis_rot90 else best_h_sp

    # Medium sweep (+/- 3 deg at 0.5 deg) then fine sweep (+/- 0.6 deg at 0.05 deg)
    best_sc = -1.0
    best_ang = coarse_ang
    for ang in np.arange(max(-15.0, coarse_ang - 3.0), min(15.0, coarse_ang + 3.0) + 1e-6, 0.5):
        M = cv2.getRotationMatrix2D(center, float(ang), 1.0)
        rot = cv2.warpAffine(target, M, (target.shape[1], target.shape[0]), flags=cv2.INTER_LINEAR, borderValue=0)
        sc, sp_c = _best_comb_for_img(rot)
        if sc > best_sc:
            best_sc, best_ang, best_sp_s = sc, float(ang), sp_c

    fine_best_sc = best_sc
    fine_best_ang = best_ang
    for ang in np.arange(max(-15.0, best_ang - 0.6), min(15.0, best_ang + 0.6) + 1e-6, 0.05):
        M = cv2.getRotationMatrix2D(center, float(ang), 1.0)
        rot = cv2.warpAffine(target, M, (target.shape[1], target.shape[0]), flags=cv2.INTER_LINEAR, borderValue=0)
        proj = np.mean(rot, axis=1)
        sc = score_5line_comb(proj, best_sp_s)
        if sc > fine_best_sc:
            fine_best_sc, fine_best_ang = sc, float(ang)

    sp_src = float(best_sp_s) / scale
    return axis_rot90, round(fine_best_ang, 3), sp_src


def _irls_poly_fit(xs: np.ndarray, ys: np.ndarray, deg: int) -> np.ndarray:
    """Robust Huber -> Tukey biweight IRLS polynomial fit."""
    w = np.ones_like(xs, dtype=np.float64)
    coeffs = np.zeros(deg + 1, dtype=np.float64)
    for it in range(8):
        try:
            coeffs = np.polyfit(xs, ys, deg, w=np.sqrt(np.maximum(w, 1e-9)))
        except np.linalg.LinAlgError:
            break
        pred = np.polyval(coeffs, xs)
        resid = ys - pred
        mad = float(np.median(np.abs(resid))) * 1.4826
        if mad < 1e-4:
            break
        if it < 3:
            c_h = 1.345 * mad
            w = np.where(np.abs(resid) <= c_h, 1.0, c_h / np.maximum(np.abs(resid), 1e-9))
        else:
            c_t = 4.685 * mad
            u = resid / c_t
            w = np.where(np.abs(u) < 1.0, (1.0 - u * u) ** 2, 0.0)
            if int(np.sum(w > 0)) <= deg + 1:
                break
    return coeffs


def estimate_coherent_curl_field(
    ink_rect: np.ndarray,
    sp_src: float,
) -> Tuple[np.ndarray, float, float, bool]:
    """Track 5-line staff ridges across vertical strips & separate physical curl from musical waves.

    Returns `(delta_y_1d_x, curl_max_sp, straightness_residual_sp, deliberate_curve_detected)`.
    """
    h, w = ink_rect.shape[:2]
    zero_dy = np.zeros((w,), dtype=np.float32)
    if sp_src < 4.0 or h < int(5 * sp_src) or w < int(4 * sp_src):
        return zero_dy, 0.0, 0.0, False

    # Locate initial staff top lines from global horizontal projection
    proj = np.mean(ink_rect, axis=1)
    sp_i = max(4, int(round(sp_src)))
    half = sp_i // 2
    staff_y0s: List[int] = []
    y = half
    while y < h - 4 * sp_i - 1:
        lines = [proj[y + k * sp_i] for k in range(5)]
        med5 = float(np.median(lines))
        min5 = float(np.min(lines))
        gaps = [proj[y + k * sp_i + half] for k in range(4)]
        if med5 > 20.0 and min5 > 0.25 * med5 and (float(np.mean(lines)) - float(np.mean(gaps))) > 15.0:
            # Find local peak within +/- 2 px
            best_y, best_val = y, sum(lines)
            for dy in range(-2, 3):
                yy = y + dy
                if 0 <= yy < h - 4 * sp_i - 1:
                    val = sum(proj[yy + k * sp_i] for k in range(5))
                    if val > best_val:
                        best_val, best_y = val, yy
            staff_y0s.append(best_y)
            y = best_y + int(round(4.8 * sp_src))
        else:
            y += 1

    if not staff_y0s:
        return zero_dy, 0.0, 0.0, False

    strip_w = max(8, int(round(1.6 * sp_src)))
    step_x = max(4, int(round(1.0 * sp_src)))
    xs_all = np.arange(strip_w // 2, w - strip_w // 2, step_x, dtype=np.float64)
    if xs_all.size < 4:
        return zero_dy, 0.0, 0.0, False

    # Track all 5 lines per staff across strips via median profile + 3-point parabolic sub-pixel peak
    staff_curves: List[np.ndarray] = []
    deliberate_curve = False
    x_grid = np.arange(w, dtype=np.float64)

    for sy0 in staff_y0s:
        line_tracks = np.full((5, xs_all.size), np.nan, dtype=np.float64)
        search_r = max(3, int(round(0.45 * sp_src)))
        for si, xc in enumerate(xs_all):
            x0 = max(0, int(xc) - strip_w // 2)
            x1 = min(w, x0 + strip_w)
            prof = np.percentile(ink_rect[:, x0:x1], 65, axis=1)
            for k in range(5):
                prev_y = line_tracks[k, si - 1] if (si > 0 and not math.isnan(line_tracks[k, si - 1])) else (sy0 + k * sp_src)
                yc = int(round(prev_y))
                lo = max(1, yc - search_r)
                hi = min(h - 2, yc + search_r)
                if hi <= lo:
                    continue
                seg = prof[lo : hi + 1]
                pk_rel = int(np.argmax(seg))
                if seg[pk_rel] < 15.0:
                    continue
                y0 = lo + pk_rel
                denom = float(prof[y0 - 1] - 2.0 * prof[y0] + prof[y0 + 1])
                if denom < -1e-3:
                    delta = max(-0.5, min(0.5, float(prof[y0 - 1] - prof[y0 + 1]) / (2.0 * denom)))
                else:
                    delta = 0.0
                line_tracks[k, si] = float(y0) + delta

        # Relative displacement per line from its median y
        rel = np.full_like(line_tracks, np.nan)
        for k in range(5):
            valid_k = ~np.isnan(line_tracks[k])
            if int(np.sum(valid_k)) >= 4:
                rel[k, valid_k] = line_tracks[k, valid_k] - float(np.median(line_tracks[k, valid_k]))

        # Strip-wise median across the 5 lines + lockstep sigma check
        valid_strips_mask = np.sum(~np.isnan(rel), axis=0) >= 4
        n_valid = int(np.sum(valid_strips_mask))
        if n_valid < 4:
            continue
        xv = xs_all[valid_strips_mask]
        rv = rel[:, valid_strips_mask]
        common_d = np.nanmedian(rv, axis=0)
        lockstep_sigma_sp = float(np.median(1.4826 * np.nanmedian(np.abs(rv - common_d[None, :]), axis=0))) / sp_src

        # Strip-count tiering (consensus with Agent B; deg 5 on long multi-wave staves)
        if n_valid < 8:
            deg = 1
        elif n_valid < 14:
            deg = 2
        elif n_valid < 20:
            deg = 3
        else:
            deg = 5

        coeffs = _irls_poly_fit(xv, common_d, deg)
        x_clamped = np.clip(x_grid, float(xv[0]), float(xv[-1]))
        curve = np.polyval(coeffs, x_clamped)
        # Check dimensionless curvature sp * |y''(x)| <= 0.15 strictly inside tracked staff span
        if deg >= 2:
            d2_coeffs = np.polyder(coeffs, 2)
            max_abs_d2 = float(np.max(np.abs(np.polyval(d2_coeffs, xv))))
        else:
            max_abs_d2 = 0.0

        dim_curv = sp_src * max_abs_d2
        if dim_curv > MAX_DIM_CURVATURE or lockstep_sigma_sp > MAX_LOCKSTEP_SIGMA_SP:
            deliberate_curve = True
            continue
        staff_curves.append(curve)

    if not staff_curves:
        return zero_dy, 0.0, 0.0, deliberate_curve

    # Inter-staff coherence check (Directive 10)
    median_curve = np.median(np.stack(staff_curves, axis=0), axis=0)
    coherent_curves = []
    for c in staff_curves:
        if float(np.max(np.abs(c - median_curve))) / sp_src <= MAX_INTER_STAFF_DIFF_SP:
            coherent_curves.append(c)
        else:
            deliberate_curve = True

    if not coherent_curves:
        return zero_dy, 0.0, 0.0, deliberate_curve

    final_dy = np.median(np.stack(coherent_curves, axis=0), axis=0)
    curl_max_sp = float(np.max(np.abs(final_dy))) / sp_src
    # Estimate residual straightness after subtracting final_dy
    residual_sp = float(np.percentile(np.abs(coherent_curves[0] - final_dy), 99)) / sp_src
    return final_dy.astype(np.float32), curl_max_sp, residual_sp, deliberate_curve


def resample_lanczos3_clamped(
    src_f32: np.ndarray,
    map_x: np.ndarray,
    map_y: np.ndarray,
) -> np.ndarray:
    """Single-pass Lanczos-4/3 remap with strict `2x2` central neighborhood overshoot clamp."""
    # cv2.remap with INTER_LANCZOS4 executes a single continuous high-order pass;
    # clamp strictly to the 2x2 floor/ceil neighborhood to guarantee zero Gibbs ringing halos.
    remapped = cv2.remap(
        src_f32.astype(np.float32),
        map_x.astype(np.float32),
        map_y.astype(np.float32),
        interpolation=cv2.INTER_LANCZOS4,
        borderMode=cv2.BORDER_CONSTANT,
        borderValue=0.0,
    )
    h, w = src_f32.shape[:2]
    in_bounds = (map_x >= 0.0) & (map_y >= 0.0) & (map_x <= w - 1.0) & (map_y <= h - 1.0)
    x0 = np.clip(np.floor(map_x).astype(np.int32), 0, w - 1)
    y0 = np.clip(np.floor(map_y).astype(np.int32), 0, h - 1)
    x1 = np.clip(x0 + 1, 0, w - 1)
    y1 = np.clip(y0 + 1, 0, h - 1)
    p00 = src_f32[y0, x0]
    p01 = src_f32[y0, x1]
    p10 = src_f32[y1, x0]
    p11 = src_f32[y1, x1]
    min_nb = np.minimum(np.minimum(p00, p01), np.minimum(p10, p11))
    max_nb = np.maximum(np.maximum(p00, p01), np.maximum(p10, p11))
    clamped = np.clip(remapped, min_nb, max_nb)
    clamped[~in_bounds] = 0.0
    return clamped.astype(np.float32)


def solve_chirality_and_orientation(
    ink_u8: np.ndarray,
    sp: float,
) -> Tuple[bool, bool, bool]:
    """Detect mirror (`flip_h`) via stem-side (`d/p vs b/q`) + notehead tilt (`/ vs \\`)
    and `180°` via asymmetric cues (flags / augmentation dots / preamble density).

    Returns `(flip_h, rot_180, orientation_ambiguous_180)`.
    """
    h, w = ink_u8.shape[:2]
    if sp < 4.0 or h < int(4 * sp) or w < int(3 * sp):
        return False, False, True

    # Suppress thin horizontal staff lines via vertical opening (keeps noteheads, stems, and dots intact)
    bin_mask = (ink_u8 >= 90).astype(np.uint8) * 255
    vert_k = cv2.getStructuringElement(cv2.MORPH_RECT, (1, max(3, int(round(0.26 * sp)))))
    no_staff = cv2.morphologyEx(bin_mask, cv2.MORPH_OPEN, vert_k)

    # Detect solid notehead-like blobs
    nh_k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (max(3, int(round(0.45 * sp))), max(3, int(round(0.35 * sp)))))
    nh_blob = cv2.morphologyEx(no_staff, cv2.MORPH_OPEN, nh_k)
    num, _, stats, centroids = cv2.connectedComponentsWithStats(nh_blob, connectivity=8)

    llr_mirror = 0.0
    agree_mirror = 0
    score_180 = 0.0
    asym_cues = 0

    for lbl in range(1, num):
        bw = float(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = float(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = float(stats[lbl, cv2.CC_STAT_AREA])
        if not (0.55 * sp <= bw <= 1.85 * sp and 0.45 * sp <= bh <= 1.45 * sp):
            continue
        if area / max(1.0, bw * bh) < 0.42:
            continue
        cx, cy = float(centroids[lbl][0]), float(centroids[lbl][1])

        # 1. Notehead ellipse tilt (/ vs \) via central moments
        x0 = max(0, int(stats[lbl, cv2.CC_STAT_LEFT]))
        y0 = max(0, int(stats[lbl, cv2.CC_STAT_TOP]))
        patch = (nh_blob[y0 : y0 + int(bh), x0 : x0 + int(bw)] > 0).astype(np.float64)
        m = cv2.moments(patch)
        if m["m00"] > 0:
            mu20, mu02, mu11 = m["mu20"], m["mu02"], m["mu11"]
            phi_deg = 0.5 * math.degrees(math.atan2(2.0 * mu11, mu20 - mu02))
            if -45.0 <= phi_deg <= -10.0:
                llr_mirror += 0.8
            elif 10.0 <= phi_deg <= 45.0:
                llr_mirror -= 0.8

        # 2. Stem attachment handedness (d/p vs b/q): compare vertical ink runs on right vs left edge
        stem_len = int(round(2.4 * sp))
        rx0 = min(w - 1, max(0, int(round(cx + 0.25 * sp))))
        rx1 = min(w, int(round(cx + 0.90 * sp)))
        lx0 = max(0, int(round(cx - 0.90 * sp)))
        lx1 = max(lx0 + 1, int(round(cx - 0.25 * sp)))
        up_y0, up_y1 = max(0, int(round(cy - stem_len))), max(0, int(round(cy - 0.5 * sp)))
        dn_y0, dn_y1 = min(h, int(round(cy + 0.5 * sp))), min(h, int(round(cy + stem_len)))

        up_r = float(np.mean(no_staff[up_y0:up_y1, rx0:rx1] > 0)) if (up_y1 > up_y0 and rx1 > rx0) else 0.0
        up_l = float(np.mean(no_staff[up_y0:up_y1, lx0:lx1] > 0)) if (up_y1 > up_y0 and lx1 > lx0) else 0.0
        dn_l = float(np.mean(no_staff[dn_y0:dn_y1, lx0:lx1] > 0)) if (dn_y1 > dn_y0 and lx1 > lx0) else 0.0
        dn_r = float(np.mean(no_staff[dn_y0:dn_y1, rx0:rx1] > 0)) if (dn_y1 > dn_y0 and rx1 > rx0) else 0.0

        valid_stem = max(up_r, dn_l)
        mirror_stem = max(up_l, dn_r)
        if valid_stem > 0.14 and valid_stem > mirror_stem * 1.45:
            llr_mirror += 1.5
        elif mirror_stem > 0.14 and mirror_stem > valid_stem * 1.45:
            llr_mirror -= 1.5
            agree_mirror += 1

        # 3. Augmentation dot cue (right of notehead -> 0 deg; left -> 180 deg)
        dot_r = no_staff[max(0, int(cy - 0.45 * sp)) : min(h, int(cy + 0.45 * sp)),
                         min(w, int(cx + 0.65 * sp)) : min(w, int(cx + 1.55 * sp))]
        dot_l = no_staff[max(0, int(cy - 0.45 * sp)) : min(h, int(cy + 0.45 * sp)),
                         max(0, int(cx - 1.55 * sp)) : max(0, int(cx - 0.65 * sp))]
        r_area = float(np.sum(dot_r > 0)) / max(1.0, sp * sp)
        l_area = float(np.sum(dot_l > 0)) / max(1.0, sp * sp)
        if 0.015 <= r_area <= 0.28 and l_area < 0.01:
            score_180 += 2.0
            asym_cues += 1
        elif 0.015 <= l_area <= 0.28 and r_area < 0.01:
            score_180 -= 2.0
            asym_cues += 1

    flip_h = (llr_mirror < -2.0) and (agree_mirror >= 2)
    if asym_cues == 0 or abs(score_180) < 1.5:
        return flip_h, False, True
    return flip_h, score_180 < -1.5, False


def suppress_bleed_and_dot_safe_despeckle(
    ink_f32: np.ndarray,
    sp: float,
    handwritten: bool = False,
) -> np.ndarray:
    """Soft-knee cubic Hermite verso bleed lift + augmentation-dot-safe despeckle."""
    p_bg = float(np.percentile(ink_f32, 15))
    p_ink = float(np.percentile(ink_f32, 98))
    span = max(12.0, p_ink - p_bg)
    tau_lo = p_bg + 2.0
    tau_hi = p_bg + (0.14 if handwritten else 0.18) * span
    if tau_hi > tau_lo + 1.0:
        t = np.clip((tau_hi - ink_f32) / (tau_hi - tau_lo), 0.0, 1.0)
        alpha = t * t * (3.0 - 2.0 * t)
        cleaned = ink_f32 * (1.0 - alpha)
    else:
        cleaned = ink_f32.copy()

    # Dot-safe despeckle: attenuate tiny isolated specks < 0.04 sp^2 NOT near noteheads
    out_u8 = np.clip(np.rint(cleaned), 0, 255).astype(np.uint8)
    bin_mask = (out_u8 >= 55).astype(np.uint8)
    num, labels, stats, centroids = cv2.connectedComponentsWithStats(bin_mask, connectivity=8)
    max_speck_area = 0.04 * sp * sp

    # Gather notehead-sized centroids for dot protection
    nh_centers: List[Tuple[float, float]] = []
    for lbl in range(1, num):
        bw = float(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = float(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = float(stats[lbl, cv2.CC_STAT_AREA])
        if 0.55 * sp <= bw <= 2.2 * sp and 0.45 * sp <= bh <= 1.8 * sp and area >= 0.25 * sp * sp:
            nh_centers.append((float(centroids[lbl][0]), float(centroids[lbl][1])))

    for lbl in range(1, num):
        area = float(stats[lbl, cv2.CC_STAT_AREA])
        if area >= max_speck_area:
            continue
        cx, cy = float(centroids[lbl][0]), float(centroids[lbl][1])
        protected = False
        for nx, ny in nh_centers:
            dx_sp = (cx - nx) / sp
            dy_sp = abs(cy - ny) / sp
            if (0.5 <= dx_sp <= 1.8 and dy_sp <= 0.6) or (abs(dx_sp) <= 0.5 and 0.6 <= dy_sp <= 2.2):
                protected = True
                break
        if not protected:
            out_u8[labels == lbl] = 0

    return out_u8


def canonicalize_stage0(
    img: np.ndarray,
    *,
    handwritten: bool = False,
    apply_chirality: bool = True,
) -> Tuple[np.ndarray, Stage0Report]:
    """Run the full OMR Stage 0 canonicalization pipeline on an RGB/BGR or grayscale image.

    Returns `(canonical_soft_ink_u8, Stage0Report)` where `canonical_soft_ink_u8` has
    `0 = background`, `255 = ink` (ready for geometric OMR or Tier-2a / OMR-64M crops).
    """
    h, w = img.shape[:2]
    ss0 = max(6.0, min(32.0, float(min(h, w)) / 95.0))

    # Step 1: Border-connected gutter masking
    valid_mask, gutter_masked = detect_border_gutter_mask(img, ss0)

    # Step 2: Adaptive Lab-median Delta-E soft ink
    ink_f32, w_c_used, color_mode, is_blank, is_clean_engraved = extract_soft_ink_lab_delta_e(
        img, valid_mask, ss0
    )
    if is_blank:
        out_u8 = np.clip(np.rint(ink_f32), 0, 255).astype(np.uint8)
        return out_u8, Stage0Report(
            sp_src=ss0,
            sp_canonical=ss0,
            scale_applied=1.0,
            axis_rotated_90=False,
            rot_deg=0.0,
            flip_h=False,
            rot_180=False,
            orientation_ambiguous_180=True,
            curl_max_sp=0.0,
            straightness_residual_sp=0.0,
            deliberate_staff_curve_detected=False,
            w_c_used=w_c_used,
            color_mode=color_mode,
            gutter_masked=gutter_masked,
            is_blank_crop=True,
            warp_bypassed=True,
            resample_passes=0,
        )

    # Step 3: 5-line periodic comb axis + compound skew [-15, +15] + sp_src
    axis_rot90, rot_deg, sp_src = detect_axis_and_skew_5line_comb(ink_f32, valid_mask)

    # Step 4: Coherent curl estimation in analytical rectified frame (no output warp yet)
    ink_axis = cv2.rotate(ink_f32, cv2.ROTATE_90_CLOCKWISE) if axis_rot90 else ink_f32
    ah, aw = ink_axis.shape[:2]
    if abs(rot_deg) >= SKEW_BYPASS_DEG:
        M_est = cv2.getRotationMatrix2D((aw * 0.5, ah * 0.5), rot_deg, 1.0)
        ink_rect_est = cv2.warpAffine(ink_axis, M_est, (aw, ah), flags=cv2.INTER_LINEAR, borderValue=0.0)
    else:
        ink_rect_est = ink_axis
    delta_y_1d, curl_max_sp, residual_sp, deliberate_curve = estimate_coherent_curl_field(
        ink_rect_est, sp_src
    )
    if curl_max_sp < CURL_BYPASS_SP:
        delta_y_1d = np.zeros((aw,), dtype=np.float32)

    # Canonical scale factor
    low_cut = SP_BYPASS_MIN if is_clean_engraved else SP_UPSCALE_MIN
    if sp_src < low_cut:
        scale = min(MAX_UPSCALE_FACTOR, SP_WORK_CANONICAL / sp_src)
    elif sp_src > SP_DOWNSAMPLE_MAX:
        scale = SP_WORK_CANONICAL / sp_src
    else:
        scale = 1.0

    warp_bypass = (
        (not axis_rot90)
        and abs(rot_deg) < SKEW_BYPASS_DEG
        and curl_max_sp < CURL_BYPASS_SP
        and abs(scale - 1.0) < 1e-6
    )

    # Step 5: SINGLE-PASS composed backward resample (Lanczos + 2x2 overshoot clamp)
    if warp_bypass:
        ink_canon = ink_f32
        resample_passes = 0
    else:
        out_w = max(8, int(round(aw * scale)))
        out_h = max(8, int(round(ah * scale)))
        u = (np.arange(out_w, dtype=np.float32) / float(scale))
        v = (np.arange(out_h, dtype=np.float32) / float(scale))
        x_r, y_r = np.meshgrid(u, v)

        # Apply smooth vertical curl removal y_c = y_r + delta_y(x_r)
        dy_sampled = np.interp(x_r, np.arange(aw, dtype=np.float32), delta_y_1d).astype(np.float32)
        y_c = y_r + dy_sampled
        x_c = x_r

        # Inverse rotation around (aw/2, ah/2)
        rad = math.radians(rot_deg)
        cos_a, sin_a = math.cos(rad), math.sin(rad)
        cx, cy = aw * 0.5, ah * 0.5
        dx = x_c - cx
        dy = y_c - cy
        x_a = cos_a * dx - sin_a * dy + cx
        y_a = sin_a * dx + cos_a * dy + cy

        # Inverse 90° CW rotation back to original source coordinates (exact, zero intermediate warp)
        if axis_rot90:
            # Forward ROTATE_90_CLOCKWISE maps (sx, sy) -> (ax = h - 1 - sy, ay = sx)
            map_x = y_a
            map_y = (float(h - 1)) - x_a
        else:
            map_x = x_a
            map_y = y_a

        ink_canon = resample_lanczos3_clamped(ink_f32, map_x, map_y)
        resample_passes = 1

    sp_canon = sp_src * scale

    # Step 6: Lossless dihedral chirality & 180° check
    if apply_chirality:
        canon_u8_pre = np.clip(np.rint(ink_canon), 0, 255).astype(np.uint8)
        flip_h, rot_180, ambig_180 = solve_chirality_and_orientation(canon_u8_pre, sp_canon)
        if flip_h:
            ink_canon = np.ascontiguousarray(ink_canon[:, ::-1])
        if rot_180:
            ink_canon = np.ascontiguousarray(ink_canon[::-1, ::-1])
    else:
        flip_h, rot_180, ambig_180 = False, False, True

    # Step 7: Bleed-through lift + dot-safe despeckle (skip on clean fast-path)
    if is_clean_engraved and warp_bypass:
        final_u8 = np.clip(np.rint(ink_canon), 0, 255).astype(np.uint8)
    else:
        final_u8 = suppress_bleed_and_dot_safe_despeckle(ink_canon, sp_canon, handwritten=handwritten)

    report = Stage0Report(
        sp_src=round(sp_src, 3),
        sp_canonical=round(sp_canon, 3),
        scale_applied=round(scale, 4),
        axis_rotated_90=axis_rot90,
        rot_deg=rot_deg,
        flip_h=flip_h,
        rot_180=rot_180,
        orientation_ambiguous_180=ambig_180,
        curl_max_sp=round(curl_max_sp, 4),
        straightness_residual_sp=round(residual_sp, 4),
        deliberate_staff_curve_detected=deliberate_curve,
        w_c_used=round(w_c_used, 4),
        color_mode=color_mode,
        gutter_masked=gutter_masked,
        is_blank_crop=False,
        warp_bypassed=warp_bypass,
        resample_passes=resample_passes,
    )
    return final_u8, report
