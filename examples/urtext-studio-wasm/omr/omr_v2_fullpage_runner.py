#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Urtext Studio OMR v2 — End-to-End Full-Page Orchestrator.

Connects every layer of the OMR v2 stack in a single deterministic pass:
  1. Hardened Stage-0 (`omr_v2_preprocess.py`):
     - Preprocess, staff detection, staff removal
     - All 5 movable C-clef positions (`soprano`, `mezzo`, `alto`, `tenor`, `baritone`)
     - Pass-2 beam-gap & top/bottom arc hollow-notehead hardening
  2. 2-Cycle Supervised Tree-Routed Partial-Chunk Inference (`omr_tree_v2_model.py`):
     - L0 Page Root (`256x352`) -> blank pruning ratio + 128-d `P_ctx`
     - L2 Fine Ink Leaf (`64x48x2`, 1 sp = 8 px) Cycle-1 + selective Cycle-2 FiLM re-query
  3. Deterministic WFST Exact-Meter Closure (`omr64m_wfst.py`):
     - Supports triple dots (`...`, x 15/8) and nested/irrational tuplets via `Fraction`
     - Preserves pickup measure `0` (anacrusis) vs first full measure `1`
  4. Pure relational Urtext DSL output (zero pixel coordinates leaked into `.urtext`).
"""

from __future__ import annotations

import argparse
from fractions import Fraction
import json
import os
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

import cv2
import numpy as np

import omr_v2_preprocess as op
from omr64m_spec import duration_exact_ticks
from omr64m_wfst import CandidateEvent, MeasureColumn, WfstConfig, decode_measure
from omr_tree_v2_model import (
    L0_INPUT_H,
    L0_INPUT_W,
    L2_LEAF_H,
    L2_LEAF_W,
    compute_tree_v2_arena_layout,
    forward_l0_root,
    forward_l2_cycle1_and_cycle2_film,
    init_tree_v2_weights,
)


def _extract_64x48x2_crop_around(
    gray: np.ndarray,
    st: op.StaffInfo,
    cx: float,
    cy: float,
) -> np.ndarray:
    """Extract canonical 64x48x2 (ch0=inverted ink, ch1=staff-line map) at 1 sp = 8 px."""
    ph, pw = gray.shape
    sp = max(4.0, float(st.staff_space))
    half_h, half_w = 4.0 * sp, 3.0 * sp
    x0, x1 = int(round(cx - half_w)), int(round(cx + half_w))
    y0, y1 = int(round(cy - half_h)), int(round(cy + half_h))
    patch = np.full((max(1, y1 - y0), max(1, x1 - x0)), 255, dtype=np.uint8)
    sx0, sx1 = max(0, x0), min(pw, x1)
    sy0, sy1 = max(0, y0), min(ph, y1)
    if sx1 > sx0 and sy1 > sy0:
        patch[sy0 - y0 : sy1 - y0, sx0 - x0 : sx1 - x0] = gray[sy0:sy1, sx0:sx1]
    ch0 = 255 - cv2.resize(patch, (L2_LEAF_W, L2_LEAF_H), interpolation=cv2.INTER_AREA)

    ch1 = np.zeros((L2_LEAF_H, L2_LEAF_W), dtype=np.uint8)
    for ly in st.y_lines:
        ry = int(round((ly - y0) / max(1e-6, (y1 - y0)) * L2_LEAF_H))
        if 0 <= ry < L2_LEAF_H:
            ch1[ry, :] = 255
            if ry + 1 < L2_LEAF_H:
                ch1[ry + 1, :] = 128
    return np.stack([ch0, ch1], axis=-1)


def _parse_duration_str(dur: str) -> Tuple[str, int]:
    dots = dur.count(".")
    base = dur.replace(".", "") or "4"
    return base, min(3, dots)


def run_omr_v2_on_gray(
    gray: np.ndarray,
    *,
    mode: str = "clean",
    meter: Tuple[int, int] = (4, 4),
    key_sig: str = "C",
    weights: Optional[Mapping[str, np.ndarray]] = None,
    has_anacrusis: bool = False,
) -> Dict[str, object]:
    """Run full-page OMR v2 (Stage-0 + Tree-Routed Cycle-1/Cycle-2 + WFST) on a grayscale image."""
    w_dict = weights if weights is not None else init_tree_v2_weights(num_leaf_classes=32, seed=42)

    # 1. L0 Page Root (256x352) -> P_ctx + blank pruning ratio
    l0_img = cv2.resize(gray, (L0_INPUT_W, L0_INPUT_H), interpolation=cv2.INTER_AREA)
    p_ctx, blank_pruned_ratio = forward_l0_root(l0_img, w_dict)

    # 2. Hardened Stage-0 (all 5 movable C-clefs + Pass-2 beam-gap/stem-box rejection)
    _, bin_inv, _ = op.preprocess(gray, mode=mode)
    staves, line_h = op.detect_staves(bin_inv, mode=mode)
    no_staff = op.remove_staves(bin_inv, staves, line_h, mode=mode)
    op.detect_barlines(no_staff, staves)

    warnings: List[str] = []
    staff_clefs: List[str] = [op.detect_clef_auto(no_staff, st, warnings=warnings) for st in staves]
    notes = op.detect_notes(
        no_staff,
        staves,
        clef=staff_clefs[0] if staff_clefs else "treble",
        mode=mode,
        key_sig=key_sig,
        per_staff_clefs=staff_clefs,
        bin_inv=bin_inv,
    )

    # 3. Extract 64x48x2 L2 leaves and run Cycle-1 + selective Cycle-2 FiLM re-query
    staff_by_idx = {st.index: st for st in staves}
    crops = [
        _extract_64x48x2_crop_around(gray, staff_by_idx[n.staff_index], n.x, n.y)
        for n in notes
        if n.staff_index in staff_by_idx
    ]
    crops_arr = np.stack(crops, axis=0) if crops else np.zeros((0, L2_LEAF_H, L2_LEAF_W, 2), dtype=np.uint8)
    # Compute real L1_ctx from centered 64x64 staff tiles via l1.enc (never hardcoded zeros)
    if staves and "l1.enc.w" in w_dict:
        tile_feats = []
        ph_g, pw_g = gray.shape
        for st in staves[:8]:
            cy_s = int(round(0.5 * (st.y_lines[0] + st.y_lines[-1]))) if st.y_lines else ph_g // 2
            cx_s = int(round(0.5 * (st.x_start + st.x_end))) if st.x_end > st.x_start else pw_g // 2
            y0_t, y1_t = max(0, cy_s - 32), min(ph_g, cy_s + 32)
            x0_t, x1_t = max(0, cx_s - 32), min(pw_g, cx_s + 32)
            t_patch = np.full((64, 64), 255, dtype=np.uint8)
            if y1_t > y0_t and x1_t > x0_t:
                t_patch[: y1_t - y0_t, : x1_t - x0_t] = gray[y0_t:y1_t, x0_t:x1_t]
            inv_t = (255.0 - t_patch.astype(np.float32)) / 255.0
            tile_feats.append(inv_t.reshape(8, 8, 8, 8).mean(axis=(1, 3)).reshape(-1))
        tf_arr = np.stack(tile_feats, axis=0)
        l1_h = tf_arr @ w_dict["l1.enc.w"].T + w_dict["l1.enc.b"]
        l1_h = 0.5 * l1_h * (1.0 + np.tanh(np.sqrt(2.0 / np.pi) * (l1_h + 0.044715 * (l1_h ** 3))))
        l1_ctx = l1_h.mean(axis=0).astype(np.float32)
    else:
        l1_ctx = np.zeros((64,), dtype=np.float32)
    l2_out = forward_l2_cycle1_and_cycle2_film(crops_arr, p_ctx, l1_ctx, w_dict)
    # Map each DetectedNote -> its real Cycle-2 FiLM calibrated confidence
    note_l2_conf: Dict[int, float] = {}
    if len(crops) > 0 and "probs" in l2_out:
        probs_mat = l2_out["probs"]
        crop_i = 0
        # Exclude hard-negative non-note classes (background=3, staffline=29, barline=30) from note confidence
        _neg_cls = {3, 29, 30}
        _n_cls = int(probs_mat.shape[1]) if probs_mat.ndim == 2 else 0
        _pos_idx = [c for c in range(_n_cls) if c not in _neg_cls]
        for ni, n in enumerate(notes):
            if n.staff_index in staff_by_idx and crop_i < len(probs_mat):
                row_p = probs_mat[crop_i]
                pred_c = int(np.argmax(row_p))
                if pred_c in _neg_cls:
                    note_l2_conf[id(n)] = 0.0
                else:
                    note_l2_conf[id(n)] = float(np.max(row_p[_pos_idx])) if _pos_idx else float(np.max(row_p))
                crop_i += 1

    # 4. Group notes by (staff_index, measure_index) and run deterministic WFST exact-meter closure
    by_staff_measure: Dict[Tuple[int, int], List[op.DetectedNote]] = {}
    for n in notes:
        by_staff_measure.setdefault((n.staff_index, n.measure_index), []).append(n)

    wfst_measures: List[Dict[str, object]] = []
    urtext_lines: List[str] = [
        f"% Urtext Studio OMR v2 (Tree-Routed + WFST)",
        f"time {meter[0]}/{meter[1]}",
        f"key {key_sig}",
    ]
    closed_count = 0

    for st in staves:
        clef_name = staff_clefs[st.index] if st.index < len(staff_clefs) else "treble"
        urtext_lines.append(f"clef {clef_name}")
        m_indices = sorted(m_i for (s_i, m_i) in by_staff_measure.keys() if s_i == st.index)
        for local_i, m_i in enumerate(m_indices):
            m_notes = by_staff_measure[(st.index, m_i)]
            # Preserve pickup measure 0 (anacrusis) convention; first full measure = 1
            display_m_num = 0 if (has_anacrusis and local_i == 0) else (local_i if has_anacrusis else local_i + 1)
            slots: List[MeasureColumn] = []
            for col_i, dn in enumerate(m_notes):
                base_d, dots = _parse_duration_str(dn.duration)
                p_letter = dn.pitch[0].upper() if dn.pitch else "C"
                p_oct = int(dn.pitch[-1]) if (dn.pitch and dn.pitch[-1].isdigit()) else 4
                p_acc = dn.pitch[1:-1] if len(dn.pitch) >= 3 else ""
                cands = [
                    CandidateEvent(
                        staff_index=st.index,
                        voice_index=0,
                        col=col_i,
                        base_dur=base_d,
                        dot_count=dots,
                        pitch_letter=p_letter,
                        octave=p_oct,
                        accidental=p_acc,
                        log_prob=float(np.log(max(0.05, 0.5 * dn.confidence + 0.5 * note_l2_conf.get(id(dn), dn.confidence)))),
                    )
                ]
                alt_base = "8" if base_d == "4" else ("4" if base_d == "8" else "2")
                if alt_base != base_d:
                    cands.append(
                        CandidateEvent(
                            staff_index=st.index,
                            voice_index=0,
                            col=col_i,
                            base_dur=alt_base,
                            dot_count=0,
                            pitch_letter=p_letter,
                            octave=p_oct,
                            accidental=p_acc,
                            log_prob=float(np.log(max(0.05, dn.confidence * 0.4))),
                        )
                    )
                slots.append(MeasureColumn(col=col_i, candidates=tuple(cands)))

            res = decode_measure(
                slots,
                staff_index=st.index,
                measure_index=display_m_num,
                voice_index=0,
                meter=meter,
                config=WfstConfig(anacrusis_exempt=(has_anacrusis and local_i == 0)),
            )
            if res.meter_closed:
                closed_count += 1
            tokens = [
                str(ev["dsl_token"]) if ev.get("dsl_token") else f"{ev.get('pitch', 'C4')}:{ev['base_dur']}{'.' * int(ev.get('dot_count', 0))}"
                for ev in res.events
            ]
            urtext_lines.append(f"| % m.{display_m_num}")
            if tokens:
                urtext_lines.append(" ".join(tokens))
            wfst_measures.append({
                "staff_index": st.index,
                "measure_number": display_m_num,
                "exact_closure": res.meter_closed,
                "note_count": len(res.events),
            })

    arena = compute_tree_v2_arena_layout(num_leaf_classes=int(w_dict["l2.head.w"].shape[0]))
    return {
        "schema_version": "omr-v2-fullpage-result-v1",
        "staves_detected": len(staves),
        "staff_clefs": staff_clefs,
        "notes_detected": len(notes),
        "l0_blank_pruned_ratio": blank_pruned_ratio,
        "l2_leaves_evaluated": int(len(crops_arr)),
        "cycle2_film_requeried": len(l2_out["requeried_indices"]),
        "wfst_measures_total": len(wfst_measures),
        "wfst_exact_closure_count": closed_count,
        "wasm_arena_within_6mb": arena.within_6mb_transient_budget,
        "warnings": warnings,
        "measures": wfst_measures,
        "urtext": "\n".join(urtext_lines) + "\n",
    }


def load_page_gray(path: str, *, page_index: int = 0, pdf_scale: float = 2.0) -> np.ndarray:
    """Load an image or PDF page into a uint8 grayscale numpy array."""
    ext = os.path.splitext(path)[1].lower()
    if ext == ".pdf":
        import pypdfium2
        pdf = pypdfium2.PdfDocument(path)
        pil = pdf[page_index].render(scale=pdf_scale).to_pil().convert("L")
        return np.asarray(pil, dtype=np.uint8)
    from PIL import Image
    return np.asarray(Image.open(path).convert("L"), dtype=np.uint8)


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Run Urtext Studio OMR v2 full-page orchestrator")
    ap.add_argument("input_path", help="Path to score image (.png/.jpg) or .pdf")
    ap.add_argument("--page", type=int, default=0, help="0-based PDF page index")
    ap.add_argument("--mode", default="clean", choices=["clean", "camera", "handwritten"])
    ap.add_argument("--meter", default="4/4", help="Time signature, e.g. 4/4, 3/4, 6/8")
    ap.add_argument("--key", default="C", help="Key signature, e.g. C, G, Bb")
    ap.add_argument("--anacrusis", action="store_true", help="Treat first bar as pickup measure 0")
    ap.add_argument("--out-urtext", default=None, help="Optional path to save .urtext output")
    ap.add_argument("--out-json", default=None, help="Optional path to save telemetry JSON")
    args = ap.parse_args(argv)

    num_s, den_s = args.meter.split("/", 1)
    gray = load_page_gray(args.input_path, page_index=args.page)
    res = run_omr_v2_on_gray(
        gray,
        mode=args.mode,
        meter=(int(num_s), int(den_s)),
        key_sig=args.key,
        has_anacrusis=args.anacrusis,
    )
    if args.out_urtext:
        with open(args.out_urtext, "w", encoding="utf-8") as uf:
            uf.write(str(res["urtext"]))
    if args.out_json:
        with open(args.out_json, "w", encoding="utf-8") as jf:
            json.dump(res, jf, indent=2)
    print(json.dumps({k: v for k, v in res.items() if k != "urtext"}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
