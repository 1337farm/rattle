#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Zero-Noise Procedural ABC (`abc2svg` / `abcm2ps`) SVG Generator for Urtext Studio OMR v2.

Generates procedural ABC notation scores covering all 6 CWMN stress buckets
and all 5 C-clef lines (soprano/mezzo/alto/tenor/baritone), compiles them to
SVG using `abc2svg` or `abcm2ps` (when installed on PATH), and parses exact
SVG `<use>` glyph references, `<path>` staff lines, and `<text>` lyrics/tempos
into `SvgBox` objects for zero-Stage-0 L0/L1/L2 training supervision.

License hygiene: generated ABC source is original procedural output; `abc2svg` /
`abcm2ps` rendered SVG output is clean vector engraving with zero copyrighted
repertoire.
"""

from __future__ import annotations

import os
import random
import re
import shutil
import subprocess
import tempfile
from typing import Dict, List, Optional, Sequence, Tuple
import xml.etree.ElementTree as ET

from generate_hierarchical_omr_tree import (
    C_CLEF_LINES,
    SAMPLE_DYNAMICS,
    SAMPLE_SYLLABLES,
    SAMPLE_TEMPOS,
    STRESS_BUCKETS,
    SvgBox,
)

# Standard abcm2ps / abc2svg glyph <use xlink:href="#..."> ID -> (SvgBox cls, SMuFL hex)
ABC_GLYPH_ID_MAP: Dict[str, Tuple[str, str]] = {
    "tclef": ("clef", "E050"),
    "bclef": ("clef", "E062"),
    "cclef": ("clef", "E05C"),
    "pclef": ("clef", "E069"),
    "hd": ("note", "E0A4"),
    "Hd": ("note", "E0A3"),
    "HD": ("note", "E0A2"),
    "sh0": ("accid", "E262"),
    "ft0": ("accid", "E260"),
    "nt0": ("accid", "E261"),
    "dsh0": ("accid", "E263"),
    "dft0": ("accid", "E264"),
    "r0": ("rest", "E4E3"),
    "r1": ("rest", "E4E3"),
    "r2": ("rest", "E4E4"),
    "r4": ("rest", "E4E5"),
    "r8": ("rest", "E4E6"),
    "r16": ("rest", "E4E7"),
    "r32": ("rest", "E4E8"),
    "f1u": ("flag", "E240"),
    "f1d": ("flag", "E241"),
    "f2u": ("flag", "E242"),
    "f2d": ("flag", "E243"),
    "f3u": ("flag", "E244"),
    "f3d": ("flag", "E245"),
    "dt": ("dots", "E1E7"),
    "trl": ("trill", "E566"),
    "hld": ("fermata", "E4C0"),
    "turn": ("artic", "E567"),
    "mrd": ("artic", "E56C"),
    "stc": ("artic", "E4A2"),
    "emb": ("artic", "E4A4"),
    "csig": ("meterSig", "E08A"),
    "ctsig": ("meterSig", "E08B"),
}

_ABC_CLEF_BY_LINE: Dict[int, str] = {
    1: "soprano",
    2: "mezzo",
    3: "alto",
    4: "tenor",
    5: "baritone",
}

_ABC_PITCHES: Tuple[str, ...] = (
    "C", "D", "E", "F", "G", "A", "B", "c", "d", "e", "f", "g", "a",
    "^F", "_B", "=B", "^C", "_E", "^^F", "__B",
)


def find_abc_engraver() -> Optional[Tuple[str, str]]:
    """Return ('abc2svg', path) or ('abcm2ps', path) if available on PATH."""
    for name in ("abc2svg", "abcm2ps"):
        p = shutil.which(name)
        if p:
            return (name, p)
    return None


def abc_engraver_available() -> bool:
    return find_abc_engraver() is not None


def build_procedural_abc_source(bucket: str, seed: int) -> Tuple[str, Dict[str, object]]:
    """Generate a procedural ABC score targeting one of the 6 CWMN stress buckets."""
    rng = random.Random(seed)
    c_line, c_name = rng.choice(C_CLEF_LINES)
    abc_clef = _ABC_CLEF_BY_LINE[c_line]
    key_sig = rng.choice(["C", "G", "D", "A", "E", "F", "Bb", "Eb", "Ab", "Am", "Dm", "Gm"])
    meter = rng.choice(["4/4", "3/4", "6/8", "2/4", "5/4", "7/8", "3/8", "C", "C|"])
    tempo_word = rng.choice(SAMPLE_TEMPOS)

    lines: List[str] = [
        "X:1",
        f"T:Urtext Procedural {bucket}",
        f"M:{meter}",
        "L:1/8",
        f'Q:"{tempo_word}" 1/4={rng.randint(60, 152)}',
        f"K:{key_sig} clef={abc_clef}",
    ]

    meta: Dict[str, object] = {
        "bucket": bucket,
        "seed": seed,
        "engraver": "abc",
        "key": key_sig,
        "meter": meter,
        "c_clef_line": c_line,
        "c_clef_name": c_name,
    }

    n_measures = 12
    measures: List[str] = []
    lyric_words: List[str] = []

    for m_idx in range(n_measures):
        tokens: List[str] = []
        if bucket == "rhythm_dots_tuplets":
            if m_idx % 3 == 0:
                p1, p2, p3 = (rng.choice(_ABC_PITCHES) for _ in range(3))
                tokens.append(f"(3{p1}{p2}{p3}")
                tokens.append(f"{rng.choice(_ABC_PITCHES)}3/2{rng.choice(_ABC_PITCHES)}/2")
                tokens.append("z2")
            else:
                tokens.append(f"{rng.choice(_ABC_PITCHES)}3{rng.choice(_ABC_PITCHES)}")
                tokens.append(f"{rng.choice(_ABC_PITCHES)}2{rng.choice(_ABC_PITCHES)}2")
        elif bucket == "clefs_keys_accidentals":
            if m_idx % 4 == 0:
                cl = rng.choice(["treble", "bass", "soprano", "mezzo", "alto", "tenor", "baritone"])
                tokens.append(f"[K:{rng.choice(['C', 'F#', 'Gb', 'D', 'Eb'])} clef={cl}]")
            for _ in range(4):
                tokens.append(f"{rng.choice(_ABC_PITCHES)}2")
        elif bucket == "extreme_meter_changes":
            if m_idx % 2 == 0:
                tokens.append(f"[M:{rng.choice(['5/8', '7/8', '3/4', '6/8', '9/8', '2/4', '4/4'])}]")
            for _ in range(4):
                tokens.append(f"{rng.choice(_ABC_PITCHES)}2")
        elif bucket == "adversarial_stems_polyphony":
            for _ in range(4):
                p1, p2 = rng.choice(_ABC_PITCHES), rng.choice(_ABC_PITCHES)
                tokens.append(f"[{p1}{p2}]2")
        elif bucket == "ornaments_dynamics":
            orn = rng.choice(["!trill!", "!fermata!", "!turn!", "!mordent!", "!tenuto!", "."])
            dyn = f"!{rng.choice(SAMPLE_DYNAMICS)}!"
            tokens.append(f"{dyn}{orn}{rng.choice(_ABC_PITCHES)}2")
            tokens.append(f"{rng.choice(_ABC_PITCHES)}2")
            tokens.append("z2")
            tokens.append(f"{rng.choice(_ABC_PITCHES)}2")
        else:  # lyrics_tempo_repeats
            if m_idx == 0:
                tokens.append("|:")
            for _ in range(4):
                tokens.append(f"{rng.choice(_ABC_PITCHES)}2")
                lyric_words.append(rng.choice(SAMPLE_SYLLABLES))
            if m_idx == n_measures - 1:
                tokens.append(":|")

        measures.append(" ".join(tokens))

    for row in range(0, len(measures), 4):
        lines.append(" | ".join(measures[row : row + 4]) + " |")
        if bucket == "lyrics_tempo_repeats" and lyric_words:
            chunk = lyric_words[row * 4 : (row + 4) * 4]
            if chunk:
                lines.append("w: " + " ".join(chunk))

    return "\n".join(lines) + "\n", meta


def compile_abc_to_svgs(abc_source: str, *, timeout_s: int = 30) -> List[str]:
    """Compile ABC source to SVG page strings using `abc2svg` or `abcm2ps`."""
    eng = find_abc_engraver()
    if not eng:
        return []
    kind, bin_path = eng
    with tempfile.TemporaryDirectory(prefix="urtext_abc_") as tmpdir:
        in_abc = os.path.join(tmpdir, "score.abc")
        with open(in_abc, "w", encoding="utf-8") as f:
            f.write(abc_source)

        if kind == "abcm2ps":
            out_prefix = os.path.join(tmpdir, "page")
            cmd = [bin_path, "-g", "-O", out_prefix, in_abc]
            proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s, check=False)
            if proc.returncode != 0:
                return []
            svgs: List[str] = []
            for fn in sorted(os.listdir(tmpdir)):
                if fn.endswith(".svg"):
                    with open(os.path.join(tmpdir, fn), "r", encoding="utf-8", errors="replace") as sf:
                        svgs.append(sf.read())
            return svgs
        else:
            # abc2svg writes HTML/SVG blocks to stdout
            cmd = [bin_path, in_abc]
            proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s, check=False)
            if proc.returncode != 0 or "<svg" not in proc.stdout:
                return []
            return re.findall(r"<svg\b[^>]*>.*?</svg>", proc.stdout, flags=re.DOTALL | re.IGNORECASE)


def _parse_svg_dims(root: ET.Element) -> Tuple[float, float]:
    vb = root.attrib.get("viewBox", "")
    parts = [float(p) for p in re.findall(r"[-+]?\d*\.?\d+", vb)]
    if len(parts) == 4 and parts[2] > 0 and parts[3] > 0:
        return parts[2], parts[3]
    w_m = re.findall(r"[-+]?\d*\.?\d+", root.attrib.get("width", "800"))
    h_m = re.findall(r"[-+]?\d*\.?\d+", root.attrib.get("height", "1100"))
    return (float(w_m[0]) if w_m else 800.0, float(h_m[0]) if h_m else 1100.0)


def _parse_translate(transform: str) -> Tuple[float, float]:
    if not transform:
        return 0.0, 0.0
    m = re.search(r"translate\(\s*([-+]?\d*\.?\d+)(?:[\s,]+([-+]?\d*\.?\d+))?\s*\)", transform)
    if not m:
        return 0.0, 0.0
    return float(m.group(1)), float(m.group(2) or 0.0)


def extract_abc_svg_boxes(
    svg_text: str,
) -> Tuple[Tuple[float, float], List[SvgBox], List[List[float]]]:
    """Parse exact glyph `<use>`, staff `<path>`, and `<text>` boxes from an ABC SVG."""
    root = ET.fromstring(svg_text)
    pw, ph = _parse_svg_dims(root)
    boxes: List[SvgBox] = []
    staff_y_raw: List[float] = []
    elem_counter = 0

    def _walk(node: ET.Element, ox: float, oy: float) -> None:
        nonlocal elem_counter
        tx, ty = _parse_translate(node.attrib.get("transform", ""))
        cx, cy = ox + tx, oy + ty
        tag = node.tag.split("}")[-1].lower()

        if tag == "use":
            href = (
                node.attrib.get("{http://www.w3.org/1999/xlink}href")
                or node.attrib.get("href")
                or ""
            ).lstrip("#")
            if href in ABC_GLYPH_ID_MAP:
                ux = cx + float(node.attrib.get("x", 0.0))
                uy = cy + float(node.attrib.get("y", 0.0))
                cls_name, smufl = ABC_GLYPH_ID_MAP[href]
                gw = 14.0 if cls_name == "clef" else (9.0 if cls_name in ("note", "accid", "rest") else 6.0)
                gh = 26.0 if cls_name == "clef" else (12.0 if cls_name in ("note", "accid", "rest") else 8.0)
                elem_counter += 1
                boxes.append(
                    SvgBox(
                        cls=cls_name,
                        x=max(0.0, ux - gw * 0.5),
                        y=max(0.0, uy - gh * 0.5),
                        w=gw,
                        h=gh,
                        smufl_code=smufl,
                        elem_id=f"abc_{elem_counter}",
                    )
                )
        elif tag == "path":
            d = node.attrib.get("d", "")
            # abcm2ps / abc2svg staff lines are horizontal M x y h W or M x y L x2 y
            for m in re.finditer(r"M\s*([-+]?\d*\.?\d+)[\s,]+([-+]?\d*\.?\d+)\s*h\s*([-+]?\d*\.?\d+)", d):
                length = abs(float(m.group(3)))
                if length >= pw * 0.35:
                    staff_y_raw.append(cy + float(m.group(2)))
        elif tag == "text":
            txt = "".join(node.itertext()).strip()
            if txt and not txt.startswith("Urtext Procedural"):
                ux = cx + float(node.attrib.get("x", 0.0))
                uy = cy + float(node.attrib.get("y", 0.0))
                cls_name = "dynam" if txt.lower() in SAMPLE_DYNAMICS else "syl"
                w_est = max(12.0, len(txt) * 6.5)
                h_est = 12.0
                elem_counter += 1
                boxes.append(
                    SvgBox(
                        cls=cls_name,
                        x=max(0.0, ux),
                        y=max(0.0, uy - h_est),
                        w=w_est,
                        h=h_est,
                        text=txt,
                        elem_id=f"abc_txt_{elem_counter}",
                    )
                )

        for child in node:
            _walk(child, cx, cy)

    _walk(root, 0.0, 0.0)

    # Group staff line Y positions into 5-line staves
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
                        elem_id=f"abc_staff_{len(staff_lines_svg)}",
                    )
                )

    return (pw, ph), boxes, staff_lines_svg
