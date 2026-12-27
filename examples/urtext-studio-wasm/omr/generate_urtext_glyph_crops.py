#!/usr/bin/env python3
"""Generate exact 64x48 uint8 training crops directly from Urtext Studio `05_glyphs.js`.

Uses `node` to evaluate the real procedural SVG path strings (`TREBLE_RIBBON`,
`BASS_RIBBON`, `ACC_*_D`, `NH_*_D`, `FLAG_D_*`, `REST_16_D`, `HEAD_SOLID`)
verbatim from `examples/urtext-studio-wasm/web/src/js/05_glyphs.js`, then
rasterizes them with exact cubic Bezier flattening and OpenCV/NumPy polygon
filling at `sp = 8.0 px` onto 5-line staves with realistic augmentation.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ProcessPoolExecutor, as_completed
import os
import sys
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Tuple

import cv2
import numpy as np

THIS_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(THIS_DIR))
import tier2a_model as tm  # noqa: E402

DEFAULT_GLYPHS_JS = THIS_DIR.parent / "web" / "src" / "js" / "05_glyphs.js"


def extract_urtext_svg_paths(glyphs_js_path: Path) -> Dict[str, str]:
    """Evaluate `05_glyphs.js` constants via Node without modifying the source file."""
    src = glyphs_js_path.read_text(encoding="utf-8")
    # Slice only up to `const GLYPHS = {` so we don't need DOM helpers.
    marker = "const GLYPHS = {"
    idx = src.find(marker)
    if idx < 0:
        raise RuntimeError(f"Could not find `{marker}` in {glyphs_js_path}")
    snippet = src[:idx]
    node_script = (
        "const f3 = (n) => Number(n).toFixed(3);\n"
        "const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));\n"
        + snippet
        + "\nconsole.log(JSON.stringify({\n"
        "  TREBLE_RIBBON,\n"
        "  BASS_RIBBON,\n"
        "  HEAD_SOLID,\n"
        "  ACC_SHARP_D,\n"
        "  ACC_FLAT_D,\n"
        "  ACC_NAT_D,\n"
        "  ACC_DBL_SHARP_D,\n"
        "  ACC_DBL_FLAT_D,\n"
        "  NH_WHOLE_D,\n"
        "  NH_HALF_D,\n"
        "  FLAG_D_8,\n"
        "  FLAG_D_16,\n"
        "  FLAG_D_32,\n"
        "  REST_16_D\n"
        "}));\n"
    )
    proc = subprocess.run(
        ["node", "-e", node_script],
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(proc.stdout)


_TOKEN_RE = re.compile(r"[MLHVQCZmlhvqcz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")


def _sample_cubic(p0, p1, p2, p3, n: int = 12) -> List[Tuple[float, float]]:
    pts = []
    for i in range(1, n + 1):
        t = i / n
        mt = 1.0 - t
        x = (mt**3) * p0[0] + 3 * (mt**2) * t * p1[0] + 3 * mt * (t**2) * p2[0] + (t**3) * p3[0]
        y = (mt**3) * p0[1] + 3 * (mt**2) * t * p1[1] + 3 * mt * (t**2) * p2[1] + (t**3) * p3[1]
        pts.append((x, y))
    return pts


def parse_svg_path_subpaths(d: str) -> List[List[Tuple[float, float]]]:
    """Parse SVG M/L/H/V/C/Z path commands into closed polyline subpaths."""
    toks = _TOKEN_RE.findall(d)
    subpaths: List[List[Tuple[float, float]]] = []
    cur: List[Tuple[float, float]] = []
    x, y = 0.0, 0.0
    sx, sy = 0.0, 0.0
    i = 0
    cmd = ""
    while i < len(toks):
        tok = toks[i]
        if tok.isalpha():
            cmd = tok
            i += 1
        if cmd in ("M", "m"):
            nx, ny = float(toks[i]), float(toks[i + 1])
            i += 2
            if cmd == "m":
                x += nx
                y += ny
            else:
                x, y = nx, ny
            if cur:
                subpaths.append(cur)
            cur = [(x, y)]
            sx, sy = x, y
            cmd = "L" if cmd == "M" else "l"
        elif cmd in ("L", "l"):
            nx, ny = float(toks[i]), float(toks[i + 1])
            i += 2
            if cmd == "l":
                x += nx
                y += ny
            else:
                x, y = nx, ny
            cur.append((x, y))
        elif cmd in ("H", "h"):
            nx = float(toks[i])
            i += 1
            x = x + nx if cmd == "h" else nx
            cur.append((x, y))
        elif cmd in ("V", "v"):
            ny = float(toks[i])
            i += 1
            y = y + ny if cmd == "v" else ny
            cur.append((x, y))
        elif cmd in ("C", "c"):
            x1, y1 = float(toks[i]), float(toks[i + 1])
            x2, y2 = float(toks[i + 2]), float(toks[i + 3])
            x3, y3 = float(toks[i + 4]), float(toks[i + 5])
            i += 6
            if cmd == "c":
                x1, y1 = x + x1, y + y1
                x2, y2 = x + x2, y + y2
                x3, y3 = x + x3, y + y3
            cur.extend(_sample_cubic((x, y), (x1, y1), (x2, y2), (x3, y3), n=10))
            x, y = x3, y3
        elif cmd in ("Z", "z"):
            if cur:
                cur.append((sx, sy))
                subpaths.append(cur)
                cur = []
            x, y = sx, sy
            cmd = ""
        else:
            raise ValueError(f"Unsupported SVG command: {cmd!r}")
    if cur:
        subpaths.append(cur)
    return subpaths


def _fill_subpaths_evenodd(
    canvas: np.ndarray,
    subpaths: List[List[Tuple[float, float]]],
    cx: float,
    cy: float,
    scale_x: float,
    scale_y: float,
    ink_val: int,
    bg_val: int,
) -> None:
    """Rasterize subpaths using XOR even-odd mask so hollow noteheads/flats keep white counters."""
    h, w = canvas.shape
    mask = np.zeros((h, w), dtype=np.uint8)
    for sp in subpaths:
        if len(sp) < 3:
            continue
        pts = np.array([[cx + px * scale_x, cy + py * scale_y] for (px, py) in sp], dtype=np.float32)
        pts_i = np.round(pts * 4.0).astype(np.int32)
        layer = np.zeros((h, w), dtype=np.uint8)
        cv2.fillPoly(layer, [pts_i], 1, shift=2)
        mask ^= layer
    canvas[mask == 1] = ink_val


def _draw_staff(canvas: np.ndarray, sp: float, y_mid: float, thick: int, ink: int) -> None:
    h, w = canvas.shape
    for k in (-2, -1, 0, 1, 2):
        y = int(round(y_mid + k * sp))
        if 0 <= y < h:
            cv2.line(canvas, (0, y), (w - 1, y), ink, max(1, thick))


def _render_solid_head(canvas, cx, cy, sp, head_solid, ink):
    rx = int(round(head_solid["a"] * sp))
    ry = int(round(head_solid["b"] * sp))
    cv2.ellipse(canvas, (int(round(cx)), int(round(cy))), (rx, ry), -18, 0, 360, ink, -1, cv2.LINE_AA)


def _render_crop(
    class_name: str,
    paths: Dict[str, List[List[Tuple[float, float]]]],
    head_solid: Dict[str, float],
    rng: np.random.Generator,
) -> np.ndarray:
    h, w = tm.INPUT_H, tm.INPUT_W
    bg = int(rng.integers(236, 256))
    ink = int(rng.integers(5, 48))
    canvas = np.full((h, w), bg, dtype=np.uint8)

    sp = tm.CROP_SCALE_PX_PER_SP * float(rng.uniform(0.92, 1.08))
    cx = w * 0.5 + float(rng.uniform(-2.2, 2.2))
    cy = h * 0.5 + float(rng.uniform(-2.2, 2.2))
    if rng.random() < 0.88:
        _draw_staff(canvas, sp, h * 0.5 + float(rng.uniform(-3.0, 3.0)), 1, int(ink + rng.integers(0, 28)))

    sx = sp * float(rng.uniform(0.93, 1.07))
    sy = sp * float(rng.uniform(0.93, 1.07))

    if class_name == "clef_treble":
        _fill_subpaths_evenodd(canvas, paths["TREBLE_RIBBON"], cx - 1.15 * sx, cy - 1.65 * sy, sx * 0.92, sy * 0.92, ink, bg)
    elif class_name == "clef_bass":
        _fill_subpaths_evenodd(canvas, paths["BASS_RIBBON"], cx - 0.55 * sx, cy - 1.25 * sy, sx * 0.95, sy * 0.95, ink, bg)
        # Bass clef dots
        cv2.circle(canvas, (int(round(cx + 0.95 * sx)), int(round(cy - 0.5 * sy))), max(1, int(round(0.22 * sp))), ink, -1, cv2.LINE_AA)
        cv2.circle(canvas, (int(round(cx + 0.95 * sx)), int(round(cy + 0.5 * sy))), max(1, int(round(0.22 * sp))), ink, -1, cv2.LINE_AA)
    elif class_name == "clef_c":
        # Urtext C-clef geometry: thick left bar + thin inner bar + twin curves
        x0 = cx - 0.85 * sx
        cv2.rectangle(canvas, (int(x0), int(cy - 2.0 * sy)), (int(x0 + 0.36 * sx), int(cy + 2.0 * sy)), ink, -1)
        cv2.rectangle(canvas, (int(x0 + 0.58 * sx), int(cy - 2.0 * sy)), (int(x0 + 0.72 * sx), int(cy + 2.0 * sy)), ink, -1)
        for sign in (-1, 1):
            cv2.ellipse(canvas, (int(x0 + 1.08 * sx), int(cy + sign * 0.95 * sy)), (max(2, int(0.68 * sx)), max(2, int(0.88 * sy))), 0, -90, 90, ink, max(1, int(0.22 * sp)), cv2.LINE_AA)
    elif class_name == "acc_#":
        _fill_subpaths_evenodd(canvas, paths["ACC_SHARP_D"], cx, cy, sx * 1.15, sy * 1.15, ink, bg)
    elif class_name == "acc_b":
        _fill_subpaths_evenodd(canvas, paths["ACC_FLAT_D"], cx, cy, sx * 1.15, sy * 1.15, ink, bg)
    elif class_name == "acc_n":
        _fill_subpaths_evenodd(canvas, paths["ACC_NAT_D"], cx, cy, sx * 1.15, sy * 1.15, ink, bg)
    elif class_name == "acc_##":
        _fill_subpaths_evenodd(canvas, paths["ACC_DBL_SHARP_D"], cx, cy, sx * 1.15, sy * 1.15, ink, bg)
    elif class_name == "acc_bb":
        _fill_subpaths_evenodd(canvas, paths["ACC_DBL_FLAT_D"], cx - 0.32 * sx, cy, sx * 1.05, sy * 1.05, ink, bg)
        _fill_subpaths_evenodd(canvas, paths["ACC_DBL_FLAT_D"], cx + 0.32 * sx, cy, sx * 1.05, sy * 1.05, ink, bg)
    elif class_name == "nh_solid":
        _render_solid_head(canvas, cx, cy, sp, head_solid, ink)
        if rng.random() < 0.75:
            stem_dir = -1 if rng.random() < 0.5 else 1
            x_st = int(round(cx + (-stem_dir) * head_solid["xMax"] * sp))
            y_end = int(round(cy + stem_dir * 3.2 * sp))
            cv2.line(canvas, (x_st, int(round(cy))), (x_st, y_end), ink, max(1, int(round(0.12 * sp))))
    elif class_name == "nh_half":
        _fill_subpaths_evenodd(canvas, paths["NH_HALF_D"], cx, cy, sx, sy, ink, bg)
        if rng.random() < 0.85:
            stem_dir = -1 if rng.random() < 0.5 else 1
            x_st = int(round(cx + (-stem_dir) * 0.62 * sp))
            y_end = int(round(cy + stem_dir * 3.2 * sp))
            cv2.line(canvas, (x_st, int(round(cy))), (x_st, y_end), ink, max(1, int(round(0.12 * sp))))
    elif class_name == "nh_whole":
        _fill_subpaths_evenodd(canvas, paths["NH_WHOLE_D"], cx, cy, sx, sy, ink, bg)
    elif class_name == "rest_1_2":
        # Whole hangs below line, half sits on line
        y_off = -0.25 * sy if rng.random() < 0.5 else 0.25 * sy
        cv2.rectangle(canvas, (int(cx - 0.65 * sx), int(cy + y_off - 0.25 * sy)), (int(cx + 0.65 * sx), int(cy + y_off + 0.25 * sy)), ink, -1)
    elif class_name == "rest_4":
        pts = np.array([
            [cx - 0.25 * sx, cy - 1.45 * sy],
            [cx + 0.35 * sx, cy - 0.55 * sy],
            [cx - 0.20 * sx, cy + 0.05 * sy],
            [cx + 0.35 * sx, cy + 0.85 * sy],
            [cx - 0.25 * sx, cy + 1.35 * sy],
        ], dtype=np.int32)
        cv2.polylines(canvas, [pts], False, ink, max(2, int(round(0.32 * sp))), cv2.LINE_AA)
    elif class_name == "rest_16_plus":
        _fill_subpaths_evenodd(canvas, paths["REST_16_D"], cx, cy, sx, sy, ink, bg)
    elif class_name == "flag_8":
        _fill_subpaths_evenodd(canvas, paths["FLAG_D_8"], cx, cy - 1.5 * sy, sx, sy, ink, bg)
    elif class_name == "flag_16":
        _fill_subpaths_evenodd(canvas, paths["FLAG_D_16"], cx, cy - 1.5 * sy, sx, sy, ink, bg)
    elif class_name == "flag_32_plus":
        _fill_subpaths_evenodd(canvas, paths["FLAG_D_32"], cx, cy - 1.5 * sy, sx, sy, ink, bg)

    # Mild anti-alias / print jitter
    if rng.random() < 0.45:
        canvas = cv2.GaussianBlur(canvas, (3, 3), float(rng.uniform(0.35, 0.75)))
    if rng.random() < 0.35:
        noise = rng.normal(0, float(rng.uniform(2.0, 7.0)), size=canvas.shape)
        canvas = np.clip(canvas.astype(np.float32) + noise, 0, 255).astype(np.uint8)
    # Match Tier-2a polarity used by real-scan crops (`crop_norm`): ink bright, paper dark.
    return (255 - canvas).astype(np.uint8)


def _render_class_worker(task: tuple) -> tuple:
    cls_idx, cname, cid, n_tr, n_va, parsed, head_solid, cls_seed = task
    cv2.setNumThreads(1)
    rng = np.random.default_rng(cls_seed)
    x_tr = [_render_crop(cname, parsed, head_solid, rng) for _ in range(n_tr)]
    x_va = [_render_crop(cname, parsed, head_solid, rng) for _ in range(n_va)]
    return cls_idx, cname, cid, np.stack(x_tr, axis=0).astype(np.uint8), np.stack(x_va, axis=0).astype(np.uint8)


_URTEXT_LOG_T0_WALL = float(os.environ["OMR_RUN_T0"]) if os.environ.get("OMR_RUN_T0", "").isdigit() else __import__("time").time()


def _log_urtext(msg: str) -> None:
    _t = __import__("time")
    _el = max(0, int(_t.time() - _URTEXT_LOG_T0_WALL))
    _h, _r = divmod(_el, 3600)
    _m, _s = divmod(_r, 60)
    _line = f"[{_t.strftime('%Y-%m-%d %H:%M:%S')} +{_h:02d}:{_m:02d}:{_s:02d}] {msg}"
    print(_line, file=sys.stderr, flush=True)
    lp = os.environ.get("OMR_PROGRESS_LOG", "")
    if lp:
        try:
            with open(lp, "a", encoding="utf-8") as lf:
                lf.write(_line + "\n")
        except OSError:
            pass


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--glyphs-js", type=Path, default=DEFAULT_GLYPHS_JS)
    ap.add_argument("--per-class", type=int, default=400)
    ap.add_argument("--val-frac", type=float, default=0.15)
    ap.add_argument("--seed", type=int, default=1337)
    ap.add_argument("--workers", type=int, default=0, help="Parallel CPU workers (0 = all available CPUs)")
    ap.add_argument("--out", type=Path, default=Path("/tmp/urtext_glyphs.npz"))
    args = ap.parse_args()

    raw = extract_urtext_svg_paths(args.glyphs_js)
    parsed = {
        k: parse_svg_path_subpaths(v)
        for k, v in raw.items()
        if isinstance(v, str)
    }
    head_solid = raw["HEAD_SOLID"]

    target_classes = [
        "clef_treble", "clef_bass", "clef_c",
        "acc_#", "acc_b", "acc_n", "acc_##", "acc_bb",
        "nh_solid", "nh_half", "nh_whole",
        "rest_1_2", "rest_4", "rest_16_plus",
        "flag_8", "flag_16", "flag_32_plus",
    ]
    cls_to_id = {c: i for i, c in enumerate(tm.TIER2A_CLASSES)}

    n_va = max(1, int(round(args.per_class * args.val_frac)))
    n_tr = args.per_class - n_va
    workers = max(1, int(args.workers) if int(args.workers) > 0 else (os.cpu_count() or 1))
    tasks = [
        (ci, cname, cls_to_id[cname], n_tr, n_va, parsed, head_solid, int(args.seed) + ci * 10007)
        for ci, cname in enumerate(target_classes)
    ]

    results = {}
    if workers > 1 and args.per_class >= 128:
        eff_w = min(workers, len(tasks))
        with ProcessPoolExecutor(max_workers=eff_w) as pool:
            futs = [pool.submit(_render_class_worker, t) for t in tasks]
            done = 0
            for fut in as_completed(futs):
                ci, cname, cid, xtr_c, xva_c = fut.result()
                results[ci] = (cid, xtr_c, xva_c)
                done += 1
                if done == len(tasks) or done % 4 == 0:
                    _log_urtext(f"[GEN/Urtext] {done}/{len(tasks)} classes ({100.0*done/len(tasks):5.1f}%) | workers={eff_w}")
    else:
        for t in tasks:
            ci, cname, cid, xtr_c, xva_c = _render_class_worker(t)
            results[ci] = (cid, xtr_c, xva_c)

    X_tr = np.concatenate([results[ci][1] for ci in range(len(tasks))], axis=0).astype(np.uint8)
    y_tr = np.concatenate([np.full((n_tr,), results[ci][0], dtype=np.int64) for ci in range(len(tasks))], axis=0)
    X_va = np.concatenate([results[ci][2] for ci in range(len(tasks))], axis=0).astype(np.uint8)
    y_va = np.concatenate([np.full((n_va,), results[ci][0], dtype=np.int64) for ci in range(len(tasks))], axis=0)

    args.out.parent.mkdir(parents=True, exist_ok=True)
    np.savez_compressed(args.out, X_tr=X_tr, y_tr=y_tr, X_va=X_va, y_va=y_va)
    print(f"Generated Urtext Studio glyph dataset: {args.out}")
    print(f"  classes={len(target_classes)}, X_tr={X_tr.shape}, X_va={X_va.shape}, size={args.out.stat().st_size:,} B")


if __name__ == "__main__":
    main()
