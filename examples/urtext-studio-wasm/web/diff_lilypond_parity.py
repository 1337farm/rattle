#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""Compare and diff Urtext Studio SVGs against GNU LilyPond v2.26 and Verovio.

Checks both:
1. Visual/SVG geometry metrics (viewBox, aspect ratio vs A4 0.7071, byte size,
   and per-tag primitive counts: path, line, rect, circle, ellipse, text, polygon).
2. Symbolic interchange invariants (MusicXML 4.0 and MEI 5.0 measure/note counts
   matching dual_suite/manifest.json).

Usage:
  python3 examples/urtext-studio-wasm/web/diff_lilypond_parity.py
  python3 examples/urtext-studio-wasm/web/diff_lilypond_parity.py --case d36_master_4engine_capstone --verbose
  python3 examples/urtext-studio-wasm/web/diff_lilypond_parity.py --compile --strict
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
DUAL_SUITE_DIR = WEB_DIR / "dual_suite"
MANIFEST_PATH = DUAL_SUITE_DIR / "manifest.json"
COMPARE_SCRIPT = WEB_DIR / "compare_svg_engines.py"
PRIMITIVE_TAGS = ("path", "line", "rect", "circle", "ellipse", "text", "polygon")
MEI_NS = "{http://www.music-encoding.org/ns/mei}"


def find_lilypond() -> str | None:
    found = shutil.which("lilypond")
    if found:
        return found
    local = Path.home() / ".local" / "bin" / "lilypond"
    return str(local) if local.exists() else None


def parse_svg_metrics(svg_path: Path) -> dict | None:
    if not svg_path.exists():
        return None
    raw = svg_path.read_text(encoding="utf-8", errors="replace")
    try:
        root = ET.fromstring(raw)
    except ET.ParseError:
        return {"error": "xml_parse_error", "bytes": len(raw)}

    vb = root.attrib.get("viewBox", "")
    nums = [float(x) for x in re.split(r"[\s,]+", vb.strip()) if x] if vb else []
    if len(nums) == 4 and nums[3] > 0:
        w, h = nums[2], nums[3]
    else:
        w = float(re.sub(r"[^0-9.]", "", root.attrib.get("width", "0")) or 0)
        h = float(re.sub(r"[^0-9.]", "", root.attrib.get("height", "0")) or 0)
    ar = round(w / h, 4) if h > 0 else 0.0

    counts = {t: 0 for t in PRIMITIVE_TAGS}
    for el in root.iter():
        tag = el.tag.split("}")[-1]
        if tag in counts:
            counts[tag] += 1
    return {
        "bytes": len(raw),
        "viewBox_w": round(w, 2),
        "viewBox_h": round(h, 2),
        "aspect_ratio": ar,
        "primitives": counts,
        "total_primitives": sum(counts.values()),
    }


CLEF_EXPECT = {
    "treble": ("G", "2"),
    "bass": ("F", "4"),
    "alto": ("C", "3"),
    "tenor": ("C", "4"),
    "mezzo": ("C", "2"),
    "baritone": ("C", "5"),
}
KEY_FIFTHS_EXPECT = {"C": 0, "G": 1, "D": 2, "A": 3, "E": 4, "F": -1, "Bb": -2, "Eb": -3}


def _mei_keysig_to_fifths(ks: str | None) -> int | None:
    if not ks:
        return None
    if ks == "0":
        return 0
    if ks.endswith("s") and ks[:-1].isdigit():
        return int(ks[:-1])
    if ks.endswith("f") and ks[:-1].isdigit():
        return -int(ks[:-1])
    return None


def check_symbolic_parity(case: dict) -> dict:
    mxml_path = DUAL_SUITE_DIR / case["files"]["musicxml"]
    mei_path = DUAL_SUITE_DIR / case["files"]["mei"]
    exp_clef = CLEF_EXPECT.get(case.get("clef", ""))
    exp_fifths = KEY_FIFTHS_EXPECT.get(case.get("key", ""))
    exp_time = case.get("time", "")
    res = {
        "expected_measures": case.get("measures"),
        "expected_measures_per_staff": case.get("measures_per_staff"),
        "expected_notes": case.get("note_count"),
        "expected_clef": list(exp_clef) if exp_clef else None,
        "expected_fifths": exp_fifths,
        "expected_time": exp_time,
        "musicxml_ok": False,
        "mei_ok": False,
    }
    if mxml_path.exists():
        root = ET.parse(mxml_path).getroot()
        mxml_m = len(root.findall(".//measure"))
        mxml_n = len(root.findall(".//note"))
        clef_el = root.find(".//clef")
        mxml_clef = (clef_el.findtext("sign"), clef_el.findtext("line")) if clef_el is not None else None
        fifths_txt = root.findtext(".//key/fifths")
        mxml_fifths = int(fifths_txt) if fifths_txt is not None else None
        beats = root.findtext(".//time/beats")
        btype = root.findtext(".//time/beat-type")
        mxml_time = f"{beats}/{btype}" if beats and btype else None
        res.update({
            "musicxml_measures": mxml_m,
            "musicxml_notes": mxml_n,
            "musicxml_clef": list(mxml_clef) if mxml_clef else None,
            "musicxml_fifths": mxml_fifths,
            "musicxml_time": mxml_time,
        })
        res["musicxml_ok"] = (
            mxml_m == case.get("measures")
            and mxml_n == case.get("note_count")
            and (exp_clef is None or mxml_clef == exp_clef)
            and (exp_fifths is None or mxml_fifths == exp_fifths)
            and (not exp_time or mxml_time == exp_time)
        )
    if mei_path.exists():
        mei = ET.parse(mei_path).getroot()
        mei_m = len(mei.findall(f".//{MEI_NS}measure"))
        sd = mei.find(f".//{MEI_NS}staffDef")
        mei_clef = (sd.attrib.get("clef.shape"), sd.attrib.get("clef.line")) if sd is not None else None
        mei_fifths = _mei_keysig_to_fifths(sd.attrib.get("keysig")) if sd is not None else None
        mc = sd.attrib.get("meter.count") if sd is not None else None
        mu = sd.attrib.get("meter.unit") if sd is not None else None
        mei_time = f"{mc}/{mu}" if mc and mu else None
        res.update({
            "mei_measures": mei_m,
            "mei_clef": list(mei_clef) if mei_clef else None,
            "mei_fifths": mei_fifths,
            "mei_time": mei_time,
        })
        res["mei_ok"] = (
            mei_m == case.get("measures_per_staff")
            and (exp_clef is None or mei_clef == exp_clef)
            and (exp_fifths is None or mei_fifths == exp_fifths)
            and (not exp_time or mei_time == exp_time)
        )
    return res


def render_verovio_svgs(cases: list[dict], out_dir: Path) -> int:
    try:
        import verovio
    except ImportError:
        return 0
    out_dir.mkdir(parents=True, exist_ok=True)
    tk = verovio.toolkit()
    rendered = 0
    for c in cases:
        mei_path = DUAL_SUITE_DIR / c["files"]["mei"]
        if not mei_path.exists():
            continue
        if tk.loadFile(str(mei_path)):
            svg = tk.renderToSVG(1)
            if "<svg" in svg:
                (out_dir / f"{c['id']}.svg").write_text(svg, encoding="utf-8")
                rendered += 1
    return rendered


def compile_lilypond_svg(lp_bin: str, ly_path: Path, out_dir: Path) -> bool:
    stem = out_dir / ly_path.stem
    cmd = [lp_bin, "-dbackend=svg", "--output", str(stem), str(ly_path)]
    res = subprocess.run(cmd, capture_output=True, text=True)
    return res.returncode == 0 and stem.with_suffix(".svg").exists()


def main() -> int:
    ap = argparse.ArgumentParser(description="Diff Urtext Studio SVGs vs LilyPond v2.26 and Verovio.")
    ap.add_argument("--case", default=None, help="Compare only a single dual-suite case ID.")
    ap.add_argument("--compile", action="store_true", help="Recompile LilyPond SVGs before diffing.")
    ap.add_argument("--out", default="/tmp/lilypond_diff_report.json", help="Output JSON report path.")
    ap.add_argument("--max-ar-delta", type=float, default=1.5, help="Aspect-ratio delta warning threshold.")
    ap.add_argument("--verbose", action="store_true", help="Print per-primitive breakdown per engine.")
    ap.add_argument("--strict", action="store_true", help="Exit non-zero on any render error, symbolic mismatch, or warning.")
    args = ap.parse_args()

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    cases = manifest["cases"]
    if args.case:
        cases = [c for c in cases if c["id"] == args.case]
        if not cases:
            print(f"ERROR: case '{args.case}' not found in {MANIFEST_PATH}", file=sys.stderr)
            return 2

    lp_bin = find_lilypond()
    if lp_bin:
        lp_dir = str(Path(lp_bin).parent)
        if lp_dir not in os.environ.get("PATH", ""):
            os.environ["PATH"] = f"{lp_dir}:{os.environ.get('PATH', '')}"

    with tempfile.TemporaryDirectory(prefix="urtext_lp_diff_") as tmp:
        tmp_path = Path(tmp)
        ur_dir = tmp_path / "urtext"
        vrv_dir = tmp_path / "verovio"
        diff_json = tmp_path / "svg_parity_diff.json"

        if lp_bin:
            for c in cases:
                svg_p = DUAL_SUITE_DIR / f"{c['id']}.svg"
                if args.compile or not svg_p.exists():
                    ly_p = DUAL_SUITE_DIR / c["files"]["lilypond"]
                    if not compile_lilypond_svg(lp_bin, ly_p, DUAL_SUITE_DIR):
                        print(f"WARN: LilyPond compile failed for {c['id']}", file=sys.stderr)

        cmp_res = subprocess.run(
            [
                sys.executable, str(COMPARE_SCRIPT),
                "--dual-suite-dir", str(DUAL_SUITE_DIR),
                "--lilypond-svg-dir", str(DUAL_SUITE_DIR),
                "--export-urtext-svg-dir", str(ur_dir),
                "--out", str(diff_json),
            ],
            capture_output=True, text=True,
        )
        if cmp_res.returncode != 0:
            print(cmp_res.stdout + cmp_res.stderr, file=sys.stderr)
            return 1

        vrv_count = render_verovio_svgs(cases, vrv_dir)

        rows = []
        warnings = 0
        errors = 0
        symbolic_ok_count = 0
        for c in cases:
            cid = c["id"]
            ur = parse_svg_metrics(ur_dir / f"{cid}.svg")
            lp = parse_svg_metrics(DUAL_SUITE_DIR / f"{cid}.svg")
            vrv = parse_svg_metrics(vrv_dir / f"{cid}.svg")
            sym = check_symbolic_parity(c)
            if sym["musicxml_ok"] and sym["mei_ok"]:
                symbolic_ok_count += 1

            if not ur or "error" in ur:
                status = "ERROR_URTEXT"
                errors += 1
                ar_delta = None
                prim_delta = None
            elif not sym["musicxml_ok"] or not sym["mei_ok"]:
                status = "ERROR_SYMBOLIC"
                errors += 1
                ar_delta = None
                prim_delta = None
            elif not lp or "error" in lp:
                status = "MISSING_LILYPOND"
                warnings += 1
                ar_delta = None
                prim_delta = None
            else:
                ar_delta = round(abs(ur["aspect_ratio"] - lp["aspect_ratio"]), 3)
                prim_delta = ur["total_primitives"] - lp["total_primitives"]
                if ar_delta > args.max_ar_delta:
                    status = "WARN_AR_DELTA"
                    warnings += 1
                else:
                    status = "PASS"

            rows.append({
                "id": cid,
                "status": status,
                "symbolic": sym,
                "urtext": ur,
                "lilypond": lp,
                "verovio": vrv,
                "ar_delta_vs_lilypond": ar_delta,
                "primitive_delta_vs_lilypond": prim_delta,
            })

    report = {
        "lilypond_bin": lp_bin,
        "verovio_rendered": vrv_count,
        "cases_total": len(rows),
        "passed": sum(1 for r in rows if r["status"] == "PASS"),
        "symbolic_ok": symbolic_ok_count,
        "warnings": warnings,
        "errors": errors,
        "notes": "Urtext uses landscape viewport framing (ar~1.311) while LilyPond and Verovio use A4 portrait (ar=0.707).",
        "cases": rows,
    }
    out_path = Path(args.out)
    out_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    print(f"=== URTEXT vs LILYPOND v2.26 vs VEROVIO DIFF ({len(rows)} cases) ===")
    print(f"LilyPond: {lp_bin or 'NOT_FOUND'} | Verovio: {vrv_count}/{len(rows)} | Symbolic MusicXML+MEI: {symbolic_ok_count}/{len(rows)}")
    print(f"{'CASE ID':<34} {'STATUS':<15} {'SYM':<4} {'UR_PRIM':>7} {'LP_PRIM':>7} {'VRV_PR':>6} {'AR_DIFF':>7}")
    for r in rows:
        sym_s = "OK" if (r["symbolic"]["musicxml_ok"] and r["symbolic"]["mei_ok"]) else "ERR"
        up = r["urtext"]["total_primitives"] if r["urtext"] and "total_primitives" in r["urtext"] else -1
        lp_p = r["lilypond"]["total_primitives"] if r["lilypond"] and "total_primitives" in r["lilypond"] else -1
        vp = r["verovio"]["total_primitives"] if r["verovio"] and "total_primitives" in r["verovio"] else -1
        ard = f"{r['ar_delta_vs_lilypond']:.3f}" if r["ar_delta_vs_lilypond"] is not None else "n/a"
        print(f"{r['id']:<34} {r['status']:<15} {sym_s:<4} {up:>7} {lp_p:>7} {vp:>6} {ard:>7}")
        if args.verbose:
            for eng in ("urtext", "lilypond", "verovio"):
                d = r[eng]
                if d and "primitives" in d:
                    print(f"  {eng:<9}: vb={d['viewBox_w']}x{d['viewBox_h']} ar={d['aspect_ratio']} bytes={d['bytes']} prims={d['primitives']}")
    print(f"Summary: passed={report['passed']} symbolic_ok={symbolic_ok_count}/{len(rows)} warnings={warnings} errors={errors} -> {out_path}")

    if errors > 0:
        return 1
    if args.strict and warnings > 0:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
