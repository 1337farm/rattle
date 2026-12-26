#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Zero-Noise Procedural MuseScore 4 CLI (`mscore` / `musescore`) SVG Generator for OMR v2.

MuseScore's SVG exporter tags every engraved `<path>` / `<polyline>` element with
semantic class names (`Note`, `Clef`, `Accidental`, `Rest`, `TimeSig`, `KeySig`,
`Beam`, `BarLine`, `StaffLines`, `Dynamic`, `Articulation`, `Lyrics`, `Tempo`).
This module compiles procedural MusicXML via headless MuseScore when installed
(`QT_QPA_PLATFORM=offscreen mscore -o page.svg score.musicxml`) and extracts exact
zero-Stage-0 bounding boxes into `SvgBox` records.
"""

from __future__ import annotations

import os
import random
import re
import shutil
import subprocess
import tempfile
from typing import Dict, List, Optional, Tuple
import xml.etree.ElementTree as ET

from generate_hierarchical_omr_tree import (
    C_CLEF_LINES,
    SAMPLE_DYNAMICS,
    SAMPLE_SYLLABLES,
    SAMPLE_TEMPOS,
    SvgBox,
)

# Only assign SMuFL codes to unambiguous single-glyph MuseScore SVG classes.
# Generic multi-subtype classes (Clef/Note/Accidental/Rest/Hook/TimeSig/KeySig/Articulation)
# keep empty smufl_code so they supply clean L0 layout boxes without poisoning L2 leaf labels.
MUSESCORE_CLASS_MAP: Dict[str, Tuple[str, str]] = {
    "Clef": ("clef", ""),
    "Note": ("note", ""),
    "NoteDot": ("dots", "E1E7"),
    "Accidental": ("accid", ""),
    "Rest": ("rest", ""),
    "Hook": ("flag", ""),
    "TimeSig": ("meterSig", ""),
    "KeySig": ("keySig", ""),
    "Beam": ("beam", ""),
    "BarLine": ("barLine", ""),
    "Dynamic": ("dynam", ""),
    "Articulation": ("artic", ""),
    "Fermata": ("fermata", "E4C0"),
    "Lyrics": ("syl", ""),
    "Tempo": ("tempo", ""),
}


def find_musescore_binary() -> Optional[str]:
    for cand in ("mscore4", "mscore3", "mscore", "musescore4", "musescore3", "musescore"):
        p = shutil.which(cand)
        if p:
            return p
    return None


def musescore_available() -> bool:
    return find_musescore_binary() is not None


def build_procedural_musicxml_source(bucket: str, seed: int) -> Tuple[str, Dict[str, object]]:
    """Build a compact valid MusicXML 3.1 score covering all 6 stress buckets + 5 C-clefs."""
    rng = random.Random(seed)
    c_line, c_name = rng.choice(C_CLEF_LINES)
    fifths = rng.randint(-5, 5)
    beats, beat_type = rng.choice([(4, 4), (3, 4), (6, 8), (2, 4), (5, 4), (7, 8)])
    steps = ("C", "D", "E", "F", "G", "A", "B")
    alters = (None, 1, -1, 0, 2, -2)

    measures_xml: List[str] = []
    for m in range(1, 9):
        attrs = ""
        if m == 1:
            attrs = (
                f"<attributes><divisions>4</divisions>"
                f"<key><fifths>{fifths}</fifths></key>"
                f"<time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>"
                f"<clef><sign>C</sign><line>{c_line}</line></clef></attributes>"
            )
        elif bucket == "clefs_keys_accidentals" and m % 3 == 0:
            sign = rng.choice(["G", "F", "C"])
            line = 2 if sign == "G" else (4 if sign == "F" else rng.randint(1, 5))
            attrs = f"<attributes><clef><sign>{sign}</sign><line>{line}</line></clef></attributes>"
        elif bucket == "extreme_meter_changes" and m % 2 == 0:
            b2, bt2 = rng.choice([(5, 8), (7, 8), (3, 4), (6, 8), (2, 4)])
            attrs = f"<attributes><time><beats>{b2}</beats><beat-type>{bt2}</beat-type></time></attributes>"

        dir_xml = ""
        if bucket == "ornaments_dynamics":
            dyn = rng.choice(SAMPLE_DYNAMICS)
            dir_xml = f"<direction><direction-type><dynamics><{dyn}/></dynamics></direction-type></direction>"
        elif bucket == "lyrics_tempo_repeats" and m == 1:
            tw = rng.choice(SAMPLE_TEMPOS)
            dir_xml = f"<direction><direction-type><words>{tw}</words></direction-type></direction>"

        dur_specs = [
            (16, "whole"), (8, "half"), (4, "quarter"), (2, "eighth"), (1, "16th"),
        ]
        notes_xml: List[str] = []
        for ni in range(4):
            dur_val, dur_type = rng.choice(dur_specs)
            if rng.random() < 0.22:
                notes_xml.append(f"<note><rest/><duration>{dur_val}</duration><type>{dur_type}</type></note>")
                continue
            st = rng.choice(steps)
            octv = rng.randint(2, 6)  # Includes ledger-line extremes
            alt = rng.choice(alters)
            alt_xml = f"<alter>{alt}</alter>" if alt is not None else ""
            acc_map = {1: "sharp", -1: "flat", 0: "natural", 2: "double-sharp", -2: "flat-flat"}
            acc_xml = f"<accidental>{acc_map[alt]}</accidental>" if alt in acc_map else ""
            dot_xml = "<dot/><dot/>" if (bucket == "rhythm_dots_tuplets" and rng.random() < 0.4) else ""
            slur_xml = ""
            if ni == 0 and rng.random() < 0.35:
                slur_xml = '<notations><slur type="start" number="1"/></notations>'
            elif ni == 3 and rng.random() < 0.35:
                slur_xml = '<notations><slur type="stop" number="1"/></notations>'
            lyr_xml = (
                f"<lyric><text>{rng.choice(SAMPLE_SYLLABLES)}</text></lyric>"
                if bucket == "lyrics_tempo_repeats"
                else ""
            )
            notes_xml.append(
                f"<note><pitch><step>{st}</step>{alt_xml}<octave>{octv}</octave></pitch>"
                f"<duration>{dur_val}</duration><type>{dur_type}</type>{dot_xml}{acc_xml}{slur_xml}{lyr_xml}</note>"
            )

        measures_xml.append(f'<measure number="{m}">{attrs}{dir_xml}{"".join(notes_xml)}</measure>')

    xml = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<score-partwise version="3.1">\n'
        '  <part-list><score-part id="P1"><part-name>Score</part-name></score-part></part-list>\n'
        f'  <part id="P1">{"".join(measures_xml)}</part>\n'
        "</score-partwise>\n"
    )
    meta = {
        "bucket": bucket,
        "seed": seed,
        "engraver": "musescore",
        "c_clef_line": c_line,
        "c_clef_name": c_name,
    }
    return xml, meta


def compile_musescore_to_svgs(musicxml: str, *, timeout_s: int = 45) -> List[str]:
    bin_path = find_musescore_binary()
    if not bin_path:
        return []
    env = dict(os.environ)
    env.setdefault("QT_QPA_PLATFORM", "offscreen")
    with tempfile.TemporaryDirectory(prefix="urtext_mscore_") as tmpdir:
        in_xml = os.path.join(tmpdir, "score.musicxml")
        out_svg = os.path.join(tmpdir, "page.svg")
        with open(in_xml, "w", encoding="utf-8") as f:
            f.write(musicxml)
        proc = subprocess.run(
            [bin_path, "-o", out_svg, in_xml],
            capture_output=True,
            text=True,
            env=env,
            timeout=timeout_s,
            check=False,
        )
        if proc.returncode != 0:
            return []
        svgs: List[str] = []
        for fn in sorted(os.listdir(tmpdir)):
            if fn.endswith(".svg"):
                with open(os.path.join(tmpdir, fn), "r", encoding="utf-8", errors="replace") as sf:
                    svgs.append(sf.read())
        return svgs


def _geom_bbox(elem: ET.Element) -> Optional[Tuple[float, float, float, float]]:
    pts_str = elem.attrib.get("d") or elem.attrib.get("points") or ""
    nums = [float(x) for x in re.findall(r"[-+]?\d*\.?\d+", pts_str)]
    if len(nums) < 4:
        return None
    xs = nums[0::2]
    ys = nums[1::2]
    return min(xs), min(ys), max(1.0, max(xs) - min(xs)), max(1.0, max(ys) - min(ys))


def extract_musescore_svg_boxes(
    svg_text: str,
) -> Tuple[Tuple[float, float], List[SvgBox], List[List[float]]]:
    """Extract semantic SvgBox entries and 5-line staff coordinates from a MuseScore SVG."""
    root = ET.fromstring(svg_text)
    vb = [float(x) for x in re.findall(r"[-+]?\d*\.?\d+", root.attrib.get("viewBox", ""))]
    if len(vb) == 4 and vb[2] > 0 and vb[3] > 0:
        pw, ph = vb[2], vb[3]
    else:
        pw, ph = 2976.0, 4209.0

    boxes: List[SvgBox] = []
    staff_y_raw: List[float] = []
    idx = 0

    for elem in root.iter():
        cls_attr = elem.attrib.get("class", "")
        if not cls_attr:
            continue
        cls_tokens = cls_attr.split()
        if "StaffLines" in cls_tokens:
            bb = _geom_bbox(elem)
            if bb and bb[2] >= pw * 0.25:
                staff_y_raw.append(bb[1])
            continue

        matched = next((c for c in cls_tokens if c in MUSESCORE_CLASS_MAP), None)
        if not matched:
            continue
        mapped_cls, smufl = MUSESCORE_CLASS_MAP[matched]
        bb = _geom_bbox(elem)
        if not bb:
            continue
        idx += 1
        txt = "".join(elem.itertext()).strip() if mapped_cls in ("syl", "tempo", "dynam") else ""
        boxes.append(
            SvgBox(
                cls=mapped_cls,
                x=bb[0],
                y=bb[1],
                w=bb[2],
                h=bb[3],
                smufl_code=smufl,
                text=txt,
                elem_id=f"ms_{idx}",
            )
        )

    staff_lines_svg: List[List[float]] = []
    if staff_y_raw:
        ys = sorted(staff_y_raw)
        dedup: List[float] = [ys[0]]
        for y in ys[1:]:
            if abs(y - dedup[-1]) > 1.0:
                dedup.append(y)
        for i in range(0, len(dedup) - 4, 5):
            grp = dedup[i : i + 5]
            if len(grp) == 5:
                staff_lines_svg.append(grp)
                boxes.append(
                    SvgBox(
                        cls="staff",
                        x=pw * 0.05,
                        y=grp[0],
                        w=pw * 0.90,
                        h=max(4.0, grp[-1] - grp[0]),
                        elem_id=f"ms_staff_{len(staff_lines_svg)}",
                    )
                )

    return (pw, ph), boxes, staff_lines_svg
