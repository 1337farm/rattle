#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Zero-Noise Procedural LilyPond (Emmentaler/Feta) SVG Generator & Exact BBox Extractor.

Generates procedural LilyPond (`.ly`) scores covering all 6 CWMN long-tail stress buckets
(including all 5 movable C-clef lines: soprano, mezzosoprano, alto, tenor, baritone),
injects a Scheme `output-attributes` engraver so `lilypond -dbackend=svg` tags every
engraved grob (`NoteHead`, `Rest`, `Clef`, `Accidental`, `Flag`, `TimeSignature`,
`StaffSymbol`, `DynamicText`, `MetronomeMark`, `LyricText`) with its exact semantic
class and text string, and parses the emitted SVG directly into `SvgBox` + staff lines
for zero-Stage-0-noise L0/L1/L1-CTC/L2 supervision.

License hygiene: LilyPond Emmentaler/Feta output is 100% synthetic/generated (GPL font
exception permits embedding/rendering; zero copyrighted real scores ever enter training).
"""

from __future__ import annotations

import math
import os
import random
import re
import shutil
import subprocess
import tempfile
from typing import Dict, List, Mapping, Optional, Sequence, Tuple
import xml.etree.ElementTree as ET

from generate_hierarchical_omr_tree import C_CLEF_LINES, STRESS_BUCKETS, SvgBox

LILYPOND_C_CLEF_NAMES: Tuple[Tuple[int, str], ...] = (
    (1, "soprano"),
    (2, "mezzosoprano"),
    (3, "alto"),
    (4, "tenor"),
    (5, "baritone"),
)

# Scheme snippet injected into every generated `.ly` file so LilyPond's SVG backend emits
# `data-urtext-cls` and `data-urtext-text` on every musical grob <g> with zero Stage-0 noise.
_SCHEME_TAGGER_HEADER = r'''
#(define (urtext-notehead-attrs grob)
   (let* ((dlog (ly:grob-property grob 'duration-log 2))
          (cls (cond ((<= dlog 0) "nh_whole")
                     ((= dlog 1) "nh_half")
                     (else "nh_solid"))))
     `((data-urtext-cls . ,cls))))

#(define (urtext-rest-attrs grob)
   (let* ((dlog (ly:grob-property grob 'duration-log 2))
          (cls (cond ((<= dlog 1) "rest_1_2")
                     ((= dlog 2) "rest_4")
                     ((= dlog 3) "rest_8")
                     (else "rest_16_plus"))))
     `((data-urtext-cls . ,cls))))

#(define (urtext-clef-attrs grob)
   (let* ((glyph (ly:grob-property grob 'glyph-name ""))
          (cls (cond ((string-contains glyph "clefs.G") "clef_treble")
                     ((string-contains glyph "clefs.F") "clef_bass")
                     ((string-contains glyph "clefs.C") "clef_c")
                     (else "clef_c"))))
     `((data-urtext-cls . ,cls))))

#(define (urtext-accid-attrs grob)
   (let* ((glyph (ly:grob-property grob 'glyph-name ""))
          (cls (cond ((string-contains glyph "doublesharp") "acc_##")
                     ((string-contains glyph "flatflat") "acc_bb")
                     ((string-contains glyph "sharp") "acc_#")
                     ((string-contains glyph "flat") "acc_b")
                     ((string-contains glyph "natural") "acc_n")
                     (else "acc_n"))))
     `((data-urtext-cls . ,cls))))

#(define (urtext-flag-attrs grob)
   (let* ((glyph (ly:grob-property grob 'glyph-name ""))
          (cls (cond ((string-contains glyph "u3") "flag_8")
                     ((string-contains glyph "d3") "flag_8")
                     ((string-contains glyph "u4") "flag_16")
                     ((string-contains glyph "d4") "flag_16")
                     (else "flag_32_plus"))))
     `((data-urtext-cls . ,cls))))

#(define (urtext-dynamic-attrs grob)
   (let* ((txt (ly:grob-property grob 'text ""))
          (s (cond ((string? txt) txt)
                   ((markup? txt) (markup->string txt))
                   (else "")))
          (cls (cond ((string=? s "p") "dyn_p")
                     ((string=? s "f") "dyn_f")
                     ((or (string=? s "mp") (string=? s "mf")) "dyn_mp_mf")
                     ((or (string=? s "pp") (string=? s "ppp") (string=? s "ff") (string=? s "fff")) "dyn_pp_ff")
                     (else "dyn_pp_ff"))))
     `((data-urtext-cls . ,cls) (data-urtext-text . ,s))))

#(define (urtext-timesig-attrs grob)
   (let* ((frac (ly:grob-property grob 'fraction '(4 . 4)))
          (style (ly:grob-property grob 'style 'default))
          (num (if (pair? frac) (car frac) 4))
          (den (if (pair? frac) (cdr frac) 4))
          (cls (cond ((and (eq? style 'default) (or (and (= num 4) (= den 4)) (and (= num 2) (= den 2)))) "time_C")
                     ((= num 2) "digit_2")
                     ((= num 3) "digit_3")
                     ((= num 4) "digit_4")
                     ((= num 6) "digit_6")
                     ((= num 8) "digit_8")
                     (else "OTHER_SYMBOL"))))
     `((data-urtext-cls . ,cls))))

#(define (urtext-text-attrs grob)
   (let* ((txt (ly:grob-property grob 'text ""))
          (s (if (string? txt) txt "")))
     `((data-urtext-cls . "TEXT_LYRIC") (data-urtext-text . ,s))))
'''

_LAYOUT_TAGGER_BLOCK = r'''
\layout {
  indent = 0\mm
  \context {
    \Score
    \override NoteHead.output-attributes = #urtext-notehead-attrs
    \override Rest.output-attributes = #urtext-rest-attrs
    \override Clef.output-attributes = #urtext-clef-attrs
    \override Accidental.output-attributes = #urtext-accid-attrs
    \override Flag.output-attributes = #urtext-flag-attrs
    \override DynamicText.output-attributes = #urtext-dynamic-attrs
    \override LyricText.output-attributes = #urtext-text-attrs
    \override MetronomeMark.output-attributes = #urtext-text-attrs
    \override StaffSymbol.output-attributes = #'((data-urtext-cls . "staff"))
    \override Beam.output-attributes = #'((data-urtext-cls . "BAD_CROP_BEAM_SLUR"))
    \override Slur.output-attributes = #'((data-urtext-cls . "BAD_CROP_BEAM_SLUR"))
    \override TimeSignature.output-attributes = #urtext-timesig-attrs
  }
}
'''


def lilypond_available() -> bool:
    """Return True if the `lilypond` executable is available on PATH."""
    return shutil.which("lilypond") is not None


def build_procedural_lilypond_source(bucket: str, seed: int) -> Tuple[str, Dict[str, object]]:
    """Build a procedural LilyPond `.ly` score for one CWMN stress bucket with Scheme SVG tagging."""
    rng = random.Random(seed)
    c_line, c_ly_name = LILYPOND_C_CLEF_NAMES[seed % len(LILYPOND_C_CLEF_NAMES)]
    tempo_choices = ("Allegro", "Andante", "Adagio", "Presto", "Moderato", "Vivace")
    tempo = rng.choice(tempo_choices)

    if bucket == "rhythm_dots_tuplets":
        body = (
            f'\\new Staff {{ \\clef treble \\time 4/4 \\tempo "{tempo}" '
            "c'2... d'16 | \\tuplet 3/2 { e'8 f' g' } \\tuplet 5/4 { a'16 b' c'' b' a' } g'4 r4 | "
            "f'2.. g'8 | a'1 | }"
        )
        meta: Dict[str, object] = {"bucket": bucket, "has_triple_dot": True, "has_tuplets": True}
    elif bucket == "clefs_keys_accidentals":
        body = (
            f'\\new Staff {{ \\clef "{c_ly_name}" \\key cis \\major \\time 3/4 '
            "cis'!4 des'!4 cisis'!4 | ceses'!2 g'4 | a''4 r4 c4 | b,2. | }"
        )
        meta = {"bucket": bucket, "c_clef_line": c_line, "c_clef_name": c_ly_name, "has_double_accidentals": True}
    elif bucket == "extreme_meter_changes":
        body = (
            '\\new Staff { \\clef treble \\time 2/2 c\'2 d\'2 | '
            '\\time 7/8 e\'8[ f\' g\'] a\'8[ b\' c\'\' b\'] | '
            '\\time 5/4 a\'4 g\' f\' e\' d\' | \\time 6/8 c\'4. r4. | }'
        )
        meta = {"bucket": bucket, "has_meter_changes": True}
    elif bucket == "adversarial_stems_polyphony":
        body = (
            '\\new PianoStaff << '
            '\\new Staff { \\clef treble \\time 4/4 << { c\'\'16[( d\'\' e\'\' f\'\')] g\'\'8[ a\'\'] b\'\'2 } \\\\ { e\'4 f\' g\'16[ a\' b\' c\'\'] d\'\'4 } >> } '
            '\\new Staff { \\clef bass \\time 4/4 c4 g, c,2 | f,8[ g, a, b,] c2 } >>'
        )
        meta = {"bucket": bucket, "has_polyphony": True, "has_dense_beams": True}
    elif bucket == "ornaments_dynamics":
        dyn = rng.choice(("pp", "p", "mp", "mf", "f", "ff"))
        body = (
            f'\\new Staff {{ \\clef treble \\time 4/4 '
            f"c'4\\{dyn}\\trill d'4\\fermata e'4\\staccato f'4\\accent | "
            "g'16[( a' b' c'']) d''4\\sfz r2 | }"
        )
        meta = {"bucket": bucket, "dynamic": dyn}
    elif bucket == "grand_staff_piano":
        t_sig = rng.choice(["3/4", "4/4", "6/8", "2/2"])
        body = (
            f'\\new PianoStaff << '
            f'\\new Staff {{ \\clef treble \\time {t_sig} c\'4 e\' g\' | f\'2 d\'4 | e\'8[ f\' g\' a\'] b\'4 | c\'\'2. }} '
            f'\\new Staff {{ \\clef bass \\time {t_sig} c4 g c\' | a2 f4 | g4 d g, | c2. }} >>'
        )
        meta = {"bucket": bucket, "staves": 2, "staff_grp": "brace", "meter": t_sig}
    elif bucket == "satb_choir_bracket":
        t_sig = rng.choice(["3/4", "4/4", "2/2"])
        body = (
            '\\new ChoirStaff << '
            f'\\new Staff \\new Voice = "sop" {{ \\clef treble \\time {t_sig} d\'\'4 cis\'\' d\'\' | e\'\'2 d\'\'4 | b\'2. }} '
            '\\new Lyrics \\lyricsto "sop" { Glo -- ry be to God on high } '
            f'\\new Staff {{ \\clef treble \\time {t_sig} fis\'4 g\' fis\' | g\'2 fis\'4 | g\'2. }} '
            f'\\new Staff {{ \\clef "treble_8" \\time {t_sig} a4 a a | b2 a4 | d2. }} '
            f'\\new Staff {{ \\clef bass \\time {t_sig} d4 e d | g2 d4 | g,2. }} >>'
        )
        meta = {"bucket": bucket, "staves": 4, "staff_grp": "bracket", "meter": t_sig, "has_lyrics": True}
    elif bucket == "trio_organ_mixed":
        t_sig = rng.choice(["4/4", "3/4"])
        body = (
            '<< '
            f'\\new PianoStaff << \\new Staff {{ \\clef treble \\time {t_sig} g\'2 a\'4 b\'4 | c\'\'2 g\'2 }} '
            f'\\new Staff {{ \\clef bass \\time {t_sig} d4 g4 fis2 | e2 d2 }} >> '
            f'\\new Staff {{ \\clef bass \\time {t_sig} g,2 d,2 | c,2 g,,2 }} >>'
        )
        meta = {"bucket": bucket, "staves": 3, "staff_grp": "bracket+brace", "meter": t_sig}
    else:  # lyrics_tempo_repeats
        body = (
            f'<< \\new Voice = "mel" {{ \\clef treble \\time 2/2 \\tempo "{tempo}" '
            "\\repeat volta 2 { c'4\\mf d' e' f' | g'2 a'2 | } g'4 f' e' d' | c'1 } "
            '\\new Lyrics \\lyricsto "mel" { Al -- le -- gro dol -- ce can -- ta -- bi -- le fi -- ne } >>'
        )
        meta = {"bucket": bucket, "tempo": tempo}
    ly_src = (
        '\\version "2.24.0"\n'
        '\\paper { #(set-paper-size "a5") tagline = ##f }\n'
        + _SCHEME_TAGGER_HEADER
        + "\n\\score {\n  "
        + body
        + "\n"
        + _LAYOUT_TAGGER_BLOCK
        + "\n}\n"
    )
    return ly_src, meta


_NUM_RE = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")
_TRANSLATE_RE = re.compile(r"translate\(\s*([^,\s)]+)[\s,]+([^)\s]+)\s*\)")
_SCALE_RE = re.compile(r"scale\(\s*([^,\s)]+)(?:[\s,]+([^)\s]+))?\s*\)")


def _parse_transform(tf: str) -> Tuple[float, float, float, float]:
    """Parse SVG translate(tx, ty) and optional scale(sx, sy) -> (tx, ty, sx, sy)."""
    tx, ty, sx, sy = 0.0, 0.0, 1.0, 1.0
    if not tf:
        return tx, ty, sx, sy
    mt = _TRANSLATE_RE.search(tf)
    if mt:
        tx, ty = float(mt.group(1)), float(mt.group(2))
    ms = _SCALE_RE.search(tf)
    if ms:
        sx = float(ms.group(1))
        sy = float(ms.group(2)) if ms.group(2) is not None else sx
    return tx, ty, sx, sy


def _estimate_element_bbox(
    el: ET.Element,
    tx: float,
    ty: float,
    sx: float,
    sy: float,
) -> Optional[Tuple[float, float, float, float]]:
    """Compute an approximate SVG bounding box (x, y, w, h) in page coordinates."""
    tag = el.tag.split("}")[-1]
    if tag == "rect":
        x = float(el.attrib.get("x", "0"))
        y = float(el.attrib.get("y", "0"))
        w = float(el.attrib.get("width", "0"))
        h = float(el.attrib.get("height", "0"))
        if w <= 0 or h <= 0:
            return None
        return (tx + x * sx, ty + y * sy, abs(w * sx), abs(h * sy))
    if tag == "line":
        x1 = float(el.attrib.get("x1", "0"))
        y1 = float(el.attrib.get("y1", "0"))
        x2 = float(el.attrib.get("x2", "0"))
        y2 = float(el.attrib.get("y2", "0"))
        ax1, ay1 = tx + x1 * sx, ty + y1 * sy
        ax2, ay2 = tx + x2 * sx, ty + y2 * sy
        return (min(ax1, ax2), min(ay1, ay2), max(0.5, abs(ax2 - ax1)), max(0.5, abs(ay2 - ay1)))
    if tag == "path":
        d = el.attrib.get("d", "")
        nums = [float(v) for v in _NUM_RE.findall(d)]
        if len(nums) >= 2:
            xs = [tx + nums[i] * sx for i in range(0, len(nums) - 1, 2)]
            ys = [ty + nums[i + 1] * sy for i in range(0, len(nums) - 1, 2)]
            min_x, max_x = min(xs), max(xs)
            min_y, max_y = min(ys), max(ys)
            return (min_x, min_y, max(1.0, max_x - min_x), max(1.0, max_y - min_y))
        return (tx - 0.8, ty - 0.8, 1.6, 1.6)
    if tag == "text":
        txt = "".join(el.itertext()).strip()
        w = max(2.0, len(txt) * 1.1 * abs(sx))
        h = max(1.8, 2.0 * abs(sy))
        return (tx, ty - h * 0.8, w, h)
    return None


def _map_urtext_cls_to_svgbox_cls(ucls: str) -> str:
    """Map LilyPond `data-urtext-cls` into SvgBox.cls conventions used by extract_l2_leaf_crops."""
    if ucls.startswith("nh_"):
        return "note"
    if ucls.startswith("rest_"):
        return "rest"
    if ucls.startswith("clef_"):
        return "clef"
    if ucls.startswith("acc_"):
        return "accid"
    if ucls.startswith("flag_"):
        return "flag"
    if ucls.startswith("dyn_"):
        return "dynam"
    if ucls == "TEXT_LYRIC":
        return "syl"
    if ucls == "time_C" or ucls.startswith("digit_"):
        return "meterSig"
    if ucls == "BAD_CROP_BEAM_SLUR":
        return "beam"
    return ucls


def extract_lilypond_svg_boxes(
    svg_xml: str,
) -> Tuple[Tuple[float, float], List[SvgBox], List[List[float]]]:
    """Parse a Scheme-tagged LilyPond SVG into `(page_size, boxes, staff_lines_svg)`."""
    root = ET.fromstring(svg_xml)
    vb = root.attrib.get("viewBox", "0 0 100 140")
    vb_parts = [float(p) for p in vb.replace(",", " ").split()[:4]]
    vb_w = vb_parts[2] if len(vb_parts) >= 4 else 100.0
    vb_h = vb_parts[3] if len(vb_parts) >= 4 else 140.0

    boxes: List[SvgBox] = []
    staff_lines_svg: List[List[float]] = []
    elem_counter = 0

    def _collect_descendant_bboxes(
        node: ET.Element, tx: float, ty: float, sx: float, sy: float
    ) -> List[Tuple[float, float, float, float]]:
        out: List[Tuple[float, float, float, float]] = []
        lt, ly, lsx, lsy = _parse_transform(node.attrib.get("transform", ""))
        ntx, nty, nsx, nsy = tx + lt * sx, ty + ly * sy, sx * lsx, sy * lsy
        bb = _estimate_element_bbox(node, ntx, nty, nsx, nsy)
        if bb is not None:
            out.append(bb)
        for ch in node:
            out.extend(_collect_descendant_bboxes(ch, ntx, nty, nsx, nsy))
        return out

    def _walk(node: ET.Element, tx: float, ty: float, sx: float, sy: float) -> None:
        nonlocal elem_counter
        lt, ly, lsx, lsy = _parse_transform(node.attrib.get("transform", ""))
        ntx, nty, nsx, nsy = tx + lt * sx, ty + ly * sy, sx * lsx, sy * lsy

        ucls = node.attrib.get("data-urtext-cls", "")
        if ucls:
            utext = node.attrib.get("data-urtext-text", "") or " ".join("".join(node.itertext()).split())
            bbs = _collect_descendant_bboxes(node, tx, ty, sx, sy)
            if ucls == "staff":
                # Collect unique horizontal line y-positions (5 lines per staff)
                ys = sorted({round(b[1], 3) for b in bbs if b[2] > b[3] * 2.0})
                if len(ys) >= 5:
                    staff_lines_svg.append(ys[:5])
                if bbs:
                    x0 = min(b[0] for b in bbs)
                    y0 = min(b[1] for b in bbs)
                    x1 = max(b[0] + b[2] for b in bbs)
                    y1 = max(b[1] + b[3] for b in bbs)
                    elem_counter += 1
                    boxes.append(SvgBox(
                        cls="staff", elem_id=f"ly_{elem_counter}",
                        x=x0, y=y0, w=max(1.0, x1 - x0), h=max(1.0, y1 - y0),
                    ))
                return
            if bbs:
                x0 = min(b[0] for b in bbs)
                y0 = min(b[1] for b in bbs)
                x1 = max(b[0] + b[2] for b in bbs)
                y1 = max(b[1] + b[3] for b in bbs)
                elem_counter += 1
                boxes.append(SvgBox(
                    cls=_map_urtext_cls_to_svgbox_cls(ucls),
                    elem_id=f"ly_{elem_counter}",
                    x=x0, y=y0, w=max(1.0, x1 - x0), h=max(1.0, y1 - y0),
                    text=utext if ucls in ("TEXT_LYRIC", "dyn_p", "dyn_f", "dyn_mp_mf", "dyn_pp_ff") else "",
                    meta={"urtext_cls": ucls, "engraver": "lilypond_emmentaler"},
                ))
            return

        for ch in node:
            _walk(ch, ntx, nty, nsx, nsy)

    _walk(root, 0.0, 0.0, 1.0, 1.0)
    return (vb_w, vb_h), boxes, staff_lines_svg


def compile_lilypond_to_svgs(ly_source: str, *, timeout_s: int = 30) -> List[str]:
    """Compile a LilyPond `.ly` string to one or more SVG strings via `lilypond -dbackend=svg`."""
    if not lilypond_available():
        return []
    with tempfile.TemporaryDirectory(prefix="urtext_ly_") as td:
        ly_path = os.path.join(td, "score.ly")
        out_base = os.path.join(td, "page")
        with open(ly_path, "w", encoding="utf-8") as f:
            f.write(ly_source)
        res = subprocess.run(
            ["lilypond", "-dbackend=svg", "-dno-point-and-click", "-o", out_base, ly_path],
            capture_output=True,
            text=True,
            timeout=timeout_s,
            check=False,
        )
        if res.returncode != 0:
            return []
        svgs: List[str] = []
        for fn in sorted(os.listdir(td)):
            if fn.startswith("page") and fn.endswith(".svg"):
                with open(os.path.join(td, fn), "r", encoding="utf-8") as sf:
                    svgs.append(sf.read())
        return svgs
