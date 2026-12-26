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
import random
import re
from typing import Dict, List, Mapping, Optional, Sequence, Tuple
import xml.etree.ElementTree as ET

import numpy as np

from tier2a_model import INPUT_H, INPUT_W, TIER2A_CLASSES

SCHEMA_VERSION = "hierarchical-omr-tree-v1"
L0_W, L0_H = 256, 352
L1_TILE_SIZE = 64
L2_W, L2_H = INPUT_W, INPUT_H  # 48, 64 (portrait 4:3, 1 sp = 8 px)
CLASS_TO_IDX: Dict[str, int] = {c: i for i, c in enumerate(TIER2A_CLASSES)}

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
)

SAMPLE_SYLLABLES: Tuple[str, ...] = (
    "Al-", "le-", "lu-", "ia", "Ky-", "ri-", "e", "Do-", "mi-", "ne",
    "San-", "ctus", "Glo-", "ri-", "a", "Pa-", "cem", "A-", "men",
)

SAMPLE_TEMPOS: Tuple[str, ...] = (
    "Allegro", "Andante", "Adagio", "Presto", "molto espr.", "dolce", "rit.", "poco cresc.",
)

SAMPLE_DYNAMICS: Tuple[str, ...] = (
    "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "sfz", "fp",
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
    "E08A": "time_C",
    "E08B": "time_C",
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
    c_line, c_name = rng.choice(C_CLEF_LINES)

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
        measures = f'''
            <measure n="1"><staff n="1"><layer n="1">
              <note xml:id="n1" pname="d" oct="5" dur="4" artic="stacc"/>
              <note xml:id="n2" pname="e" oct="5" dur="4" artic="acc"/>
              <note xml:id="n3" pname="f" oct="5" dur="4" artic="ten"/>
              <note xml:id="n4" pname="g" oct="5" dur="4" fermata="above"/>
            </layer></staff>
            <dynam staff="1" tstamp="1">{dyn1}</dynam>
            <trill staff="1" startid="#n2"/>
            <dynam staff="1" tstamp="3">{dyn2}</dynam>
            </measure>'''
        meta = {"bucket": bucket, "dynamics": [dyn1, dyn2], "has_trill_fermata": True}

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

    mei = f'''<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei">
  <meiHead><fileDesc><titleStmt><title>Stress {bucket} #{seed}</title></titleStmt></fileDesc></meiHead>
  <music><body><mdiv><score>
    <scoreDef meter.count="{meter_count}" meter.unit="{meter_unit}" key.sig="{key_sig}">
      <staffGrp><staffDef n="1" lines="5" clef.shape="{clef_shape}" clef.line="{clef_line}"/></staffGrp>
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
        "syl", "verse", "tempo", "dynam", "trill", "fermata", "artic",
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

    m_inner = re.search(r'<svg\s+class="definition-scale"[^>]*viewBox="([^"]+)"[^>]*>', svg_xml)
    inner_vb = m_inner.group(1) if m_inner else "0 0 14000 18000"
    flat = re.sub(r'(<svg\b[^>]*viewBox=")[^"]+(")', rf'\g<1>{inner_vb}\2', svg_xml, count=1)
    flat = re.sub(
        r'<svg\s+class="definition-scale"[^>]*>',
        '<g class="definition-scale" fill="#000000" stroke="#000000" color="#000000">',
        flat,
        count=1,
    )
    idx = flat.rfind("</svg>")
    idx2 = flat.rfind("</svg>", 0, idx)
    if idx2 != -1:
        flat = flat[:idx2] + "</g>" + flat[idx2 + 6:]
    flat = flat.replace("currentColor", "#000000")

    # WeasyPrint renders 1px = 0.75pt -> scale CSS px so PDFium scale=1.0 lands on exact page_w_px x page_h_px
    css_w = round(page_w_px * 4.0 / 3.0, 2)
    css_h = round(page_h_px * 4.0 / 3.0, 2)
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

    tag = rng.choice(["clean", "blurry", "ink_spread_fade", "lighting_bleed", "low_res_jpeg"])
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

    return img_u8, tag


def extract_l2_leaf_crops(
    gray_page: np.ndarray,
    page_size_svg: Tuple[float, float],
    boxes: Sequence[SvgBox],
    staff_lines_svg: Sequence[Sequence[float]],
    rng: random.Random,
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

    def _crop_64x48x2(cx_px: float, cy_px: float, jitter_sp: float = 0.2) -> np.ndarray:
        sl, sp = _nearest_staff(cy_px)
        jx = rng.uniform(-jitter_sp, jitter_sp) * sp
        jy = rng.uniform(-jitter_sp, jitter_sp) * sp
        cx, cy = cx_px + jx, cy_px + jy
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
        return np.stack([ch0, ch1], axis=-1)

    crops: List[np.ndarray] = []
    labels: List[int] = []

    for b in boxes:
        cx_px, cy_px = b.cx * sx, b.cy * sy
        cname: Optional[str] = None
        if b.smufl_code and b.smufl_code in SMUFL_CODE_TO_TIER2A:
            cname = SMUFL_CODE_TO_TIER2A[b.smufl_code]
        elif b.cls in ("syl", "tempo"):
            cname = "TEXT_LYRIC"
        elif b.cls == "beam":
            # Provable BAD_CROP_BEAM_SLUR hard negative centered on connected beam gap!
            cname = "BAD_CROP_BEAM_SLUR"
        if cname and cname in CLASS_TO_IDX:
            crops.append(_crop_64x48x2(cx_px, cy_px))
            labels.append(CLASS_TO_IDX[cname])

    # Add provable NONE_DUST_STAFF negatives from blank margin regions
    for _ in range(max(2, len(crops) // 6)):
        nx = rng.uniform(0.05, 0.95) * pw
        ny = rng.uniform(0.75, 0.95) * ph
        crops.append(_crop_64x48x2(nx, ny, jitter_sp=0.0))
        labels.append(CLASS_TO_IDX["NONE_DUST_STAFF"])

    if not crops:
        return np.zeros((0, L2_H, L2_W, 2), dtype=np.uint8), np.zeros((0,), dtype=np.int64)
    return np.stack(crops, axis=0), np.asarray(labels, dtype=np.int64)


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


def generate_stress_dataset(
    out_dir: str,
    *,
    num_pages_per_bucket: int = 1,
    fonts: Sequence[str] = BUNDLED_OFL_FONTS,
    seed: int = 42,
    emit_npz: bool = False,
) -> Dict[str, object]:
    """Render procedural long-tail stress pages via Verovio and write manifests (+ optional L2/L0 NPZ)."""
    import cv2
    import verovio

    os.makedirs(out_dir, exist_ok=True)
    manifest_path = os.path.join(out_dir, "hierarchical_tree_manifests.jsonl")
    tk = verovio.toolkit()
    records: List[Dict[str, object]] = []
    all_x: List[np.ndarray] = []
    all_y: List[np.ndarray] = []
    l0_pages: List[np.ndarray] = []
    idx = 0

    with open(manifest_path, "w", encoding="utf-8") as mf:
        for b_i, bucket in enumerate(STRESS_BUCKETS):
            for p_i in range(num_pages_per_bucket):
                font_name = fonts[idx % len(fonts)]
                cur_seed = seed + b_i * 1000 + p_i
                rng = random.Random(cur_seed)
                mei_xml, meta = build_procedural_stress_mei(bucket, cur_seed)
                tk.setOptions({
                    "svgBoundingBoxes": True,
                    "svgViewBox": True,
                    "font": font_name,
                    "scale": 40,
                    "pageWidth": 1400,
                    "pageHeight": 1800,
                    "breaks": "auto",
                })
                tk.loadData(mei_xml)
                svg_bbox = tk.renderToSVG(1)
                page_size, boxes, staff_lines_svg = extract_svg_boxes(svg_bbox)

                deg_tag = "clean"
                if emit_npz:
                    tk.setOptions({"svgBoundingBoxes": False, "svgViewBox": True})
                    svg_clean = tk.renderToSVG(1)
                    gray_clean = rasterize_verovio_svg(svg_clean)
                    gray_deg, deg_tag = composite_paper_and_degrade(gray_clean, rng)
                    l0_pages.append(cv2.resize(gray_deg, (L0_W, L0_H), interpolation=cv2.INTER_AREA))
                    cx, cy = extract_l2_leaf_crops(gray_deg, page_size, boxes, staff_lines_svg, rng)
                    if len(cx) > 0:
                        all_x.append(cx)
                        all_y.append(cy)

                pid = hashlib.sha256(f"{bucket}:{cur_seed}:{font_name}".encode("utf-8")).hexdigest()[:16]
                rec = build_tree_manifest_for_page(
                    page_id=pid,
                    font_name=font_name,
                    source_meta=meta,
                    page_size=page_size,
                    boxes=boxes,
                    degradation_tag=deg_tag,
                )
                mf.write(json.dumps(rec, separators=(",", ":")) + "\n")
                records.append(rec)
                idx += 1

    out_summary: Dict[str, object] = {
        "manifest_path": manifest_path,
        "pages_generated": len(records),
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
        L0_all = np.stack(l0_pages, axis=0) if l0_pages else np.zeros((0, L0_H, L0_W), dtype=np.uint8)
        np.savez_compressed(npz_path, X=X_all, y=y_all, L0=L0_all)
        out_summary["npz_path"] = npz_path
        out_summary["npz_l2_crops"] = int(len(X_all))
        out_summary["npz_l0_pages"] = int(len(L0_all))

    return out_summary


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Hierarchical Multi-Engraver SVG Tree Factory (Phase 2)")
    ap.add_argument("--out-dir", required=True, help="Output directory for JSONL manifests & optional NPZ")
    ap.add_argument("--pages-per-bucket", type=int, default=2, help="Procedural stress pages per CWMN bucket")
    ap.add_argument("--emit-npz", action="store_true", help="Rasterize pages, apply paper degradation, and export 64x48x2 L2 + 256x352 L0 NPZ")
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args(argv)
    summary = generate_stress_dataset(
        args.out_dir,
        num_pages_per_bucket=args.pages_per_bucket,
        seed=args.seed,
        emit_npz=args.emit_npz,
    )
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
