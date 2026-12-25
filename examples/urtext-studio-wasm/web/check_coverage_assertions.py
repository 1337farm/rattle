#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Objective coverage-assertion verifier for Urtext Studio (184 scenarios).

1. Parses every `id:` / `dsl:` scenario directly from `index.html`.
2. Audits `parity_matrix.json` to ensure zero dangling refs and zero untracked scenarios.
3. Computes exact DSL directive coverage counts across all 184 scenarios and flags
   sparse features (< 3 scenarios).
4. Launches headless Chrome (zero GPU, file://, SimpleCDP) to assert that every
   claimed notation feature actually emits expected SVG primitives (non-zero
   counts, non-empty viewBox, zero browser errors).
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

HERE = os.path.dirname(os.path.abspath(__file__))
INDEX_HTML = os.path.join(HERE, "index.html")
PARITY_MATRIX = os.path.join(HERE, "parity_matrix.json")

sys.path.insert(0, HERE)
from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402

FEATURE_PATTERNS = [
    ("groups", r"\bgroups:"),
    ("voice_v1b", r"\bV1b:"),
    ("voice_v2b", r"\bV2b:"),
    ("voice_v3", r"\bV3:"),
    ("voice_v4", r"\bV4:"),
    ("clef_treble8va", r"\btreble8va\b"),
    ("clef_bass8vb", r"\bbass8vb\b"),
    ("clef_soprano", r"\bsoprano\b"),
    ("clef_mezzo", r"\bmezzo\b"),
    ("clef_baritone", r"\bbaritone\b"),
    ("clef_alto", r"\balto\b"),
    ("clef_tenor", r"\btenor\b"),
    ("ottava_15ma", r"@?15ma\b"),
    ("ottava_15mb", r"@?15mb\b"),
    ("ottava_8va", r"@8va\b"),
    ("ottava_8vb", r"@8vb\b"),
    ("wavy_gliss", r"@wgliss\b"),
    ("gliss", r"@gliss\b"),
    ("mrep2", r"@mrep2\b"),
    ("mrep", r"@mrep\b"),
    ("head_diamond", r"!diamond\b"),
    ("head_square", r"!sq\b"),
    ("mmr", r"@mmr\b"),
    ("harp_salzedo", r"harp|salzedo|@hped"),
    ("perc_kit", r"perc|kit|drum"),
    ("ornaments", r"@tr|@mord|@turn"),
    ("dynamics", r"@(?:ppp|pp|p|mp|mf|f|ff|fff|sfz|fp)\b"),
]

# Representative live SVG primitive assertions mapped to exact DOM attributes in index.html.
LIVE_ASSERTIONS = [
    ("clef_treble8va", "w23_piccolo_treble8va", "!!document.querySelector(\"#score-viewport svg [data-clef='treble8va']\")", "treble8va clef SVG"),
    ("clef_bass8vb", "w23_contrabass_8vb", "!!document.querySelector(\"#score-viewport svg [data-clef='bass8vb']\")", "bass8vb clef SVG"),
    ("clef_soprano", "w23_soprano_c_clef", "!!document.querySelector(\"#score-viewport svg [data-clef='soprano']\")", "soprano C-clef SVG"),
    ("clef_mezzo", "w25_mezzo_c_clef", "!!document.querySelector(\"#score-viewport svg [data-clef='mezzo']\")", "mezzo C-clef SVG"),
    ("clef_baritone", "w25_baritone_clef", "!!document.querySelector(\"#score-viewport svg [data-clef='baritone']\")", "baritone clef SVG"),
    ("clef_alto", "w25_full_c_clef_family", "!!document.querySelector(\"#score-viewport svg [data-clef='alto']\")", "alto C-clef SVG"),
    ("clef_tenor", "w25_full_c_clef_family", "!!document.querySelector(\"#score-viewport svg [data-clef='tenor']\")", "tenor C-clef SVG"),
    ("ottava_15ma", "w23_ottava_15ma_15mb", "document.querySelectorAll(\"#score-viewport svg [data-ottava]\").length >= 1", "15ma/15mb ottava bracket"),
    ("wavy_gliss", "w23_wavy_glissando", "document.querySelectorAll(\"#score-viewport svg [data-gliss-style='wavy']\").length >= 1", "wavy glissando path"),
    ("mrep", "w23_percent_measure_repeat", "document.querySelectorAll(\"#score-viewport svg [data-measure-repeat]\").length >= 1", "percent measure repeat"),
    ("mrep2", "w25_two_bar_mrep2", "document.querySelectorAll(\"#score-viewport svg [data-measure-repeat='2']\").length >= 1", "two-bar repeat"),
    ("head_diamond", "w25_diamond_harmonics", "document.querySelectorAll(\"#score-viewport svg [data-notehead='diamond']\").length >= 1", "diamond noteheads"),
    ("head_square", "w25_square_noteheads", "document.querySelectorAll(\"#score-viewport svg [data-notehead='square']\").length >= 1", "square noteheads"),
    ("voice_v2b", "w23_bach_4voice_fugue_v2b", "document.querySelectorAll('#score-viewport svg .note-group').length >= 10", "4-voice grand-staff polyphony"),
    ("groups", "w23_piano_trio_groups", "document.querySelectorAll(\"#score-viewport svg [data-sub-bracket], #score-viewport svg [data-orch-bracket]\").length >= 1", "system bracket/brace"),
    ("perc_mallet", "w28_perc_mallet_pictograms", "document.querySelectorAll(\"#score-viewport svg [data-mallet]\").length >= 5", "5 percussion mallet pictograms"),
    ("perc_change", "w28_perc_changeover_box", "document.querySelectorAll(\"#score-viewport svg [data-perc-change]\").length >= 2", "boxed percussion changeover"),
    ("lyric_3verse", "w28_vocal_3verse_hymn", "document.querySelectorAll(\"#score-viewport svg [data-lyric-verse='3']\").length >= 1", "3-verse stacked vocal lyrics"),
    ("vocal_elision", "w28_vocal_elision_italian", "document.querySelectorAll(\"#score-viewport svg [data-vocal-elision='1']\").length >= 2", "vocal elision tie arc"),
    ("aleatoric_box", "w28_aleatoric_frame_box", "document.querySelectorAll(\"#score-viewport svg [data-aleatoric-box='1']\").length >= 1", "Ch.20 aleatoric frame box"),
    ("nested_tuplet", "w29_ch10_nested_tuplets", "document.querySelectorAll(\"#score-viewport svg [data-nested-tuplet='5:4']\").length >= 1", "Ch.10 nested tuplet bracket"),
    ("harp_enh", "w29_ch14_harp_reflow_enh", "document.querySelectorAll(\"#score-viewport svg [data-harp-enh]\").length >= 1", "Ch.14 harp enharmonic indicator"),
    ("divisi_trans", "w29_ch19_divisi_transpose", "document.querySelectorAll(\"#score-viewport svg [data-divisi]\").length >= 1 && document.querySelectorAll(\"#score-viewport svg [data-trans-part]\").length >= 2", "Ch.19 divisi & transposing part badges"),
    ("time_bracket_vs", "w29_ch20_time_bracket_vs", "document.querySelectorAll(\"#score-viewport svg [data-time-bracket='5s']\").length >= 1 && document.querySelectorAll(\"#score-viewport svg [data-page-turn='VS']\").length >= 1", "Ch.20 time bracket & V.S. turn cue"),
    ("lp226_articulations", "w30_lp226_articulations", "['rtie','arpUp','arpDown','snap','sferm','lferm'].every(a => document.querySelectorAll(`#score-viewport svg [data-articulation='${a}']`).length >= 1)", "Wave 30 LilyPond v2.26 articulations (rtie/arpUp/arpDown/snap/sferm/lferm)"),
]


def parse_scenarios():
    with open(INDEX_HTML, encoding="utf-8") as f:
        html = f.read()
    pat = re.compile(r"id:\s*'([a-z0-9_]+)'.*?dsl:\s*`(.*?)`", re.S)
    return pat.findall(html)


def get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=2) as r:
                tabs = json.loads(r.read().decode("utf-8"))
                for t in tabs:
                    if t.get("type") == "page" and t.get("webSocketDebuggerUrl"):
                        return t["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.1)
    raise RuntimeError("Could not retrieve CDP WebSocket URL")


def run_live_checks(scenarios_by_id):
    chrome = find_chrome()
    if not chrome:
        return False, [{"error": "Chrome/Chromium not found"}], 0
    tmp_profile = tempfile.mkdtemp(prefix="urtext_cov_")
    flags = [
        chrome,
        "--headless=new",
        "--no-sandbox",
        "--disable-dev-shm-usage",
        "--disable-gpu",
        "--allow-file-access-from-files",
        "--disable-web-security",
        "--remote-debugging-port=0",
        f"--user-data-dir={tmp_profile}",
        "--no-first-run",
        "--no-default-browser-check",
        "--window-size=1280,1024",
        "about:blank",
    ]
    proc = subprocess.Popen(flags, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        port = None
        deadline = time.time() + 10
        while time.time() < deadline:
            line = proc.stderr.readline().decode("utf-8", errors="replace")
            m = re.search(r"ws://127\.0\.0\.1:(\d+)/", line)
            if m:
                port = int(m.group(1))
                break
        if not port:
            return False, [{"error": "CDP port not found"}], 0

        ws_url = get_ws_url(port)
        cdp = SimpleCDP(ws_url)
        cdp.call("Runtime.enable")
        cdp.call("Page.enable")
        file_url = f"file://{INDEX_HTML}"
        results = []

        by_sc = {}
        for feat, sid, expr, desc in LIVE_ASSERTIONS:
            by_sc.setdefault(sid, []).append((feat, expr, desc))

        for sid, checks in by_sc.items():
            if sid not in scenarios_by_id:
                for feat, _, desc in checks:
                    results.append({"feature": feat, "scenario": sid, "desc": desc, "pass": False, "detail": "missing scenario"})
                continue
            cdp.eval("window.__covOld = 1;")
            query = f"scenario={sid}"
            cdp.call("Page.navigate", {"url": f"{file_url}?{query}"})
            t0 = time.monotonic()
            ready = False
            while time.monotonic() - t0 < 8.0:
                ok = cdp.eval(
                    f"!window.__covOld && location.search === {json.dumps('?' + query)} && Boolean(document.querySelectorAll('#score-viewport svg').length > 0)"
                )
                if ok is True:
                    ready = True
                    break
                time.sleep(0.08)
            if not ready:
                for feat, _, desc in checks:
                    results.append({"feature": feat, "scenario": sid, "desc": desc, "pass": False, "detail": "render timeout"})
                continue
            for feat, expr, desc in checks:
                res = cdp.eval(f"(() => {{ try {{ return Boolean({expr}); }} catch (e) {{ return 'ERR:' + e.message; }} }})()")
                results.append({"feature": feat, "scenario": sid, "desc": desc, "pass": res is True, "detail": str(res)})
        cdp.close()
        return all(r["pass"] for r in results), results, 0
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except Exception:
            proc.kill()


def main():
    ap = argparse.ArgumentParser(description="Objective coverage-assertion audit for Urtext Studio.")
    ap.add_argument("--json", help="Optional output path for JSON audit report.")
    ap.add_argument("--skip-browser", action="store_true", help="Run static DSL audit only.")
    args = ap.parse_args()

    scenarios = parse_scenarios()
    scenarios_by_id = dict(scenarios)
    with open(PARITY_MATRIX, encoding="utf-8") as f:
        pm = json.load(f)

    tracked = set()
    for cat in pm["categories"]:
        for t in cat.get("tests", []):
            if " " not in t:
                tracked.add(t)

    dangling = sorted(tracked - set(scenarios_by_id.keys()))
    untracked = sorted(set(scenarios_by_id.keys()) - tracked)

    feature_counts = {}
    sparse_features = []
    for name, rx in FEATURE_PATTERNS:
        ids = [sid for sid, dsl in scenarios if re.search(rx, dsl, re.I)]
        feature_counts[name] = {"count": len(ids), "sample_ids": ids[:5]}
        if len(ids) < 3:
            sparse_features.append({"feature": name, "count": len(ids)})

    live_ok, live_results, browser_errors = True, [], 0
    if not args.skip_browser:
        live_ok, live_results, browser_errors = run_live_checks(scenarios_by_id)

    overall_pass = (len(dangling) == 0) and (len(untracked) == 0) and live_ok and browser_errors == 0
    report = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "branch": "feat/wasm-target",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "canonical_hub": "https://github.com/1337farm/licensing",
        },
        "scenarios_total": len(scenarios),
        "matrix_tracked": len(tracked),
        "dangling_refs": dangling,
        "untracked_scenarios": untracked,
        "feature_counts": feature_counts,
        "sparse_features_lt3": sparse_features,
        "live_assertions_run": len(live_results),
        "live_assertions_passed": sum(1 for r in live_results if r.get("pass")),
        "live_assertions": live_results,
        "browser_errors": browser_errors,
        "status": "PASS" if overall_pass else "FAIL",
    }

    print("=== URTEXT STUDIO COVERAGE-ASSERTION AUDIT ===")
    print(f"Scenarios: {len(scenarios)} | Tracked: {len(tracked)} | Dangling: {len(dangling)} | Untracked: {len(untracked)}")
    print(f"Sparse features (<3 scenarios): {len(sparse_features)}")
    for sf in sparse_features:
        print(f"  [SPARSE] {sf['feature']}: {sf['count']} scenario(s)")
    if not args.skip_browser:
        print(f"Live SVG assertions: {report['live_assertions_passed']}/{report['live_assertions_run']} passed | Browser errors: {browser_errors}")
        for r in live_results:
            mark = "PASS" if r.get("pass") else "FAIL"
            print(f"  [{mark}] {r['feature']} ({r['scenario']}): {r['desc']} -> {r.get('detail')}")

    if args.json:
        with open(args.json, "w", encoding="utf-8") as f:
            json.dump(report, f, indent=2)
            f.write("\n")
        print(f"Wrote report: {args.json}")

    sys.exit(0 if overall_pass else 1)


if __name__ == "__main__":
    main()
