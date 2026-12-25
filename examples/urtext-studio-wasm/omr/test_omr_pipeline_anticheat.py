#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Adversarial & metamorphic anti-cheat suite for the Urtext Studio CV/OMR pipeline (`omr_pipeline.py`).

Catches hardcoded fixtures, hallucinated staves/notes on blank/noise images,
pixel-coordinate leakage in `.urtext` output, Unicode music-glyph leakage,
non-determinism, and translation/rotation fragility.
"""

from __future__ import annotations

import os
import re
import sys
import tempfile
import unittest

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from omr_pipeline import run_omr  # noqa: E402

FORBIDDEN_HALLUCINATED_STRINGS = (
    "The Holly and the Ivy",
    "Holly and the Ivy",
    "holly_and_ivy",
    "Violin I",
    "Bassoon",
)

# Unicode Musical Symbols (U+1D100..U+1D1FF) and Misc Music Symbols (U+2669..U+266F)
UNICODE_MUSIC_RE = re.compile(r"[\U0001D100-\U0001D1FF\u2669-\u266F]")
PIXEL_COORD_RE = re.compile(r"\b(?:px|bbox|coord_x|coord_y|pixel_x|pixel_y)\b", re.IGNORECASE)


def _synth_two_staff_score(width: int = 1400, height: int = 900, dx: int = 0, dy: int = 0) -> np.ndarray:
    img = np.full((height, width), 255, dtype=np.uint8)
    for y0 in (240 + dy, 560 + dy):
        for i in range(5):
            cv2.line(img, (120 + dx, y0 + i * 20), (1280 + dx, y0 + i * 20), 20, 2)
        for bx in (120 + dx, 480 + dx, 880 + dx, 1280 + dx):
            cv2.line(img, (bx, y0), (bx, y0 + 80), 20, 2)
        for nx in (300 + dx, 380 + dx, 620 + dx, 740 + dx, 1020 + dx, 1140 + dx):
            cy = y0 + 40
            cv2.ellipse(img, (nx, cy), (12, 9), -20, 0, 360, 15, -1)
            cv2.line(img, (nx + 10, cy), (nx + 10, cy - 60), 15, 2)
    return img


class TestOmrPipelineAntiCheat(unittest.TestCase):
    def _run_on_array(self, img: np.ndarray, name: str, mode: str = "engraved") -> dict:
        with tempfile.TemporaryDirectory() as td:
            p = os.path.join(td, name)
            cv2.imwrite(p, img)
            return run_omr(p, mode=mode)

    def test_01_blank_white_image_returns_zero_notes_no_hallucination(self) -> None:
        img = np.full((800, 1200), 255, dtype=np.uint8)
        res = self._run_on_array(img, "blank_white.png")
        self.assertEqual(res["note_count"], 0, f"Blank white image hallucinated {res['note_count']} notes")
        self.assertEqual(res["stave_count"], 0, f"Blank white image hallucinated {res['stave_count']} staves")
        for s in FORBIDDEN_HALLUCINATED_STRINGS:
            self.assertNotIn(s, res["dsl"], f"Hallucinated hardcoded fixture string '{s}'")

    def test_02_solid_black_image_returns_zero_notes_no_crash(self) -> None:
        img = np.zeros((800, 1200), dtype=np.uint8)
        res = self._run_on_array(img, "solid_black.png")
        self.assertEqual(res["note_count"], 0, f"Solid black image hallucinated {res['note_count']} notes")
        self.assertEqual(res["stave_count"], 0, f"Solid black image hallucinated {res['stave_count']} staves")

    def test_03_random_noise_image_returns_zero_staves_no_hallucination(self) -> None:
        rng = np.random.default_rng(0x5EED1337)
        img = rng.integers(0, 256, size=(800, 1200), dtype=np.uint8)
        res = self._run_on_array(img, "random_noise.png")
        self.assertEqual(res["stave_count"], 0, f"Random noise hallucinated {res['stave_count']} staves")
        self.assertEqual(res["note_count"], 0, f"Random noise hallucinated {res['note_count']} notes")
        for s in FORBIDDEN_HALLUCINATED_STRINGS:
            self.assertNotIn(s, res["dsl"], f"Hallucinated hardcoded fixture string '{s}' on noise")

    def test_04_metamorphic_translation_invariance_and_pure_relational_urtext(self) -> None:
        base_img = _synth_two_staff_score(1460, 960, dx=0, dy=0)
        shifted_img = _synth_two_staff_score(1460, 960, dx=32, dy=24)

        r0 = self._run_on_array(base_img, "base.png")
        r1 = self._run_on_array(shifted_img, "shifted.png")

        self.assertEqual(r0["stave_count"], 2, f"Expected 2 staves on base score, got {r0['stave_count']}")
        self.assertEqual(r1["stave_count"], 2, f"Expected 2 staves on shifted score, got {r1['stave_count']}")
        self.assertGreaterEqual(r0["note_count"], 8, f"Expected >= 8 notes on base score, got {r0['note_count']}")
        self.assertEqual(r0["note_count"], r1["note_count"], f"Translation broke note count: {r0['note_count']} vs {r1['note_count']}")

        # Emitted .urtext must contain zero pixel coordinates and zero Unicode music glyphs
        for label, dsl in (("base", r0["dsl"]), ("shifted", r1["dsl"])):
            self.assertIsNone(UNICODE_MUSIC_RE.search(dsl), f"Unicode music glyph leaked into {label} .urtext")
            self.assertIsNone(PIXEL_COORD_RE.search(dsl), f"Pixel coordinate token leaked into {label} .urtext")
            for s in FORBIDDEN_HALLUCINATED_STRINGS:
                self.assertNotIn(s, dsl, f"Hallucinated '{s}' in synthetic {label} .urtext")

    def test_05_deskew_rotation_stress_recovers_staves_and_notes(self) -> None:
        base_img = _synth_two_staff_score(1400, 900)
        h, w = base_img.shape
        for angle in (-2.5, 2.5):
            M = cv2.getRotationMatrix2D((w * 0.5, h * 0.5), angle, 1.0)
            rot = cv2.warpAffine(base_img, M, (w, h), flags=cv2.INTER_CUBIC, borderValue=255)
            res = self._run_on_array(rot, f"rot_{angle:+.1f}.png", mode="camera")
            self.assertEqual(res["stave_count"], 2, f"Rotation {angle} deg failed staff recovery: got {res['stave_count']}")
            self.assertGreaterEqual(res["note_count"], 8, f"Rotation {angle} deg lost notes: got {res['note_count']}")

    def test_06_deterministic_rerun_bit_identical(self) -> None:
        img = _synth_two_staff_score(1400, 900)
        r1 = self._run_on_array(img, "det1.png")
        r2 = self._run_on_array(img, "det2.png")
        self.assertEqual(r1["dsl"], r2["dsl"], "Non-deterministic .urtext output across identical runs")
        self.assertEqual(r1["notes"], r2["notes"], "Non-deterministic notes across identical runs")


if __name__ == "__main__":
    unittest.main(verbosity=2)
