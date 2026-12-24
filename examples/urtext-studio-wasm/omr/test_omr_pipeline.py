#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Regression test suite for Urtext Studio OMR v1 (engraved, camera, handwritten)."""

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
    os.path.join(HERE, "..", "web", "holly_part_v4_bassoon_portrait.pdf"),
    "/working_dir/c_cd303d52d1c9a843/artifacts/file_generation/ttl=63d/output/holly_part_v4_bassoon_portrait.pdf",
]


def _render_source_png(tmpdir: str) -> str:
    pdf_path = next((p for p in HOLLY_PDF_CANDIDATES if os.path.exists(p)), None)
    if pdf_path:
        prefix = os.path.join(tmpdir, "src")
        subprocess.run(["pdftoppm", "-png", "-r", "200", pdf_path, prefix], check=True)
        out = f"{prefix}-1.png"
        if os.path.exists(out):
            return out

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

    print(f"=== OMR v1 PIPELINE TEST: {passed}/{passed + failed} passed ({failed} failed) ===")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
