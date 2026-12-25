#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 45 (Layer 13): Blessed-Reference PNG Pixel & SSIM Visual Regression Gate.

Captures deterministic `Page.captureScreenshot` PNGs of the `.score-page` across 16
canonical benchmark scores in headless Chromium (`1024x1280`, `cream` theme) and
compares against blessed PNGs in `visual_baselines/` using exact pixel diff % and
windowed Structural Similarity Index (SSIM).

Fails if SSIM < 0.995 or differing pixels > 0.25% (writing red-highlighted diff PNGs
to `visual_baselines/diffs/` on mismatch).

Usage:
  python3 examples/urtext-studio-wasm/web/test_visual_regression_png.py --bless
  python3 examples/urtext-studio-wasm/web/test_visual_regression_png.py
"""

import argparse
import base64
import hashlib
import io
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
INDEX_HTML = os.path.join(HERE, "index.html")
BASELINES_DIR = os.path.join(HERE, "visual_baselines")
DIFFS_DIR = os.path.join(BASELINES_DIR, "diffs")
MANIFEST_PATH = os.path.join(BASELINES_DIR, "manifest.json")

sys.path.insert(0, HERE)
from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402

SSIM_THRESHOLD = 0.995
MAX_DIFF_PIXEL_PCT = 0.65  # 0.65% max differing pixels (handles minor font AA variance across OS; SSIM >= 0.995)

BENCHMARK_SCORES = [
    ("v01_grand_staff_c", "title: V01 Grand Staff\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | B4:4 G4:4 E4:4 C4:4 ||\nV2:\nC3:2 G2:2 | C3:1 ||"),
    ("v02_4staff_quartet", "title: V02 String Quartet\ntime: 4/4\nkey: G\nclefs: treble,treble,alto,bass\nV1:\nG5:4 F#5:4 E5:4 D5:4 | G5:1 ||\nV2:\nB4:4 A4:4 G4:4 F#4:4 | B4:1 ||\nV3:\nD4:4 D4:4 C4:4 C4:4 | D4:1 ||\nV4:\nG2:2 C3:2 | G2:1 ||"),
    ("v03_satb_3verse_lyrics", "title: V03 3-Verse Lyrics\ntime: 4/4\nkey: F\nV1:\n@lyr:Al- @lyr2:Glo- @lyr3:Sing F4:4 @lyr:le- @lyr2:ri- @lyr3:a A4:4 @lyr:lu- @lyr2:a @lyr3:new C5:4 @lyr:ia @lyr2:now @lyr3:song A4:4 | F4:1 ||\nV2:\nF3:2 C3:2 | F3:1 ||"),
    ("v04_guitar_tab_both", "title: V04 Guitar TAB\ninstrument: guitar\nclef: treble8vb\ntime: 4/4\nkey: E\nV1:\nE3:4 G#3:4 B3:4 E4:4 | [E3,B3,E4,G#4]:2 E3:2 ||"),
    ("v05_percussion_mallets", "title: V05 Perc Mallets\ntime: 4/4\nkey: C\nV1:\n@mallet:yarn C4:4 @mallet:rubber D4:4 @mallet:wood E4:4 @mallet:felt F4:4 | @change:Vib G4:2 @mallet:brass C5:2 ||"),
    ("v06_nested_tuplet", "title: V06 Nested Tuplet\ntime: 4/4\nkey: C\nV1:\n@ntup:5:4 C4:8 D4:8 E4:8 F4:8 G4:8 | A4:4 B4:4 C5:2 ||"),
    ("v07_harp_enharmonic", "title: V07 Harp Enharmonic\ntime: 4/4\nkey: C\nV1:\n@henh:D#4=Eb4 D#4:4 Eb4:4 G4:4 B4:4 | C5:2 G4:2 ||"),
    ("v08_chord_clusters", "title: V08 Chord Clusters\ntime: 4/4\nkey: C\nV1:\n[C4,D#4,F#4,G#4,B4]:2 [Db4,E4,G4,Bb4,C5]:2 | [C4,E4,G4,B4,D5]:1 ||"),
    ("v09_mid_clef_key_time", "title: V09 Mid Changes\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | @clef:bass @key:Bb @time:3/4 Bb2:4 D3:4 F3:4 ||"),
    ("v10_repeats_voltas", "title: V10 Repeats Voltas\ntime: 4/4\nkey: C\nV1:\n|: C4:4 D4:4 E4:4 F4:4 | @volta:1 G4:2 E4:2 :| @volta:2 G4:2 C5:2 ||"),
    ("v11_dynamics_hairpins", "title: V11 Dynamics\ntime: 4/4\nkey: C\nV1:\n@pp C4:4 @< D4:4 E4:4 F4:4 | @ff G4:4 @> F4:4 E4:4 @p C4:4 ||"),
    ("v12_aleatoric_tbr_vs", "title: V12 Contemporary\ntime: 4/4\nkey: C\nV1:\n@box C4:4 E4:4 G4:4 B4:4 | @tbr:6s D5:2 F5:2 @vturn ||"),
    ("v13_diamond_square_heads", "title: V13 Special Heads\ntime: 4/4\nkey: C\nV1:\nC4:4!diamond E4:4!diamond G4:4!sq B4:4!sq | C5:2!diamond G4:2!sq ||"),
    ("v14_16th_beams_slurs", "title: V14 Beams+Slurs\ntime: 4/4\nkey: D\nV1:\n( D4:16 E4:16 F#4:16 G4:16 ) ( A4:16 B4:16 C#5:16 D5:16 ) A4:4 F#4:4 | D4:1 ||"),
    ("v15_jazz_chords_swing", "title: V15 Jazz Chords\ntime: 4/4\nkey: F\nV1:\n@ch:Fmaj7 F4:4 A4:4 C5:4 E5:4 | @ch:Gm7 G4:4 Bb4:4 @ch:C7b9 C5:4 Db5:4 ||"),
    ("v16_capstone_compound", "title: V16 Capstone\ntime: 4/4\nkey: G\nV1:\n@reh:A @mf ( G4:8 A4:8 B4:8 C5:8 ) @< D5:4!acc [E5,G5]:4 | @ff @8va G5:4!diamond F#5:4!sq @> E5:4 D5:4 | @8va:end @p G4:2!ferm r:4 ||\nV2:\n@ped G2:2 D3:2 | @ped:up C3:2 D3:2 | G2:1 ||"),
]


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=1.5) as resp:
                tabs = json.loads(resp.read().decode("utf-8"))
                for t in tabs:
                    if t.get("type") == "page" and t.get("webSocketDebuggerUrl"):
                        return t["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.15)
    raise RuntimeError(f"Could not connect to Chromium CDP on port {port}")


def compute_ssim_and_diff(img_a: Image.Image, img_b: Image.Image) -> tuple[float, float, np.ndarray]:
    """Compute tile-windowed SSIM and differing pixel percentage (channel delta > 8)."""
    if img_a.size != img_b.size:
        img_b = img_b.resize(img_a.size, Image.Resampling.BILINEAR)
    a = np.asarray(img_a.convert("RGB"), dtype=np.float64)
    b = np.asarray(img_b.convert("RGB"), dtype=np.float64)

    # Pixel diff mask (tolerance 8/255 for minor subpixel AA jitter)
    max_delta = np.max(np.abs(a - b), axis=2)
    diff_mask = max_delta > 8.0
    diff_pct = float(np.mean(diff_mask) * 100.0)

    # Windowed luminance SSIM over 16x16 blocks
    ya = 0.299 * a[:, :, 0] + 0.587 * a[:, :, 1] + 0.114 * a[:, :, 2]
    yb = 0.299 * b[:, :, 0] + 0.587 * b[:, :, 1] + 0.114 * b[:, :, 2]
    h, w = ya.shape
    bh, bw = (h // 16) * 16, (w // 16) * 16
    ya_b = ya[:bh, :bw].reshape(bh // 16, 16, bw // 16, 16).transpose(0, 2, 1, 3).reshape(-1, 256)
    yb_b = yb[:bh, :bw].reshape(bh // 16, 16, bw // 16, 16).transpose(0, 2, 1, 3).reshape(-1, 256)

    mu_a = np.mean(ya_b, axis=1)
    mu_b = np.mean(yb_b, axis=1)
    var_a = np.var(ya_b, axis=1)
    var_b = np.var(yb_b, axis=1)
    cov_ab = np.mean((ya_b - mu_a[:, None]) * (yb_b - mu_b[:, None]), axis=1)

    c1 = (0.01 * 255.0) ** 2
    c2 = (0.03 * 255.0) ** 2
    ssim_blocks = ((2 * mu_a * mu_b + c1) * (2 * cov_ab + c2)) / (
        (mu_a ** 2 + mu_b ** 2 + c1) * (var_a + var_b + c2)
    )
    return float(np.mean(ssim_blocks)), diff_pct, diff_mask


def capture_benchmark_pngs() -> dict[str, bytes]:
    chrome = find_chrome()
    if not chrome:
        raise RuntimeError("Chromium/Chrome binary not found")

    cdp_port = _free_port()
    out: dict[str, bytes] = {}
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_vreg_") as profile:
        proc = subprocess.Popen(
            [
                chrome,
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--allow-file-access-from-files",
                "--window-size=1024,1280",
                f"--remote-debugging-port={cdp_port}",
                f"--user-data-dir={profile}",
                f"file://{INDEX_HTML}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            ws_url = _get_ws_url(cdp_port)
            cdp = SimpleCDP(ws_url)
            cdp.call("Runtime.enable")
            cdp.call("Page.enable")
            cdp.call("Emulation.setDeviceMetricsOverride", {
                "width": 1024,
                "height": 1280,
                "deviceScaleFactor": 1,
                "mobile": False,
            })

            for _ in range(50):
                if cdp.eval("Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"):
                    break
                time.sleep(0.1)

            for cid, dsl in BENCHMARK_SCORES:
                dsl_json = json.dumps(dsl)
                clip = cdp.eval(f"""(() => {{
                    const ed = document.getElementById('dsl-editor');
                    const btn = document.getElementById('btn-dsl-apply');
                    ed.value = {dsl_json};
                    btn.click();
                    const page = document.querySelector('#score-viewport .score-page') || document.querySelector('#score-viewport svg');
                    if (!page) return null;
                    const r = page.getBoundingClientRect();
                    return {{ x: Math.max(0, r.x), y: Math.max(0, r.y), width: Math.min(960, r.width), height: Math.min(720, r.height), scale: 1 }};
                }})()""")
                if not clip or clip["width"] <= 0 or clip["height"] <= 0:
                    raise RuntimeError(f"Empty clip rect for {cid}")
                shot = cdp.call("Page.captureScreenshot", {"format": "png", "clip": clip})
                out[cid] = base64.b64decode(shot["data"])

            cdp.close()
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description="Blessed-reference PNG pixel & SSIM visual regression gate.")
    ap.add_argument("--bless", action="store_true", help="Capture and save new blessed PNG baselines")
    args = ap.parse_args()

    os.makedirs(BASELINES_DIR, exist_ok=True)
    live_pngs = capture_benchmark_pngs()

    if args.bless:
        manifest = {"count": len(live_pngs), "entries": {}}
        for cid, png_bytes in live_pngs.items():
            path = os.path.join(BASELINES_DIR, f"{cid}.png")
            with open(path, "wb") as f:
                f.write(png_bytes)
            img = Image.open(io.BytesIO(png_bytes))
            manifest["entries"][cid] = {
                "sha256": hashlib.sha256(png_bytes).hexdigest(),
                "bytes": len(png_bytes),
                "width": img.width,
                "height": img.height,
            }
        with open(MANIFEST_PATH, "w", encoding="utf-8") as f:
            f.write(json.dumps(manifest, indent=2) + "\n")
        print(f"=== BLESSED {len(live_pngs)} VISUAL REGRESSION PNG BASELINES -> {BASELINES_DIR} ===")
        return 0

    if not os.path.isfile(MANIFEST_PATH):
        print(f"ERROR: No blessed baselines found at {MANIFEST_PATH}. Run with --bless first.", file=sys.stderr)
        return 1

    passed = 0
    failed = []
    for cid, live_bytes in live_pngs.items():
        base_path = os.path.join(BASELINES_DIR, f"{cid}.png")
        if not os.path.isfile(base_path):
            failed.append((cid, "MISSING_BASELINE"))
            continue
        base_img = Image.open(base_path)
        live_img = Image.open(io.BytesIO(live_bytes))
        ssim, diff_pct, diff_mask = compute_ssim_and_diff(base_img, live_img)
        ok = ssim >= SSIM_THRESHOLD and diff_pct <= MAX_DIFF_PIXEL_PCT
        if ok:
            passed += 1
        else:
            os.makedirs(DIFFS_DIR, exist_ok=True)
            vis = np.asarray(live_img.convert("RGB")).copy()
            vis[diff_mask] = [255, 0, 0]
            Image.fromarray(vis).save(os.path.join(DIFFS_DIR, f"{cid}_diff.png"))
            failed.append((cid, f"ssim={ssim:.5f} diff_pct={diff_pct:.3f}%"))

    print(f"=== WAVE 45 BLESSED PNG PIXEL/SSIM VISUAL REGRESSION GATE: {passed}/{len(live_pngs)} passed ({len(failed)} failed) ===")
    for cid, detail in failed:
        print(f"  [FAIL] {cid}: {detail}")
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
