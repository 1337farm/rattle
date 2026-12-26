#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Full end-to-end PyTorch trainer for `ConvNeXt-Tiny-T2a` (1.71 MB INT8 `.safetensors`).

Matches `tier2a_model.py` & `omr-wasm/src/safetensors.rs` tensor names, shapes,
and 16-byte SIMD128 alignment identically.

Usage:
  PYTHONPATH=/tmp/torch_env python3 examples/urtext-studio-wasm/omr/train_tier2a_torch.py \
      --train-per-class 64 --val-per-class 16 --epochs 8 --batch-size 32 \
      --out /tmp/tier2a_trained.safetensors
"""

from __future__ import annotations

import argparse
import base64
import glob
import json
import os
import sys
import time
from typing import Dict, List, Tuple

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
    elif cname in ("clef_c", "clef_alto"):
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
    # stem: [64, 2, 4, 4] -> [64, 4, 4, 2] -> [64, 32]
    sw = model.stem.weight.detach().cpu().numpy().transpose(0, 2, 3, 1).reshape(64, 32)
    p["stem.w"] = sw.astype(np.float32)
    p["stem.b"] = model.stem.bias.detach().cpu().numpy().astype(np.float32)

    for s_idx, (n_blk, c, _exp) in enumerate(tm.STAGE_SPECS):
        if s_idx > 0:
            ds = model.ds_layers[s_idx - 1]
            dw = ds.weight.detach().cpu().numpy()  # [c, prev_c, 2, 2]
            p[f"ds{s_idx - 1}.w"] = dw.transpose(0, 2, 3, 1).reshape(c, -1).astype(np.float32)
            p[f"ds{s_idx - 1}.b"] = ds.bias.detach().cpu().numpy().astype(np.float32)
        for b_idx in range(n_blk):
            blk = model.stages[s_idx][b_idx]
            pfx = f"s{s_idx}.b{b_idx}"
            # dw: [c, 1, 7, 7] -> [49, c]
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
            crop = render_distinct_glyph_crop(c, tag, rng)  # [H, W, 2] int8
            xs[idx] = crop.transpose(2, 0, 1).astype(np.float32) / 128.0
            ys[idx] = c
            idx += 1
    perm = rng.permutation(total)
    return torch.from_numpy(xs[perm]), torch.from_numpy(ys[perm])


HARD_CLASSES: Tuple[str, ...] = ("nh_half", "rest_1_2", "acc_n")
# Weakest real classes that get an additional sampling boost on top of HARD_CLASSES.
EXTRA_BOOST_CLASSES: Tuple[str, ...] = ("nh_whole", "rest_4", "acc_#")


def _collect_capped(pool: List[np.ndarray], arr: np.ndarray, cap: int, rng: np.random.Generator) -> None:
    """Reservoir-add 64x48 uint8 crops into `pool`, keeping at most `cap` items."""
    for row in arr:
        if len(pool) < cap:
            pool.append(row.copy())
        else:
            j = int(rng.integers(0, len(pool) + 1))
            if j < cap:
                pool[j] = row.copy()


def load_real_pools(
    sources: List[str],
    max_per_class_train: int,
    max_per_class_val: int,
    seed: int,
) -> Tuple[Dict[int, List[np.ndarray]], Dict[int, List[np.ndarray]], Dict[str, object]]:
    """Load merged/shard `.npz` crops into per-class capped pools (train + unseen holdout)."""
    rng = np.random.default_rng(seed + 17)
    tr_pools: Dict[int, List[np.ndarray]] = {}
    va_pools: Dict[int, List[np.ndarray]] = {}
    raw_tr_counts: Dict[str, int] = {}
    raw_va_counts: Dict[str, int] = {}
    files: List[str] = []
    for src in sources:
        if os.path.isdir(src):
            files.extend(sorted(glob.glob(os.path.join(src, "shard_*.npz"))))
        elif os.path.isfile(src):
            files.append(src)
    if not files:
        raise RuntimeError(f"No dataset npz found in sources: {sources}")
    for fp in files:
        d = np.load(fp)
        if "X_tr" in d.files and "y_tr" in d.files:
            Xtr, ytr = d["X_tr"], d["y_tr"]
            Xva, yva = d["X_va"], d["y_va"]
        elif "X" in d.files and "y" in d.files:
            X_all = d["X"]
            if X_all.ndim == 4 and X_all.shape[-1] == 2:
                X_all = X_all[..., 0]  # Extract ch0 inverted ink (N, 64, 48)
            elif X_all.ndim == 4 and X_all.shape[1] == 2:
                X_all = X_all[:, 0, :, :]
            y_all = d["y"].astype(np.int64)
            tr_idx = d["train_idx"] if "train_idx" in d.files else np.arange(len(y_all))
            va_idx = d["val_idx"] if "val_idx" in d.files else np.zeros((0,), dtype=np.int64)
            Xtr, ytr = X_all[tr_idx], y_all[tr_idx]
            Xva, yva = X_all[va_idx], y_all[va_idx]
        else:
            raise KeyError(f"Unsupported NPZ schema in {fp}: keys={d.files}")
        for cid, cnt in zip(*np.unique(ytr, return_counts=True)):
            name = tm.TIER2A_CLASSES[int(cid)]
            raw_tr_counts[name] = raw_tr_counts.get(name, 0) + int(cnt)
            _collect_capped(tr_pools.setdefault(int(cid), []), Xtr[ytr == cid], max_per_class_train, rng)
        for cid, cnt in zip(*np.unique(yva, return_counts=True)):
            name = tm.TIER2A_CLASSES[int(cid)]
            raw_va_counts[name] = raw_va_counts.get(name, 0) + int(cnt)
            _collect_capped(va_pools.setdefault(int(cid), []), Xva[yva == cid], max_per_class_val, rng)
        del d, Xtr, ytr, Xva, yva
    stats: Dict[str, object] = {
        "sources": len(files),
        "raw_train_total": int(sum(raw_tr_counts.values())),
        "raw_val_total": int(sum(raw_va_counts.values())),
        "raw_train_per_class": dict(sorted(raw_tr_counts.items())),
        "raw_val_per_class": dict(sorted(raw_va_counts.items())),
    }
    print(
        f"Loaded {len(files)} npz source(s): train classes={len(tr_pools)} "
        f"({sum(len(v) for v in tr_pools.values()):,} capped crops), "
        f"holdout classes={len(va_pools)} ({sum(len(v) for v in va_pools.values()):,} capped crops) | "
        f"raw train={stats['raw_train_total']:,}, raw holdout={stats['raw_val_total']:,}",
        flush=True,
    )
    return tr_pools, va_pools, stats


def fill_missing_with_synthetic(tr_pools: Dict[int, List[np.ndarray]], va_pools: Dict[int, List[np.ndarray]], seed: int) -> Dict[str, int]:
    """Add synthetic crops for classes with almost no real-scan crops (e.g. digits, dynamics)."""
    tags = [t for t, _ in tbase.DEGRADATION_WEIGHTS]
    probs = [pr for _, pr in tbase.DEGRADATION_WEIGHTS]
    filled: Dict[str, int] = {}
    for cid in range(len(tm.TIER2A_CLASSES)):
        if len(tr_pools.get(cid, [])) >= 600:
            continue
        rng = np.random.default_rng(seed + cid * 101)
        for n_target, target in ((2500, tr_pools.setdefault(cid, [])), (300, va_pools.setdefault(cid, []))):
            for _ in range(n_target):
                tag = str(rng.choice(tags, p=probs))
                crop = render_distinct_glyph_crop(cid, tag, rng)
                ink = np.clip(crop[..., 0].astype(np.int16) + 128, 0, 255).astype(np.uint8)
                target.append(ink)
        filled[tm.TIER2A_CLASSES[cid]] = 2500
    if filled:
        print(f"Synthetic fill for {len(filled)} sparse/absent classes: {', '.join(filled)}", flush=True)
    return filled


def _select_torch_device() -> torch.device:
    if torch.cuda.is_available():
        return torch.device("cuda")
    if hasattr(torch.backends, "mps") and torch.backends.mps.is_available():
        return torch.device("mps")
    return torch.device("cpu")


def _chunked_logits(model: nn.Module, x: torch.Tensor, bs: int = 256) -> torch.Tensor:
    """Batched inference so a large holdout set does not allocate a giant activation."""
    dev = next(model.parameters()).device
    outs: List[torch.Tensor] = []
    with torch.no_grad():
        for i in range(0, len(x), bs):
            outs.append(model(x[i : i + bs].to(dev)).cpu())
    if not outs:
        return torch.zeros((0, model.head.out_features))
    return torch.cat(outs, dim=0)


def _augment_ink(ink_u8: np.ndarray, tag: str, erng: np.random.Generator) -> np.ndarray:
    out = tbase._apply_degradation(ink_u8, tag, erng)
    if erng.random() < 0.75:
        out = np.clip(out.astype(np.float32) * float(erng.uniform(0.62, 1.35)) + float(erng.uniform(-10.0, 12.0)), 0, 255).astype(np.uint8)
    if erng.random() < 0.65:
        dx, dy = int(erng.integers(-2, 3)), int(erng.integers(-2, 3))
        if dx != 0 or dy != 0:
            out = cv2.warpAffine(out, np.float32([[1, 0, dx], [0, 1, dy]]), (out.shape[1], out.shape[0]), borderValue=0)
    return out


def _ink_to_2ch(ink_u8: np.ndarray, ch1: np.ndarray) -> np.ndarray:
    ch0 = (ink_u8.astype(np.int16) - 128).astype(np.int8)
    return np.stack([ch0, ch1], axis=0).astype(np.float32) / 128.0


def main() -> int:
    ap = argparse.ArgumentParser(description="PyTorch full-backprop trainer for Tier-2a ConvNeXt-Tiny-T2a")
    ap.add_argument("--train-per-class", type=int, default=48)
    ap.add_argument("--val-per-class", type=int, default=12)
    ap.add_argument("--epochs", type=int, default=6)
    ap.add_argument("--batch-size", type=int, default=32)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--out", default="/tmp/tier2a_trained.safetensors")
    ap.add_argument("--dataset", nargs="*", default=[], help="Dataset .npz files or shard dirs (real scans + Urtext crops). Empty = synthetic.")
    ap.add_argument("--samples-per-epoch", type=int, default=16384, help="Samples per epoch for dataset mode")
    ap.add_argument("--max-per-class-train", type=int, default=4000)
    ap.add_argument("--max-per-class-val", type=int, default=600)
    ap.add_argument("--hard-class-boost", type=float, default=2.0, help="Sampling weight multiplier for nh_half, rest_1_2, acc_n")
    ap.add_argument("--extra-boost", type=float, default=4.0, help="Sampling weight multiplier for nh_whole, rest_4, acc_#")
    ap.add_argument("--holdout-json", default="", help="Write unseen-holdout detected-vs-asserted items JSON for spot-check app")
    ap.add_argument("--holdout-items", type=int, default=480)
    ap.add_argument("--metadata-json", default="", help="Write training summary JSON (metrics, alignment)")
    args = ap.parse_args()

    threads = int(os.environ.get("OMP_NUM_THREADS", "0") or 0)
    if threads > 0:
        torch.set_num_threads(threads)
    torch.manual_seed(args.seed)
    t0 = time.perf_counter()
    dataset_stats: Dict[str, object] = {}

    if args.dataset:
        tr_pools, va_pools, real_stats = load_real_pools(args.dataset, args.max_per_class_train, args.max_per_class_val, args.seed)
        synthetic_fill = fill_missing_with_synthetic(tr_pools, va_pools, args.seed)
        dataset_stats = {
            **real_stats,
            "synthetic_fill_per_class": synthetic_fill,
            "train_used_per_class": {tm.TIER2A_CLASSES[c]: len(p) for c, p in sorted(tr_pools.items())},
            "holdout_used_per_class": {tm.TIER2A_CLASSES[c]: len(p) for c, p in sorted(va_pools.items())},
            "train_used_total": int(sum(len(p) for p in tr_pools.values())),
            "holdout_used_total": int(sum(len(p) for p in va_pools.values())),
        }
        ch1_np = tbase._draw_staff_pos_channel(tm.INPUT_H, tm.INPUT_W, tm.CROP_SCALE_PX_PER_SP)

        va_x_list: List[np.ndarray] = []
        va_y_list: List[int] = []
        va_uid_list: List[Tuple[int, int]] = []
        for cid, pool in sorted(va_pools.items()):
            for j, ink in enumerate(pool):
                va_x_list.append(_ink_to_2ch(ink, ch1_np))
                va_y_list.append(cid)
                va_uid_list.append((cid, j))
        x_va = torch.from_numpy(np.stack(va_x_list, axis=0)) if va_x_list else torch.zeros((0, 2, 64, 48))
        y_va = np.array(va_y_list, dtype=np.int64)
        present = sorted(c for c in set(va_y_list) if va_y_list.count(c) >= 5)
        print(f"Dataset ready in {time.perf_counter() - t0:.2f}s | holdout={len(y_va):,}", flush=True)
    else:
        tr_pools = {}
        print(f"Building synthetic dataset (train={args.train_per_class}/cls, val={args.val_per_class}/cls, 32 classes)...")
        x_tr, y_tr = build_dataset(args.train_per_class, seed=args.seed)
        x_va, y_va = build_dataset(args.val_per_class, seed=args.seed + 10000)
        y_va_np = y_va.numpy()
        present = sorted(c for c in set(y_va_np.tolist()) if int((y_va_np == c).sum()) >= 5)
        print(f"Dataset ready in {time.perf_counter() - t0:.2f}s | train={len(y_tr)} val={len(y_va)}")

    device = _select_torch_device()
    model = ConvNeXtTinyT2a(num_classes=len(tm.TIER2A_CLASSES)).to(device)
    n_params = sum(p.numel() for p in model.parameters())
    print(f"ConvNeXt-Tiny-T2a params: {n_params:,} | device={device}", flush=True)

    opt = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=1e-4)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, args.epochs))

    hard_ids = {tm.TIER2A_CLASSES.index(c) for c in HARD_CLASSES}
    extra_ids = {tm.TIER2A_CLASSES.index(c) for c in EXTRA_BOOST_CLASSES}
    boost_by_class = {
        c: round(
            args.hard_class_boost * (args.extra_boost if tm.TIER2A_CLASSES.index(c) in extra_ids else 1.0),
            4,
        )
        for c in tm.TIER2A_CLASSES
        if tm.TIER2A_CLASSES.index(c) in hard_ids or tm.TIER2A_CLASSES.index(c) in extra_ids
    }
    tags = [t for t, _ in tbase.DEGRADATION_WEIGHTS]
    probs = [pr for _, pr in tbase.DEGRADATION_WEIGHTS]

    best_acc = -1.0
    best_state = None
    best_metrics: Dict[str, object] = {}
    bs = args.batch_size

    for ep in range(1, args.epochs + 1):
        ep_t0 = time.perf_counter()
        erng = np.random.default_rng(args.seed + ep * 7919)
        model.train()
        tr_loss = 0.0
        n_batches = 0

        if args.dataset:
            cls_ids = sorted(tr_pools.keys())
            w = {
                c: (
                    args.hard_class_boost * (args.extra_boost if c in extra_ids else 1.0)
                    if c in hard_ids or c in extra_ids
                    else 1.0
                )
                for c in cls_ids
            }
            wsum = sum(w.values())
            counts = {c: int(args.samples_per_epoch * w[c] / wsum) for c in cls_ids}
            rem = args.samples_per_epoch - sum(counts.values())
            for c in cls_ids[:rem]:
                counts[c] += 1
            xs = np.empty((args.samples_per_epoch, 2, 64, 48), dtype=np.float32)
            ys = np.empty((args.samples_per_epoch,), dtype=np.int64)
            idx = 0
            for cid in cls_ids:
                pool = tr_pools[cid]
                n_c = counts[cid]
                picks = erng.integers(0, len(pool), size=n_c)
                for j in picks:
                    ink = _augment_ink(pool[int(j)], str(erng.choice(tags, p=probs)), erng)
                    xs[idx] = _ink_to_2ch(ink, ch1_np)
                    ys[idx] = cid
                    idx += 1
            perm = erng.permutation(idx)
            x_ep = torch.from_numpy(xs[:idx][perm])
            y_ep = torch.from_numpy(ys[:idx][perm])
            total = idx
        else:
            perm_t = torch.randperm(len(y_tr))
            x_ep, y_ep = x_tr[perm_t], y_tr[perm_t]
            total = len(y_tr)

        for i in range(0, total, bs):
            xb, yb = x_ep[i : i + bs].to(device), y_ep[i : i + bs].to(device)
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
            y_va_t = torch.as_tensor(y_va, dtype=torch.long)
            va_logits = _chunked_logits(model, x_va)
            va_loss = float(F.cross_entropy(va_logits, y_va_t).item())
            va_pred = va_logits.argmax(dim=1).numpy()
            y_eval = y_va_t.numpy()
            va_acc = float((va_pred == y_eval).mean())
            per_c = {tm.TIER2A_CLASSES[c]: float((va_pred[y_eval == c] == c).mean()) for c in present}
            macro = float(np.mean([per_c[tm.TIER2A_CLASSES[c]] for c in present])) if present else 0.0
            hard_present = [tm.TIER2A_CLASSES[c] for c in present if c in hard_ids and tm.TIER2A_CLASSES[c] in per_c]
            hard_macro = float(np.mean([per_c[k] for k in hard_present])) if hard_present else macro
            hard_acc = 0.5 * macro + 0.5 * hard_macro
        hard_str = " ".join(f"{k}={per_c[k]*100:.1f}%" for k in hard_present)
        print(
            f"Epoch {ep:02d}/{args.epochs:02d} | loss={tr_loss/max(1,n_batches):.4f} | val_loss={va_loss:.4f} | "
            f"val_acc={va_acc*100:.2f}% | macro={macro*100:.2f}% | hard[{hard_str}] | {time.perf_counter()-ep_t0:.2f}s",
            flush=True,
        )
        if hard_acc >= best_acc:
            best_acc = hard_acc
            best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
            best_metrics = {
                "val_acc": round(va_acc, 4),
                "macro": round(macro, 4),
                "hard_macro": round(hard_macro, 4),
                "per_class": {k: round(v, 4) for k, v in per_c.items()},
            }
            best_hard_macro = hard_macro

    if best_state is not None:
        model.load_state_dict({k: v.to(device) for k, v in best_state.items()})

    # Holdout predictions for the Canvas spot-check app (detected vs asserted).
    if args.holdout_json:
        model.eval()
        with torch.no_grad():
            va_logits = _chunked_logits(model, x_va)
            va_probs = F.softmax(va_logits, dim=1)
            va_pred = va_logits.argmax(dim=1).numpy()
            y_eval = torch.as_tensor(y_va, dtype=torch.long).numpy()
        hrng = np.random.default_rng(args.seed + 4242)
        items: List[Dict[str, object]] = []
        if args.dataset:
            # Balanced sample across holdout classes, with extra weight on hard classes.
            per_cls_pick = max(1, args.holdout_items // max(1, len(va_pools)))
            for cid, pool in sorted(va_pools.items()):
                cand = [j for j, (c2, _) in enumerate(va_uid_list) if c2 == cid]
                n_take = min(len(cand), per_cls_pick * (2 if cid in hard_ids else 1))
                chosen = hrng.choice(cand, size=n_take, replace=False) if n_take > 0 else []
                for j in chosen:
                    j = int(j)
                    ink = pool[va_uid_list[j][1]]
                    pred_id = int(va_pred[j])
                    conf = float(va_probs[j, pred_id].item())
                    ok, enc = cv2.imencode(".png", ink)
                    if not ok:
                        continue
                    items.append({
                        "asserted": tm.TIER2A_CLASSES[int(y_eval[j])],
                        "detected": tm.TIER2A_CLASSES[pred_id],
                        "confidence": round(conf, 4),
                        "correct": bool(pred_id == int(y_eval[j])),
                        "split": "unseen_holdout",
                        "png_b64": base64.b64encode(enc.tobytes()).decode("ascii"),
                    })
            hrng.shuffle(items)
            items = items[: args.holdout_items]
        else:
            n = len(y_va)
            chosen = hrng.choice(n, size=min(args.holdout_items, n), replace=False)
            for j in chosen:
                j = int(j)
                ink = (((x_va[j, 0].numpy() * 128.0) + 128.0).clip(0, 255)).astype(np.uint8)
                pred_id = int(va_pred[j])
                conf = float(va_probs[j, pred_id].item())
                ok, enc = cv2.imencode(".png", ink)
                if not ok:
                    continue
                items.append({
                    "asserted": tm.TIER2A_CLASSES[int(y_eval[j])],
                    "detected": tm.TIER2A_CLASSES[pred_id],
                    "confidence": round(conf, 4),
                    "correct": bool(pred_id == int(y_eval[j])),
                    "split": "unseen_holdout",
                    "png_b64": base64.b64encode(enc.tobytes()).decode("ascii"),
                })
        summary = {
            "split": "unseen_holdout",
            "holdout_crops": int(len(y_eval)),
            "sampled_items": len(items),
            "accuracy": round(float((va_pred == y_eval).mean()), 4),
            "per_class": best_metrics.get("per_class", {}),
            "hard_classes": list(HARD_CLASSES),
            "items": items,
        }
        os.makedirs(os.path.dirname(os.path.abspath(args.holdout_json)), exist_ok=True)
        with open(args.holdout_json, "w", encoding="utf-8") as f:
            json.dump(summary, f, separators=(",", ":"))
        print(f"Wrote holdout predictions: {args.holdout_json} ({len(items)} items)", flush=True)

    fp32_dict = export_torch_to_tier2a_dict(model)
    info = tm.export_safetensors_int8(
        fp32_dict,
        args.out,
        extra_meta={
            "trainer": "train_tier2a_torch.py",
            "train_source": ("generated-multi-engraver+urtext-05glyphs" if (args.dataset and "generated" in str(args.dataset).lower() or args.dataset and "hierarchical" in str(args.dataset).lower()) else ("dataset-npz+urtext-05glyphs" if args.dataset else "synthetic-distinct-32cls-9deg")),
            "val_acc": f"{best_metrics.get('val_acc', best_acc):.4f}",
            "val_macro_n5": f"{best_metrics.get('macro', 0.0):.4f}",
            "hard_macro": f"{best_metrics.get('hard_macro', 0.0):.4f}",
            "epochs": str(args.epochs),
        },
    )
    chk = tm.verify_safetensors_alignment(args.out)
    print(
        f"EXPORTED: {args.out} | {chk['total_bytes']} B ({chk['i8_tensors']} I8, {chk['f32_tensors']} F32) | "
        f"best_val_acc={best_metrics.get('val_acc', 0.0)*100:.2f}% | total={time.perf_counter()-t0:.2f}s",
        flush=True,
    )
    if args.metadata_json:
        os.makedirs(os.path.dirname(os.path.abspath(args.metadata_json)), exist_ok=True)
        train_config = {
            "mode": "dataset" if args.dataset else "synthetic",
            "dataset_sources": args.dataset,
            "device": str(device),
            "samples_per_epoch": args.samples_per_epoch,
            "epochs": args.epochs,
            "batch_size": args.batch_size,
            "lr": args.lr,
            "seed": args.seed,
            "max_per_class_train": args.max_per_class_train,
            "max_per_class_val": args.max_per_class_val,
            "hard_classes": list(HARD_CLASSES),
            "hard_class_boost": args.hard_class_boost,
            "extra_boost_classes": list(EXTRA_BOOST_CLASSES),
            "extra_boost": args.extra_boost,
            "class_sampling_boost": boost_by_class,
            "holdout_items": args.holdout_items,
            "selection_metric": "0.5*macro + 0.5*hard_macro",
            "train_seconds": round(time.perf_counter() - t0, 2),
        }
        with open(args.metadata_json, "w", encoding="utf-8") as f:
            json.dump(
                {
                    "alignment": chk,
                    "metrics": best_metrics,
                    "config": train_config,
                    "dataset": dataset_stats,
                    "export": info,
                },
                f,
                indent=2,
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
