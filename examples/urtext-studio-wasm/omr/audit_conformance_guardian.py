#!/usr/bin/env python3
"""Anti-Cheat Conformance Audit Guardian for Urtext Studio OMR v2.1.

Prevents silent feature omissions and rubber-stamped `OMR_CONFORMANCE.json` flags by:
  1. Executing EVERY live training bucket in `generate_hierarchical_omr_tree.py` and
     asserting real MEI markup, SVG box extraction, L0 non-blank mask retention, and
     L2 class mapping (zero self-reported strings trusted).
  2. Auditing `OMR_CONFORMANCE.json` (`894` items / `25` categories) for the
     rubber-stamp disconnect (`training_gen == "implemented"` on `status == "gap"` items
     that are not emitted by the live training generator `run_omr_v2_auto.sh` runs).
  3. Optional `--npz <path>` dataset census gate verifying minimum sample counts for
     required L2 classes, L0 grid masks, and L1 CTC tiles before GPU training begins.

Exit codes:
  0 — All live training probes passed (and `--strict` / `--npz` gates passed).
  1 — At least one live probe failed, a cheat/drop was detected, or a census gate failed.
"""

from __future__ import annotations

import argparse
import collections
import json
import os
import random
import sys
import time
from pathlib import Path
from typing import Dict, List, Mapping, Sequence, Tuple

import numpy as np

THIS_DIR = Path(__file__).resolve().parent
if str(THIS_DIR) not in sys.path:
    sys.path.insert(0, str(THIS_DIR))

from generate_hierarchical_omr_tree import (
    STRESS_BUCKETS,
    SvgBox,
    build_l0_grid_mask,
    build_procedural_stress_mei,
    extract_l2_leaf_crops,
    extract_svg_boxes,
)
from tier2a_model import TIER2A_CLASSES_64

CONFORMANCE_JSON = THIS_DIR / "OMR_CONFORMANCE.json"

# Required executable probes against the LIVE training generator (`generate_hierarchical_omr_tree.py`)
# Tuple: (probe_id, bucket, seed, required_mei_substrings, svg_cls, expect_l0_nonblank, expect_l2_cls)
LIVE_TRAINING_PROBES: Tuple[Tuple[str, str, int, Tuple[str, ...], str, int | None, str | None], ...] = (
    ("rhythm_double_dot", "rhythm_dots_tuplets", 40, ('dots="2"',), "dots", None, "OTHER_SYMBOL"),
    ("rhythm_tuplet", "rhythm_dots_tuplets", 40, ("<tuplet",), "note", 0, None),
    ("rhythm_breve", "rhythm_dots_tuplets", 40, ('dur="breve"',), "note", 0, None),
    ("clef_c", "clefs_keys_accidentals", 40, ('<clef shape="C"',), "clef", 0, None),
    ("clef_f", "clefs_keys_accidentals", 40, ('<clef shape="F"',), "clef", 0, None),
    ("acc_double_sharp", "clefs_keys_accidentals", 40, ('accid="ss"',), "accid", 0, None),
    ("acc_double_flat", "clefs_keys_accidentals", 40, ('accid="ff"',), "accid", 0, None),
    ("acc_natural", "clefs_keys_accidentals", 40, ('accid="n"',), "accid", 0, None),
    ("meter_pickup_m0", "extreme_meter_changes", 40, ('<measure n="0" metcon="false">',), "measure", 0, None),
    ("meter_rest", "extreme_meter_changes", 40, ("<rest ",), "rest", 0, None),
    ("poly_opposing_stems", "adversarial_stems_polyphony", 40, ('stem.dir="up"', 'stem.dir="down"'), "note", 0, None),
    ("poly_chord_2nd", "adversarial_stems_polyphony", 40, ("<chord", '<layer n="2">'), "note", 0, None),
    ("dyn_mark", "ornaments_dynamics", 40, ("<dynam ",), "dynam", 1, "dyn_sfz_fp"),
    ("hairpin_cres_niente", "ornaments_dynamics", 40, ('<hairpin ', 'form="cres"', 'niente="true"'), "hairpin", 0, "hairpin_niente"),
    ("hairpin_dim", "ornaments_dynamics", 40, ('<hairpin ', 'form="dim"'), "hairpin", 0, "hairpin_dim"),
    ("orn_trill_fermata", "ornaments_dynamics", 40, ("<trill ", 'fermata="above"'), "trill", None, "OTHER_SYMBOL"),
    ("artic_stacc_acc_ten", "ornaments_dynamics", 40, ('artic="stacc"', 'artic="acc"', 'artic="ten"'), "artic", None, "artic_stacc"),
    ("repeats_barlines", "lyrics_tempo_repeats", 40, ('left="rptstart"', 'right="rptend"'), "barLine", None, None),
    ("lyrics_syllables", "lyrics_tempo_repeats", 40, ("<verse ", "<syl>"), "syl", 1, "TEXT_LYRIC"),
    ("tempo_expression", "lyrics_tempo_repeats", 40, ("<tempo ",), "tempo", 1, "TEXT_LYRIC"),
    ("multipart_grand_staff_brace", "grand_staff_piano", 40, ('symbol="brace"', 'bar.thru="true"', '<staffDef n="2"', '<staff n="2"'), "staff", 0, None),
    ("multipart_satb_bracket", "satb_choir_bracket", 42, ('symbol="bracket"', 'bar.thru="true"', '<staffDef n="4"', '<staff n="4"', "<verse ", "<syl>"), "staff", 0, None),
    ("multipart_trio_organ_nested", "trio_organ_mixed", 40, ('symbol="bracket"', 'symbol="brace"', 'bar.thru="true"', '<staffDef n="3"', '<staff n="3"'), "staff", 0, None),
)

REQUIRED_MULTIPART_TOPOLOGIES: Tuple[str, ...] = (
    "grand_staff_piano",
    "satb_choir_bracket",
    "trio_organ_mixed",
)

# Minimum class counts enforced when auditing a packed training NPZ with `--npz`
REQUIRED_NPZ_CLASSES: Tuple[str, ...] = (
    "clef_treble",
    "clef_bass",
    "clef_c",
    "acc_#",
    "acc_b",
    "acc_n",
    "nh_solid",
    "rest_4",
    "dyn_p",
    "dyn_f",
    "dyn_mp_mf",
    "dyn_pp_ppp",
    "dyn_ff_fff",
    "dyn_sfz_fp",
    "hairpin_cres",
    "hairpin_dim",
    "hairpin_niente",
    "OTHER_SYMBOL",
    "TEXT_LYRIC",
)


def run_live_training_probes() -> Dict[str, object]:
    """Execute every probe directly against `generate_hierarchical_omr_tree.py`."""
    failures: List[str] = []
    passed = 0
    mei_cache: Dict[Tuple[str, int], str] = {}
    blank_page = np.full((300, 300), 255, dtype=np.uint8)
    staff_lines = [[60.0, 68.0, 76.0, 84.0, 92.0]]

    # Verify every STRESS_BUCKET is probed at least once
    probed_buckets = {p[1] for p in LIVE_TRAINING_PROBES}
    for b in STRESS_BUCKETS:
        if b not in probed_buckets:
            failures.append(f"UNPROBED_BUCKET: STRESS_BUCKET '{b}' has zero executable probes")

    for pid, bucket, seed, req_substrings, svg_cls, exp_l0, exp_l2 in LIVE_TRAINING_PROBES:
        key = (bucket, seed)
        if key not in mei_cache:
            mei, _meta = build_procedural_stress_mei(bucket, seed)
            mei_cache[key] = mei
        mei = mei_cache[key]

        missing_toks = [tok for tok in req_substrings if tok not in mei]
        if missing_toks:
            failures.append(f"{pid}: missing MEI markup {missing_toks} in bucket '{bucket}' (seed={seed})")
            continue

        # Probe SVG box extraction
        synth_svg = (
            '<svg viewBox="0 0 400 200"><g class="definition-scale" viewBox="0 0 400 200">'
            f'<g class="{svg_cls} bounding-box" id="{pid}"><rect x="40" y="100" width="80" height="20"/></g>'
            '</g></svg>'
        )
        _, boxes, _ = extract_svg_boxes(synth_svg)
        matched = [b for b in boxes if b.cls == svg_cls]
        if not matched:
            failures.append(f"{pid}: extract_svg_boxes() silently dropped class '{svg_cls}'")
            continue

        # Probe L0 non-blank retention
        probe_box = SvgBox(
            cls=svg_cls,
            elem_id=pid,
            x=40.0,
            y=100.0,
            w=80.0,
            h=20.0,
            text="sfz" if svg_cls in ("dynam", "syl", "tempo") else None,
        )
        if exp_l0 is not None:
            mask = build_l0_grid_mask((400.0, 200.0), [probe_box])
            if not bool(np.any(mask == exp_l0)):
                failures.append(f"{pid}: build_l0_grid_mask() failed to paint '{svg_cls}' as label={exp_l0}")
                continue

        # Probe L2 leaf retention
        if exp_l2 is not None:
            _, ly_y = extract_l2_leaf_crops(blank_page, (300.0, 300.0), [probe_box], staff_lines, random.Random(11))
            mapped = {TIER2A_CLASSES_64[int(c)] for c in ly_y.tolist()}
            if exp_l2 not in mapped:
                failures.append(f"{pid}: extract_l2_leaf_crops() expected '{exp_l2}', got {sorted(mapped)}")
                continue

        passed += 1

    # Hard-fail if any STRESS_BUCKETS entry lacks an executable probe
    probed_buckets = {row[1] for row in LIVE_TRAINING_PROBES}
    for b in STRESS_BUCKETS:
        if b not in probed_buckets:
            failures.append(f"BUCKET_UNPROBED: '{b}' in STRESS_BUCKETS has no probe in LIVE_TRAINING_PROBES")
    for req_b in REQUIRED_MULTIPART_TOPOLOGIES:
        if req_b not in STRESS_BUCKETS:
            failures.append(f"MISSING_REQUIRED_TOPOLOGY: '{req_b}' is missing from STRESS_BUCKETS")

    # Verify LilyPond multi-part parity
    try:
        from generate_lilypond_omr_tree import build_procedural_lilypond_source
        lp_checks = (
            ("grand_staff_piano", 40, (r"\new PianoStaff",)),
            ("satb_choir_bracket", 42, (r"\new ChoirStaff", r"\new Lyrics")),
            ("trio_organ_mixed", 40, (r"\new PianoStaff", r"\clef bass")),
        )
        for bucket, seed, reqs in lp_checks:
            ly_src, _ = build_procedural_lilypond_source(bucket, seed)
            for needle in reqs:
                if needle not in ly_src:
                    failures.append(f"lilypond_{bucket}: missing '{needle}' in generated LilyPond source")
    except Exception as exc:
        failures.append(f"lilypond_multipart_check_error: {exc}")

    return {
        "probes_passed": passed,
        "probes_total": len(LIVE_TRAINING_PROBES),
        "failures": failures,
    }


def audit_conformance_json(conf: Mapping[str, object]) -> Dict[str, object]:
    """Detect rubber-stamped `training_gen == 'implemented'` flags vs real `status`."""
    total_items = 0
    status_counts: collections.Counter[str] = collections.Counter()
    tg_counts: collections.Counter[str] = collections.Counter()
    rubber_stamped_gaps: List[str] = []
    rubber_stamped_partials: List[str] = []

    for cat in conf.get("categories", []):
        if not isinstance(cat, Mapping):
            continue
        for item in cat.get("items", []):
            if not isinstance(item, Mapping):
                continue
            total_items += 1
            st = str(item.get("status", "missing"))
            tg = str(item.get("training_gen", "missing"))
            status_counts[st] += 1
            tg_counts[tg] += 1
            iid = str(item.get("id", "?"))
            if tg == "implemented" and st == "gap":
                rubber_stamped_gaps.append(iid)
            elif tg == "implemented" and st == "partial":
                rubber_stamped_partials.append(iid)

    return {
        "schema_version": conf.get("schema_version"),
        "total_items": total_items,
        "status_counts": dict(status_counts),
        "training_gen_counts": dict(tg_counts),
        "rubber_stamped_gap_count": len(rubber_stamped_gaps),
        "rubber_stamped_partial_count": len(rubber_stamped_partials),
        "rubber_stamped_gap_sample": rubber_stamped_gaps[:12],
    }


def audit_dataset_npz(npz_path: str, *, min_per_class: int = 1) -> Dict[str, object]:
    """Verify a packed training NPZ has zero silently dropped required classes."""
    data = np.load(npz_path)
    y_keys = [k for k in ("y_tr", "y") if k in data.files]
    if not y_keys:
        return {"ok": False, "failures": [f"NPZ {npz_path} missing y_tr/y label array"], "class_counts": {}}
    y = np.asarray(data[y_keys[0]]).reshape(-1)
    counts = {TIER2A_CLASSES_64[i]: int(np.sum(y == i)) for i in range(len(TIER2A_CLASSES_64))}
    failures: List[str] = []
    for cname in REQUIRED_NPZ_CLASSES:
        c = counts.get(cname, 0)
        if c < min_per_class:
            failures.append(f"NPZ_CLASS_DROP: '{cname}' has {c} samples (< min {min_per_class})")
    for req_arr in ("L0", "L0_mask", "L1_tiles", "L1_route_y", "L1_ctc_targets", "L1_ctc_lengths"):
        if req_arr not in data.files or len(data[req_arr]) == 0:
            failures.append(f"NPZ_MISSING_HEAD: '{req_arr}' missing or empty")
    return {"ok": len(failures) == 0, "failures": failures, "class_counts": counts, "total_crops": int(len(y))}


def audit_manifest_buckets(manifest_path: str, *, min_pages_per_bucket: int = 1) -> Dict[str, object]:
    """Deterministically prove every STRESS_BUCKETS entry landed in the generated manifest JSONL."""
    counts: collections.Counter[str] = collections.Counter()
    total = 0
    with open(manifest_path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            rec = json.loads(line)
            total += 1
            b = str(rec.get("bucket", ""))
            if b:
                counts[b] += 1
    failures = []
    for b in STRESS_BUCKETS:
        if counts[b] < min_pages_per_bucket:
            failures.append(f"BUCKET_COUNT_DROP: '{b}' has {counts[b]} pages (< min {min_pages_per_bucket})")
    return {"ok": len(failures) == 0, "total_pages": total, "bucket_counts": dict(counts), "failures": failures}


def main(argv: Sequence[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Anti-cheat OMR_CONFORMANCE audit guardian")
    ap.add_argument("--conformance-json", default=str(CONFORMANCE_JSON))
    ap.add_argument("--npz", default=None, help="Optional packed training NPZ to census-check")
    ap.add_argument("--min-per-class", type=int, default=1, help="Minimum samples per required class in --npz")
    ap.add_argument("--strict-json", action="store_true", help="Fail if any status=='gap' item claims training_gen=='implemented'")
    ap.add_argument("--manifest-jsonl", default=None, help="Optional generation manifest JSONL for per-bucket count proof")
    ap.add_argument("--min-pages-per-bucket", type=int, default=1, help="Minimum rendered pages required per STRESS_BUCKETS entry")
    ap.add_argument("--report-json", default=None, help="Optional path to write full JSON audit report")
    args = ap.parse_args(argv)

    with open(args.conformance_json, "r", encoding="utf-8") as f:
        conf = json.load(f)

    probe_rep = run_live_training_probes()
    json_rep = audit_conformance_json(conf)
    report: Dict[str, object] = {
        "live_training_probes": probe_rep,
        "conformance_json_audit": json_rep,
    }

    ok = len(probe_rep["failures"]) == 0
    if args.strict_json and json_rep["rubber_stamped_gap_count"] > 0:
        ok = False
    if args.npz:
        npz_rep = audit_dataset_npz(args.npz, min_per_class=args.min_per_class)
        report["npz_census"] = npz_rep
        if not npz_rep["ok"]:
            ok = False
    if args.manifest_jsonl:
        mf_rep = audit_manifest_buckets(args.manifest_jsonl, min_pages_per_bucket=args.min_pages_per_bucket)
        report["manifest_bucket_census"] = mf_rep
        if not mf_rep["ok"]:
            ok = False

    if args.report_json:
        os.makedirs(os.path.dirname(os.path.abspath(args.report_json)), exist_ok=True)
        with open(args.report_json, "w", encoding="utf-8") as f:
            json.dump(report, f, indent=2)

    _t0_wall = float(os.environ["OMR_RUN_T0"]) if os.environ.get("OMR_RUN_T0", "").isdigit() else time.time()
    def _ts() -> str:
        _el = max(0, int(time.time() - _t0_wall))
        _h, _r = divmod(_el, 3600)
        _m, _s = divmod(_r, 60)
        return f"[{time.strftime('%Y-%m-%d %H:%M:%S')} +{_h:02d}:{_m:02d}:{_s:02d}]"

    print(
        f"{_ts()} [AUDIT] Live training probes: {probe_rep['probes_passed']}/{probe_rep['probes_total']} passed"
    )
    print(
        f"{_ts()} [AUDIT] OMR_CONFORMANCE.json: {json_rep['total_items']} items | "
        f"status={json_rep['status_counts']} | "
        f"rubber_stamped_gap={json_rep['rubber_stamped_gap_count']}"
    )
    for err in probe_rep["failures"]:
        print(f"  FAIL: {err}", file=sys.stderr)
    if args.strict_json and json_rep["rubber_stamped_gap_count"] > 0:
        print(
            f"  FAIL: {json_rep['rubber_stamped_gap_count']} status='gap' items claim training_gen='implemented'",
            file=sys.stderr,
        )
    if args.npz:
        npz_rep = report["npz_census"]  # type: ignore[assignment]
        print(f"{_ts()} [AUDIT] NPZ census ({args.npz}): ok={npz_rep['ok']} total={npz_rep.get('total_crops', 0)}")
        for err in npz_rep["failures"]:
            print(f"  FAIL: {err}", file=sys.stderr)

    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
