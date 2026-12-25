#!/usr/bin/env python3
"""Fully-automatic Tier-2a crop & manifest exporter for Urtext Studio OMR (v17+).

Implements the Wave 3 Agent F consensus schema (`tier2a-manifest-v1`):
- Zero human-in-the-loop tier: labels stay strictly `"unlabeled_triage"` until
  joined with verifiable ground truth (Mutopia `.ly`/MIDI, OpenScore `.mxl`,
  Urtext `05_glyphs.js`, or DeepScoresV2).
- Pure relational anchors `(staff_index, measure_index, voice_index,
  note_index_in_measure)` are isolated under `record["anchor"]`; training-only
  crop paths and `sp`-normalized padding live strictly under
  `record["training_artifact"]` (zero pixel coords ever enter `.urtext`).
- Deduplicates overlapping triage reasons across `tier2_note_candidates`,
  `tier2_dynamic_candidates`, and `tier2_measure_candidates`.
- Explicitly separates `0_to_1_float` note confidence from `0_to_100_int`
  dynamic confidence and canonicalizes `"x"` -> `"##"`.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

SCHEMA_VERSION = "tier2a-manifest-v1"
VALID_DEGRADATION_TAGS = frozenset({
    "clean",
    "overlapping",
    "blurry",
    "staff_cut",
    "cutoff",
    "skew_warp",
    "lighting_bleed",
    "ink_spread_fade",
    "low_res_jpeg",
})


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def canonicalize_accidental_label(raw: Optional[str]) -> Optional[str]:
    if raw is None or raw == "":
        return None
    val = str(raw).strip()
    return "##" if val == "x" else val


def make_crop_id(
    source_sha256: str,
    staff_index: int,
    measure_index: int,
    voice_index: int,
    note_index_in_measure: int,
    crop_variant: str,
) -> Tuple[str, str]:
    dedup_key = (
        f"{source_sha256}:s{staff_index}:m{measure_index}"
        f":v{voice_index}:n{note_index_in_measure}:{crop_variant}"
    )
    crop_id = hashlib.sha256(dedup_key.encode("utf-8")).hexdigest()[:20]
    return crop_id, dedup_key


def build_manifest_from_omr_result(
    res: Mapping[str, object],
    *,
    source_image: str,
    source_sha256: str,
    mode: str = "engraved",
    degradation_tag: str = "clean",
    crop_variant: str = "gray_proc",
    composer: str = "unknown",
    edition: str = "unknown",
    license_tag: str = "unknown",
    split: str = "unassigned",
    omr_version: str = "v17",
) -> Dict[str, object]:
    """Convert one `run_omr(...)` result dict into a deduplicated Tier-2a manifest."""
    if degradation_tag not in VALID_DEGRADATION_TAGS:
        raise ValueError(f"unsupported degradation_tag: {degradation_tag!r}")

    triage = res.get("triage") or {}
    assert isinstance(triage, Mapping)
    staves = res.get("staves") or []
    assert isinstance(staves, Sequence)

    def _staff_sp(s_idx: int) -> float:
        if 0 <= s_idx < len(staves) and isinstance(staves[s_idx], Mapping):
            return float(staves[s_idx].get("staff_space_px", 10.0))  # type: ignore[arg-type]
        return 10.0

    by_key: Dict[str, Dict[str, object]] = {}

    def _upsert(
        source_list: str,
        staff_index: int,
        measure_index: int,
        note_index_in_measure: int,
        reason: str,
        suggested_tier: str,
        conf_raw: float,
        conf_scale: str,
        predicted_symbol: Optional[str] = None,
        predicted_duration: Optional[str] = None,
        predicted_accidental: Optional[str] = None,
    ) -> None:
        voice_index = 0  # v17 flattens each staff into single voice stream
        crop_id, dedup_key = make_crop_id(
            source_sha256,
            staff_index,
            measure_index,
            voice_index,
            note_index_in_measure,
            crop_variant,
        )
        if dedup_key in by_key:
            existing = by_key[dedup_key]
            reasons = existing["triage"]["reasons"]  # type: ignore[index]
            if reason not in reasons:
                reasons.append(reason)
            return
        by_key[dedup_key] = {
            "crop_id": crop_id,
            "anchor": {
                "staff_index": staff_index,
                "measure_index": measure_index,
                "voice_index": voice_index,
                "note_index_in_measure": note_index_in_measure,
            },
            "triage": {
                "source_list": source_list,
                "reasons": [reason],
                "suggested_tier": suggested_tier,
                "confidence_raw": conf_raw,
                "confidence_scale": conf_scale,
                "confidence_calibrated": None,
                "predicted_symbol": predicted_symbol,
                "predicted_duration": predicted_duration,
                "predicted_accidental": canonicalize_accidental_label(predicted_accidental),
            },
            "label": {
                "status": "unlabeled_triage",
                "class_name": None,
                "ground_truth_source": None,
                "is_hard_negative": False,
            },
            "training_artifact": {
                "crop_filename": f"crops/{degradation_tag}/{crop_id}.png",
                "crop_variant": crop_variant,
                "aspect_ratio_preserved": True,
                "staff_space_px": round(_staff_sp(staff_index), 3),
                "crop_padding_sp": {"left": 2.35, "right": 0.8, "top": 1.65, "bottom": 1.65},
                "dedup_key": dedup_key,
            },
        }

    for cand in triage.get("tier2_note_candidates", []) or []:  # type: ignore[union-attr]
        _upsert(
            source_list="tier2_note_candidates",
            staff_index=int(cand.get("staff_index", 0)),
            measure_index=int(cand.get("measure_index", 0)),
            note_index_in_measure=int(cand.get("note_index_in_measure", 0)),
            reason=str(cand.get("reason", "low_note_conf")),
            suggested_tier=str(cand.get("suggested_tier", "tier2a_glyph")),
            conf_raw=float(cand.get("confidence", 0.0)),
            conf_scale="0_to_1_float",
            predicted_symbol=str(cand.get("pitch", "")) or None,
            predicted_duration=str(cand.get("duration", "")) or None,
            predicted_accidental=cand.get("accidental"),
        )

    for cand in triage.get("tier2_dynamic_candidates", []) or []:  # type: ignore[union-attr]
        _upsert(
            source_list="tier2_dynamic_candidates",
            staff_index=int(cand.get("staff_index", 0)),
            measure_index=int(cand.get("measure_index", 0)),
            note_index_in_measure=int(cand.get("note_index_in_measure", 0)),
            reason=str(cand.get("reason", "low_dynamic_conf")),
            suggested_tier=str(cand.get("suggested_tier", "tier2a_glyph")),
            conf_raw=float(cand.get("confidence", 0.0)),
            conf_scale="0_to_100_int",
            predicted_symbol=str(cand.get("mark", "")) or None,
        )

    records = sorted(
        by_key.values(),
        key=lambda r: (
            r["anchor"]["staff_index"],  # type: ignore[index]
            r["anchor"]["measure_index"],  # type: ignore[index]
            r["anchor"]["note_index_in_measure"],  # type: ignore[index]
        ),
    )

    return {
        "schema_version": SCHEMA_VERSION,
        "omr_version": omr_version,
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "source_image": os.path.basename(source_image),
        "source_sha256": source_sha256,
        "mode": mode,
        "degradation_tag": degradation_tag,
        "split_group": {
            "composer": composer,
            "edition": edition,
            "license": license_tag,
            "split": split,
        },
        "record_count": len(records),
        "records": records,
    }


FORBIDDEN_ANCHOR_KEYS = frozenset({"x", "y", "cx", "cy", "px", "bbox", "coord", "coords", "rect"})


def validate_manifest(manifest: Mapping[str, object]) -> List[str]:
    """Verify `tier2a-manifest-v1` invariants strictly without human-tier labels.

    Returns a list of violation strings (empty means valid).
    """
    errors: List[str] = []
    if manifest.get("schema_version") != SCHEMA_VERSION:
        errors.append(f"schema_version mismatch: {manifest.get('schema_version')!r}")
    records = manifest.get("records")
    if not isinstance(records, list):
        return errors + ["records must be a list"]
    if manifest.get("record_count") != len(records):
        errors.append(f"record_count {manifest.get('record_count')!r} != len(records) {len(records)}")

    seen_ids = set()
    for idx, rec in enumerate(records):
        if not isinstance(rec, Mapping):
            errors.append(f"records[{idx}] is not a mapping")
            continue
        cid = rec.get("crop_id")
        if cid in seen_ids:
            errors.append(f"duplicate crop_id: {cid!r}")
        seen_ids.add(cid)

        # Zero human-in-the-loop tier: unlabeled_triage until joined with GT
        label = rec.get("label")
        label_status = label.get("status") if isinstance(label, Mapping) else rec.get("label_status")
        if label_status != "unlabeled_triage":
            errors.append(f"records[{idx}] invalid label_status: {label_status!r}")

        # Strict relational-anchor isolation (zero pixel coords in anchor)
        anchor = rec.get("anchor")
        if not isinstance(anchor, Mapping):
            errors.append(f"records[{idx}] missing anchor mapping")
        else:
            bad = FORBIDDEN_ANCHOR_KEYS.intersection(anchor.keys())
            if bad:
                errors.append(f"records[{idx}] forbidden pixel keys in anchor: {sorted(bad)}")

        triage = rec.get("triage")
        if not isinstance(triage, Mapping):
            errors.append(f"records[{idx}] missing triage mapping")
        else:
            # Canonical accidental label check ("x" must be "##")
            if triage.get("predicted_accidental") == "x":
                errors.append(f"records[{idx}] non-canonical accidental 'x' (expected '##')")
            # Deduplicated triage reasons
            reasons = triage.get("reasons")
            if isinstance(reasons, list) and len(reasons) != len(set(reasons)):
                errors.append(f"records[{idx}] duplicate triage reasons: {reasons!r}")

    return errors


def main() -> int:
    ap = argparse.ArgumentParser(description="Export deduplicated Tier-2a OMR crop manifest.")
    ap.add_argument("image", help="Path to input score image (PNG/JPG).")
    ap.add_argument("--mode", default="engraved", choices=("engraved", "camera", "handwritten"))
    ap.add_argument("--degradation-tag", default="clean", choices=sorted(VALID_DEGRADATION_TAGS))
    ap.add_argument("--out", default="tier2a_manifest.json", help="Output JSON manifest path.")
    args = ap.parse_args()

    import sys
    here = os.path.dirname(os.path.abspath(__file__))
    if here not in sys.path:
        sys.path.insert(0, here)
    import omr_pipeline as op  # requires cv2 + numpy

    res = op.run_omr(args.image, mode=args.mode)
    manifest = build_manifest_from_omr_result(
        res,
        source_image=args.image,
        source_sha256=sha256_file(args.image),
        mode=args.mode,
        degradation_tag=args.degradation_tag,
    )
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
        f.write("\n")
    print(f"Wrote {manifest['record_count']} Tier-2a records -> {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
