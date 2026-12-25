#!/usr/bin/env python3
"""OMR Stage 0 Hybrid Sub-Pixel Vector Path Tracing (Wave 28 — Directive 5).

Extracts sub-pixel contours from canonical soft-ink (`sp = 16 px/sp`), simplifies
with Ramer-Douglas-Peucker (`epsilon = 0.08 sp`), computes sagitta curvature &
stroke classification strictly in staff-relative (`sp`) units — NEVER emitting
raw pixel coordinates into downstream symbolic structures.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass
import math
from typing import Dict, List, Tuple

import cv2
import numpy as np

RDP_EPSILON_SP = 0.08
MIN_STEM_LEN_SP = 1.8
MAX_STEM_WIDTH_SP = 0.35
MIN_BEAM_LEN_SP = 1.4
SLUR_MIN_SAGITTA_RATIO = 0.08


@dataclass
class TracedStroke:
    kind: str  # "staff_line" | "stem_or_barline" | "beam" | "slur_or_tie" | "notehead" | "dot" | "unknown"
    cx_sp: float
    cy_sp: float
    width_sp: float
    height_sp: float
    area_sp2: float
    fill_ratio: float
    sagitta_ratio: float
    tilt_deg: float
    vertex_count: int
    points_sp: List[Tuple[float, float]]

    def to_dict(self) -> Dict[str, object]:
        return asdict(self)


def _point_segment_dist_sq(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    dx = bx - ax
    dy = by - ay
    len_sq = dx * dx + dy * dy
    if len_sq <= 1e-12:
        ex, ey = px - ax, py - ay
        return ex * ex + ey * ey
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / len_sq))
    ex = px - (ax + t * dx)
    ey = py - (ay + t * dy)
    return ex * ex + ey * ey


def rdp_simplify_sp(pts_sp: List[Tuple[float, float]], eps_sp: float = RDP_EPSILON_SP) -> List[Tuple[float, float]]:
    """Iterative (stack-bounded) Ramer-Douglas-Peucker simplification in `sp` units."""
    n = len(pts_sp)
    if n <= 2:
        return list(pts_sp)
    keep = [False] * n
    keep[0] = True
    keep[n - 1] = True
    eps_sq = eps_sp * eps_sp
    stack: List[Tuple[int, int]] = [(0, n - 1)]
    while stack:
        a, b = stack.pop()
        if b <= a + 1:
            continue
        ax, ay = pts_sp[a]
        bx, by = pts_sp[b]
        max_d2 = -1.0
        max_idx = a
        for k in range(a + 1, b):
            px, py = pts_sp[k]
            d2 = _point_segment_dist_sq(px, py, ax, ay, bx, by)
            if d2 > max_d2:
                max_d2 = d2
                max_idx = k
        if max_d2 > eps_sq and a < max_idx < b:
            keep[max_idx] = True
            stack.append((a, max_idx))
            stack.append((max_idx, b))
    return [pts_sp[i] for i in range(n) if keep[i]]


def classify_stroke_sp(
    width_sp: float,
    height_sp: float,
    area_sp2: float,
    sagitta_ratio: float,
    fill_ratio: float,
) -> str:
    """Classify traced contour strictly from staff-relative (`sp`) invariants (parity with `omr_path_trace_core.rt`)."""
    if width_sp <= 0.45 and height_sp <= 0.45 and 0.015 <= area_sp2 <= 0.28:
        return "dot"
    if width_sp >= 6.0 and height_sp <= 0.40:
        return "staff_line"
    if height_sp >= MIN_STEM_LEN_SP and width_sp <= MAX_STEM_WIDTH_SP:
        return "stem_or_barline"
    if 0.55 <= width_sp <= 1.85 and 0.45 <= height_sp <= 1.45 and fill_ratio >= 0.45:
        return "notehead"
    if width_sp >= MIN_BEAM_LEN_SP and sagitta_ratio >= SLUR_MIN_SAGITTA_RATIO and fill_ratio < 0.45:
        return "slur_or_tie"
    if width_sp >= MIN_BEAM_LEN_SP and height_sp <= 1.6 and sagitta_ratio < SLUR_MIN_SAGITTA_RATIO:
        return "beam"
    return "unknown"


def _compute_arc_sagitta_ratio(pts_sp: List[Tuple[float, float]]) -> float:
    """Measure normalized bow height (sagitta / chord) between extreme horizontal endpoints."""
    if len(pts_sp) < 3:
        return 0.0
    left = min(pts_sp, key=lambda p: p[0])
    right = max(pts_sp, key=lambda p: p[0])
    chord = math.hypot(right[0] - left[0], right[1] - left[1])
    if chord < 1e-4:
        return 0.0
    # Compare upper and lower contour medians along the chord midpoint band
    mid_x = 0.5 * (left[0] + right[0])
    band = [p for p in pts_sp if abs(p[0] - mid_x) <= 0.20 * chord]
    if not band:
        return 0.0
    # Signed distance of contour midpoint center from chord line
    mid_y_chord = 0.5 * (left[1] + right[1])
    mid_y_center = 0.5 * (min(p[1] for p in band) + max(p[1] for p in band))
    sagitta = abs(mid_y_center - mid_y_chord)
    return sagitta / chord


def trace_canonical_ink_strokes(
    ink_u8: np.ndarray,
    sp: float,
    *,
    threshold: int = 90,
    origin_y_px: float = 0.0,
    eps_sp: float = RDP_EPSILON_SP,
) -> List[TracedStroke]:
    """Trace sub-pixel contours on canonical soft ink (`0=bg, 255=ink`) and return `sp`-normalized primitives."""
    if sp <= 0.0 or ink_u8.size == 0:
        return []
    inv_sp = 1.0 / float(sp)
    bin_u8 = (ink_u8 >= threshold).astype(np.uint8) * 255
    cnts, _ = cv2.findContours(bin_u8, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)

    strokes: List[TracedStroke] = []
    for cnt in cnts:
        if len(cnt) < 3:
            continue
        x, y, bw, bh = cv2.boundingRect(cnt)
        area_px = float(cv2.contourArea(cnt))
        if area_px < 1.0:
            area_px = float(max(1, bw * bh))
        width_sp = float(bw) * inv_sp
        height_sp = float(bh) * inv_sp
        area_sp2 = area_px * inv_sp * inv_sp
        fill_ratio = min(1.0, area_px / max(1.0, float(bw * bh)))

        pts_raw = [(float(pt[0][0]) * inv_sp, (float(pt[0][1]) - origin_y_px) * inv_sp) for pt in cnt]
        pts_simp = rdp_simplify_sp(pts_raw, eps_sp=eps_sp)
        sagitta_ratio = _compute_arc_sagitta_ratio(pts_raw)

        m = cv2.moments(cnt)
        if m["m00"] > 1e-6:
            cx_sp = (m["m10"] / m["m00"]) * inv_sp
            cy_sp = ((m["m01"] / m["m00"]) - origin_y_px) * inv_sp
            tilt_deg = 0.5 * math.degrees(math.atan2(2.0 * m["mu11"], m["mu20"] - m["mu02"]))
        else:
            cx_sp = (x + 0.5 * bw) * inv_sp
            cy_sp = ((y + 0.5 * bh) - origin_y_px) * inv_sp
            tilt_deg = 0.0

        kind = classify_stroke_sp(width_sp, height_sp, area_sp2, sagitta_ratio, fill_ratio)
        strokes.append(
            TracedStroke(
                kind=kind,
                cx_sp=round(cx_sp, 4),
                cy_sp=round(cy_sp, 4),
                width_sp=round(width_sp, 4),
                height_sp=round(height_sp, 4),
                area_sp2=round(area_sp2, 4),
                fill_ratio=round(fill_ratio, 4),
                sagitta_ratio=round(sagitta_ratio, 4),
                tilt_deg=round(tilt_deg, 2),
                vertex_count=len(pts_simp),
                points_sp=[(round(px, 4), round(py, 4)) for px, py in pts_simp],
            )
        )
    return strokes
