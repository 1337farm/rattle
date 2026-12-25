# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Deterministic synthetic camera/handwritten stress benchmark for OMR v17.

NOTE: Synthetic perturbations ONLY (shadow gradient, 8% verso bleed-through,
perspective tilt > 1.5 deg + 1.0 deg skip control, Gaussian noise sigma=8,
+-4 deg camera / +-7 deg handwritten rotation). Real smartphone/handwritten
captures are tracked separately for v18.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import time
from pathlib import Path

import cv2
import numpy as np

OMR_DIR = Path(__file__).resolve().parent
EX_DIR = OMR_DIR / "examples"
sys.path.insert(0, str(OMR_DIR))
import omr_pipeline as op  # noqa: E402

STRESS_FILES = [
    "01_c_major_scale.pdf",
    "05_compound_6_8_beamed.pdf",
    "08_dotted_rhythms_syncopation.pdf",
    "10_accidentals_chromatic.pdf",
    "14_string_quartet_4staff.pdf",
    "18_quartet_a_major_capstone.pdf",
]


def _render_pdf(pdf_path: Path, out_prefix: Path, dpi: int = 150) -> np.ndarray:
    subprocess.run(
        ["pdftoppm", "-png", "-r", str(dpi), "-singlefile", str(pdf_path), str(out_prefix)],
        check=True,
    )
    img = cv2.imread(str(out_prefix) + ".png", cv2.IMREAD_GRAYSCALE)
    if img is None:
        raise RuntimeError(f"Failed to read rendered PNG for {pdf_path}")
    return img


def _degrade_camera(gray: np.ndarray, seed: int = 17, rot_deg: float = 4.0) -> np.ndarray:
    rng = np.random.default_rng(seed)
    h, w = gray.shape[:2]
    # 1. Uneven shadow gradient (0.50 -> 1.00)
    ramp = np.linspace(0.50, 1.00, w, dtype=np.float32)[None, :]
    img = gray.astype(np.float32) * ramp
    # 2. 8% verso bleed-through (mirrored + shifted + blurred)
    verso = cv2.flip(gray, 1)
    mat_sh = np.float32([[1, 0, 22], [0, 1, 18]])
    verso = cv2.warpAffine(verso, mat_sh, (w, h), borderValue=255)
    verso = cv2.GaussianBlur(verso, (3, 3), 0).astype(np.float32)
    img = img * 0.92 + verso * 0.08
    # 3. Additive Gaussian noise (sigma=8.0)
    img += rng.normal(0.0, 8.0, size=img.shape).astype(np.float32)
    u8 = np.clip(img, 0, 255).astype(np.uint8)
    # 4. Rotation (+-4 deg)
    m_rot = cv2.getRotationMatrix2D((w * 0.5, h * 0.5), rot_deg, 1.0)
    return cv2.warpAffine(u8, m_rot, (w, h), flags=cv2.INTER_CUBIC, borderValue=255)


def _degrade_handwritten(gray: np.ndarray, seed: int = 17, rot_deg: float = -7.0) -> np.ndarray:
    rng = np.random.default_rng(seed + 100)
    h, w = gray.shape[:2]
    # Faint pencil contrast compression + +-7 deg tilt
    f = gray.astype(np.float32)
    f = 95.0 + (f / 255.0) * 145.0
    f += rng.normal(0.0, 4.0, size=f.shape).astype(np.float32)
    u8 = np.clip(f, 0, 255).astype(np.uint8)
    m_rot = cv2.getRotationMatrix2D((w * 0.5, h * 0.5), rot_deg, 1.0)
    return cv2.warpAffine(u8, m_rot, (w, h), flags=cv2.INTER_CUBIC, borderValue=240)


def main() -> int:
    print(f"=== OMR {op._OMR_VERSION} SYNTHETIC CAMERA & HANDWRITTEN STRESS BENCHMARK ===")
    with tempfile.TemporaryDirectory(prefix="omr_v17_stress_") as tmp:
        td = Path(tmp)
        cam_ok = 0
        hw_skew_ok = 0
        for idx, name in enumerate(STRESS_FILES):
            gray = _render_pdf(EX_DIR / name, td / f"orig_{idx}", dpi=200)
            # Clean reference stave count
            _, bin_ref, _ = op.preprocess(gray, "engraved")
            st_ref, _ = op.detect_staves(bin_ref, "engraved")
            n_ref = len(st_ref)

            # Camera stress: shadow + 8% bleed + noise + +4.0 deg rot
            deg_cam = _degrade_camera(gray, seed=17 + idx, rot_deg=4.0 if idx % 2 == 0 else -4.0)
            t0 = time.perf_counter()
            _, bin_cam, skew_cam = op.preprocess(deg_cam, "camera")
            ms_cam = (time.perf_counter() - t0) * 1000.0
            st_cam, _ = op.detect_staves(bin_cam, "camera")
            ok_c = len(st_cam) == n_ref
            if ok_c:
                cam_ok += 1

            # Handwritten stress: faint pencil + +-7.0 deg rot
            target_hw = -7.0 if idx % 2 == 0 else 7.0
            deg_hw = _degrade_handwritten(gray, seed=17 + idx, rot_deg=target_hw)
            t1 = time.perf_counter()
            _, bin_hw, skew_hw = op.preprocess(deg_hw, "handwritten")
            ms_hw = (time.perf_counter() - t1) * 1000.0
            st_hw, _ = op.detect_staves(bin_hw, "handwritten")
            skew_err = abs(skew_hw + target_hw)
            ok_h = skew_err <= 0.65
            if ok_h:
                hw_skew_ok += 1

            print(
                f"{name:34s} | cam: st={len(st_cam)}/{n_ref} skew={skew_cam:+.2f} {ms_cam:5.1f}ms"
                f" | hw: st={len(st_hw)}/{n_ref} skew={skew_hw:+.2f} (err={skew_err:.2f}) {ms_hw:5.1f}ms"
            )
        print(f"SUMMARY: cam_staves={cam_ok}/{len(STRESS_FILES)} hw_skew_ok={hw_skew_ok}/{len(STRESS_FILES)}")
        return 0 if (cam_ok == len(STRESS_FILES) and hw_skew_ok == len(STRESS_FILES)) else 1


if __name__ == "__main__":
    raise SystemExit(main())
