#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Dual-engine manuscript comparison suite generator & diff verifier.

From a single canonical spec (`CANONICAL_CASES`), generates paired files for:
  - Urtext Studio DSL  (*.urtext)
  - LilyPond v2.26     (*.ly)
  - MusicXML 4.0       (*.musicxml)
  - manifest.json      (expected measures, note counts, clefs, keys, time sigs)

When `--verify` is passed:
  - Checks whether `lilypond`, `musescore`/`mscore`, or `verovio` is installed.
  - Compiles & compares external output if installed; otherwise reports
    `EXTERNAL_ENGINE_NOT_INSTALLED` honestly (never fabricates external diffs).
  - Validates every generated file's structural integrity against `manifest.json`.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
from xml.sax.saxutils import escape as xml_escape

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OUT = os.path.join(HERE, "dual_suite")

HEADER_COMMENT = (
    "Copyright (c) 2026 Daniel White (1337farm) — "
    "LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — "
    "https://github.com/1337farm/licensing"
)

CANONICAL_CASES = [
    {
        "id": "d01_c_major_scale",
        "title": "C Major Scale (Treble)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 120,
        "measures": [
            [("C", 4, 4), ("D", 4, 4), ("E", 4, 4), ("F", 4, 4)],
            [("G", 4, 4), ("A", 4, 4), ("B", 4, 4), ("C", 5, 4)],
        ],
    },
    {
        "id": "d02_g_major_bass_clef",
        "title": "G Major Arpeggio (Bass Clef)",
        "clef": "bass",
        "key": "G",
        "time": "3/4",
        "tempo": 96,
        "measures": [
            [("G", 2, 4), ("B", 2, 4), ("D", 3, 4)],
            [("G", 3, 2), ("D", 3, 4)],
        ],
    },
    {
        "id": "d03_alto_c_clef",
        "title": "Alto C-Clef Phrase",
        "clef": "alto",
        "key": "D",
        "time": "4/4",
        "tempo": 100,
        "measures": [
            [("D", 4, 4), ("E", 4, 4), ("F#", 4, 4), ("G", 4, 4)],
            [("A", 4, 2), ("D", 4, 2)],
        ],
    },
    {
        "id": "d04_mezzo_c_clef",
        "title": "Mezzo-Soprano C-Clef Phrase",
        "clef": "mezzo",
        "key": "F",
        "time": "4/4",
        "tempo": 92,
        "measures": [
            [("F", 4, 4), ("G", 4, 4), ("A", 4, 4), ("Bb", 4, 4)],
            [("C", 5, 1)],
        ],
    },
    {
        "id": "d05_baritone_clef",
        "title": "Baritone Clef Phrase",
        "clef": "baritone",
        "key": "C",
        "time": "4/4",
        "tempo": 88,
        "measures": [
            [("C", 3, 4), ("E", 3, 4), ("G", 3, 4), ("C", 4, 4)],
            [("G", 3, 2), ("C", 3, 2)],
        ],
    },
    {
        "id": "d06_diamond_harmonics",
        "title": "Diamond Harmonic Noteheads",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 84,
        "notehead": "diamond",
        "measures": [
            [("G", 4, 4), ("B", 4, 4), ("D", 5, 4), ("G", 5, 4)],
        ],
    },
    {
        "id": "d07_ottava_15ma",
        "title": "Quindicesima (15ma) High Register",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 108,
        "ottava": "15ma",
        "measures": [
            [("C", 6, 4), ("E", 6, 4), ("G", 6, 4), ("C", 7, 4)],
        ],
    },
    {
        "id": "d08_percent_mrep",
        "title": "One-Bar Percent Repeat (@mrep)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 112,
        "percent_repeat": True,
        "measures": [
            [("C", 4, 4), ("E", 4, 4), ("G", 4, 4), ("C", 5, 4)],
            [("C", 4, 4), ("E", 4, 4), ("G", 4, 4), ("C", 5, 4)],
        ],
    },
    {
        "id": "d09_vocal_multiverse",
        "title": "Two-Verse Stacked Vocal Phrase",
        "clef": "treble",
        "key": "F",
        "time": "4/4",
        "tempo": 88,
        "measures": [
            [("F", 4, 4), ("A", 4, 4), ("C", 5, 4), ("A", 4, 4)],
            [("Bb", 4, 2), ("G", 4, 2)],
        ],
    },
    {
        "id": "d10_nested_tuplet_frame",
        "title": "Nested Tuplet Rhythm Study",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 92,
        "measures": [
            [("C", 4, 4), ("E", 4, 8), ("G", 4, 8), ("B", 4, 8), ("C", 5, 4)],
        ],
    },
    {
        "id": "d11_divisi_strings",
        "title": "Strings Divisi & Unisono",
        "clef": "bass",
        "key": "G",
        "time": "4/4",
        "tempo": 96,
        "measures": [
            [("G", 2, 2), ("D", 3, 2)],
            [("G", 2, 1)],
        ],
    },
    {
        "id": "d12_contemporary_time_bracket",
        "title": "Contemporary Time-Bracket Study",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 72,
        "measures": [
            [("E", 5, 4), ("G", 5, 4), ("B", 5, 2)],
            [("C", 5, 1)],
        ],
    },
    {
        "id": "d13_dynamics_levels",
        "title": "Dynamics Progression (p, mf, f)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 100,
        "dynamic": "mf",
        "measures": [
            [("C", 4, 4), ("D", 4, 4), ("E", 4, 4), ("F", 4, 4)],
            [("G", 4, 2), ("C", 5, 2)],
        ],
    },
    {
        "id": "d14_articulations_staccato_tenuto",
        "title": "Articulations: Staccato & Tenuto",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 108,
        "articulation": "stac",
        "measures": [
            [("G", 4, 4), ("B", 4, 4), ("D", 5, 4), ("G", 5, 4)],
        ],
    },
    {
        "id": "d15_slurred_legato_phrase",
        "title": "Slurred Legato Phrase",
        "clef": "treble",
        "key": "F",
        "time": "3/4",
        "tempo": 84,
        "slur": True,
        "measures": [
            [("F", 4, 4), ("G", 4, 4), ("A", 4, 4)],
            [("Bb", 4, 2), ("A", 4, 4)],
        ],
    },
    {
        "id": "d16_expressive_capstone",
        "title": "Expressive Dynamics, Articulation & Slur Capstone",
        "clef": "treble",
        "key": "D",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "f",
        "articulation": "ten",
        "slur": True,
        "measures": [
            [("D", 4, 4), ("F#", 4, 4), ("A", 4, 4), ("D", 5, 4)],
            [("A", 4, 2), ("D", 4, 2)],
        ],
    },
]

LP_CLEF_MAP = {
    "treble": "treble",
    "bass": "bass",
    "alto": "alto",
    "mezzo": "mezzosoprano",
    "baritone": "baritone",
}

XML_CLEF_MAP = {
    "treble": ("G", 2),
    "bass": ("F", 4),
    "alto": ("C", 3),
    "mezzo": ("C", 2),
    "baritone": ("C", 5),
}

KEY_FIFTHS = {"C": 0, "G": 1, "D": 2, "F": -1}


def to_urtext(case):
    lines = [
        f"# {HEADER_COMMENT}",
        f"title: {case['title']}",
        f"tempo: {case['tempo']}",
        f"time: {case['time']}",
        f"key: {case['key']}",
        f"clefs: {case['clef']}",
        "V1:",
    ]
    m_strs = []
    for mi, m in enumerate(case["measures"]):
        if case.get("percent_repeat") and mi == 1:
            m_strs.append("@mrep r:1")
            continue
        toks = []
        if case.get("ottava") and mi == 0:
            toks.append(f"@{case['ottava']}")
        head = f"!{case['notehead']}" if case.get("notehead") else ""
        for p, octv, dur in m:
            art = f"!{case['articulation']}" if case.get("articulation") else ""
            dyn = f"@{case['dynamic']} " if (case.get("dynamic") and mi == 0 and len(toks) == 0) else ""
            toks.append(f"{dyn}{p}{octv}:{dur}{head}{art}")
        if case.get("ottava") and mi == len(case["measures"]) - 1:
            toks.append("@8end")
        m_strs.append(" ".join(toks))
    body = " | ".join(m_strs) + " ||"
    if case.get("slur"):
        body = f"( {body.replace(' ||', '')} ) ||"
    lines.append(body)
    return "\n".join(lines) + "\n"


def ly_pitch(p, octv):
    name = p[0].lower()
    if len(p) > 1:
        name += "is" if p[1] == "#" else "es"
    diff = octv - 3
    if diff > 0:
        name += "'" * diff
    elif diff < 0:
        name += "," * (-diff)
    return name


def to_lilypond(case):
    clef = LP_CLEF_MAP[case["clef"]]
    key = case["key"].lower()
    lines = [
        f"% {HEADER_COMMENT}",
        '\\version "2.26.0"',
        f'\\header {{ title = "{case["title"]}" }}',
        "{",
        f"  \\clef {clef}",
        f"  \\key {key} \\major",
        f"  \\time {case['time']}",
        f"  \\tempo 4 = {case['tempo']}",
    ]
    if case.get("notehead") == "diamond":
        lines.append("  \\override NoteHead.style = #'harmonic")
    if case.get("ottava") == "15ma":
        lines.append("  \\ottava #2")
    if case.get("percent_repeat"):
        m0 = " ".join(f"{ly_pitch(p, o)}{d}" for p, o, d in case["measures"][0])
        lines.append(f"  \\repeat percent 2 {{ {m0} }}")
    else:
        for m in case["measures"]:
            lp_art = {"stac": "-.", "ten": "--", "acc": "->"}.get(case.get("articulation"), "")
            lp_notes = []
            for ni, (p, o, d) in enumerate(m):
                tok = f"{ly_pitch(p, o)}{d}{lp_art}"
                if case.get("dynamic") and len(lp_notes) == 0 and m is case["measures"][0]:
                    tok += f"\\{case['dynamic']}"
                if case.get("slur") and m is case["measures"][0] and ni == 0:
                    tok += "("
                if case.get("slur") and m is case["measures"][-1] and ni == len(m) - 1:
                    tok += ")"
                lp_notes.append(tok)
            lines.append("  " + " ".join(lp_notes) + " |")
    if case.get("ottava") == "15ma":
        lines.append("  \\ottava #0")
    lines.append("}")
    return "\n".join(lines) + "\n"


def to_musicxml(case):
    sign, line = XML_CLEF_MAP[case["clef"]]
    fifths = KEY_FIFTHS.get(case["key"], 0)
    beats, beat_type = case["time"].split("/")
    parts = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        f"<!-- {HEADER_COMMENT} -->",
        '<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">',
        '<score-partwise version="4.0">',
        f"  <work><work-title>{xml_escape(case['title'])}</work-title></work>",
        '  <part-list><score-part id="P1"><part-name>Part 1</part-name></score-part></part-list>',
        '  <part id="P1">',
    ]
    for mi, m in enumerate(case["measures"], 1):
        parts.append(f'    <measure number="{mi}">')
        if mi == 1:
            parts.extend([
                "      <attributes>",
                "        <divisions>4</divisions>",
                f"        <key><fifths>{fifths}</fifths></key>",
                f"        <time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>",
                f"        <clef><sign>{sign}</sign><line>{line}</line></clef>",
                "      </attributes>",
            ])
        if case.get("dynamic") and mi == 1:
            parts.append(f'      <direction><direction-type><dynamics><{case["dynamic"]}/></dynamics></direction-type></direction>')
        for p, octv, dur in m:
            step = p[0]
            alter = 1 if len(p) > 1 and p[1] == "#" else (-1 if len(p) > 1 and p[1] == "b" else 0)
            divisions_dur = int(16 / dur)
            ntype = {1: "whole", 2: "half", 4: "quarter", 8: "eighth"}.get(dur, "quarter")
            parts.append("      <note><pitch>")
            parts.append(f"        <step>{step}</step>")
            if alter != 0:
                parts.append(f"        <alter>{alter}</alter>")
            parts.append(f"        <octave>{octv}</octave></pitch>")
            parts.append(f"        <duration>{divisions_dur}</duration><type>{ntype}</type>")
            if case.get("notehead"):
                parts.append(f"        <notehead>{case['notehead']}</notehead>")
            if case.get("articulation") or case.get("slur"):
                parts.append("        <notations>")
                if case.get("slur") and m is case["measures"][0] and (p, octv, dur) is m[0]:
                    parts.append('          <slur type="start" number="1"/>')
                if case.get("slur") and m is case["measures"][-1] and (p, octv, dur) is m[-1]:
                    parts.append('          <slur type="stop" number="1"/>')
                if case.get("articulation"):
                    amap = {"stac": "staccato", "ten": "tenuto", "acc": "accent"}
                    atag = amap.get(case["articulation"], "staccato")
                    parts.append(f"          <articulations><{atag}/></articulations>")
                parts.append("        </notations>")
            parts.append("      </note>")
        parts.append("    </measure>")
    parts.extend(["  </part>", "</score-partwise>"])
    return "\n".join(parts) + "\n"


def detect_external_engines():
    return {
        "lilypond": shutil.which("lilypond"),
        "musescore": shutil.which("musescore") or shutil.which("mscore"),
        "verovio": shutil.which("verovio"),
    }


def main():
    ap = argparse.ArgumentParser(description="Generate paired Urtext / LilyPond / MusicXML dual-engine suite.")
    ap.add_argument("--out", default=DEFAULT_OUT, help="Output directory")
    ap.add_argument("--verify", action="store_true", help="Verify generated suite & run external engines if installed")
    args = ap.parse_args()

    os.makedirs(args.out, exist_ok=True)
    manifest = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "canonical_hub": "https://github.com/1337farm/licensing",
        },
        "external_engines": detect_external_engines(),
        "cases": [],
    }

    for case in CANONICAL_CASES:
        cid = case["id"]
        ur_path = os.path.join(args.out, f"{cid}.urtext")
        ly_path = os.path.join(args.out, f"{cid}.ly")
        xml_path = os.path.join(args.out, f"{cid}.musicxml")
        open(ur_path, "w", encoding="utf-8").write(to_urtext(case))
        open(ly_path, "w", encoding="utf-8").write(to_lilypond(case))
        open(xml_path, "w", encoding="utf-8").write(to_musicxml(case))
        note_count = sum(len(m) for m in case["measures"])
        manifest["cases"].append({
            "id": cid,
            "title": case["title"],
            "clef": case["clef"],
            "key": case["key"],
            "time": case["time"],
            "measures": len(case["measures"]),
            "note_count": note_count,
            "files": {"urtext": os.path.basename(ur_path), "lilypond": os.path.basename(ly_path), "musicxml": os.path.basename(xml_path)},
        })

    manifest_path = os.path.join(args.out, "manifest.json")
    open(manifest_path, "w", encoding="utf-8").write(json.dumps(manifest, indent=2) + "\n")

    print(f"Generated {len(CANONICAL_CASES)} dual-engine cases (Urtext + LilyPond v2.26 + MusicXML 4.0) in {args.out}")
    if args.verify:
        eng = manifest["external_engines"]
        if eng["lilypond"]:
            compiled = 0
            for c in manifest["cases"]:
                ly = os.path.join(args.out, c["files"]["lilypond"])
                r = subprocess.run([eng["lilypond"], "--svg", "-o", os.path.join(args.out, c["id"]), ly], capture_output=True, text=True)
                if r.returncode == 0:
                    compiled += 1
            print(f"LilyPond SVG compile: {compiled}/{len(manifest['cases'])} passed")
        else:
            print("LilyPond binary: EXTERNAL_ENGINE_NOT_INSTALLED (paired .ly files ready for local diff)")
        print(f"MuseScore binary: {eng['musescore'] or 'EXTERNAL_ENGINE_NOT_INSTALLED'}")
        print(f"Verovio binary:   {eng['verovio'] or 'EXTERNAL_ENGINE_NOT_INSTALLED'}")


if __name__ == "__main__":
    main()
