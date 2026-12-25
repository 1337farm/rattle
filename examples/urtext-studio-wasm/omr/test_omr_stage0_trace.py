#!/usr/bin/env python3
"""Unit tests for Stage 0 Sub-Pixel Vector Path Tracing (`omr_stage0_trace.py`)."""

from __future__ import annotations

import math
import unittest

import cv2
import numpy as np

from omr_stage0_trace import (
    RDP_EPSILON_SP,
    classify_stroke_sp,
    rdp_simplify_sp,
    trace_canonical_ink_strokes,
)


class TestOmrStage0Trace(unittest.TestCase):
    def test_rdp_simplifies_collinear_and_preserves_corners(self) -> None:
        # Collinear line with 50 points simplifies down to exactly 2 endpoints
        line = [(float(i) * 0.1, 2.0 + 0.05 * i) for i in range(50)]
        simp = rdp_simplify_sp(line, eps_sp=RDP_EPSILON_SP)
        self.assertEqual(len(simp), 2)
        self.assertEqual(simp[0], line[0])
        self.assertEqual(simp[-1], line[-1])

        # Sharp corner (L-shape) keeps the corner vertex
        corner = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (2.0, 2.0)]
        simp_c = rdp_simplify_sp(corner, eps_sp=RDP_EPSILON_SP)
        self.assertEqual(len(simp_c), 3)
        self.assertEqual(simp_c[1], (2.0, 0.0))

    def test_trace_classifies_stem_beam_slur_notehead_and_dot_in_sp_units(self) -> None:
        sp = 16.0
        canvas = np.zeros((220, 420), dtype=np.uint8)

        # 1. Vertical stem (height = 3.0 sp = 48 px, width = 2 px)
        cv2.rectangle(canvas, (30, 30), (32, 78), 255, -1)

        # 2. Tilted notehead ellipse (/) at (90, 60)
        cv2.ellipse(canvas, (90, 60), (10, 7), -25.0, 0, 360, 255, -1)

        # 3. Augmentation dot (radius 3 px -> diameter 0.375 sp)
        cv2.circle(canvas, (140, 60), 3, 255, -1)

        # 4. Straight angled beam (width = 4.5 sp = 72 px, thickness = 6 px)
        beam_pts = np.array([[180, 50], [252, 42], [252, 48], [180, 56]], dtype=np.int32)
        cv2.fillPoly(canvas, [beam_pts], 255)

        # 5. Curved slur arc (width = 5.0 sp = 80 px, sagitta = 16 px -> ratio 0.20)
        slur_pts = []
        for x in range(280, 361, 2):
            t = (x - 280) / 80.0
            y = int(round(130 - 18.0 * math.sin(math.pi * t)))
            slur_pts.append([x, y])
        cv2.polylines(canvas, [np.array(slur_pts, dtype=np.int32)], False, 255, 2)

        strokes = trace_canonical_ink_strokes(canvas, sp=sp)
        kinds = {s.kind for s in strokes}
        self.assertIn("stem_or_barline", kinds)
        self.assertIn("notehead", kinds)
        self.assertIn("dot", kinds)
        self.assertIn("beam", kinds)
        self.assertIn("slur_or_tie", kinds)

        # Verify notehead tilt chirality (negative angle for canonical `/`)
        nh = [s for s in strokes if s.kind == "notehead"][0]
        self.assertLess(nh.tilt_deg, -10.0)

        # Verify zero raw pixel coordinate keys in serialized output
        for s in strokes:
            d = s.to_dict()
            for k in d:
                self.assertNotIn("px", k.lower())

    def test_classify_stroke_parity_cases(self) -> None:
        self.assertEqual(classify_stroke_sp(12.0, 0.15, 1.8, 0.0, 0.9), "staff_line")
        self.assertEqual(classify_stroke_sp(0.18, 3.0, 0.54, 0.0, 0.9), "stem_or_barline")
        self.assertEqual(classify_stroke_sp(1.1, 0.85, 0.72, 0.0, 0.77), "notehead")
        self.assertEqual(classify_stroke_sp(0.32, 0.32, 0.08, 0.0, 0.78), "dot")
        self.assertEqual(classify_stroke_sp(4.5, 0.6, 2.0, 0.01, 0.74), "beam")
        self.assertEqual(classify_stroke_sp(5.0, 1.4, 1.1, 0.20, 0.16), "slur_or_tie")


if __name__ == "__main__":
    unittest.main()
