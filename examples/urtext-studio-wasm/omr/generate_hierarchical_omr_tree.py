#!/usr/bin/env python3
"""Phase 2 Hierarchical Multi-Engraver SVG Tree Factory for Urtext Studio OMR v2.

Generates 100% zero-noise, exact-coordinate hierarchical ground truth AND
rasterized 2-channel tensors for the 2-Cycle Supervised Tree-Routed Partial-Chunk
OMR model:
  - L0 Page Root (256x352): macro containers (systems, staves, text/lyric bands)
  - L1 Mid Tiles (64x64 fixed): music tiles, text/OCR CTC tiles (SCORE_TEXT_VOCAB_192),
    and provable blank/hard-negative tiles
  - L2 Fine Ink Leaves (64x48x2 uint8, 1 sp = 8 px, ch0=ink, ch1=staff_pos):
    exact atomic symbols (unified clef_c with c4_line_index in 1..5, double/triple
    augmentation dots, rapid meters/keys, adversarial stems, and provable
    BAD_CROP_BEAM_SLUR / NONE_DUST_STAFF hard negatives)

License hygiene: strictly PD + CC0 + SIL OFL 1.1 (Bravura, Leipzig, Tinos; optional
Leland/Sebastian/Petaluma via --custom-fonts-dir) + Urtext native 05_glyphs.js.
Zero heuristic Stage-0 labels ever enter this pipeline.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import io
import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor, as_completed
import time
import random
import re
from typing import Dict, List, Mapping, Optional, Sequence, Tuple
import xml.etree.ElementTree as ET
import zipfile

import numpy as np

import math
from omr64m_spec import SCORE_TEXT_VOCAB_192
from tier2a_model import INPUT_H, INPUT_W, TIER2A_CLASSES_64

SCHEMA_VERSION = "hierarchical-omr-tree-v1"
L0_W, L0_H = 256, 352
L1_TILE_SIZE = 64
L2_W, L2_H = INPUT_W, INPUT_H  # 48, 64 (portrait 4:3, 1 sp = 8 px)
CLASS_TO_IDX: Dict[str, int] = {c: i for i, c in enumerate(TIER2A_CLASSES_64)}

BUNDLED_OFL_FONTS: Tuple[str, ...] = ("Bravura", "Leipzig")

C_CLEF_LINES: Tuple[Tuple[int, str], ...] = (
    (1, "soprano"),
    (2, "mezzo"),
    (3, "alto"),
    (4, "tenor"),
    (5, "baritone"),
)

STRESS_BUCKETS: Tuple[str, ...] = (
    "rhythm_dots_tuplets",
    "clefs_keys_accidentals",
    "extreme_meter_changes",
    "adversarial_stems_polyphony",
    "ornaments_dynamics",
    "lyrics_tempo_repeats",
    "grand_staff_piano",
    "satb_choir_bracket",
    "trio_organ_mixed",
)

SAMPLE_SYLLABLES: Tuple[str, ...] = (
    "Al-", "le-", "lu-", "ia", "Ky-", "ri-", "e", "Do-", "mi-", "ne",
    "San-", "ctus", "Glo-", "ri-", "a", "Pa-", "cem", "A-", "men",
)

SAMPLE_TEMPOS: Tuple[str, ...] = (
    "Allegro", "Andante", "Adagio", "Largo", "Presto", "Moderato", "Lento", "Vivace",
    "rubato", "molto espr.", "dolce", "cantabile", "marcato", "legato", "rit.", "accel.",
    "a tempo", "poco cresc.", "decresc.", "dim.", "pizz.", "arco", "D.C.", "D.S.", "Fine", "Coda",
)

SAMPLE_DYNAMICS: Tuple[str, ...] = (
    "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "sfz", "sfp", "fp", "rfz", "sffz",
)

# Canonical SMuFL hex codepoint prefix -> TIER2A_CLASSES label
SMUFL_CODE_TO_TIER2A: Dict[str, str] = {
    "E050": "clef_treble",
    "E052": "clef_treble",
    "E053": "clef_treble",
    "E07A": "clef_treble",
    "E062": "clef_bass",
    "E064": "clef_bass",
    "E07C": "clef_bass",
    "E05C": "clef_c",
    "E07B": "clef_c",
    "E262": "acc_#",
    "E260": "acc_b",
    "E261": "acc_n",
    "E263": "acc_##",
    "E269": "acc_##",
    "E264": "acc_bb",
    "E0A4": "nh_solid",
    "E0A3": "nh_half",
    "E0A2": "nh_whole",
    "E0A0": "nh_whole",
    "E4E3": "rest_1_2",
    "E4E4": "rest_1_2",
    "E4E5": "rest_4",
    "E4E6": "rest_8",
    "E4E7": "rest_16_plus",
    "E4E8": "rest_16_plus",
    "E240": "flag_8",
    "E241": "flag_8",
    "E242": "flag_16",
    "E243": "flag_16",
    "E244": "flag_32_plus",
    "E245": "flag_32_plus",
    "E082": "digit_2",
    "E083": "digit_3",
    "E084": "digit_4",
    "E086": "digit_6",
    "E088": "digit_8",
    "E080": "OTHER_SYMBOL",
    "E081": "OTHER_SYMBOL",
    "E085": "OTHER_SYMBOL",
    "E087": "OTHER_SYMBOL",
    "E089": "OTHER_SYMBOL",
    "E08A": "time_C",
    "E08B": "time_C",
    "E4A0": "artic_accent",
    "E4A1": "artic_accent",
    "E4A2": "artic_stacc",
    "E4A3": "artic_stacc",
    "E4A4": "artic_tenuto",
    "E4A5": "artic_tenuto",
    "E4A6": "artic_staccatissimo",
    "E4A7": "artic_staccatissimo",
    "E4AC": "artic_marcato",
    "E4AD": "artic_marcato",
}


@dataclass(frozen=True)
class SvgBox:
    cls: str
    elem_id: str
    x: float
    y: float
    w: float
    h: float
    text: str = ""
    smufl_code: str = ""
    meta: Mapping[str, object] | None = None

    @property
    def cx(self) -> float:
        return self.x + 0.5 * self.w

    @property
    def cy(self) -> float:
        return self.y + 0.5 * self.h


def build_procedural_stress_mei(bucket: str, seed: int) -> Tuple[str, Dict[str, object]]:
    """Build a valid MEI 5.1 procedural stress-test score targeting one CWMN long-tail bucket."""
    rng = random.Random(seed)
    c_line, c_name = C_CLEF_LINES[seed % len(C_CLEF_LINES)]

    if bucket == "rhythm_dots_tuplets":
        clef_shape, clef_line = "G", 2
        meter_count, meter_unit, key_sig = "4", "4", rng.choice(["0", "2s", "3f"])
        m1 = (
            '<note pname="c" oct="5" dur="4" dots="2"/>'
            '<note pname="d" oct="5" dur="16"/>'
            '<note pname="e" oct="5" dur="2" dots="3"/>'
            '<note pname="f" oct="5" dur="16"/>'
        )
        m2 = (
            '<tuplet num="5" numbase="4">'
            '<beam>'
            '<note pname="g" oct="4" dur="16"/>'
            '<note pname="a" oct="4" dur="16"/>'
            '<note pname="b" oct="4" dur="16"/>'
            '<note pname="c" oct="5" dur="16"/>'
            '<note pname="d" oct="5" dur="16"/>'
            '</beam></tuplet>'
            '<note pname="e" oct="5" dur="8" grace="acc" stem.dir="up"/>'
            '<note pname="d" oct="5" dur="2" dots="1"/>'
        )
        m3 = '<note pname="c" oct="5" dur="breve"/>'
        measures = f'''
            <measure n="1"><staff n="1"><layer n="1">{m1}</layer></staff></measure>
            <measure n="2"><staff n="1"><layer n="1">{m2}</layer></staff></measure>
            <measure n="3"><staff n="1"><layer n="1">{m3}</layer></staff></measure>'''
        meta: Dict[str, object] = {"bucket": bucket, "has_double_dot": True, "has_triple_dot": True, "has_breve": True}

    elif bucket == "clefs_keys_accidentals":
        clef_shape, clef_line = "C", c_line
        meter_count, meter_unit, key_sig = "3", "4", "7s"
        measures = f'''
            <measure n="1"><staff n="1"><layer n="1">
              <note pname="c" oct="4" dur="4" accid="ss"/>
              <note pname="d" oct="4" dur="4" accid="ff"/>
              <note pname="e" oct="4" dur="4" accid="n"/>
            </layer></staff></measure>
            <scoreDef key.sig="7f"/>
            <measure n="2"><staff n="1"><layer n="1">
              <clef shape="C" line="{1 + (c_line % 5)}"/>
              <note pname="f" oct="4" dur="4" accid="s"/>
              <note pname="g" oct="4" dur="4" accid="f"/>
              <note pname="a" oct="4" dur="4" accid="n"/>
            </layer></staff></measure>
            <scoreDef key.sig="0"/>
            <measure n="3"><staff n="1"><layer n="1">
              <clef shape="F" line="4"/>
              <note pname="c" oct="3" dur="2" dots="1"/>
            </layer></staff></measure>'''
        meta = {"bucket": bucket, "c_clef_line": c_line, "c_clef_name": c_name, "has_key_cancellation": True}

    elif bucket == "extreme_meter_changes":
        clef_shape, clef_line = rng.choice([("G", 2), ("F", 4), ("C", c_line)])
        meter_count, meter_unit, key_sig = "5", "8", "1s"
        # Measure 0 = pickup (anacrusis) convention preserved; first full measure = 1
        measures = '''
            <measure n="0" metcon="false"><staff n="1"><layer n="1">
              <note pname="g" oct="4" dur="8"/>
            </layer></staff></measure>
            <measure n="1"><staff n="1"><layer n="1">
              <beam><note pname="a" oct="4" dur="8"/><note pname="b" oct="4" dur="8"/><note pname="c" oct="5" dur="8"/></beam>
              <beam><note pname="d" oct="5" dur="8"/><note pname="e" oct="5" dur="8"/></beam>
            </layer></staff></measure>
            <scoreDef meter.count="7" meter.unit="16"/>
            <measure n="2"><staff n="1"><layer n="1">
              <beam>
                <note pname="f" oct="5" dur="16"/><note pname="e" oct="5" dur="16"/>
                <note pname="d" oct="5" dur="16"/><note pname="c" oct="5" dur="16"/>
              </beam>
              <beam>
                <note pname="b" oct="4" dur="16"/><note pname="a" oct="4" dur="16"/><note pname="g" oct="4" dur="16"/>
              </beam>
            </layer></staff></measure>
            <scoreDef meter.sym="cut"/>
            <measure n="3"><staff n="1"><layer n="1">
              <note pname="c" oct="5" dur="2"/><rest dur="2"/>
            </layer></staff></measure>'''
        meta = {"bucket": bucket, "has_pickup_measure_0": True, "meters": ["5/8", "7/16", "cut"]}

    elif bucket == "adversarial_stems_polyphony":
        clef_shape, clef_line = "G", 2
        meter_count, meter_unit, key_sig = "4", "4", "0"
        measures = '''
            <measure n="1"><staff n="1">
              <layer n="1">
                <note pname="a" oct="5" dur="4" stem.dir="up"/>
                <note pname="c" oct="6" dur="4" stem.dir="up"/>
                <chord dur="4" stem.dir="up"><note pname="d" oct="5"/><note pname="e" oct="5"/></chord>
                <note pname="b" oct="5" dur="4" stem.dir="up"/>
              </layer>
              <layer n="2">
                <note pname="c" oct="4" dur="4" stem.dir="down"/>
                <note pname="a" oct="3" dur="4" stem.dir="down"/>
                <note pname="b" oct="3" dur="2" stem.dir="down"/>
              </layer>
            </staff></measure>'''
        meta = {"bucket": bucket, "adversarial_stems": True, "has_2nd_cluster": True, "voices": 2}

    elif bucket == "ornaments_dynamics":
        clef_shape, clef_line = "G", 2
        meter_count, meter_unit, key_sig = "4", "4", "1f"
        dyn1, dyn2 = rng.sample(SAMPLE_DYNAMICS, 2)
        niente_attr = ' niente="true"' if (seed % 4 == 0) else ""
        measures = f'''
            <measure n="1"><staff n="1"><layer n="1">
              <note xml:id="n1" pname="d" oct="5" dur="4" artic="stacc"/>
              <note xml:id="n2" pname="e" oct="5" dur="4" artic="acc"/>
              <note xml:id="n3" pname="f" oct="5" dur="4" artic="ten"/>
              <note xml:id="n4" pname="g" oct="5" dur="4" fermata="above"/>
            </layer></staff>
            <dynam staff="1" tstamp="1">{dyn1}</dynam>
            <hairpin staff="1" tstamp="1" tstamp2="0m+2.8" form="cres"{niente_attr}/>
            <trill staff="1" startid="#n2"/>
            <dynam staff="1" tstamp="3">{dyn2}</dynam>
            <hairpin staff="1" tstamp="3" tstamp2="0m+4.8" form="dim"/>
            </measure>'''
        meta = {
            "bucket": bucket,
            "dynamics": [dyn1, dyn2],
            "hairpins": ["cres", "dim"],
            "has_hairpins": True,
            "has_niente_hairpin": bool(niente_attr),
            "has_trill_fermata": True,
        }

    else:  # lyrics_tempo_repeats
        clef_shape, clef_line = "C", c_line
        meter_count, meter_unit, key_sig = "4", "4", "2f"
        tempo = rng.choice(SAMPLE_TEMPOS)
        syls = [rng.choice(SAMPLE_SYLLABLES) for _ in range(4)]
        measures = f'''
            <measure n="1" left="rptstart" right="rptend"><staff n="1"><layer n="1">
              <note pname="c" oct="4" dur="4"><verse n="1"><syl>{syls[0]}</syl></verse></note>
              <note pname="d" oct="4" dur="4"><verse n="1"><syl>{syls[1]}</syl></verse></note>
              <note pname="e" oct="4" dur="4"><verse n="1"><syl>{syls[2]}</syl></verse></note>
              <note pname="f" oct="4" dur="4"><verse n="1"><syl>{syls[3]}</syl></verse></note>
            </layer></staff>
            <tempo staff="1" tstamp="1">{tempo}</tempo>
            </measure>'''
        meta = {"bucket": bucket, "tempo": tempo, "syllables": syls, "c_clef_line": c_line}

    staff_grp_xml = f'<staffGrp><staffDef n="1" lines="5" clef.shape="{clef_shape}" clef.line="{clef_line}"/></staffGrp>'

    if bucket == "grand_staff_piano":
        meter_count, meter_unit = rng.choice([("4", "4"), ("3", "4"), ("6", "8"), ("2", "2")])
        key_sig = rng.choice(["0", "1s", "2s", "3s", "1f", "2f", "3f"])
        dyn = rng.choice(SAMPLE_DYNAMICS)
        staff_grp_xml = (
            '<staffGrp symbol="brace" bar.thru="true">'
            '<staffDef n="1" lines="5" clef.shape="G" clef.line="2"/>'
            '<staffDef n="2" lines="5" clef.shape="F" clef.line="4"/>'
            '</staffGrp>'
        )
        m_blocks = []
        if seed % 2 == 0:
            m_blocks.append(
                '<measure n="0" metcon="false">'
                '<staff n="1"><layer n="1"><note pname="g" oct="4" dur="4"/></layer></staff>'
                '<staff n="2"><layer n="1"><note pname="c" oct="3" dur="4"/></layer></staff>'
                '</measure>'
            )
        for m_num in range(1, 5):
            m_blocks.append(
                f'<measure n="{m_num}">'
                '<staff n="1"><layer n="1">'
                '<note pname="c" oct="5" dur="4"/><note pname="e" oct="5" dur="4" accid="n"/>'
                '<beam><note pname="g" oct="5" dur="8"/><note pname="f" oct="5" dur="8"/></beam>'
                '<note pname="d" oct="5" dur="4"/>'
                '</layer></staff>'
                '<staff n="2"><layer n="1">'
                '<chord dur="2"><note pname="c" oct="3"/><note pname="g" oct="3"/></chord>'
                '<note pname="b" oct="2" dur="4"/><note pname="g" oct="2" dur="4"/>'
                '</layer></staff>'
                f'<dynam staff="1" place="below" tstamp="1">{dyn}</dynam>'
                '</measure>'
            )
        measures = "".join(m_blocks)
        meta = {
            "bucket": bucket, "staves": 2, "staff_grp": "brace", "bar_thru": True,
            "meter": f"{meter_count}/{meter_unit}", "key_sig": key_sig, "has_pickup_measure_0": (seed % 2 == 0),
        }

    elif bucket == "satb_choir_bracket":
        meter_count, meter_unit = rng.choice([("3", "4"), ("4", "4"), ("6", "8"), ("2", "2")])
        key_sig = rng.choice(["0", "1s", "2s", "1f", "2f", "3f", "4s"])
        tenor_clef_xml = '<staffDef n="3" lines="5" clef.shape="G" clef.line="2" clef.dis="8" clef.dis.place="below"/>' if (seed % 2 == 0) else '<staffDef n="3" lines="5" clef.shape="C" clef.line="4"/>'
        staff_grp_xml = (
            '<staffGrp symbol="bracket" bar.thru="true">'
            '<staffDef n="1" lines="5" clef.shape="G" clef.line="2"/>'
            '<staffDef n="2" lines="5" clef.shape="G" clef.line="2"/>'
            f'{tenor_clef_xml}'
            '<staffDef n="4" lines="5" clef.shape="F" clef.line="4"/>'
            '</staffGrp>'
        )
        m_blocks = []
        if seed % 3 == 0:
            s0 = rng.choice(SAMPLE_SYLLABLES)
            m_blocks.append(
                '<measure n="0" metcon="false">'
                f'<staff n="1"><layer n="1"><note pname="d" oct="5" dur="4"><verse n="1"><syl>{s0}</syl></verse></note></layer></staff>'
                f'<staff n="2"><layer n="1"><note pname="a" oct="4" dur="4"><verse n="1"><syl>{s0}</syl></verse></note></layer></staff>'
                f'<staff n="3"><layer n="1"><note pname="f" oct="4" dur="4"><verse n="1"><syl>{s0}</syl></verse></note></layer></staff>'
                f'<staff n="4"><layer n="1"><note pname="d" oct="3" dur="4"><verse n="1"><syl>{s0}</syl></verse></note></layer></staff>'
                '</measure>'
            )
        for m_num in range(1, 5):
            syls = [rng.choice(SAMPLE_SYLLABLES) for _ in range(3)]
            m_blocks.append(
                f'<measure n="{m_num}">'
                f'<staff n="1"><layer n="1"><note pname="f" oct="5" dur="4"><verse n="1"><syl>{syls[0]}</syl></verse></note><note pname="e" oct="5" dur="4"><verse n="1"><syl>{syls[1]}</syl></verse></note><note pname="d" oct="5" dur="4"><verse n="1"><syl>{syls[2]}</syl></verse></note></layer></staff>'
                f'<staff n="2"><layer n="1"><note pname="a" oct="4" dur="4"><verse n="1"><syl>{syls[0]}</syl></verse></note><note pname="g" oct="4" dur="4"><verse n="1"><syl>{syls[1]}</syl></verse></note><note pname="f" oct="4" dur="4"><verse n="1"><syl>{syls[2]}</syl></verse></note></layer></staff>'
                f'<staff n="3"><layer n="1"><note pname="d" oct="4" dur="4"><verse n="1"><syl>{syls[0]}</syl></verse></note><note pname="c" oct="4" dur="4"><verse n="1"><syl>{syls[1]}</syl></verse></note><note pname="a" oct="3" dur="4"><verse n="1"><syl>{syls[2]}</syl></verse></note></layer></staff>'
                f'<staff n="4"><layer n="1"><note pname="d" oct="3" dur="4"><verse n="1"><syl>{syls[0]}</syl></verse></note><note pname="a" oct="2" dur="4"><verse n="1"><syl>{syls[1]}</syl></verse></note><note pname="d" oct="3" dur="4"><verse n="1"><syl>{syls[2]}</syl></verse></note></layer></staff>'
                '</measure>'
            )
        measures = "".join(m_blocks)
        meta = {
            "bucket": bucket, "staves": 4, "staff_grp": "bracket", "bar_thru": True,
            "meter": f"{meter_count}/{meter_unit}", "key_sig": key_sig, "has_lyrics": True,
            "has_pickup_measure_0": (seed % 3 == 0),
        }

    elif bucket == "trio_organ_mixed":
        meter_count, meter_unit = rng.choice([("4", "4"), ("3", "4"), ("5", "4")])
        key_sig = rng.choice(["0", "1s", "2f", "3s", "4f"])
        staff_grp_xml = (
            '<staffGrp symbol="bracket" bar.thru="true">'
            '<staffGrp symbol="brace" bar.thru="true">'
            '<staffDef n="1" lines="5" clef.shape="G" clef.line="2"/>'
            '<staffDef n="2" lines="5" clef.shape="F" clef.line="4"/>'
            '</staffGrp>'
            '<staffDef n="3" lines="5" clef.shape="F" clef.line="4"/>'
            '</staffGrp>'
        )
        m_blocks = []
        for m_num in range(1, 5):
            m_blocks.append(
                f'<measure n="{m_num}">'
                '<staff n="1"><layer n="1"><note pname="g" oct="4" dur="2"/><note pname="a" oct="4" dur="4"/><note pname="b" oct="4" dur="4"/></layer></staff>'
                '<staff n="2"><layer n="1"><note pname="d" oct="3" dur="4"/><note pname="g" oct="3" dur="4"/><note pname="f" oct="3" dur="2"/></layer></staff>'
                '<staff n="3"><layer n="1"><note pname="g" oct="2" dur="2"/><note pname="d" oct="2" dur="2"/></layer></staff>'
                '</measure>'
            )
        measures = "".join(m_blocks)
        meta = {
            "bucket": bucket, "staves": 3, "staff_grp": "bracket+brace", "bar_thru": True,
            "meter": f"{meter_count}/{meter_unit}", "key_sig": key_sig,
        }

    mei = f'''<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">
  <meiHead><fileDesc><titleStmt><title>Stress {bucket} #{seed}</title></titleStmt></fileDesc></meiHead>
  <music><body><mdiv><score>
    <scoreDef meter.count="{meter_count}" meter.unit="{meter_unit}" key.sig="{key_sig}">
      {staff_grp_xml}
    </scoreDef>
    <section>{measures}</section>
  </score></mdiv></body></music>
</mei>'''
    return mei, meta


def _parse_definition_viewbox(svg_xml: str) -> Tuple[float, float, Tuple[float, float]]:
    """Return (vb_w, vb_h, (margin_tx, margin_ty)) for Verovio's definition-scale coordinate space."""
    m_inner = re.search(r'<svg\s+class="definition-scale"[^>]*viewBox="([^"]+)"', svg_xml)
    if m_inner:
        parts = [float(v) for v in m_inner.group(1).split()]
        vb_w, vb_h = parts[2], parts[3]
    else:
        vb_w, vb_h = 14000.0, 18000.0
    m_tx = re.search(r'class="page-margin"\s+transform="translate\(([^,]+),\s*([^)]+)\)"', svg_xml)
    tx, ty = (float(m_tx.group(1)), float(m_tx.group(2))) if m_tx else (0.0, 0.0)
    return vb_w, vb_h, (tx, ty)


def extract_svg_boxes(svg_xml: str) -> Tuple[Tuple[float, float], List[SvgBox], List[List[float]]]:
    """Parse Verovio ``svgBoundingBoxes=True`` SVG into exact boxes + staff line Y coords.

    All returned boxes and staff line Y coordinates are shifted into the root
    ``definition-scale`` coordinate frame ``[0..vb_w] x [0..vb_h]`` so they map
    linearly onto rasterized pixel coordinates.
    """
    vb_w, vb_h, (tx, ty) = _parse_definition_viewbox(svg_xml)
    root = ET.fromstring(svg_xml)

    text_by_id: Dict[str, str] = {}
    smufl_by_id: Dict[str, str] = {}
    staff_lines_svg: List[List[float]] = []

    for el in root.iter():
        eid = el.attrib.get("id", "")
        cls = el.attrib.get("class", "")
        if eid and any(k in cls for k in ("syl", "tempo", "dynam", "dir", "text")):
            txt = " ".join("".join(el.itertext()).split())
            if txt:
                text_by_id[eid] = txt
        if eid and any(k in cls for k in ("clef", "note", "rest", "accid", "flag", "meterSig")):
            for desc in el.iter():
                if desc.tag.endswith("use"):
                    href = desc.attrib.get("{http://www.w3.org/1999/xlink}href") or desc.attrib.get("href", "")
                    if href.startswith("#") and "-" in href:
                        smufl_by_id.setdefault(eid, href[1:].split("-", 1)[0])
                        break
        if cls == "staff":
            ys: List[float] = []
            for ch in el:
                if ch.tag.endswith("path"):
                    d = ch.attrib.get("d", "")
                    m = re.match(r"M[\d.\-]+\s+([\d.\-]+)\s+L[\d.\-]+\s+([\d.\-]+)", d)
                    if m and abs(float(m.group(1)) - float(m.group(2))) < 1e-3:
                        ys.append(float(m.group(1)) + ty)
            if len(ys) == 5:
                staff_lines_svg.append(sorted(ys))

    boxes: List[SvgBox] = []
    interesting = frozenset({
        "system", "staff", "measure", "clef", "keySig", "meterSig",
        "note", "rest", "dots", "accid", "flag", "stem", "beam", "barLine",
        "syl", "verse", "tempo", "dynam", "hairpin", "trill", "fermata", "artic",
    })
    for el in root.iter():
        cls_attr = el.attrib.get("class", "")
        if "bounding-box" not in cls_attr:
            continue
        primary_cls = cls_attr.split()[0]
        if primary_cls not in interesting:
            continue
        rect = None
        for child in el:
            if child.tag.endswith("rect"):
                rect = child
                break
        if rect is None:
            continue
        w = float(rect.attrib.get("width", "0"))
        h = float(rect.attrib.get("height", "0"))
        if w <= 0 or h <= 0:
            continue
        x = float(rect.attrib.get("x", "0")) + tx
        y = float(rect.attrib.get("y", "0")) + ty
        raw_id = el.attrib.get("id", "")
        orig_id = raw_id[5:] if raw_id.startswith("bbox-") else raw_id
        boxes.append(SvgBox(
            cls=primary_cls,
            elem_id=orig_id,
            x=x, y=y, w=w, h=h,
            text=text_by_id.get(orig_id, ""),
            smufl_code=smufl_by_id.get(orig_id, ""),
        ))
    return (vb_w, vb_h), boxes, staff_lines_svg


def rasterize_verovio_svg(svg_xml: str, *, page_w_px: int = 1050, page_h_px: int = 1350) -> np.ndarray:
    """Flatten Verovio's nested definition-scale SVG and rasterize cleanly (~90ms/page)."""
    import pypdfium2
    import weasyprint

    # WeasyPrint renders 1px = 0.75pt -> scale CSS px so PDFium scale=1.0 lands on exact page_w_px x page_h_px
    css_w = round(page_w_px * 4.0 / 3.0, 2)
    css_h = round(page_h_px * 4.0 / 3.0, 2)
    m_inner = re.search(r'<svg\s+class="definition-scale"[^>]*viewBox="([^"]+)"[^>]*>', svg_xml)
    if m_inner:
        # Verovio nested definition-scale SVG: replace outer <svg> with promoted viewBox + explicit CSS dimensions
        inner_vb = m_inner.group(1)
        flat = re.sub(
            r'<svg\b[^>]*>',
            f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{inner_vb}" width="{css_w}" height="{css_h}">',
            svg_xml,
            count=1,
        )
        flat = re.sub(
            r'<svg\s+class="definition-scale"[^>]*>',
            '<g class="definition-scale" fill="#000000" stroke="#000000" color="#000000">',
            flat,
            count=1,
        )
        # Drop placeholder milestone dots & Verovio <style> rules that break WeasyPrint SVG painting
        flat = re.sub(r'<g[^>]*class="[^"]*placeholder[^"]*"[^>]*>.*?</g>', '', flat, flags=re.S)
        flat = re.sub(r'<style[^>]*>.*?</style>', '', flat, flags=re.S)
        idx = flat.rfind("</svg>")
        idx2 = flat.rfind("</svg>", 0, idx)
        if idx2 != -1:
            flat = flat[:idx2] + "</g>" + flat[idx2 + 6:]
    else:
        # Non-Verovio SVG (LilyPond, ABC, VexFlow, MuseScore): preserve real native viewBox!
        flat = svg_xml
        if not re.search(r'<svg\b[^>]*viewBox=', flat):
            wm = re.search(r'<svg\b[^>]*width="([0-9.]+)', flat)
            hm = re.search(r'<svg\b[^>]*height="([0-9.]+)', flat)
            vw = wm.group(1) if wm else "1000"
            vh = hm.group(1) if hm else "1400"
            flat = re.sub(r'<svg\b', f'<svg viewBox="0 0 {vw} {vh}"', flat, count=1)
    flat = flat.replace("currentColor", "#000000")


    html = (
        f'<!doctype html><html><head><style>'
        f'@page{{size:{css_w}px {css_h}px;margin:0;}}'
        f'body{{margin:0;background:#fff;}}'
        f'svg{{display:block;width:{css_w}px;height:{css_h}px;}}'
        f'</style></head><body>{flat}</body></html>'
    )
    pdf_bytes = weasyprint.HTML(string=html).write_pdf()
    pdf = pypdfium2.PdfDocument(pdf_bytes)
    pil_img = pdf[0].render(scale=1.0).to_pil().convert("L")
    if pil_img.size != (page_w_px, page_h_px):
        pil_img = pil_img.resize((page_w_px, page_h_px))
    return np.asarray(pil_img, dtype=np.uint8)


def composite_paper_and_degrade(
    gray_page: np.ndarray,
    rng: random.Random,
    *,
    paper_bank: Optional[Sequence[np.ndarray]] = None,
) -> Tuple[np.ndarray, str]:
    """Composite clean engraved page onto unlabeled IMSLP paper texture + realistic scan degradation."""
    import cv2
    from PIL import Image

    out = gray_page.astype(np.float32)
    h, w = out.shape

    # Multiply-blend unlabeled real IMSLP paper patch if available, else subtle procedural paper grain
    if paper_bank:
        tex = rng.choice(paper_bank)
        if tex.shape != (h, w):
            tex = cv2.resize(tex, (w, h), interpolation=cv2.INTER_LINEAR)
        out = out * (tex.astype(np.float32) / 255.0)
    else:
        np_rng = np.random.default_rng(rng.randint(0, 2**31 - 1))
        grain = np_rng.normal(246.0, 4.5, size=(h, w)).clip(215, 255).astype(np.float32)
        out = out * (grain / 255.0)

    tag = rng.choice([
        "clean",
        "blurry",
        "ink_spread_fade",
        "lighting_bleed",
        "low_res_jpeg",
        "handwritten_ink",
        "vintage_plate",
        "reverse_bleed_through",
        "uneven_lamp_vignette",
        "photocopy_high_contrast",
        "compound_aged_phone",
    ])
    img_u8 = np.clip(out, 0, 255).astype(np.uint8)

    if tag == "blurry":
        img_u8 = cv2.GaussianBlur(img_u8, (3, 3), sigmaX=rng.uniform(0.5, 1.1))
    elif tag == "ink_spread_fade":
        k = np.ones((2, 2), dtype=np.uint8)
        img_u8 = cv2.erode(img_u8, k, iterations=1) if rng.random() < 0.5 else cv2.dilate(img_u8, k, iterations=1)
    elif tag == "lighting_bleed":
        xs = np.linspace(rng.uniform(0.84, 0.96), rng.uniform(0.92, 1.0), w, dtype=np.float32)
        img_u8 = np.clip(img_u8.astype(np.float32) * xs[None, :], 0, 255).astype(np.uint8)
    elif tag == "low_res_jpeg":
        buf = io.BytesIO()
        Image.fromarray(img_u8).save(buf, format="JPEG", quality=rng.randint(35, 65))
        buf.seek(0)
        img_u8 = np.asarray(Image.open(buf).convert("L"), dtype=np.uint8)
    elif tag == "handwritten_ink":
        # Organic hand-drawn stroke wobble + anisotropic fountain-pen nib variance
        np_rng = np.random.default_rng(rng.randint(0, 2**31 - 1))
        grid_h, grid_w = max(8, h // 48), max(8, w // 48)
        dx_low = np_rng.uniform(-1.35, 1.35, size=(grid_h, grid_w)).astype(np.float32)
        dy_low = np_rng.uniform(-1.15, 1.15, size=(grid_h, grid_w)).astype(np.float32)
        dx = cv2.resize(dx_low, (w, h), interpolation=cv2.INTER_CUBIC)
        dy = cv2.resize(dy_low, (w, h), interpolation=cv2.INTER_CUBIC)
        mx, my = np.meshgrid(np.arange(w, dtype=np.float32), np.arange(h, dtype=np.float32))
        img_u8 = cv2.remap(img_u8, mx + dx, my + dy, interpolation=cv2.INTER_LINEAR, borderValue=248)
        # Diagonal nib stroke weight (simulating chisel/fountain pen)
        nib = np.array([[0, 1, 1], [1, 1, 0], [1, 0, 0]], dtype=np.uint8)
        if rng.random() < 0.65:
            img_u8 = cv2.erode(img_u8, nib, iterations=1)
        img_u8 = cv2.GaussianBlur(img_u8, (3, 3), sigmaX=rng.uniform(0.35, 0.7))
    elif tag == "vintage_plate":
        # 19th-century engraved plate: spine shadow gradient, foxing speckles, slight ink bleed
        np_rng = np.random.default_rng(rng.randint(0, 2**31 - 1))
        # Subtle book-spine vertical shading on left or right edge
        x_norm = np.linspace(0.0, 1.0, w, dtype=np.float32)
        if rng.random() < 0.5:
            spine = 0.78 + 0.22 * np.clip(x_norm / 0.25, 0.0, 1.0)
        else:
            spine = 0.78 + 0.22 * np.clip((1.0 - x_norm) / 0.25, 0.0, 1.0)
        aged = img_u8.astype(np.float32) * spine[None, :] * rng.uniform(0.90, 0.97)
        # Foxing speckles (sparse brownish/gray dots on aged paper)
        n_specks = max(20, (h * w) // 12000)
        sy_idx = np_rng.integers(0, h, size=n_specks)
        sx_idx = np_rng.integers(0, w, size=n_specks)
        aged[sy_idx, sx_idx] = np.minimum(aged[sy_idx, sx_idx], np_rng.uniform(110.0, 185.0, size=n_specks))
        img_u8 = np.clip(aged, 0, 255).astype(np.uint8)
        k = np.ones((2, 2), dtype=np.uint8)
        img_u8 = cv2.erode(img_u8, k, iterations=1)
        img_u8 = cv2.GaussianBlur(img_u8, (3, 3), sigmaX=rng.uniform(0.4, 0.85))
    elif tag == "reverse_bleed_through":
        # Faint horizontally-flipped ghosting from ink on the reverse side of thin paper
        ghost = cv2.flip(img_u8, 1)
        shift_x = rng.randint(-12, 12)
        shift_y = rng.randint(-10, 10)
        M = np.float32([[1, 0, shift_x], [0, 1, shift_y]])
        ghost = cv2.warpAffine(ghost, M, (w, h), borderValue=255)
        alpha = rng.uniform(0.06, 0.14)
        blended = img_u8.astype(np.float32) * (1.0 - alpha) + ghost.astype(np.float32) * alpha
        img_u8 = np.clip(blended, 0, 255).astype(np.uint8)
    elif tag == "uneven_lamp_vignette":
        # Radial phone-camera lighting falloff + directional lamp glare/shadow
        yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
        cx_l = rng.uniform(0.2, 0.8) * w
        cy_l = rng.uniform(0.2, 0.8) * h
        dist2 = ((xx - cx_l) / max(1.0, w)) ** 2 + ((yy - cy_l) / max(1.0, h)) ** 2
        illum = np.clip(1.04 - rng.uniform(0.28, 0.52) * dist2, 0.55, 1.04)
        img_u8 = np.clip(img_u8.astype(np.float32) * illum, 0, 255).astype(np.uint8)
    elif tag == "photocopy_high_contrast":
        # Crushed xerox photocopy: broken thin staff lines + sparse salt-and-pepper toner dust
        np_rng = np.random.default_rng(rng.randint(0, 2**31 - 1))
        thr = rng.randint(155, 205)
        img_u8 = np.where(img_u8 < thr, rng.randint(8, 32), rng.randint(238, 255)).astype(np.uint8)
        n_dust = max(40, (h * w) // 8000)
        dy_i = np_rng.integers(0, h, size=n_dust)
        dx_i = np_rng.integers(0, w, size=n_dust)
        img_u8[dy_i, dx_i] = np_rng.integers(10, 80, size=n_dust, dtype=np.uint8)
    elif tag == "compound_aged_phone":
        # Stacked real-world phone capture of an old score: bleed + vignette + blur + JPEG
        ghost = cv2.flip(img_u8, 1)
        blended = img_u8.astype(np.float32) * 0.92 + ghost.astype(np.float32) * 0.08
        yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
        dist2 = ((xx - 0.5 * w) / max(1.0, w)) ** 2 + ((yy - 0.45 * h) / max(1.0, h)) ** 2
        illum = np.clip(1.02 - 0.35 * dist2, 0.65, 1.02)
        tmp_u8 = np.clip(blended * illum, 0, 255).astype(np.uint8)
        tmp_u8 = cv2.GaussianBlur(tmp_u8, (3, 3), sigmaX=rng.uniform(0.4, 0.9))
        buf = io.BytesIO()
        Image.fromarray(tmp_u8).save(buf, format="JPEG", quality=rng.randint(42, 72))
        buf.seek(0)
        img_u8 = np.asarray(Image.open(buf).convert("L"), dtype=np.uint8)

    return img_u8, tag


def extract_l2_leaf_crops(
    gray_page: np.ndarray,
    page_size_svg: Tuple[float, float],
    boxes: Sequence[SvgBox],
    staff_lines_svg: Sequence[Sequence[float]],
    rng: random.Random,
    *,
    use_wasm_crop: Optional[bool] = None,
) -> Tuple[np.ndarray, np.ndarray]:
    """Extract exact 64x48x2 (ch0=inverted ink, ch1=staff_pos) L2 leaf tensors + provable hard negatives."""
    import cv2

    ph, pw = gray_page.shape
    vb_w, vb_h = max(1.0, page_size_svg[0]), max(1.0, page_size_svg[1])
    sx, sy = pw / vb_w, ph / vb_h

    # Convert staff lines to pixel Y coordinates
    staff_lines_px: List[List[float]] = [[y * sy for y in sl] for sl in staff_lines_svg]
    default_sp = 10.0
    if staff_lines_px:
        default_sp = max(4.0, (staff_lines_px[0][-1] - staff_lines_px[0][0]) / 4.0)

    def _nearest_staff(cy_px: float) -> Tuple[List[float], float]:
        if not staff_lines_px:
            return [cy_px - 2 * default_sp + i * default_sp for i in range(5)], default_sp
        best = min(staff_lines_px, key=lambda sl: abs(0.5 * (sl[0] + sl[-1]) - cy_px))
        sp = max(4.0, (best[-1] - best[0]) / 4.0)
        return best, sp

    _use_wasm = (os.environ.get("OMR_USE_WASM_CROP") == "1") if use_wasm_crop is None else bool(use_wasm_crop)

    def _crop_64x48x2(cx_px: float, cy_px: float, jitter_sp: float = 0.2) -> np.ndarray:
        sl, sp = _nearest_staff(cy_px)
        jx = rng.uniform(-jitter_sp, jitter_sp) * sp
        jy = rng.uniform(-jitter_sp, jitter_sp) * sp
        cx, cy = cx_px + jx, cy_px + jy
        if _use_wasm:
            raw = extract_crops_via_wasm_batch(
                gray_page,
                [{"cx": float(cx), "cy": float(cy), "sp": float(sp), "staff_y": [float(y) for y in sl]}],
            )[0]
            ch0, ch1 = apply_training_crop_augmentation(raw[:, :, 0].copy(), raw[:, :, 1].copy(), rng)
            return np.stack([ch0, ch1], axis=-1)
        # Canonical 64x48 at 1 sp = 8 px -> 8.0 sp tall x 6.0 sp wide
        half_h = 4.0 * sp
        half_w = 3.0 * sp
        x0, x1 = int(round(cx - half_w)), int(round(cx + half_w))
        y0, y1 = int(round(cy - half_h)), int(round(cy + half_h))
        patch = np.full((max(1, y1 - y0), max(1, x1 - x0)), 255, dtype=np.uint8)
        sx0, sx1 = max(0, x0), min(pw, x1)
        sy0, sy1 = max(0, y0), min(ph, y1)
        if sx1 > sx0 and sy1 > sy0:
            patch[sy0 - y0:sy1 - y0, sx0 - x0:sx1 - x0] = gray_page[sy0:sy1, sx0:sx1]
        ch0 = 255 - cv2.resize(patch, (L2_W, L2_H), interpolation=cv2.INTER_AREA)

        # Channel 1: exact staff-line proximity map (255 on staff lines, 0 elsewhere)
        ch1 = np.zeros((L2_H, L2_W), dtype=np.uint8)
        for ly in sl:
            ry = int(round((ly - y0) / max(1e-6, (y1 - y0)) * L2_H))
            if 0 <= ry < L2_H:
                ch1[ry, :] = 255
                if ry + 1 < L2_H:
                    ch1[ry + 1, :] = 128
        ch0, ch1 = apply_training_crop_augmentation(ch0, ch1, rng)
        return np.stack([ch0, ch1], axis=-1)

    crops: List[np.ndarray] = []
    labels: List[int] = []

    for b in boxes:
        cx_px, cy_px = b.cx * sx, b.cy * sy
        cname: Optional[str] = None
        if b.meta and isinstance(b.meta, Mapping) and "urtext_cls" in b.meta:
            cname = str(b.meta["urtext_cls"])
        elif b.smufl_code and b.smufl_code in SMUFL_CODE_TO_TIER2A:
            cname = SMUFL_CODE_TO_TIER2A[b.smufl_code]
        elif b.cls == "dynam":
            dtxt = (b.text or "").strip().lower()
            if dtxt == "p":
                cname = "dyn_p"
            elif dtxt == "f":
                cname = "dyn_f"
            elif dtxt in ("mp", "mf"):
                cname = "dyn_mp_mf"
            elif dtxt in ("pp", "ppp", "pppp"):
                cname = "dyn_pp_ppp"
            elif dtxt in ("ff", "fff", "ffff"):
                cname = "dyn_ff_fff"
            elif dtxt in ("sfz", "sfp", "fp", "rfz", "sffz", "fz", "sf"):
                cname = "dyn_sfz_fp"
            elif any(tok in dtxt for tok in ("cresc", "decresc", "dim")):
                cname = "cresc_dim_word"
            else:
                cname = "dyn_pp_ff"
        elif b.cls == "hairpin":
            htxt = f"{b.text or ''} {b.elem_id or ''}".strip().lower()
            if "niente" in htxt:
                cname = "hairpin_niente"
            elif "dim" in htxt or "decresc" in htxt:
                cname = "hairpin_dim"
            else:
                cname = "hairpin_cres"
        elif b.cls == "artic":
            atxt = f"{b.text or ''} {b.elem_id or ''}".strip().lower()
            if "staccatissimo" in atxt:
                cname = "artic_staccatissimo"
            elif "stacc" in atxt:
                cname = "artic_stacc"
            elif "marc" in atxt:
                cname = "artic_marcato"
            elif "ten" in atxt:
                cname = "artic_tenuto"
            elif "acc" in atxt:
                cname = "artic_accent"
            else:
                cname = "OTHER_SYMBOL"
        elif b.cls in ("trill", "fermata", "dots"):
            cname = "OTHER_SYMBOL"
        elif b.cls in ("syl", "tempo"):
            cname = "TEXT_LYRIC"
        elif b.cls == "beam":
            cname = "beam_group"
        elif b.cls in ("slur", "tie"):
            cname = "slur_tie_span"
        if cname and cname in CLASS_TO_IDX:
            crops.append(_crop_64x48x2(cx_px, cy_px))
            labels.append(CLASS_TO_IDX[cname])

    # Add provable NONE_DUST_STAFF negatives guarded against box overlap + ink density
    sym_px_boxes = [
        (b.x * sx, b.y * sy, (b.x + b.w) * sx, (b.y + b.h) * sy)
        for b in boxes
        if b.cls not in ("system", "staff", "measure")
    ]
    target_neg = max(2, len(crops) // 6)
    added_neg = 0
    for _ in range(target_neg * 10):
        if added_neg >= target_neg:
            break
        nx = rng.uniform(0.06, 0.94) * pw
        ny = rng.uniform(0.08, 0.94) * ph
        pad_x, pad_y = 3.0 * default_sp, 4.0 * default_sp
        overlaps = any(
            not (nx + pad_x < bx0 or nx - pad_x > bx1 or ny + pad_y < by0 or ny - pad_y > by1)
            for (bx0, by0, bx1, by1) in sym_px_boxes
        )
        if overlaps:
            continue
        cand = _crop_64x48x2(nx, ny, jitter_sp=0.0)
        # Reject if real ink leaked into candidate negative crop
        if float(np.mean(cand[:, :, 0] > 80)) > 0.025:
            continue
        crops.append(cand)
        labels.append(CLASS_TO_IDX["NONE_DUST_STAFF"])
        added_neg += 1

    if not crops:
        return np.zeros((0, L2_H, L2_W, 2), dtype=np.uint8), np.zeros((0,), dtype=np.int64)
    return np.stack(crops, axis=0), np.asarray(labels, dtype=np.int64)


L0_GRID_H, L0_GRID_W = L0_H // 8, L0_W // 8  # 44, 32
L1_CTC_MAX_LEN = 16
_VOCAB_TO_ID = {tok: i for i, tok in enumerate(SCORE_TEXT_VOCAB_192)}
_SPECIAL_TEXT_TOKENS = {
    "allegro": "<allegro>", "andante": "<andante>", "adagio": "<adagio>",
    "largo": "<largo>", "presto": "<presto>", "moderato": "<moderato>",
    "lento": "<lento>", "vivace": "<vivace>", "rubato": "<rubato>",
    "cresc.": "<cresc>", "cresc": "<cresc>", "decresc.": "<decresc>", "dim.": "<dim>",
    "rit.": "<rit>", "accel.": "<accel>", "a tempo": "<a_tempo>",
    "legato": "<legato>", "espr.": "<espr>", "dolce": "<dolce>",
    "cantabile": "<cantabile>", "marcato": "<marcato>", "pizz.": "<pizz>",
    "arco": "<arco>", "tutti": "<tutti>", "solo": "<solo>", "divisi": "<divisi>",
    "ppp": "<ppp>", "pp": "<pp>", "p": "<p>", "mp": "<mp>", "mf": "<mf>",
    "f": "<f>", "ff": "<ff>", "fff": "<fff>", "sf": "<sf>", "sfz": "<sfz>",
    "sfp": "<sfp>", "fp": "<fp>", "rfz": "<rfz>", "fz": "<fz>", "sffz": "<sffz>",
    "d.c.": "<D.C.>", "d.s.": "<D.S.>", "fine": "<Fine>", "coda": "<Coda>",
    "segno": "<Segno>", "8va": "<8va>", "8vb": "<8vb>", "ped.": "<ped>",
    "cut": "<cut>", "<cut>": "<cut>",
}


def encode_score_text_tokens(text: str, *, max_len: int = L1_CTC_MAX_LEN) -> Tuple[np.ndarray, int]:
    """Encode a score text/lyric/tempo string into SCORE_TEXT_VOCAB_192 IDs (never blank=0)."""
    out = np.zeros((max_len,), dtype=np.uint16)
    s = " ".join((text or "").strip().split())
    if not s:
        return out, 0
    low = s.lower()
    if low in _SPECIAL_TEXT_TOKENS and _SPECIAL_TEXT_TOKENS[low] in _VOCAB_TO_ID:
        out[0] = _VOCAB_TO_ID[_SPECIAL_TEXT_TOKENS[low]]
        return out, 1
    ids: List[int] = []
    words = s.split(" ")
    for wi, word in enumerate(words):
        if wi > 0 and len(ids) < max_len:
            ids.append(_VOCAB_TO_ID.get(" ", 2))
        wlow = word.lower()
        if wlow in _SPECIAL_TEXT_TOKENS and _SPECIAL_TEXT_TOKENS[wlow] in _VOCAB_TO_ID:
            if len(ids) < max_len:
                ids.append(_VOCAB_TO_ID[_SPECIAL_TEXT_TOKENS[wlow]])
        elif word in _VOCAB_TO_ID and _VOCAB_TO_ID[word] != 0:
            if len(ids) < max_len:
                ids.append(_VOCAB_TO_ID[word])
        else:
            for ch in word:
                if len(ids) >= max_len:
                    break
                tid = _VOCAB_TO_ID.get(ch, 1)  # 1 = <unk>
                ids.append(tid if tid != 0 else 1)
    n = min(len(ids), max_len)
    if n > 0:
        out[:n] = np.asarray(ids[:n], dtype=np.uint16)
    return out, n


def build_l0_grid_mask(
    page_size: Tuple[float, float],
    boxes: Sequence[SvgBox],
) -> np.ndarray:
    """Rasterize ground-truth 3-class L0 grid (44x32 uint8): 0=staff_music, 1=text_lyric, 2=blank_bg."""
    vb_w, vb_h = page_size
    mask = np.full((L0_GRID_H, L0_GRID_W), 2, dtype=np.uint8)
    if vb_w <= 0.0 or vb_h <= 0.0:
        return mask

    def _paint(b: SvgBox, label: int) -> None:
        gx0 = max(0, min(L0_GRID_W - 1, int(math.floor((b.x / vb_w) * L0_GRID_W))))
        gx1 = max(gx0 + 1, min(L0_GRID_W, int(math.ceil(((b.x + b.w) / vb_w) * L0_GRID_W))))
        gy0 = max(0, min(L0_GRID_H - 1, int(math.floor((b.y / vb_h) * L0_GRID_H))))
        gy1 = max(gy0 + 1, min(L0_GRID_H, int(math.ceil(((b.y + b.h) / vb_h) * L0_GRID_H))))
        mask[gy0:gy1, gx0:gx1] = label

    for b in boxes:
        if b.cls in ("staff", "measure", "note", "rest", "clef", "accid", "flag", "beam", "meterSig", "hairpin"):
            _paint(b, 0)
    for b in boxes:
        if b.cls in ("syl", "verse", "tempo", "dynam") and b.text:
            _paint(b, 1)
    return mask


def extract_l1_supervised_tiles(
    gray_page: np.ndarray,
    page_size: Tuple[float, float],
    boxes: Sequence[SvgBox],
    rng: random.Random,
    *,
    max_music_tiles: int = 6,
    max_blank_tiles: int = 4,
) -> Tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Extract supervised 64x64 L1 tiles: (tiles[T,64,64], route_y[T], ctc_targets[T,16], ctc_len[T])."""
    import cv2

    h_px, w_px = gray_page.shape
    vb_w, vb_h = page_size
    sx = w_px / max(vb_w, 1e-6)
    sy = h_px / max(vb_h, 1e-6)
    half = L1_TILE_SIZE // 2

    def _crop_tile(cx_px: float, cy_px: float) -> np.ndarray:
        x0 = int(round(cx_px)) - half
        y0 = int(round(cy_px)) - half
        tile = np.full((L1_TILE_SIZE, L1_TILE_SIZE), 255, dtype=np.uint8)
        sx0, sy0 = max(0, x0), max(0, y0)
        sx1, sy1 = min(w_px, x0 + L1_TILE_SIZE), min(h_px, y0 + L1_TILE_SIZE)
        if sx1 > sx0 and sy1 > sy0:
            tile[sy0 - y0 : sy1 - y0, sx0 - x0 : sx1 - x0] = gray_page[sy0:sy1, sx0:sx1]
        return tile

    tiles: List[np.ndarray] = []
    routes: List[int] = []
    ctc_targs: List[np.ndarray] = []
    ctc_lens: List[int] = []

    # 1. Text / lyric / tempo / dynamic tiles (route = 1) with exact CTC target IDs
    for b in boxes:
        if b.cls in ("syl", "verse", "tempo", "dynam") and b.text:
            tok_ids, tok_len = encode_score_text_tokens(b.text)
            if tok_len <= 0:
                continue
            bx0 = max(0, int(round(b.x * sx)) - 4)
            by0 = max(0, int(round(b.y * sy)) - 4)
            bx1 = min(w_px, int(round((b.x + b.w) * sx)) + 4)
            by1 = min(h_px, int(round((b.y + b.h) * sy)) + 4)
            if bx1 > bx0 and by1 > by0:
                patch = gray_page[by0:by1, bx0:bx1]
                ph_p, pw_p = patch.shape
                scale_lb = min((L1_TILE_SIZE - 4) / max(1, pw_p), (L1_TILE_SIZE - 4) / max(1, ph_p))
                nw = max(1, min(L1_TILE_SIZE, int(round(pw_p * scale_lb))))
                nh = max(1, min(L1_TILE_SIZE, int(round(ph_p * scale_lb))))
                resized = cv2.resize(patch, (nw, nh), interpolation=cv2.INTER_AREA)
                tile = np.full((L1_TILE_SIZE, L1_TILE_SIZE), 255, dtype=np.uint8)
                oy = (L1_TILE_SIZE - nh) // 2
                ox = (L1_TILE_SIZE - nw) // 2
                tile[oy : oy + nh, ox : ox + nw] = resized
            else:
                tile = _crop_tile(b.cx * sx, b.cy * sy)
            tiles.append(tile)
            routes.append(1)
            ctc_targs.append(tok_ids)
            ctc_lens.append(tok_len)

    # 2. Music staff tiles (route = 0)
    music_boxes = [b for b in boxes if b.cls in ("note", "clef", "rest", "accid", "meterSig")]
    rng.shuffle(music_boxes)
    for b in music_boxes[:max_music_tiles]:
        tiles.append(_crop_tile(b.cx * sx, b.cy * sy))
        routes.append(0)
        ctc_targs.append(np.zeros((L1_CTC_MAX_LEN,), dtype=np.uint16))
        ctc_lens.append(0)

    # 3. Blank margin / empty tiles (route = 2)
    blank_added = 0
    for _ in range(max_blank_tiles * 6):
        if blank_added >= max_blank_tiles:
            break
        rx = rng.randint(half, max(half, w_px - half - 1))
        ry = rng.randint(half, max(half, h_px - half - 1))
        tile = _crop_tile(float(rx), float(ry))
        if float(np.mean(tile < 200)) < 0.005:
            tiles.append(tile)
            routes.append(2)
            ctc_targs.append(np.zeros((L1_CTC_MAX_LEN,), dtype=np.uint16))
            ctc_lens.append(0)
            blank_added += 1

    if not tiles:
        return (
            np.zeros((0, L1_TILE_SIZE, L1_TILE_SIZE), dtype=np.uint8),
            np.zeros((0,), dtype=np.uint8),
            np.zeros((0, L1_CTC_MAX_LEN), dtype=np.uint16),
            np.zeros((0,), dtype=np.uint8),
        )
    return (
        np.stack(tiles, axis=0),
        np.asarray(routes, dtype=np.uint8),
        np.stack(ctc_targs, axis=0),
        np.asarray(ctc_lens, dtype=np.uint8),
    )


def build_tree_manifest_for_page(
    *,
    page_id: str,
    font_name: str,
    source_meta: Mapping[str, object],
    page_size: Tuple[float, float],
    boxes: Sequence[SvgBox],
    degradation_tag: str = "clean",
) -> Dict[str, object]:
    """Convert extracted SVG boxes into a 3-level (L0/L1/L2) supervised tree manifest."""
    pw, ph = max(1.0, page_size[0]), max(1.0, page_size[1])

    def _norm(b: SvgBox) -> List[float]:
        return [
            round(b.x / pw, 5),
            round(b.y / ph, 5),
            round(b.w / pw, 5),
            round(b.h / ph, 5),
        ]

    l0_systems = [_norm(b) for b in boxes if b.cls == "system"]
    l0_staves = [_norm(b) for b in boxes if b.cls == "staff"]
    l0_text_bands = [
        {"cls": b.cls, "box": _norm(b), "text": b.text}
        for b in boxes if b.cls in ("verse", "syl", "tempo", "dynam")
    ]

    active_area = sum(b.w * b.h for b in boxes if b.cls in ("system", "tempo", "dynam", "verse"))
    blank_pruned_ratio = round(max(0.0, min(1.0, 1.0 - active_area / (pw * ph))), 4)

    l1_music_tiles = [
        {"cls": b.cls, "box": _norm(b)}
        for b in boxes if b.cls in ("measure", "staff", "keySig", "meterSig", "barLine")
    ]
    l1_text_tiles = [
        {"cls": b.cls, "box": _norm(b), "transcript": b.text}
        for b in boxes if b.cls in ("syl", "tempo", "dynam") and b.text
    ]

    l2_leaves = [
        {"cls": b.cls, "smufl": b.smufl_code, "box": _norm(b), "id": b.elem_id}
        for b in boxes if b.cls in ("clef", "note", "rest", "dots", "accid", "flag", "trill", "fermata", "artic")
    ]

    return {
        "schema_version": SCHEMA_VERSION,
        "page_id": page_id,
        "engine": "verovio",
        "font": font_name,
        "degradation_tag": degradation_tag,
        "license_tag": "CC0+SIL_OFL_1.1",
        "source_meta": dict(source_meta),
        "page_size_svg": [round(pw, 2), round(ph, 2)],
        "l0_root": {
            "grid": [L0_W, L0_H],
            "blank_pruned_ratio": blank_pruned_ratio,
            "systems": l0_systems,
            "staves": l0_staves,
            "text_bands": l0_text_bands,
        },
        "l1_tiles": {
            "tile_size": L1_TILE_SIZE,
            "music_count": len(l1_music_tiles),
            "text_count": len(l1_text_tiles),
            "music_tiles": l1_music_tiles,
            "text_tiles": l1_text_tiles,
        },
        "l2_leaves": {
            "crop_hw": [L2_H, L2_W],
            "leaf_count": len(l2_leaves),
            "leaves": l2_leaves,
        },
    }


def harvest_paper_texture_bank(
    textures_dir: str,
    *,
    max_patches: int = 24,
    patch_hw: Tuple[int, int] = (512, 512),
    seed: int = 42,
) -> List[np.ndarray]:
    """Harvest genuine uninked/margin/bleed-through paper texture patches from PDF/image scans.

    Filters out inked notation regions (dark pixel ratio > 0.5% or mean luminance < 215)
    so only real paper grain, foxing, and faint bleed-through enter the texture bank.
    """
    from PIL import Image
    import pypdfium2

    if not textures_dir or not os.path.isdir(textures_dir):
        return []

    rng = random.Random(seed)
    candidates: List[str] = []
    for root_dir, _, files in os.walk(textures_dir):
        for fn in sorted(files):
            ext = os.path.splitext(fn)[1].lower()
            if ext in (".pdf", ".png", ".jpg", ".jpeg", ".tif", ".tiff"):
                candidates.append(os.path.join(root_dir, fn))
    rng.shuffle(candidates)

    ph, pw = patch_hw
    bank: List[np.ndarray] = []

    def _extract_from_gray(gray: np.ndarray) -> None:
        h, w = gray.shape
        if h < 128 or w < 128:
            return
        th, tw = min(ph, h), min(pw, w)
        # Probe margins and interior grid tiles for clean paper / faint bleed patches
        coords = [
            (0, 0),
            (0, max(0, w - tw)),
            (max(0, h - th), 0),
            (max(0, h - th), max(0, w - tw)),
            (h // 2 - th // 2, 0),
            (h // 2 - th // 2, max(0, w - tw)),
        ]
        for y0, x0 in coords:
            if len(bank) >= max_patches:
                return
            y0c = max(0, min(h - th, y0))
            x0c = max(0, min(w - tw, x0))
            tile = gray[y0c : y0c + th, x0c : x0c + tw]
            dark_ratio = float(np.mean(tile < 120))
            mean_lum = float(np.mean(tile))
            if dark_ratio <= 0.005 and mean_lum >= 215.0:
                bank.append(tile.copy())

    for path in candidates:
        if len(bank) >= max_patches:
            break
        ext = os.path.splitext(path)[1].lower()
        try:
            if ext == ".pdf":
                pdf = pypdfium2.PdfDocument(path)
                for p_i in range(min(2, len(pdf))):
                    if len(bank) >= max_patches:
                        break
                    pil = pdf[p_i].render(scale=1.5).to_pil().convert("L")
                    _extract_from_gray(np.asarray(pil, dtype=np.uint8))
            else:
                pil = Image.open(path).convert("L")
                _extract_from_gray(np.asarray(pil, dtype=np.uint8))
        except Exception:
            continue
    return bank


def _load_score_data(path: str) -> Optional[str]:
    """Read an MEI, MusicXML (.xml/.musicxml), or compressed .mxl score into UTF-8 XML text."""
    ext = os.path.splitext(path)[1].lower()
    if ext == ".mxl":
        try:
            with zipfile.ZipFile(path, "r") as zf:
                xml_names = [
                    n for n in zf.namelist()
                    if n.lower().endswith((".xml", ".musicxml", ".mei"))
                    and not n.upper().startswith("META-INF/")
                ]
                if not xml_names:
                    return None
                return zf.read(xml_names[0]).decode("utf-8", errors="replace")
        except Exception:
            return None
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            return f.read()
    except Exception:
        return None


def _stratified_train_val_split(
    y: np.ndarray,
    val_fraction: float,
    seed: int,
) -> Tuple[np.ndarray, np.ndarray]:
    """Deterministic stratified split preserving rare long-tail classes in both train and val."""
    rng = random.Random(seed)
    train_idx: List[int] = []
    val_idx: List[int] = []
    by_cls: Dict[int, List[int]] = {}
    for i, lbl in enumerate(y.tolist()):
        by_cls.setdefault(int(lbl), []).append(i)
    for cls_id in sorted(by_cls.keys()):
        idxs = by_cls[cls_id]
        rng.shuffle(idxs)
        if len(idxs) <= 1 or val_fraction <= 0.0:
            train_idx.extend(idxs)
        else:
            n_val = max(1, int(round(len(idxs) * val_fraction)))
            n_val = min(n_val, len(idxs) - 1)
            val_idx.extend(idxs[:n_val])
            train_idx.extend(idxs[n_val:])
    train_idx.sort()
    val_idx.sort()
    return np.asarray(train_idx, dtype=np.int64), np.asarray(val_idx, dtype=np.int64)



def _fmt_eta(seconds: float) -> str:
    s = max(0, int(round(seconds)))
    h, rem = divmod(s, 3600)
    m, sec = divmod(rem, 60)
    if h > 0:
        return f"{h}h{m:02d}m{sec:02d}s"
    if m > 0:
        return f"{m}m{sec:02d}s"
    return f"{sec}s"


def _vm_hw_telemetry() -> str:
    parts: List[str] = []
    ncpu = os.cpu_count() or 1
    try:
        load1 = os.getloadavg()[0]
        parts.append(f"CPU={load1:.1f}/{ncpu}")
    except OSError:
        pass
    try:
        mem_tot = mem_avail = 0
        with open("/proc/meminfo", "r", encoding="utf-8") as f:
            for line in f:
                if line.startswith("MemTotal:"):
                    mem_tot = int(line.split()[1])
                elif line.startswith("MemAvailable:"):
                    mem_avail = int(line.split()[1])
        if mem_tot > 0:
            used_gb = (mem_tot - mem_avail) / (1024.0 * 1024.0)
            tot_gb = mem_tot / (1024.0 * 1024.0)
            parts.append(f"RAM={used_gb:.1f}/{tot_gb:.1f}G")
    except OSError:
        pass
    return " ".join(parts)


_GEN_LOG_T0_WALL = float(os.environ["OMR_RUN_T0"]) if os.environ.get("OMR_RUN_T0", "").isdigit() else time.time()


def _emit_progress(msg: str) -> None:
    _el = max(0, int(time.time() - _GEN_LOG_T0_WALL))
    _h, _r = divmod(_el, 3600)
    _m, _s = divmod(_r, 60)
    _line = f"[{time.strftime('%Y-%m-%d %H:%M:%S')} +{_h:02d}:{_m:02d}:{_s:02d}] {msg}"
    print(_line, file=sys.stderr, flush=True)
    log_path = os.environ.get("OMR_PROGRESS_LOG", "")
    if log_path:
        try:
            with open(log_path, "a", encoding="utf-8") as lf:
                lf.write(_line + "\n")
        except OSError:
            pass


class _StageProgress:
    """Rate-limited x/total (pct%) progress reporter for multi-engraver page generation."""
    def __init__(self, label: str, total: int, min_interval_s: float = 4.0) -> None:
        self.label = label
        self.total = max(1, int(total))
        self.min_interval_s = float(min_interval_s)
        self.t0 = time.monotonic()
        self.last_t = self.t0
        self.last_pct_bucket = -1
        self.done = 0

    def step(self, inc: int = 1, crops_so_far: int = 0) -> None:
        self.done += inc
        now = time.monotonic()
        pct = 100.0 * min(self.done, self.total) / float(self.total)
        pct_bucket = int(pct // 5.0)
        is_last = self.done >= self.total
        if not is_last and (now - self.last_t) < self.min_interval_s and pct_bucket <= self.last_pct_bucket:
            return
        # Skip noisy prints on tiny unit-test runs (< 20 pages) unless completed
        if self.total < 20 and not is_last:
            return
        self.last_t = now
        self.last_pct_bucket = pct_bucket
        elapsed = max(1e-3, now - self.t0)
        rate = self.done / elapsed
        eta = (self.total - self.done) / max(1e-6, rate)
        hw = _vm_hw_telemetry()
        hw_suffix = f" | {hw}" if hw else ""
        _emit_progress(
            f"[GEN/{self.label}] {self.done}/{self.total} ({pct:5.1f}%) | "
            f"crops={crops_so_far:,} | {rate:.1f} pg/s | ETA {_fmt_eta(eta)}{hw_suffix}"
        )



_WORKER_TK = None
_WORKER_PAPER_BANK: List[np.ndarray] = []


def _init_parallel_worker(
    verovio_resource_path: Optional[str],
    smufl_fonts_dir: Optional[str],
    paper_bank: List[np.ndarray],
) -> None:
    global _WORKER_TK, _WORKER_PAPER_BANK
    import cv2
    import verovio
    cv2.setNumThreads(1)
    _WORKER_PAPER_BANK = paper_bank or []
    tk = verovio.toolkit()
    if verovio_resource_path and os.path.isdir(verovio_resource_path):
        tk.setResourcePath(verovio_resource_path)
    if smufl_fonts_dir and os.path.isdir(smufl_fonts_dir):
        try:
            from fetch_smufl_ofl_fonts import register_smufl_fonts_with_verovio
            register_smufl_fonts_with_verovio(tk, smufl_fonts_dir)
        except Exception:
            pass
    _WORKER_TK = tk


def apply_training_crop_augmentation(
    ch0: np.ndarray,
    ch1: np.ndarray,
    rng: random.Random,
) -> Tuple[np.ndarray, np.ndarray]:
    """Training-only affine jitter (`±3.5°`, `0.90–1.10`) applied strictly after raw crop extraction."""
    import cv2
    if rng.random() >= 0.40:
        return ch0, ch1
    angle = rng.uniform(-3.5, 3.5)
    scale = rng.uniform(0.90, 1.10)
    M = cv2.getRotationMatrix2D((L2_W * 0.5, L2_H * 0.5), angle, scale)
    ch0_out = cv2.warpAffine(ch0, M, (L2_W, L2_H), flags=cv2.INTER_LINEAR, borderValue=0)
    ch1_out = cv2.warpAffine(ch1, M, (L2_W, L2_H), flags=cv2.INTER_LINEAR, borderValue=0)
    return ch0_out, ch1_out


def extract_crops_via_wasm_batch(
    gray_page: np.ndarray,
    crop_specs: Sequence[Mapping[str, object]],
    *,
    wasm_path: Optional[str] = None,
) -> np.ndarray:
    """Execute compiled `omr_engine.wasm` `omr_extract_crop_64x48x2_u8` via `omr_crop_cli.mjs`.

    Guarantees byte-for-byte parity between Python training slice generation and browser WASM.
    """
    import base64
    import subprocess
    if len(crop_specs) == 0:
        return np.zeros((0, L2_H, L2_W, 2), dtype=np.uint8)
    cli_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "omr_crop_cli.mjs")
    arr = np.ascontiguousarray(gray_page, dtype=np.uint8)
    h_px, w_px = int(arr.shape[0]), int(arr.shape[1])
    payload = {
        "wasm_path": wasm_path or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "omr-wasm", ".build", "omr_engine.wasm"),
        "w": w_px,
        "h": h_px,
        "gray_b64": base64.b64encode(arr.tobytes()).decode("ascii"),
        "crops": list(crop_specs),
    }
    proc = subprocess.run(
        ["node", cli_path],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    )
    res = json.loads(proc.stdout)
    if not res.get("ok"):
        raise RuntimeError(f"omr_crop_cli.mjs failed: {res}")
    raw = base64.b64decode(res["crops_b64"])
    return np.frombuffer(raw, dtype=np.uint8).reshape(len(crop_specs), L2_H, L2_W, 2).copy()


def validate_rendered_page_contract(
    gray_deg: np.ndarray,
    boxes: Sequence[SvgBox],
    meta: Mapping[str, object],
    l0_m: Optional[np.ndarray],
    l2_pack: Optional[Tuple[np.ndarray, np.ndarray]],
) -> None:
    """Stage-B post-render contract: hard-fail on blank pages or missing expected multi-part staves."""
    if gray_deg.size == 0 or float(np.std(gray_deg)) < 1.0:
        raise RuntimeError("STAGE_B_CONTRACT_FAIL: rendered page is blank or near-constant")
    expected_staves = int(meta.get("staves", 1) or 1)
    rendered_staves = sum(1 for b in boxes if b.cls == "staff")
    if rendered_staves < expected_staves:
        raise RuntimeError(
            f"STAGE_B_CONTRACT_FAIL: bucket={meta.get('bucket')} expected >= {expected_staves} staves, got {rendered_staves}"
        )
    if l0_m is not None and not bool(np.any(l0_m == 0)):
        raise RuntimeError(f"STAGE_B_CONTRACT_FAIL: bucket={meta.get('bucket')} L0 mask has zero music cells")
    if l2_pack is not None and len(l2_pack[0]) == 0:
        raise RuntimeError(f"STAGE_B_CONTRACT_FAIL: bucket={meta.get('bucket')} produced 0 L2 crops")


def _build_page_payload(
    *,
    svg_clean_or_ext: str,
    page_size: Tuple[float, float],
    boxes: Sequence[SvgBox],
    staff_lines_svg: Sequence[Sequence[float]],
    pid: str,
    engraver_name: str,
    font_name: str,
    meta: Mapping[str, object],
    rng: random.Random,
    origin_code: int,
    emit_npz: bool,
) -> Dict[str, object]:
    import cv2
    deg_tag = "clean"
    l0_p = None
    l0_m = None
    l1_pack = None
    l2_pack = None
    if emit_npz:
        gray_clean = rasterize_verovio_svg(svg_clean_or_ext)
        gray_deg, deg_tag = composite_paper_and_degrade(gray_clean, rng, paper_bank=_WORKER_PAPER_BANK or None)
        l0_p = cv2.resize(gray_deg, (L0_W, L0_H), interpolation=cv2.INTER_AREA)
        l0_m = build_l0_grid_mask(page_size, boxes)
        l1_t, l1_r, l1_ct, l1_cl = extract_l1_supervised_tiles(gray_deg, page_size, boxes, rng)
        if len(l1_t) > 0:
            l1_pack = (l1_t, l1_r, l1_ct, l1_cl)
        cx, cy = extract_l2_leaf_crops(gray_deg, page_size, boxes, staff_lines_svg, rng)
        if len(cx) > 0:
            l2_pack = (cx, cy)
        validate_rendered_page_contract(gray_deg, boxes, meta, l0_m, l2_pack)
    rec = build_tree_manifest_for_page(
        page_id=pid,
        font_name=font_name,
        source_meta={**meta, "engraver": engraver_name} if engraver_name != "verovio" else dict(meta),
        page_size=page_size,
        boxes=boxes,
        degradation_tag=deg_tag,
    )
    if engraver_name != "verovio":
        rec["engine"] = engraver_name
    return {
        "rec": rec,
        "deg_tag": deg_tag,
        "c_clef_line": int(meta["c_clef_line"]) if "c_clef_line" in meta else None,
        "l0_p": l0_p,
        "l0_m": l0_m,
        "l1_pack": l1_pack,
        "l2_pack": l2_pack,
        "origin_code": origin_code,
    }


def _parallel_page_worker(task: tuple) -> tuple:
    task_idx, kind, bucket, cur_seed, font_name, emit_npz = task
    rng = random.Random(cur_seed)
    payloads: List[Dict[str, object]] = []
    if kind == "verovio":
        tk = _WORKER_TK
        mei_xml, meta = build_procedural_stress_mei(bucket, cur_seed)
        tk.setOptions({
            "svgBoundingBoxes": True,
            "svgViewBox": True,
            "font": font_name,
            "scale": rng.randint(30, 52),
            "pageWidth": rng.randint(1200, 1750),
            "pageHeight": rng.randint(1550, 2150),
            "spacingStaff": rng.randint(7, 15),
            "spacingSystem": rng.randint(4, 11),
            "spacingLinear": round(rng.uniform(0.20, 0.34), 2),
            "spacingNonLinear": round(rng.uniform(0.50, 0.72), 2),
            "breaks": "auto",
        })
        tk.loadData(mei_xml)
        svg_bbox = tk.renderToSVG(1)
        page_size, boxes, staff_lines_svg = extract_svg_boxes(svg_bbox)
        svg_clean = ""
        if emit_npz:
            tk.setOptions({"svgBoundingBoxes": False, "svgViewBox": True})
            svg_clean = tk.renderToSVG(1)
        pid = hashlib.sha256(f"stress:{bucket}:{cur_seed}:{font_name}".encode("utf-8")).hexdigest()[:16]
        payloads.append(_build_page_payload(
            svg_clean_or_ext=svg_clean, page_size=page_size, boxes=boxes, staff_lines_svg=staff_lines_svg,
            pid=pid, engraver_name="verovio", font_name=font_name, meta=meta, rng=rng, origin_code=0, emit_npz=emit_npz,
        ))
    elif kind == "lilypond":
        from generate_lilypond_omr_tree import build_procedural_lilypond_source, compile_lilypond_to_svgs, extract_lilypond_svg_boxes
        ly_src, meta = build_procedural_lilypond_source(bucket, cur_seed)
        for p_num, svg_xml in enumerate(compile_lilypond_to_svgs(ly_src), start=1):
            ps, bxs, sls = extract_lilypond_svg_boxes(svg_xml)
            pid = hashlib.sha256(f"lilypond:{bucket}:{cur_seed}:p{p_num}".encode("utf-8")).hexdigest()[:16]
            payloads.append(_build_page_payload(
                svg_clean_or_ext=svg_xml, page_size=ps, boxes=bxs, staff_lines_svg=sls,
                pid=pid, engraver_name="lilypond", font_name="Emmentaler", meta=meta, rng=rng, origin_code=3, emit_npz=emit_npz,
            ))
    elif kind == "abc":
        from generate_abc_omr_tree import build_procedural_abc_source, compile_abc_to_svgs, extract_abc_svg_boxes
        abc_src, meta = build_procedural_abc_source(bucket, cur_seed)
        for p_num, svg_xml in enumerate(compile_abc_to_svgs(abc_src), start=1):
            ps, bxs, sls = extract_abc_svg_boxes(svg_xml)
            pid = hashlib.sha256(f"abc:{bucket}:{cur_seed}:p{p_num}".encode("utf-8")).hexdigest()[:16]
            payloads.append(_build_page_payload(
                svg_clean_or_ext=svg_xml, page_size=ps, boxes=bxs, staff_lines_svg=sls,
                pid=pid, engraver_name="abc", font_name="ABC-Vector", meta=meta, rng=rng, origin_code=4, emit_npz=emit_npz,
            ))
    elif kind == "vexflow":
        from generate_vexflow_omr_tree import compile_vexflow_to_svg, extract_vexflow_svg_boxes
        svg_xml = compile_vexflow_to_svg(bucket, cur_seed)
        if svg_xml:
            ps, bxs, sls = extract_vexflow_svg_boxes(svg_xml)
            pid = hashlib.sha256(f"vexflow:{bucket}:{cur_seed}".encode("utf-8")).hexdigest()[:16]
            payloads.append(_build_page_payload(
                svg_clean_or_ext=svg_xml, page_size=ps, boxes=bxs, staff_lines_svg=sls,
                pid=pid, engraver_name="vexflow", font_name="VexFlow-Bravura",
                meta={"bucket": bucket, "seed": cur_seed}, rng=rng, origin_code=5, emit_npz=emit_npz,
            ))
    elif kind == "musescore":
        from generate_musescore_omr_tree import build_procedural_musicxml_source, compile_musescore_to_svgs, extract_musescore_svg_boxes
        mxml_src, meta = build_procedural_musicxml_source(bucket, cur_seed)
        for p_num, svg_xml in enumerate(compile_musescore_to_svgs(mxml_src), start=1):
            ps, bxs, sls = extract_musescore_svg_boxes(svg_xml)
            pid = hashlib.sha256(f"musescore:{bucket}:{cur_seed}:p{p_num}".encode("utf-8")).hexdigest()[:16]
            payloads.append(_build_page_payload(
                svg_clean_or_ext=svg_xml, page_size=ps, boxes=bxs, staff_lines_svg=sls,
                pid=pid, engraver_name="musescore", font_name="Leland-MuseScore", meta=meta, rng=rng, origin_code=6, emit_npz=emit_npz,
            ))
    return task_idx, kind, payloads


def generate_stress_dataset(
    out_dir: str,
    *,
    num_pages_per_bucket: int = 1,
    fonts: Sequence[str] = BUNDLED_OFL_FONTS,
    seed: int = 42,
    emit_npz: bool = False,
    organic_dir: Optional[str] = None,
    max_pages_per_organic: int = 4,
    imslp_textures_dir: Optional[str] = None,
    urtext_crops_npz: Optional[str] = None,
    val_fraction: float = 0.15,
    lilypond_pages_per_bucket: int = 0,
    abc_pages_per_bucket: int = 0,
    vexflow_pages_per_bucket: int = 0,
    musescore_pages_per_bucket: int = 0,
    verovio_resource_path: Optional[str] = None,
    smufl_fonts_dir: Optional[str] = None,
    workers: int = 0,
) -> Dict[str, object]:
    """Render procedural long-tail stress + optional organic CC0 scores via Verovio.

    Outputs JSONL hierarchical manifests, optional 64x48x2 L2 + 256x352 L0 NPZ
    (with real paper texture compositing and native Urtext 05_glyphs.js mixing),
    and a zero-noise ``dataset_audit.json`` report.
    """
    import cv2
    import verovio

    os.makedirs(out_dir, exist_ok=True)
    manifest_path = os.path.join(out_dir, "hierarchical_tree_manifests.jsonl")
    tk = verovio.toolkit()
    if verovio_resource_path and os.path.isdir(verovio_resource_path):
        tk.setResourcePath(verovio_resource_path)

    # Register any downloaded SIL OFL 1.1 SMuFL fonts at runtime via registerMusicFontFile
    registered_smufl_fonts: List[str] = []
    active_fonts: List[str] = list(fonts) if fonts else list(BUNDLED_OFL_FONTS)
    if smufl_fonts_dir and os.path.isdir(smufl_fonts_dir):
        from fetch_smufl_ofl_fonts import discover_smufl_fonts
        for fname, (fpath, mpath) in sorted(discover_smufl_fonts(smufl_fonts_dir).items()):
            try:
                canon = tk.registerMusicFontFile(fpath, mpath, fname)
                reg_name = canon or fname
                registered_smufl_fonts.append(reg_name)
                if reg_name not in active_fonts:
                    active_fonts.append(reg_name)
            except Exception:
                continue
    fonts = tuple(active_fonts)
    records: List[Dict[str, object]] = []
    all_x: List[np.ndarray] = []
    all_y: List[np.ndarray] = []
    all_origin: List[np.ndarray] = []  # 0=stress_verovio, 1=organic_verovio, 2=urtext_05_glyphs
    l0_pages: List[np.ndarray] = []
    l0_masks: List[np.ndarray] = []
    all_leaf_page_idx: List[np.ndarray] = []
    all_l1_tiles: List[np.ndarray] = []
    all_l1_route_y: List[np.ndarray] = []
    all_l1_ctc_targets: List[np.ndarray] = []
    all_l1_ctc_lengths: List[np.ndarray] = []
    all_l1_page_idx: List[np.ndarray] = []
    deg_counts: Dict[str, int] = {}
    c_clef_lines_seen: set = set()
    idx = 0

    paper_bank = (
        harvest_paper_texture_bank(imslp_textures_dir, max_patches=24, seed=seed)
        if (emit_npz and imslp_textures_dir)
        else []
    )

    def _process_rendered_page(
        page_num: int,
        pid: str,
        font_name: str,
        meta: Mapping[str, object],
        rng: random.Random,
        origin_code: int,
        mf_handle,
    ) -> None:
        tk.setOptions({"svgBoundingBoxes": True, "svgViewBox": True})
        svg_bbox = tk.renderToSVG(page_num)
        page_size, boxes, staff_lines_svg = extract_svg_boxes(svg_bbox)

        deg_tag = "clean"
        if emit_npz:
            tk.setOptions({"svgBoundingBoxes": False, "svgViewBox": True})
            svg_clean = tk.renderToSVG(page_num)
            gray_clean = rasterize_verovio_svg(svg_clean)
            gray_deg, deg_tag = composite_paper_and_degrade(gray_clean, rng, paper_bank=paper_bank or None)
            page_idx_now = len(l0_pages)
            l0_pages.append(cv2.resize(gray_deg, (L0_W, L0_H), interpolation=cv2.INTER_AREA))
            l0_masks.append(build_l0_grid_mask(page_size, boxes))
            l1_t, l1_r, l1_ct, l1_cl = extract_l1_supervised_tiles(gray_deg, page_size, boxes, rng)
            if len(l1_t) > 0:
                all_l1_tiles.append(l1_t)
                all_l1_route_y.append(l1_r)
                all_l1_ctc_targets.append(l1_ct)
                all_l1_ctc_lengths.append(l1_cl)
                all_l1_page_idx.append(np.full((len(l1_t),), page_idx_now, dtype=np.int32))
            cx, cy = extract_l2_leaf_crops(gray_deg, page_size, boxes, staff_lines_svg, rng)
            if len(cx) > 0:
                all_x.append(cx)
                all_y.append(cy)
                all_origin.append(np.full((len(cx),), origin_code, dtype=np.uint8))
                all_leaf_page_idx.append(np.full((len(cx),), page_idx_now, dtype=np.int32))

        deg_counts[deg_tag] = deg_counts.get(deg_tag, 0) + 1
        if "c_clef_line" in meta:
            c_clef_lines_seen.add(int(meta["c_clef_line"]))

        rec = build_tree_manifest_for_page(
            page_id=pid,
            font_name=font_name,
            source_meta=meta,
            page_size=page_size,
            boxes=boxes,
            degradation_tag=deg_tag,
        )
        mf_handle.write(json.dumps(rec, separators=(",", ":")) + "\n")
        records.append(rec)

    organic_pages = 0
    with open(manifest_path, "w", encoding="utf-8") as mf:
        # 1. Procedural CWMN long-tail stress buckets across all enabled engravers (parallel across all CPUs)
        eff_workers = max(1, int(workers) if int(workers) > 0 else (os.cpu_count() or 1))
        lilypond_pages = 0
        abc_pages = 0
        vexflow_pages = 0
        musescore_pages = 0

        def _commit_payload(pl: Dict[str, object]) -> int:
            deg_tag = str(pl["deg_tag"])
            deg_counts[deg_tag] = deg_counts.get(deg_tag, 0) + 1
            if pl["c_clef_line"] is not None:
                c_clef_lines_seen.add(int(pl["c_clef_line"]))
            crops_added = 0
            if emit_npz and pl["l0_p"] is not None:
                page_idx_now = len(l0_pages)
                l0_pages.append(pl["l0_p"])
                l0_masks.append(pl["l0_m"])
                if pl["l1_pack"] is not None:
                    l1_t, l1_r, l1_ct, l1_cl = pl["l1_pack"]
                    all_l1_tiles.append(l1_t)
                    all_l1_route_y.append(l1_r)
                    all_l1_ctc_targets.append(l1_ct)
                    all_l1_ctc_lengths.append(l1_cl)
                    all_l1_page_idx.append(np.full((len(l1_t),), page_idx_now, dtype=np.int32))
                if pl["l2_pack"] is not None:
                    cx, cy = pl["l2_pack"]
                    crops_added = int(len(cx))
                    all_x.append(cx)
                    all_y.append(cy)
                    all_origin.append(np.full((crops_added,), int(pl["origin_code"]), dtype=np.uint8))
                    all_leaf_page_idx.append(np.full((crops_added,), page_idx_now, dtype=np.int32))
            rec = pl["rec"]
            mf.write(json.dumps(rec, separators=(",", ":")) + "\n")
            records.append(rec)
            return crops_added

        all_tasks: List[tuple] = []
        t_seq = 0
        for b_i, bucket in enumerate(STRESS_BUCKETS):
            for p_i in range(num_pages_per_bucket):
                font_name = fonts[idx % len(fonts)]
                cur_seed = seed + b_i * 1000 + p_i
                all_tasks.append((t_seq, "verovio", bucket, cur_seed, font_name, emit_npz))
                t_seq += 1
                idx += 1

        if lilypond_pages_per_bucket > 0:
            from generate_lilypond_omr_tree import lilypond_available
            if lilypond_available():
                for b_i, bucket in enumerate(STRESS_BUCKETS):
                    for p_i in range(lilypond_pages_per_bucket):
                        all_tasks.append((t_seq, "lilypond", bucket, seed + 90000 + b_i * 1000 + p_i, "Emmentaler", emit_npz))
                        t_seq += 1

        if abc_pages_per_bucket > 0:
            from generate_abc_omr_tree import abc_engraver_available
            if abc_engraver_available():
                for b_i, bucket in enumerate(STRESS_BUCKETS):
                    for p_i in range(abc_pages_per_bucket):
                        all_tasks.append((t_seq, "abc", bucket, seed + 120000 + b_i * 1000 + p_i, "ABC-Vector", emit_npz))
                        t_seq += 1

        if vexflow_pages_per_bucket > 0:
            from generate_vexflow_omr_tree import vexflow_available
            if vexflow_available():
                for b_i, bucket in enumerate(STRESS_BUCKETS):
                    for p_i in range(vexflow_pages_per_bucket):
                        all_tasks.append((t_seq, "vexflow", bucket, seed + 150000 + b_i * 1000 + p_i, "VexFlow-Bravura", emit_npz))
                        t_seq += 1

        if musescore_pages_per_bucket > 0:
            from generate_musescore_omr_tree import musescore_available
            if musescore_available():
                for b_i, bucket in enumerate(STRESS_BUCKETS):
                    for p_i in range(musescore_pages_per_bucket):
                        all_tasks.append((t_seq, "musescore", bucket, seed + 180000 + b_i * 1000 + p_i, "Leland-MuseScore", emit_npz))
                        t_seq += 1

        total_tasks = len(all_tasks)
        use_pool = eff_workers > 1 and total_tasks >= 8
        if total_tasks >= 20:
            _emit_progress(f"[GEN] Dispatching {total_tasks:,} multi-engraver pages across {eff_workers if use_pool else 1} parallel CPU worker(s)...")
        _prog_all = _StageProgress(f"AllEngravers({eff_workers if use_pool else 1}w)", total_tasks)
        running_crops = 0
        completed_map: Dict[int, tuple] = {}

        if use_pool:
            with ProcessPoolExecutor(
                max_workers=min(eff_workers, total_tasks),
                initializer=_init_parallel_worker,
                initargs=(verovio_resource_path, smufl_fonts_dir, paper_bank),
            ) as pool:
                futs = [pool.submit(_parallel_page_worker, t) for t in all_tasks]
                for fut in as_completed(futs):
                    t_idx, kind, payloads = fut.result()
                    completed_map[t_idx] = (kind, payloads)
                    for pl in payloads:
                        if pl["l2_pack"] is not None:
                            running_crops += int(len(pl["l2_pack"][0]))
                    _prog_all.step(1, running_crops)
        else:
            _init_parallel_worker(verovio_resource_path, smufl_fonts_dir, paper_bank)
            for t in all_tasks:
                t_idx, kind, payloads = _parallel_page_worker(t)
                completed_map[t_idx] = (kind, payloads)
                for pl in payloads:
                    if pl["l2_pack"] is not None:
                        running_crops += int(len(pl["l2_pack"][0]))
                _prog_all.step(1, running_crops)

        # Commit in exact deterministic task order
        for t_idx in range(total_tasks):
            kind, payloads = completed_map[t_idx]
            for pl in payloads:
                _commit_payload(pl)
                if kind == "lilypond":
                    lilypond_pages += 1
                elif kind == "abc":
                    abc_pages += 1
                elif kind == "vexflow":
                    vexflow_pages += 1
                elif kind == "musescore":
                    musescore_pages += 1

        # 2. Optional organic CC0 MusicXML / MEI / MXL score ingestion
        if organic_dir and os.path.isdir(organic_dir):
            score_paths: List[str] = []
            for rdir, _, files in os.walk(organic_dir):
                for fn in sorted(files):
                    if os.path.splitext(fn)[1].lower() in (".mei", ".xml", ".musicxml", ".mxl"):
                        score_paths.append(os.path.join(rdir, fn))
            for s_i, spath in enumerate(score_paths):
                xml_data = _load_score_data(spath)
                if not xml_data:
                    continue
                font_name = fonts[idx % len(fonts)]
                tk.setOptions({
                    "svgBoundingBoxes": True,
                    "svgViewBox": True,
                    "font": font_name,
                    "scale": 40,
                    "pageWidth": 1400,
                    "pageHeight": 1800,
                    "breaks": "auto",
                })
                if not tk.loadData(xml_data):
                    continue
                n_pages = min(max_pages_per_organic, max(1, int(tk.getPageCount())))
                rel_name = os.path.relpath(spath, organic_dir)
                for p_num in range(1, n_pages + 1):
                    cur_seed = seed + 50000 + s_i * 100 + p_num
                    rng = random.Random(cur_seed)
                    pid = hashlib.sha256(f"organic:{rel_name}:p{p_num}:{font_name}".encode("utf-8")).hexdigest()[:16]
                    meta = {"source": "organic_cc0", "file": rel_name, "page": p_num, "total_pages": n_pages}
                    _process_rendered_page(p_num, pid, font_name, meta, rng, 1, mf)
                    organic_pages += 1
                idx += 1

    # 3. Optional native Urtext 05_glyphs.js crop mixing (supports X/y and X_tr/y_tr/X_va/y_va)
    urtext_crops_mixed = 0
    if emit_npz and urtext_crops_npz and os.path.isfile(urtext_crops_npz):
        uz = np.load(urtext_crops_npz)
        if "X" in uz.files and "y" in uz.files:
            ux = uz["X"]
            uy = uz["y"].astype(np.int64)
        elif "X_tr" in uz.files and "y_tr" in uz.files:
            xs_u = [uz["X_tr"]]
            ys_u = [uz["y_tr"].astype(np.int64)]
            if "X_va" in uz.files and "y_va" in uz.files:
                xs_u.append(uz["X_va"])
                ys_u.append(uz["y_va"].astype(np.int64))
            ux = np.concatenate(xs_u, axis=0)
            uy = np.concatenate(ys_u, axis=0)
        else:
            ux, uy = np.zeros((0, L2_H, L2_W, 2), dtype=np.uint8), np.zeros((0,), dtype=np.int64)

        # Normalize (N, 64, 48) single-channel crops -> (N, 64, 48, 2) with canonical 1 sp = 8 px ch1 staff map
        if ux.ndim == 3 and ux.shape[1:] == (L2_H, L2_W):
            ch1_canon = np.zeros((L2_H, L2_W), dtype=np.uint8)
            for ry in (16, 24, 32, 40, 48):
                ch1_canon[ry, :] = 255
                if ry + 1 < L2_H:
                    ch1_canon[ry + 1, :] = 128
            ch1_batch = np.broadcast_to(ch1_canon[None, :, :], ux.shape).copy()
            ux = np.stack([ux.astype(np.uint8), ch1_batch], axis=-1)
        elif ux.ndim == 4 and ux.shape[1] == 2 and ux.shape[2] == L2_H and ux.shape[3] == L2_W:
            ux = np.transpose(ux, (0, 2, 3, 1))

        if ux.ndim == 4 and ux.shape[1:] == (L2_H, L2_W, 2) and len(ux) == len(uy) and len(ux) > 0:
            all_x.append(ux.astype(np.uint8))
            all_y.append(uy)
            all_origin.append(np.full((len(ux),), 2, dtype=np.uint8))
            all_leaf_page_idx.append(np.full((len(ux),), -1, dtype=np.int32))
            urtext_crops_mixed = int(len(ux))

    out_summary: Dict[str, object] = {
        "schema_version": SCHEMA_VERSION,
        "license_hygiene": "PD+CC0+SIL_OFL_1.1+URTEXT_ZERO_STAGE0",
        "manifest_path": manifest_path,
        "pages_generated": len(records),
        "active_verovio_fonts": list(fonts),
        "registered_smufl_fonts": registered_smufl_fonts,
        "lilypond_pages_generated": lilypond_pages,
        "abc_pages_generated": abc_pages,
        "vexflow_pages_generated": vexflow_pages,
        "musescore_pages_generated": musescore_pages,
        "organic_pages_ingested": organic_pages,
        "paper_bank_patches": len(paper_bank),
        "urtext_crops_mixed": urtext_crops_mixed,
        "c_clef_lines_covered": sorted(c_clef_lines_seen),
        "degradation_counts": deg_counts,
        "total_l1_text_tiles": sum(r["l1_tiles"]["text_count"] for r in records),
        "total_l2_leaves": sum(r["l2_leaves"]["leaf_count"] for r in records),
        "avg_blank_pruned_ratio": round(
            sum(r["l0_root"]["blank_pruned_ratio"] for r in records) / max(1, len(records)), 4
        ),
    }

    if emit_npz:
        npz_path = os.path.join(out_dir, "tier2a_hierarchical_stress.npz")
        X_all = np.concatenate(all_x, axis=0) if all_x else np.zeros((0, L2_H, L2_W, 2), dtype=np.uint8)
        y_all = np.concatenate(all_y, axis=0) if all_y else np.zeros((0,), dtype=np.int64)
        orig_all = np.concatenate(all_origin, axis=0) if all_origin else np.zeros((0,), dtype=np.uint8)
        L0_all = np.stack(l0_pages, axis=0) if l0_pages else np.zeros((0, L0_H, L0_W), dtype=np.uint8)
        L0_mask_all = np.stack(l0_masks, axis=0) if l0_masks else np.zeros((0, L0_GRID_H, L0_GRID_W), dtype=np.uint8)
        leaf_pidx_all = np.concatenate(all_leaf_page_idx, axis=0) if all_leaf_page_idx else np.zeros((0,), dtype=np.int32)
        L1_tiles_all = np.concatenate(all_l1_tiles, axis=0) if all_l1_tiles else np.zeros((0, L1_TILE_SIZE, L1_TILE_SIZE), dtype=np.uint8)
        L1_route_all = np.concatenate(all_l1_route_y, axis=0) if all_l1_route_y else np.zeros((0,), dtype=np.uint8)
        L1_ctc_t_all = np.concatenate(all_l1_ctc_targets, axis=0) if all_l1_ctc_targets else np.zeros((0, L1_CTC_MAX_LEN), dtype=np.uint16)
        L1_ctc_l_all = np.concatenate(all_l1_ctc_lengths, axis=0) if all_l1_ctc_lengths else np.zeros((0,), dtype=np.uint8)
        L1_pidx_all = np.concatenate(all_l1_page_idx, axis=0) if all_l1_page_idx else np.zeros((0,), dtype=np.int32)
        train_idx, val_idx = _stratified_train_val_split(y_all, val_fraction=val_fraction, seed=seed)
        from omr_tree_v2_model import get_active_conformance_provenance as _get_active_prov
        _prov = _get_active_prov()
        _emit_progress(f"[GEN/NPZ] Packing {len(X_all):,} L2 crops + {len(l0_pages):,} L0 pages -> {npz_path}...")
        np.savez_compressed(
            npz_path,
            X=X_all,
            conformance_schema_version=np.array([_prov["conformance_schema_version"]], dtype="U32"),
            conformance_sha256=np.array([_prov["conformance_sha256"]], dtype="U64"),
            target_model_version=np.array([_prov["model_version"]], dtype="U64"),
            y=y_all,
            origin=orig_all,
            leaf_page_idx=leaf_pidx_all,
            train_idx=train_idx,
            val_idx=val_idx,
            L0=L0_all,
            L0_mask=L0_mask_all,
            L1_tiles=L1_tiles_all,
            L1_route_y=L1_route_all,
            L1_ctc_targets=L1_ctc_t_all,
            L1_ctc_lengths=L1_ctc_l_all,
            L1_page_idx=L1_pidx_all,
        )
        per_class = {
            TIER2A_CLASSES_64[int(c)]: int(cnt)
            for c, cnt in zip(*np.unique(y_all, return_counts=True))
            if 0 <= int(c) < len(TIER2A_CLASSES_64)
        } if len(y_all) else {}
        out_summary["npz_path"] = npz_path
        out_summary["npz_l2_crops"] = int(len(X_all))
        out_summary["npz_l0_pages"] = int(len(L0_all))
        out_summary["npz_l1_tiles"] = int(len(L1_tiles_all))
        out_summary["npz_l1_ctc_text_tiles"] = int(np.sum(L1_ctc_l_all > 0))
        out_summary["train_count"] = int(len(train_idx))
        out_summary["val_count"] = int(len(val_idx))
        out_summary["ch0_mean"] = round(float(X_all[..., 0].mean()), 3) if len(X_all) else 0.0
        out_summary["ch1_mean"] = round(float(X_all[..., 1].mean()), 3) if len(X_all) else 0.0
        out_summary["per_class_counts"] = per_class

    audit_path = os.path.join(out_dir, "dataset_audit.json")
    with open(audit_path, "w", encoding="utf-8") as af:
        json.dump(out_summary, af, indent=2, sort_keys=True)
    out_summary["audit_path"] = audit_path
    return out_summary


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Hierarchical Multi-Engraver SVG Tree Factory (Phase 2/3)")
    ap.add_argument("--out-dir", required=True, help="Output directory for JSONL manifests, audit JSON & optional NPZ")
    ap.add_argument("--pages-per-bucket", type=int, default=2, help="Procedural stress pages per CWMN bucket")
    ap.add_argument("--organic-dir", default=None, help="Optional directory of CC0 .mei/.xml/.musicxml/.mxl scores")
    ap.add_argument("--max-pages-per-organic", type=int, default=4, help="Max pages rendered per organic score")
    ap.add_argument("--imslp-textures-dir", default=None, help="Optional directory of PDF/image scans for real paper texture bank")
    ap.add_argument("--urtext-crops-npz", default=None, help="Optional native Urtext 05_glyphs.js 64x48x2 NPZ to mix in")
    ap.add_argument("--val-fraction", type=float, default=0.15, help="Stratified validation split fraction")
    ap.add_argument("--emit-npz", action="store_true", help="Rasterize pages, apply paper degradation, and export 64x48x2 L2 + 256x352 L0 NPZ")
    ap.add_argument("--lilypond-pages-per-bucket", type=int, default=0, help="Procedural LilyPond (Emmentaler) pages per stress bucket (requires lilypond on PATH)")
    ap.add_argument("--abc-pages-per-bucket", type=int, default=0, help="Procedural ABC (abc2svg/abcm2ps) pages per stress bucket (requires abc2svg or abcm2ps on PATH)")
    ap.add_argument("--vexflow-pages-per-bucket", type=int, default=0, help="Procedural VexFlow SVG pages per stress bucket (requires node + vexflow + jsdom)")
    ap.add_argument("--musescore-pages-per-bucket", type=int, default=0, help="Procedural MuseScore 4 CLI pages per stress bucket (requires mscore on PATH)")
    ap.add_argument("--smufl-fonts-dir", default=None, help="Directory of fetched SIL OFL 1.1 SMuFL fonts (.otf + metadata .json) registered at runtime via registerMusicFontFile")
    ap.add_argument("--verovio-resource-path", default=None, help="Optional Verovio resourcePath override")
    ap.add_argument("--fonts", nargs="*", default=None, help="Optional list of Verovio SMuFL font names (default: Bravura Leipzig + all discovered --smufl-fonts-dir fonts)")
    ap.add_argument("--workers", type=int, default=0, help="Parallel CPU workers (0 = all available CPUs)")
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args(argv)
    summary = generate_stress_dataset(
        args.out_dir,
        num_pages_per_bucket=args.pages_per_bucket,
        seed=args.seed,
        emit_npz=args.emit_npz,
        organic_dir=args.organic_dir,
        max_pages_per_organic=args.max_pages_per_organic,
        imslp_textures_dir=args.imslp_textures_dir,
        urtext_crops_npz=args.urtext_crops_npz,
        fonts=tuple(args.fonts) if args.fonts else BUNDLED_OFL_FONTS,
        val_fraction=args.val_fraction,
        lilypond_pages_per_bucket=args.lilypond_pages_per_bucket,
        abc_pages_per_bucket=args.abc_pages_per_bucket,
        vexflow_pages_per_bucket=args.vexflow_pages_per_bucket,
        musescore_pages_per_bucket=args.musescore_pages_per_bucket,
        verovio_resource_path=args.verovio_resource_path,
        smufl_fonts_dir=args.smufl_fonts_dir,
        workers=args.workers,
    )
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
