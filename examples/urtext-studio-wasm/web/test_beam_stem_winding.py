#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Regression render test: stem-to-beam junction integrity & consistent SVG winding.

Guards against white voids punched out where stems overlap beams inside a batched
`<path data-beam-count fill-rule="nonzero">` (caused by opposing CW/CCW quad winding).

Two independent, layout-tolerant checks:
1. Mathematical winding invariant on every quad subpath in every batched beam/stem path:
   all quads must share the same winding sign (so `nonzero` fill-rule never cancels).
2. Real rasterized PDF pixel check (using a compact UP/DOWN-stem 8th & 16th note test
   score rendered through Chromium PDF -> pdftoppm): checks that no dark beam-stem region
   contains an enclosed interior white hole pixel (robust to slight zoom/margin/spacing shifts).
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from render_pdf import WarmPdfRenderer  # noqa: E402

TEST_DSL = """title: Beam Winding Regression
time: 4/4
key: C
clef: treble

V1:
(C4:8 D4:8) (E4:8 F4:8) (G4:16 A4:16 G4:16 F4:16) (E4:8 D4:8) |
(E5:8 D5:8) (C5:8 B4:8) (F5:16 E5:16 D5:16 C5:16) (B4:8 C5:8) ||
"""

QUAD_RE = re.compile(
    r"M\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)"
    r"\s*L\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)"
    r"\s*L\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)"
    r"\s*L\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s*Z"
)


def signed_cross(pts):
    (x0, y0), (x1, y1), (x2, y2) = pts[0], pts[1], pts[2]
    return (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0)


def check_winding_invariant(renderer: WarmPdfRenderer) -> tuple[bool, str]:
    dsl_json = json.dumps(TEST_DSL)
    paths = renderer._cdp.eval(f"""(() => {{
        const ed = document.getElementById('dsl-editor');
        ed.value = {dsl_json};
        document.getElementById('btn-dsl-apply').click();
        return Array.from(document.querySelectorAll('#pages-container svg path[data-beam-count]'))
            .map(p => ({{
                fillRule: p.getAttribute('fill-rule') || 'nonzero',
                beamCount: parseInt(p.getAttribute('data-beam-count') || '0', 10),
                d: p.getAttribute('d') || ''
            }}));
    }})()""")
    if not paths:
        return False, "No batched path[data-beam-count] elements found"

    total_quads = 0
    pos_quads = 0
    neg_quads = 0
    beam_total = 0
    for p in paths:
        beam_total += p["beamCount"]
        for m in QUAD_RE.finditer(p["d"]):
            vals = [float(v) for v in m.groups()]
            pts = [(vals[0], vals[1]), (vals[2], vals[3]), (vals[4], vals[5]), (vals[6], vals[7])]
            c = signed_cross(pts)
            total_quads += 1
            if c > 1e-6:
                pos_quads += 1
            elif c < -1e-6:
                neg_quads += 1

    if beam_total < 4 or total_quads < 10:
        return False, f"Unexpectedly few beams/quads (beams={beam_total}, quads={total_quads})"
    if pos_quads > 0 and neg_quads > 0:
        return False, f"Mixed winding signs in nonzero fill-rule batch: pos={pos_quads}, neg={neg_quads}"
    return True, f"beams={beam_total} quads={total_quads} pos={pos_quads} neg={neg_quads}"


def check_raster_no_interior_voids(renderer: WarmPdfRenderer) -> tuple[bool, str]:
    pdftoppm = shutil.which("pdftoppm")
    if not pdftoppm:
        return True, "SKIP (pdftoppm not installed)"
    try:
        import numpy as np
        from PIL import Image
    except ImportError:
        return True, "SKIP (PIL/numpy not installed)"

    pdf_bytes = renderer.render(TEST_DSL, paper="letter", landscape=True, fit_one_page=True)
    with tempfile.TemporaryDirectory(prefix="urtext_beam_") as td:
        pdf_path = os.path.join(td, "beam.pdf")
        png_prefix = os.path.join(td, "beam_p")
        with open(pdf_path, "wb") as f:
            f.write(pdf_bytes)
        subprocess.run([pdftoppm, "-png", "-r", "200", pdf_path, png_prefix], check=True)
        png_path = png_prefix + "-1.png"
        if not os.path.exists(png_path):
            return False, "pdftoppm did not emit page 1 PNG"

        arr = np.array(Image.open(png_path).convert("L"))
        # Dark ink mask (beams, stems, noteheads); exclude page edges/margins
        dark = arr < 90
        # A stem-beam cancellation void creates a tiny bright rectangular island
        # fully enclosed on all 4 cardinal sides (within 1-4px) by solid dark ink.
        h, w = dark.shape
        # Restrict to the interior measure region (excludes title text, treble clef, and time sig counters)
        y0, y1 = int(h * 0.14), int(h * 0.45)
        x0, x1 = int(w * 0.16), int(w * 0.94)
        band = dark[y0:y1, x0:x1]
        # Any pixel that is bright (>200) inside a solid dark beam/stem junction
        # has dark pixels strictly above, below, left, AND right within a few px.
        white = arr[y0:y1, x0:x1] > 200
        # Simple 4-direction dark-bracket test at r=3..5px detects 1-5px pinholes
        # inside thick strokes (beams are ~9-11px thick at 200 DPI).
        # Noteheads in TEST_DSL are all solid (8th and 16th notes only — zero half/whole notes).
        up = np.zeros_like(white)
        dn = np.zeros_like(white)
        lf = np.zeros_like(white)
        rt = np.zeros_like(white)
        for r in range(1, 5):
            up[r:, :] |= band[:-r, :]
            dn[:-r, :] |= band[r:, :]
            lf[:, r:] |= band[:, :-r]
            rt[:, :-r] |= band[:, r:]
        enclosed = white & up & dn & lf & rt
        # Find largest 4-connected bright void cluster (real stem-beam voids are ~25-60px at 200 DPI;
        # ignore tiny <=5px anti-aliased tangent corners between noteheads/stafflines).
        seen = np.zeros_like(enclosed, dtype=bool)
        max_cluster = 0
        ys, xs = np.nonzero(enclosed)
        bh, bw = enclosed.shape
        for sy, sx in zip(ys.tolist(), xs.tolist()):
            if seen[sy, sx]:
                continue
            stack = [(sy, sx)]
            seen[sy, sx] = True
            cnt = 0
            while stack:
                cy, cx = stack.pop()
                cnt += 1
                for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                    ny, nx = cy + dy, cx + dx
                    if 0 <= ny < bh and 0 <= nx < bw and enclosed[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        stack.append((ny, nx))
            if cnt > max_cluster:
                max_cluster = cnt
        if max_cluster >= 6:
            return False, f"Detected enclosed void cluster of {max_cluster}px in solid 8th/16th note score"
        return True, f"max_void_cluster={max_cluster}px (total_aa_px={int(enclosed.sum())}, shape={w}x{h})"


def main() -> int:
    renderer = WarmPdfRenderer()
    passed = 0
    failed = 0
    try:
        renderer._ensure_alive_locked()
        for name, fn in [
            ("svg_beam_stem_winding_invariant", check_winding_invariant),
            ("raster_no_beam_stem_interior_voids", check_raster_no_interior_voids),
        ]:
            ok, msg = fn(renderer)
            print(f"  [{'PASS' if ok else 'FAIL'}] {name}: {msg}")
            if ok:
                passed += 1
            else:
                failed += 1
    finally:
        renderer.close()
    print(f"=== BEAM/STEM WINDING REGRESSION TEST: {passed}/{passed + failed} passed ({failed} failed) ===")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
