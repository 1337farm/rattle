#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Automated SVG-vs-SVG structural & geometry parity comparator for dual_suite/.

1. Renders every `.urtext` fixture in `dual_suite/` via headless Chrome (black-box
   `#dsl-editor` + `#btn-dsl-apply` click) and extracts live SVG geometry/primitive counts.
2. Optionally writes each rendered Urtext SVG to `--export-urtext-svg-dir`.
3. If compiled LilyPond `.svg` files exist in `--lilypond-svg-dir`, parses their
   `viewBox`, aspect ratio, and SVG primitive counts and computes parity deltas.
   When LilyPond SVGs are absent (e.g. local VM without `lilypond`), reports
   `LILYPOND_SVG_NOT_PRESENT` honestly — never fabricates external diffs.
4. Writes `svg_parity_diff.json`.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.request
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
INDEX_HTML = os.path.join(HERE, "index.html")
DEFAULT_DUAL_SUITE = os.path.join(HERE, "dual_suite")
DEFAULT_OUT_JSON = os.path.join(HERE, "svg_parity_diff.json")

sys.path.insert(0, HERE)
from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402


def get_ws_url(port: int, timeout: float = 10.0) -> str:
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
    raise RuntimeError(f"Could not get CDP WebSocket URL on port {port}")


def parse_svg_metrics(svg_text: str) -> dict:
    """Parse viewBox, dimensions, and primitive counts from an SVG document."""
    root = ET.fromstring(svg_text)
    vb = root.attrib.get("viewBox", "").strip()
    vb_parts = [float(x) for x in re.split(r"[\s,]+", vb) if x] if vb else []
    vb_w = vb_parts[2] if len(vb_parts) == 4 else 0.0
    vb_h = vb_parts[3] if len(vb_parts) == 4 else 0.0

    counts = {"path": 0, "line": 0, "rect": 0, "circle": 0, "ellipse": 0, "text": 0, "polygon": 0, "g": 0}
    for elem in root.iter():
        tag = elem.tag.split("}")[-1]
        if tag in counts:
            counts[tag] += 1

    return {
        "viewBox": vb,
        "viewBox_width": round(vb_w, 2),
        "viewBox_height": round(vb_h, 2),
        "aspect_ratio": round(vb_w / vb_h, 4) if vb_h > 0 else 0.0,
        "primitives": counts,
        "bytes": len(svg_text.encode("utf-8")),
    }


def strip_comment_lines(dsl_text: str) -> str:
    return "\n".join(ln for ln in dsl_text.splitlines() if not ln.lstrip().startswith("#")).strip()


def run_comparison(dual_suite_dir: str, lp_svg_dir: str, export_urtext_dir: str | None, out_json: str) -> int:
    manifest_path = os.path.join(dual_suite_dir, "manifest.json")
    manifest = json.loads(open(manifest_path, encoding="utf-8").read())
    cases = manifest["cases"]

    if export_urtext_dir:
        os.makedirs(export_urtext_dir, exist_ok=True)

    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chromium/Chrome binary not found", file=sys.stderr)
        return 1

    port = 9291
    with tempfile.TemporaryDirectory(prefix="urtext_svg_diff_") as profile:
        proc = subprocess.Popen(
            [
                chrome,
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--allow-file-access-from-files",
                f"--remote-debugging-port={port}",
                f"--user-data-dir={profile}",
                f"file://{INDEX_HTML}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            ws_url = get_ws_url(port)
            cdp = SimpleCDP(ws_url)
            cdp.call("Runtime.enable")
            cdp.call("Page.enable")

            # Wait for initial app boot
            for _ in range(40):
                res = cdp.eval("Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))")
                if res:
                    break
                time.sleep(0.15)

            results = []
            errors = 0
            compared_with_lp = 0

            for c in cases:
                cid = c["id"]
                ur_path = os.path.join(dual_suite_dir, c["files"]["urtext"])
                dsl = strip_comment_lines(open(ur_path, encoding="utf-8").read())
                dsl_json = json.dumps(dsl)

                js = f"""(() => {{
                    const ed = document.getElementById('dsl-editor');
                    const btn = document.getElementById('btn-dsl-apply');
                    ed.value = {dsl_json};
                    btn.click();
                    const svg = document.querySelector('#score-viewport svg');
                    if (!svg) return null;
                    const noteHits = svg.querySelectorAll('.note-hit').length;
                    const statusEl = document.getElementById('dsl-status');
                    return {{
                        svg: svg.outerHTML,
                        note_hits: noteHits,
                        status: statusEl ? statusEl.textContent.trim() : '',
                        has_viewbox: svg.hasAttribute('viewBox')
                    }};
                }})()"""

                payload = cdp.eval(js)
                if not payload or not payload.get("svg"):
                    errors += 1
                    results.append({"id": cid, "status": "URTEXT_RENDER_ERROR"})
                    continue

                ur_svg = payload["svg"]
                if export_urtext_dir:
                    open(os.path.join(export_urtext_dir, f"{cid}.svg"), "w", encoding="utf-8").write(ur_svg)

                ur_metrics = parse_svg_metrics(ur_svg)
                ur_metrics["note_hits"] = payload["note_hits"]
                ur_metrics["dsl_status"] = payload["status"]

                entry = {
                    "id": cid,
                    "title": c["title"],
                    "expected_notes": c["note_count"],
                    "expected_urtext_note_hits": c.get("expected_urtext_note_hits", c["note_count"]),
                    "expected_measures": c["measures"],
                    "urtext": ur_metrics,
                    "urtext_note_delta": payload["note_hits"] - c.get("expected_urtext_note_hits", c["note_count"]),
                }

                # Check for LilyPond SVG (single page `<id>.svg` or multipage `<id>-1.svg`)
                lp_svg_path = os.path.join(lp_svg_dir, f"{cid}.svg")
                if not os.path.isfile(lp_svg_path):
                    alt = os.path.join(lp_svg_dir, f"{cid}-1.svg")
                    if os.path.isfile(alt):
                        lp_svg_path = alt

                if os.path.isfile(lp_svg_path):
                    lp_text = open(lp_svg_path, encoding="utf-8").read()
                    lp_metrics = parse_svg_metrics(lp_text)
                    entry["lilypond"] = lp_metrics
                    entry["comparison_status"] = "COMPARED"
                    entry["aspect_ratio_delta"] = round(ur_metrics["aspect_ratio"] - lp_metrics["aspect_ratio"], 4)
                    compared_with_lp += 1
                else:
                    entry["lilypond"] = None
                    entry["comparison_status"] = "LILYPOND_SVG_NOT_PRESENT"

                if entry["urtext_note_delta"] != 0 or "⚠" in ur_metrics["dsl_status"]:
                    errors += 1
                    entry["status"] = "URTEXT_PARITY_MISMATCH"
                results.append(entry)

            cdp.close()
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()

    report = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "canonical_hub": "https://github.com/1337farm/licensing",
        },
        "total_cases": len(cases),
        "urtext_rendered": len(cases) - errors,
        "urtext_errors": errors,
        "lilypond_compared": compared_with_lp,
        "lilypond_missing": len(cases) - compared_with_lp,
        "cases": results,
    }
    open(out_json, "w", encoding="utf-8").write(json.dumps(report, indent=2) + "\n")
    print(f"Urtext SVG render: {report['urtext_rendered']}/{report['total_cases']} (errors={errors})")
    print(f"LilyPond SVG diff: {compared_with_lp}/{report['total_cases']} compared ({report['lilypond_missing']} not present locally)")
    print(f"Wrote {out_json}")
    return 0 if errors == 0 else 1


def main():
    ap = argparse.ArgumentParser(description="Compare Urtext Studio SVGs against LilyPond SVGs for dual_suite/.")
    ap.add_argument("--dual-suite-dir", default=DEFAULT_DUAL_SUITE)
    ap.add_argument("--lilypond-svg-dir", default=DEFAULT_DUAL_SUITE)
    ap.add_argument("--export-urtext-svg-dir", default=None)
    ap.add_argument("--out", default=DEFAULT_OUT_JSON)
    args = ap.parse_args()
    sys.exit(run_comparison(args.dual_suite_dir, args.lilypond_svg_dir, args.export_urtext_svg_dir, args.out))


if __name__ == "__main__":
    main()
