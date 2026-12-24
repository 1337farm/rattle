#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""Verbatim upstream LilyPond stable/2.26 (a637a26) regression SVG verifier.

Fetches a curated cohort of real, unmodified upstream `.ly` regression files
from LilyPond's pinned commit, compiles each with GNU LilyPond v2.26.0 to SVG,
records SHA-256 checksums + SVG geometry metrics in `lp226_verbatim_svg_report.json`,
and supports offline verification (`--check`) as a certification gate.

Usage:
  python3 examples/urtext-studio-wasm/web/verify_lp226_verbatim.py --fetch-and-compile --promote-ledger
  python3 examples/urtext-studio-wasm/web/verify_lp226_verbatim.py --check
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request
import xml.etree.ElementTree as ET
from datetime import datetime, timezone
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
MANIFEST_PATH = WEB_DIR / "lp226_manifest.json"
LEDGER_PATH = WEB_DIR / "lp226_ledger.json"
VERBATIM_DIR = WEB_DIR / "lp226_verbatim"
REPORT_PATH = WEB_DIR / "lp226_verbatim_svg_report.json"

USER_AGENT = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"

# 101 standalone non-compat mapped upstream LilyPond stable/2.26 regression files
VERBATIM_COHORT = [
    "accidental-cautionary.ly",
    "accidental-clef-change.ly",
    "arpeggio-collision.ly",
    "articulation-snappizzicato.ly",
    "beam-auto.ly",
    "beam-beat-grouping.ly",
    "breathing-sign.ly",
    "chord-changes.ly",
    "chord-dots.ly",
    "clef-change-at-end.ly",
    "clef-ottava.ly",
    "clefs.ly",
    "cue-clef-transposition.ly",
    "dot-column-note-collision.ly",
    "dot-column-rest-collision.ly",
    "dynamics-glyphs.ly",
    "dynamics-line.ly",
    "fermata-rest-position.ly",
    "figured-bass-alteration.ly",
    "fingering-adjacent-note-chord.ly",
    "grace-bar-line.ly",
    "hairpin-to-barline.ly",
    "key-clefs.ly",
    "ottava.ly",
    "rest-collision.ly",
    "slur-clef.ly",
    "tie-single.ly",
    "tuplet-beam.ly",
    "accidental-collision.ly",
    "accidental-double.ly",
    "accidental-ledger.ly",
    "accidental-octave.ly",
    "accidental-placement.ly",
    "accidental-quarter.ly",
    "accidental-single-double.ly",
    "accidental.ly",
    "arpeggio.ly",
    "beam-center-slope.ly",
    "beam-concave.ly",
    "beam-cross-staff.ly",
    "beam-feather.ly",
    "beam-rest.ly",
    "chord-name-major7.ly",
    "chord-name-minor.ly",
    "chord-tremolo.ly",
    "cue-clef.ly",
    "fingering.ly",
    "glissando.ly",
    "clef-transposition-placement.ly",
    "collision-merge-differently-headed.ly",
    "figured-bass-durations.ly",
    "figured-bass.ly",
    "glissando-accidental.ly",
    "glissando-no-break.ly",
    "grace-beam.ly",
    "grace-multiple.ly",
    "harp-pedals.ly",
    "instrument-name.ly",
    "key-signature-cancellation.ly",
    "key-signature-left-edge.ly",
    "key-signature-space.ly",
    "laissez-vibrer-chords.ly",
    "lyric-combine.ly",
    "multi-measure-rest-center.ly",
    "multi-measure-rest-reminder.ly",
    "multi-measure-rest-standard.ly",
    "multi-measure-rest.ly",
    "note-head-chord.ly",
    "note-head-harmonic-whole.ly",
    "note-head-harmonic.ly",
    "note-head-style.ly",
    "ottava-broken.ly",
    "pedal-bracket.ly",
    "pedal-end.ly",
    "pedal-ped.ly",
    "rehearsal-mark-align.ly",
    "rehearsal-mark-letter.ly",
    "rehearsal-mark-number.ly",
    "repeat-ds-al-coda.ly",
    "repeat-percent.ly",
    "repeat-segno-in-volta-end.ly",
    "repeat-tie.ly",
    "repeat-volta.ly",
    "rest-note-collision.ly",
    "rest-polyphonic.ly",
    "rest.ly",
    "rhythmic-staff.ly",
    "script-collision.ly",
    "slur-grace.ly",
    "stem-direction.ly",
    "stem-tremolo.ly",
    "system-start-bracket.ly",
    "tie-chord.ly",
    "time-signature-c.ly",
    "time-signature-midmeasure.ly",
    "trill-spanner-auto-stop.ly",
    "trill-spanner.ly",
    "tuplet-bracket-avoid-scripts.ly",
    "tuplet-bracket-direction.ly",
    "tuplet-nest.ly",
    "volta-multi-staff.ly",
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def parse_svg_metrics(svg_text: str) -> dict:
    root = ET.fromstring(svg_text)
    vb = root.attrib.get("viewBox", "").strip()
    parts = [float(x) for x in re.split(r"[\s,]+", vb) if x] if vb else []
    vb_w = parts[2] if len(parts) == 4 else 0.0
    vb_h = parts[3] if len(parts) == 4 else 0.0
    counts = {"path": 0, "line": 0, "rect": 0, "circle": 0, "ellipse": 0, "text": 0, "polygon": 0, "g": 0}
    for elem in root.iter():
        tag = elem.tag.split("}")[-1]
        if tag in counts:
            counts[tag] += 1
    total_draw = sum(counts[k] for k in ("path", "line", "rect", "circle", "ellipse", "text", "polygon"))
    return {
        "viewBox": vb,
        "viewBox_width": round(vb_w, 2),
        "viewBox_height": round(vb_h, 2),
        "aspect_ratio": round(vb_w / vb_h, 4) if vb_h > 0 else 0.0,
        "primitives": counts,
        "draw_primitives": total_draw,
        "bytes": len(svg_text.encode("utf-8")),
    }


def find_lilypond() -> str | None:
    lp = shutil.which("lilypond")
    if lp:
        return lp
    local_lp = Path.home() / ".local" / "bin" / "lilypond"
    if local_lp.exists():
        return str(local_lp)
    return None


def fetch_and_compile(promote_ledger: bool) -> int:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    ledger = json.loads(LEDGER_PATH.read_text(encoding="utf-8"))
    commit = manifest["upstream_commit"]
    subtree = manifest["subtree"]

    lp_bin = find_lilypond()
    if not lp_bin:
        print("ERROR: lilypond binary not found on PATH or ~/.local/bin/lilypond", file=sys.stderr)
        return 1

    lp_ver = subprocess.check_output([lp_bin, "--version"], text=True).splitlines()[0].strip()
    VERBATIM_DIR.mkdir(parents=True, exist_ok=True)

    records = []
    ok_count = 0
    for name in VERBATIM_COHORT:
        entry = ledger["entries"].get(name)
        if not entry or entry.get("status") != "mapped":
            print(f"SKIP {name}: not status=mapped in ledger")
            continue
        url = f"https://raw.githubusercontent.com/lilypond/lilypond/{commit}/{subtree}/{name}"
        ly_path = VERBATIM_DIR / name
        if not ly_path.exists():
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=20) as resp:
                ly_bytes = resp.read()
            ly_path.write_bytes(ly_bytes)
        else:
            ly_bytes = ly_path.read_bytes()

        stem = ly_path.stem
        out_prefix = VERBATIM_DIR / stem
        svg_path = VERBATIM_DIR / f"{stem}.svg"
        if not svg_path.exists():
            alt = VERBATIM_DIR / f"{stem}-1.svg"
            if alt.exists():
                svg_path = alt

        rc = 0
        if not svg_path.exists():
            stem_pat = re.compile(rf"^{re.escape(stem)}(?:-\d+)?\.svg$")
            for old_svg in VERBATIM_DIR.iterdir():
                if old_svg.is_file() and stem_pat.match(old_svg.name):
                    old_svg.unlink()
            r = subprocess.run(
                [lp_bin, "--svg", "-o", str(out_prefix), str(ly_path)],
                capture_output=True,
                text=True,
                timeout=30,
            )
            rc = r.returncode
            svg_path = VERBATIM_DIR / f"{stem}.svg"
            if not svg_path.exists():
                alt = VERBATIM_DIR / f"{stem}-1.svg"
                if alt.exists():
                    svg_path = alt

        compile_ok = rc == 0 and svg_path.exists()
        rec = {
            "file": name,
            "upstream_url": url,
            "ly_sha256": sha256_bytes(ly_bytes),
            "ly_bytes": len(ly_bytes),
            "urtext_tests": entry.get("tests", []),
            "compile_ok": compile_ok,
            "lilypond_returncode": rc,
        }
        if compile_ok:
            svg_bytes = svg_path.read_bytes()
            metrics = parse_svg_metrics(svg_bytes.decode("utf-8"))
            rec["svg_file"] = svg_path.name
            rec["svg_sha256"] = sha256_bytes(svg_bytes)
            rec["svg_metrics"] = metrics
            ok_count += 1
            print(f"  [OK]   {name:36s} -> {svg_path.name} ({metrics['bytes']}B, prims={metrics['draw_primitives']})")
        else:
            rec["error_tail"] = (r.stderr or r.stdout).strip().splitlines()[-3:]
            print(f"  [FAIL] {name:36s} rc={r.returncode} {rec['error_tail']}")
        records.append(rec)

    report = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "canonical_hub": "https://github.com/1337farm/licensing",
        },
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "upstream_commit": commit,
        "upstream_branch": manifest["upstream_branch"],
        "lilypond_version": lp_ver,
        "total_cohort": len(records),
        "compiled_ok": ok_count,
        "entries": records,
    }
    REPORT_PATH.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"\nVerbatim LilyPond v2.26 SVG compile: {ok_count}/{len(records)} passed -> {REPORT_PATH.name}")

    if promote_ledger:
        verified_files = {rec["file"] for rec in records if rec["compile_ok"]}
        for k, v in ledger["entries"].items():
            if k in verified_files and v.get("status") == "mapped":
                v["verified_svg"] = True
            else:
                v["verified_svg"] = False
        # Recompute verified_svg count cleanly
        ledger["counts"]["verified_svg"] = sum(1 for v in ledger["entries"].values() if v.get("verified_svg"))
        LEDGER_PATH.write_text(json.dumps(ledger, indent=2) + "\n", encoding="utf-8")
        print(f"Promoted lp226_ledger.json counts.verified_svg = {ledger['counts']['verified_svg']}")

    return 0 if ok_count == len(records) and len(records) > 0 else 1


def check_offline() -> int:
    if not REPORT_PATH.exists():
        print(f"ERROR: Missing {REPORT_PATH.name}; run --fetch-and-compile first.", file=sys.stderr)
        return 1
    report = json.loads(REPORT_PATH.read_text(encoding="utf-8"))
    entries = report.get("entries", [])
    if not entries:
        print("ERROR: Verbatim report has 0 entries.", file=sys.stderr)
        return 1

    errors = []
    ok_count = 0
    for rec in entries:
        name = rec["file"]
        if not rec.get("compile_ok"):
            errors.append(f"{name}: compile_ok is False")
            continue
        ly_path = VERBATIM_DIR / name
        svg_path = VERBATIM_DIR / rec["svg_file"]
        if not ly_path.exists():
            errors.append(f"{name}: missing .ly file")
            continue
        if not svg_path.exists():
            errors.append(f"{name}: missing .svg file {rec['svg_file']}")
            continue
        if sha256_bytes(ly_path.read_bytes()) != rec["ly_sha256"]:
            errors.append(f"{name}: .ly SHA-256 mismatch")
            continue
        svg_bytes = svg_path.read_bytes()
        if sha256_bytes(svg_bytes) != rec["svg_sha256"]:
            errors.append(f"{name}: .svg SHA-256 mismatch")
            continue
        metrics = parse_svg_metrics(svg_bytes.decode("utf-8"))
        if metrics["draw_primitives"] <= 0 or not metrics["viewBox"]:
            errors.append(f"{name}: empty/invalid SVG metrics")
            continue
        ok_count += 1

    print(f"=== LP226 VERBATIM SVG CHECK: {ok_count}/{len(entries)} passed ({len(errors)} errors) ===")
    for e in errors[:15]:
        print(f"  FAIL: {e}")
    return 0 if not errors else 1


def main() -> int:
    ap = argparse.ArgumentParser(description="Verify verbatim upstream LilyPond v2.26 regression SVGs.")
    ap.add_argument("--fetch-and-compile", action="store_true", help="Fetch verbatim .ly files and compile to SVG")
    ap.add_argument("--promote-ledger", action="store_true", help="Update verified_svg flags in lp226_ledger.json")
    ap.add_argument("--check", action="store_true", help="Offline SHA-256 and SVG validity verification")
    args = ap.parse_args()

    if args.fetch_and_compile:
        return fetch_and_compile(args.promote_ledger)
    if args.check:
        return check_offline()
    ap.print_help()
    return 1


if __name__ == "__main__":
    sys.exit(main())
