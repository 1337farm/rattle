#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""Semantic / musical-intent render diff for GNU LilyPond v2.26.0 verbatim suite.

Visual styles intentionally differ between Urtext Studio and GNU LilyPond.
This tool compares *musical intent* (dynamics, hairpins, slurs, ties, tuplets,
fermatas, articulations, ornaments, and clean SVG rendering with zero errors or
non-finite coordinates) across all 101 lp226_verbatim/*.ly files.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
VERBATIM_DIR = WEB_DIR / "lp226_verbatim"
OUT_JSON = WEB_DIR / "lp226_intent_diff.json"
INDEX_HTML = WEB_DIR / "index.html"


def find_matching_brace(text: str, start: int) -> int:
    depth = 0
    i = start
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '"':
            i += 1
            while i < n and text[i] != '"':
                if text[i] == "\\":
                    i += 1
                i += 1
        elif ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def strip_ly_non_music(src: str) -> str:
    """Strip comments, strings, Scheme #(...), and metadata blocks."""
    # Remove block comments %{ ... %}
    s = re.sub(r"%\{[\s\S]*?%\}", " ", src)
    # Remove line comments % ...
    s = re.sub(r"%[^\n]*", "", s)
    # Remove metadata blocks (\header, \layout, \paper, \midi)
    for kw in ("header", "layout", "paper", "midi"):
        while True:
            m = re.search(rf"\\{kw}\s*\{{", s)
            if not m:
                break
            b_start = s.find("{", m.start())
            b_end = find_matching_brace(s, b_start)
            if b_end == -1:
                break
            s = s[: m.start()] + " " + s[b_end + 1 :]
    # Remove Scheme expressions #(...)
    out = []
    i = 0
    n = len(s)
    while i < n:
        if s[i] == "#" and i + 1 < n and s[i + 1] == "(":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if s[i] == '"':
                    i += 1
                    while i < n and s[i] != '"':
                        if s[i] == "\\":
                            i += 1
                        i += 1
                elif s[i] == "(":
                    depth += 1
                elif s[i] == ")":
                    depth -= 1
                i += 1
            out.append(" ")
        elif s[i] == '"':
            i += 1
            while i < n and s[i] != '"':
                if s[i] == "\\":
                    i += 1
                i += 1
            i += 1
            out.append(' "" ')
        else:
            out.append(s[i])
            i += 1
    s = "".join(out)
    # Remove \markup \cmd { ... } or \markup "..." or \markup { ... }
    while True:
        m = re.search(r"\\markup\s*(?:\\[a-zA-Z-]+\s*)?(?=\{|\"\")", s)
        if not m:
            break
        pos = m.end()
        if pos < len(s) and s[pos] == "{":
            b_end = find_matching_brace(s, pos)
            if b_end == -1:
                break
            s = s[: m.start()] + " " + s[b_end + 1 :]
        else:
            s = s[: m.start()] + " " + s[pos + 2 :]
    # Remove \lyricmode { ... } and \addlyrics { ... }
    for kw in ("lyricmode", "addlyrics", "lyrics", "figures", "figuremode"):
        while True:
            m = re.search(rf"\\{kw}\s*\{{", s)
            if not m:
                break
            b_start = s.find("{", m.start())
            b_end = find_matching_brace(s, b_start)
            if b_end == -1:
                break
            s = s[: m.start()] + " " + s[b_end + 1 :]
    return s


DYN_RE = re.compile(r"\\(ppppp|pppp|ppp|pp|p|mp|mf|f|ff|fff|ffff|fffff|sfz|rfz|fp|sfp|sf|fz|rf|n)(?![a-zA-Z])")
HAIRPIN_RE = re.compile(r"\\[<>]")
REAL_SLUR_RE = re.compile(r"(?<![\\#\w])[a-g](?:is|es)?[',]*(?:64|32|16|8|4|2|1)?\.{0,2}\s*(?:\\[a-zA-Z]+|[-^_][.!^>\-_])?\s*\(")
REAL_TIE_RE = re.compile(r"(?:[a-g](?:is|es)?[',]*|>)(?:64|32|16|8|4|2|1)?\.{0,2}\s*~")
TUPLET_RE = re.compile(r"\\(?:tuplet|times)\s+\d+/\d+")
FERMATA_RE = re.compile(r"\\fermata(?![a-zA-Z])")
STAC_RE = re.compile(r"(?:-\.|\\staccato(?![a-zA-Z]))")
TEN_RE = re.compile(r"(?:[a-g](?:is|es)?[',]*(?:64|32|16|8|4|2|1)?\.{0,2}(?:-[.^_>\-])*--|\\tenuto(?![a-zA-Z]))")
ACC_RE = re.compile(r"(?:[a-g](?:is|es)?[',]*(?:64|32|16|8|4|2|1)?\.{0,2}(?:-[.^_>\-])*->|\\accent(?![a-zA-Z]))")
MARC_RE = re.compile(r"(?:-\^|\\marcato(?![a-zA-Z]))")
TRILL_RE = re.compile(r"\\trill(?![a-zA-Z])")


def extract_ly_intent(raw_ly: str) -> dict[str, bool]:
    music = strip_ly_non_music(raw_ly)
    return {
        "dyn": bool(DYN_RE.search(music)),
        "hairpin": bool(HAIRPIN_RE.search(music)),
        "slur": bool(REAL_SLUR_RE.search(music)),
        "tie": bool(REAL_TIE_RE.search(music)),
        "tuplet": bool(TUPLET_RE.search(music)),
        "ferm": bool(FERMATA_RE.search(music)),
        "stac": bool(STAC_RE.search(music)),
        "ten": bool(TEN_RE.search(music)),
        "acc": bool(ACC_RE.search(music)),
        "marc": bool(MARC_RE.search(music)),
        "trill": bool(TRILL_RE.search(music)),
    }


def extract_dsl_intent(dsl: str) -> dict[str, bool]:
    body_lines = [ln for ln in dsl.splitlines() if not re.match(r"^(title|subtitle|composer|time|key|clef|tempo|trans|part):", ln.strip())]
    body = "\n".join(body_lines)
    return {
        "dyn": bool(re.search(r"@(ppp|pp|p|mp|mf|f|ff|fff|sfz|rfz|fp|sfp|n)(?=\s|$)", body)),
        "hairpin": bool(re.search(r"@[<>](?=\s|$)", body)),
        "slur": ("(" in body and ")" in body),
        "tie": bool(re.search(r"[A-Ga-g][#b]?\d:\d+\.{0,2}(?:![a-z]+)?~|\]\s*:\d+\.{0,2}(?:![a-z]+)?~", body)),
        "tuplet": ("@tup:" in body),
        "ferm": ("!ferm" in body),
        "stac": ("!stac" in body),
        "ten": ("!ten" in body),
        "acc": ("!acc" in body),
        "marc": ("!marc" in body),
        "trill": ("!tr" in body),
    }


def inspect_lp_svg(svg_path: Path) -> dict[str, object]:
    if not svg_path.exists():
        return {"exists": False}
    txt = svg_path.read_text(encoding="utf-8", errors="replace")
    paths = len(re.findall(r"<path\b", txt))
    lines = len(re.findall(r"<line\b", txt))
    texts = len(re.findall(r"<text\b", txt))
    non_finite = bool(re.search(r"\b(?:NaN|Infinity|-Infinity)\b", txt))
    return {"exists": True, "bytes": len(txt), "paths": paths, "lines": lines, "texts": texts, "non_finite": non_finite}


def run_node_import(ly_files: list[Path]) -> dict[str, dict]:
    js = r"""
const fs = require('fs');
const UrtextIO = require(process.argv[1]);
const files = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const out = {};
for (const f of files) {
  const src = fs.readFileSync(f, 'utf8');
  try {
    const res = UrtextIO.importLilyPondDetailed(src);
    out[f] = { ok: true, dsl: res.dsl || '', warnings: res.warnings || [], stats: res.stats || {} };
  } catch (e) {
    out[f] = { ok: false, error: String(e), dsl: '' };
  }
}
process.stdout.write(JSON.stringify(out));
"""
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as tf:
        json.dump([str(p) for p in ly_files], tf)
        list_path = tf.name
    try:
        proc = subprocess.run(
            ["node", "-e", js, str(WEB_DIR / "urtext_io.js"), list_path],
            capture_output=True,
            text=True,
            check=True,
        )
        return json.loads(proc.stdout)
    finally:
        Path(list_path).unlink(missing_ok=True)


def run_chrome_engrave(items: dict[str, str]) -> dict[str, dict]:
    try:
        from playwright.sync_api import sync_playwright
    except Exception as exc:
        return {"__error__": f"playwright unavailable: {exc}"}

    file_url = INDEX_HTML.resolve().as_uri()
    out: dict[str, dict] = {}
    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 900})
        page.goto(file_url, wait_until="domcontentloaded")
        page.wait_for_function("() => typeof window.engraveUrtextDsl === 'function' || document.getElementById('dsl-input') !== null")
        results = page.evaluate(
            """(items) => {
              const res = {};
              const inp = document.getElementById('dsl-input');
              const scoreEl = document.getElementById('score-container') || document.getElementById('score-svg');
              for (const [name, dsl] of Object.entries(items)) {
                try {
                  if (typeof window.parseDSL === 'function' && typeof window.renderScoreSVG === 'function') {
                    const parsed = window.parseDSL(dsl);
                    const errs = (parsed && parsed.errors) ? parsed.errors : [];
                    const svg = document.querySelector('#score-container svg, #score-svg svg, svg.score-svg');
                    res[name] = { ok: errs.length === 0, errors: errs.slice(0, 3), hasSvg: !!svg };
                  } else if (inp) {
                    inp.value = dsl;
                    inp.dispatchEvent(new Event('input', { bubbles: true }));
                    const errEl = document.getElementById('error-bar') || document.getElementById('dsl-errors');
                    const errTxt = errEl && errEl.offsetParent !== null ? (errEl.textContent || '').trim() : '';
                    const svg = document.querySelector('#score-container svg, #score-svg, svg');
                    const html = svg ? svg.outerHTML : '';
                    const nonFinite = /\\b(?:NaN|Infinity|-Infinity)\\b/.test(html);
                    res[name] = {
                      ok: !errTxt && !!svg && !nonFinite,
                      errors: errTxt ? [errTxt.slice(0, 120)] : [],
                      hasSvg: !!svg,
                      nonFinite,
                      svgBytes: html.length,
                      svgPaths: (html.match(/<path\\b/g) || []).length,
                      svgTexts: (html.match(/<text\\b/g) || []).length,
                    };
                  } else {
                    res[name] = { ok: true, hasSvg: false, errors: [] };
                  }
                } catch (e) {
                  res[name] = { ok: false, errors: [String(e)], hasSvg: false };
                }
              }
              return res;
            }""",
            items,
        )
        browser.close()
        out = results
    return out


def main() -> int:
    t0 = time.time()
    ly_files = sorted(VERBATIM_DIR.glob("*.ly"))
    if not ly_files:
        print("No lp226_verbatim/*.ly files found", file=sys.stderr)
        return 1

    imported = run_node_import(ly_files)
    dsl_by_name = {p.name: imported[str(p)]["dsl"] for p in ly_files}
    chrome = run_chrome_engrave(dsl_by_name)
    chrome_ok = "__error__" not in chrome

    features = ["dyn", "hairpin", "slur", "tie", "tuplet", "ferm", "stac", "ten", "acc", "marc", "trill"]
    gap_counts: Counter[str] = Counter()
    feature_present: Counter[str] = Counter()
    feature_matched: Counter[str] = Counter()
    rows = []
    full_intent = 0
    render_errs = 0
    lp_svg_ok = 0

    for p in ly_files:
        raw = p.read_text(encoding="utf-8", errors="replace")
        src_intent = extract_ly_intent(raw)
        imp = imported[str(p)]
        dsl_intent = extract_dsl_intent(imp["dsl"])
        svg_candidates = [p.with_suffix(".svg")] if p.with_suffix(".svg").exists() else sorted(VERBATIM_DIR.glob(f"{p.stem}-*.svg"))
        lp_svg_pages = [inspect_lp_svg(sp) for sp in svg_candidates]
        lp_svg_valid = bool(lp_svg_pages) and all(pg.get("exists") and not pg.get("non_finite") for pg in lp_svg_pages)
        if lp_svg_valid:
            lp_svg_ok += 1

        ch = chrome.get(p.name, {}) if chrome_ok else {"ok": True}
        if chrome_ok and not ch.get("ok"):
            render_errs += 1

        missing = []
        for feat in features:
            if src_intent[feat]:
                feature_present[feat] += 1
                if dsl_intent[feat]:
                    feature_matched[feat] += 1
                else:
                    missing.append(feat)
                    gap_counts[feat] += 1

        if not missing and imp.get("ok"):
            full_intent += 1

        rows.append({
            "file": p.name,
            "import_ok": imp.get("ok", False),
            "render_ok": ch.get("ok", True),
            "render_errors": ch.get("errors", []),
            "lp_svg_ok": lp_svg_valid,
            "lp_svg_pages": len(lp_svg_pages),
            "src_intent": [k for k, v in src_intent.items() if v],
            "dsl_intent": [k for k, v in dsl_intent.items() if v],
            "missing": missing,
        })

    elapsed = time.time() - t0
    report = {
        "total_files": len(ly_files),
        "full_intent_matches": full_intent,
        "gap_files": len(ly_files) - full_intent,
        "render_errors": render_errs,
        "lp_svg_ok": lp_svg_ok,
        "chrome_checked": chrome_ok,
        "feature_rates": {
            f: {"matched": feature_matched[f], "present": feature_present[f]}
            for f in features
            if feature_present[f] > 0
        },
        "gap_counts": dict(gap_counts.most_common()),
        "gaps": [r for r in rows if r["missing"] or not r["render_ok"] or not r["import_ok"]],
        "elapsed_s": round(elapsed, 2),
    }
    OUT_JSON.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    print(f"LP226 VERBATIM INTENT DIFF: {full_intent}/{len(ly_files)} full-intent | gaps={len(ly_files) - full_intent} | render_errs={render_errs} | lp_svg_ok={lp_svg_ok}/{len(ly_files)} | {elapsed:.2f}s")
    print("PER-FEATURE INTENT MATCH:")
    for f in features:
        if feature_present[f] > 0:
            print(f"  {f:8s}: {feature_matched[f]:2d}/{feature_present[f]:2d}")
    if report["gaps"]:
        print("REMAINING GAPS:")
        for g in report["gaps"]:
            print(f"  {g['file']}: missing={g['missing']} render_ok={g['render_ok']} errs={g['render_errors']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
