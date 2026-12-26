#!/usr/bin/env python3
"""Minimal geometry & staff-line preprocessing primitives for Neural OMR v2.

Extracted cleanly from the retired legacy OMR v1 pipeline so omr_v2_fullpage_runner.py
and Tier-2a tooling have zero dependency on legacy classical OMR code.
"""

from __future__ import annotations

import argparse

from concurrent.futures import ThreadPoolExecutor

import json

import math

import os

import re

import sys

from dataclasses import dataclass, asdict, field

from fractions import Fraction

from typing import List, Optional, Tuple

import cv2

import numpy as np

try:
    from tier2a_model import resolve_c_clef_line as _resolve_c_clef_line
except Exception:
    _resolve_c_clef_line = None

_STEP_NAMES = ["C", "D", "E", "F", "G", "A", "B"]

_CLEF_BOTTOM_STEP = {
    "treble": 4 * 7 + 2,     # E4
    "alto": 3 * 7 + 3,       # F3
    "tenor": 3 * 7 + 1,      # D3
    "bass": 2 * 7 + 4,       # G2
    "treble8vb": 3 * 7 + 2,  # E3
    "bass8vb": 1 * 7 + 4,    # G1
    "soprano": 4 * 7 + 0,    # C4
    "mezzo": 3 * 7 + 5,      # A3
    "baritone": 2 * 7 + 6,   # B2
}

def step_to_pitch(diatonic_step: int) -> str:
    """Convert diatonic index (C0=0) to Urtext pitch name (e.g. 'D3')."""
    octv = diatonic_step // 7
    name = _STEP_NAMES[diatonic_step % 7]
    return f"{name}{octv}"

@dataclass
class StaffInfo:
    index: int
    y_lines: List[float]   # 5 line center y positions (top to bottom)
    staff_space: float     # average spacing between adjacent lines (px)
    x_start: int
    x_end: int
    barlines_x: List[int]
    barline_types: List[str] = field(default_factory=list)

@dataclass
class DetectedNote:
    staff_index: int
    measure_index: int
    x: float
    y: float
    pitch: str
    duration: str          # '4', '2', '1' (v1 baseline; beams/flags in phase 2)
    filled: bool
    has_stem: bool
    confidence: float      # 0.0 .. 1.0
    diatonic_offset: int   # half-spaces above bottom staff line
    dotted: bool = False
    beamed: bool = False
    accidental: Optional[str] = None      # '#', 'b', 'n', or None
    raw_diatonic_pitch: str = ""          # pre-key/accidental pitch e.g. 'F3'
    tie_out: bool = False                 # tied to next same-pitch note (~)

def _estimate_skew_angle(binary_inv: np.ndarray, max_deg: float = 8.0, step_deg: float = 0.25) -> float:
    """Estimate skew angle (degrees) via horizontal projection variance maximization."""
    h, w = binary_inv.shape
    scale = min(1.0, 900.0 / max(h, w))
    small = cv2.resize(binary_inv, (max(1, int(w * scale)), max(1, int(h * scale))), interpolation=cv2.INTER_AREA)
    sh, sw = small.shape
    center = (sw * 0.5, sh * 0.5)

    best_angle = 0.0
    best_score = -1.0
    angles = np.arange(-max_deg, max_deg + 1e-6, step_deg)
    for ang in angles:
        M = cv2.getRotationMatrix2D(center, float(ang), 1.0)
        rot = cv2.warpAffine(small, M, (sw, sh), flags=cv2.INTER_LINEAR, borderValue=0)
        proj = np.sum(rot, axis=1, dtype=np.float64)
        score = float(np.var(proj))
        if score > best_score:
            best_score = score
            best_angle = float(ang)

    # Fine refinement around best_angle
    fine = np.arange(best_angle - step_deg, best_angle + step_deg + 1e-6, 0.05)
    for ang in fine:
        M = cv2.getRotationMatrix2D(center, float(ang), 1.0)
        rot = cv2.warpAffine(small, M, (sw, sh), flags=cv2.INTER_LINEAR, borderValue=0)
        proj = np.sum(rot, axis=1, dtype=np.float64)
        score = float(np.var(proj))
        if score > best_score:
            best_score = score
            best_angle = float(ang)
    return round(best_angle, 3)

def _rotate_image(img: np.ndarray, angle_deg: float, border_val: int) -> np.ndarray:
    if abs(angle_deg) < 0.08:
        return img
    h, w = img.shape[:2]
    M = cv2.getRotationMatrix2D((w * 0.5, h * 0.5), angle_deg, 1.0)
    return cv2.warpAffine(img, M, (w, h), flags=cv2.INTER_CUBIC, borderValue=border_val)

def _order_quad_points(pts: np.ndarray) -> np.ndarray:
    """Order 4 quad corners as (TL, TR, BR, BL)."""
    s = pts.sum(axis=1)
    diff = np.diff(pts, axis=1).reshape(-1)
    return np.array([
        pts[int(np.argmin(s))],
        pts[int(np.argmin(diff))],
        pts[int(np.argmax(s))],
        pts[int(np.argmax(diff))],
    ], dtype=np.float32)

def _maybe_dewarp_quad(gray: np.ndarray, skip_deg: float = 1.5) -> Tuple[np.ndarray, bool]:
    """Perspective quad de-warp with <= skip_deg bypass for flat/near-axis captures."""
    h, w = gray.shape[:2]
    if min(h, w) < 64:
        return gray, False
    scale = min(1.0, 900.0 / float(max(h, w)))
    small = cv2.resize(gray, (0, 0), fx=scale, fy=scale, interpolation=cv2.INTER_AREA) if scale < 1.0 else gray
    blur = cv2.GaussianBlur(small, (5, 5), 0)
    edges = cv2.Canny(blur, 50, 150)
    cnts, _ = cv2.findContours(edges, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    if not cnts:
        return gray, False
    sh, sw = small.shape[:2]
    min_area = 0.45 * float(sh * sw)
    largest = max(cnts, key=cv2.contourArea)
    if cv2.contourArea(largest) < min_area:
        return gray, False
    peri = cv2.arcLength(largest, True)
    approx = cv2.approxPolyDP(largest, 0.02 * peri, True)
    if len(approx) != 4 or not cv2.isContourConvex(approx):
        return gray, False
    quad = _order_quad_points(approx.reshape(4, 2).astype(np.float32)) / float(scale)
    # Check max edge deviation from 0 / 90 degrees
    max_err = 0.0
    for i in range(4):
        p0, p1 = quad[i], quad[(i + 1) % 4]
        ang = abs(np.degrees(np.arctan2(p1[1] - p0[1], p1[0] - p0[0])))
        err = min(ang, abs(ang - 90.0), abs(ang - 180.0))
        if err > max_err:
            max_err = err
    if max_err <= skip_deg:
        return gray, False
    w_top = float(np.linalg.norm(quad[1] - quad[0]))
    w_bot = float(np.linalg.norm(quad[2] - quad[3]))
    h_left = float(np.linalg.norm(quad[3] - quad[0]))
    h_right = float(np.linalg.norm(quad[2] - quad[1]))
    out_w = max(32, int(round(max(w_top, w_bot))))
    out_h = max(32, int(round(max(h_left, h_right))))
    dst = np.array([[0, 0], [out_w - 1, 0], [out_w - 1, out_h - 1], [0, out_h - 1]], dtype=np.float32)
    mat = cv2.getPerspectiveTransform(quad, dst)
    warped = cv2.warpPerspective(gray, mat, (out_w, out_h), flags=cv2.INTER_CUBIC, borderValue=255)
    return warped, True

def _sauvola_binarize(img: np.ndarray, win_size: int, k: float = 0.20, r_dyn: float = 128.0) -> np.ndarray:
    """Vectorized Sauvola adaptive thresholding via boxFilter (zero cv2.ximgproc dependency)."""
    w = max(15, int(win_size) | 1)
    f = img.astype(np.float32)
    mean = cv2.boxFilter(f, cv2.CV_32F, (w, w), borderType=cv2.BORDER_REFLECT_101)
    mean_sq = cv2.boxFilter(f * f, cv2.CV_32F, (w, w), borderType=cv2.BORDER_REFLECT_101)
    std = np.sqrt(np.maximum(0.0, mean_sq - mean * mean))
    thr = mean * (1.0 + k * (std / r_dyn - 1.0))
    return np.where(f < thr, 255, 0).astype(np.uint8)

def _flatten_illumination(gray: np.ndarray, ss_est: float) -> np.ndarray:
    """1/2-scale morphological closing background division (replaces slow fastNlMeansDenoising)."""
    h, w = gray.shape[:2]
    if min(h, w) < 32:
        return gray
    k = max(15, int(round(2.5 * ss_est)) | 1)
    small = cv2.resize(gray, (0, 0), fx=0.5, fy=0.5, interpolation=cv2.INTER_AREA)
    ks = max(7, (k // 2) | 1)
    se = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (ks, ks))
    bg_s = cv2.morphologyEx(small, cv2.MORPH_CLOSE, se)
    bg_s = cv2.GaussianBlur(bg_s, (0, 0), sigmaX=max(3.0, k * 0.15))
    bg = np.clip(cv2.resize(bg_s, (w, h), interpolation=cv2.INTER_LINEAR), 1, 255).astype(np.float32)
    return np.clip((gray.astype(np.float32) / bg) * 245.0, 0, 255).astype(np.uint8)

def _suppress_bleed_through(flat: np.ndarray, handwritten: bool = False) -> np.ndarray:
    """Soft-knee cubic Hermite lift for faint verso bleed-through without eroding real ink."""
    if flat.size < 64:
        return flat
    p_bg = float(np.percentile(flat, 85))
    p_ink = float(np.percentile(flat, 2))
    span = max(10.0, p_bg - p_ink)
    tau_lo = p_bg - (0.18 * span) + (18.0 if handwritten else 0.0)
    tau_hi = p_bg - 2.0
    if tau_hi <= tau_lo + 1.0:
        return flat
    f = flat.astype(np.float32)
    t = np.clip((f - tau_lo) / (tau_hi - tau_lo), 0.0, 1.0)
    alpha = t * t * (3.0 - 2.0 * t)
    if handwritten:
        alpha *= 0.65
    return np.clip(f * (1.0 - alpha) + 255.0 * alpha, 0, 255).astype(np.uint8)

def preprocess(gray: np.ndarray, mode: str) -> Tuple[np.ndarray, np.ndarray, float]:
    """
    Return (deskewed_gray, binary_inv [ink=255, bg=0], skew_angle_deg).
    """
    if mode == "camera":
        gray_dw, _ = _maybe_dewarp_quad(gray, skip_deg=1.5)
        ch, cw = gray_dw.shape[:2]
        ss0 = max(8.0, float(min(ch, cw)) / 95.0)
        flat = _flatten_illumination(gray_dw, ss0)
        clean = _suppress_bleed_through(flat, handwritten=False)
        win = max(21, int(round(3.0 * ss0)) | 1)
        bin_inv = _sauvola_binarize(clean, win, k=0.20)
        skew = _estimate_skew_angle(bin_inv, max_deg=8.0, step_deg=0.4)
        gray_rot = _rotate_image(clean, skew, 255)
        bin_inv = _sauvola_binarize(gray_rot, win, k=0.20)
        # Preserve thin 1-2px horizontal staff lines (avoid 2x2 MORPH_OPEN which erases them)
        k_close = cv2.getStructuringElement(cv2.MORPH_RECT, (3, 1))
        bin_inv = cv2.morphologyEx(bin_inv, cv2.MORPH_CLOSE, k_close)
        return gray_rot, bin_inv, skew

    if mode == "handwritten":
        gray_dw, _ = _maybe_dewarp_quad(gray, skip_deg=1.5)
        ch, cw = gray_dw.shape[:2]
        ss0 = max(8.0, float(min(ch, cw)) / 95.0)
        flat = _flatten_illumination(gray_dw, ss0)
        clean = _suppress_bleed_through(flat, handwritten=True)
        win = max(21, int(round(3.0 * ss0)) | 1)
        bin_inv = _sauvola_binarize(clean, win, k=0.14)
        skew = _estimate_skew_angle(bin_inv, max_deg=8.0, step_deg=0.3)
        gray_rot = _rotate_image(clean, skew, 255)
        bin_inv = _sauvola_binarize(gray_rot, win, k=0.14)
        k_close = cv2.getStructuringElement(cv2.MORPH_RECT, (3, 1))
        bin_inv = cv2.morphologyEx(bin_inv, cv2.MORPH_CLOSE, k_close)
        return gray_rot, bin_inv, skew

    # Default: engraved / digital scan (strict fast-path bypass — zero v17 overhead)
    _, bin_inv = cv2.threshold(gray, 0, 255, cv2.THRESH_BINARY_INV + cv2.THRESH_OTSU)
    skew = _estimate_skew_angle(bin_inv, max_deg=3.0, step_deg=0.25)
    gray_rot = _rotate_image(gray, skew, 255)
    _, bin_inv = cv2.threshold(gray_rot, 0, 255, cv2.THRESH_BINARY_INV + cv2.THRESH_OTSU)
    return gray_rot, bin_inv, skew

def estimate_staff_line_thickness(bin_inv: np.ndarray) -> int:
    """Estimate dominant vertical ink run-length corresponding to staff-line thickness."""
    h, w = bin_inv.shape
    sample_cols = np.linspace(w // 6, (5 * w) // 6, min(80, max(10, w // 12)), dtype=int)
    runs: List[int] = []
    for c in sample_cols:
        col = bin_inv[:, c] > 0
        if not np.any(col):
            continue
        padded = np.concatenate(([False], col, [False]))
        diffs = np.diff(padded.astype(np.int8))
        starts = np.where(diffs == 1)[0]
        ends = np.where(diffs == -1)[0]
        for s, e in zip(starts, ends):
            length = int(e - s)
            if 1 <= length <= 12:
                runs.append(length)
    if not runs:
        return 2
    hist = np.bincount(np.array(runs, dtype=np.int32))
    return max(1, int(np.argmax(hist[1:]) + 1))

def detect_staves(bin_inv: np.ndarray, mode: str) -> Tuple[List[StaffInfo], int]:
    """
    Detect 5-line staves using horizontal projection peaks.
    Tolerates slightly wavy baselines in handwritten mode by widening the band.
    """
    h, w = bin_inv.shape
    line_h = estimate_staff_line_thickness(bin_inv)

    # Smooth projection slightly for handwritten/wavy staves
    proj = np.sum(bin_inv > 0, axis=1, dtype=np.float32)
    if mode == "handwritten":
        proj = cv2.GaussianBlur(proj.reshape(-1, 1), (1, 3), 0.45).ravel()
    elif mode == "camera":
        proj = cv2.GaussianBlur(proj.reshape(-1, 1), (1, 3), 0.35).ravel()

    def _find_peaks(min_ratio_val: float, peak_frac: float) -> List[float]:
        thresh_val = max(float(w) * min_ratio_val, float(np.max(proj)) * peak_frac)
        if thresh_val <= 0:
            return []
        above_v = proj >= thresh_val
        padded_v = np.concatenate(([False], above_v, [False]))
        diffs_v = np.diff(padded_v.astype(np.int8))
        starts_v = np.where(diffs_v == 1)[0]
        ends_v = np.where(diffs_v == -1)[0]
        out_peaks: List[float] = []
        max_b = max(12, line_h * (6 if mode == "handwritten" else 4))
        for s, e in zip(starts_v, ends_v):
            if e - s > max_b:
                continue
            weights = proj[s:e]
            ys = np.arange(s, e, dtype=np.float32)
            out_peaks.append(float(np.sum(ys * weights) / max(1e-6, np.sum(weights))))
        return out_peaks

    min_ratio = 0.16 if mode == "handwritten" else (0.22 if mode == "camera" else 0.24)
    peak_frac = 0.24 if mode == "handwritten" else 0.30
    peaks = _find_peaks(min_ratio, peak_frac)
    if len(peaks) < 5:
        # Fallback for short/compact systems on wide landscape pages (e.g., 1-system quartet)
        peaks = _find_peaks(0.12 if mode == "handwritten" else 0.13, 0.20)
    if len(peaks) < 5:
        return [], line_h

    # Estimate staff_space from consecutive peak gaps
    gaps = [peaks[i + 1] - peaks[i] for i in range(len(peaks) - 1)]
    small_gaps = [g for g in gaps if 4.0 <= g <= h * 0.08]
    if not small_gaps:
        return [], line_h
    est_sp = float(np.median(small_gaps))

    # Group consecutive peaks into 5-line staves
    staves: List[StaffInfo] = []
    i = 0
    tol = 0.42 * est_sp if mode == "handwritten" else 0.30 * est_sp
    while i + 4 < len(peaks):
        cand = peaks[i : i + 5]
        cgaps = [cand[j + 1] - cand[j] for j in range(4)]
        if all(abs(g - est_sp) <= tol for g in cgaps):
            avg_sp = float(np.mean(cgaps))
            y0 = max(0, int(cand[0] - line_h))
            y1 = min(h, int(cand[-1] + line_h + 1))
            band = bin_inv[y0:y1, :] > 0
            col_hits = np.sum(band, axis=0)
            active_cols = np.where(col_hits >= 2)[0]
            x_start = int(active_cols[0]) if len(active_cols) else 0
            x_end = int(active_cols[-1]) if len(active_cols) else w - 1
            staves.append(
                StaffInfo(
                    index=len(staves),
                    y_lines=[round(float(y), 2) for y in cand],
                    staff_space=round(avg_sp, 2),
                    x_start=x_start,
                    x_end=x_end,
                    barlines_x=[],
                )
            )
            i += 5
        else:
            i += 1

    return staves, line_h

def remove_staves(bin_inv: np.ndarray, staves: List[StaffInfo], line_h: int, mode: str) -> np.ndarray:
    """Remove horizontal staff lines while keeping stems, noteheads, and barlines intact."""
    cleaned = bin_inv.copy()
    h, w = cleaned.shape
    max_run = max(3, line_h * (3 if mode == "handwritten" else 2) + 1)

    for st in staves:
        for yl in st.y_lines:
            yc = int(round(yl))
            y_lo = max(0, yc - max_run)
            y_hi = min(h, yc + max_run + 1)
            for x in range(st.x_start, min(w, st.x_end + 1)):
                col = cleaned[y_lo:y_hi, x] > 0
                if not np.any(col):
                    continue
                # Find run covering yc (tolerate +-1..2 px wavy drift in camera/handwritten modes)
                center_rel = yc - y_lo
                drift_tol = 2 if mode == "handwritten" else (1 if mode == "camera" else 0)
                hit_rel = -1
                if col[center_rel]:
                    hit_rel = center_rel
                elif drift_tol > 0:
                    for off in range(1, drift_tol + 1):
                        if center_rel - off >= 0 and col[center_rel - off]:
                            hit_rel = center_rel - off
                            break
                        if center_rel + off < len(col) and col[center_rel + off]:
                            hit_rel = center_rel + off
                            break
                if hit_rel < 0:
                    continue
                center_rel = hit_rel
                r0 = center_rel
                while r0 > 0 and col[r0 - 1]:
                    r0 -= 1
                r1 = center_rel
                while r1 + 1 < len(col) and col[r1 + 1]:
                    r1 += 1
                if (r1 - r0 + 1) <= max_run:
                    cleaned[y_lo + r0 : y_lo + r1 + 1, x] = 0
    return cleaned

def _has_repeat_dots(no_staff: np.ndarray, st: StaffInfo, x0: int, x1: int) -> bool:
    """Check spaces 2 and 3 inside [x0, x1] for the twin vertical dots of a repeat sign."""
    h, w = no_staff.shape
    sp = st.staff_space
    rx0, rx1 = max(0, int(x0)), min(w, int(x1))
    ry0, ry1 = max(0, int(round(st.y_lines[1] - 0.1 * sp))), min(h, int(round(st.y_lines[3] + 0.1 * sp)))
    if rx1 <= rx0 + 2 or ry1 <= ry0 + 4:
        return False
    patch = no_staff[ry0:ry1, rx0:rx1]
    num, _, stats, cents = cv2.connectedComponentsWithStats(patch, connectivity=8)
    hit_upper = False
    hit_lower = False
    mid_upper = 0.5 * (st.y_lines[1] + st.y_lines[2]) - ry0
    mid_lower = 0.5 * (st.y_lines[2] + st.y_lines[3]) - ry0
    for lbl in range(1, num):
        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        if 0.14 * sp <= bw <= 0.62 * sp and 0.14 * sp <= bh <= 0.62 * sp and area >= max(4, int(sp * sp * 0.025)):
            aspect = bw / max(1.0, float(bh))
            if 0.55 <= aspect <= 1.85:
                cy = float(cents[lbl][1])
                if abs(cy - mid_upper) <= 0.42 * sp:
                    hit_upper = True
                elif abs(cy - mid_lower) <= 0.42 * sp:
                    hit_lower = True
    return hit_upper and hit_lower

def detect_barlines(no_staff: np.ndarray, staves: List[StaffInfo]) -> None:
    """Detect vertical barlines (single, double, final, repeat_end ':|', repeat_start '|:')."""
    h, w = no_staff.shape
    for st in staves:
        sp = st.staff_space
        y_top = max(0, int(round(st.y_lines[0])))
        y_bot = min(h - 1, int(round(st.y_lines[-1])))
        staff_h = max(1, y_bot - y_top)
        strip = no_staff[y_top : y_bot + 1, st.x_start : st.x_end + 1] > 0
        col_fill = np.sum(strip, axis=0) / float(staff_h)
        top_ok = np.any(strip[: max(2, int(round(sp * 0.25))), :], axis=0)
        bot_ok = np.any(strip[-max(2, int(round(sp * 0.25))) :, :], axis=0)
        cand_x = np.where((col_fill >= 0.88) & top_ok & bot_ok)[0]
        if len(cand_x) == 0:
            st.barlines_x = []
            st.barline_types = []
            continue
        # Tight merge gap keeps thin + thick components of double/repeat bars separate
        merge_gap = max(1, int(sp * 0.18))
        groups: List[List[int]] = [[int(cand_x[0])]]
        for x in cand_x[1:]:
            if int(x) - groups[-1][-1] <= merge_gap:
                groups[-1].append(int(x))
            else:
                groups.append([int(x)])
        raw_bars: List[Tuple[int, int]] = []
        max_w = max(8, int(round(sp * 1.1)))
        for g in groups:
            if len(g) > max_w:
                continue
            bx = st.x_start + int(round(float(np.mean(g))))
            raw_bars.append((bx, len(g)))
        bars: List[int] = []
        btypes: List[str] = []
        i = 0
        while i < len(raw_bars):
            bx, bw = raw_bars[i]
            if i + 1 < len(raw_bars):
                nx, nw = raw_bars[i + 1]
                dx = nx - bx
                thick_min = max(3, int(round(sp * 0.38)))
                if 0.20 * sp <= dx <= 1.15 * sp:
                    if nw >= thick_min or nw >= bw * 1.7:
                        has_l = _has_repeat_dots(no_staff, st, bx - int(1.3 * sp), bx - int(0.12 * sp))
                        has_r = _has_repeat_dots(no_staff, st, nx + int(0.12 * sp), nx + int(1.3 * sp))
                        if has_l and has_r:
                            btypes.append("repeat_both")
                        elif has_l:
                            btypes.append("repeat_end")
                        else:
                            btypes.append("final")
                        bars.append(bx)
                        i += 2
                        continue
                    elif bw >= thick_min or bw >= nw * 1.7:
                        has_l = _has_repeat_dots(no_staff, st, bx - int(1.3 * sp), bx - int(0.12 * sp))
                        has_r = _has_repeat_dots(no_staff, st, nx + int(0.12 * sp), nx + int(1.3 * sp))
                        if has_l and has_r:
                            btypes.append("repeat_both")
                        elif has_r:
                            btypes.append("repeat_start")
                        else:
                            btypes.append("double")
                        bars.append(bx)
                        i += 2
                        continue
                    elif dx <= 0.65 * sp:
                        btypes.append("double")
                        bars.append(bx)
                        i += 2
                        continue
            # Absorb orphaned outer thick bar right after a repeat_end / repeat_both / final double bar
            if btypes and btypes[-1] in ("repeat_end", "repeat_both", "final") and (bx - bars[-1]) <= 2.2 * sp and bw >= max(3, int(round(sp * 0.38))):
                i += 1
                continue
            bars.append(bx)
            btypes.append("single")
            i += 1
        opening_x = _find_staff_opening_x(no_staff, st)
        opening_cutoff = (opening_x + max(2, int(round(sp * 0.25)))) if opening_x > st.x_start else (st.x_start + max(4, int(round(sp * 0.35))))
        if bars:
            filtered = [(bx, bt) for bx, bt in zip(bars, btypes) if bx > opening_cutoff]
            bars = [b[0] for b in filtered]
            btypes = [b[1] for b in filtered]
        st.barlines_x = bars
        st.barline_types = btypes

_KEY_SIG_ALTERATIONS = {
    "C": {}, "Am": {},
    "G": {"F": "#"}, "Em": {"F": "#"},
    "D": {"F": "#", "C": "#"}, "Bm": {"F": "#", "C": "#"},
    "A": {"F": "#", "C": "#", "G": "#"}, "F#m": {"F": "#", "C": "#", "G": "#"},
    "E": {"F": "#", "C": "#", "G": "#", "D": "#"}, "C#m": {"F": "#", "C": "#", "G": "#", "D": "#"},
    "B": {"F": "#", "C": "#", "G": "#", "D": "#", "A": "#"}, "G#m": {"F": "#", "C": "#", "G": "#", "D": "#", "A": "#"},
    "F#": {"F": "#", "C": "#", "G": "#", "D": "#", "A": "#", "E": "#"}, "D#m": {"F": "#", "C": "#", "G": "#", "D": "#", "A": "#", "E": "#"},
    "C#": {"F": "#", "C": "#", "G": "#", "D": "#", "A": "#", "E": "#", "B": "#"}, "A#m": {"F": "#", "C": "#", "G": "#", "D": "#", "A": "#", "E": "#", "B": "#"},
    "F": {"B": "b"}, "Dm": {"B": "b"},
    "Bb": {"B": "b", "E": "b"}, "Gm": {"B": "b", "E": "b"},
    "Eb": {"B": "b", "E": "b", "A": "b"}, "Cm": {"B": "b", "E": "b", "A": "b"},
    "Ab": {"B": "b", "E": "b", "A": "b", "D": "b"}, "Fm": {"B": "b", "E": "b", "A": "b", "D": "b"},
    "Db": {"B": "b", "E": "b", "A": "b", "D": "b", "G": "b"}, "Bbm": {"B": "b", "E": "b", "A": "b", "D": "b", "G": "b"},
    "Gb": {"B": "b", "E": "b", "A": "b", "D": "b", "G": "b", "C": "b"}, "Ebm": {"B": "b", "E": "b", "A": "b", "D": "b", "G": "b", "C": "b"},
    "Cb": {"B": "b", "E": "b", "A": "b", "D": "b", "G": "b", "C": "b", "F": "b"}, "Abm": {"B": "b", "E": "b", "A": "b", "D": "b", "G": "b", "C": "b", "F": "b"},
}

def apply_key_signature(pitch: str, key_sig: str) -> str:
    """Apply key-signature sharp/flat alteration to a natural diatonic pitch (e.g. 'F3' -> 'F#3')."""
    if not key_sig or key_sig not in _KEY_SIG_ALTERATIONS:
        return pitch
    if len(pitch) < 2 or pitch[1] in ("#", "b", "n", "x"):
        return pitch
    alt = _KEY_SIG_ALTERATIONS[key_sig].get(pitch[0], "")
    return f"{pitch[0]}{alt}{pitch[1:]}" if alt else pitch

def _has_augmentation_dot(no_staff: np.ndarray, cx: float, cy: float, sp: float) -> bool:
    """Detect a small circular augmentation dot immediately to the right of a notehead."""
    h, w = no_staff.shape
    x0 = max(0, int(round(cx + 0.72 * sp)))
    x1 = min(w, int(round(cx + 1.85 * sp)))
    y0 = max(0, int(round(cy - 0.72 * sp)))
    y1 = min(h, int(round(cy + 0.50 * sp)))
    if x1 <= x0 or y1 <= y0:
        return False
    patch = no_staff[y0:y1, x0:x1]
    num, _, stats, _ = cv2.connectedComponentsWithStats(patch, connectivity=8)
    for lbl in range(1, num):
        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        if bw < max(2, int(sp * 0.14)) or bw > max(5, int(sp * 0.62)):
            continue
        if bh < max(2, int(sp * 0.14)) or bh > max(5, int(sp * 0.62)):
            continue
        aspect = bw / max(1.0, float(bh))
        if aspect < 0.52 or aspect > 1.92:
            continue
        if area < max(4, int(sp * sp * 0.025)):
            continue
        fill_ratio = area / max(1.0, float(bw * bh))
        if fill_ratio < 0.55:
            continue
        return True
    return False

def _detect_beam_boxes(
    no_staff: np.ndarray,
    st: StaffInfo,
) -> Tuple[List[Tuple[int, int, int, int]], np.ndarray]:
    """Extract thick horizontal/slanted beam bar bounding boxes and a full-size beam mask."""
    h, w = no_staff.shape
    sp = st.staff_space
    full_mask = np.zeros((h, w), dtype=np.uint8)
    y_lo = max(0, int(round(st.y_lines[0] - 4.2 * sp)))
    y_hi = min(h, int(round(st.y_lines[-1] + 4.2 * sp)))
    x_lo = max(0, st.x_start)
    x_hi = min(w, st.x_end + 1)
    band = no_staff[y_lo:y_hi, x_lo:x_hi]
    if band.size == 0:
        return [], full_mask
    kw = max(5, int(round(sp * 0.85)))
    kh = max(2, int(round(sp * 0.16)))
    kernel = cv2.getStructuringElement(cv2.MORPH_RECT, (kw, kh))
    beams_mask = cv2.morphologyEx(band, cv2.MORPH_OPEN, kernel)
    # v10: slanted beam kernels so angled 8th/16th beams aren't fragmented
    kside = kw if kw % 2 == 1 else kw + 1
    kmid = kside // 2
    for ang_deg in (-18.0, -9.0, 9.0, 18.0):
        k_sl = np.zeros((kside, kside), dtype=np.uint8)
        dy_end = int(round(np.tan(np.deg2rad(ang_deg)) * kmid))
        cv2.line(k_sl, (0, max(0, min(kside - 1, kmid - dy_end))), (kside - 1, max(0, min(kside - 1, kmid + dy_end))), 1, thickness=kh)
        if np.any(k_sl):
            beams_mask = cv2.bitwise_or(beams_mask, cv2.morphologyEx(band, cv2.MORPH_OPEN, k_sl))
    num, labels, stats, _ = cv2.connectedComponentsWithStats(beams_mask, connectivity=8)
    boxes: List[Tuple[int, int, int, int]] = []
    valid_mask = np.zeros_like(beams_mask)
    for lbl in range(1, num):
        bx = int(stats[lbl, cv2.CC_STAT_LEFT]) + x_lo
        by = int(stats[lbl, cv2.CC_STAT_TOP]) + y_lo
        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        if bw < sp * 1.95 or bh > sp * 2.2:
            continue
        if area < sp * sp * 0.30:
            continue
        boxes.append((bx, by, bx + bw, by + bh))
        valid_mask[labels == lbl] = 255
    full_mask[y_lo:y_hi, x_lo:x_hi] = valid_mask
    return boxes, full_mask

def _scan_stem(
    no_staff: np.ndarray,
    cx: float,
    cy: float,
    sp: float,
    pad_ratio: float = 0.88,
    return_geom: bool = False,
):
    """Detect vertical stem on left (down-stem) or right (up-stem) edge band.
    Returns (has_stem, stem_dir) by default, or (has_stem, stem_dir, stem_x, stem_y0, stem_y1)
    when return_geom=True."""
    h, w = no_staff.shape
    sx_l = max(0, int(round(cx - sp * pad_ratio)))
    sx_r = min(w, int(round(cx + sp * pad_ratio)))
    sy_t = max(0, int(round(cy - sp * 3.9)))
    sy_b = min(h, int(round(cy + sp * 3.9)))
    cx_i, cy_i = int(round(cx)), int(round(cy))
    if sx_r <= sx_l or sy_b <= sy_t:
        return (False, "", cx_i, cy_i, cy_i) if return_geom else (False, "")
    stem_strip = no_staff[sy_t:sy_b, sx_l:sx_r] > 0
    sw = stem_strip.shape[1]
    band_w = min(sw, max(4, int(round(sp * 0.56))))
    left_cols = range(0, band_w)
    right_cols = range(max(0, sw - band_w), sw)
    best_len = 0
    best_dir = ""
    best_x = cx_i
    best_y0 = cy_i
    best_y1 = cy_i
    cy_rel = cy_i - sy_t
    for side, cols in (("left", left_cols), ("right", right_cols)):
        for cc in cols:
            col = stem_strip[:, cc]
            if not np.any(col):
                continue
            padded = np.concatenate(([False], col, [False]))
            d = np.diff(padded.astype(np.int8))
            starts = np.where(d == 1)[0]
            ends = np.where(d == -1)[0]
            for s, e in zip(starts, ends):
                length = int(e - s)
                if length > best_len:
                    best_len = length
                    best_x = sx_l + cc
                    best_y0 = sy_t + int(s)
                    best_y1 = sy_t + int(e)
                    mid = 0.5 * (s + e)
                    best_dir = "up" if mid < cy_rel else ("down" if mid > cy_rel else ("up" if side == "right" else "down"))
    if best_len >= int(sp * 1.55):
        return (True, best_dir, best_x, best_y0, best_y1) if return_geom else (True, best_dir)
    return (False, "", cx_i, cy_i, cy_i) if return_geom else (False, "")

def _count_intersecting_beams(
    beam_boxes: List[Tuple[int, int, int, int]],
    cx: float,
    cy: float,
    sp: float,
    stem_dir: str = "",
    stem_x: Optional[int] = None,
    stem_y0: Optional[int] = None,
    stem_y1: Optional[int] = None,
    beams_mask: Optional[np.ndarray] = None,
) -> int:
    """Count distinct beam bars connected to a notehead's stem on its actual stem side.
    Uses narrow pixel-connectivity against beams_mask when stem geometry is provided."""
    if (
        beams_mask is not None
        and stem_x is not None
        and stem_y0 is not None
        and stem_y1 is not None
        and beams_mask.size > 0
    ):
        mh, mw = beams_mask.shape
        pad_y = max(2, int(round(sp * 0.35)))
        y0 = max(0, stem_y0 - pad_y)
        y1 = min(mh, stem_y1 + pad_y + 1)
        if y1 > y0:
            # Measure on tight 3px core first to avoid merging slanted 32nd beams; widen only if empty.
            for pad_x in (1, max(1, int(round(sp * 0.22)))):
                x0 = max(0, stem_x - pad_x)
                x1 = min(mw, stem_x + pad_x + 1)
                if x1 <= x0:
                    continue
                rows = np.any(beams_mask[y0:y1, x0:x1] > 0, axis=1)
                if not np.any(rows):
                    continue
                padded = np.concatenate(([False], rows, [False]))
                d = np.diff(padded.astype(np.int8))
                starts = np.where(d == 1)[0]
                ends = np.where(d == -1)[0]
                hits = 0
                for s, e in zip(starts, ends):
                    ry0, ry1 = y0 + int(s), y0 + int(e)
                    rcy = 0.5 * (ry0 + ry1)
                    if stem_dir == "up" and rcy >= cy:
                        continue
                    if stem_dir == "down" and rcy <= cy:
                        continue
                    dy = abs(rcy - cy)
                    if 1.0 * sp <= dy <= 4.5 * sp:
                        if any(
                            x0 <= bx1 and x1 >= bx0 and ry0 <= by1 and ry1 >= by0
                            for bx0, by0, bx1, by1 in beam_boxes
                        ):
                            hits += 1
                return min(3, hits)
            return 0

    hits = 0
    for bx0, by0, bx1, by1 in beam_boxes:
        if cx < bx0 - 0.85 * sp or cx > bx1 + 0.85 * sp:
            continue
        bcy = 0.5 * (by0 + by1)
        if stem_dir == "up" and bcy >= cy:
            continue
        if stem_dir == "down" and bcy <= cy:
            continue
        dy = abs(bcy - cy)
        if 1.15 * sp <= dy <= 4.3 * sp:
            hits += 1
    return min(3, hits)

def _count_stem_flags(
    no_staff: np.ndarray,
    stem_x: int,
    stem_y0: int,
    stem_y1: int,
    stem_dir: str,
    sp: float,
    beams_mask: Optional[np.ndarray] = None,
    mode: str = "engraved",
) -> int:
    """Count unbeamed right-side flags (1=8th, 2=16th) on an isolated stemmed notehead."""
    h, w = no_staff.shape
    x0 = stem_x + max(1, int(round(0.08 * sp)))
    x1 = min(w, stem_x + int(round(1.15 * sp)))
    if stem_dir == "up":
        y0 = max(0, stem_y0 - int(round(0.15 * sp)))
        y1 = min(h, stem_y0 + int(round(2.15 * sp)))
    else:
        y0 = max(0, stem_y1 - int(round(2.15 * sp)))
        y1 = min(h, stem_y1 + int(round(0.15 * sp)))
    if x1 <= x0 + 2 or y1 <= y0 + 2:
        return 0
    patch = no_staff[y0:y1, x0:x1].copy()
    if beams_mask is not None and beams_mask.shape == no_staff.shape:
        patch[beams_mask[y0:y1, x0:x1] > 0] = 0
    if int(np.sum(patch > 0)) < max(4, int(round(sp * 0.45))):
        return 0

    def _count_runs(col_idx: int) -> int:
        if col_idx < 0 or col_idx >= patch.shape[1]:
            return 0
        col = patch[:, col_idx] > 0
        runs = 0
        in_run = False
        run_len = 0
        gap_len = 999
        min_run = max(1, int(round(0.10 * sp)))
        min_gap = max(2, int(round(0.20 * sp)))
        for val in col:
            if val:
                if not in_run and gap_len >= min_gap:
                    in_run = True
                    run_len = 1
                else:
                    run_len += 1
                    in_run = True
                gap_len = 0
            else:
                if in_run:
                    if run_len >= min_run:
                        runs += 1
                    in_run = False
                    run_len = 0
                gap_len += 1
        if in_run and run_len >= min_run:
            runs += 1
        return min(runs, 2)

    p1 = int(round(0.30 * sp)) - (x0 - stem_x)
    p2 = int(round(0.45 * sp)) - (x0 - stem_x)
    p3 = int(round(0.65 * sp)) - (x0 - stem_x)
    c1, c2, c3 = _count_runs(p1), _count_runs(p2), _count_runs(p3)
    if mode == "engraved":
        if min(c1, c2, c3) < 1:
            return 0
        if sum(1 for c in (c1, c2, c3) if c == 2) >= 2:
            return 2
        return 1
    ca, cb = c2, c3
    if ca == cb and ca in (1, 2):
        return ca
    if ca in (1, 2) and cb == 0 and int(np.sum(patch > 0)) >= max(6, int(round(sp * sp * 0.06))):
        return ca
    return 0

def detect_notes(no_staff: np.ndarray, staves: List[StaffInfo], clef: str, mode: str, key_sig: str = "", per_staff_clefs: Optional[List[str]] = None, time_sig_x: Optional[float] = None, system0_indices: Optional[set] = None, bin_inv: Optional[np.ndarray] = None) -> List[DetectedNote]:
    """
    Detect noteheads & durations on each staff using connected components +
    morphological opening (to isolate elliptical noteheads from stems).
    """
    h, w = no_staff.shape
    all_notes: List[DetectedNote] = []

    for st in staves:
        st_clef = per_staff_clefs[st.index] if (per_staff_clefs and st.index < len(per_staff_clefs)) else clef
        bottom_step = _CLEF_BOTTOM_STEP.get(st_clef, _CLEF_BOTTOM_STEP["treble"])
        sp = st.staff_space
        if sp < 4.0:
            continue
        y_lo = max(0, int(round(st.y_lines[0] - 3.5 * sp)))
        y_hi = min(h, int(round(st.y_lines[-1] + 3.5 * sp)))
        x_lo = max(0, st.x_start)
        x_hi = min(w, st.x_end + 1)
        roi = no_staff[y_lo:y_hi, x_lo:x_hi]
        beam_boxes, beams_mask = _detect_beam_boxes(no_staff, st)
        opening_x = _find_staff_opening_x(no_staff, st)
        in_sys0 = (st.index in system0_indices) if system0_indices is not None else (st.index == 0)
        min_note_x = max(
            opening_x + sp * (4.0 if st.index > 0 else 5.2),
            (time_sig_x + sp * 0.65) if (in_sys0 and time_sig_x is not None) else 0.0,
        )

        # Open with elliptical kernel to detach stems from filled noteheads
        kw = max(3, int(round(sp * 0.52)))
        kh = max(3, int(round(sp * 0.44)))
        kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (kw, kh))
        heads_mask = cv2.morphologyEx(roi, cv2.MORPH_OPEN, kernel)

        num_labels, labels, stats, centroids = cv2.connectedComponentsWithStats(heads_mask, connectivity=8)
        for lbl in range(1, num_labels):
            bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
            bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
            area = int(stats[lbl, cv2.CC_STAT_AREA])
            if bw < sp * 0.55 or bw > sp * 1.95:
                continue
            if bh < sp * 0.48 or bh > sp * 1.55:
                continue
            aspect = bw / max(1.0, float(bh))
            if aspect < 0.65 or aspect > 2.15:
                continue
            fill_ratio = area / max(1.0, float(bw * bh))
            if fill_ratio < 0.35:
                continue

            cx = float(x_lo + centroids[lbl][0])
            cy = float(y_lo + centroids[lbl][1])

            # Check whether this is inside the staff's clef/key/time-sig preamble (skip first ~5.5 sp)
            if cx < min_note_x:
                continue

            # Exclude barline-merged blobs
            if any(abs(cx - bx) <= sp * 0.45 for bx in st.barlines_x):
                continue

            # v11: reject floating out-of-staff blobs (>1.5 sp beyond staff) without stem/ledger support
            out_above = cy < st.y_lines[0] - 1.5 * sp
            out_below = cy > st.y_lines[-1] + 1.5 * sp
            if out_above or out_below:
                has_st_check, st_dir_check, _, _, _ = _scan_stem(no_staff, cx, cy, sp, pad_ratio=0.88, return_geom=True)
                lx0 = max(0, int(round(cx - 1.2 * sp)))
                lx1 = min(w, int(round(cx + 1.2 * sp)))
                ly0 = max(0, int(round(cy - 0.35 * sp)))
                ly1 = min(h, int(round(cy + 0.35 * sp)))
                row_sums = np.sum(no_staff[ly0:ly1, lx0:lx1] > 0, axis=1)
                has_ledger = row_sums.size > 0 and float(np.max(row_sums)) >= sp * 1.55
                if not has_st_check and not has_ledger:
                    continue
                # v15: reject tempo-marking quarter-note icon ('♩') floating above staff with upward stem & no ledger
                if out_above and st.index == 0 and has_st_check and st_dir_check == "up" and not has_ledger:
                    continue

            has_stem, stem_dir, stem_x, stem_y0, stem_y1 = _scan_stem(
                no_staff, cx, cy, sp, pad_ratio=0.88, return_geom=True
            )

            # Classify filled vs hollow using original un-opened ROI
            lx = max(0, int(round(cx - x_lo - bw * 0.35)))
            rx = min(roi.shape[1], int(round(cx - x_lo + bw * 0.35)))
            ty = max(0, int(round(cy - y_lo - bh * 0.35)))
            by = min(roi.shape[0], int(round(cy - y_lo + bh * 0.35)))
            center_patch = roi[ty:by, lx:rx]
            center_density = float(np.mean(center_patch > 0)) if center_patch.size else 1.0
            filled = center_density >= 0.48
            n_beams = (
                _count_intersecting_beams(
                    beam_boxes,
                    cx,
                    cy,
                    sp,
                    stem_dir=stem_dir,
                    stem_x=stem_x,
                    stem_y0=stem_y0,
                    stem_y1=stem_y1,
                    beams_mask=beams_mask,
                )
                if (filled and has_stem)
                else 0
            )
            n_flags = (
                _count_stem_flags(no_staff, stem_x, stem_y0, stem_y1, stem_dir, sp, beams_mask=beams_mask, mode=mode)
                if (filled and has_stem and n_beams == 0)
                else 0
            )
            beamed = n_beams > 0
            if filled:
                if n_beams > 0:
                    duration = "32" if n_beams >= 3 else ("16" if n_beams == 2 else "8")
                elif n_flags > 0:
                    duration = "16" if n_flags >= 2 else "8"
                else:
                    duration = "4"
            else:
                duration = "2" if has_stem else "1"
            dotted = _has_augmentation_dot(no_staff, cx, cy, sp)
            if dotted:
                duration += "."

            # Map y to diatonic pitch
            half_sp = 0.5 * sp
            exact_offset = (st.y_lines[-1] - cy) / max(1e-6, half_sp)
            diatonic_offset = int(round(exact_offset))
            snap_err = abs(exact_offset - diatonic_offset)
            raw_dp = step_to_pitch(bottom_step + diatonic_offset)
            pitch = apply_key_signature(raw_dp, key_sig)

            # Determine measure index from barlines
            m_idx = 0
            for bx in st.barlines_x:
                if cx > bx:
                    m_idx += 1

            # Honest confidence score (penalize snap error, unusual aspect, or handwritten mode)
            conf = 0.92 - 0.35 * snap_err - 0.12 * abs(aspect - 1.25)
            if not has_stem and filled:
                conf -= 0.12
            if mode == "camera":
                conf -= 0.08
            elif mode == "handwritten":
                conf -= 0.18
            conf = max(0.10, min(0.99, round(conf, 3)))

            all_notes.append(
                DetectedNote(
                    staff_index=st.index,
                    measure_index=m_idx,
                    x=round(cx, 1),
                    y=round(cy, 1),
                    pitch=pitch,
                    duration=duration,
                    filled=filled,
                    has_stem=has_stem,
                    confidence=conf,
                    diatonic_offset=diatonic_offset,
                    dotted=dotted,
                    beamed=beamed,
                    raw_diatonic_pitch=raw_dp,
                )
            )

        # Pass 2 (v14): detect hollow noteheads (half / dotted-half / whole) via interior holes
        # Union no_staff closed_roi with bin_inv (where intact staff lines preserve hollow rings).
        k_ring = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3))
        closed_roi = cv2.morphologyEx(roi, cv2.MORPH_CLOSE, k_ring)
        pass2_sources: List[Tuple[np.ndarray, bool]] = [(closed_roi, False)]
        if bin_inv is not None:
            pass2_sources.append((bin_inv[y_lo:y_hi, x_lo:x_hi], True))

        existing_pts = [(n.x, n.y) for n in all_notes if n.staff_index == st.index]
        raw_holes: List[Tuple[float, float, int, int, float, bool]] = []
        for src_roi, from_bi in pass2_sources:
            contours, hierarchy = cv2.findContours(src_roi, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
            if hierarchy is None:
                continue
            hier = hierarchy[0]
            min_bh_ratio = 0.18 if from_bi else 0.28
            max_aspect = 2.90 if from_bi else 2.30
            min_area_ratio = 0.08 if from_bi else 0.10
            for ci, cnt in enumerate(contours):
                if hier[ci][3] < 0:
                    continue
                bx, by, bw, bh = cv2.boundingRect(cnt)
                if bw < sp * 0.35 or bw > sp * 1.40:
                    continue
                if bh < sp * min_bh_ratio or bh > sp * 1.05:
                    continue
                aspect = bw / max(1.0, float(bh))
                if aspect < 0.70 or aspect > max_aspect:
                    continue
                hole_area = cv2.contourArea(cnt)
                if hole_area < (sp * sp * min_area_ratio) or hole_area > (sp * sp * 0.95):
                    continue
                M = cv2.moments(cnt)
                if M["m00"] <= 1e-6:
                    continue
                cx = float(x_lo + M["m10"] / M["m00"])
                cy = float(y_lo + M["m01"] / M["m00"])
                if cx < min_note_x:
                    continue
                if any(abs(cx - bx2) <= sp * 0.45 for bx2 in st.barlines_x):
                    continue
                if any(math.hypot(cx - ex, cy - ey) < sp * 0.48 for ex, ey in existing_pts):
                    continue
                # Verify outer ring contains real ink in no_staff (rejects empty staff+barline boxes)
                ox0 = max(0, bx - 2)
                ox1 = min(roi.shape[1], bx + bw + 2)
                oy0 = max(0, by - 2)
                oy1 = min(roi.shape[0], by + bh + 2)
                outer = roi[oy0:oy1, ox0:ox1]
                outer_area = max(1, (ox1 - ox0) * (oy1 - oy0) - bw * bh)
                inner_ink = int(np.sum(roi[by : by + bh, bx : bx + bw] > 0))
                ring_ink = int(np.sum(outer > 0)) - inner_ink
                if (ring_ink / float(outer_area)) < 0.25:
                    continue
                # A true hollow notehead must have real ink in no_staff on BOTH its top and bottom arcs
                # (rejects empty cavities bounded only by left/right stems + top/bottom staff lines in bin_inv)
                if from_bi:
                    t_band = roi[max(0, by - 3) : min(roi.shape[0], by + 2), bx : bx + bw] > 0
                    b_band = roi[max(0, by + bh - 2) : min(roi.shape[0], by + bh + 3), bx : bx + bw] > 0
                    t_cov = float(np.mean(np.any(t_band, axis=0))) if t_band.size else 0.0
                    b_cov = float(np.mean(np.any(b_band, axis=0))) if b_band.size else 0.0
                    if t_cov < 0.22 or b_cov < 0.22:
                        continue
                raw_holes.append((cx, cy, bw, bh, hole_area, from_bi))

        # v14: merge vertically bisected sub-holes caused by intact staff line in bin_inv
        merged_holes: List[Tuple[float, float, int, int, float]] = []
        used_h = [False] * len(raw_holes)
        for i, (cx1, cy1, bw1, bh1, area1, bi1) in enumerate(raw_holes):
            if used_h[i]:
                continue
            group = [(cx1, cy1, bw1, bh1, area1)]
            used_h[i] = True
            for j in range(i + 1, len(raw_holes)):
                if used_h[j]:
                    continue
                cx2, cy2, bw2, bh2, area2, _ = raw_holes[j]
                if abs(cx1 - cx2) <= sp * 0.35 and (sp * 0.20 <= abs(cy1 - cy2) <= sp * 0.85):
                    group.append((cx2, cy2, bw2, bh2, area2))
                    used_h[j] = True
            if len(group) == 1:
                # Reject tiny unmerged single sub-hole from bin_inv
                if bi1 and area1 < (sp * sp * 0.12):
                    continue
                merged_holes.append((cx1, cy1, bw1, bh1, area1))
            else:
                mcx = sum(g[0] for g in group) / len(group)
                mcy = sum(g[1] for g in group) / len(group)
                mbw = max(g[2] for g in group)
                mbh = min(int(round(sp * 1.05)), sum(g[3] for g in group) + 2)
                marea = sum(g[4] for g in group)
                if marea < (sp * sp * 0.12):
                    continue
                merged_holes.append((mcx, mcy, mbw, mbh, marea))

        def _looks_like_accidental_hole(cx_h: float, cy_h: float, area_h: float) -> bool:
            """Dual-condition sharp/flat accidental-hole guard (keeps tight seconds safe)."""
            has_right_note = any(
                (sp * 0.50 <= ex - cx_h <= sp * 1.85) and (abs(ey - cy_h) <= sp * 0.65)
                for ex, ey in existing_pts
            )
            if not has_right_note:
                return False
            if area_h < (sp * sp * 0.22):
                return True
            # Check flanking vertical rails in no_staff (sharp '#' signature)
            px0 = max(0, int(round(cx_h - sp * 0.45)))
            px1 = min(w, int(round(cx_h + sp * 0.45)))
            py0 = max(0, int(round(cy_h - sp * 0.70)))
            py1 = min(h, int(round(cy_h + sp * 0.70)))
            patch = no_staff[py0:py1, px0:px1]
            if patch.size == 0 or patch.shape[1] < 4:
                return False
            col_fill = np.mean(patch > 0, axis=0)
            tall_cols = np.where(col_fill >= 0.62)[0]
            if len(tall_cols) >= 2 and (tall_cols[-1] - tall_cols[0]) >= max(3, int(round(sp * 0.25))):
                return True
            return False

        def _looks_like_beam_gap_cavity(cx_h: float, cy_h: float, bw_h: int, bh_h: int, area_h: float) -> bool:
            """Reject #1153-style rectangular cavities trapped between double/triple beams (16th/32nd notes).

            Genuine hollow noteheads (half/whole) are ovals whose top/bottom arcs taper off
            immediately outside ±0.65*bw. Double-beam gaps are bounded directly above AND below
            by thick horizontal beam bars that continue well past the cavity's left/right walls.
            """
            fill_rect = area_h / max(1.0, float(bw_h * bh_h))
            if fill_rect < 0.62:
                return False
            half_ext = max(bw_h * 1.15, sp * 1.15)
            x_l = max(0, int(round(cx_h - half_ext)))
            x_r = min(w, int(round(cx_h + half_ext)))
            if x_r - x_l < max(6, int(round(sp * 1.4))):
                return False
            top_y0 = max(0, int(round(cy_h - 0.5 * bh_h - 0.58 * sp)))
            top_y1 = min(h, int(round(cy_h - 0.5 * bh_h + 0.12 * sp)))
            bot_y0 = max(0, int(round(cy_h + 0.5 * bh_h - 0.12 * sp)))
            bot_y1 = min(h, int(round(cy_h + 0.5 * bh_h + 0.58 * sp)))
            if top_y1 <= top_y0 or bot_y1 <= bot_y0:
                return False
            top_strip = no_staff[top_y0:top_y1, x_l:x_r] > 0
            bot_strip = no_staff[bot_y0:bot_y1, x_l:x_r] > 0
            top_cov = float(np.mean(np.any(top_strip, axis=0)))
            bot_cov = float(np.mean(np.any(bot_strip, axis=0)))
            if top_cov < 0.76 or bot_cov < 0.76:
                return False
            # Confirm beams are beam-thick (not hairline ledger lines) and continue outside the hole
            min_beam_px = max(1.8, 0.20 * sp)
            if float(np.mean(np.sum(top_strip, axis=0))) < min_beam_px:
                return False
            if float(np.mean(np.sum(bot_strip, axis=0))) < min_beam_px:
                return False
            inner_l = max(0, int(round(cx_h - 0.60 * bw_h)) - x_l)
            inner_r = min(x_r - x_l, int(round(cx_h + 0.60 * bw_h)) - x_l)
            left_ok = (
                inner_l >= 3
                and float(np.mean(np.any(top_strip[:, :inner_l], axis=0))) >= 0.65
                and float(np.mean(np.any(bot_strip[:, :inner_l], axis=0))) >= 0.65
            )
            right_ok = (
                (x_r - x_l - inner_r) >= 3
                and float(np.mean(np.any(top_strip[:, inner_r:], axis=0))) >= 0.65
                and float(np.mean(np.any(bot_strip[:, inner_r:], axis=0))) >= 0.65
            )
            return left_ok or right_ok

        # Track existing filled noteheads for stem-column & tight-left accidental FP rejection
        existing_filled = [(n.x, n.y, n.has_stem) for n in all_notes if n.staff_index == st.index and n.filled]
        # Process largest holes first so merged rings beat tiny duplicates
        merged_holes.sort(key=lambda item: item[4], reverse=True)
        for cx, cy, bw, bh, hole_area in merged_holes:
            if any(math.hypot(cx - ex, cy - ey) < sp * 0.48 for ex, ey in existing_pts):
                continue
            # Reject #1153-style double/triple-beam gap cavities
            if _looks_like_beam_gap_cavity(cx, cy, bw, bh, hole_area):
                continue
            # Reject tight-left accidental loops (e.g. natural '♮' overlapping the next note's stem)
            if any((0.0 < ex - cx <= sp * 0.78) and (abs(ey - cy) <= sp * 0.55) for ex, ey, _ in existing_filled):
                continue
            has_stem, _ = _scan_stem(no_staff, cx, cy, sp, pad_ratio=0.92)
            if not has_stem and _looks_like_accidental_hole(cx, cy, hole_area):
                continue
            # Reject pseudo-hollow boxes enclosed by a filled neighbor note's stem/flag + staff lines
            if any(
                estem and abs(ex - cx) <= sp * 0.92 and (sp * 1.2 <= abs(ey - cy) <= sp * 3.5)
                for ex, ey, estem in existing_filled
            ):
                continue
            aspect = bw / max(1.0, float(bh))
            duration = "2" if has_stem else "1"
            dotted = _has_augmentation_dot(no_staff, cx, cy, sp)
            if dotted:
                duration += "."
            half_sp = 0.5 * sp
            exact_offset = (st.y_lines[-1] - cy) / max(1e-6, half_sp)
            diatonic_offset = int(round(exact_offset))
            snap_err = abs(exact_offset - diatonic_offset)
            pitch = apply_key_signature(step_to_pitch(bottom_step + diatonic_offset), key_sig)
            m_idx = sum(1 for bx2 in st.barlines_x if cx > bx2)
            conf = 0.90 - 0.35 * snap_err - 0.08 * abs(aspect - 1.35)
            if mode == "camera":
                conf -= 0.08
            elif mode == "handwritten":
                conf -= 0.18
            conf = max(0.10, min(0.99, round(conf, 3)))
            existing_pts.append((cx, cy))
            all_notes.append(
                DetectedNote(
                    staff_index=st.index,
                    measure_index=m_idx,
                    x=round(cx, 1),
                    y=round(cy, 1),
                    pitch=pitch,
                    duration=duration,
                    filled=False,
                    has_stem=has_stem,
                    confidence=conf,
                    diatonic_offset=diatonic_offset,
                    dotted=dotted,
                    beamed=False,
                    raw_diatonic_pitch=pitch,
                )
            )

    all_notes.sort(key=lambda n: (n.staff_index, n.x, n.y))
    return all_notes

def _find_staff_opening_x(no_staff: np.ndarray, st: StaffInfo) -> int:
    """
    Locate the actual left edge of a staff's notation preamble (right after any
    instrument label and opening bracket/barline group, guarded to <= 7.5 sp).
    Guards against mistaking a C-clef's heavy left double-bar or a time-signature
    stroke for the staff's opening barline.
    """
    h, w = no_staff.shape
    sp = st.staff_space
    sy0 = max(0, int(round(st.y_lines[0])))
    sy1 = min(h, int(round(st.y_lines[-1])) + 1)
    staff_bar_x = st.x_start
    col_span = np.sum(no_staff[sy0:sy1, st.x_start : min(w, st.x_start + int(sp * 16))] > 0, axis=0)
    full_cols = np.where(col_span >= int((sy1 - sy0) * 0.85))[0]
    if len(full_cols) > 0 and int(full_cols[0]) <= int(sp * 7.5):
        first_bar = int(full_cols[0])
        # Measure contiguous run width of this candidate barline
        run_end = first_bar
        for c in full_cols[1:]:
            if int(c) <= run_end + 1:
                run_end = int(c)
            else:
                break
        run_w = run_end - first_bar + 1
        # Check if a tall notation glyph (e.g. shifted Soprano/Baritone C-clef) already appears before first_bar
        has_prior_clef = False
        if first_bar >= max(4, int(sp * 1.2)):
            ey0 = max(0, int(round(st.y_lines[0] - 2.4 * sp)))
            ey1 = min(h, int(round(st.y_lines[-1] + 2.4 * sp)))
            prior = no_staff[ey0:ey1, st.x_start : st.x_start + first_bar - 2] > 0
            if prior.size > 0:
                py = np.where(np.any(prior, axis=1))[0]
                if len(py) > 0 and (int(py[-1]) - int(py[0])) >= sp * 2.4:
                    has_prior_clef = True
        # True opening barlines are thin (<= 0.35 sp) and not preceded by a tall clef glyph
        if not has_prior_clef and run_w <= max(4, int(round(sp * 0.35))):
            near = full_cols[full_cols <= first_bar + max(3, int(sp * 1.15))]
            staff_bar_x = st.x_start + int(near[-1]) + 1
    return staff_bar_x

def detect_clef_auto(no_staff: np.ndarray, st: StaffInfo, warnings: Optional[List[str]] = None) -> str:
    """
    Classify a staff's clef ('treble', 'bass', 'alto') from its preamble geometry:
      - Treble (G-clef): extends significantly both above line 5 and below line 1.
      - Bass (F-clef): compact height + twin colon dots to the right of the crescent.
      - Alto (C-clef): heavy left-bar silhouette spanning roughly line 5 to line 1.
    """
    h, w = no_staff.shape
    sp = st.staff_space
    staff_bar_x = _find_staff_opening_x(no_staff, st)
    x0 = max(0, staff_bar_x)
    x1 = min(w, int(round(x0 + 3.6 * sp)))
    y_top_scan = max(0, int(round(st.y_lines[0] - 2.6 * sp)))
    y_bot_scan = min(h, int(round(st.y_lines[-1] + 2.4 * sp)))
    if x1 <= x0 + 4 or y_bot_scan <= y_top_scan + 4:
        if warnings is not None:
            warnings.append("Clef preamble crop too small; defaulted to treble.")
        return "treble"

    patch = no_staff[y_top_scan:y_bot_scan, x0:x1]
    ys, xs = np.where(patch > 0)
    if len(ys) < 10:
        if warnings is not None:
            warnings.append("Clef preamble too sparse; defaulted to treble.")
        return "treble"
    # Trim isolated speck rows so stray camera noise doesn't inflate above_sp/below_sp
    row_cnt = np.sum(patch > 0, axis=1)
    solid_rows = np.where(row_cnt >= max(2, int(sp * 0.12)))[0]
    if len(solid_rows) > 0:
        min_y = y_top_scan + int(solid_rows[0])
        max_y = y_top_scan + int(solid_rows[-1])
    else:
        min_y = y_top_scan + int(ys.min())
        max_y = y_top_scan + int(ys.max())
    above_sp = (st.y_lines[0] - min_y) / max(1e-6, sp)
    below_sp = (max_y - st.y_lines[-1]) / max(1e-6, sp)

    # Strong treble signature: loop rises >= 0.85 sp above top line and tail drops >= 0.60 sp below bottom line
    if above_sp >= 0.85 and below_sp >= 0.60:
        return "treble"

    # Bass signature: look for the two colon dots in spaces 4 and 3 to the right of the curved spine
    dx0 = max(0, int(round(x0 + 1.85 * sp)))
    dx1 = min(w, int(round(x0 + 3.55 * sp)))
    dy0 = max(0, int(round(st.y_lines[0] + 0.05 * sp)))
    dy1 = min(h, int(round(st.y_lines[0] + 2.05 * sp)))
    if dx1 > dx0 and dy1 > dy0:
        dot_patch = no_staff[dy0:dy1, dx0:dx1]
        num, _, stats, _ = cv2.connectedComponentsWithStats(dot_patch, connectivity=8)
        dot_count = 0
        for lbl in range(1, num):
            bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
            bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
            area = int(stats[lbl, cv2.CC_STAT_AREA])
            if 0.18 * sp <= bw <= 0.72 * sp and 0.18 * sp <= bh <= 0.72 * sp:
                if area >= max(4, int(sp * sp * 0.04)):
                    aspect = bw / max(1.0, float(bh))
                    if 0.55 <= aspect <= 1.80:
                        dot_count += 1
        if dot_count >= 2:
            return "bass"

    # Left double-bar test for all 5 movable C-clefs (soprano L1 .. baritone L5)
    # A C-clef spans ~4.0 sp vertically centered on its C4 notch (which can sit on any of the 5 lines).
    bx0 = max(0, x0)
    bx1 = min(w, int(round(x0 + 1.55 * sp)))
    c_y0 = max(0, int(min_y))
    c_y1 = min(h, int(max_y) + 1)
    bar_h_sp = (max_y - min_y) / max(1e-6, sp)
    if bx1 > bx0 and c_y1 > c_y0 and 2.75 <= bar_h_sp <= 4.95:
        bar_patch = no_staff[c_y0:c_y1, bx0:bx1] > 0
        bar_density = float(np.mean(bar_patch))
        col_cov = np.mean(bar_patch, axis=0)
        tall_bar_cols = int(np.sum(col_cov >= 0.72))
        if tall_bar_cols >= max(2, int(sp * 0.16)) or (bar_density >= 0.30 and tall_bar_cols >= 1):
            # Restrict vertical span to the heavy double-bar columns themselves so stray specks
            # in the right-hand region don't bias the C4 notch estimate.
            bar_cols_idx = np.where(col_cov >= 0.65)[0]
            if len(bar_cols_idx) > 0:
                sub_rows = np.where(np.any(bar_patch[:, bar_cols_idx], axis=1))[0]
                if len(sub_rows) > 0:
                    y_notch = float(c_y0 + 0.5 * (int(sub_rows[0]) + int(sub_rows[-1])))
                else:
                    y_notch = 0.5 * (float(min_y) + float(max_y))
            else:
                y_notch = 0.5 * (float(min_y) + float(max_y))
            if _resolve_c_clef_line is not None and len(st.y_lines) == 5:
                c_name, _line_idx, _res_sp, is_ambig = _resolve_c_clef_line(y_notch, st.y_lines)
                if is_ambig and warnings is not None:
                    warnings.append(f"C-clef notch ambiguous (resolved to {c_name}).")
                return c_name
            return "alto"

    return "bass" if (above_sp < 0.55 and below_sp < 0.45) else "treble"

def detect_quarter_rests(no_staff: np.ndarray, staves: List[StaffInfo], existing_notes: List[DetectedNote], mode: str, time_sig_x: Optional[float] = None, system0_indices: Optional[set] = None) -> List[DetectedNote]:
    """Detect engraved quarter rests (zigzag vertical silhouette spanning ~2.2-3.4 sp)."""
    h, w = no_staff.shape
    rests: List[DetectedNote] = []
    for st in staves:
        sp = st.staff_space
        if sp < 4.0:
            continue
        y0 = max(0, int(round(st.y_lines[0] - 0.3 * sp)))
        y1 = min(h, int(round(st.y_lines[-1] + 0.3 * sp)))
        x0 = max(0, st.x_start)
        x1 = min(w, st.x_end + 1)
        band = cv2.morphologyEx(no_staff[y0:y1, x0:x1], cv2.MORPH_CLOSE, np.ones((3, 3), dtype=np.uint8))
        opening_x = _find_staff_opening_x(no_staff, st)
        in_sys0 = (st.index in system0_indices) if system0_indices is not None else (st.index == 0)
        min_rest_x = max(
            opening_x + sp * (4.0 if st.index > 0 else 5.2),
            (time_sig_x + sp * 0.65) if (in_sys0 and time_sig_x is not None) else 0.0,
        )
        num, _, stats, centroids = cv2.connectedComponentsWithStats(band, connectivity=8)
        ex_pts = [(n.x, n.y) for n in existing_notes if n.staff_index == st.index]
        for lbl in range(1, num):
            bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
            bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
            area = int(stats[lbl, cv2.CC_STAT_AREA])
            if not (sp * 0.52 <= bw <= sp * 1.42 and sp * 2.15 <= bh <= sp * 3.45):
                continue
            fill = area / max(1.0, float(bw * bh))
            if not (0.16 <= fill <= 0.50):
                continue
            cx = float(x0 + centroids[lbl][0])
            cy = float(y0 + centroids[lbl][1])
            if cx < min_rest_x:
                continue
            if any(abs(cx - bx) <= sp * 0.45 for bx in st.barlines_x):
                continue
            if any(abs(cx - ex) < sp * 0.85 and abs(cy - ey) <= 1.8 * sp for ex, ey in ex_pts):
                continue
            m_idx = sum(1 for bx in st.barlines_x if cx > bx)
            conf = 0.86 if mode == "engraved" else (0.76 if mode == "camera" else 0.62)
            rests.append(
                DetectedNote(
                    staff_index=st.index,
                    measure_index=m_idx,
                    x=round(cx, 1),
                    y=round(cy, 1),
                    pitch="r",
                    duration="4",
                    filled=True,
                    has_stem=False,
                    confidence=conf,
                    diatonic_offset=0,
                    dotted=False,
                    beamed=False,
                )
            )
    return rests

def detect_bar_rests(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    existing_notes: List[DetectedNote],
    mode: str,
    time_sig_x: Optional[float] = None,
    system0_indices: Optional[set] = None,
) -> List[DetectedNote]:
    """Detect engraved whole rests (hanging below line 4) and half rests (sitting on line 3)."""
    h, w = no_staff.shape
    rests: List[DetectedNote] = []
    for st in staves:
        sp = st.staff_space
        if sp < 4.0:
            continue
        opening_x = _find_staff_opening_x(no_staff, st)
        in_sys0 = (st.index in system0_indices) if system0_indices is not None else (st.index == 0)
        min_rest_x = max(
            opening_x + sp * (4.0 if st.index > 0 else 5.2),
            (time_sig_x + sp * 0.65) if (in_sys0 and time_sig_x is not None) else 0.0,
        )
        ex_notes = [n for n in existing_notes if n.staff_index == st.index]
        meas_counts: dict[int, int] = {}
        for n in ex_notes:
            meas_counts[n.measure_index] = meas_counts.get(n.measure_index, 0) + 1
        x0 = max(0, st.x_start)
        x1 = min(w, st.x_end + 1)
        specs = [
            ("1", int(round(st.y_lines[1] + 0.02 * sp)), int(round(st.y_lines[1] + 0.72 * sp)), True),
            ("2", int(round(st.y_lines[2] - 0.72 * sp)), int(round(st.y_lines[2] - 0.02 * sp)), False),
        ]
        for dur, y_lo, y_hi, is_whole in specs:
            y0 = max(0, y_lo)
            y1 = min(h, y_hi)
            if y1 <= y0 + 2 or x1 <= x0 + 4:
                continue
            band = no_staff[y0:y1, x0:x1]
            num, _, stats, centroids = cv2.connectedComponentsWithStats(band, connectivity=8)
            for lbl in range(1, num):
                bx = x0 + int(stats[lbl, cv2.CC_STAT_LEFT])
                by = y0 + int(stats[lbl, cv2.CC_STAT_TOP])
                bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
                bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
                area = int(stats[lbl, cv2.CC_STAT_AREA])
                if not (0.85 * sp <= bw <= 1.75 * sp and 0.30 * sp <= bh <= 0.68 * sp):
                    continue
                aspect = bw / max(1.0, float(bh))
                if not (1.65 <= aspect <= 4.20):
                    continue
                fill = area / max(1.0, float(bw * bh))
                if fill < 0.78:
                    continue
                cx = float(x0 + centroids[lbl][0])
                cy = float(y0 + centroids[lbl][1])
                if cx < min_rest_x:
                    continue
                if any(abs(cx - bbar) <= 0.45 * sp for bbar in st.barlines_x):
                    continue
                if any(abs(cx - n.x) < 0.85 * sp and abs(cy - n.y) <= 1.25 * sp for n in ex_notes):
                    continue
                if is_whole:
                    cy0 = min(h, by + bh + max(1, int(round(0.10 * sp))))
                    cy1 = min(h, by + bh + max(2, int(round(0.85 * sp))))
                else:
                    cy0 = max(0, by - max(2, int(round(0.85 * sp))))
                    cy1 = max(0, by - max(1, int(round(0.10 * sp))))
                if cy1 > cy0:
                    clr = no_staff[cy0:cy1, max(0, bx):min(w, bx + bw)]
                    if clr.size > 0 and float(np.mean(clr > 0)) >= 0.05:
                        continue
                sy0 = max(0, by - int(round(0.5 * sp)))
                sy1 = min(h, by + bh + int(round(0.5 * sp)))
                s_patch = no_staff[sy0:sy1, max(0, bx - int(round(0.15 * sp))):min(w, bx + bw + int(round(0.15 * sp)))]
                if s_patch.size > 0 and float(np.max(np.mean(s_patch > 0, axis=0))) >= 0.85:
                    continue
                m_idx = sum(1 for bbar in st.barlines_x if cx > bbar)
                if is_whole and meas_counts.get(m_idx, 0) > 0:
                    continue
                conf = 0.84 if mode == "engraved" else (0.72 if mode == "camera" else 0.58)
                rests.append(
                    DetectedNote(
                        staff_index=st.index,
                        measure_index=m_idx,
                        x=round(cx, 1),
                        y=round(cy, 1),
                        pitch="r",
                        duration=dur,
                        filled=True,
                        has_stem=False,
                        confidence=conf,
                        diatonic_offset=0,
                        dotted=False,
                        beamed=False,
                    )
                )
    return rests

def detect_note_accidental(
    no_staff: np.ndarray,
    st: StaffInfo,
    note: DetectedNote,
    prev_note_x: Optional[float] = None,
    mode: str = "engraved",
) -> Optional[str]:
    """Detect a '#', 'b', or 'n' (natural) accidental immediately left of a notehead."""
    if mode == "handwritten" or note.pitch == "r":
        return None
    h, w = no_staff.shape
    sp = st.staff_space
    prev_bar_x = max((bx for bx in st.barlines_x if bx < note.x), default=st.x_start)
    x0 = max(0, int(round(prev_bar_x + 0.20 * sp)), int(round(note.x - 2.35 * sp)))
    if prev_note_x is not None:
        x0 = max(x0, int(round(prev_note_x + 0.65 * sp)))
    x1 = min(w, int(round(note.x - 0.68 * sp)))
    y0 = max(0, int(round(note.y - 1.65 * sp)))
    y1 = min(h, int(round(note.y + 1.65 * sp)))
    if x1 - x0 < int(round(0.38 * sp)) or y1 - y0 < int(round(1.2 * sp)):
        return None
    patch = cv2.dilate(no_staff[y0:y1, x0:x1], np.ones((3, 1), dtype=np.uint8), iterations=1)
    num, _, stats, centroids = cv2.connectedComponentsWithStats(patch, connectivity=8)
    best: Optional[Tuple[float, str]] = None
    thin_legs: List[Tuple[int, int, int]] = []
    for lbl in range(1, num):
        bx = int(stats[lbl, cv2.CC_STAT_LEFT])
        by = int(stats[lbl, cv2.CC_STAT_TOP])
        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        cy = float(y0 + centroids[lbl][1])
        if abs(cy - note.y) > 0.85 * sp:
            continue
        if 2 <= bw <= sp * 0.36 and 1.45 * sp <= bh <= 3.15 * sp and area >= max(10, int(bh * 1.5)):
            thin_legs.append((bx, by, bh))
            continue
        if not (0.38 * sp <= bw <= 1.25 * sp and 1.45 * sp <= bh <= 3.15 * sp):
            continue
        fill = area / max(1.0, float(bw * bh))
        if not (0.18 <= fill <= 0.60):
            continue
        comp = patch[by : by + bh, bx : bx + bw] > 0
        mid_y = max(1, bh // 2)
        top_ink = int(np.sum(comp[:mid_y, :]))
        bot_ink = int(np.sum(comp[mid_y:, :]))
        comp_u8 = (comp.astype(np.uint8) * 255)
        cnts, hier = cv2.findContours(comp_u8, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
        lower_hole = False
        mid_hole = False
        if hier is not None:
            for ci_k, c_k in enumerate(cnts):
                if hier[0][ci_k][3] >= 0 and cv2.contourArea(c_k) >= 3.0:
                    _, hy, _, hh = cv2.boundingRect(c_k)
                    h_cy = hy + 0.5 * hh
                    if h_cy >= 0.58 * bh:
                        lower_hole = True
                    if 0.25 * bh <= h_cy <= 0.75 * bh:
                        mid_hole = True
        left_cov = float(np.max(np.mean(comp[:, : max(1, int(bw * 0.35))], axis=0)))
        right_cov = float(np.max(np.mean(comp[:, max(0, int(bw * 0.65)) :], axis=0)))
        l_cols = comp[:, : max(1, int(bw * 0.35))]
        r_cols = comp[:, max(0, int(bw * 0.65)) :]
        l_top = bool(np.any(l_cols[: max(1, int(bh * 0.15)), :]))
        l_bot = bool(np.any(l_cols[int(bh * 0.85) :, :]))
        r_top = bool(np.any(r_cols[: max(1, int(bh * 0.15)), :]))
        r_bot = bool(np.any(r_cols[int(bh * 0.85) :, :]))
        kind: Optional[str] = None
        if bw <= 0.98 * sp and left_cov >= 0.70 and (
            (lower_hole and bot_ink > top_ink * 1.25)
            or (right_cov < 0.55 and bot_ink >= top_ink * 1.85 and l_top and l_bot and not r_top)
        ):
            kind = "b"
        elif bw <= 0.95 * sp and mid_hole and l_top and not l_bot and not r_top and r_bot:
            kind = "n"
        elif left_cov >= 0.58 and right_cov >= 0.58 and 0.60 <= (bot_ink / max(1, top_ink)) <= 1.55:
            kind = "#"
        if kind is not None:
            dist = abs(cy - note.y)
            if best is None or dist < best[0]:
                best = (dist, kind)
    if best is not None:
        return best[1]
    if len(thin_legs) >= 2:
        thin_legs.sort(key=lambda t: t[0])
        for i_l in range(len(thin_legs) - 1):
            lx0, ly0, _ = thin_legs[i_l]
            lx1, ly1, _ = thin_legs[i_l + 1]
            if 0.14 * sp <= (lx1 - lx0) <= 0.62 * sp and abs(ly1 - ly0) <= 0.55 * sp:
                return "#"
    return None

