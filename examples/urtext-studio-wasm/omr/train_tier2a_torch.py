#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Full end-to-end PyTorch trainer for `ConvNeXt-Tiny-T2a` (1.71 MB INT8 `.safetensors`).

Matches `tier2a_model.py` & `omr-wasm/src/safetensors.rs` tensor names, shapes,
and 16-byte SIMD128 alignment identically.

Supports two modes:
1. Real-scan + Urtext merged dataset (`--dataset-npz /path/to/merged.npz`):
   - Trains on real IMSLP historical scans blended with Urtext Studio `05_glyphs.js`
     crops (and optional light synthetic fallback only for classes absent from scans).
   - Uses class-balanced epoch sampling with extra emphasis on the hardest real-scan
     classes (`nh_half`, `rest_1_2`, `acc_n`) and all 9 `OMR_TRAINING_DIRECTIVE.md`
     degradations + contrast/shift jitter.
   - Evaluates on the unseen composer-holdout validation split and optionally writes
     an audit JSON (`--audit-json`) with base64 crop thumbnails for visual QA.
2. Pure synthetic fallback (when `--dataset-npz` is omitted).

Usage:
  PYTHONPATH=/tmp/torch_env python3 examples/urtext-studio-wasm/omr/train_tier2a_torch.py \
      --dataset-npz /dev/shm/omr_work/merged_imslp_urtext.npz \
      --samples-per-epoch 16384 --epochs 12 --batch-size 64 \
      --out examples/urtext-studio-wasm/omr/weights/tier2a_convnext_i8.safetensors
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import sys
import time
from typing import Dict, List, Optional, Tuple

import cv2
import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import tier2a_model as tm  # noqa: E402
import train_tier2a as tbase  # noqa: E402

HARD_FOCUS_CLASSES = ("nh_half", "rest_1_2", "acc_n")


def render_distinct_glyph_crop(class_idx: int, tag: str, rng: np.random.Generator) -> np.ndarray:
    """Render a 64x48x2 INT8 crop with distinct silhouettes for all 32 Tier-2a classes."""
    h, w = tm.INPUT_H, tm.INPUT_W
    sp = tm.CROP_SCALE_PX_PER_SP
    canvas = np.zeros((h, w), dtype=np.uint8)
    y0 = int(round((h - 4.0 * sp) * 0.5))
    for k in range(5):
        yk = y0 + int(round(k * sp))
        if 0 <= yk < h:
            cv2.line(canvas, (0, yk), (w - 1, yk), int(rng.integers(55, 85)), 1)

    cx = w // 2 + int(rng.integers(-3, 4))
    cy = h // 2 + int(rng.integers(-4, 5))
    cname = tm.TIER2A_CLASSES[class_idx]
    ink = int(rng.integers(205, 250))

    if cname == "nh_solid":
        cv2.ellipse(canvas, (cx, cy), (int(0.64 * sp), int(0.46 * sp)), -20, 0, 360, ink, -1)
    elif cname == "nh_half":
        cv2.ellipse(canvas, (cx, cy), (int(0.67 * sp), int(0.48 * sp)), -20, 0, 360, ink, 2)
    elif cname == "nh_whole":
        cv2.ellipse(canvas, (cx, cy), (int(0.78 * sp), int(0.48 * sp)), 0, 0, 360, ink, 2)
    elif cname == "acc_#":
        cv2.line(canvas, (cx - 3, cy - 11), (cx - 3, cy + 11), ink, 1)
        cv2.line(canvas, (cx + 3, cy - 11), (cx + 3, cy + 11), ink, 1)
        cv2.line(canvas, (cx - 6, cy - 3), (cx + 6, cy - 5), ink, 2)
        cv2.line(canvas, (cx - 6, cy + 5), (cx + 6, cy + 3), ink, 2)
    elif cname == "acc_b":
        cv2.line(canvas, (cx - 4, cy - 13), (cx - 4, cy + 8), ink, 2)
        cv2.ellipse(canvas, (cx + 1, cy + 3), (5, 5), 0, 0, 360, ink, 2)
    elif cname == "acc_n":
        cv2.line(canvas, (cx - 4, cy - 12), (cx - 4, cy + 5), ink, 1)
        cv2.line(canvas, (cx + 4, cy - 5), (cx + 4, cy + 12), ink, 1)
        cv2.line(canvas, (cx - 4, cy - 4), (cx + 4, cy - 6), ink, 2)
        cv2.line(canvas, (cx - 4, cy + 5), (cx + 4, cy + 3), ink, 2)
    elif cname == "acc_##":
        cv2.line(canvas, (cx - 6, cy - 6), (cx + 6, cy + 6), ink, 2)
        cv2.line(canvas, (cx + 6, cy - 6), (cx - 6, cy + 6), ink, 2)
    elif cname == "acc_bb":
        for dx in (-5, 3):
            cv2.line(canvas, (cx + dx - 3, cy - 12), (cx + dx - 3, cy + 7), ink, 1)
            cv2.ellipse(canvas, (cx + dx + 1, cy + 3), (3, 4), 0, 0, 360, ink, 1)
    elif cname == "clef_treble":
        cv2.line(canvas, (cx, cy - 20), (cx, cy + 20), ink, 2)
        cv2.circle(canvas, (cx, cy + 5), 7, ink, 2)
        cv2.ellipse(canvas, (cx + 2, cy - 12), (5, 8), 0, -90, 90, ink, 2)
    elif cname == "clef_bass":
        cv2.ellipse(canvas, (cx - 2, cy - 3), (7, 9), 0, -180, 75, ink, 2)
        cv2.circle(canvas, (cx + 8, cy - 7), 2, ink, -1)
        cv2.circle(canvas, (cx + 8, cy + 1), 2, ink, -1)
    elif cname == "clef_alto":
        cv2.line(canvas, (cx - 7, cy - 16), (cx - 7, cy + 16), ink, 3)
        cv2.line(canvas, (cx - 2, cy - 16), (cx - 2, cy + 16), ink, 1)
        cv2.ellipse(canvas, (cx + 4, cy - 8), (6, 6), 0, -90, 90, ink, 2)
        cv2.ellipse(canvas, (cx + 4, cy + 8), (6, 6), 0, -90, 90, ink, 2)
    elif cname == "clef_tenor":
        cv2.line(canvas, (cx - 7, cy - 20), (cx - 7, cy + 12), ink, 3)
        cv2.line(canvas, (cx - 2, cy - 20), (cx - 2, cy + 12), ink, 1)
        cv2.ellipse(canvas, (cx + 4, cy - 12), (6, 6), 0, -90, 90, ink, 2)
        cv2.ellipse(canvas, (cx + 4, cy + 4), (6, 6), 0, -90, 90, ink, 2)
    elif cname == "rest_1_2":
        cv2.rectangle(canvas, (cx - 6, cy - 3), (cx + 6, cy + 3), ink, -1)
    elif cname == "rest_4":
        pts = np.array([[cx - 3, cy - 11], [cx + 4, cy - 4], [cx - 3, cy + 3], [cx + 4, cy + 10], [cx - 2, cy + 13]], dtype=np.int32)
        cv2.polylines(canvas, [pts], False, ink, 2)
    elif cname == "rest_8":
        cv2.circle(canvas, (cx - 3, cy - 4), 3, ink, -1)
        cv2.line(canvas, (cx + 4, cy - 6), (cx - 2, cy + 11), ink, 2)
    elif cname == "rest_16_plus":
        cv2.circle(canvas, (cx - 3, cy - 8), 3, ink, -1)
        cv2.circle(canvas, (cx - 4, cy + 0), 3, ink, -1)
        cv2.line(canvas, (cx + 5, cy - 10), (cx - 2, cy + 13), ink, 2)
    elif cname == "flag_8":
        cv2.line(canvas, (cx - 4, cy - 14), (cx - 4, cy + 14), ink, 2)
        cv2.ellipse(canvas, (cx + 3, cy - 6), (7, 8), 0, -90, 60, ink, 2)
    elif cname == "flag_16":
        cv2.line(canvas, (cx - 4, cy - 14), (cx - 4, cy + 14), ink, 2)
        cv2.ellipse(canvas, (cx + 3, cy - 8), (7, 6), 0, -90, 60, ink, 2)
        cv2.ellipse(canvas, (cx + 3, cy + 0), (7, 6), 0, -90, 60, ink, 2)
    elif cname == "flag_32_plus":
        cv2.line(canvas, (cx - 4, cy - 16), (cx - 4, cy + 16), ink, 2)
        for dy in (-10, -2, 6):
            cv2.ellipse(canvas, (cx + 3, cy + dy), (7, 5), 0, -90, 60, ink, 2)
    elif cname.startswith("digit_"):
        digit = cname.split("_", 1)[1]
        cv2.putText(canvas, digit, (cx - 7, cy + 8), cv2.FONT_HERSHEY_SIMPLEX, 0.85, ink, 2)
    elif cname == "time_C":
        cv2.putText(canvas, "C", (cx - 8, cy + 8), cv2.FONT_HERSHEY_SIMPLEX, 0.9, ink, 2)
    elif cname == "dyn_p":
        cv2.putText(canvas, "p", (cx - 6, cy + 6), cv2.FONT_HERSHEY_TRIPLEX, 0.75, ink, 2)
    elif cname == "dyn_f":
        cv2.putText(canvas, "f", (cx - 5, cy + 8), cv2.FONT_HERSHEY_TRIPLEX, 0.85, ink, 2)
    elif cname == "dyn_mp_mf":
        txt = "mp" if rng.random() < 0.5 else "mf"
        cv2.putText(canvas, txt, (cx - 16, cy + 6), cv2.FONT_HERSHEY_TRIPLEX, 0.65, ink, 2)
    elif cname == "dyn_pp_ff":
        txt = "pp" if rng.random() < 0.5 else "ff"
        cv2.putText(canvas, txt, (cx - 14, cy + 6), cv2.FONT_HERSHEY_TRIPLEX, 0.65, ink, 2)
    elif cname == "TEXT_LYRIC":
        txt = str(rng.choice(["al", "la", "dol", "re", "mi", "so", "tu", "no"]))
        cv2.putText(canvas, txt, (max(2, cx - 12), min(h - 4, cy + 6)), cv2.FONT_HERSHEY_SIMPLEX, 0.45, ink, 1)
    elif cname == "NONE_DUST_STAFF":
        for _ in range(int(rng.integers(1, 6))):
            px, py = int(rng.integers(0, w)), int(rng.integers(0, h))
            canvas[py, px] = int(rng.integers(120, 240))
    else:  # OTHER_SYMBOL
        cv2.line(canvas, (cx - 9, cy), (cx + 9, cy), ink, 2)
        cv2.circle(canvas, (cx, cy - 5), 2, ink, -1)

    degraded = tbase._apply_degradation(canvas, tag, rng)
    ch0 = (degraded.astype(np.int16) - 128).astype(np.int8)
    ch1 = tbase._draw_staff_pos_channel(h, w, sp)
    return np.stack([ch0, ch1], axis=-1)


class ConvNeXtBlockT2a(nn.Module):
    def __init__(self, c: int, exp: int):
        super().__init__()
        self.dw = nn.Conv2d(c, c, kernel_size=7, padding=3, groups=c)
        self.pw1 = nn.Conv2d(c, exp * c, kernel_size=1)
        self.pw2 = nn.Conv2d(exp * c, c, kernel_size=1)

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        y = self.dw(x)
        y = F.gelu(self.pw1(y))
        y = self.pw2(y)
        return x + y


class ConvNeXtTinyT2a(nn.Module):
    def __init__(self, num_classes: int = len(tm.TIER2A_CLASSES)):
        super().__init__()
        self.stem = nn.Conv2d(tm.INPUT_C, 64, kernel_size=4, stride=4)
        self.ds_layers = nn.ModuleList()
        self.stages = nn.ModuleList()
        prev_c = 64
        for s_idx, (n_blk, c, exp) in enumerate(tm.STAGE_SPECS):
            if s_idx > 0:
                self.ds_layers.append(nn.Conv2d(prev_c, c, kernel_size=2, stride=2))
            self.stages.append(nn.Sequential(*[ConvNeXtBlockT2a(c, exp) for _ in range(n_blk)]))
            prev_c = c
        self.head = nn.Linear(prev_c, num_classes)

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        x = self.stem(x)
        for s_idx, stage in enumerate(self.stages):
            if s_idx > 0:
                x = self.ds_layers[s_idx - 1](x)
            x = stage(x)
        x = x.mean(dim=(2, 3))
        return self.head(x)


def export_torch_to_tier2a_dict(model: ConvNeXtTinyT2a) -> Dict[str, np.ndarray]:
    """Convert PyTorch NCHW weights into the exact NHWC-packed names expected by `tier2a_model.py`."""
    p: Dict[str, np.ndarray] = {}
    sw = model.stem.weight.detach().cpu().numpy().transpose(0, 2, 3, 1).reshape(64, 32)
    p["stem.w"] = sw.astype(np.float32)
    p["stem.b"] = model.stem.bias.detach().cpu().numpy().astype(np.float32)

    for s_idx, (n_blk, c, _exp) in enumerate(tm.STAGE_SPECS):
        if s_idx > 0:
            ds = model.ds_layers[s_idx - 1]
            dw = ds.weight.detach().cpu().numpy()
            p[f"ds{s_idx - 1}.w"] = dw.transpose(0, 2, 3, 1).reshape(c, -1).astype(np.float32)
            p[f"ds{s_idx - 1}.b"] = ds.bias.detach().cpu().numpy().astype(np.float32)
        for b_idx in range(n_blk):
            blk = model.stages[s_idx][b_idx]
            pfx = f"s{s_idx}.b{b_idx}"
            dww = blk.dw.weight.detach().cpu().numpy().squeeze(1).reshape(c, 49).T
            p[f"{pfx}.dw.w"] = dww.astype(np.float32)
            p[f"{pfx}.dw.b"] = blk.dw.bias.detach().cpu().numpy().astype(np.float32)
            p[f"{pfx}.pw1.w"] = blk.pw1.weight.detach().cpu().numpy().squeeze(-1).squeeze(-1).astype(np.float32)
            p[f"{pfx}.pw1.b"] = blk.pw1.bias.detach().cpu().numpy().astype(np.float32)
            p[f"{pfx}.pw2.w"] = blk.pw2.weight.detach().cpu().numpy().squeeze(-1).squeeze(-1).astype(np.float32)
            p[f"{pfx}.pw2.b"] = blk.pw2.bias.detach().cpu().numpy().astype(np.float32)

    p["head.w"] = model.head.weight.detach().cpu().numpy().astype(np.float32)
    p["head.b"] = model.head.bias.detach().cpu().numpy().astype(np.float32)
    return p


def build_dataset(per_class: int, seed: int) -> Tuple[torch.Tensor, torch.Tensor]:
    rng = np.random.default_rng(seed)
    tags = [t for t, _ in tbase.DEGRADATION_WEIGHTS]
    probs = [pr for _, pr in tbase.DEGRADATION_WEIGHTS]
    n_cls = len(tm.TIER2A_CLASSES)
    total = n_cls * per_class
    xs = np.empty((total, tm.INPUT_C, tm.INPUT_H, tm.INPUT_W), dtype=np.float32)
    ys = np.empty((total,), dtype=np.int64)
    idx = 0
    for c in range(n_cls):
        for _ in range(per_class):
            tag = str(rng.choice(tags, p=probs))
            crop = render_distinct_glyph_crop(c, tag, rng)
            xs[idx] = crop.transpose(2, 0, 1).astype(np.float32) / 128.0
            ys[idx] = c
            idx += 1
    perm = rng.permutation(total)
    return torch.from_numpy(xs[perm]), torch.from_numpy(ys[perm])


def _to_2ch(ink_u8: np.ndarray, ch1: np.ndarray) -> np.ndarray:
    ch0 = (ink_u8.astype(np.int16) - 128).astype(np.int8)
    return np.stack([ch0, ch1], axis=0).astype(np.float32) / 128.0


def _aug_real_ink(ink_u8: np.ndarray, tag: str, rng: np.random.Generator) -> np.ndarray:
    out = tbase._apply_degradation(ink_u8, tag, rng)
    if rng.random() < 0.70:
        out = np.clip(
            out.astype(np.float32) * float(rng.uniform(0.68, 1.32)) + float(rng.uniform(-8.0, 10.0)),
            0, 255,
        ).astype(np.uint8)
    if rng.random() < 0.60:
        dx, dy = int(rng.integers(-2, 3)), int(rng.integers(-2, 3))
        if dx != 0 or dy != 0:
            out = cv2.warpAffine(out, np.float32([[1, 0, dx], [0, 1, dy]]), (out.shape[1], out.shape[0]), borderValue=0)
    return out


def _ink_to_b64_png(ink_u8: np.ndarray) -> str:
    """Encode ink-intensity crop as black-on-white paper PNG data URI for human auditing."""
    paper = (255 - ink_u8).astype(np.uint8)
    ok, buf = cv2.imencode(".png", paper)
    if not ok:
        return ""
    return "data:image/png;base64," + base64.b64encode(buf.tobytes()).decode("ascii")


def export_holdout_audit(
    audit_path: str,
    X_va_u8: np.ndarray,
    y_va: np.ndarray,
    src_va: np.ndarray,
    probs_va: np.ndarray,
    metrics: Dict[str, object],
    max_per_class: int = 18,
    max_mismatches: int = 120,
    seed: int = 42,
) -> Dict[str, int]:
    """Export a balanced, mismatch-enriched holdout audit JSON for the Canvas spot-check app."""
    rng = np.random.default_rng(seed)
    preds = probs_va.argmax(axis=1)
    selected: List[int] = []
    seen = set()

    # 1. Prioritize mismatches (especially on hard focus classes) so Dan can inspect label/model noise first
    hard_ids = {tm.TIER2A_CLASSES.index(c) for c in HARD_FOCUS_CLASSES}
    mis_hard = [i for i in range(len(y_va)) if preds[i] != y_va[i] and int(y_va[i]) in hard_ids]
    mis_other = [i for i in range(len(y_va)) if preds[i] != y_va[i] and int(y_va[i]) not in hard_ids]
    rng.shuffle(mis_hard)
    rng.shuffle(mis_other)
    for i in (mis_hard[: max_mismatches // 2] + mis_other[: max_mismatches // 2]):
        if i not in seen:
            seen.add(i)
            selected.append(int(i))

    # 2. Balanced per-class sample (mix of real IMSLP and Urtext holdout crops)
    for cid in range(len(tm.TIER2A_CLASSES)):
        idxs = np.where(y_va == cid)[0]
        if len(idxs) == 0:
            continue
        imslp_idxs = [int(i) for i in idxs if str(src_va[i]).startswith("imslp:")]
        other_idxs = [int(i) for i in idxs if not str(src_va[i]).startswith("imslp:")]
        rng.shuffle(imslp_idxs)
        rng.shuffle(other_idxs)
        pick = imslp_idxs[: max(1, (max_per_class * 3) // 4)] + other_idxs[: max(1, max_per_class // 4)]
        if len(pick) < max_per_class:
            rem = [i for i in imslp_idxs + other_idxs if i not in pick]
            pick.extend(rem[: max_per_class - len(pick)])
        for i in pick:
            if i not in seen:
                seen.add(i)
                selected.append(int(i))

    items = []
    for idx in selected:
        p = probs_va[idx]
        top3_ids = np.argsort(p)[::-1][:3]
        asserted_id = int(y_va[idx])
        detected_id = int(preds[idx])
        src_str = str(src_va[idx])
        domain = "IMSLP" if src_str.startswith("imslp:") else "Urtext 05_glyphs.js"
        composer = src_str[6:] if src_str.startswith("imslp:") else "Urtext Studio SVG"
        items.append({
            "id": idx,
            "asserted": tm.TIER2A_CLASSES[asserted_id],
            "detected": tm.TIER2A_CLASSES[detected_id],
            "correct": bool(asserted_id == detected_id),
            "confidence": round(float(p[detected_id]), 4),
            "asserted_prob": round(float(p[asserted_id]), 4),
            "top3": [
                {"label": tm.TIER2A_CLASSES[int(c)], "prob": round(float(p[int(c)]), 4)}
                for c in top3_ids
            ],
            "domain": domain,
            "composer": composer,
            "thumb": _ink_to_b64_png(X_va_u8[idx]),
        })

    os.makedirs(os.path.dirname(os.path.abspath(audit_path)), exist_ok=True)
    payload = {
        "metrics": metrics,
        "total_holdout": int(len(y_va)),
        "sampled_count": len(items),
        "classes": list(tm.TIER2A_CLASSES),
        "hard_focus_classes": list(HARD_FOCUS_CLASSES),
        "items": items,
    }
    with open(audit_path, "w", encoding="utf-8") as f:
        json.dump(payload, f)
    return {"sampled": len(items), "mismatches": sum(1 for it in items if not it["correct"])}


def train_on_npz(args: argparse.Namespace) -> int:
    t0 = time.perf_counter()
    torch.manual_seed(args.seed)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    print(f"Loading merged dataset: {args.dataset_npz} (device={device})", flush=True)

    d = np.load(args.dataset_npz, allow_pickle=True)
    X_tr_u8 = d["X_tr"]
    y_tr_np = d["y_tr"].astype(np.int64)
    X_va_u8 = d["X_va"]
    y_va_np = d["y_va"].astype(np.int64)
    if "src_va" in d.files:
        src_va = d["src_va"].astype(str)
    else:
        src_va = np.array(["imslp:unknown"] * len(y_va_np), dtype=str)

    print(f"Loaded train={len(y_tr_np):,}, val={len(y_va_np):,}", flush=True)

    # Group training indices by class
    tr_by_cls: Dict[int, np.ndarray] = {}
    for cid in range(len(tm.TIER2A_CLASSES)):
        idxs = np.where(y_tr_np == cid)[0]
        if len(idxs) > 0:
            tr_by_cls[cid] = idxs

    ch1 = tbase._draw_staff_pos_channel(tm.INPUT_H, tm.INPUT_W, tm.CROP_SCALE_PX_PER_SP)
    tags = [t for t, _ in tbase.DEGRADATION_WEIGHTS]
    probs_deg = [pr for _, pr in tbase.DEGRADATION_WEIGHTS]
    hard_ids = {tm.TIER2A_CLASSES.index(c) for c in HARD_FOCUS_CLASSES}
    n_cls = len(tm.TIER2A_CLASSES)

    # Class sampling weights: real classes get full weight; hard focus classes get 1.6x boost;
    # absent classes get a light 0.35x synthetic supplement so all 32 logits stay calibrated.
    cls_weights = np.zeros(n_cls, dtype=np.float64)
    for cid in range(n_cls):
        cnt = len(tr_by_cls.get(cid, []))
        if cid in hard_ids and cnt > 0:
            cls_weights[cid] = 1.65
        elif cnt >= 50:
            cls_weights[cid] = 1.0
        elif cnt > 0:
            cls_weights[cid] = 0.8
        else:
            cls_weights[cid] = 0.30 if args.synth_missing else 0.0
    cls_weights /= cls_weights.sum()
    per_cls_counts = np.maximum(1, np.rint(cls_weights * args.samples_per_epoch).astype(np.int64))
    for cid in range(n_cls):
        if cls_weights[cid] == 0:
            per_cls_counts[cid] = 0

    # Stratified eval index for fast per-epoch checks (100% of <=800-crop classes + 800 sampled from huge classes)
    vrng = np.random.default_rng(args.seed + 777)
    eval_idxs_list = []
    for cid in range(n_cls):
        c_idxs = np.where(y_va_np == cid)[0]
        if len(c_idxs) == 0:
            continue
        if len(c_idxs) <= 800:
            eval_idxs_list.append(c_idxs)
        else:
            eval_idxs_list.append(vrng.choice(c_idxs, size=800, replace=False))
    eval_idxs = np.sort(np.concatenate(eval_idxs_list))
    x_va_fast = np.empty((len(eval_idxs), 2, tm.INPUT_H, tm.INPUT_W), dtype=np.float32)
    for j, i in enumerate(eval_idxs):
        x_va_fast[j] = _to_2ch(X_va_u8[i], ch1)
    y_va_fast = y_va_np[eval_idxs]
    src_va_fast = src_va[eval_idxs]
    va_present = sorted(set(int(v) for v in y_va_np))
    imslp_mask_fast = np.array([s.startswith("imslp:") for s in src_va_fast], dtype=bool)
    urtext_mask_fast = ~imslp_mask_fast
    print(f"Stratified fast-eval subset: {len(eval_idxs):,}/{len(y_va_np):,} val crops (100% of rest_1_2, acc_n, acc_b, clef_alto, Urtext)", flush=True)

    model = ConvNeXtTinyT2a(num_classes=n_cls).to(device)
    n_params = sum(p.numel() for p in model.parameters())
    print(f"ConvNeXt-Tiny-T2a params: {n_params:,} | real_classes={len(tr_by_cls)}/32 | samples/ep={int(per_cls_counts.sum()):,}", flush=True)

    # Mild loss weight boost for hard real-scan classes
    loss_w = torch.ones(n_cls, dtype=torch.float32, device=device)
    for hid in hard_ids:
        loss_w[hid] = 1.35

    opt = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=2e-4)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, args.epochs))

    best_score = -1.0
    best_state = None
    best_metrics: Dict[str, object] = {}
    best_probs_va: Optional[np.ndarray] = None

    for ep in range(1, args.epochs + 1):
        ep_t0 = time.perf_counter()
        erng = np.random.default_rng(args.seed + ep * 1009)
        total = int(per_cls_counts.sum())
        xs = np.empty((total, 2, tm.INPUT_H, tm.INPUT_W), dtype=np.float32)
        ys = np.empty((total,), dtype=np.int64)
        ptr = 0
        for cid in range(n_cls):
            cnt = int(per_cls_counts[cid])
            if cnt == 0:
                continue
            pool = tr_by_cls.get(cid)
            if pool is not None and len(pool) > 0:
                picks = pool[erng.integers(0, len(pool), size=cnt)]
                for idx in picks:
                    tag = str(erng.choice(tags, p=probs_deg))
                    xs[ptr] = _to_2ch(_aug_real_ink(X_tr_u8[idx], tag, erng), ch1)
                    ys[ptr] = cid
                    ptr += 1
            else:
                for _ in range(cnt):
                    tag = str(erng.choice(tags, p=probs_deg))
                    crop = render_distinct_glyph_crop(cid, tag, erng)
                    xs[ptr] = crop.transpose(2, 0, 1).astype(np.float32) / 128.0
                    ys[ptr] = cid
                    ptr += 1

        perm = erng.permutation(total)
        x_ep = torch.from_numpy(xs[perm])
        y_ep = torch.from_numpy(ys[perm])

        model.train()
        tr_loss, nb = 0.0, 0
        for i in range(0, total, args.batch_size):
            xb = x_ep[i : i + args.batch_size].to(device)
            yb = y_ep[i : i + args.batch_size].to(device)
            opt.zero_grad(set_to_none=True)
            loss = F.cross_entropy(model(xb), yb, weight=loss_w, label_smoothing=0.03)
            loss.backward()
            opt.step()
            tr_loss += float(loss.item())
            nb += 1
        sched.step()

        # Batched eval on stratified unseen holdout
        model.eval()
        logits_chunks = []
        with torch.no_grad():
            for i in range(0, len(y_va_fast), 256):
                xb = torch.from_numpy(x_va_fast[i : i + 256]).to(device)
                logits_chunks.append(model(xb).cpu())
        logits_va = torch.cat(logits_chunks, dim=0)
        probs_va = F.softmax(logits_va, dim=1).numpy()
        preds_va = probs_va.argmax(axis=1)

        micro = float((preds_va == y_va_fast).mean())
        imslp_micro = float((preds_va[imslp_mask_fast] == y_va_fast[imslp_mask_fast]).mean()) if imslp_mask_fast.any() else 0.0
        urtext_micro = float((preds_va[urtext_mask_fast] == y_va_fast[urtext_mask_fast]).mean()) if urtext_mask_fast.any() else 0.0

        per_c = {}
        per_c_imslp = {}
        for c in va_present:
            cname = tm.TIER2A_CLASSES[c]
            m_all = (y_va_fast == c)
            if not m_all.any():
                continue
            per_c[cname] = {"acc": round(float((preds_va[m_all] == c).mean()), 4), "n": int(m_all.sum())}
            m_im = m_all & imslp_mask_fast
            if m_im.any():
                per_c_imslp[cname] = {"acc": round(float((preds_va[m_im] == c).mean()), 4), "n": int(m_im.sum())}

        macro_n5 = float(np.mean([v["acc"] for v in per_c.values() if v["n"] >= 5]))
        imslp_macro_n5 = (
            float(np.mean([v["acc"] for v in per_c_imslp.values() if v["n"] >= 5]))
            if any(v["n"] >= 5 for v in per_c_imslp.values()) else macro_n5
        )
        hard_accs = {c: per_c_imslp.get(c, per_c.get(c, {"acc": 0.0, "n": 0}))["acc"] for c in HARD_FOCUS_CLASSES}
        hard_mean = float(np.mean(list(hard_accs.values())))
        # Selection score balances real-scan macro accuracy + hard-class accuracy
        sel_score = 0.65 * imslp_macro_n5 + 0.35 * hard_mean

        print(
            f"Ep {ep:02d}/{args.epochs:02d} | loss={tr_loss/max(1,nb):.4f} | "
            f"micro={micro*100:.2f}% (imslp={imslp_micro*100:.2f}%, urtext={urtext_micro*100:.2f}%) | "
            f"imslp_macro={imslp_macro_n5*100:.2f}% | "
            f"nh_half={hard_accs['nh_half']*100:.1f}% rest_1_2={hard_accs['rest_1_2']*100:.1f}% acc_n={hard_accs['acc_n']*100:.1f}% | "
            f"{time.perf_counter()-ep_t0:.1f}s",
            flush=True,
        )

        if sel_score >= best_score:
            best_score = sel_score
            best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
            best_probs_va = probs_va
            best_metrics = {
                "micro": round(micro, 4),
                "imslp_micro": round(imslp_micro, 4),
                "urtext_micro": round(urtext_micro, 4),
                "macro_n5": round(macro_n5, 4),
                "imslp_macro_n5": round(imslp_macro_n5, 4),
                "hard_focus_imslp": {k: round(v, 4) for k, v in hard_accs.items()},
                "per_class_all": per_c,
                "per_class_imslp": per_c_imslp,
                "best_epoch": ep,
            }

    if best_state is not None:
        model.load_state_dict(best_state)
    model = model.cpu()
    fp32_dict = export_torch_to_tier2a_dict(model)
    tm.export_safetensors_int8(
        fp32_dict,
        args.out,
        extra_meta={
            "trainer": "train_tier2a_torch.py",
            "train_source": "imslp-1gb-pd+urtext-05_glyphs",
            "license_gate": "PD+CC0+URTEXT",
            "val_micro": str(best_metrics.get("micro", "")),
            "val_imslp_macro_n5": str(best_metrics.get("imslp_macro_n5", "")),
            "epochs": str(args.epochs),
        },
    )
    chk = tm.verify_safetensors_alignment(args.out)
    rep_path = os.path.splitext(args.out)[0] + ".report.json"
    with open(rep_path, "w", encoding="utf-8") as f:
        json.dump(
            {
                "dataset_npz": str(args.dataset_npz),
                "train_crops": int(len(y_tr_np)),
                "val_crops": int(len(y_va_np)),
                "alignment": chk,
                "metrics": best_metrics,
                "elapsed_s": round(time.perf_counter() - t0, 2),
            },
            f,
            indent=2,
        )
    print(
        f"EXPORTED: {args.out} | {chk['total_bytes']:,} B "
        f"({chk['i8_tensors']} I8, {chk['f32_tensors']} F32, align PASS) | "
        f"report={rep_path} | total={time.perf_counter()-t0:.1f}s",
        flush=True,
    )

    if args.audit_json and best_probs_va is not None:
        aud = export_holdout_audit(args.audit_json, X_va_u8[eval_idxs], y_va_fast, src_va_fast, best_probs_va, best_metrics, seed=args.seed)
        print(f"AUDIT JSON: {args.audit_json} ({aud})", flush=True)
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="PyTorch full-backprop trainer for Tier-2a ConvNeXt-Tiny-T2a")
    ap.add_argument("--dataset-npz", default=None, help="Path to merged IMSLP + Urtext .npz dataset")
    ap.add_argument("--samples-per-epoch", type=int, default=12288, help="Class-balanced samples per epoch (--dataset-npz mode)")
    ap.add_argument("--synth-missing", action="store_true", default=True, help="Add light synthetic supplement for classes with 0 real crops")
    ap.add_argument("--no-synth-missing", dest="synth_missing", action="store_false")
    ap.add_argument("--audit-json", default=None, help="Optional path to export unseen-holdout audit JSON with thumbnails")
    ap.add_argument("--train-per-class", type=int, default=48)
    ap.add_argument("--val-per-class", type=int, default=12)
    ap.add_argument("--epochs", type=int, default=8)
    ap.add_argument("--batch-size", type=int, default=64)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--out", default="/tmp/tier2a_trained.safetensors")
    args = ap.parse_args()

    if args.dataset_npz:
        return train_on_npz(args)

    torch.manual_seed(args.seed)
    t0 = time.perf_counter()
    print(f"Building synthetic dataset (train={args.train_per_class}/cls, val={args.val_per_class}/cls, 32 classes)...")
    x_tr, y_tr = build_dataset(args.train_per_class, seed=args.seed)
    x_va, y_va = build_dataset(args.val_per_class, seed=args.seed + 10000)
    print(f"Dataset ready in {time.perf_counter() - t0:.2f}s | train={len(y_tr)} val={len(y_va)}")

    model = ConvNeXtTinyT2a(num_classes=len(tm.TIER2A_CLASSES))
    n_params = sum(p.numel() for p in model.parameters())
    print(f"ConvNeXt-Tiny-T2a params: {n_params:,}")

    opt = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=1e-4)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, args.epochs))

    best_acc = -1.0
    best_state = None
    bs = args.batch_size

    for ep in range(1, args.epochs + 1):
        ep_t0 = time.perf_counter()
        model.train()
        perm = torch.randperm(len(y_tr))
        tr_loss = 0.0
        n_batches = 0
        for i in range(0, len(y_tr), bs):
            idx = perm[i : i + bs]
            xb, yb = x_tr[idx], y_tr[idx]
            opt.zero_grad(set_to_none=True)
            logits = model(xb)
            loss = F.cross_entropy(logits, yb, label_smoothing=0.05)
            loss.backward()
            opt.step()
            tr_loss += float(loss.item())
            n_batches += 1
        sched.step()

        model.eval()
        with torch.no_grad():
            va_logits = model(x_va)
            va_loss = float(F.cross_entropy(va_logits, y_va).item())
            va_acc = float((va_logits.argmax(dim=1) == y_va).float().mean().item())
        print(f"Epoch {ep:02d}/{args.epochs:02d} | loss={tr_loss/max(1,n_batches):.4f} | val_loss={va_loss:.4f} | val_acc={va_acc*100:.2f}% | {time.perf_counter()-ep_t0:.2f}s", flush=True)
        if va_acc >= best_acc:
            best_acc = va_acc
            best_state = {k: v.detach().clone() for k, v in model.state_dict().items()}

    if best_state is not None:
        model.load_state_dict(best_state)
    fp32_dict = export_torch_to_tier2a_dict(model)
    tm.export_safetensors_int8(
        fp32_dict,
        args.out,
        extra_meta={
            "trainer": "train_tier2a_torch.py",
            "train_source": "synthetic-distinct-32cls-9deg",
            "val_acc": f"{best_acc:.4f}",
            "epochs": str(args.epochs),
        },
    )
    chk = tm.verify_safetensors_alignment(args.out)
    print(f"EXPORTED: {args.out} | {chk['total_bytes']} B ({chk['i8_tensors']} I8, {chk['f32_tensors']} F32) | best_val_acc={best_acc*100:.2f}% | total={time.perf_counter()-t0:.2f}s")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
