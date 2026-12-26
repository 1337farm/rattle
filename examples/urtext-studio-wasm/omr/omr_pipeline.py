#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""
Urtext Studio Optical Music Recognition (OMR) v10 Pipeline.

Supports three distinct input profiles:
  - engraved    : Crisp PDF rasterizations / digital sheet music exports
  - camera      : Smartphone/camera photos (uneven lighting, shadows, skew)
  - handwritten : Hand-drawn staves & notes (wavy baselines, pencil contrast)

Outputs:
  1. Valid Urtext Studio DSL (.urtext)
  2. Structured JSON report (staves, skew, measures, notes, confidence, warnings)
  3. Optional visual QA debug overlay PNG (detected staves, barlines, noteheads)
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
    import pytesseract  # type: ignore
except ImportError:
    pytesseract = None

try:
    from omr_stage0 import canonicalize_stage0 as _canonicalize_stage0
except ImportError:
    _canonicalize_stage0 = None

try:
    from tier2a_model import resolve_c_clef_line as _resolve_c_clef_line
except ImportError:
    _resolve_c_clef_line = None


# Diatonic step tables (C0 = 0 .. B8 = 62)
_STEP_NAMES = ["C", "D", "E", "F", "G", "A", "B"]

# Bottom staff line (line 0) diatonic index for each clef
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


@dataclass
class DetectedSlur:
    staff_index: int
    start_measure: int
    start_note: int
    end_measure: int
    end_note: int
    side: str
    nesting_depth: int
    confidence: float


@dataclass
class DetectedArticulation:
    staff_index: int
    measure_index: int
    note_index: int
    kind: str
    side: str
    confidence: float


@dataclass
class DetectedHairpin:
    staff_index: int
    start_measure: int
    start_note: int
    end_measure: int
    end_note: int
    kind: str
    confidence: float


@dataclass
class DetectedOrnament:
    staff_index: int
    measure_index: int
    note_index: int
    kind: str
    end_measure: Optional[int] = None
    end_note: Optional[int] = None
    confidence: float = 0.0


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



_SHARPS_TO_KEY = {0: "C", 1: "G", 2: "D", 3: "A", 4: "E", 5: "B", 6: "F#", 7: "C#"}

_FLATS_TO_KEY = {0: "C", 1: "F", 2: "Bb", 3: "Eb", 4: "Ab", 5: "Db", 6: "Gb", 7: "Cb"}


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



_OMR_VERSION = "v17"
_VALID_METERS = {"2/4", "3/4", "4/4", "5/4", "7/4", "2/2", "3/2", "3/8", "5/8", "6/8", "7/8", "9/8", "12/8", "C", "C/"}


def _ocr_single_digit(patch_bin_inv: np.ndarray) -> str:
    """OCR a single digit from an inverted binary crop using Tesseract psm 10."""
    if pytesseract is None or patch_bin_inv.size == 0:
        return ""
    ys, xs = np.where(patch_bin_inv > 0)
    if len(xs) < 6:
        return ""
    x0, x1 = int(xs.min()), int(xs.max()) + 1
    y0, y1 = int(ys.min()), int(ys.max()) + 1
    tight_inv = patch_bin_inv[y0:y1, x0:x1]

    def _run(crop_inv: np.ndarray) -> str:
        padded = cv2.copyMakeBorder(255 - crop_inv, 18, 18, 18, 18, cv2.BORDER_CONSTANT, value=255)
        try:
            raw = pytesseract.image_to_string(
                padded,
                config="--psm 10 -c tessedit_char_whitelist=0123456789",
            ).strip()
            digits = "".join(ch for ch in raw if ch.isdigit())
            return digits[:2] if digits else ""
        except Exception:
            return ""

    # Upscale small digits (e.g. dense multi-staff full scores) so Tesseract sees crisp glyph strokes
    if tight_inv.shape[0] < 36:
        up = cv2.resize(tight_inv, (0, 0), fx=3, fy=3, interpolation=cv2.INTER_CUBIC)
        _, up_bin = cv2.threshold(up, 127, 255, cv2.THRESH_BINARY)
        res = _run(up_bin)
        if res:
            return res
    res = _run(tight_inv)
    if res:
        return res
    # Retry after tiny morphological close to mend staff-line removal gaps on camera photos
    closed = cv2.morphologyEx(tight_inv, cv2.MORPH_CLOSE, np.ones((3, 3), dtype=np.uint8))
    up2 = cv2.resize(closed, (0, 0), fx=2, fy=2, interpolation=cv2.INTER_CUBIC)
    _, up2_bin = cv2.threshold(up2, 127, 255, cv2.THRESH_BINARY)
    return _run(up2_bin)


def detect_time_signature(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    bin_inv: Optional[np.ndarray] = None,
    warnings: Optional[List[str]] = None,
) -> Tuple[str, Optional[float]]:
    """
    Detect time signature (e.g. '3/4', '4/4', '6/8') on Staff 0 via Tesseract.
    Returns (meter_str, center_x_or_None).
    """
    if not staves:
        return "4/4", None
    st = staves[0]
    sp = st.staff_space
    h, w = no_staff.shape
    y0 = max(0, int(round(st.y_lines[0] - 0.15 * sp)))
    y_mid = int(round(st.y_lines[2]))
    y1 = min(h, int(round(st.y_lines[-1] + 0.15 * sp)))
    opening_x = _find_staff_opening_x(no_staff, st)
    x0 = max(0, int(round(opening_x + 3.2 * sp)))
    first_bar = st.barlines_x[0] if st.barlines_x else w
    x1 = min(w, int(round(min(first_bar - 0.5 * sp, opening_x + 12.5 * sp))))
    if x1 <= x0 or y1 <= y0:
        return "4/4", None

    # Locate tall stacked-digit column clusters before measure 1 content (v14 gap-bridging)
    band = no_staff[y0:y1, x0:x1]
    col_sum = np.sum(band > 0, axis=0)
    active = col_sum > max(2, int(sp * 0.25))
    padded = np.concatenate(([False], active, [False]))
    diffs = np.diff(padded.astype(np.int8))
    starts = np.where(diffs == 1)[0]
    ends = np.where(diffs == -1)[0]
    max_gap = max(2, int(sp * 0.12))
    merged_runs: List[Tuple[int, int]] = []
    for s, e in zip(starts, ends):
        if merged_runs and (s - merged_runs[-1][1]) <= max_gap and (e - merged_runs[-1][0]) <= sp * 2.2:
            merged_runs[-1] = (merged_runs[-1][0], e)
        else:
            merged_runs.append((s, e))
    cands = []
    for s, e in merged_runs:
        cw = e - s
        if sp * 0.45 <= cw <= sp * 2.2:
            sub = band[:, s:e]
            top_ink = int(np.sum(sub[: max(1, y_mid - y0), :] > 0))
            bot_ink = int(np.sum(sub[max(1, y_mid - y0) :, :] > 0))
            if top_ink > sp * 1.2 and bot_ink > sp * 1.2:
                cands.append((x0 + s, x0 + e, top_ink + bot_ink))
    if not cands:
        return "4/4", None
    pad_x = max(2, int(sp * 0.15))
    last_meter = ""
    for tx0, tx1, _ in cands:
        px0, px1 = max(0, tx0 - pad_x), min(w, tx1 + pad_x)
        # v14 projection-valley vertical split between numerator and denominator
        vy0 = max(y0 + 1, int(round(st.y_lines[2] - 0.25 * sp)))
        vy1 = min(y1 - 1, int(round(st.y_lines[2] + 0.25 * sp)))
        row_sums = np.sum(no_staff[vy0:vy1, px0:px1] > 0, axis=1)
        split_y = vy0 + int(np.argmin(row_sums)) if row_sums.size else y_mid
        ym_bot = min(y1 - 1, split_y + 1)
        top_ns = no_staff[y0:split_y, px0:px1]
        bot_ns = no_staff[ym_bot:y1, px0:px1]
        num = _ocr_single_digit(top_ns)
        den = _ocr_single_digit(bot_ns)
        meter = f"{num}/{den}"
        last_meter = meter
        cand_cx = 0.5 * (tx0 + tx1)
        if meter in _VALID_METERS:
            return meter, cand_cx
        num_bi = ""
        den_bi = ""
        top_bi = None
        bot_bi = None
        if bin_inv is not None:
            top_bi = bin_inv[y0:split_y, px0:px1]
            bot_bi = bin_inv[ym_bot:y1, px0:px1]
            num_bi = _ocr_single_digit(top_bi)
            den_bi = _ocr_single_digit(bot_bi)
            for cand in (f"{num_bi}/{den_bi}", f"{num_bi}/{den}", f"{num}/{den_bi}"):
                if cand in _VALID_METERS:
                    return cand, cand_cx
        # v14 topological digit hole-count fallback on bin_inv first (staff-intact loops)
        def _topo_holes(patch_u8: np.ndarray, is_bi: bool = False) -> int:
            ys_t, xs_t = np.where(patch_u8 > 0)
            if len(xs_t) < 6:
                return -1
            crop_t = patch_u8[int(ys_t.min()) : int(ys_t.max()) + 1, int(xs_t.min()) : int(xs_t.max()) + 1]
            scale = 2 if crop_t.shape[0] < 28 else 1
            if scale == 2:
                crop_t = cv2.resize(crop_t, (0, 0), fx=2, fy=2, interpolation=cv2.INTER_NEAREST)
            ch_t, cw_t = crop_t.shape
            padded_t = cv2.copyMakeBorder(crop_t, 4, 4, 4, 4, cv2.BORDER_CONSTANT, value=0)
            cnts_t, hier_t = cv2.findContours(padded_t, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
            if hier_t is None:
                return 0
            count = 0
            for ci_t, ck_t in enumerate(cnts_t):
                if hier_t[0][ci_t][3] < 0:
                    continue
                area_t = cv2.contourArea(ck_t)
                if area_t < 4.0:
                    continue
                if is_bi:
                    bx_t, by_t, bw_t, bh_t = cv2.boundingRect(ck_t)
                    if bh_t < max(3.0, sp * 0.22 * scale):
                        continue
                    if bx_t <= 4 or (bx_t + bw_t) >= (cw_t + 3):
                        continue
                count += 1
            return count

        h_top = _topo_holes(top_bi, is_bi=True) if top_bi is not None else _topo_holes(top_ns)
        h_bot = _topo_holes(bot_bi, is_bi=True) if bot_bi is not None else _topo_holes(bot_ns)
        if h_top < 0:
            h_top = _topo_holes(top_ns)
        if h_bot < 0:
            h_bot = _topo_holes(bot_ns)
        eff_num = num_bi or num
        eff_den = den_bi or den
        t_num = eff_num if eff_num else ("6" if h_top == 1 else ("8" if h_top == 2 else ""))
        t_den = "8" if (eff_den in ("", "3") and h_bot >= 2) else (eff_den if eff_den else ("6" if h_bot == 1 else ""))
        t_meter = f"{t_num}/{t_den}"
        if t_meter in _VALID_METERS:
            return t_meter, cand_cx
    if warnings is not None:
        warnings.append(f"Detected meter '{last_meter}' invalid/unrecognized; defaulted to 4/4.")
    # v14: return None instead of a rejected candidate's x so measure 0's downbeat is never clipped
    return "4/4", None


def _detect_key_signature_single_staff(no_staff: np.ndarray, st: StaffInfo, time_sig_x: Optional[float], warnings: Optional[List[str]] = None) -> str:
    """Count sharp (#) or flat (b) symbols in one staff preamble between clef and time signature."""
    sp = st.staff_space
    h, w = no_staff.shape
    y0 = max(0, int(round(st.y_lines[0] - 0.9 * sp)))
    y1 = min(h, int(round(st.y_lines[-1] + 0.9 * sp)))
    opening_x = _find_staff_opening_x(no_staff, st)
    x0_lo = max(0, int(round(opening_x + 2.0 * sp)))
    x0_hi = min(w, int(round(opening_x + 3.0 * sp)))
    x0 = int(round(opening_x + 2.8 * sp))
    if x0_hi > x0_lo + 2:
        col_ink = np.sum(no_staff[y0:y1, x0_lo:x0_hi] > 0, axis=0)
        empty_cols = np.where(col_ink == 0)[0]
        if len(empty_cols) > 0:
            x0 = x0_lo + int(empty_cols[0])
    x1 = int(round(time_sig_x - 0.55 * sp)) if time_sig_x else int(round(opening_x + 6.0 * sp))
    x1 = min(w, max(x0, x1))
    if x1 <= x0 + int(sp * 0.4):
        if warnings is not None:
            warnings.append("Key signature preamble crop too narrow; defaulted to C.")
        return "C"
    # Vertical-only dilation preserves spacing between adjacent sharps (e.g. F# and C# on engraved PDFs)
    patch = cv2.dilate(no_staff[y0:y1, x0:x1], np.ones((3, 1), dtype=np.uint8), iterations=1)
    num, _, stats, _ = cv2.connectedComponentsWithStats(patch, connectivity=8)
    sharps = 0
    flats = 0
    thin_legs: List[Tuple[int, int, int]] = []
    # v11: detect vertically stacked digit pairs (time signatures like 4/4, 6/8, 7/8)
    # so they are never miscounted as key-signature sharps/flats when time_sig_x is None.
    ts_digit_xs: List[float] = []
    if time_sig_x is None:
        mid_line_rel = int(round(st.y_lines[2] - y0))
        top_boxes: List[Tuple[float, int]] = []
        bot_boxes: List[Tuple[float, int]] = []
        for lbl_k in range(1, num):
            bx_k = int(stats[lbl_k, cv2.CC_STAT_LEFT])
            by_k = int(stats[lbl_k, cv2.CC_STAT_TOP])
            bw_k = int(stats[lbl_k, cv2.CC_STAT_WIDTH])
            bh_k = int(stats[lbl_k, cv2.CC_STAT_HEIGHT])
            if sp * 0.55 <= bw_k <= sp * 1.95 and sp * 1.1 <= bh_k <= sp * 2.35:
                cx_k = bx_k + 0.5 * bw_k
                cy_k = by_k + 0.5 * bh_k
                if cy_k < mid_line_rel:
                    top_boxes.append((cx_k, bw_k))
                else:
                    bot_boxes.append((cx_k, bw_k))
        for tcx, tbw in top_boxes:
            for bcx, bbw in bot_boxes:
                if abs(tcx - bcx) <= sp * 0.65:
                    ts_digit_xs.append(0.5 * (tcx + bcx))
    for lbl in range(1, num):
        bx = int(stats[lbl, cv2.CC_STAT_LEFT])
        by = int(stats[lbl, cv2.CC_STAT_TOP])
        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        if ts_digit_xs and any(bx + 0.5 * bw >= tx - sp * 0.8 for tx in ts_digit_xs):
            continue
        if sp * 0.48 <= bw <= sp * 1.45 and sp * 1.65 <= bh <= sp * 3.45:
            fill = area / max(1.0, float(bw * bh))
            max_fill = 0.76
            if 0.18 <= fill <= max_fill:
                comp = patch[by : by + bh, bx : bx + bw] > 0
                mid_y = max(1, bh // 2)
                top_ink = int(np.sum(comp[:mid_y, :]))
                bot_ink = int(np.sum(comp[mid_y:, :]))
                # Check for a closed interior loop (flat belly in lower half vs sharp central grid)
                comp_u8 = (comp.astype(np.uint8) * 255)
                c_cnts, c_hier = cv2.findContours(comp_u8, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
                has_lower_hole = False
                if c_hier is not None:
                    for ci_k, c_k in enumerate(c_cnts):
                        if c_hier[0][ci_k][3] >= 0:
                            _, hy, _, hh = cv2.boundingRect(c_k)
                            if (hy + 0.5 * hh) >= bh * 0.62 and cv2.contourArea(c_k) >= 3.0:
                                has_lower_hole = True
                                break
                if ((has_lower_hole and bot_ink > top_ink * 1.25) or bot_ink > top_ink * 1.48) and bw <= sp * 1.05:
                    flats += 1
                else:
                    sharps += 1
        elif 2 <= bw <= sp * 0.36 and sp * 1.65 <= bh <= sp * 3.45 and area >= max(10, int(bh * 1.5)):
            # Possible single vertical leg of a sharp (#) split by camera staff-line removal
            thin_legs.append((bx, by, bh))
    # Pair disconnected adjacent vertical sharp legs
    thin_legs.sort(key=lambda t: t[0])
    i_leg = 0
    while i_leg + 1 < len(thin_legs):
        lx0, ly0, lh0 = thin_legs[i_leg]
        lx1, ly1, lh1 = thin_legs[i_leg + 1]
        if 0.14 * sp <= (lx1 - lx0) <= 0.65 * sp and abs(ly1 - ly0) <= 0.65 * sp:
            sharps += 1
            i_leg += 2
        else:
            i_leg += 1
    if flats > sharps and flats > 0:
        if flats not in _FLATS_TO_KEY and warnings is not None:
            warnings.append(f"Detected {flats} flats (out of 1..7 range); defaulted key to C.")
        return _FLATS_TO_KEY.get(flats, "C")
    if sharps not in _SHARPS_TO_KEY and warnings is not None:
        warnings.append(f"Detected {sharps} sharps (out of 0..7 range); defaulted key to C.")
    return _SHARPS_TO_KEY.get(sharps, "C")


def detect_key_signature_auto(no_staff: np.ndarray, staves: List[StaffInfo], time_sig_x: Optional[float], warnings: Optional[List[str]] = None) -> str:
    """Detect score key signature via cross-staff preamble consensus.

    Each staff repeats the key signature after its clef; aggregating across all
    detected staves avoids single-staff shadow/bleed dropouts on camera photos
    while preserving exact single-staff behavior.
    """
    if not staves:
        return "C"
    if len(staves) == 1:
        return _detect_key_signature_single_staff(no_staff, staves[0], time_sig_x, warnings=warnings)

    st0_open = _find_staff_opening_x(no_staff, staves[0])
    ts_dx = (time_sig_x - st0_open) if time_sig_x is not None else None
    votes: dict[str, int] = {}
    first_key = "C"
    for idx, st in enumerate(staves):
        st_open = _find_staff_opening_x(no_staff, st)
        st_ts_x = (st_open + ts_dx) if (ts_dx is not None and idx < 4) else None
        k = _detect_key_signature_single_staff(no_staff, st, st_ts_x, warnings=warnings if idx == 0 else None)
        if idx == 0:
            first_key = k
        votes[k] = votes.get(k, 0) + 1

    # Majority consensus across staves; ties prefer the first staff's reading
    best_key = max(votes.items(), key=lambda kv: (kv[1], 1 if kv[0] == first_key else 0))[0]
    return best_key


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


def resolve_measure_accidentals(notes: List[DetectedNote], key_sig: str) -> None:
    """
    Propagate detected in-measure accidentals ('#', 'b', 'n') scoped strictly by
    (staff_index, measure_index, exact diatonic pitch incl. octave). Barlines reset state.
    Emits explicit 'Fn4' on the note bearing a natural glyph and bare 'F4' on subsequent
    same-measure notes without reprinting the natural.
    """
    by_sm: dict[Tuple[int, int], List[DetectedNote]] = {}
    for n in notes:
        if n.pitch == "r":
            continue
        by_sm.setdefault((n.staff_index, n.measure_index), []).append(n)
    for key in sorted(by_sm.keys()):
        active: dict[str, str] = {}
        m_notes = sorted(by_sm[key], key=lambda item: (item.x, item.y))
        for n in m_notes:
            raw = n.raw_diatonic_pitch or (
                f"{n.pitch[0]}{n.pitch[2:]}" if (len(n.pitch) >= 3 and n.pitch[1] in ("#", "b", "n")) else n.pitch
            )
            n.raw_diatonic_pitch = raw
            if len(raw) < 2:
                continue
            if n.accidental in ("#", "b", "n"):
                if n.accidental == "n":
                    cancels = (apply_key_signature(raw, key_sig) != raw) or (raw in active and active[raw] in ("#", "b"))
                    active[raw] = "n"
                    n.pitch = f"{raw[0]}n{raw[1:]}" if cancels else raw
                else:
                    active[raw] = n.accidental
                    n.pitch = f"{raw[0]}{n.accidental}{raw[1:]}"
            elif raw in active:
                eff = active[raw]
                n.pitch = f"{raw[0]}{eff}{raw[1:]}" if eff in ("#", "b") else raw
            else:
                n.pitch = apply_key_signature(raw, key_sig)


def detect_ties(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    mode: str = "engraved",
) -> List[dict]:
    """
    Detect same-pitch tie arcs ('~') between consecutive notes (including cross-barline).
    Returns relational anchor records with zero pixel coordinates in emitted DSL.
    If a tie crosses a barline, carries the tied pitch alteration onto the following note.
    """
    h, w = no_staff.shape
    stave_map = {st.index: st for st in staves}
    by_staff: dict[int, List[DetectedNote]] = {}
    for n in notes:
        if n.pitch != "r":
            by_staff.setdefault(n.staff_index, []).append(n)
    ties: List[dict] = []
    for si, s_notes in by_staff.items():
        st = stave_map.get(si)
        if st is None:
            continue
        sp = st.staff_space
        s_notes.sort(key=lambda item: (item.measure_index, item.x, item.y))
        for idx in range(len(s_notes) - 1):
            n1, n2 = s_notes[idx], s_notes[idx + 1]
            if not (0 <= n2.measure_index - n1.measure_index <= 1):
                continue
            dx = n2.x - n1.x
            max_dx = 12.5 * sp if n2.measure_index > n1.measure_index else 9.5 * sp
            if not (0.95 * sp <= dx <= max_dx):
                continue
            same_pitch = n1.pitch == n2.pitch
            cross_bar_raw = (
                n2.measure_index == n1.measure_index + 1
                and n1.raw_diatonic_pitch
                and n1.raw_diatonic_pitch == n2.raw_diatonic_pitch
                and n2.accidental is None
            )
            if not (same_pitch or cross_bar_raw):
                continue
            avg_y = 0.5 * (n1.y + n2.y)
            x0 = max(0, int(round(n1.x + 0.15 * sp)))
            x1 = min(w, int(round(n2.x - 0.15 * sp)))
            if x1 - x0 < max(5, int(round(0.6 * sp))):
                continue
            matched = False
            for is_below in (True, False):
                if is_below:
                    y0 = max(0, int(round(avg_y + 0.35 * sp)))
                    y1 = min(h, int(round(avg_y + 2.2 * sp)))
                else:
                    y0 = max(0, int(round(avg_y - 2.2 * sp)))
                    y1 = min(h, int(round(avg_y - 0.35 * sp)))
                if y1 <= y0 + 2:
                    continue
                roi = no_staff[y0:y1, x0:x1]
                bins = 5
                edges = np.linspace(0, roi.shape[1], bins + 1).astype(int)
                cys: List[Optional[float]] = []
                max_thick = 0.0
                for b in range(bins):
                    sl = roi[:, edges[b] : edges[b + 1]]
                    if sl.size == 0:
                        cys.append(None)
                        continue
                    ys = np.where(sl > 0)[0]
                    if len(ys) < 1:
                        cys.append(None)
                        continue
                    col_counts = np.sum(sl > 0, axis=0)
                    max_thick = max(max_thick, float(np.median(col_counts[col_counts > 0])))
                    cys.append(float(np.median(ys)))
                if sum(1 for v in cys if v is not None) < 4:
                    continue
                if max_thick > 0.32 * sp:
                    continue
                if cys[0] is None or cys[-1] is None or cys[2] is None:
                    continue
                if is_below:
                    sag = cys[2] - max(cys[0], cys[-1])
                else:
                    sag = min(cys[0], cys[-1]) - cys[2]
                if 0.12 * sp <= sag <= 1.25 * sp:
                    matched = True
                    break
            if matched:
                n1.tie_out = True
                if cross_bar_raw and not same_pitch:
                    n2.pitch = n1.pitch
                ties.append({
                    "staff_index": si,
                    "measure_index": n1.measure_index,
                    "target_measure_index": n2.measure_index,
                    "pitch": n1.pitch,
                    "cross_barline": n2.measure_index > n1.measure_index,
                })
    return ties



def _normalize_dynamic_ocr(raw: str) -> str:
    """Normalize OCR-confused italic/serif dynamic & expression tokens."""
    t = re.sub(r"\s+", "", (raw or "").strip().lower())
    if re.fullmatch(r"[pρ]{3,}", t):
        return "ppp"
    if re.fullmatch(r"[pρ]{2}", t):
        return "pp"
    if re.fullmatch(r"[pρ]", t):
        return "p"
    if re.fullmatch(r"[mηrn][pρ]", t):
        return "mp"
    if re.fullmatch(r"[mηrn][fƒ∫t]", t):
        return "mf"
    if re.fullmatch(r"[fƒ∫]{3,}", t):
        return "fff"
    if re.fullmatch(r"[fƒ∫]{2}", t):
        return "ff"
    if re.fullmatch(r"[fƒ∫]", t):
        return "f"
    if re.fullmatch(r"(?:sfz|sƒz|5fz|sf2|sf)", t):
        return "sfz"
    if re.fullmatch(r"(?:fp|ƒp|fρ)", t):
        return "fp"
    if re.fullmatch(r"(?:rfz|rƒz)", t):
        return "rfz"
    if re.fullmatch(r"cresc(?:\.|endo)?", t):
        return "@cresc"
    if re.fullmatch(r"(?:dim|decresc)(?:\.|endo)?", t):
        return "@dim"
    if re.fullmatch(r"rit(?:\.|ard\.?)?", t):
        return "@rit"
    if re.fullmatch(r"rall(?:\.|ent\.?)?", t):
        return "@rall"
    if re.fullmatch(r"accel(?:\.|er\.?)?", t):
        return "@accel"
    if re.fullmatch(r"espress(?:\.|ivo)?", t):
        return "@espress"
    return t


_PIXEL_LEAK_RE = re.compile(r"(?:\b\d+(?:\.\d+)?\s*px\b|\bbbox\b|\b[xy]=\d|\bc[xy]=|\bcoord(?:s)?\b)", re.IGNORECASE)


_META_LINE_RE = re.compile(r"^(?:title|subtitle|composer|parts|tempotext):", re.IGNORECASE)


def _assert_no_pixel_coords_in_dsl(dsl: str) -> None:
    """Enforce relational-anchor invariant: zero pixel coordinates in emitted DSL."""
    for line in (dsl or "").splitlines():
        if _META_LINE_RE.match(line.strip()):
            continue
        m = _PIXEL_LEAK_RE.search(line)
        if m:
            raise ValueError(f"Pixel/coordinate leak detected in emitted DSL: {m.group(0)!r}")


def _staff_note_index_map(notes: List[DetectedNote]) -> dict[int, List[Tuple[int, int, DetectedNote]]]:
    """Return sorted (measure_index, event_idx_in_measure, note) per staff including rests."""
    by_staff: dict[int, List[DetectedNote]] = {}
    for n in notes:
        by_staff.setdefault(n.staff_index, []).append(n)
    out: dict[int, List[Tuple[int, int, DetectedNote]]] = {}
    for si, s_notes in by_staff.items():
        s_notes.sort(key=lambda item: (item.measure_index, item.x, item.y))
        m_counts: dict[int, int] = {}
        mapped: List[Tuple[int, int, DetectedNote]] = []
        for n in s_notes:
            ni = m_counts.get(n.measure_index, 0)
            m_counts[n.measure_index] = ni + 1
            mapped.append((n.measure_index, ni, n))
        out[si] = mapped
    return out


def detect_slurs(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    mode: str = "engraved",
    existing_ties: Optional[List[dict]] = None,
) -> List[DetectedSlur]:
    """
    Detect multi-pitch curved phrase slurs using quadratic contour fitting.
    Excludes same-pitch adjacent pairs already matched by detect_ties.
    Returns relational anchor records only (zero pixel coordinates).
    """
    h, w = no_staff.shape
    note_map = _staff_note_index_map(notes)
    tie_keys = set()
    for t in (existing_ties or []):
        tie_keys.add((t.get("staff_index"), t.get("measure_index"), t.get("target_measure_index"), t.get("pitch")))
    slurs: List[DetectedSlur] = []
    min_span_mul = 2.2 if mode == "engraved" else 2.0
    max_resid_mul = 0.22 if mode == "engraved" else (0.32 if mode == "camera" else 0.42)
    footer_y = (staves[-1].y_lines[-1] + 5.2 * staves[-1].staff_space) if staves else h

    for st in staves:
        indexed = note_map.get(st.index, [])
        if len(indexed) < 2:
            continue
        sp = st.staff_space
        y0 = max(0, int(round(st.y_lines[0] - 4.2 * sp)))
        y1 = min(int(footer_y), int(round(st.y_lines[-1] + 4.2 * sp)))
        x0 = max(0, st.x_start)
        x1 = min(w, st.x_end + 1)
        if y1 <= y0 + 4 or x1 <= x0 + 8:
            continue
        roi = no_staff[y0:y1, x0:x1].copy()
        # Mask noteheads and vertical barlines so phrase arcs isolate cleanly
        for _, _, n in indexed:
            cv2.circle(roi, (int(round(n.x - x0)), int(round(n.y - y0))), max(3, int(round(0.55 * sp))), 0, -1)
        for bx in st.barlines_x:
            bxl = int(round(bx - x0 - 0.25 * sp))
            bxr = int(round(bx - x0 + 0.25 * sp)) + 1
            if bxr > 0 and bxl < roi.shape[1]:
                roi[:, max(0, bxl) : min(roi.shape[1], bxr)] = 0

        cnts, _ = cv2.findContours(roi, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
        raw_slurs: List[DetectedSlur] = []
        for c in cnts:
            bx, by, bw, bh = cv2.boundingRect(c)
            if bw < min_span_mul * sp or bw > 0.85 * (st.x_end - st.x_start):
                continue
            if bw / max(1.0, float(bh)) < 2.4:
                continue
            area = cv2.contourArea(c)
            if area / max(1.0, float(bw * bh)) > 0.28:
                continue
            pts = c.reshape(-1, 2)
            # Compute column-wise midline samples
            xs_u = np.unique(pts[:, 0])
            if len(xs_u) < 7:
                continue
            sample_idx = np.linspace(0, len(xs_u) - 1, min(15, len(xs_u))).astype(int)
            sx = xs_u[sample_idx].astype(np.float64)
            sy = np.array([float(np.mean(pts[pts[:, 0] == xv, 1])) for xv in sx], dtype=np.float64)
            coeffs = np.polyfit(sx, sy, 2)
            pred = np.polyval(coeffs, sx)
            resid = float(np.mean(np.abs(sy - pred)))
            if resid > max_resid_mul * sp:
                continue
            y_mid = float(np.polyval(coeffs, 0.5 * (sx[0] + sx[-1])))
            sag = abs(y_mid - 0.5 * (float(np.polyval(coeffs, sx[0])) + float(np.polyval(coeffs, sx[-1]))))
            if not (0.35 * sp <= sag <= 2.2 * sp):
                continue
            side = "above" if coeffs[0] > 0 else "below"
            ax0 = float(x0 + bx)
            ax1 = float(x0 + bx + bw)
            s_cand = min(indexed, key=lambda it: abs(it[2].x - ax0))
            e_cand = min(indexed, key=lambda it: abs(it[2].x - ax1))
            if abs(s_cand[2].x - ax0) > 1.35 * sp or abs(e_cand[2].x - ax1) > 1.35 * sp:
                continue
            if (e_cand[0], e_cand[1]) <= (s_cand[0], s_cand[1]):
                continue
            # Exclude same-pitch adjacent tie pairs
            if (st.index, s_cand[0], e_cand[0], s_cand[2].pitch) in tie_keys:
                continue
            if s_cand[2].pitch == e_cand[2].pitch and e_cand[0] == s_cand[0] and e_cand[1] == s_cand[1] + 1 and sag < 0.90 * sp:
                continue
            conf = max(0.55, min(0.96, 1.0 - resid / max(1e-3, sp)))
            raw_slurs.append(DetectedSlur(
                staff_index=st.index,
                start_measure=s_cand[0],
                start_note=s_cand[1],
                end_measure=e_cand[0],
                end_note=e_cand[1],
                side=side,
                nesting_depth=0,
                confidence=round(conf, 2),
            ))
        # Assign nesting depth
        for i_s, cur in enumerate(raw_slurs):
            depth = 0
            for j_s, oth in enumerate(raw_slurs):
                if i_s == j_s:
                    continue
                if (oth.start_measure, oth.start_note) <= (cur.start_measure, cur.start_note) and (oth.end_measure, oth.end_note) >= (cur.end_measure, cur.end_note):
                    if (oth.start_measure, oth.start_note) != (cur.start_measure, cur.start_note) or (oth.end_measure, oth.end_note) != (cur.end_measure, cur.end_note):
                        depth += 1
            cur.nesting_depth = depth
        slurs.extend(raw_slurs)
    return slurs


def detect_articulations(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    mode: str = "engraved",
) -> List[DetectedArticulation]:
    """Detect staccato, tenuto, accent (>), marcato (^), and fermata marks anchored to notes."""
    h, w = no_staff.shape
    note_map = _staff_note_index_map(notes)
    max_per_note = 1 if mode == "handwritten" else 2
    footer_y = (staves[-1].y_lines[-1] + 5.2 * staves[-1].staff_space) if staves else h
    arts: List[DetectedArticulation] = []

    for st in staves:
        sp = st.staff_space
        for mi, ni, n in note_map.get(st.index, []):
            cx, cy = n.x, n.y
            found: List[DetectedArticulation] = []
            bands = [
                ("above", max(0, int(round(min(st.y_lines[0] - 2.0 * sp, cy - 2.4 * sp)))), max(0, int(round(min(st.y_lines[0] - 0.2 * sp, cy - 0.75 * sp))))),
                ("below", min(int(footer_y), int(round(max(st.y_lines[-1] + 0.2 * sp, cy + 0.75 * sp)))), min(int(footer_y), int(round(max(st.y_lines[-1] + 2.0 * sp, cy + 2.4 * sp))))),
            ]
            x0 = max(0, int(round(cx - 1.25 * sp)))
            x1 = min(w, int(round(cx + 1.25 * sp)))
            for side, y0, y1 in bands:
                if y1 <= y0 + 2 or x1 <= x0 + 2:
                    continue
                patch = no_staff[y0:y1, x0:x1]
                num, _, stats, cents = cv2.connectedComponentsWithStats(patch, connectivity=8)
                for lbl in range(1, num):
                    bx = int(stats[lbl, cv2.CC_STAT_LEFT])
                    by = int(stats[lbl, cv2.CC_STAT_TOP])
                    bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
                    bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
                    area = int(stats[lbl, cv2.CC_STAT_AREA])
                    if area < 4:
                        continue
                    # v15: reject patch-border-clipped fragments (tempo/dynamic text edges)
                    if (by == 0 and y0 > 0) or (by + bh >= patch.shape[0] and y1 < int(footer_y)):
                        continue
                    fill = area / max(1.0, float(bw * bh))
                    aspect = bw / max(1.0, float(bh))
                    ccx = x0 + float(cents[lbl][0])
                    if abs(ccx - cx) > 0.65 * sp:
                        continue
                    comp = patch[by : by + bh, bx : bx + bw] > 0
                    mid_x = max(1, bw // 2)
                    mid_y = max(1, bh // 2)
                    left_ink = int(np.sum(comp[:, :mid_x]))
                    right_ink = int(np.sum(comp[:, mid_x:]))
                    top_ink = int(np.sum(comp[:mid_y, :]))
                    bot_ink = int(np.sum(comp[mid_y:, :]))
                    kind: Optional[str] = None
                    conf = 0.0
                    # Staccato dot
                    if 0.16 * sp <= bw <= 0.50 * sp and 0.16 * sp <= bh <= 0.50 * sp and 0.60 <= aspect <= 1.65 and fill >= 0.48 and abs(ccx - cx) <= 0.45 * sp:
                        kind, conf = "stac", 0.86
                    # Tenuto bar (reject stacked '=' bar twins from tempo markings)
                    elif 0.68 * sp <= bw <= 1.45 * sp and 0.08 * sp <= bh <= 0.36 * sp and aspect >= 3.0 and fill >= 0.62:
                        cy_cc = float(cents[lbl][1])
                        is_eq_twin = False
                        for olbl in range(1, num):
                            if olbl == lbl:
                                continue
                            obw = int(stats[olbl, cv2.CC_STAT_WIDTH])
                            obh = int(stats[olbl, cv2.CC_STAT_HEIGHT])
                            ocy = float(cents[olbl][1])
                            if (
                                abs(obw - bw) <= 0.25 * max(bw, obw)
                                and abs(obh - bh) <= max(1.5, 0.15 * sp)
                                and (0.15 * sp <= abs(ocy - cy_cc) <= 0.55 * sp)
                            ):
                                is_eq_twin = True
                                break
                        if not is_eq_twin:
                            kind, conf = "ten", 0.84
                    # Accent (>)
                    elif 0.72 * sp <= bw <= 1.65 * sp and 0.40 * sp <= bh <= 1.05 * sp and 1.15 <= aspect <= 2.65 and 0.16 <= fill <= 0.55 and left_ink >= right_ink * 1.2:
                        kind, conf = "acc", 0.82
                    # Marcato (^)
                    elif 0.48 * sp <= bw <= 1.18 * sp and 0.55 * sp <= bh <= 1.32 * sp and 0.58 <= aspect <= 1.38 and 0.16 <= fill <= 0.55 and bot_ink >= top_ink * 1.3:
                        kind, conf = "marc", 0.82
                    # Fermata (arch + tucked dot inside bbox)
                    elif side == "above" and 1.10 * sp <= bw <= 2.45 * sp and 0.55 * sp <= bh <= 1.40 * sp and 1.40 <= aspect <= 2.75:
                        sub_num, _, _, _ = cv2.connectedComponentsWithStats(comp.astype(np.uint8) * 255, connectivity=8)
                        if sub_num - 1 >= 2 and top_ink >= bot_ink:
                            kind, conf = "ferm", 0.80
                    if kind and len(found) < max_per_note and all(a.kind != kind for a in found):
                        found.append(DetectedArticulation(
                            staff_index=st.index,
                            measure_index=mi,
                            note_index=ni,
                            kind=kind,
                            side=side,
                            confidence=conf,
                        ))
            # v16: accent-only fallback pass inside staff bands when outer bands missed '>'
            if len(found) < max_per_note and all(a.kind != "acc" for a in found):
                acc_bands = [
                    ("above", max(0, int(round(cy - 2.4 * sp))), max(0, int(round(cy - 0.65 * sp)))),
                    ("below", min(int(footer_y), int(round(cy + 0.65 * sp))), min(int(footer_y), int(round(cy + 2.4 * sp)))),
                ]
                for side, y0, y1 in acc_bands:
                    if len(found) >= max_per_note or any(a.kind == "acc" for a in found):
                        break
                    if y1 <= y0 + 2 or x1 <= x0 + 2:
                        continue
                    patch = no_staff[y0:y1, x0:x1]
                    num, _, stats, cents = cv2.connectedComponentsWithStats(patch, connectivity=8)
                    for lbl in range(1, num):
                        bx = int(stats[lbl, cv2.CC_STAT_LEFT])
                        by = int(stats[lbl, cv2.CC_STAT_TOP])
                        bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
                        bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
                        area = int(stats[lbl, cv2.CC_STAT_AREA])
                        if area < 4:
                            continue
                        if (by == 0 and y0 > 0) or (by + bh >= patch.shape[0] and y1 < int(footer_y)):
                            continue
                        fill = area / max(1.0, float(bw * bh))
                        aspect = bw / max(1.0, float(bh))
                        ccx = x0 + float(cents[lbl][0])
                        if abs(ccx - cx) > 0.45 * sp:
                            continue
                        comp = patch[by : by + bh, bx : bx + bw] > 0
                        mid_x = max(1, bw // 2)
                        left_ink = int(np.sum(comp[:, :mid_x]))
                        right_ink = int(np.sum(comp[:, mid_x:]))
                        if 0.72 * sp <= bw <= 1.65 * sp and 0.40 * sp <= bh <= 1.05 * sp and 1.15 <= aspect <= 2.65 and 0.16 <= fill <= 0.55 and left_ink >= right_ink * 1.2:
                            found.append(DetectedArticulation(
                                staff_index=st.index,
                                measure_index=mi,
                                note_index=ni,
                                kind="acc",
                                side=side,
                                confidence=0.82,
                            ))
                            break
            arts.extend(found)
    return arts


def detect_hairpins(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    mode: str = "engraved",
) -> List[DetectedHairpin]:
    """Detect crescendo (<) and diminuendo (>) wedges below staves using paired Hough segments."""
    h, w = no_staff.shape
    note_map = _staff_note_index_map(notes)
    footer_y = (staves[-1].y_lines[-1] + 5.2 * staves[-1].staff_space) if staves else h
    hairpins: List[DetectedHairpin] = []

    for idx_st, st in enumerate(staves):
        indexed = note_map.get(st.index, [])
        if not indexed:
            continue
        sp = st.staff_space
        y0 = max(0, int(round(st.y_lines[-1] + 0.9 * sp)))
        y_cap = int(footer_y)
        if idx_st + 1 < len(staves):
            y_cap = min(y_cap, int(round(staves[idx_st + 1].y_lines[0] - 0.9 * sp)))
        y1 = min(y_cap, int(round(st.y_lines[-1] + 5.0 * sp)))
        x0 = max(0, st.x_start)
        x1 = min(w, st.x_end + 1)
        if y1 <= y0 + 6 or x1 <= x0 + int(3.2 * sp):
            continue
        roi = no_staff[y0:y1, x0:x1]
        lines = cv2.HoughLinesP(
            roi,
            rho=1,
            theta=np.pi / 180.0,
            threshold=max(18, int(round(2.2 * sp))),
            minLineLength=max(24, int(round(2.6 * sp))),
            maxLineGap=max(4, int(round(0.45 * sp))),
        )
        if lines is None:
            continue
        pos_segs: List[Tuple[float, float, float, float, float]] = []
        neg_segs: List[Tuple[float, float, float, float, float]] = []
        for ln in lines[:, 0, :]:
            lx0, ly0, lx1, ly1 = int(ln[0]), int(ln[1]), int(ln[2]), int(ln[3])
            if lx1 < lx0:
                lx0, ly0, lx1, ly1 = lx1, ly1, lx0, ly0
            dx = float(lx1 - lx0)
            dy = float(ly1 - ly0)
            if dx < 2.2 * sp:
                continue
            ang = float(np.degrees(np.arctan2(dy, dx)))
            if not (1.5 <= abs(ang) <= 20.0):
                continue
            seg = (float(lx0), float(ly0), float(lx1), float(ly1), float(np.hypot(dx, dy)))
            if ang > 0:
                pos_segs.append(seg)
            else:
                neg_segs.append(seg)
        used_neg = set()
        for p in pos_segs:
            best = None
            for ni_s, n_s in enumerate(neg_segs):
                if ni_s in used_neg:
                    continue
                ov_l = max(p[0], n_s[0])
                ov_r = min(p[2], n_s[2])
                ov = ov_r - ov_l
                max_len = max(p[4], n_s[4])
                if ov < 0.72 * max_len or ov < 3.2 * sp:
                    continue
                p_yl = p[1] + (p[3] - p[1]) * ((ov_l - p[0]) / max(1.0, p[2] - p[0]))
                p_yr = p[1] + (p[3] - p[1]) * ((ov_r - p[0]) / max(1.0, p[2] - p[0]))
                n_yl = n_s[1] + (n_s[3] - n_s[1]) * ((ov_l - n_s[0]) / max(1.0, n_s[2] - n_s[0]))
                n_yr = n_s[1] + (n_s[3] - n_s[1]) * ((ov_r - n_s[0]) / max(1.0, n_s[2] - n_s[0]))
                gap_l = abs(p_yl - n_yl)
                gap_r = abs(p_yr - n_yr)
                y_cl = 0.5 * (p_yl + n_yl)
                y_cr = 0.5 * (p_yr + n_yr)
                if abs(y_cl - y_cr) > 0.45 * sp:
                    continue
                if gap_l <= 0.35 * sp and 0.55 * sp <= gap_r <= 1.85 * sp:
                    kind = "cresc"
                elif gap_r <= 0.35 * sp and 0.55 * sp <= gap_l <= 1.85 * sp:
                    kind = "dim"
                else:
                    continue
                best = (ni_s, ov_l + x0, ov_r + x0, kind)
                break
            if best is None:
                continue
            ni_s, ax0, ax1, kind = best
            used_neg.add(ni_s)
            s_cand = min(indexed, key=lambda it: abs(it[2].x - ax0))
            e_cand = min(indexed, key=lambda it: abs(it[2].x - ax1))
            if (e_cand[0], e_cand[1]) < (s_cand[0], s_cand[1]):
                s_cand, e_cand = e_cand, s_cand
            hairpins.append(DetectedHairpin(
                staff_index=st.index,
                start_measure=s_cand[0],
                start_note=s_cand[1],
                end_measure=e_cand[0],
                end_note=e_cand[1],
                kind=kind,
                confidence=0.80,
            ))
    return hairpins


def detect_ornaments(
    gray: np.ndarray,
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    mode: str = "engraved",
) -> List[DetectedOrnament]:
    """Detect trill ('tr') glyphs and optional wavy trill spans above staves."""
    h, w = no_staff.shape
    note_map = _staff_note_index_map(notes)
    ornaments: List[DetectedOrnament] = []
    for st in staves:
        indexed = note_map.get(st.index, [])
        if not indexed:
            continue
        sp = st.staff_space
        y0 = max(0, int(round(st.y_lines[0] - 4.2 * sp)))
        y1 = max(0, int(round(st.y_lines[0] - 0.35 * sp)))
        x0 = max(0, st.x_start)
        x1 = min(w, st.x_end + 1)
        if y1 <= y0 + 4 or x1 <= x0 + 8:
            continue
        band = no_staff[y0:y1, x0:x1]
        dil = cv2.dilate(band, np.ones((2, max(2, int(round(0.35 * sp)))), dtype=np.uint8), iterations=1)
        num, _, stats, _ = cv2.connectedComponentsWithStats(dil, connectivity=8)
        for lbl in range(1, num):
            bx = int(stats[lbl, cv2.CC_STAT_LEFT])
            by = int(stats[lbl, cv2.CC_STAT_TOP])
            bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
            bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
            area = int(stats[lbl, cv2.CC_STAT_AREA])
            if not (0.95 * sp <= bw <= 2.35 * sp and 0.85 * sp <= bh <= 1.95 * sp):
                continue
            aspect = bw / max(1.0, float(bh))
            fill = area / max(1.0, float(bw * bh))
            if not (0.75 <= aspect <= 2.10 and 0.22 <= fill <= 0.62):
                continue
            conf = 0.0
            if pytesseract is not None:
                crop = gray[max(0, y0 + by - 3) : min(h, y0 + by + bh + 3), max(0, x0 + bx - 3) : min(w, x0 + bx + bw + 3)]
                try:
                    raw = pytesseract.image_to_string(crop, config="--psm 8 -c tessedit_char_whitelist=tr").strip().lower()
                except Exception:
                    raw = ""
                if raw in ("tr", "tr."):
                    conf = 0.85
                else:
                    continue
            else:
                continue
            cx_tr = x0 + bx + 0.5 * bw
            s_cand = min(indexed, key=lambda it: abs(it[2].x - cx_tr))
            if abs(s_cand[2].x - cx_tr) > 1.2 * sp:
                continue
            # Check for wavy trill line immediately right of 'tr'
            wy0 = max(0, y0 + by)
            wy1 = min(h, y0 + by + bh)
            wx0 = min(w, x0 + bx + bw + max(2, int(round(0.2 * sp))))
            wx1 = min(w, x0 + bx + bw + int(round(14.0 * sp)))
            end_m: Optional[int] = None
            end_n: Optional[int] = None
            kind = "tr"
            if wx1 > wx0 + int(round(2.2 * sp)) and wy1 > wy0 + 2:
                wpatch = no_staff[wy0:wy1, wx0:wx1]
                cols_on = np.where(np.sum(wpatch > 0, axis=0) > 0)[0]
                if len(cols_on) >= int(round(2.2 * sp)):
                    ys_w = [float(np.mean(np.where(wpatch[:, c_i] > 0)[0])) for c_i in cols_on]
                    mid_w = float(np.median(ys_w))
                    zc = sum(1 for k in range(1, len(ys_w)) if (ys_w[k - 1] - mid_w) * (ys_w[k] - mid_w) < 0)
                    if zc >= 4:
                        kind = "tr_span"
                        end_x = wx0 + int(cols_on[-1])
                        e_cand = min(indexed, key=lambda it: abs(it[2].x - end_x))
                        if (e_cand[0], e_cand[1]) >= (s_cand[0], s_cand[1]):
                            end_m, end_n = e_cand[0], e_cand[1]
            ornaments.append(DetectedOrnament(
                staff_index=st.index,
                measure_index=s_cand[0],
                note_index=s_cand[1],
                kind=kind,
                end_measure=end_m,
                end_note=end_n,
                confidence=conf,
            ))
    return ornaments


def group_systems(no_staff: np.ndarray, staves: List[StaffInfo]) -> List[List[int]]:
    """
    Group adjacent staves into multi-staff systems by checking whether a continuous
    vertical opening barline / system bracket connects the vertical gap between
    consecutive staves on the left side.
    """
    if not staves:
        return []
    if len(staves) == 1:
        return [[0]]

    h, w = no_staff.shape
    systems: List[List[int]] = [[0]]
    for i in range(len(staves) - 1):
        s_a, s_b = staves[i], staves[i + 1]
        sp = 0.5 * (s_a.staff_space + s_b.staff_space)
        y0 = max(0, int(round(s_a.y_lines[-1] + 0.15 * sp)))
        y1 = min(h, int(round(s_b.y_lines[0] - 0.15 * sp)))
        connected = False
        if y1 > y0 + 2:
            gap_h = y1 - y0
            x_min = max(0, min(s_a.x_start, s_b.x_start))
            x_max = min(w, x_min + int(round(sp * 11.0)))
            if x_max > x_min:
                band = no_staff[y0:y1, x_min:x_max] > 0
                band_dil = cv2.dilate(band.astype(np.uint8), np.ones((1, 5), dtype=np.uint8)) > 0
                col_coverage = np.sum(band_dil, axis=0) / max(1.0, float(gap_h))
                # A system barline/bracket spans >= 82% of the inter-staff gap continuously
                if float(np.max(col_coverage)) >= 0.82:
                    connected = True
        if connected:
            systems[-1].append(i + 1)
        else:
            systems.append([i + 1])
    return systems


def filter_system_barlines(staves: List[StaffInfo], systems: List[List[int]]) -> None:
    """
    Keep only barlines aligned across a consensus of staves in each multi-staff system
    (eliminates false note-stem barlines that corrupt measure_index and relational anchoring).
    """
    for sg in systems:
        if len(sg) < 2:
            continue
        sp = float(np.median([staves[i].staff_space for i in sg]))
        tol = max(6, int(round(sp * 0.55)))
        min_votes = max(2, len(sg) - 1) if len(sg) >= 4 else max(2, (len(sg) + 1) // 2)
        all_bx = sorted(bx for i in sg for bx in staves[i].barlines_x)
        if not all_bx:
            continue
        clusters: List[List[int]] = [[all_bx[0]]]
        for bx in all_bx[1:]:
            if bx - clusters[-1][-1] <= tol:
                clusters[-1].append(bx)
            else:
                clusters.append([bx])
        valid_xs: List[int] = []
        valid_types: List[str] = []
        for cl in clusters:
            mean_x = float(np.mean(cl))
            votes = sum(1 for i in sg if any(abs(b - mean_x) <= tol for b in staves[i].barlines_x))
            if votes >= min_votes:
                vx = int(round(mean_x))
                valid_xs.append(vx)
                t_counts: dict[str, int] = {}
                for i in sg:
                    st_i = staves[i]
                    types_i = st_i.barline_types if (st_i.barline_types and len(st_i.barline_types) == len(st_i.barlines_x)) else ["single"] * len(st_i.barlines_x)
                    cands = [(bx, bt) for bx, bt in zip(st_i.barlines_x, types_i) if abs(bx - vx) <= tol]
                    if cands:
                        _, best_t = min(cands, key=lambda pair: abs(pair[0] - vx))
                        t_counts[best_t] = t_counts.get(best_t, 0) + 1
                maj_t = max(t_counts.items(), key=lambda kv: kv[1])[0] if t_counts else "single"
                valid_types.append(maj_t)
        for i in sg:
            st = staves[i]
            if not st.barline_types or len(st.barline_types) != len(st.barlines_x):
                st.barline_types = ["single"] * len(st.barlines_x)
            new_pairs: List[Tuple[int, str]] = []
            for vx, vt in zip(valid_xs, valid_types):
                cands = [(bx, bt) for bx, bt in zip(st.barlines_x, st.barline_types) if abs(bx - vx) <= tol]
                if cands:
                    best_x, _ = min(cands, key=lambda pair: abs(pair[0] - vx))
                    new_pairs.append((best_x, vt))
                else:
                    new_pairs.append((vx, vt))
            new_pairs.sort(key=lambda pair: pair[0])
            st.barlines_x = [k[0] for k in new_pairs]
            st.barline_types = [k[1] for k in new_pairs]


_VALID_DYNAMICS = {"ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"}


_PLACEHOLDER_PATTERNS = re.compile(
    r"^(?:"
    r"scanned\s+score(?:\s*\(omr\s+draft\))?"
    r"|unknown(?:\s*\(scanned\))?"
    r"|omr\s+v\d+\s+draft.*"
    r"|untitled(?:\s+score)?"
    r"|insert\s+(?:title|composer|subtitle|text)"
    r"|lorem\s+ipsum.*"
    r"|tbd|n/?a|none|placeholder"
    r")$",
    re.IGNORECASE,
)

_FOOTER_JUNK_PATTERNS = re.compile(
    r"(?:"
    r"^page\s+\d+(?:\s*(?:of|/)\s*\d+)?$"
    r"|^p\.?\s*\d+$"
    r"|^[-–—•·]*\s*\d+\s*[-–—•·]*$"
    r"|^\d+\s*/\s*\d+$"
    r"|https?://\S+|www\.\S+|\b\S+\.(?:com|org|net|edu|io|pdf)\b"
    r"|©|copyright|all\s+rights\s+reserved|public\s+domain"
    r"|generated\s+by|printed\s+from|typeset\s+by|engraved\s+by|exported\s+from"
    r"|musescore|lilypond|finale|sibelius|dorico|imslp"
    r"|\b(?:watermark|do\s+not\s+copy|sample\s+only|draft\s+only)\b"
    r")",
    re.IGNORECASE,
)


def _is_placeholder_text(txt: str) -> bool:
    t = (txt or "").strip()
    if not t:
        return True
    return bool(_PLACEHOLDER_PATTERNS.match(t))


def _is_footer_or_junk_text(txt: str) -> bool:
    t = (txt or "").strip()
    if not t:
        return True
    if _FOOTER_JUNK_PATTERNS.search(t):
        return True
    alpha_count = sum(1 for ch in t if ch.isalpha())
    if alpha_count < 2:
        return True
    non_space = [ch for ch in t if not ch.isspace()]
    if non_space:
        punct_ratio = sum(1 for ch in non_space if not ch.isalnum() and ch not in "'-.,():&") / len(non_space)
        if punct_ratio > 0.35:
            return True
    return False


def _clean_ocr_text(raw: str, max_len: int = 100) -> str:
    txt = re.sub(r"\s+", " ", (raw or "").strip())
    txt = txt.strip(" |[]{}_~")
    return txt[:max_len]


def _normalize_style_text(txt: str) -> str:
    """Normalize common typographic/style variants in extracted header strings."""
    t = _clean_ocr_text(txt)
    t = re.sub(r"^arr\.?\s+", "Arranged by ", t, flags=re.IGNORECASE)
    t = re.sub(r"^trad\.?\s+", "Traditional ", t, flags=re.IGNORECASE)
    return t


def ocr_header_metadata(gray: np.ndarray, staves: List[StaffInfo]) -> dict:
    """
    Read header metadata above Staff 0 via Tesseract layout boxes:
      - title (top centered line)
      - subtitle (second centered line)
      - composer (right-aligned line)
      - part_header (left-aligned label on single-part exports)
    Omits placeholder, footer, URL, watermark, and copyright junk text.
    """
    meta = {
        "title": "",
        "subtitle": "",
        "composer": "",
        "part_header": "",
    }
    if pytesseract is None or not staves:
        return meta
    h, w = gray.shape
    sp = staves[0].staff_space
    y_end = max(1, int(round(staves[0].y_lines[0] - sp * 3.8)))
    if y_end < 30:
        return meta
    header = gray[:y_end, :]
    try:
        data = pytesseract.image_to_data(header, config="--psm 6", output_type=pytesseract.Output.DICT)
    except Exception:
        return meta

    line_words: dict[tuple, List[tuple]] = {}
    for i, txt in enumerate(data.get("text", [])):
        t = (txt or "").strip()
        try:
            conf = int(float(data["conf"][i]))
        except Exception:
            conf = -1
        if not t or conf < 25:
            continue
        key = (data["block_num"][i], data["par_num"][i], data["line_num"][i])
        x = int(data["left"][i])
        y = int(data["top"][i])
        bw = int(data["width"][i])
        bh = int(data["height"][i])
        line_words.setdefault(key, []).append((x, y, x + bw, y + bh, t))

    segments: List[tuple] = []
    gap_thresh = w * 0.10
    for words in line_words.values():
        words.sort(key=lambda item: item[0])
        cur = [words[0]]
        for item in words[1:]:
            if item[0] - cur[-1][2] > gap_thresh:
                segments.append(cur)
                cur = [item]
            else:
                cur.append(item)
        segments.append(cur)

    parsed_segs = []
    for seg in segments:
        x0 = min(s[0] for s in seg)
        y0 = min(s[1] for s in seg)
        x1 = max(s[2] for s in seg)
        y1 = max(s[3] for s in seg)
        text = _normalize_style_text(" ".join(s[4] for s in seg))
        if _is_footer_or_junk_text(text) or _is_placeholder_text(text):
            continue
        cx = 0.5 * (x0 + x1) / max(1.0, float(w))
        cy = 0.5 * (y0 + y1)
        bh = y1 - y0
        parsed_segs.append((cy, cx, bh, x0, x1, text))

    parsed_segs.sort(key=lambda s: s[0])
    centered = [s for s in parsed_segs if 0.30 <= s[1] <= 0.70]
    right_aligned = [s for s in parsed_segs if s[1] > 0.70]
    left_aligned = [s for s in parsed_segs if s[1] < 0.30]

    if centered:
        title_seg = centered[0]
        if len(title_seg[5]) >= 3:
            meta["title"] = title_seg[5][:80]
        if len(centered) >= 2 and len(centered[1][5]) >= 3:
            meta["subtitle"] = centered[1][5][:100]

    if right_aligned:
        comp = right_aligned[0][5]
        if len(comp) >= 3 and sum(ch.isalpha() for ch in comp) >= 3:
            meta["composer"] = comp[:80]

    _non_part = {"score", "full score", "conductor score", "vocal score", "piano score", "choral score", "condensed score"}
    if left_aligned:
        top_left = left_aligned[0]
        tl_txt = top_left[5].strip()
        if top_left[0] < y_end * 0.92 and sum(ch.isalpha() for ch in tl_txt) >= 3 and tl_txt.lower() not in _non_part:
            meta["part_header"] = tl_txt[:40]

    return meta


def ocr_title_header(gray: np.ndarray, staves: List[StaffInfo]) -> str:
    """Optionally read the score title above the first staff via Tesseract."""
    return ocr_header_metadata(gray, staves)["title"]


def ocr_tempo_marking(
    gray: np.ndarray,
    bin_inv: np.ndarray,
    no_staff: np.ndarray,
    staves: List[StaffInfo],
) -> Tuple[str, Optional[int]]:
    """
    Detect tempo marking text (e.g. 'Allegretto') and BPM (e.g. 108) just above Staff 0.
    """
    if pytesseract is None or not staves:
        return "", None
    st0 = staves[0]
    sp = st0.staff_space
    h, w = gray.shape
    opening_x = _find_staff_opening_x(no_staff, st0)

    ty0 = max(0, int(round(st0.y_lines[0] - sp * 5.8)))
    ty1 = max(ty0 + 1, int(round(st0.y_lines[0] - sp * 1.4)))
    tx0 = max(0, int(opening_x))
    tx1 = min(w, int(round(opening_x + sp * 28)))
    if ty1 <= ty0 + 6 or tx1 <= tx0 + 20:
        return "", None

    band_inv = bin_inv[ty0:ty1, tx0:tx1]
    row_sum = np.sum(band_inv > 0, axis=1)
    rows = np.where(row_sum > 3)[0]
    if len(rows) == 0:
        return "", None

    gaps = np.where(np.diff(rows) >= 3)[0]
    if len(gaps) > 0:
        runs = []
        prev = 0
        for g in gaps:
            r0, r1 = int(rows[prev]), int(rows[g]) + 1
            runs.append((int(np.sum(band_inv[r0:r1, :] > 0)), r0, r1))
            prev = g + 1
        r0, r1 = int(rows[prev]), int(rows[-1]) + 1
        runs.append((int(np.sum(band_inv[r0:r1, :] > 0)), r0, r1))
        _, ry0, ry1 = max(runs)
    else:
        ry0, ry1 = int(rows[0]), int(rows[-1]) + 1

    if ry1 - ry0 < 6:
        return "", None
    sub_inv = band_inv[ry0:ry1, :]
    xs = np.where(np.sum(sub_inv > 0, axis=0) > 0)[0]
    if len(xs) < 12:
        return "", None
    cx0, cx1 = int(xs[0]), int(xs[-1]) + 1
    tight = gray[ty0 + ry0 : ty0 + ry1, tx0 + cx0 : tx0 + cx1]
    if tight.size == 0 or tight.shape[1] < 20:
        return "", None

    tempo_text = ""
    bpm: Optional[int] = None
    try:
        lh = tight[:, : max(10, int(tight.shape[1] * 0.65))]
        lh_up = cv2.resize(lh, (0, 0), fx=3, fy=3, interpolation=cv2.INTER_CUBIC)
        lh_pad = cv2.copyMakeBorder(lh_up, 20, 20, 20, 20, cv2.BORDER_CONSTANT, value=255)
        raw_word = pytesseract.image_to_string(
            lh_pad,
            config="--psm 7 -c tessedit_char_whitelist=ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz ",
        )
        word = _clean_ocr_text(raw_word, max_len=40)
        if len(word) >= 4 and word[0].isupper():
            m_word = re.match(r"^([A-Za-z]{4,})", word)
            if m_word:
                tempo_text = m_word.group(1)

        rh = tight[:, int(tight.shape[1] * 0.55) :]
        if rh.shape[1] >= 10:
            rh_up = cv2.resize(rh, (0, 0), fx=4, fy=4, interpolation=cv2.INTER_CUBIC)
            rh_pad = cv2.copyMakeBorder(rh_up, 20, 20, 20, 20, cv2.BORDER_CONSTANT, value=255)
            raw_bpm = pytesseract.image_to_string(
                rh_pad,
                config="--psm 7 -c tessedit_char_whitelist=0123456789=)",
            ).strip()
            m_bpm = re.search(r"=\s*(\d{2,3})\b", raw_bpm) or re.search(r"\b(\d{2,3})\b", raw_bpm)
            if m_bpm:
                val = int(m_bpm.group(1))
                if 30 <= val <= 300:
                    bpm = val
    except Exception:
        pass
    return tempo_text, bpm


def ocr_part_labels(
    gray: np.ndarray,
    bin_inv: np.ndarray,
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    systems: List[List[int]],
) -> List[str]:
    """Read left-margin instrument/part labels for multi-staff scores (System 0)."""
    if pytesseract is None or not staves or not systems or len(systems[0]) <= 1:
        return []
    h, w = gray.shape
    labels: List[str] = []
    for idx in systems[0]:
        st = staves[idx]
        sp = st.staff_space
        sy0 = max(0, int(round(st.y_lines[0])))
        sy1 = min(h, int(round(st.y_lines[-1])) + 1)
        col_span = np.sum(no_staff[sy0:sy1, st.x_start : min(w, st.x_start + int(sp * 16))] > 0, axis=0)
        full_cols = np.where(col_span >= int((sy1 - sy0) * 0.85))[0]
        label_right = st.x_start + int(full_cols[0]) if (len(full_cols) > 0 and int(full_cols[0]) <= int(sp * 7.5)) else _find_staff_opening_x(no_staff, st)
        px0 = max(0, label_right - int(round(sp * 10.5)))
        px1 = max(px0, label_right - max(2, int(round(sp * 0.18))))
        py0 = max(0, int(round(st.y_lines[0] - sp * 0.5)))
        py1 = min(h, int(round(st.y_lines[-1] + sp * 0.5)))
        if px1 <= px0 + 8 or py1 <= py0 + 8:
            labels.append("")
            continue
        dark_px = int(np.sum(bin_inv[py0:py1, px0:px1] > 0))
        if dark_px < max(18, int(sp * 1.5)):
            labels.append("")
            continue
        crop = gray[py0:py1, px0:px1]
        up = cv2.resize(crop, (0, 0), fx=3, fy=3, interpolation=cv2.INTER_CUBIC)
        pad = cv2.copyMakeBorder(up, 16, 16, 16, 16, cv2.BORDER_CONSTANT, value=255)
        try:
            raw = pytesseract.image_to_string(pad, config="--psm 7")
            txt = _clean_ocr_text(raw, max_len=36)
            labels.append(txt if sum(ch.isalpha() for ch in txt) >= 2 else "")
        except Exception:
            labels.append("")
    return labels if any(labels) else []


def ocr_dynamics(
    gray: np.ndarray,
    bin_inv: np.ndarray,
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    mode: str = "engraved",
) -> List[dict]:
    """Detect engraved dynamic markings (p, pp, mp, mf, f, ff, etc.) below each staff."""
    if pytesseract is None or not staves:
        return []
    h, w = gray.shape
    results: List[dict] = []
    for idx, st in enumerate(staves):
        sp = st.staff_space
        ox = _find_staff_opening_x(no_staff, st)
        dy0 = min(h - 1, int(round(st.y_lines[-1] + sp * 0.8)))
        dy1 = min(h, int(round(st.y_lines[-1] + sp * 3.8)))
        if idx + 1 < len(staves):
            next_y0 = int(round(staves[idx + 1].y_lines[0] - sp * 1.4))
            if next_y0 > dy0:
                dy1 = min(dy1, next_y0)
        dx0 = max(0, ox)
        dx1 = min(w, st.x_end + int(round(sp * 3.0)))
        if dy1 <= dy0 + 6 or dx1 <= dx0 + 10:
            continue
        dband = bin_inv[dy0:dy1, dx0:dx1]
        xs = np.where(np.sum(dband > 0, axis=0) > 0)[0]
        if len(xs) == 0:
            continue
        splits = np.where(np.diff(xs) > max(2, int(round(sp * 0.75))))[0]
        for g in np.split(xs, splits + 1):
            if len(g) < 3:
                continue
            gx0, gx1 = int(g[0]), int(g[-1]) + 1
            bw = gx1 - gx0
            if not (sp * 0.45 <= bw <= sp * 3.8):
                continue
            col_patch = dband[:, gx0:gx1]
            ys = np.where(np.sum(col_patch > 0, axis=1) > 0)[0]
            if len(ys) == 0:
                continue
            y_lo, y_hi = int(ys[0]), int(ys[-1]) + 1
            bh = y_hi - y_lo
            if not (sp * 0.85 <= bh <= sp * 3.3):
                continue
            ink = int(np.sum(col_patch[y_lo:y_hi, :] > 0))
            if ink < max(12, int(sp * 1.4)):
                continue
            if ink / max(1.0, float(bw * bh)) < 0.12:
                continue
            crop = gray[max(0, dy0 + y_lo - 2) : min(h, dy0 + y_hi + 2), max(0, dx0 + gx0 - 2) : min(w, dx0 + gx1 + 2)]
            if crop.size == 0:
                continue
            up = cv2.resize(crop, (0, 0), fx=4, fy=4, interpolation=cv2.INTER_CUBIC)
            pad = cv2.copyMakeBorder(up, 24, 24, 24, 24, cv2.BORDER_CONSTANT, value=255)
            try:
                data = pytesseract.image_to_data(
                    pad,
                    config="--psm 7 -c tessedit_char_whitelist=pmf",
                    output_type=pytesseract.Output.DICT,
                )
            except Exception:
                continue
            tokens: List[str] = []
            confs: List[int] = []
            for j, raw_tok in enumerate(data.get("text", [])):
                tok = (raw_tok or "").strip().lower()
                if not tok:
                    continue
                try:
                    c = int(float(data["conf"][j]))
                except Exception:
                    c = -1
                if c >= 0:
                    tokens.append(tok)
                    confs.append(c)
            if len(tokens) != 1 or not confs:
                continue
            mark = tokens[0]
            best_conf = confs[0]
            min_conf = (30 if mode == "camera" else 25) if mark in ("p", "f") else 28
            if best_conf >= min_conf and mark in _VALID_DYNAMICS:
                cx = dx0 + int(round(0.5 * (gx0 + gx1)))
                m_idx = sum(1 for bx in st.barlines_x if bx < cx)
                results.append({
                    "staff_index": st.index,
                    "measure_index": m_idx,
                    "x": cx,
                    "mark": mark,
                    "confidence": best_conf,
                })
    return results


def attach_dynamics_to_notes(
    dynamics: List[dict],
    notes: List[DetectedNote],
    staves: List[StaffInfo],
    recompute_measure: bool = True,
) -> List[dict]:
    """
    Bind each detected dynamic strictly as a relational anchor
    (staff_index, measure_index, note_index_in_measure, anchored_pitch).
    Never crosses a barline; tie-breaks slightly left-aligned marks toward the following note.
    """
    by_staff_meas: dict[int, dict[int, List[DetectedNote]]] = {}
    for n in notes:
        by_staff_meas.setdefault(n.staff_index, {}).setdefault(n.measure_index, []).append(n)
    stave_map = {st.index: st for st in staves}
    anchored: List[dict] = []
    for d in dynamics:
        si = int(d["staff_index"])
        st = stave_map.get(si)
        if st is None:
            continue
        has_x = "x" in d and d["x"] is not None
        dx = float(d["x"]) if has_x else 0.0
        # Recompute measure_index from post-filtered barlines unless caller already pinned it
        m_idx = sum(1 for bx in st.barlines_x if bx < dx) if (recompute_measure and has_x) else int(d.get("measure_index", 0))
        # Skip noise past a terminal barline if no notes exist there
        if has_x and st.barline_types and st.barline_types[-1] in ("repeat_end", "repeat_both", "final", "double") and st.barlines_x and dx > st.barlines_x[-1]:
            if not by_staff_meas.get(si, {}).get(m_idx):
                continue
        m_notes = sorted(by_staff_meas.get(si, {}).get(m_idx, []), key=lambda item: (item.x, item.y))
        item = dict(d)
        item["measure_index"] = m_idx
        if not has_x and "note_index_in_measure" in d:
            ni = int(d["note_index_in_measure"])
            item["note_index_in_measure"] = ni
            item["anchored_pitch"] = m_notes[ni].pitch if 0 <= ni < len(m_notes) else d.get("anchored_pitch", "")
        elif m_notes and has_x:
            # Prefer nearest note in the same measure; slight bias for notes at/right of dx
            best_i = min(
                range(len(m_notes)),
                key=lambda ni: abs(m_notes[ni].x - dx) + (0.0 if m_notes[ni].x >= dx - 0.15 * st.staff_space else 0.35 * st.staff_space),
            )
            item["note_index_in_measure"] = best_i
            item["anchored_pitch"] = m_notes[best_i].pitch
        else:
            item["note_index_in_measure"] = 0
            item["anchored_pitch"] = ""
        anchored.append(item)
    return anchored


def emit_dsl(
    title: str,
    clef: str,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    mode: str,
    key_sig: str = "C",
    time_sig: str = "4/4",
    systems: Optional[List[List[int]]] = None,
    per_staff_clefs: Optional[List[str]] = None,
    subtitle: str = "",
    composer: str = "",
    tempo_bpm: Optional[int] = None,
    tempo_text: str = "",
    part_labels: Optional[List[str]] = None,
    dynamics: Optional[List[dict]] = None,
    slurs: Optional[List[dict]] = None,
    articulations: Optional[List[dict]] = None,
    hairpins: Optional[List[dict]] = None,
    ornaments: Optional[List[dict]] = None,
) -> str:
    """Emit loadable Urtext Studio DSL (single-voice or multi-voice systems) with barlines."""
    eff_systems = systems if systems else [[s.index] for s in staves]
    n_voices = max((len(sys_g) for sys_g in eff_systems), default=1)
    by_staff: dict[int, dict[int, List[DetectedNote]]] = {}
    for n in notes:
        by_staff.setdefault(n.staff_index, {}).setdefault(n.measure_index, []).append(n)
    lines: List[str] = []
    clean_title = _clean_ocr_text(title)
    if clean_title and not _is_placeholder_text(clean_title) and not _is_footer_or_junk_text(clean_title):
        lines.append(f"title: {clean_title}")
    clean_sub = _clean_ocr_text(subtitle)
    if clean_sub and not _is_placeholder_text(clean_sub) and not _is_footer_or_junk_text(clean_sub):
        lines.append(f"subtitle: {clean_sub}")
    clean_comp = _clean_ocr_text(composer)
    if clean_comp and not _is_placeholder_text(clean_comp) and not _is_footer_or_junk_text(clean_comp):
        lines.append(f"composer: {clean_comp}")
    if n_voices > 1:
        v_clefs = []
        for vi in range(n_voices):
            first_idx = next((sg[vi] for sg in eff_systems if vi < len(sg)), 0)
            c = per_staff_clefs[first_idx] if (per_staff_clefs and first_idx < len(per_staff_clefs)) else clef
            v_clefs.append(c)
        lines.append(f"voices: {n_voices}")
        if part_labels and len(part_labels) == n_voices and any(part_labels):
            lines.append(f"parts: {', '.join(p or f'Voice {i + 1}' for i, p in enumerate(part_labels))}")
        lines.append(f"clefs: {', '.join(v_clefs)}")
    else:
        if part_labels and part_labels[0]:
            lines.append(f"parts: {part_labels[0]}")
        lines.append(f"clef: {clef}")
    lines.append(f"time: {time_sig or '4/4'}")
    lines.append(f"key: {key_sig or 'C'}")
    if tempo_bpm is not None:
        lines.append(f"tempo: {tempo_bpm}")
    if tempo_text:
        lines.append(f"tempotext: {tempo_text}")

    dyn_by_anchor: dict[Tuple[int, int, int], List[str]] = {}
    raw_unanchored = [d for d in (dynamics or []) if "note_index_in_measure" not in d]
    pre_anchored = [d for d in (dynamics or []) if "note_index_in_measure" in d]
    eff_dyns = list(pre_anchored)
    if raw_unanchored:
        eff_dyns.extend(attach_dynamics_to_notes(raw_unanchored, notes, staves, recompute_measure=False))
    for d in eff_dyns:
        key_a = (int(d.get("staff_index", 0)), int(d.get("measure_index", 0)), int(d.get("note_index_in_measure", 0)))
        mk = str(d.get("mark", "")).strip().lower()
        if mk in _VALID_DYNAMICS and mk not in dyn_by_anchor.get(key_a, []):
            dyn_by_anchor.setdefault(key_a, []).append(mk)

    # v14: index expressive layers strictly by unified (staff_index, measure_index, event_index)
    def _as_dict(item):
        return asdict(item) if hasattr(item, "__dataclass_fields__") else dict(item)

    _valid_arts = {"stac", "ten", "acc", "marc", "ferm"}
    _valid_orns = {"tr", "mord", "turn", "ferm"}
    art_by_anchor: dict[Tuple[int, int, int], List[str]] = {}
    for raw_a in (articulations or []):
        a = _as_dict(raw_a)
        if float(a.get("confidence", 0.0)) < 0.65:
            continue
        ak = str(a.get("kind", "")).strip().lower()
        if ak not in _valid_arts:
            continue
        key_a = (int(a.get("staff_index", 0)), int(a.get("measure_index", 0)), int(a.get("note_index", 0)))
        if ak not in art_by_anchor.get(key_a, []):
            art_by_anchor.setdefault(key_a, []).append(ak)

    orn_by_anchor: dict[Tuple[int, int, int], List[str]] = {}
    for raw_o in (ornaments or []):
        o = _as_dict(raw_o)
        if float(o.get("confidence", 0.0)) < 0.70:
            continue
        ok = str(o.get("kind", "")).strip().lower()
        if ok not in _valid_orns:
            continue
        key_o = (int(o.get("staff_index", 0)), int(o.get("measure_index", 0)), int(o.get("note_index", 0)))
        if ok not in orn_by_anchor.get(key_o, []):
            orn_by_anchor.setdefault(key_o, []).append(ok)

    hp_open_by_anchor: dict[Tuple[int, int, int], List[str]] = {}
    hp_close_by_anchor: dict[Tuple[int, int, int], int] = {}
    for raw_hp in (hairpins or []):
        hp = _as_dict(raw_hp)
        if float(hp.get("confidence", 0.0)) < 0.70:
            continue
        hk = str(hp.get("kind", "")).strip().lower()
        if hk not in ("cresc", "dim"):
            continue
        si_h = int(hp.get("staff_index", 0))
        sm_h, sn_h = int(hp.get("start_measure", 0)), int(hp.get("start_note", 0))
        em_h, en_h = int(hp.get("end_measure", sm_h)), int(hp.get("end_note", sn_h))
        if (em_h, en_h) < (sm_h, sn_h):
            continue
        hp_open_by_anchor.setdefault((si_h, sm_h, sn_h), []).append("<" if hk == "cresc" else ">")
        hp_close_by_anchor[(si_h, em_h, en_h)] = hp_close_by_anchor.get((si_h, em_h, en_h), 0) + 1

    slur_open_by_anchor: dict[Tuple[int, int, int], List[Tuple[int, int, int]]] = {}
    for raw_sl in (slurs or []):
        sl = _as_dict(raw_sl)
        if float(sl.get("confidence", 0.0)) < 0.70:
            continue
        si_s = int(sl.get("staff_index", 0))
        sm_s, sn_s = int(sl.get("start_measure", 0)), int(sl.get("start_note", 0))
        em_s, en_s = int(sl.get("end_measure", sm_s)), int(sl.get("end_note", sn_s))
        if (em_s, en_s) <= (sm_s, sn_s):
            continue
        depth_s = int(sl.get("nesting_depth", 0))
        slur_open_by_anchor.setdefault((si_s, sm_s, sn_s), []).append((em_s, en_s, depth_s))

    for vi in range(n_voices):
        lines.append("")
        lines.append(f"V{vi + 1}:")
        bar_entries: List[Tuple[str, str]] = []
        open_slur_ends: List[Tuple[int, int, int]] = []
        open_hairpins = 0
        for sg in eff_systems:
            if vi >= len(sg):
                continue
            st = staves[sg[vi]]
            s_meas = by_staff.get(st.index, {})
            eff_bar_count = len(st.barlines_x)
            term_type = ""
            if (
                st.barline_types
                and st.barline_types[-1] in ("repeat_end", "repeat_both", "final", "double")
                and st.barlines_x
                and not any(n.x > st.barlines_x[-1] for ms in s_meas.values() for n in ms)
            ):
                eff_bar_count = max(0, eff_bar_count - 1)
                term_type = st.barline_types[-1]
            max_m = max(eff_bar_count, max(s_meas.keys(), default=0) + 1)
            for m in range(max_m):
                m_notes = s_meas.get(m, [])
                if not m_notes:
                    d_marks = dyn_by_anchor.get((st.index, m, 0), [])
                    pfx = " ".join(f"@{mk}" for mk in d_marks)
                    txt = f"{pfx} r:1" if pfx else "r:1"
                else:
                    tokens = []
                    for ni, n in enumerate(m_notes):
                        anchor = (st.index, m, ni)
                        # Pre-event tokens (03_parser.js contract: @dyn, @< / @>, @tr/@mord/@turn/@ferm, outermost-first `(`)
                        for mk in dyn_by_anchor.get(anchor, []):
                            tokens.append(f"@{mk}")
                        for h_tok in hp_open_by_anchor.get(anchor, []):
                            tokens.append(f"@{h_tok}")
                            open_hairpins += 1
                        if n.pitch != "r":
                            for ok in orn_by_anchor.get(anchor, []):
                                tokens.append(f"@{ok}")
                        opens = slur_open_by_anchor.get(anchor, [])
                        if opens:
                            opens_sorted = sorted(opens, key=lambda t: (-t[0], -t[1], t[2]))
                            for em_s, en_s, _ in opens_sorted:
                                tokens.append("(")
                                open_slur_ends.append((st.index, em_s, en_s))
                        # Core note/rest token + inline articulations
                        art_suffix = ""
                        if n.pitch != "r":
                            arts = sorted(art_by_anchor.get(anchor, []))
                            if arts:
                                art_suffix = "".join(f"!{ak}" for ak in arts)
                        tokens.append(f"{n.pitch}:{n.duration}{'~' if n.tie_out else ''}{art_suffix}")
                        # Post-event tokens (03_parser.js contract: `@!` after end event, LIFO `)`)
                        closes_hp = hp_close_by_anchor.get(anchor, 0)
                        for _ in range(min(closes_hp, open_hairpins)):
                            tokens.append("@!")
                            open_hairpins -= 1
                        while open_slur_ends and open_slur_ends[-1] == anchor:
                            tokens.append(")")
                            open_slur_ends.pop()
                    txt = " ".join(tokens)
                b_tok = "|"
                if m < eff_bar_count and st.barline_types and m < len(st.barline_types):
                    bt = st.barline_types[m]
                    if bt == "repeat_both":
                        b_tok = ":|:"
                    elif bt == "repeat_end":
                        b_tok = ":|"
                    elif bt == "repeat_start":
                        b_tok = "|:"
                    elif bt in ("final", "double"):
                        b_tok = "||"
                elif m == max_m - 1 and term_type:
                    b_tok = ":|:" if term_type == "repeat_both" else (":|" if term_type == "repeat_end" else "||")
                bar_entries.append((txt, b_tok))
        if not bar_entries:
            bar_entries.append(("r:1", ""))
        # Force-close any unclosed hairpins or LIFO slurs at voice end
        if bar_entries and (open_hairpins > 0 or open_slur_ends):
            last_txt, last_bt = bar_entries[-1]
            tail_closes = (["@!"] * open_hairpins) + ([")"] * len(open_slur_ends))
            bar_entries[-1] = (f"{last_txt} {' '.join(tail_closes)}", last_bt)
        for i, (b, b_tok) in enumerate(bar_entries):
            if i < len(bar_entries) - 1:
                lines.append(f"{b} {b_tok}")
            else:
                lines.append(f"{b} {b_tok}" if b_tok in (":|", ":|:", "|:", "||") else b)
    dsl_out = "\n".join(lines) + "\n"
    _assert_no_pixel_coords_in_dsl(dsl_out)
    return dsl_out


def draw_debug_overlay(gray: np.ndarray, staves: List[StaffInfo], notes: List[DetectedNote], out_path: str) -> None:
    """Write a color-coded visual QA overlay showing detected staves, barlines, and noteheads."""
    vis = cv2.cvtColor(gray, cv2.COLOR_GRAY2BGR)
    for st in staves:
        for yl in st.y_lines:
            cv2.line(vis, (st.x_start, int(round(yl))), (st.x_end, int(round(yl))), (255, 210, 40), 1)
        y0 = int(round(st.y_lines[0]))
        y1 = int(round(st.y_lines[-1]))
        for bx in st.barlines_x:
            cv2.line(vis, (bx, y0), (bx, y1), (0, 140, 255), 2)
    for n in notes:
        # Green >= 0.75, Amber 0.50..0.74, Red < 0.50
        color = (40, 180, 40) if n.confidence >= 0.75 else ((0, 180, 255) if n.confidence >= 0.50 else (40, 40, 230))
        r = 6
        cv2.circle(vis, (int(round(n.x)), int(round(n.y))), r, color, 2)
        cv2.putText(
            vis,
            n.pitch,
            (int(round(n.x)) - 10, int(round(n.y)) - 10),
            cv2.FONT_HERSHEY_SIMPLEX,
            0.38,
            color,
            1,
            cv2.LINE_AA,
        )
    cv2.imwrite(out_path, vis)


def _remove_ledger_lines(no_staff: np.ndarray, staves: List[StaffInfo], line_h: int) -> np.ndarray:
    """Suppress thin horizontal ledger-line strokes above/below staves while preserving notehead ink."""
    out = no_staff.copy()
    h, w = out.shape
    max_lh = max(2, int(line_h) + 1)
    for st in staves:
        sp = st.staff_space
        min_lw = max(8, int(round(sp * 1.15)))
        x0 = max(0, st.x_start)
        x1 = min(w, st.x_end + 1)
        if x1 <= x0 + min_lw:
            continue
        ledger_ys = [st.y_lines[0] - k * sp for k in range(1, 4)] + [st.y_lines[-1] + k * sp for k in range(1, 4)]
        for ly in ledger_ys:
            y0 = max(0, int(round(ly - max_lh)))
            y1 = min(h, int(round(ly + max_lh + 1)))
            if y1 <= y0:
                continue
            roi = out[y0:y1, x0:x1]
            # Extract strictly thin horizontal bars (short vertically, wide horizontally)
            horiz_k = cv2.getStructuringElement(cv2.MORPH_RECT, (min_lw, 1))
            h_runs = cv2.morphologyEx(roi, cv2.MORPH_OPEN, horiz_k)
            if not np.any(h_runs):
                continue
            # Preserve pixels that belong to thicker vertical structures (noteheads/stems)
            vert_k = cv2.getStructuringElement(cv2.MORPH_RECT, (1, max_lh + 2))
            v_keep = cv2.morphologyEx(roi, cv2.MORPH_OPEN, vert_k)
            erase = cv2.bitwise_and(h_runs, cv2.bitwise_not(v_keep))
            out[y0:y1, x0:x1] = cv2.bitwise_and(roi, cv2.bitwise_not(erase))
    return out


def _detect_and_mask_slurs(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    line_h: int,
) -> Tuple[np.ndarray, int]:
    """
    v11: Detect and mask thin curved slur/tie arcs so they do not merge noteheads
    or masquerade as beams. Leaves thick straight/slanted beams untouched.
    """
    out = no_staff.copy()
    h, w = out.shape
    slur_count = 0
    for st in staves:
        sp = st.staff_space
        max_stroke = max(3, int(round(sp * 0.28)))
        min_w = max(14, int(round(sp * 2.2)))
        min_h = max(4, int(round(sp * 0.35)))
        max_h = max(12, int(round(sp * 3.5)))
        y_lo = max(0, int(round(st.y_lines[0] - 3.8 * sp)))
        y_hi = min(h, int(round(st.y_lines[-1] + 3.8 * sp)))
        x_lo = max(0, st.x_start)
        x_hi = min(w, st.x_end + 1)
        if y_hi <= y_lo + min_h or x_hi <= x_lo + min_w:
            continue
        roi = out[y_lo:y_hi, x_lo:x_hi]
        num, labels, stats, _ = cv2.connectedComponentsWithStats(roi, connectivity=8)
        erase_mask = np.zeros_like(roi)
        for lbl in range(1, num):
            bw = int(stats[lbl, cv2.CC_STAT_WIDTH])
            bh = int(stats[lbl, cv2.CC_STAT_HEIGHT])
            area = int(stats[lbl, cv2.CC_STAT_AREA])
            if bw < min_w or not (min_h <= bh <= max_h):
                continue
            fill = float(area) / float(max(1, bw * bh))
            if fill > 0.30:
                continue
            bx = int(stats[lbl, cv2.CC_STAT_LEFT])
            by = int(stats[lbl, cv2.CC_STAT_TOP])
            comp = (labels[by : by + bh, bx : bx + bw] == lbl)
            col_counts = np.sum(comp, axis=0)
            active_counts = col_counts[col_counts > 0]
            if active_counts.size < min_w * 0.7:
                continue
            # Reject thick beams / bars
            if float(np.median(active_counts)) > float(max_stroke):
                continue
            # Require genuine arc curvature: middle third deviates vertically from endpoints
            q = max(2, bw // 4)
            m0, m1 = bw // 3, (2 * bw) // 3
            def _mean_y(sub: np.ndarray) -> Optional[float]:
                ys_s, _ = np.where(sub)
                return float(np.mean(ys_s)) if ys_s.size > 0 else None
            yl = _mean_y(comp[:, :q])
            yr = _mean_y(comp[:, bw - q :])
            ym = _mean_y(comp[:, m0:m1])
            if yl is None or yr is None or ym is None:
                continue
            end_y = 0.5 * (yl + yr)
            if abs(ym - end_y) < sp * 0.22:
                continue
            erase_mask[by : by + bh, bx : bx + bw] |= (comp.astype(np.uint8) * 255)
            slur_count += 1
        if slur_count > 0 and np.any(erase_mask):
            out[y_lo:y_hi, x_lo:x_hi] = cv2.bitwise_and(roi, cv2.bitwise_not(erase_mask))
    return out, slur_count


def _detect_local_accidental(no_staff: np.ndarray, cx: float, cy: float, sp: float) -> str:
    """
    v12: Conservative geometric detector for an explicit accidental ('#', 'b', 'n')
    directly to the left of a notehead at (cx, cy). Returns '' if absent or ambiguous.
    """
    h, w = no_staff.shape
    x0 = max(0, int(round(cx - sp * 2.35)))
    x1 = min(w, int(round(cx - sp * 0.56)))
    y0 = max(0, int(round(cy - sp * 1.40)))
    y1 = min(h, int(round(cy + sp * 1.40)))
    if x1 <= x0 + max(4, int(sp * 0.30)) or y1 <= y0 + max(8, int(sp * 0.90)):
        return ""
    patch = no_staff[y0:y1, x0:x1]
    ys, xs = np.where(patch > 0)
    if ys.size < max(12, int(sp * 1.2)):
        return ""
    # Isolate the largest connected component in the left ROI
    num, labels, stats, _ = cv2.connectedComponentsWithStats(patch, connectivity=8)
    best_lbl = -1
    best_area = 0
    for lbl in range(1, num):
        area = int(stats[lbl, cv2.CC_STAT_AREA])
        if area > best_area:
            best_area = area
            best_lbl = lbl
    if best_lbl <= 0:
        return ""
    def _is_flat_comp(lbl_id: int) -> bool:
        fbx = int(stats[lbl_id, cv2.CC_STAT_LEFT])
        fby = int(stats[lbl_id, cv2.CC_STAT_TOP])
        fbw = int(stats[lbl_id, cv2.CC_STAT_WIDTH])
        fbh = int(stats[lbl_id, cv2.CC_STAT_HEIGHT])
        if fbh < sp * 1.15 or fbh > sp * 2.90 or fbw < sp * 0.30 or fbw > sp * 1.05:
            return False
        fc = ((labels[fby : fby + fbh, fbx : fbx + fbw] == lbl_id).astype(np.uint8)) * 255
        fpad = cv2.copyMakeBorder(fc, 2, 2, 2, 2, cv2.BORDER_CONSTANT, value=0)
        fcnt, fhier = cv2.findContours(fpad, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
        fholes = []
        if fhier is not None:
            for ci, hi in enumerate(fhier[0]):
                if hi[3] != -1 and cv2.contourArea(fcnt[ci]) >= max(2.0, sp * sp * 0.015):
                    M = cv2.moments(fcnt[ci])
                    hy = (M["m01"] / M["m00"] - 2.0) if M["m00"] > 0 else fbh * 0.5
                    fholes.append(hy / float(max(1, fbh)))
        fcf = np.sum(fc > 0, axis=0) / float(max(1, fbh))
        ur = float(np.mean(fc[: max(1, fbh // 3), max(0, (2 * fbw) // 3) :] > 0))
        return float(np.max(fcf[: max(1, fbw // 3)])) >= 0.62 and ur < 0.20 and len(fholes) == 1 and fholes[0] >= 0.56

    # v13: Double flat ('bb') = two adjacent side-by-side flat glyphs in the widened left ROI
    flat_cands = []
    for lbl in range(1, num):
        if _is_flat_comp(lbl):
            flat_cands.append((int(stats[lbl, cv2.CC_STAT_LEFT]), lbl))
    if len(flat_cands) >= 2:
        flat_cands.sort(key=lambda t: t[0])
        for i in range(len(flat_cands) - 1):
            x_a, la = flat_cands[i]
            x_b, lb = flat_cands[i + 1]
            wa = int(stats[la, cv2.CC_STAT_WIDTH])
            gap = x_b - (x_a + wa)
            if -2 <= gap <= sp * 0.65:
                return "bb"

    # Re-restrict primary single-accidental candidate to the immediate left window
    bx = int(stats[best_lbl, cv2.CC_STAT_LEFT])
    by = int(stats[best_lbl, cv2.CC_STAT_TOP])
    bw = int(stats[best_lbl, cv2.CC_STAT_WIDTH])
    bh = int(stats[best_lbl, cv2.CC_STAT_HEIGHT])
    # v13: Double sharp ('##', classical 'x' saltire cross): compact ~0.75-1.35 sp square, strong diagonals, weak vertical stems, 0 holes
    if sp * 0.65 <= bw <= sp * 1.45 and sp * 0.65 <= bh <= sp * 1.45 and abs(bw - bh) <= sp * 0.45:
        xc = ((labels[by : by + bh, bx : bx + bw] == best_lbl).astype(np.uint8)) * 255
        xpad = cv2.copyMakeBorder(xc, 2, 2, 2, 2, cv2.BORDER_CONSTANT, value=0)
        _, xhier = cv2.findContours(xpad, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
        x_holes = sum(1 for hi in xhier[0] if hi[3] != -1) if xhier is not None else 0
        # Check 4 corners and center all have ink while cardinal edge midpoints are mostly empty
        ch_q = max(2, bh // 3)
        cw_q = max(2, bw // 3)
        corners_ink = (
            np.any(xc[:ch_q, :cw_q] > 0)
            and np.any(xc[:ch_q, bw - cw_q :] > 0)
            and np.any(xc[bh - ch_q :, :cw_q] > 0)
            and np.any(xc[bh - ch_q :, bw - cw_q :] > 0)
        )
        center_ink = np.any(xc[ch_q : bh - ch_q, cw_q : bw - cw_q] > 0)
        top_mid_empty = float(np.mean(xc[: max(1, bh // 4), cw_q : bw - cw_q] > 0)) < 0.25
        bot_mid_empty = float(np.mean(xc[bh - max(1, bh // 4) :, cw_q : bw - cw_q] > 0)) < 0.25
        x_fill = float(np.mean(xc > 0))
        if x_holes == 0 and corners_ink and center_ink and top_mid_empty and bot_mid_empty and 0.22 <= x_fill <= 0.68:
            return "##"
    # v13: Merged double flat ('bb'): single touching component (1.1..2.0 sp wide) with 2 lower-half holes
    if sp * 1.15 <= bh <= sp * 2.90 and sp * 0.95 <= bw <= sp * 2.05:
        mc = ((labels[by : by + bh, bx : bx + bw] == best_lbl).astype(np.uint8)) * 255
        mpad = cv2.copyMakeBorder(mc, 2, 2, 2, 2, cv2.BORDER_CONSTANT, value=0)
        mcnt, mhier = cv2.findContours(mpad, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
        mholes = []
        if mhier is not None:
            for ci, hi in enumerate(mhier[0]):
                if hi[3] != -1 and cv2.contourArea(mcnt[ci]) >= max(2.0, sp * sp * 0.015):
                    M = cv2.moments(mcnt[ci])
                    hy = (M["m01"] / M["m00"] - 2.0) if M["m00"] > 0 else bh * 0.5
                    mholes.append(hy / float(max(1, bh)))
        mcf = np.sum(mc > 0, axis=0) / float(max(1, bh))
        left_tall = float(np.max(mcf[: max(1, bw // 3)])) >= 0.62
        mid_tall = float(np.max(mcf[bw // 3 : (2 * bw) // 3])) >= 0.62
        lower_mholes = [hy for hy in mholes if hy >= 0.56]
        if left_tall and mid_tall and len(lower_mholes) == 2 and len(mholes) == 2:
            return "bb"
    if bh < sp * 1.15 or bh > sp * 2.90 or bw < sp * 0.32 or bw > sp * 1.25:
        return ""
    comp = ((labels[by : by + bh, bx : bx + bw] == best_lbl).astype(np.uint8)) * 255
    # Count internal enclosed holes
    pad = cv2.copyMakeBorder(comp, 2, 2, 2, 2, cv2.BORDER_CONSTANT, value=0)
    contours, hier = cv2.findContours(pad, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
    holes = []
    if hier is not None:
        for ci, hinfo in enumerate(hier[0]):
            if hinfo[3] != -1:
                ha = cv2.contourArea(contours[ci])
                if ha >= max(2.0, sp * sp * 0.015):
                    M = cv2.moments(contours[ci])
                    hy = (M["m01"] / M["m00"] - 2.0) if M["m00"] > 0 else bh * 0.5
                    holes.append((hy / float(max(1, bh)), ha))
    # Column and row fill profiles
    col_fill = np.sum(comp > 0, axis=0) / float(max(1, bh))
    row_fill = np.sum(comp > 0, axis=1) / float(max(1, bw))
    # Sharp ('#'): two tall vertical legs + >= 2 separated horizontal crossbar bands
    left_col_max = float(np.max(col_fill[: max(1, bw // 2)]))
    right_col_max = float(np.max(col_fill[max(0, bw // 2) :]))
    h_active = row_fill >= 0.55
    h_runs = 0
    in_run = False
    for flag in h_active:
        if flag and not in_run:
            h_runs += 1
            in_run = True
        elif not flag:
            in_run = False
    if left_col_max >= 0.75 and right_col_max >= 0.75 and h_runs >= 2:
        if len(holes) == 1 and 0.25 <= holes[0][0] <= 0.75:
            return "#"
        if bw >= sp * 0.48 and len(holes) == 0:
            return "#"
    # Upper-right ink presence separates 'b' (empty upper-right) from 'n'/'#'
    top_third = max(1, bh // 3)
    upper_right_fill = float(np.mean(comp[:top_third, max(0, (2 * bw) // 3) :] > 0))
    # Flat ('b'): tall left stem + empty upper-right + lower-half enclosed loop
    left_stem = float(np.max(col_fill[: max(1, bw // 3)])) >= 0.62
    lower_holes = [h_y for h_y, _ in holes if h_y >= 0.56]
    if left_stem and upper_right_fill < 0.20 and lower_holes and len(holes) == 1 and bw <= sp * 1.05:
        return "b"
    # Natural ('n'): central enclosed hole + taller than wide + both left and right vertical bars
    mid_holes = [h_y for h_y, _ in holes if 0.30 <= h_y <= 0.70]
    right_stem = float(np.max(col_fill[max(0, (2 * bw) // 3) :])) >= 0.45
    if mid_holes and left_stem and right_stem and len(holes) == 1 and bh >= bw * 1.45:
        return "n"
    return ""


def annotate_local_accidentals(
    no_staff: np.ndarray,
    staves: List[StaffInfo],
    notes: List[DetectedNote],
    time_sig_x: Optional[float] = None,
) -> int:
    """Apply conservative local accidental detection to notes past the staff preamble."""
    st_map = {st.index: st for st in staves}
    found = 0
    for n in notes:
        if n.pitch == "r" or len(n.pitch) < 2:
            continue
        st = st_map.get(n.staff_index)
        if st is None:
            continue
        sp = st.staff_space
        if time_sig_x is not None and n.x < time_sig_x + 1.8 * sp:
            continue
        acc = _detect_local_accidental(no_staff, n.x, n.y, sp)
        if not acc:
            continue
        letter = n.pitch[0]
        octave = n.pitch[-1]
        if not octave.isdigit():
            continue
        n.pitch = f"{letter}{acc}{octave}"
        found += 1
    return found


def apply_measure_accidentals(notes: List[DetectedNote], key_sig: str) -> int:
    """
    v11: Track explicit in-measure accidental alterations (#, b, natural) across
    each (staff_index, measure_index), resetting cleanly at barlines.
    Returns count of subsequent notes updated by an active in-measure accidental.
    """
    key_map = _KEY_SIG_ALTERATIONS.get(key_sig or "", {})
    by_sm: dict[Tuple[int, int], List[DetectedNote]] = {}
    for n in notes:
        if n.pitch == "r" or len(n.pitch) < 2:
            continue
        by_sm.setdefault((n.staff_index, n.measure_index), []).append(n)
    updated = 0
    for _key, m_notes in by_sm.items():
        m_notes.sort(key=lambda n: n.x)
        active: dict[Tuple[str, str], str] = {}
        for n in m_notes:
            p = n.pitch
            letter = p[0]
            octave = p[-1]
            acc = p[1:-1] if len(p) > 2 else ""
            if not octave.isdigit():
                continue
            slot = (letter, octave)
            key_acc = key_map.get(letter, "")
            if acc == "n":
                # Explicit natural cancels active/key accidental for the measure
                n.pitch = f"{letter}{octave}"
                active[slot] = ""
                updated += 1
            elif acc in ("#", "b", "##", "x", "bb"):
                if acc == "x":
                    acc = "##"
                    n.pitch = f"{letter}##{octave}"
                if slot in active:
                    # Keep explicit accidental as active state
                    active[slot] = acc
                elif acc != key_acc:
                    active[slot] = acc
            elif slot in active:
                target_acc = active[slot]
                new_pitch = f"{letter}{target_acc}{octave}"
                if new_pitch != n.pitch:
                    n.pitch = new_pitch
                    updated += 1
    return updated


def _duration_to_beats(dur: str, beat_unit: int = 4) -> float:
    """Convert Urtext duration token (e.g. '4', '8.', '2') into beats relative to beat_unit."""
    s = (dur or "").strip()
    dots = s.count(".")
    base_s = s.replace(".", "")
    try:
        denom = int(base_s)
    except ValueError:
        return 0.0
    if denom <= 0:
        return 0.0
    beats = float(beat_unit) / float(denom)
    mult = 1.0
    step = 0.5
    for _ in range(dots):
        mult += step
        step *= 0.5
    return beats * mult


def _event_duration_fraction(dur: str, tuplets: Optional[List[Tuple[int, int]]] = None) -> Fraction:
    """Exact rational whole-note fraction mirroring omr_solver.mjs (incl. tuplets)."""
    s = (dur or "").strip()
    dots = s.count(".")
    base_s = s.replace(".", "")
    try:
        denom = int(base_s)
    except ValueError:
        return Fraction(0, 1)
    if denom <= 0:
        return Fraction(0, 1)
    frac = Fraction(1, denom)
    if dots == 1:
        frac *= Fraction(3, 2)
    elif dots == 2:
        frac *= Fraction(7, 4)
    elif dots > 2:
        mult = Fraction(1, 1)
        step = Fraction(1, 2)
        for _ in range(dots):
            mult += step
            step /= 2
        frac *= mult
    if tuplets:
        for normal, actual in tuplets:
            if actual > 0 and normal > 0:
                frac *= Fraction(int(normal), int(actual))
    return frac


def triage_uncertain_elements(
    notes: List[DetectedNote],
    dynamics: List[dict],
    staves: List[StaffInfo],
    time_sig: str,
) -> dict:
    """
    v14 Tier-1 / Tier-2 automatic triage using exact rational math (fractions.Fraction)
    mirroring omr_solver.mjs: full-bar rest exception, pickup/closing-partial handling,
    and cost-ranked SET_DURATION / INSERT_REST repair proposals (no human tier).
    """
    num, den = 4, 4
    _norm_ts = "4/4" if time_sig == "C" else ("2/2" if time_sig == "C/" else (time_sig or "4/4"))
    try:
        num_s, den_s = _norm_ts.split("/", 1)
        n_val, d_val = int(num_s), int(den_s)
        if n_val > 0 and d_val > 0:
            num, den = n_val, d_val
    except Exception:
        pass
    expected_frac = Fraction(num, den)
    expected_beats = float(num)
    beat_unit = den

    note_cands: List[dict] = []
    by_sm: dict[Tuple[int, int], List[DetectedNote]] = {}
    for n in notes:
        by_sm.setdefault((n.staff_index, n.measure_index), []).append(n)
    for (si, mi), m_notes in sorted(by_sm.items()):
        m_notes.sort(key=lambda item: (item.x, item.y))
        for ni, n in enumerate(m_notes):
            is_double_acc = ("##" in n.pitch or "bb" in n.pitch or (len(n.pitch) >= 3 and n.pitch[1] == "x"))
            if n.confidence < 0.65 or is_double_acc:
                note_cands.append({
                    "staff_index": si,
                    "measure_index": mi,
                    "note_index_in_measure": ni,
                    "pitch": n.pitch,
                    "duration": n.duration,
                    "confidence": round(float(n.confidence), 3),
                    "reason": "rare_double_accidental" if is_double_acc else "low_note_conf",
                    "suggested_tier": "tier2a_glyph",
                })

    dyn_cands: List[dict] = []
    for d in dynamics:
        conf = int(d.get("confidence", 0))
        if conf < 50:
            dyn_cands.append({
                "staff_index": int(d.get("staff_index", 0)),
                "measure_index": int(d.get("measure_index", 0)),
                "note_index_in_measure": int(d.get("note_index_in_measure", 0)),
                "mark": d.get("mark", ""),
                "confidence": conf,
                "reason": "low_dynamic_conf",
                "suggested_tier": "tier2a_glyph",
            })

    # Per-staff measure-sum check with exact Fraction arithmetic
    by_staff_meas: dict[int, List[Tuple[int, List[DetectedNote]]]] = {}
    for (si, mi), m_notes in sorted(by_sm.items()):
        by_staff_meas.setdefault(si, []).append((mi, m_notes))

    meas_cands: List[dict] = []
    tier1_accepted_measures = 0
    _valid_dens = (1, 2, 4, 8, 16, 32)
    for si, meas_list in sorted(by_staff_meas.items()):
        pickup_frac: Optional[Fraction] = None
        last_mi = meas_list[-1][0]
        for idx_m, (mi, m_notes) in enumerate(meas_list):
            ev_fracs = [_event_duration_fraction(n.duration) for n in m_notes]
            # Full-bar rest exception: sole r:1 normalizes to measure expected duration
            if len(m_notes) == 1 and m_notes[0].pitch == "r" and m_notes[0].duration == "1":
                actual_frac = expected_frac
            else:
                actual_frac = sum(ev_fracs, Fraction(0, 1))
            delta_frac = actual_frac - expected_frac
            # Pickup (measure 0 partial) and matching closing partial
            if idx_m == 0 and mi == 0 and Fraction(0, 1) < actual_frac < expected_frac:
                pickup_frac = actual_frac
                tier1_accepted_measures += 1
                continue
            if mi == last_mi and pickup_frac is not None and (pickup_frac + actual_frac) == expected_frac:
                tier1_accepted_measures += 1
                continue
            if delta_frac == 0:
                tier1_accepted_measures += 1
                continue
            # Build cost-ranked minimal-edit proposals matching omr_solver.mjs
            proposals: List[dict] = []
            for ei, ev_f in enumerate(ev_fracs):
                target = ev_f - delta_frac
                if target > 0 and target.denominator in _valid_dens and target.numerator <= 3:
                    proposals.append({
                        "cost": 1,
                        "op": "SET_DURATION",
                        "event_index": ei,
                        "from": f"{ev_f.numerator}/{ev_f.denominator}",
                        "to": f"{target.numerator}/{target.denominator}",
                        "rationale": f"Single-symbol edit closes {delta_frac.numerator}/{delta_frac.denominator} residual",
                    })
            if delta_frac < 0:
                deficit = -delta_frac
                proposals.append({
                    "cost": 2,
                    "op": "INSERT_REST",
                    "event_index": -1,
                    "at_beat": f"{actual_frac.numerator}/{actual_frac.denominator}",
                    "duration": f"{deficit.numerator}/{deficit.denominator}",
                    "rationale": "Trailing rest preserves recognized noteheads",
                })
            proposals.sort(key=lambda p: (p["cost"], p["event_index"], p["op"]))
            has_cost1 = bool(proposals and proposals[0]["cost"] == 1)
            if has_cost1 or (delta_frac < 0 and len(m_notes) < 5):
                suggested_tier = "tier2a_glyph"
            else:
                suggested_tier = "tier2b_measure_vlm"
            obs_beats = float(actual_frac * beat_unit)
            delta_beats = round(float(delta_frac * beat_unit), 3)
            meas_cands.append({
                "staff_index": si,
                "measure_index": mi,
                "observed_beats": round(obs_beats, 3),
                "expected_beats": round(expected_beats, 3),
                "delta_beats": delta_beats,
                "actual_rational": f"{actual_frac.numerator}/{actual_frac.denominator}",
                "expected_rational": f"{expected_frac.numerator}/{expected_frac.denominator}",
                "exact_delta": f"{delta_frac.numerator}/{delta_frac.denominator}",
                "note_count": len(m_notes),
                "reason": "meter_sum_mismatch",
                "suggested_tier": suggested_tier,
                "proposals": proposals,
            })

    total_notes = len(notes)
    esc_rate = round(len(note_cands) / float(total_notes), 3) if total_notes else 0.0
    return {
        "tier1_confident_notes": total_notes - len(note_cands),
        "tier1_accepted_measures": tier1_accepted_measures,
        "tier2_note_candidates": note_cands,
        "tier2_dynamic_candidates": dyn_cands,
        "tier2_measure_candidates": meas_cands,
        "escalation_rate": esc_rate,
    }


def run_omr(
    image_path: str,
    mode: str = "engraved",
    clef: str = "auto",
    key_sig: str = "",
    overlay_path: Optional[str] = None,
    use_stage0: bool = True,
) -> dict:
    stage0_report: Optional[dict] = None
    if use_stage0 and _canonicalize_stage0 is not None:
        raw_bgr = cv2.imread(image_path, cv2.IMREAD_COLOR)
        if raw_bgr is None:
            raise FileNotFoundError(f"Could not read image: {image_path}")
        canon_ink_u8, s0_rep = _canonicalize_stage0(
            raw_bgr,
            handwritten=(mode == "handwritten"),
            apply_chirality=True,
        )
        stage0_report = s0_rep.to_dict()
        if (
            s0_rep.color_mode == "clean_gray_fastpath"
            and s0_rep.warp_bypassed
            and not s0_rep.flip_h
            and not s0_rep.rot_180
        ):
            gray = cv2.cvtColor(raw_bgr, cv2.COLOR_BGR2GRAY)
        else:
            gray = (255 - canon_ink_u8).astype(np.uint8)
    else:
        gray = cv2.imread(image_path, cv2.IMREAD_GRAYSCALE)
        if gray is None:
            raise FileNotFoundError(f"Could not read image: {image_path}")

    warnings: List[str] = []
    if pytesseract is None:
        warnings.append("pytesseract is unavailable; header, tempo, part labels, time signature, and dynamics OCR skipped.")
    gray_proc, bin_inv, skew_deg = preprocess(gray, mode)
    staves, line_h = detect_staves(bin_inv, mode)
    no_staff = remove_staves(bin_inv, staves, line_h, mode)
    detect_barlines(no_staff, staves)
    systems = group_systems(no_staff, staves)
    filter_system_barlines(staves, systems)
    time_sig, time_sig_x = detect_time_signature(no_staff, staves, bin_inv=bin_inv, warnings=warnings)
    time_sig_from_vote = False
    if time_sig_x is None and len(staves) > 1:
        votes: dict[str, int] = {}
        vote_x: dict[str, float] = {}
        for _si in range(1, min(4, len(staves))):
            _m, _tx = detect_time_signature(no_staff, [staves[_si]], bin_inv=bin_inv)
            if _m != "4/4":
                votes[_m] = votes.get(_m, 0) + 1
                if _tx is not None and _m not in vote_x:
                    vote_dx = _tx - _find_staff_opening_x(no_staff, staves[_si])
                    vote_x[_m] = _find_staff_opening_x(no_staff, staves[0]) + vote_dx
        if votes:
            time_sig = max(votes.items(), key=lambda kv: kv[1])[0]
            time_sig_from_vote = True
            if time_sig_x is None and time_sig in vote_x:
                time_sig_x = vote_x[time_sig]
    auto_clef = not clef or clef == "auto"
    per_staff_clefs = [
        detect_clef_auto(no_staff, s, warnings=warnings if i == 0 else None) if auto_clef else clef
        for i, s in enumerate(staves)
    ]
    eff_clef = per_staff_clefs[0] if per_staff_clefs else (clef if not auto_clef else "treble")
    eff_key = detect_key_signature_auto(no_staff, staves, time_sig_x, warnings=warnings) if (not key_sig or key_sig == "auto") else key_sig
    no_ledger = _remove_ledger_lines(no_staff, staves, line_h)
    no_slurs, slurs_masked = _detect_and_mask_slurs(no_ledger, staves, line_h)
    sys0 = set(systems[0]) if systems else {0}
    notes = detect_notes(no_slurs, staves, eff_clef, mode, key_sig=eff_key, per_staff_clefs=per_staff_clefs, time_sig_x=time_sig_x, system0_indices=sys0, bin_inv=bin_inv)
    stave_map = {s.index: s for s in staves}
    notes_by_sm: dict[Tuple[int, int], List[DetectedNote]] = {}
    for _n in notes:
        notes_by_sm.setdefault((_n.staff_index, _n.measure_index), []).append(_n)
    for (_si_a, _mi_a), _mn in notes_by_sm.items():
        _mn.sort(key=lambda item: (item.x, item.y))
        _prev_x: Optional[float] = None
        for _n in _mn:
            _n.accidental = detect_note_accidental(no_staff, stave_map[_si_a], _n, prev_note_x=_prev_x, mode=mode)
            _prev_x = _n.x
    resolve_measure_accidentals(notes, eff_key)
    local_accidentals = sum(1 for _n in notes if _n.accidental)
    accidentals_applied = local_accidentals
    rests = detect_quarter_rests(no_staff, staves, notes, mode, time_sig_x=time_sig_x, system0_indices=sys0)
    notes.extend(rests)
    bar_rests = detect_bar_rests(no_staff, staves, notes, mode, time_sig_x=time_sig_x, system0_indices=sys0)
    notes.extend(bar_rests)
    notes.sort(key=lambda n: (n.staff_index, n.x, n.y))
    ties = detect_ties(no_staff, staves, notes, mode=mode)
    slurs = detect_slurs(no_staff, staves, notes, mode=mode, existing_ties=ties)
    articulations = detect_articulations(no_staff, staves, notes, mode=mode)
    hairpins = detect_hairpins(no_staff, staves, notes, mode=mode)
    ornaments = detect_ornaments(gray_proc, no_staff, staves, notes, mode=mode)
    with ThreadPoolExecutor(max_workers=4) as _ocr_pool:
        _f_hdr = _ocr_pool.submit(ocr_header_metadata, gray_proc, staves)
        _f_tempo = _ocr_pool.submit(ocr_tempo_marking, gray_proc, bin_inv, no_staff, staves)
        _f_parts = _ocr_pool.submit(ocr_part_labels, gray_proc, bin_inv, no_staff, staves, systems)
        _f_dyn = _ocr_pool.submit(ocr_dynamics, gray_proc, bin_inv, no_staff, staves, mode=mode)
        hdr_meta = _f_hdr.result()
        tempo_text, tempo_bpm = _f_tempo.result()
        part_labels = _f_parts.result()
        raw_dynamics = _f_dyn.result()
    title = hdr_meta["title"]
    if not part_labels and hdr_meta["part_header"]:
        part_labels = [hdr_meta["part_header"]]
    dynamics = attach_dynamics_to_notes(raw_dynamics, notes, staves)
    triage = triage_uncertain_elements(notes, dynamics, staves, time_sig)
    dsl = emit_dsl(
        title, eff_clef, staves, notes, mode,
        key_sig=eff_key, time_sig=time_sig,
        systems=systems, per_staff_clefs=per_staff_clefs,
        subtitle=hdr_meta["subtitle"],
        composer=hdr_meta["composer"],
        tempo_bpm=tempo_bpm,
        tempo_text=tempo_text,
        part_labels=part_labels,
        dynamics=dynamics,
        slurs=[asdict(s) for s in slurs],
        articulations=[asdict(a) for a in articulations],
        hairpins=[asdict(hp) for hp in hairpins],
        ornaments=[asdict(o) for o in ornaments],
    )

    if overlay_path:
        draw_debug_overlay(gray_proc, staves, notes, overlay_path)

    if not staves:
        warnings.append("No 5-line staves detected. Check framing, lighting, or try --mode camera / handwritten.")
    low_conf = sum(1 for n in notes if n.confidence < 0.65)
    if low_conf > 0:
        warnings.append(f"{low_conf}/{len(notes)} detected noteheads have confidence < 0.65 — review highlighted overlay.")
    if staves and time_sig_x is None and not time_sig_from_vote:
        warnings.append("Time signature not detected in preamble; defaulted to 4/4 — verify meter.")
    if mode == "handwritten":
        warnings.append("Handwritten mode uses classical CV heuristics in v10; verify all pitches, accidentals, beams, and rhythms.")

    return {
        "image": os.path.abspath(image_path),
        "mode": mode,
        "clef": eff_clef,
        "per_staff_clefs": per_staff_clefs,
        "systems": systems,
        "key_sig": eff_key,
        "time_sig": time_sig,
        "title": title,
        "subtitle": hdr_meta["subtitle"],
        "composer": hdr_meta["composer"],
        "tempo_text": tempo_text,
        "tempo_bpm": tempo_bpm,
        "part_labels": part_labels,
        "omr_version": _OMR_VERSION,
        "dynamics": dynamics,
        "slurs_masked": slurs_masked,
        "local_accidentals": local_accidentals,
        "accidentals_applied": accidentals_applied,
        "triage": triage,
        "ties": ties,
        "slurs": [asdict(s) for s in slurs],
        "articulations": [asdict(a) for a in articulations],
        "hairpins": [asdict(hp) for hp in hairpins],
        "ornaments": [asdict(o) for o in ornaments],
        "image_size": [int(gray.shape[1]), int(gray.shape[0])],
        "stage0": stage0_report,
        "skew_angle_deg": skew_deg,
        "staff_line_thickness_px": line_h,
        "stave_count": len(staves),
        "barline_count": sum(len(s.barlines_x) for s in staves),
        "note_count": len(notes),
        "mean_confidence": round(float(np.mean([n.confidence for n in notes])), 3) if notes else 0.0,
        "warnings": warnings,
        "staves": [asdict(s) for s in staves],
        "notes": [asdict(n) for n in notes],
        "dsl": dsl,
    }


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Urtext Studio OMR v10 (engraved, camera, handwritten)")
    ap.add_argument("image", help="Path to input sheet music image (PNG/JPG)")
    ap.add_argument("--mode", choices=["engraved", "camera", "handwritten"], default="engraved")
    ap.add_argument("--clef", choices=["auto"] + sorted(_CLEF_BOTTOM_STEP.keys()), default="auto")
    ap.add_argument("--key", default="", help="Optional key signature for sharp/flat pitch mapping (e.g. D, G, F, Bb)")
    ap.add_argument("--out", help="Write generated Urtext DSL to this file")
    ap.add_argument("--json", dest="json_out", help="Write full JSON analysis report to this file")
    ap.add_argument("--debug-overlay", help="Write visual QA overlay PNG to this path")
    ap.add_argument("--no-stage0", action="store_true", help="Disable Stage 0 canonicalization pre-pass")
    args = ap.parse_args(argv)

    result = run_omr(
        args.image,
        mode=args.mode,
        clef=args.clef,
        key_sig=args.key,
        overlay_path=args.debug_overlay,
        use_stage0=(not args.no_stage0),
    )
    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(result["dsl"])
    if args.json_out:
        with open(args.json_out, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=2)

    print(
        f"OMR [{result['mode']}] {os.path.basename(args.image)}: "
        f"staves={result['stave_count']} barlines={result['barline_count']} "
        f"notes={result['note_count']} skew={result['skew_angle_deg']:+.2f}deg "
        f"mean_conf={result['mean_confidence']:.2f} title={result['title']!r}"
    )
    for w in result["warnings"]:
        print(f"  [WARN] {w}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
