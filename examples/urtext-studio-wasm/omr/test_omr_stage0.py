#!/usr/bin/env python3
"""Stage 0 Canonicalization Torture Test Suite (Gates G1a–G6).

Verifies `examples/urtext-studio-wasm/omr/omr_stage0.py` against all directives in
`OMR_STAGE0_DIRECTIVE.md` and the Wave 26 Dueling-Agent Consensus.
"""

from __future__ import annotations

import math
import unittest

import cv2
import numpy as np

from omr_stage0 import (
    canonicalize_stage0,
    compute_chroma_weight,
    resample_lanczos3_clamped,
    score_5line_comb,
)


def _render_synthetic_score(
    w: int = 480,
    h: int = 240,
    sp: int = 14,
    staff_y0s: tuple[int, ...] = (60, 150),
    *,
    bg_bgr: tuple[int, int, int] = (255, 255, 255),
    line_bgr: tuple[int, int, int] = (0, 0, 0),
    note_bgr: tuple[int, int, int] = (0, 0, 0),
    add_notes: bool = True,
    add_dots: bool = False,
    curl_amp_px: float = 0.0,
    curl_wavelength_sp: float = 18.0,
    x_margin: int = 24,
) -> np.ndarray:
    """Render a crisp synthetic multi-staff score with optional notes, dots, and physical curl."""
    img = np.full((h, w, 3), bg_bgr, dtype=np.uint8)
    xs = np.arange(x_margin, w - x_margin, dtype=np.float64)
    for sy0 in staff_y0s:
        for k in range(5):
            y_base = sy0 + k * sp
            for x in xs:
                dy = (
                    curl_amp_px * math.sin(2.0 * math.pi * (x - x_margin) / (curl_wavelength_sp * sp))
                    if curl_amp_px != 0.0
                    else 0.0
                )
                yy = int(round(y_base + dy))
                if 0 <= yy < h:
                    img[yy : min(h, yy + max(1, sp // 8)), int(x)] = line_bgr
        if add_notes:
            # Place 4 well-spaced quarter notes with canonical stem-up-right (d) & tilted notehead (/)
            for ni in range(4):
                nx = x_margin + int(round((ni + 1) * (w - 2 * x_margin) / 5.0))
                dy = (
                    curl_amp_px * math.sin(2.0 * math.pi * (nx - x_margin) / (curl_wavelength_sp * sp))
                    if curl_amp_px != 0.0
                    else 0.0
                )
                ny = int(round(sy0 + 2.5 * sp + dy))
                ax_a = max(3, int(round(0.62 * sp)))
                ax_b = max(2, int(round(0.42 * sp)))
                cv2.ellipse(img, (nx, ny), (ax_a, ax_b), -25.0, 0, 360, note_bgr, -1, cv2.LINE_AA)
                # Canonical upward stem on the RIGHT side of the notehead
                stem_x = min(w - 2, nx + max(2, int(round(0.50 * sp))))
                stem_top = max(2, ny - int(round(2.7 * sp)))
                cv2.line(img, (stem_x, ny), (stem_x, stem_top), note_bgr, max(1, sp // 7), cv2.LINE_AA)
                if add_dots:
                    dx = min(w - 2, nx + int(round(1.05 * sp)))
                    dot_r = max(2, int(round(0.18 * sp)))
                    cv2.circle(img, (dx, ny), dot_r, note_bgr, -1, cv2.LINE_AA)
    return img


class TestOmrStage0Gates(unittest.TestCase):
    # ------------------------------------------------------------------
    # G1a: Skew (+12 deg), compound nested rotation, 90 deg, book curl
    # ------------------------------------------------------------------
    def test_g1a_skew_12_deg_rectified(self) -> None:
        base = _render_synthetic_score(w=520, h=300, sp=14, staff_y0s=(80, 180))
        M = cv2.getRotationMatrix2D((260.0, 150.0), 12.0, 1.0)
        skewed = cv2.warpAffine(base, M, (520, 300), flags=cv2.INTER_LINEAR, borderValue=(255, 255, 255))
        canon, rep = canonicalize_stage0(skewed, apply_chirality=False)
        self.assertFalse(rep.axis_rotated_90)
        # To rectify a +12 deg CCW rotated image, Stage 0 must rotate by ~-12 deg
        self.assertLess(abs(rep.rot_deg - (-12.0)), 0.75, f"rot_deg={rep.rot_deg}")
        self.assertEqual(rep.resample_passes, 1)
        # Re-measuring comb on canonical output should peak near 0 deg
        proj = np.mean(canon.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj, int(round(rep.sp_canonical))), 30.0)

    def test_g1a_compound_nested_rotation_ignores_crooked_outer_border(self) -> None:
        # Content at -1.5 deg inside a crooked outer border frame tilted at +5 deg
        base = _render_synthetic_score(w=520, h=300, sp=14, staff_y0s=(80, 180), x_margin=60)
        M_content = cv2.getRotationMatrix2D((260.0, 150.0), -1.5, 1.0)
        rot_img = cv2.warpAffine(base, M_content, (520, 300), flags=cv2.INTER_LINEAR, borderValue=(255, 255, 255))
        # Draw a thick dark crooked border box at +5 deg that would fool Hough/border-quad deskewers
        pts = np.array([[20, 20], [500, 35], [490, 280], [10, 265]], dtype=np.int32)
        cv2.polylines(rot_img, [pts], True, (20, 20, 20), 6)
        _, rep = canonicalize_stage0(rot_img, apply_chirality=False)
        # Must track the -1.5 deg staves (rectify by +1.5 deg), NOT the +5 deg border
        self.assertLess(abs(rep.rot_deg - 1.5), 0.75, f"rot_deg={rep.rot_deg}")

    def test_g1a_rotated_90_sideways_recovered(self) -> None:
        base = _render_synthetic_score(w=480, h=240, sp=14, staff_y0s=(60, 145))
        sideways = cv2.rotate(base, cv2.ROTATE_90_COUNTERCLOCKWISE)
        canon, rep = canonicalize_stage0(sideways, apply_chirality=False)
        self.assertTrue(rep.axis_rotated_90)
        self.assertEqual(rep.resample_passes, 1)
        proj = np.mean(canon.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj, int(round(rep.sp_canonical))), 30.0)

    def test_g1a_sinusoidal_book_spine_curl_straightened(self) -> None:
        curled = _render_synthetic_score(
            w=540, h=260, sp=14, staff_y0s=(70, 160), curl_amp_px=5.5, curl_wavelength_sp=22.0
        )
        canon, rep = canonicalize_stage0(curled, apply_chirality=False)
        self.assertGreater(rep.curl_max_sp, 0.20, f"expected curl > 0.20 sp, got {rep.curl_max_sp}")
        self.assertEqual(rep.resample_passes, 1)
        # After straightening, the global horizontal projection 5-line comb must be strong
        proj = np.mean(canon.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj, int(round(rep.sp_canonical))), 25.0)

    # ------------------------------------------------------------------
    # G1b: Deliberate musical wavy lines (trills / vibrato) NOT flattened
    # ------------------------------------------------------------------
    def test_g1b_trill_wave_preserved_unflattened(self) -> None:
        img = _render_synthetic_score(w=480, h=240, sp=14, staff_y0s=(80, 165))
        # Draw a short-wavelength trill squiggle (lambda = 1.5 sp = 21 px, A = 3.5 px) above staff 1
        trill_y0 = 42
        pts = []
        for x in range(120, 320, 2):
            yy = int(round(trill_y0 + 3.5 * math.sin(2.0 * math.pi * x / 21.0)))
            pts.append([x, yy])
        cv2.polylines(img, [np.array(pts, dtype=np.int32)], False, (0, 0, 0), 2)
        canon, rep = canonicalize_stage0(img, apply_chirality=False)
        self.assertLess(rep.curl_max_sp, 0.15)
        self.assertTrue(rep.warp_bypassed)
        # Verify the trill's vertical amplitude in the canonical image is intact (>= 5 px span)
        trill_band = canon[32:54, 120:320] > 80
        ys_ink = np.where(trill_band)[0]
        self.assertGreater(int(ys_ink.max() - ys_ink.min()), 5)

    # ------------------------------------------------------------------
    # G2: Single-pass resample + low-DPI upscale + zero overshoot clamp
    # ------------------------------------------------------------------
    def test_g2_low_dpi_upscale_single_pass_and_zero_overshoot(self) -> None:
        # Low-DPI score with sp=6 px, rotated 4.3 deg -> must upscale in a SINGLE pass
        low = _render_synthetic_score(w=260, h=140, sp=6, staff_y0s=(30, 82), add_notes=False)
        M = cv2.getRotationMatrix2D((130.0, 70.0), 4.3, 1.0)
        low_rot = cv2.warpAffine(low, M, (260, 140), flags=cv2.INTER_LINEAR, borderValue=(255, 255, 255))
        _, rep = canonicalize_stage0(low_rot, apply_chirality=False)
        self.assertEqual(rep.resample_passes, 1)
        self.assertGreater(rep.scale_applied, 1.8)
        self.assertGreaterEqual(rep.sp_canonical, 13.0)

        # Direct unit test of clamped Lanczos overshoot bound on a hard step edge [0, 200]
        step = np.zeros((32, 32), dtype=np.float32)
        step[:, 16:] = 200.0
        gx, gy = np.meshgrid(np.linspace(8.25, 23.75, 32, dtype=np.float32), np.arange(32, dtype=np.float32))
        out = resample_lanczos3_clamped(step, gx, gy)
        self.assertGreaterEqual(float(out.min()), 0.0)
        self.assertLessEqual(float(out.max()), 200.0)

    # ------------------------------------------------------------------
    # G3: Dark mode, Christmas colors, diagonal rainbow bg & lines, sepia control
    # ------------------------------------------------------------------
    def test_g3_inverted_dark_mode_white_on_black(self) -> None:
        dark = _render_synthetic_score(
            w=480, h=240, sp=14, staff_y0s=(60, 145), bg_bgr=(12, 12, 12), line_bgr=(245, 245, 245), note_bgr=(245, 245, 245)
        )
        canon, rep = canonicalize_stage0(dark, apply_chirality=False)
        self.assertEqual(rep.color_mode, "inverted_dark")
        self.assertFalse(rep.gutter_masked)
        proj = np.mean(canon.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj, int(round(rep.sp_canonical))), 30.0)

    def test_g3_xmas_red_lines_green_notes_and_rainbow_gradients(self) -> None:
        # 1. Christmas theme: red staff lines + green notes on warm cream paper
        xmas = _render_synthetic_score(
            w=480, h=240, sp=14, staff_y0s=(60, 145), bg_bgr=(230, 245, 250), line_bgr=(30, 30, 210), note_bgr=(35, 165, 35)
        )
        canon_x, rep_x = canonicalize_stage0(xmas, apply_chirality=False)
        self.assertGreater(rep_x.w_c_used, 0.55)
        proj_x = np.mean(canon_x.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj_x, int(round(rep_x.sp_canonical))), 30.0)

        # 2. Diagonal rainbow background + dark ink
        h, w = 240, 480
        yy, xx = np.mgrid[0:h, 0:w]
        hue = ((xx + yy) * 180 / (w + h)).astype(np.uint8)
        hsv = np.stack([hue, np.full((h, w), 140, dtype=np.uint8), np.full((h, w), 235, dtype=np.uint8)], axis=-1)
        rainbow_bg = cv2.cvtColor(hsv, cv2.COLOR_HSV2BGR)
        # Overlay black staves on rainbow background
        mask_score = _render_synthetic_score(w=w, h=h, sp=14, staff_y0s=(60, 145))
        ink_px = mask_score[:, :, 0] < 128
        rainbow_bg[ink_px] = (20, 20, 20)
        canon_r, rep_r = canonicalize_stage0(rainbow_bg, apply_chirality=False)
        proj_r = np.mean(canon_r.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj_r, int(round(rep_r.sp_canonical))), 25.0)

        # 3. Rainbow-gradient lines on white background
        rainbow_lines = np.full((h, w, 3), 255, dtype=np.uint8)
        hsv_dark = np.stack([hue, np.full((h, w), 220, dtype=np.uint8), np.full((h, w), 165, dtype=np.uint8)], axis=-1)
        bgr_rainbow = cv2.cvtColor(hsv_dark, cv2.COLOR_HSV2BGR)
        rainbow_lines[ink_px] = bgr_rainbow[ink_px]
        canon_rl, rep_rl = canonicalize_stage0(rainbow_lines, apply_chirality=False)
        proj_rl = np.mean(canon_rl.astype(np.float32), axis=1)
        self.assertGreater(score_5line_comb(proj_rl, int(round(rep_rl.sp_canonical))), 25.0)

        # 4. Aged sepia control with sparse red teacher pencil -> w_c stays low (<= 0.45)
        self.assertAlmostEqual(compute_chroma_weight(3.0, 12.0, 60.0, 40.0), 0.35, places=3)

    # ------------------------------------------------------------------
    # G4: Yellowed photocopy + 3.5 sp black gutter + dust + dot preservation
    # ------------------------------------------------------------------
    def test_g4_photocopy_gutter_masked_and_dots_preserved(self) -> None:
        img = _render_synthetic_score(
            w=520,
            h=260,
            sp=14,
            staff_y0s=(65, 155),
            bg_bgr=(175, 222, 240),  # yellowed paper
            line_bgr=(45, 50, 55),
            note_bgr=(40, 45, 50),
            add_dots=True,
            x_margin=72,
        )
        # Add 3.5 sp (~49 px) solid black scanner gutter on the left edge
        img[:, :49] = (8, 8, 8)
        # Add isolated 2x2 toner dust speck in open margin
        img[20:22, 260:262] = (30, 30, 30)
        canon, rep = canonicalize_stage0(img, apply_chirality=False)
        self.assertTrue(rep.gutter_masked)
        # Left gutter region must be 0% surviving ink
        self.assertEqual(int(np.sum(canon[:, :45] > 40)), 0)
        # Isolated toner speck in open margin must be removed
        self.assertEqual(int(np.max(canon[16:26, 256:266])), 0)
        # Augmentation dots near noteheads must remain present
        self.assertGreater(int(np.sum(canon > 80)), 1500)

    # ------------------------------------------------------------------
    # G5: Short snippets (mirrored, 180 deg, bare ambiguous, blank, x=0 barline)
    # ------------------------------------------------------------------
    def test_g5_short_snippet_chirality_blank_and_cropped_barline(self) -> None:
        # 1. Single-measure mirrored snippet (flip_h)
        snip = _render_synthetic_score(w=260, h=140, sp=14, staff_y0s=(40,), add_notes=True, add_dots=False, x_margin=16)
        mirrored = np.ascontiguousarray(snip[:, ::-1])
        _, rep_m = canonicalize_stage0(mirrored, apply_chirality=True)
        self.assertTrue(rep_m.flip_h)

        # 2. Dotted 180-deg upside-down snippet
        dotted = _render_synthetic_score(w=280, h=140, sp=14, staff_y0s=(40,), add_notes=True, add_dots=True, x_margin=16)
        upside = np.ascontiguousarray(dotted[::-1, ::-1])
        _, rep_u = canonicalize_stage0(upside, apply_chirality=True)
        self.assertTrue(rep_u.rot_180)
        self.assertFalse(rep_u.orientation_ambiguous_180)

        # 3. Bare symmetric snippet (no notes/dots) -> orientation_ambiguous_180=True, rot_180=False
        bare = _render_synthetic_score(w=220, h=120, sp=14, staff_y0s=(30,), add_notes=False, x_margin=12)
        _, rep_b = canonicalize_stage0(bare, apply_chirality=True)
        self.assertTrue(rep_b.orientation_ambiguous_180)
        self.assertFalse(rep_b.rot_180)

        # 4. Blank noisy white crop -> is_blank_crop=True, no noise amplification
        rng = np.random.default_rng(42)
        blank = np.clip(250 + rng.normal(0.0, 1.5, size=(120, 200, 3)), 0, 255).astype(np.uint8)
        canon_bl, rep_bl = canonicalize_stage0(blank, apply_chirality=True)
        self.assertTrue(rep_bl.is_blank_crop)
        self.assertLess(int(np.max(canon_bl)), 20)

        # 5. Tight snippet with x=0 cropped barline -> gutter mask MUST NOT fire
        tight = _render_synthetic_score(w=150, h=110, sp=14, staff_y0s=(25,), add_notes=False, x_margin=2)
        tight[25:82, 0:4] = (0, 0, 0)
        canon_t, rep_t = canonicalize_stage0(tight, apply_chirality=False)
        self.assertFalse(rep_t.gutter_masked)
        self.assertGreater(int(np.sum(canon_t[25:82, 0:4] > 100)), 80)

    # ------------------------------------------------------------------
    # G6: Clean engraved PDF fast-path bypass (0 resample passes)
    # ------------------------------------------------------------------
    def test_g6_clean_engraved_fast_path_bypass(self) -> None:
        clean_gray = cv2.cvtColor(
            _render_synthetic_score(w=480, h=240, sp=16, staff_y0s=(60, 145)), cv2.COLOR_BGR2GRAY
        )
        canon, rep = canonicalize_stage0(clean_gray, apply_chirality=False)
        self.assertEqual(rep.color_mode, "clean_gray_fastpath")
        self.assertTrue(rep.warp_bypassed)
        self.assertEqual(rep.resample_passes, 0)
        self.assertEqual(rep.scale_applied, 1.0)
        # Pixel-exact inversion (255 - gray) with zero resampling blur
        np.testing.assert_array_equal(canon, 255 - clean_gray)



class TestOmrStage0EndToEndPipeline(unittest.TestCase):
    def test_e2e_dark_mode_and_skewed_photocopy_into_run_omr(self) -> None:
        import os
        import tempfile
        from omr_pipeline import run_omr

        with tempfile.TemporaryDirectory() as td:
            # 1. Inverted dark-mode score -> Stage 0 canonicalizes -> run_omr finds 2 staves + valid DSL
            dark = _render_synthetic_score(
                w=560, h=280, sp=14, staff_y0s=(65, 165),
                bg_bgr=(12, 12, 12), line_bgr=(245, 245, 245), note_bgr=(245, 245, 245),
            )
            p_dark = os.path.join(td, "dark_score.png")
            cv2.imwrite(p_dark, dark)
            res_dark = run_omr(p_dark, mode="engraved", use_stage0=True)
            self.assertEqual(res_dark["stage0"]["color_mode"], "inverted_dark")
            self.assertGreaterEqual(res_dark["stave_count"], 2)
            self.assertIn("clef:", res_dark["dsl"])
            self.assertIn("V1:", res_dark["dsl"])

            # 2. Skewed (+8 deg) yellowed photocopy with left gutter -> Stage 0 rectifies -> run_omr finds staves
            photo = _render_synthetic_score(
                w=580, h=300, sp=14, staff_y0s=(75, 175),
                bg_bgr=(175, 222, 240), line_bgr=(35, 40, 45), note_bgr=(35, 40, 45), x_margin=72,
            )
            M = cv2.getRotationMatrix2D((290.0, 150.0), 8.0, 1.0)
            photo_rot = cv2.warpAffine(photo, M, (580, 300), flags=cv2.INTER_LINEAR, borderValue=(175, 222, 240))
            photo_rot[:, :46] = (10, 10, 10)
            p_photo = os.path.join(td, "photo_skew.png")
            cv2.imwrite(p_photo, photo_rot)
            res_photo = run_omr(p_photo, mode="camera", use_stage0=True)
            self.assertTrue(res_photo["stage0"]["gutter_masked"])
            self.assertEqual(res_photo["stage0"]["resample_passes"], 1)
            self.assertGreaterEqual(res_photo["stave_count"], 2)


if __name__ == "__main__":
    unittest.main()
