#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Regression test suite for Urtext Studio OMR v1–v6 (engraved, camera, handwritten, multi-staff)."""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from omr_pipeline import run_omr  # noqa: E402

HOLLY_PDF_CANDIDATES = [
    os.path.join(HERE, "fixtures", "holly_part_v4_bassoon_portrait.pdf"),
    os.path.join(HERE, "..", "web", "holly_part_v4_bassoon_portrait.pdf"),
    os.path.join(HERE, "..", "..", "..", "..", "handoff", "proofs", "holly_part_v4_bassoon_portrait.pdf"),
]

HOLLY_FULL_PDF_CANDIDATES = [
    os.path.join(HERE, "fixtures", "holly_full_score_3vln_1bsn_landscape.pdf"),
    os.path.join(HERE, "..", "web", "holly_full_score_3vln_1bsn_landscape.pdf"),
    os.path.join(HERE, "..", "..", "..", "..", "handoff", "proofs", "holly_full_score_3vln_1bsn_landscape.pdf"),
]


def _render_pdf_first_page(pdf_path: str, tmpdir: str, name: str) -> str | None:
    prefix = os.path.join(tmpdir, name)
    subprocess.run(["pdftoppm", "-png", "-r", "200", pdf_path, prefix], check=True)
    out = f"{prefix}-1.png"
    return out if os.path.exists(out) else None


def _render_source_png(tmpdir: str) -> str:
    pdf_path = next((p for p in HOLLY_PDF_CANDIDATES if os.path.exists(p)), None)
    if pdf_path:
        rendered = _render_pdf_first_page(pdf_path, tmpdir, "src")
        if rendered:
            return rendered

    # Fallback: synthesize a crisp 2-staff sheet image so CI runs even without the local proof PDF
    img = np.full((900, 1400), 255, dtype=np.uint8)
    for y0 in (240, 560):
        for i in range(5):
            cv2.line(img, (120, y0 + i * 20), (1280, y0 + i * 20), 20, 2)
        for bx in (120, 480, 880, 1280):
            cv2.line(img, (bx, y0), (bx, y0 + 80), 20, 2)
        for nx in (300, 380, 620, 740, 1020, 1140):
            cy = y0 + 40
            cv2.ellipse(img, (nx, cy), (12, 9), -20, 0, 360, 15, -1)
            cv2.line(img, (nx + 10, cy), (nx + 10, cy - 60), 15, 2)
    path = os.path.join(tmpdir, "synth.png")
    cv2.imwrite(path, img)
    return path


def _make_camera(src_path: str, out_path: str) -> str:
    img = cv2.imread(src_path, cv2.IMREAD_GRAYSCALE)
    h, w = img.shape
    M = cv2.getRotationMatrix2D((w * 0.5, h * 0.5), 2.4, 0.96)
    cam = cv2.warpAffine(img, M, (w, h), flags=cv2.INTER_CUBIC, borderValue=235)
    yy, xx = np.mgrid[0:h, 0:w]
    grad = 1.0 - 0.34 * ((xx / w) * 0.7 + (yy / h) * 0.5)
    rng = np.random.default_rng(42)
    cam = np.clip(cam.astype(np.float32) * grad + rng.normal(0, 4.5, (h, w)), 0, 255).astype(np.uint8)
    cv2.imwrite(out_path, cam, [cv2.IMWRITE_JPEG_QUALITY, 72])
    return out_path


def _make_handwritten(src_path: str, out_path: str) -> str:
    img = cv2.imread(src_path, cv2.IMREAD_GRAYSCALE)
    h, w = img.shape
    M = cv2.getRotationMatrix2D((w * 0.5, h * 0.5), -1.1, 1.0)
    hw = cv2.warpAffine(img, M, (w, h), flags=cv2.INTER_CUBIC, borderValue=250)
    map_x = np.tile(np.arange(w, dtype=np.float32), (h, 1))
    map_y = np.tile(np.arange(h, dtype=np.float32).reshape(-1, 1), (1, w))
    map_y += 2.0 * np.sin(2.0 * np.pi * map_x / 480.0)
    hw = cv2.remap(hw, map_x, map_y, interpolation=cv2.INTER_LINEAR, borderValue=248)
    hw = np.clip(hw.astype(np.float32) * 0.85 + 32.0, 0, 255).astype(np.uint8)
    cv2.imwrite(out_path, hw)
    return out_path


def main() -> int:
    passed = 0
    failed = 0

    def check(name: str, ok: bool, detail: str) -> None:
        nonlocal passed, failed
        if ok:
            print(f"  [PASS] {name}: {detail}")
            passed += 1
        else:
            print(f"  [FAIL] {name}: {detail}")
            failed += 1

    with tempfile.TemporaryDirectory() as tmpdir:
        src = _render_source_png(tmpdir)
        cam = _make_camera(src, os.path.join(tmpdir, "camera.jpg"))
        hw = _make_handwritten(src, os.path.join(tmpdir, "handwritten.png"))
        is_holly = os.path.basename(src).startswith("src-")

        r_eng = run_omr(src, mode="engraved", clef="bass")
        check(
            "engraved_staves_and_notes",
            r_eng["stave_count"] == (4 if is_holly else 2) and r_eng["note_count"] >= (28 if is_holly else 4),
            f"staves={r_eng['stave_count']} notes={r_eng['note_count']} mean_conf={r_eng['mean_confidence']:.2f}",
        )
        check(
            "engraved_dsl_valid",
            "V1:" in r_eng["dsl"] and "clef: bass" in r_eng["dsl"] and len(r_eng["notes"]) > 0,
            f"title={r_eng['title']!r} dsl_lines={len(r_eng['dsl'].splitlines())}",
        )

        if is_holly:
            r_auto = run_omr(src, mode="engraved", clef="auto")
            check(
                "v6_single_part_auto_preamble",
                r_auto["clef"] == "bass"
                and r_auto["key_sig"] == "D"
                and r_auto["time_sig"] == "3/4"
                and r_auto["systems"] == [[0], [1], [2], [3]],
                f"clef={r_auto['clef']} key={r_auto['key_sig']} time={r_auto['time_sig']} systems={r_auto['systems']}",
            )
            check(
                "v7_single_part_text_ocr",
                r_auto["composer"] == "Traditional English"
                and r_auto["tempo_text"] == "Allegretto"
                and r_auto["tempo_bpm"] == 108
                and any(d["mark"] == "p" for d in r_auto["dynamics"]),
                f"composer={r_auto['composer']!r} tempo={r_auto['tempo_text']!r}/{r_auto['tempo_bpm']} dyn={r_auto['dynamics']}",
            )

        r_cam = run_omr(cam, mode="camera", clef="bass")
        check(
            "camera_deskew_recovery",
            abs(r_cam["skew_angle_deg"] - (-2.4)) <= 0.6,
            f"recovered={r_cam['skew_angle_deg']:+.2f}deg (target -2.40deg)",
        )
        check(
            "camera_staves_and_notes",
            r_cam["stave_count"] == (4 if is_holly else 2) and r_cam["note_count"] >= (26 if is_holly else 4),
            f"staves={r_cam['stave_count']} notes={r_cam['note_count']} mean_conf={r_cam['mean_confidence']:.2f}",
        )

        r_hw = run_omr(hw, mode="handwritten", clef="bass")
        check(
            "handwritten_deskew_and_warnings",
            abs(r_hw["skew_angle_deg"] - 1.1) <= 0.6 and len(r_hw["warnings"]) >= 1,
            f"recovered={r_hw['skew_angle_deg']:+.2f}deg staves={r_hw['stave_count']} notes={r_hw['note_count']} warns={len(r_hw['warnings'])}",
        )

        full_pdf = next((p for p in HOLLY_FULL_PDF_CANDIDATES if os.path.exists(p)), None)
        if full_pdf:
            full_png = _render_pdf_first_page(full_pdf, tmpdir, "full")
            if full_png:
                r_full = run_omr(full_png, mode="engraved", clef="auto")
                check(
                    "v6_multistaff_full_score_preamble_and_voices",
                    r_full["stave_count"] == 8
                    and r_full["systems"] == [[0, 1, 2, 3], [4, 5, 6, 7]]
                    and r_full["per_staff_clefs"] == ["treble", "treble", "treble", "bass", "treble", "treble", "treble", "bass"]
                    and r_full["key_sig"] == "D"
                    and r_full["time_sig"] == "3/4"
                    and "voices: 4" in r_full["dsl"]
                    and "V4:" in r_full["dsl"],
                    f"staves={r_full['stave_count']} notes={r_full['note_count']} key={r_full['key_sig']} time={r_full['time_sig']} systems={r_full['systems']}",
                )
                check(
                    "v7_full_score_text_ocr_metadata",
                    r_full["composer"] == "Traditional English"
                    and r_full["tempo_text"] == "Allegretto"
                    and r_full["tempo_bpm"] == 108
                    and r_full["part_labels"] == ["Violin I", "Violin II", "Violin III", "Viola"]
                    and "parts: Violin I, Violin II, Violin III, Viola" in r_full["dsl"]
                    and "tempo: 108" in r_full["dsl"]
                    and any(d["mark"] == "mf" for d in r_full["dynamics"])
                    and any(d["mark"] == "p" for d in r_full["dynamics"]),
                    f"composer={r_full['composer']!r} tempo={r_full['tempo_text']!r}/{r_full['tempo_bpm']} parts={r_full['part_labels']} dyn_count={len(r_full['dynamics'])}",
                )

    # 7. Audit regression checks: multi-voice empty measure alignment, odd/multi-digit meters, 7-accidental keys
    import omr_pipeline as _op
    _s0 = _op.StaffInfo(index=0, y_lines=[10, 20, 30, 40, 50], staff_space=10.0, x_start=0, x_end=300, barlines_x=[100, 200])
    _s1 = _op.StaffInfo(index=1, y_lines=[80, 90, 100, 110, 120], staff_space=10.0, x_start=0, x_end=300, barlines_x=[100, 200])
    _notes = [
        _op.DetectedNote(0, 0, 50, 30, "C4", "1", False, False, 0.9, 0),
        _op.DetectedNote(0, 1, 150, 30, "D4", "1", False, False, 0.9, 1),
        _op.DetectedNote(1, 1, 150, 100, "G2", "1", False, False, 0.9, 0),
    ]
    _dsl = _op.emit_dsl("AlignTest", "treble", [_s0, _s1], _notes, "engraved", systems=[[0, 1]], per_staff_clefs=["treble", "bass"])
    _v2_part = _dsl.split("V2:\n", 1)[1].splitlines()
    _audit_ok = (
        len(_v2_part) >= 2
        and _v2_part[0].strip() == "r:1 |"
        and _v2_part[1].strip() == "G2:1"
        and {"5/4", "7/8", "12/8"}.issubset(_op._VALID_METERS)
        and _op._SHARPS_TO_KEY.get(6) == "F#"
        and _op._SHARPS_TO_KEY.get(7) == "C#"
        and _op._FLATS_TO_KEY.get(5) == "Db"
        and _op._FLATS_TO_KEY.get(7) == "Cb"
    )
    if _audit_ok:
        passed += 1
        print(f"  [PASS] audit_dsl_alignment_meters_keys: v2={_v2_part[:2]}")
    else:
        failed += 1
        print(f"  [FAIL] audit_dsl_alignment_meters_keys: v2={_v2_part[:2]}")

    # 8. _scan_stem direction & beam-side filtering + dot fill ratio + wave-tolerant remove_staves
    import numpy as _np
    from fractions import Fraction as _Fraction
    _img_up = _np.zeros((100, 100), dtype=_np.uint8)
    _img_up[25:60, 56:58] = 255  # stem going up on right of (50, 60)
    _has_u, _dir_u = _op._scan_stem(_img_up, 50.0, 60.0, 10.0)
    _img_dn = _np.zeros((100, 100), dtype=_np.uint8)
    _img_dn[40:75, 43:45] = 255  # stem going down on left of (50, 40)
    _has_d, _dir_d = _op._scan_stem(_img_dn, 50.0, 40.0, 10.0)
    _img_none = _np.zeros((100, 100), dtype=_np.uint8)
    _has_n, _dir_n = _op._scan_stem(_img_none, 50.0, 50.0, 10.0)
    _beams = [(40, 20, 80, 24)]  # above cy=60
    _b_up = _op._count_intersecting_beams(_beams, 50.0, 60.0, 10.0, stem_dir="up")
    _b_dn = _op._count_intersecting_beams(_beams, 50.0, 60.0, 10.0, stem_dir="down")
    _dot_img = _np.zeros((60, 80), dtype=_np.uint8)
    _dot_img[26:30, 50:54] = 255  # solid 4x4 dot to the right of (40, 30)
    _dot_ok = _op._has_augmentation_dot(_dot_img, 40.0, 30.0, 10.0)
    _hollow_img = _np.zeros((60, 80), dtype=_np.uint8)
    _hollow_img[24:31, 49:56] = 255
    _hollow_img[25:30, 50:55] = 0  # hollow 7x7 ring (fill=0.49 < 0.55)
    _hollow_rej = not _op._has_augmentation_dot(_hollow_img, 40.0, 30.0, 10.0)
    _wave = _np.zeros((40, 100), dtype=_np.uint8)
    _wave[12, 10:90] = 255  # line drifted +2px below yc=10
    _wst = _op.StaffInfo(index=0, y_lines=[10, 20, 30, 40, 50], staff_space=10.0, x_start=10, x_end=89, barlines_x=[])
    _wclean = _op.remove_staves(_wave, [_wst], 1, "handwritten")
    _wave_ok = int(_np.sum(_wclean[12, 10:90] > 0)) == 0
    _deep_ok = (
        _has_u and _dir_u == "up"
        and _has_d and _dir_d == "down"
        and (not _has_n and _dir_n == "")
        and _b_up == 1 and _b_dn == 0
        and _dot_ok and _hollow_rej and _wave_ok
    )
    if _deep_ok:
        passed += 1
        print(f"  [PASS] deep_stem_beam_dot_wave_checks: up={(_has_u,_dir_u)} dn={(_has_d,_dir_d)} beam_up={_b_up} beam_dn={_b_dn} dot={_dot_ok} hollow_rej={_hollow_rej} wave={_wave_ok}")
    else:
        failed += 1
        print(f"  [FAIL] deep_stem_beam_dot_wave_checks: up={(_has_u,_dir_u)} dn={(_has_d,_dir_d)} beam_up={_b_up} beam_dn={_b_dn} dot={_dot_ok} hollow_rej={_hollow_rej} wave={_wave_ok}")

    # 10. Full 15-major + 15-minor key signature alterations
    _ks_ok = (
        len(_op._KEY_SIG_ALTERATIONS) == 30
        and _op.apply_key_signature("E4", "B") == "E4"
        and _op.apply_key_signature("A4", "B") == "A#4"
        and _op.apply_key_signature("A4", "G#m") == "A#4"
        and _op.apply_key_signature("E4", "F#") == "E#4"
        and _op.apply_key_signature("B4", "C#") == "B#4"
        and _op.apply_key_signature("D4", "Ab") == "Db4"
        and _op.apply_key_signature("G4", "Bbm") == "Gb4"
        and _op.apply_key_signature("C4", "Ebm") == "Cb4"
        and _op.apply_key_signature("F4", "Cb") == "Fb4"
        and _op.apply_key_signature("F4", "Abm") == "Fb4"
        and _op.apply_key_signature("D4", "C#m") == "D#4"
    )
    if _ks_ok:
        passed += 1
        print(f"  [PASS] track_b_full_key_sig_alterations: count={len(_op._KEY_SIG_ALTERATIONS)}")
    else:
        failed += 1
        print(f"  [FAIL] track_b_full_key_sig_alterations: count={len(_op._KEY_SIG_ALTERATIONS)}")

    # 11. Pixel-connectivity beam counting (3 connected beams vs. unconnected floating beam)
    _bm_img = _np.zeros((100, 120), dtype=_np.uint8)
    _bm_img[18:22, 46:90] = 255  # beam 1
    _bm_img[26:30, 46:90] = 255  # beam 2
    _bm_img[34:38, 46:90] = 255  # beam 3
    _bm_img[18:62, 56:58] = 255  # stem at x=56..57 touching all 3 beams
    _bm_img[18:22, 96:118] = 255  # unconnected floating beam to the right
    _bm_st = _op.StaffInfo(index=0, y_lines=[40, 50, 60, 70, 80], staff_space=10.0, x_start=0, x_end=119, barlines_x=[])
    _bboxes, _bmask = _op._detect_beam_boxes(_bm_img, _bm_st)
    _hs, _sd, _sx, _sy0, _sy1 = _op._scan_stem(_bm_img, 50.0, 60.0, 10.0, return_geom=True)
    _nb_conn = _op._count_intersecting_beams(
        _bboxes, 50.0, 60.0, 10.0, stem_dir=_sd, stem_x=_sx, stem_y0=_sy0, stem_y1=_sy1, beams_mask=_bmask
    )
    _nb_miss = _op._count_intersecting_beams(
        _bboxes, 94.0, 60.0, 10.0, stem_dir="up", stem_x=94, stem_y0=20, stem_y1=60, beams_mask=_bmask
    )
    if _hs and _sd == "up" and _nb_conn == 3 and _nb_miss == 0:
        passed += 1
        print(f"  [PASS] track_b_beam_pixel_connectivity_3_beams: stem={(_hs,_sd,_sx)} connected={_nb_conn} unconnected={_nb_miss}")
    else:
        failed += 1
        print(f"  [FAIL] track_b_beam_pixel_connectivity_3_beams: stem={(_hs,_sd,_sx)} connected={_nb_conn} unconnected={_nb_miss}")

    # 12. ocr_header_metadata float conf strings + right-aligned composer not promoted to title
    if _op.pytesseract is not None:
        _orig_i2d = getattr(_op.pytesseract, "image_to_data", None)
        try:
            def _fake_i2d(img, config="", output_type=None):
                return {
                    "text": ["J.", "S.", "Bach"],
                    "conf": ["91.5", "88.2", "95.9"],
                    "block_num": [1, 1, 1],
                    "par_num": [1, 1, 1],
                    "line_num": [1, 1, 1],
                    "left": [800, 825, 850],
                    "top": [20, 20, 20],
                    "width": [20, 20, 60],
                    "height": [24, 24, 24],
                }
            _op.pytesseract.image_to_data = _fake_i2d
            _hdr_img = _np.full((300, 1000), 255, dtype=_np.uint8)
            _hdr_st = _op.StaffInfo(index=0, y_lines=[140, 150, 160, 170, 180], staff_space=10.0, x_start=50, x_end=950, barlines_x=[])
            _hdr = _op.ocr_header_metadata(_hdr_img, [_hdr_st])
            if _hdr["composer"] == "J. S. Bach" and _hdr["title"] == "":
                passed += 1
                print(f"  [PASS] track_b_header_float_conf_no_composer_promotion: hdr={_hdr}")
            else:
                failed += 1
                print(f"  [FAIL] track_b_header_float_conf_no_composer_promotion: hdr={_hdr}")
        finally:
            _op.pytesseract.image_to_data = _orig_i2d

    # 13. emit_dsl injects @dynamic tokens without altering bar count or dropping marks
    _dyn_st = _op.StaffInfo(index=0, y_lines=[10, 20, 30, 40, 50], staff_space=10.0, x_start=0, x_end=300, barlines_x=[120])
    _dyn_notes = [
        _op.DetectedNote(0, 0, 40, 30, "C4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 80, 30, "D4", "4", True, True, 0.9, 1),
        _op.DetectedNote(0, 1, 160, 30, "E4", "2", False, True, 0.9, 2),
    ]
    _dyns = [
        {"staff_index": 0, "measure_index": 0, "x": 42, "mark": "p"},
        {"staff_index": 0, "measure_index": 0, "x": 82, "mark": "mf"},
        {"staff_index": 0, "measure_index": 1, "x": 200, "mark": "f"},
        {"staff_index": 0, "measure_index": 5, "x": 100, "mark": "ff"},
    ]
    _dyn_dsl = _op.emit_dsl("DynTest", "treble", [_dyn_st], _dyn_notes, "engraved", dynamics=_dyns)
    _dyn_v1 = _dyn_dsl.split("V1:\n", 1)[1].splitlines()
    if len(_dyn_v1) == 2 and _dyn_v1[0] == "@p C4:4 @mf D4:4 |" and _dyn_v1[1] == "@f E4:2":
        passed += 1
        print(f"  [PASS] track_b_emit_dsl_dynamics_alignment: v1={_dyn_v1}")
    else:
        failed += 1
        print(f"  [FAIL] track_b_emit_dsl_dynamics_alignment: v1={_dyn_v1}")

    # 14. ocr_header_metadata does not promote a top-left part_header to title when centered is empty
    if _op.pytesseract is not None:
        _orig_i2d = getattr(_op.pytesseract, "image_to_data", None)
        try:
            def _fake_left_part(img, config="", output_type=None):
                return {
                    "text": ["Bassoon"],
                    "conf": ["94.0"],
                    "block_num": [1],
                    "par_num": [1],
                    "line_num": [1],
                    "left": [40],
                    "top": [20],
                    "width": [90],
                    "height": [24],
                }
            _op.pytesseract.image_to_data = _fake_left_part
            _lh_img = _np.full((300, 1000), 255, dtype=_np.uint8)
            _lh_st = _op.StaffInfo(index=0, y_lines=[140, 150, 160, 170, 180], staff_space=10.0, x_start=50, x_end=950, barlines_x=[])
            _lh = _op.ocr_header_metadata(_lh_img, [_lh_st])
            if _lh["part_header"] == "Bassoon" and _lh["title"] == "":
                passed += 1
                print(f"  [PASS] track_b_header_no_part_header_title_promotion: hdr={_lh}")
            else:
                failed += 1
                print(f"  [FAIL] track_b_header_no_part_header_title_promotion: hdr={_lh}")
        finally:
            _op.pytesseract.image_to_data = _orig_i2d

    # 9. OMR v9 relational-anchor checks: filter_system_barlines, attach_dynamics_to_notes, inline @dyn, tempotext, :| / ||
    _fs0 = _op.StaffInfo(index=0, y_lines=[10, 20, 30, 40, 50], staff_space=10.0, x_start=10, x_end=300, barlines_x=[100, 150, 200, 290], barline_types=["single", "single", "single", "repeat_end"])
    _fs1 = _op.StaffInfo(index=1, y_lines=[80, 90, 100, 110, 120], staff_space=10.0, x_start=10, x_end=300, barlines_x=[101, 201, 289], barline_types=["single", "single", "repeat_end"])
    _fs2 = _op.StaffInfo(index=2, y_lines=[150, 160, 170, 180, 190], staff_space=10.0, x_start=10, x_end=300, barlines_x=[99, 175, 199, 291], barline_types=["single", "single", "single", "repeat_end"])
    _op.filter_system_barlines([_fs0, _fs1, _fs2], [[0, 1, 2]])
    _fb_ok = (
        len(_fs0.barlines_x) == 3
        and len(_fs1.barlines_x) == 3
        and len(_fs2.barlines_x) == 3
        and _fs0.barline_types[-1] == "repeat_end"
    )
    _rn = [
        _op.DetectedNote(staff_index=0, measure_index=0, x=40.0, y=30.0, pitch="D4", duration="4", filled=True, has_stem=True, confidence=0.9, diatonic_offset=0),
        _op.DetectedNote(staff_index=0, measure_index=0, x=75.0, y=25.0, pitch="E4", duration="4", filled=True, has_stem=True, confidence=0.9, diatonic_offset=0),
        _op.DetectedNote(staff_index=0, measure_index=2, x=240.0, y=20.0, pitch="F#4", duration="2", filled=False, has_stem=True, confidence=0.9, diatonic_offset=0),
    ]
    _rdyn = [
        {"staff_index": 0, "measure_index": 0, "x": 38.0, "mark": "mf", "confidence": 80},
        {"staff_index": 0, "measure_index": 1, "x": 140.0, "mark": "f", "confidence": 75},
        {"staff_index": 0, "measure_index": 3, "x": 320.0, "mark": "p", "confidence": 70},  # past repeat_end, no notes -> dropped
    ]
    _anchored = _op.attach_dynamics_to_notes(_rdyn, _rn, [_fs0])
    _rdsl = _op.emit_dsl(
        "RelTest", "treble", [_fs0], _rn, "camera",
        key_sig="D", time_sig="3/4", tempo_text="Allegretto", dynamics=_anchored,
    )
    _v9_ok = (
        _fb_ok
        and len(_anchored) == 2
        and _anchored[0]["anchored_pitch"] == "D4"
        and _anchored[0]["note_index_in_measure"] == 0
        and "tempotext: Allegretto" in _rdsl
        and "@mf D4:4 E4:4 |" in _rdsl
        and "@f r:1 |" in _rdsl
        and "F#4:2 :|" in _rdsl
        and "x=" not in _rdsl
    )
    if _v9_ok:
        passed += 1
        print("  [PASS] v9_relational_anchors_and_barlines: consensus=3 inline=@mf/@f tempotext=ok repeat_end=: ok")
    else:
        failed += 1
        print(f"  [FAIL] v9_relational_anchors_and_barlines: fb_ok={_fb_ok} anchored={_anchored} dsl={_rdsl!r}")


    # 15. Wave 3: emit_dsl emits tempotext: header and _VALID_METERS includes C and C/
    _tt_dsl = _op.emit_dsl("TempoTest", "treble", [_dyn_st], _dyn_notes, "engraved", time_sig="C/", tempo_bpm=112, tempo_text="Allegro")
    if "time: C/" in _tt_dsl and "tempo: 112" in _tt_dsl and "tempotext: Allegro" in _tt_dsl and {"C", "C/"}.issubset(_op._VALID_METERS):
        passed += 1
        print("  [PASS] wave3_emit_dsl_tempotext_and_cut_common_meters")
    else:
        failed += 1
        print(f"  [FAIL] wave3_emit_dsl_tempotext_and_cut_common_meters: dsl={_tt_dsl[:220]!r}")

    # 16. Wave 3: detect_clef_auto / detect_key_signature_auto warning plumbing
    _w_clef: list[str] = []
    _empty_ns = _np.zeros((100, 200), dtype=_np.uint8)
    _w_st = _op.StaffInfo(index=0, y_lines=[20, 30, 40, 50, 60], staff_space=10.0, x_start=10, x_end=190, barlines_x=[])
    _c_def = _op.detect_clef_auto(_empty_ns, _w_st, warnings=_w_clef)
    _w_key: list[str] = []
    _k_def = _op.detect_key_signature_auto(_empty_ns, [_w_st], time_sig_x=30.0, warnings=_w_key)
    if _c_def == "treble" and len(_w_clef) == 1 and _k_def == "C" and len(_w_key) == 1:
        passed += 1
        print(f"  [PASS] wave3_warning_plumbing: clef_w={len(_w_clef)} key_w={len(_w_key)}")
    else:
        failed += 1
        print(f"  [FAIL] wave3_warning_plumbing: clef={_c_def}({_w_clef}) key={_k_def}({_w_key})")

    # 17. Wave 3: invalid-meter warning emits exactly once on invalid OCR, and no duplicate staff-0 clef warning
    if _op.pytesseract is not None:
        _orig_i2s = getattr(_op.pytesseract, "image_to_string", None)
        try:
            _op.pytesseract.image_to_string = lambda img, config="": "9"
            _ts_img = _np.zeros((100, 200), dtype=_np.uint8)
            _ts_img[25:45, 55:65] = 255
            _ts_img[50:70, 55:65] = 255
            _ts_st = _op.StaffInfo(index=0, y_lines=[20, 32, 44, 56, 68], staff_space=12.0, x_start=0, x_end=199, barlines_x=[])
            _ts_w: list[str] = []
            _ts_val, _ts_x = _op.detect_time_signature(_ts_img, [_ts_st], warnings=_ts_w)
            if _ts_val == "4/4" and _ts_x is None and len(_ts_w) == 1 and "9/9" in _ts_w[0]:
                passed += 1
                print(f"  [PASS] wave3_invalid_meter_warning: meter={_ts_val} x={_ts_x} w={_ts_w}")
            else:
                failed += 1
                print(f"  [FAIL] wave3_invalid_meter_warning: meter={_ts_val} x={_ts_x} w={_ts_w}")
        finally:
            _op.pytesseract.image_to_string = _orig_i2s

    # 10. OMR v10 checks: _remove_ledger_lines preserves hollow ring, slanted beam detection, triage_uncertain_elements
    _limg = _np.zeros((140, 140), dtype=_np.uint8)
    _lst = _op.StaffInfo(index=0, y_lines=[50, 60, 70, 80, 90], staff_space=10.0, x_start=10, x_end=130, barlines_x=[])
    _limg[40, 20:45] = 255  # thin ledger line above staff at y=40 (1*sp above y_lines[0]=50)
    _limg[36:45, 30:35] = 255  # vertical notehead/stem crossing the ledger line at x=30..34
    _lclean = _op._remove_ledger_lines(_limg, [_lst], 1)
    _ledger_ok = int(_lclean[40, 22]) == 0 and int(_lclean[40, 32]) == 255

    _sb_img = _np.zeros((120, 160), dtype=_np.uint8)
    _sb_st = _op.StaffInfo(index=0, y_lines=[50, 60, 70, 80, 90], staff_space=10.0, x_start=10, x_end=150, barlines_x=[])
    import cv2 as _cv2
    _cv2.line(_sb_img, (30, 42), (75, 28), 255, thickness=4)  # slanted ~17deg beam
    _sb_boxes, _ = _op._detect_beam_boxes(_sb_img, _sb_st)
    _slant_ok = len(_sb_boxes) >= 1

    _t_notes = [
        _op.DetectedNote(0, 0, 20.0, 60.0, "D4", "4", True, True, 0.92, 0),
        _op.DetectedNote(0, 0, 40.0, 60.0, "E4", "4", True, True, 0.55, 1),
        _op.DetectedNote(0, 0, 60.0, 60.0, "F#4", "4", True, True, 0.91, 2),
        _op.DetectedNote(0, 1, 100.0, 60.0, "G4", "4", True, True, 0.88, 3),  # short 1-beat in 3/4 -> mismatch
    ]
    _t_dyns = [{"staff_index": 0, "measure_index": 0, "note_index_in_measure": 0, "mark": "mf", "confidence": 32}]
    _tr = _op.triage_uncertain_elements(_t_notes, _t_dyns, [_lst], "3/4")
    _triage_ok = (
        _tr["tier1_confident_notes"] == 3
        and len(_tr["tier2_note_candidates"]) == 1
        and len(_tr["tier2_dynamic_candidates"]) == 1
        and len(_tr["tier2_measure_candidates"]) == 1
        and _tr["tier2_measure_candidates"][0]["measure_index"] == 1
        and _tr["tier2_measure_candidates"][0]["suggested_tier"] == "tier2a_glyph"
    )
    if _ledger_ok and _slant_ok and _triage_ok:
        passed += 1
        print(f"  [PASS] v10_ledger_slanted_beams_and_triage: ledger={_ledger_ok} slant_boxes={len(_sb_boxes)} esc={_tr['escalation_rate']}")
    else:
        failed += 1
        print(f"  [FAIL] v10_ledger_slanted_beams_and_triage: ledger={_ledger_ok} slant_boxes={len(_sb_boxes)} triage={_tr}")
    # 18. v10: apply_key_signature natural guard ('Fn4' not 'F#n4')
    _nat_ok = (
        _op.apply_key_signature("Fn4", "D") == "Fn4"
        and _op.apply_key_signature("F4", "D") == "F#4"
        and _op.apply_key_signature("Bb3", "F") == "Bb3"
    )
    if _nat_ok:
        passed += 1
        print("  [PASS] v10_apply_key_signature_natural_guard")
    else:
        failed += 1
        print("  [FAIL] v10_apply_key_signature_natural_guard")

    # 19. v10: in-measure accidental propagation (octave-scoped) & barline reset
    _acc_notes = [
        _op.DetectedNote(0, 0, 40, 30, "F#4", "4", True, True, 0.9, 0, accidental="n", raw_diatonic_pitch="F4"),
        _op.DetectedNote(0, 0, 80, 30, "F#4", "4", True, True, 0.9, 0, accidental=None, raw_diatonic_pitch="F4"),
        _op.DetectedNote(0, 0, 120, 10, "F#5", "4", True, True, 0.9, 7, accidental=None, raw_diatonic_pitch="F5"),
        _op.DetectedNote(0, 1, 200, 30, "F#4", "4", True, True, 0.9, 0, accidental=None, raw_diatonic_pitch="F4"),
    ]
    _op.resolve_measure_accidentals(_acc_notes, "D")
    _acc_pitches = [n.pitch for n in _acc_notes]
    if _acc_pitches == ["Fn4", "F4", "F#5", "F#4"]:
        passed += 1
        print(f"  [PASS] v10_measure_accidental_propagation_and_reset: {_acc_pitches}")
    else:
        failed += 1
        print(f"  [FAIL] v10_measure_accidental_propagation_and_reset: {_acc_pitches}")

    # 20. v10: unbeamed flag detection (0, 1, 2 right-side flags on up-stem)
    _fl_img0 = _np.zeros((100, 100), dtype=_np.uint8)
    _fl_img0[20:60, 40:42] = 255
    _fl_img1 = _fl_img0.copy()
    _fl_img1[22:25, 42:52] = 255
    _fl_img2 = _fl_img1.copy()
    _fl_img2[30:33, 42:52] = 255
    _f0 = _op._count_stem_flags(_fl_img0, 40, 20, 60, "up", 10.0, mode="engraved")
    _f1 = _op._count_stem_flags(_fl_img1, 40, 20, 60, "up", 10.0, mode="engraved")
    _f2 = _op._count_stem_flags(_fl_img2, 40, 20, 60, "up", 10.0, mode="engraved")
    if (_f0, _f1, _f2) == (0, 1, 2):
        passed += 1
        print(f"  [PASS] v10_unbeamed_flag_detection: {(_f0, _f1, _f2)}")
    else:
        failed += 1
        print(f"  [FAIL] v10_unbeamed_flag_detection: {(_f0, _f1, _f2)}")

    # 21. v10: whole/half rest recognition with exclusivity guard
    _br_img = _np.zeros((120, 400), dtype=_np.uint8)
    _br_st = _op.StaffInfo(index=0, y_lines=[30, 42, 54, 66, 78], staff_space=12.0, x_start=10, x_end=390, barlines_x=[180, 300])
    _br_img[43:48, 110:124] = 255
    _br_img[48:53, 240:254] = 255
    _br_img[43:48, 330:344] = 255
    _br_ex = [
        _op.DetectedNote(0, 1, 205, 66, "C4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 2, 315, 66, "C4", "4", True, True, 0.9, 0),
    ]
    _br_found = _op.detect_bar_rests(_br_img, [_br_st], _br_ex, "engraved", time_sig_x=40.0)
    _br_pairs = sorted((r.measure_index, r.duration) for r in _br_found)
    if _br_pairs == [(0, "1"), (1, "2")]:
        passed += 1
        print(f"  [PASS] v10_whole_half_rest_exclusivity: {_br_pairs}")
    else:
        failed += 1
        print(f"  [FAIL] v10_whole_half_rest_exclusivity: {_br_pairs}")

    # 22. v10: tie detection across barline + slur rejection on different pitches
    _tie_img = _np.zeros((100, 300), dtype=_np.uint8)
    _tie_st = _op.StaffInfo(index=0, y_lines=[20, 30, 40, 50, 60], staff_space=10.0, x_start=0, x_end=299, barlines_x=[120])
    for _px in range(72, 169):
        _t = (_px - 120) / 48.0
        _py = int(round(58 - 6 * (_t * _t)))
        _tie_img[_py : _py + 2, _px] = 255
    _t_same = [
        _op.DetectedNote(0, 0, 70, 40, "D4", "4", True, True, 0.9, 0, raw_diatonic_pitch="D4"),
        _op.DetectedNote(0, 1, 170, 40, "D4", "4", True, True, 0.9, 0, raw_diatonic_pitch="D4"),
    ]
    _ties = _op.detect_ties(_tie_img, [_tie_st], _t_same, "engraved")
    _t_diff = [
        _op.DetectedNote(0, 0, 70, 40, "D4", "4", True, True, 0.9, 0, raw_diatonic_pitch="D4"),
        _op.DetectedNote(0, 1, 170, 40, "F#4", "4", True, True, 0.9, 2, raw_diatonic_pitch="F4"),
    ]
    _slurs_rej = _op.detect_ties(_tie_img, [_tie_st], _t_diff, "engraved")
    _t_dsl = _op.emit_dsl("TieTest", "treble", [_tie_st], _t_same, "engraved")
    if len(_ties) == 1 and _t_same[0].tie_out and len(_slurs_rej) == 0 and "D4:4~ |" in _t_dsl and "x=" not in _t_dsl:
        passed += 1
        print(f"  [PASS] v10_tie_vs_slur_cross_barline: ties={len(_ties)} slurs_rej={len(_slurs_rej)}")
    else:
        failed += 1
        print(f"  [FAIL] v10_tie_vs_slur_cross_barline: ties={_ties} slurs={_slurs_rej} dsl={_t_dsl!r}")

    # 23. v10: filter_system_barlines dedup + missing consensus propagation + invalid dynamic guard
    _f0 = _op.StaffInfo(index=0, y_lines=[10, 20, 30, 40, 50], staff_space=10.0, x_start=0, x_end=300, barlines_x=[100, 104, 200, 290], barline_types=["single", "single", "single", "repeat_end"])
    _f1 = _op.StaffInfo(index=1, y_lines=[80, 90, 100, 110, 120], staff_space=10.0, x_start=0, x_end=300, barlines_x=[101, 289], barline_types=["single", "single"])
    _f2 = _op.StaffInfo(index=2, y_lines=[150, 160, 170, 180, 190], staff_space=10.0, x_start=0, x_end=300, barlines_x=[99, 199, 291], barline_types=["single", "single", "repeat_end"])
    _op.filter_system_barlines([_f0, _f1, _f2], [[0, 1, 2]])
    _inv_dyn_dsl = _op.emit_dsl("Guard", "treble", [_dyn_st], _dyn_notes, "engraved", dynamics=[{"staff_index": 0, "measure_index": 0, "note_index_in_measure": 0, "mark": "xyz"}])
    if len(_f0.barlines_x) == 3 and len(_f1.barlines_x) == 3 and _f1.barline_types[-1] == "repeat_end" and "@xyz" not in _inv_dyn_dsl:
        passed += 1
        print(f"  [PASS] v10_barline_dedup_prop_and_dyn_guard: f0={_f0.barlines_x} f1={_f1.barlines_x}")
    else:
        failed += 1
        print(f"  [FAIL] v10_barline_dedup_prop_and_dyn_guard: f0={_f0.barlines_x} f1={_f1.barlines_x}/{_f1.barline_types}")

    # 11. OMR v11 checks: _detect_and_mask_slurs masks thin arc & preserves thick beam; apply_measure_accidentals propagates & resets at barlines
    _sl_img = _np.zeros((140, 180), dtype=_np.uint8)
    _sl_st = _op.StaffInfo(index=0, y_lines=[50, 60, 70, 80, 90], staff_space=10.0, x_start=10, x_end=170, barlines_x=[])
    _cv2.ellipse(_sl_img, (60, 40), (30, 10), 0, 180, 360, 255, 2)  # thin curved slur arc
    _cv2.rectangle(_sl_img, (110, 30), (150, 36), 255, -1)  # thick beam (6px > max_stroke=3)
    _sl_clean, _sl_cnt = _op._detect_and_mask_slurs(_sl_img, [_sl_st], 1)
    _slur_ok = _sl_cnt == 1 and int(_sl_clean[30, 60]) == 0 and int(_sl_clean[33, 130]) == 255

    _acc_notes = [
        _op.DetectedNote(0, 0, 20.0, 60.0, "G#4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 40.0, 60.0, "G4", "4", True, True, 0.9, 0),   # inherits # in m.0
        _op.DetectedNote(0, 0, 60.0, 60.0, "Fn4", "4", True, True, 0.9, 0),  # explicit natural cancels key F#
        _op.DetectedNote(0, 0, 80.0, 60.0, "F#4", "4", True, True, 0.9, 0),  # explicit F# restores #
        _op.DetectedNote(0, 1, 120.0, 60.0, "G4", "4", True, True, 0.9, 0),  # barline resets -> stays G4
    ]
    _acc_upd = _op.apply_measure_accidentals(_acc_notes, "D")
    _acc_pitches = [n.pitch for n in _acc_notes]
    _acc_ok = _acc_upd == 2 and _acc_pitches == ["G#4", "G#4", "F4", "F#4", "G4"]

    if _slur_ok and _acc_ok:
        passed += 1
        print(f"  [PASS] v11_slur_mask_and_measure_accidentals: slurs={_sl_cnt} acc_upd={_acc_upd} pitches={_acc_pitches}")
    else:
        failed += 1
        print(f"  [FAIL] v11_slur_mask_and_measure_accidentals: slur_ok={_slur_ok} sl_cnt={_sl_cnt} acc_ok={_acc_ok} upd={_acc_upd} pitches={_acc_pitches}")

    # 12. OMR v12 check: _detect_local_accidental recognizes synthetic '#', 'b', 'n' & ignores empty ROI
    _acc_s = _np.zeros((100, 120), dtype=_np.uint8)
    # Synthetic sharp '#' to the left of notehead (cx=70, cy=50, sp=16)
    _cv2.rectangle(_acc_s, (49, 36), (51, 64), 255, -1)
    _cv2.rectangle(_acc_s, (55, 36), (57, 64), 255, -1)
    _cv2.rectangle(_acc_s, (46, 44), (60, 46), 255, -1)
    _cv2.rectangle(_acc_s, (46, 54), (60, 56), 255, -1)
    _det_sharp = _op._detect_local_accidental(_acc_s, 70.0, 50.0, 16.0)

    _acc_b = _np.zeros((100, 120), dtype=_np.uint8)
    # Synthetic flat 'b': tall left stem + lower-half loop
    _cv2.rectangle(_acc_b, (48, 34), (50, 64), 255, -1)
    _cv2.rectangle(_acc_b, (48, 50), (57, 63), 255, 2)
    _det_flat = _op._detect_local_accidental(_acc_b, 70.0, 50.0, 16.0)

    _acc_n = _np.zeros((100, 120), dtype=_np.uint8)
    # Synthetic natural 'n': central box + top-left / bottom-right stems
    _cv2.rectangle(_acc_n, (48, 34), (50, 56), 255, -1)
    _cv2.rectangle(_acc_n, (54, 44), (56, 66), 255, -1)
    _cv2.rectangle(_acc_n, (48, 44), (56, 46), 255, -1)
    _cv2.rectangle(_acc_n, (48, 54), (56, 56), 255, -1)
    _det_nat = _op._detect_local_accidental(_acc_n, 70.0, 50.0, 16.0)

    _acc_empty = _op._detect_local_accidental(_np.zeros((100, 120), dtype=_np.uint8), 70.0, 50.0, 16.0)
    _v12_ok = (_det_sharp == "#" and _det_flat == "b" and _det_nat == "n" and _acc_empty == "")
    if _v12_ok:
        passed += 1
        print(f"  [PASS] v12_local_accidental_detector: sharp={_det_sharp!r} flat={_det_flat!r} nat={_det_nat!r} empty={_acc_empty!r}")
    else:
        failed += 1
        print(f"  [FAIL] v12_local_accidental_detector: sharp={_det_sharp!r} flat={_det_flat!r} nat={_det_nat!r} empty={_acc_empty!r}")

    # 24. Bundled PDF fixtures & engraved examples integrity
    _fix_dir = os.path.join(HERE, "fixtures")
    _ex_dir = os.path.join(HERE, "examples")
    _fix_pdfs = sorted(f for f in os.listdir(_fix_dir) if f.endswith(".pdf")) if os.path.isdir(_fix_dir) else []
    _ex_pdfs = sorted(f for f in os.listdir(_ex_dir) if f.endswith(".pdf")) if os.path.isdir(_ex_dir) else []
    _bad_hdr = []
    for _d, _fs in ((_fix_dir, _fix_pdfs), (_ex_dir, _ex_pdfs)):
        for _fn in _fs:
            with open(os.path.join(_d, _fn), "rb") as _fh:
                if _fh.read(5) != b"%PDF-":
                    _bad_hdr.append(_fn)
    if len(_fix_pdfs) >= 5 and len(_ex_pdfs) >= 18 and not _bad_hdr:
        passed += 1
        print(f"  [PASS] bundled_pdf_fixtures_and_examples: fixtures={len(_fix_pdfs)} examples={len(_ex_pdfs)}")
    else:
        failed += 1
        print(f"  [FAIL] bundled_pdf_fixtures_and_examples: fixtures={len(_fix_pdfs)} examples={len(_ex_pdfs)} bad={_bad_hdr}")

    # 25. v11: placeholder, footer, URL, watermark, and copyright text omission
    _ph_cases = ["Scanned Score (OMR Draft)", "Unknown (Scanned)", "OMR v10 Draft (engraved mode)", "Untitled Score", "TBD", ""]
    _ft_cases = ["Page 1", "p. 2", "1 / 4", "- 3 -", "https://example.com/score.pdf", "© 2026 All Rights Reserved", "Generated by LilyPond", "DRAFT ONLY", "42", "###"]
    _ok_cases = ["The Holly and the Ivy", "J. S. Bach", "Traditional English"]
    _ph_bad = [c for c in _ph_cases if not _op._is_placeholder_text(c)]
    _ft_bad = [c for c in _ft_cases if not _op._is_footer_or_junk_text(c)]
    _ok_bad = [c for c in _ok_cases if _op._is_placeholder_text(c) or _op._is_footer_or_junk_text(c)]
    _norm_dsl = _op.emit_dsl("Scanned Score (OMR Draft)", "treble", [_dyn_st], _dyn_notes, "engraved", subtitle="OMR v11 Draft (engraved)", composer="Unknown (Scanned)")
    if not _ph_bad and not _ft_bad and not _ok_bad and "title:" not in _norm_dsl and "subtitle:" not in _norm_dsl and "composer:" not in _norm_dsl:
        passed += 1
        print("  [PASS] v11_placeholder_and_footer_junk_filter")
    else:
        failed += 1
        print(f"  [FAIL] v11_placeholder_and_footer_junk_filter: ph_bad={_ph_bad} ft_bad={_ft_bad} ok_bad={_ok_bad} dsl={_norm_dsl!r}")

    # 26. v11: style-variant text normalization
    if _op._normalize_style_text("arr. J. Doe") == "Arranged by J. Doe" and _op._normalize_style_text("Trad. English") == "Traditional English":
        passed += 1
        print("  [PASS] v11_style_variant_text_normalization")
    else:
        failed += 1
        print("  [FAIL] v11_style_variant_text_normalization")

    # 27. v11: adaptive short-width staff detection fallback (20% page width)
    _short_img = _np.zeros((600, 1200), dtype=_np.uint8)
    for _li in range(5):
        _short_img[250 + _li * 15 : 252 + _li * 15, 480:720] = 255
    _short_staves, _ = _op.detect_staves(_short_img, "engraved")
    if len(_short_staves) == 1:
        passed += 1
        print("  [PASS] v11_adaptive_short_staff_detection")
    else:
        failed += 1
        print(f"  [FAIL] v11_adaptive_short_staff_detection: got {len(_short_staves)}")

    # 28. v11: phantom floating out-of-staff notehead rejection (no stem / no ledger)
    _ph_img = _np.zeros((220, 400), dtype=_np.uint8)
    _ph_st = _op.StaffInfo(index=0, y_lines=[100, 112, 124, 136, 148], staff_space=12.0, x_start=20, x_end=380, barlines_x=[40, 360])
    # Real note on staff with stem
    _cv2_ok = __import__("cv2")
    _cv2_ok.ellipse(_ph_img, (180, 124), (8, 6), -20, 0, 360, 255, -1)
    _cv2_ok.line(_ph_img, (186, 124), (186, 84), 255, 2)
    # Floating phantom blob far above staff (no stem, no ledger line)
    _cv2_ok.ellipse(_ph_img, (260, 65), (8, 6), -20, 0, 360, 255, -1)
    _ph_notes = _op.detect_notes(_ph_img, [_ph_st], "treble", "engraved")
    if len(_ph_notes) == 1 and abs(_ph_notes[0].x - 180) < 15:
        passed += 1
        print("  [PASS] v11_phantom_out_of_staff_rejection")
    else:
        failed += 1
        print(f"  [FAIL] v11_phantom_out_of_staff_rejection: notes={[(n.x, n.y, n.pitch) for n in _ph_notes]}")

    # 29. v12: dynamic/expression OCR normalization + zero pixel-leak guard
    _norm_ok = (
        _op._normalize_dynamic_ocr("mƒ") == "mf"
        and _op._normalize_dynamic_ocr("fƒ") == "ff"
        and _op._normalize_dynamic_ocr("cresc.") == "@cresc"
        and _op._normalize_dynamic_ocr("decresc.") == "@dim"
        and _op._normalize_dynamic_ocr("rit.") == "@rit"
    )
    _leak_caught = False
    try:
        _op._assert_no_pixel_coords_in_dsl("title: Bad\nV1:\nC4:4 x=120")
    except ValueError:
        _leak_caught = True
    if _norm_ok and _leak_caught:
        passed += 1
        print("  [PASS] v12_ocr_norm_and_pixel_leak_guard")
    else:
        failed += 1
        print(f"  [FAIL] v12_ocr_norm_and_pixel_leak_guard: norm_ok={_norm_ok} leak_caught={_leak_caught}")

    # 30. v12: detect_slurs multi-pitch arc separated from same-pitch tie
    _sl_img = _np.zeros((160, 420), dtype=_np.uint8)
    _sl_st = _op.StaffInfo(index=0, y_lines=[60, 72, 84, 96, 108], staff_space=12.0, x_start=10, x_end=410, barlines_x=[20, 400])
    # Multi-pitch slur spanning x=100..280 above staff
    for _px in range(100, 281):
        _t = (_px - 190) / 90.0
        _py = int(round(36 + 14 * (_t * _t)))
        _sl_img[_py : _py + 2, _px] = 255
    _sl_notes = [
        _op.DetectedNote(0, 0, 100, 96, "D4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 190, 84, "E4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 280, 72, "F4", "4", True, True, 0.9, 0),
    ]
    _found_slurs = _op.detect_slurs(_sl_img, [_sl_st], _sl_notes, "engraved")
    if len(_found_slurs) == 1 and _found_slurs[0].start_note == 0 and _found_slurs[0].end_note == 2 and _found_slurs[0].side == "above":
        passed += 1
        print(f"  [PASS] v12_detect_slurs_multi_pitch: count={len(_found_slurs)} side={_found_slurs[0].side}")
    else:
        failed += 1
        print(f"  [FAIL] v12_detect_slurs_multi_pitch: got={_found_slurs}")

    # 31. v12: detect_articulations staccato & tenuto
    _art_img = _np.zeros((160, 300), dtype=_np.uint8)
    _art_st = _op.StaffInfo(index=0, y_lines=[60, 72, 84, 96, 108], staff_space=12.0, x_start=10, x_end=290, barlines_x=[20, 280])
    # Staccato dot above note 0 (x=100)
    _cv2_a = __import__("cv2")
    _cv2_a.circle(_art_img, (100, 46), 2, 255, -1)
    # Tenuto dash above note 1 (x=180)
    _art_img[45:47, 173:187] = 255
    _art_notes = [
        _op.DetectedNote(0, 0, 100, 84, "B4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 180, 84, "B4", "4", True, True, 0.9, 0),
    ]
    _found_arts = _op.detect_articulations(_art_img, [_art_st], _art_notes, "engraved")
    _art_kinds = sorted((a.note_index, a.kind) for a in _found_arts)
    if (0, "stac") in _art_kinds and (1, "ten") in _art_kinds:
        passed += 1
        print(f"  [PASS] v12_detect_articulations_stac_ten: {_art_kinds}")
    else:
        failed += 1
        print(f"  [FAIL] v12_detect_articulations_stac_ten: {_art_kinds}")

    # 32. v12: detect_hairpins crescendo (<) below staff
    _hp_img = _np.zeros((220, 400), dtype=_np.uint8)
    _hp_st = _op.StaffInfo(index=0, y_lines=[60, 72, 84, 96, 108], staff_space=12.0, x_start=10, x_end=390, barlines_x=[20, 380])
    _cv2_a.line(_hp_img, (90, 140), (260, 132), 255, 2)
    _cv2_a.line(_hp_img, (90, 140), (260, 148), 255, 2)
    _hp_notes = [
        _op.DetectedNote(0, 0, 90, 84, "B4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 175, 84, "B4", "4", True, True, 0.9, 0),
        _op.DetectedNote(0, 0, 260, 84, "B4", "4", True, True, 0.9, 0),
    ]
    _found_hps = _op.detect_hairpins(_hp_img, [_hp_st], _hp_notes, "engraved")
    if len(_found_hps) == 1 and _found_hps[0].kind == "cresc" and _found_hps[0].start_note == 0 and _found_hps[0].end_note == 2:
        passed += 1
        print(f"  [PASS] v12_detect_hairpins_cresc: {_found_hps[0].kind} {(_found_hps[0].start_note, _found_hps[0].end_note)}")
    else:
        failed += 1
        print(f"  [FAIL] v12_detect_hairpins_cresc: got={_found_hps}")

    # 13. OMR v13 check: double flat ('bb'), double sharp ('##'), in-measure propagation + auto Tier-2a escalation
    _acc_bb = _np.zeros((100, 140), dtype=_np.uint8)
    # Two adjacent flats in [cx - 2.35*sp, cx - 0.56*sp] for cx=80, cy=50, sp=16
    _cv2.rectangle(_acc_bb, (45, 34), (47, 64), 255, -1)
    _cv2.rectangle(_acc_bb, (45, 50), (54, 63), 255, 2)
    _cv2.rectangle(_acc_bb, (57, 34), (59, 64), 255, -1)
    _cv2.rectangle(_acc_bb, (57, 50), (66, 63), 255, 2)
    _det_bb = _op._detect_local_accidental(_acc_bb, 80.0, 50.0, 16.0)

    _acc_x = _np.zeros((100, 140), dtype=_np.uint8)
    # Compact saltire 'x' double sharp (~16x16 centered at y=50, left of cx=80)
    _cv2.line(_acc_x, (49, 42), (65, 58), 255, 3)
    _cv2.line(_acc_x, (49, 58), (65, 42), 255, 3)
    _cv2.rectangle(_acc_x, (48, 41), (52, 45), 255, -1)
    _cv2.rectangle(_acc_x, (62, 41), (66, 45), 255, -1)
    _cv2.rectangle(_acc_x, (48, 55), (52, 59), 255, -1)
    _cv2.rectangle(_acc_x, (62, 55), (66, 59), 255, -1)
    _det_x = _op._detect_local_accidental(_acc_x, 80.0, 50.0, 16.0)

    _dacc_notes = [
        _op.DetectedNote(0, 0, 20.0, 60.0, "Fx4", "4", True, True, 0.92, 0),
        _op.DetectedNote(0, 0, 40.0, 60.0, "F4", "4", True, True, 0.92, 0),
        _op.DetectedNote(0, 0, 60.0, 60.0, "Bbb4", "4", True, True, 0.92, 0),
        _op.DetectedNote(0, 1, 100.0, 60.0, "F4", "4", True, True, 0.92, 0),
    ]
    _dacc_upd = _op.apply_measure_accidentals(_dacc_notes, "C")
    _dacc_st = _op.StaffInfo(index=0, y_lines=[50, 60, 70, 80, 90], staff_space=10.0, x_start=10, x_end=130, barlines_x=[80])
    _dacc_tr = _op.triage_uncertain_elements(_dacc_notes, [], [_dacc_st], "4/4")
    _rare_cands = [c for c in _dacc_tr["tier2_note_candidates"] if c["reason"] == "rare_double_accidental"]
    _v13_ok = (
        _det_bb == "bb"
        and _det_x == "##"
        and [n.pitch for n in _dacc_notes] == ["F##4", "F##4", "Bbb4", "F4"]
        and _dacc_upd == 1
        and len(_rare_cands) == 3
    )
    if _v13_ok:
        passed += 1
        print(f"  [PASS] v13_double_accidentals_detect_and_propagate: bb={_det_bb!r} x={_det_x!r} rare_escalated={len(_rare_cands)}")
    else:
        failed += 1
        print(f"  [FAIL] v13_double_accidentals_detect_and_propagate: bb={_det_bb!r} x={_det_x!r} pitches={[n.pitch for n in _dacc_notes]} upd={_dacc_upd} rare={len(_rare_cands)}")

    # 16. OMR v14: unified event_index (with rests) + expressive DSL wiring matching 03_parser.js contract
    _v14_st = _op.StaffInfo(index=0, y_lines=[40, 50, 60, 70, 80], staff_space=10.0, x_start=0, x_end=300, barlines_x=[180])
    _v14_notes = [
        _op.DetectedNote(0, 0, 50.0, 70.0, "r", "4", False, False, 0.95, 0),
        _op.DetectedNote(0, 0, 90.0, 70.0, "C4", "4", True, True, 0.95, 0),
        _op.DetectedNote(0, 0, 130.0, 65.0, "D4", "2", False, True, 0.95, 1),
    ]
    _v14_idx_map = _op._staff_note_index_map(_v14_notes)
    _v14_dsl = _op.emit_dsl(
        "Test v14", "treble", [_v14_st], _v14_notes, "engraved",
        key_sig="C", time_sig="4/4",
        dynamics=[{"staff_index": 0, "measure_index": 0, "note_index_in_measure": 1, "mark": "mf"}],
        hairpins=[{"staff_index": 0, "start_measure": 0, "start_note": 1, "end_measure": 0, "end_note": 2, "kind": "cresc", "confidence": 0.90}],
        ornaments=[{"staff_index": 0, "measure_index": 0, "note_index": 1, "kind": "tr", "confidence": 0.90}],
        articulations=[{"staff_index": 0, "measure_index": 0, "note_index": 1, "kind": "stac", "confidence": 0.90}],
        slurs=[{"staff_index": 0, "start_measure": 0, "start_note": 1, "end_measure": 0, "end_note": 2, "side": "above", "nesting_depth": 0, "confidence": 0.90}],
    )
    _v14_exp_ok = (
        _op._OMR_VERSION == "v17"
        and len(_v14_idx_map[0]) == 3
        and "r:4 @mf @< @tr ( C4:4!stac D4:2 @! )" in _v14_dsl
        and _op._PIXEL_LEAK_RE.search(_v14_dsl) is None
    )
    if _v14_exp_ok:
        passed += 1
        print("  [PASS] v14_expressive_dsl_unified_event_index: 03_parser.js contract + rest-safe indices ok")
    else:
        failed += 1
        print(f"  [FAIL] v14_expressive_dsl_unified_event_index: dsl={_v14_dsl!r}")

    # 17. OMR v14: exact rational Fraction triage (16th-note delta, full-bar rest in 3/4, pickup + closing partial)
    _t14_notes = [
        _op.DetectedNote(0, 0, 20.0, 70.0, "C4", "4", True, True, 0.95, 0),       # pickup 1/4 in 3/4
        _op.DetectedNote(0, 1, 60.0, 70.0, "r", "1", False, False, 0.95, 0),       # full-bar rest in 3/4 -> ok
        _op.DetectedNote(0, 2, 100.0, 70.0, "D4", "2", False, True, 0.95, 1),      # 1/2
        _op.DetectedNote(0, 2, 130.0, 70.0, "E4", "8.", True, True, 0.95, 2),      # 3/16 -> sum 11/16, delta -1/16!
        _op.DetectedNote(0, 3, 170.0, 70.0, "F4", "2", False, True, 0.95, 3),      # closing partial 1/2 + pickup 1/4 == 3/4
    ]
    _t14 = _op.triage_uncertain_elements(_t14_notes, [], [_v14_st], "3/4")
    _mc14 = _t14["tier2_measure_candidates"]
    _t14_ok = (
        _t14["tier1_accepted_measures"] == 3
        and len(_mc14) == 1
        and _mc14[0]["measure_index"] == 2
        and _mc14[0]["exact_delta"] == "-1/16"
        and _mc14[0]["suggested_tier"] == "tier2a_glyph"
        and any(pr["op"] == "SET_DURATION" and pr["cost"] == 1 for pr in _mc14[0]["proposals"])
        and any(pr["op"] == "INSERT_REST" and pr["cost"] == 2 and pr["duration"] == "1/16" for pr in _mc14[0]["proposals"])
    )
    if _t14_ok:
        passed += 1
        print(f"  [PASS] v14_exact_rational_triage_fraction: delta={_mc14[0]['exact_delta']} proposals={len(_mc14[0]['proposals'])} tier1_m={_t14['tier1_accepted_measures']}")
    else:
        failed += 1
        print(f"  [FAIL] v14_exact_rational_triage_fraction: triage={_t14}")

    # 18. OMR v15: small-staff (sp=11.5) down-stem inside former [-0.68,-0.36]*sp dead zone + '='-bar twin rejection
    _s15_img = _np.zeros((100, 100), dtype=_np.uint8)
    # Stem at dx = -0.56*11.5 = -6.4 px (~x=43..44) extending 36 px down from cy=30
    _s15_img[30:68, 43:45] = 255
    _s15_ok, _s15_dir = _op._scan_stem(_s15_img, 50.0, 30.0, 11.5, pad_ratio=0.92)
    # '=' twin bars above note should NOT trigger 'ten'
    _eq_img = _np.zeros((120, 160), dtype=_np.uint8)
    _eq_st = _op.StaffInfo(index=0, y_lines=[50, 62, 74, 86, 98], staff_space=12.0, x_start=0, x_end=159, barlines_x=[])
    _eq_notes = [_op.DetectedNote(0, 0, 80.0, 74.0, "B4", "4", True, True, 0.95, 4)]
    _eq_img[34:36, 74:86] = 255
    _eq_img[39:41, 74:86] = 255  # 5 px (~0.42*sp) apart -> '=' sign
    _eq_arts = _op.detect_articulations(_eq_img, [_eq_st], _eq_notes)
    # 3-column engraved flag majority vote: [1, 1, 2] -> 1
    _f15_img = _np.zeros((100, 80), dtype=_np.uint8)
    _f15_img[20:65, 20:22] = 255  # stem at x=20
    _f15_img[22:25, 22:36] = 255  # single flag stroke across p1..p3 (sp=20 -> x=26,29,33)
    _f15_img[29:32, 32:34] = 255  # tiny curved tail creating 2nd run strictly at p3 (x=33)
    _f15_cnt = _op._count_stem_flags(_f15_img, 20, 20, 65, "up", 20.0, mode="engraved")
    _v15_ok = (_op._OMR_VERSION == "v17" and _s15_ok and _s15_dir == "down" and len(_eq_arts) == 0 and _f15_cnt == 1)
    if _v15_ok:
        passed += 1
        print(f"  [PASS] v15_small_staff_stem_flag_and_eq_guard: stem={(_s15_ok, _s15_dir)} eq_arts={len(_eq_arts)} flag={_f15_cnt}")
    else:
        failed += 1
        print(f"  [FAIL] v15_small_staff_stem_flag_and_eq_guard: ver={_op._OMR_VERSION} stem={(_s15_ok, _s15_dir)} eq_arts={_eq_arts} flag={_f15_cnt}")


    # 19. OMR v16: courtesy-natural rule, 'Fx4' double-sharp guard & triage, metadata '12px' exemption, empty-image safety
    _cn_notes = [
        _op.DetectedNote(0, 0, 20.0, 70.0, "E4", "4", True, True, 0.95, 0, accidental="n", raw_diatonic_pitch="E4"),
        _op.DetectedNote(0, 0, 50.0, 70.0, "E4", "4", True, True, 0.95, 0, accidental="#", raw_diatonic_pitch="E4"),
        _op.DetectedNote(0, 0, 80.0, 70.0, "E4", "4", True, True, 0.95, 0, accidental="n", raw_diatonic_pitch="E4"),
    ]
    _op.resolve_measure_accidentals(_cn_notes, "C")
    _cn_pitches = [n.pitch for n in _cn_notes]
    _fx_kept = _op.apply_key_signature("Fx4", "D")
    # Unsorted triage input with 'Fx4' double-sharp must still sort by x and flag rare_double_accidental
    _tr16_notes = [
        _op.DetectedNote(0, 0, 90.0, 70.0, "Fx4", "2", False, True, 0.95, 1),
        _op.DetectedNote(0, 0, 20.0, 70.0, "C4", "2", False, True, 0.95, 0),
    ]
    _tr16 = _op.triage_uncertain_elements(_tr16_notes, [], [_v14_st], "4/4")
    _tr16_n = _tr16.get("tier2_note_candidates", [])
    # Header metadata containing '12px' must NOT trigger pixel-leak guard
    _op._assert_no_pixel_coords_in_dsl("title: Test 12px\nmeter: 4/4\nC4:4 ||")
    # Empty 1x1 white/black images must not crash preprocess/detect_staves
    _e_w = _np.full((1, 1), 255, dtype=_np.uint8)
    _e_b = _np.zeros((1, 1), dtype=_np.uint8)
    _, _eb_w, _ = _op.preprocess(_e_w, "engraved")
    _, _eb_b, _ = _op.preprocess(_e_b, "engraved")
    _st_w, _ = _op.detect_staves(_eb_w, "engraved")
    _st_b, _ = _op.detect_staves(_eb_b, "engraved")
    # pytesseract=None fallback must emit clean warning and empty result without crashing
    _orig_tess = _op.pytesseract
    try:
        _op.pytesseract = None
        _dyn_none = _op.ocr_dynamics(_np.full((60, 120), 255, dtype=_np.uint8), _np.zeros((60, 120), dtype=_np.uint8), _np.zeros((60, 120), dtype=_np.uint8), [])
    finally:
        _op.pytesseract = _orig_tess
    _v16_ok = (
        _op._OMR_VERSION == "v17"
        and _cn_pitches == ["E4", "E#4", "En4"]
        and _fx_kept == "Fx4"
        and len(_tr16_n) == 1
        and _tr16_n[0]["note_index_in_measure"] == 1
        and _tr16_n[0]["reason"] == "rare_double_accidental"
        and _st_w == []
        and _st_b == []
        and _dyn_none == []
    )
    if _v16_ok:
        passed += 1
        print(f"  [PASS] v16_courtesy_natural_double_sharp_and_safety: cn={_cn_pitches} fx={_fx_kept!r} tr_idx={_tr16_n[0]['note_index_in_measure']}")
    else:
        failed += 1
        print(f"  [FAIL] v16_courtesy_natural_double_sharp_and_safety: cn={_cn_pitches} fx={_fx_kept!r} tr={_tr16_n}")


    # 20. OMR v17: camera/handwritten restoration helpers (quad <=1.5deg skip, morph flatten, bleed ramp, Sauvola) + Python tuplet Fraction parity
    _q_flat = _np.full((240, 320), 255, dtype=_np.uint8)
    _cv2.rectangle(_q_flat, (20, 20), (300, 220), 0, 2)
    _, _q_skipped = _op._maybe_dewarp_quad(_q_flat, skip_deg=1.5)
    _grad = _np.tile(_np.linspace(120, 250, 240, dtype=_np.uint8), (180, 1))
    _flat_out = _op._flatten_illumination(_grad, 12.0)
    _grad_spread_before = int(_grad.max()) - int(_grad.min())
    _grad_spread_after = int(_flat_out.max()) - int(_flat_out.min())
    _bleed_in = _np.full((100, 100), 245, dtype=_np.uint8)
    _bleed_in[20:40, 20:40] = 225  # faint verso ink
    _bleed_in[60:80, 60:80] = 30   # real dark ink
    _bleed_out = _op._suppress_bleed_through(_bleed_in, handwritten=False)
    _sauv_bin = _op._sauvola_binarize(_bleed_out, 21, k=0.20)
    _tup_trip = _op._event_duration_fraction("8", [(2, 3)])
    _tup_quint = _op._event_duration_fraction("16", [(4, 5)])
    _tup_sept = _op._event_duration_fraction("16", [(4, 7)])
    _v17_ok = (
        _op._OMR_VERSION == "v17"
        and _q_skipped is False
        and _grad_spread_after < _grad_spread_before
        and int(_bleed_out[30, 30]) > int(_bleed_in[30, 30])
        and int(_bleed_out[70, 70]) <= 35
        and int(_sauv_bin[70, 70]) == 255
        and int(_sauv_bin[5, 5]) == 0
        and _tup_trip == _Fraction(1, 12)
        and _tup_quint == _Fraction(1, 20)
        and _tup_sept == _Fraction(1, 28)
    )
    if _v17_ok:
        passed += 1
        print(f"  [PASS] v17_restoration_and_tuplet_parity: spread={_grad_spread_before}->{_grad_spread_after} trip={_tup_trip} quint={_tup_quint} sept={_tup_sept}")
    else:
        failed += 1
        print(f"  [FAIL] v17_restoration_and_tuplet_parity: q_skip={_q_skipped} spread={_grad_spread_before}->{_grad_spread_after} bleed={(_bleed_out[30,30], _bleed_out[70,70])} trip={_tup_trip}")

    print(f"=== OMR v17 PIPELINE TEST: {passed}/{passed + failed} passed ({failed} failed) ===")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
