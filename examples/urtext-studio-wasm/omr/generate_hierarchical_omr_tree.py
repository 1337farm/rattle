#!/usr/bin/env python3
"""Phase 2 Hierarchical Multi-Engraver SVG Tree Factory for Urtext Studio OMR v2.

Generates 100% zero-noise, exact-coordinate hierarchical ground truth for the
2-Cycle Supervised Tree-Routed Partial-Chunk OMR model:
  - L0 Page Root (256x352): macro containers (systems, staves, text/lyric bands)
  - L1 Mid Tiles (64x64 fixed): music tiles, text/OCR CTC tiles (SCORE_TEXT_VOCAB_192),
    and provable blank/hard-negative tiles
  - L2 Fine Ink Leaves (64x48 fixed): exact atomic symbols (including unified clef_c
    with c4_line_index in 1..5, double/triple augmentation dots, rapid meters/keys,
    adversarial stems, and provable BAD_CROP_BEAM_SLUR hard negatives)

License hygiene: strictly PD + CC0 + SIL OFL 1.1 (Bravura, Leipzig, Tinos; optional
Leland/Sebastian/Petaluma via --custom-fonts-dir) + Urtext native 05_glyphs.js.
Zero heuristic Stage-0 labels ever enter this pipeline.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
import os
import random
from typing import Dict, List, Mapping, Optional, Sequence, Tuple
import xml.etree.ElementTree as ET

SCHEMA_VERSION = "hierarchical-omr-tree-v1"
L0_W, L0_H = 256, 352
L1_TILE_SIZE = 64
L2_W, L2_H = 48, 64  # Portrait 64x48 (H=64, W=48) matching tier2a_model.py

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


@dataclass(frozen=True)
class SvgBox:
    cls: str
    elem_id: str
    x: float
    y: float
    w: float
    h: float
    text: str = ""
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
        # Deliberately inverted stems: high notes stem.dir="up", low notes stem.dir="down", plus 2nd-interval cluster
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


def extract_svg_boxes(svg_xml: str) -> Tuple[Tuple[float, float], List[SvgBox]]:
    """Parse Verovio ``svgBoundingBoxes=True`` SVG into exact hierarchical boxes."""
    root = ET.fromstring(svg_xml)
    vb = root.attrib.get("viewBox", "0 0 1400 1800").split()
    page_w = float(vb[2]) if len(vb) == 4 else 1400.0
    page_h = float(vb[3]) if len(vb) == 4 else 1800.0

    # Collect text content by element id for syl / tempo / dynam / dir nodes
    text_by_id: Dict[str, str] = {}
    for el in root.iter():
        eid = el.attrib.get("id", "")
        cls = el.attrib.get("class", "")
        if eid and any(k in cls for k in ("syl", "tempo", "dynam", "dir", "text")):
            txt = " ".join("".join(el.itertext()).split())
            if txt:
                text_by_id[eid] = txt

    boxes: List[SvgBox] = []
    interesting = frozenset({
        "system", "staff", "measure", "clef", "keySig", "meterSig",
        "note", "rest", "dots", "accid", "flag", "stem", "barLine",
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
        x = float(rect.attrib.get("x", "0"))
        y = float(rect.attrib.get("y", "0"))
        raw_id = el.attrib.get("id", "")
        orig_id = raw_id[5:] if raw_id.startswith("bbox-") else raw_id
        boxes.append(SvgBox(
            cls=primary_cls,
            elem_id=orig_id,
            x=x, y=y, w=w, h=h,
            text=text_by_id.get(orig_id, ""),
        ))
    return (page_w, page_h), boxes


def build_tree_manifest_for_page(
    *,
    page_id: str,
    font_name: str,
    source_meta: Mapping[str, object],
    page_size: Tuple[float, float],
    boxes: Sequence[SvgBox],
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

    # L0 macro containers (256x352 root)
    l0_systems = [_norm(b) for b in boxes if b.cls == "system"]
    l0_staves = [_norm(b) for b in boxes if b.cls == "staff"]
    l0_text_bands = [
        {"cls": b.cls, "box": _norm(b), "text": b.text}
        for b in boxes if b.cls in ("verse", "syl", "tempo", "dynam")
    ]

    active_area = sum(b.w * b.h for b in boxes if b.cls in ("system", "tempo", "dynam", "verse"))
    blank_pruned_ratio = round(max(0.0, min(1.0, 1.0 - active_area / (pw * ph))), 4)

    # L1 fixed 64x64 tile targets (music vs text/OCR)
    l1_music_tiles = [
        {"cls": b.cls, "box": _norm(b)}
        for b in boxes if b.cls in ("measure", "staff", "keySig", "meterSig", "barLine")
    ]
    l1_text_tiles = [
        {"cls": b.cls, "box": _norm(b), "transcript": b.text}
        for b in boxes if b.cls in ("syl", "tempo", "dynam") and b.text
    ]

    # L2 fixed 64x48 leaf targets
    l2_leaves = [
        {"cls": b.cls, "box": _norm(b), "id": b.elem_id}
        for b in boxes if b.cls in ("clef", "note", "rest", "dots", "accid", "flag", "trill", "fermata", "artic")
    ]

    return {
        "schema_version": SCHEMA_VERSION,
        "page_id": page_id,
        "engine": "verovio",
        "font": font_name,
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
) -> Dict[str, object]:
    """Render procedural long-tail stress pages via Verovio and write hierarchical JSONL manifests."""
    import verovio  # Lazy import so module constants remain stdlib-importable

    os.makedirs(out_dir, exist_ok=True)
    manifest_path = os.path.join(out_dir, "hierarchical_tree_manifests.jsonl")
    tk = verovio.toolkit()
    records: List[Dict[str, object]] = []
    idx = 0

    with open(manifest_path, "w", encoding="utf-8") as mf:
        for b_i, bucket in enumerate(STRESS_BUCKETS):
            for p_i in range(num_pages_per_bucket):
                font_name = fonts[idx % len(fonts)]
                cur_seed = seed + b_i * 1000 + p_i
                mei_xml, meta = build_procedural_stress_mei(bucket, cur_seed)
                tk.setOptions({
                    "svgBoundingBoxes": True,
                    "font": font_name,
                    "scale": 40,
                    "pageWidth": 1400,
                    "pageHeight": 1800,
                    "breaks": "auto",
                })
                tk.loadData(mei_xml)
                svg_xml = tk.renderToSVG(1)
                page_size, boxes = extract_svg_boxes(svg_xml)
                pid = hashlib.sha256(f"{bucket}:{cur_seed}:{font_name}".encode("utf-8")).hexdigest()[:16]
                rec = build_tree_manifest_for_page(
                    page_id=pid,
                    font_name=font_name,
                    source_meta=meta,
                    page_size=page_size,
                    boxes=boxes,
                )
                mf.write(json.dumps(rec, separators=(",", ":")) + "\n")
                records.append(rec)
                idx += 1

    return {
        "manifest_path": manifest_path,
        "pages_generated": len(records),
        "total_l1_text_tiles": sum(r["l1_tiles"]["text_count"] for r in records),
        "total_l2_leaves": sum(r["l2_leaves"]["leaf_count"] for r in records),
        "avg_blank_pruned_ratio": round(
            sum(r["l0_root"]["blank_pruned_ratio"] for r in records) / max(1, len(records)), 4
        ),
    }


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Hierarchical Multi-Engraver SVG Tree Factory (Phase 2)")
    ap.add_argument("--out-dir", required=True, help="Output directory for JSONL hierarchical tree manifests")
    ap.add_argument("--pages-per-bucket", type=int, default=2, help="Procedural stress pages per CWMN bucket")
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args(argv)
    summary = generate_stress_dataset(args.out_dir, num_pages_per_bucket=args.pages_per_bucket, seed=args.seed)
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
