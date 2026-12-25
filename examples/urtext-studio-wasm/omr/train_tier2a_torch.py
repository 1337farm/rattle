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


def main() -> int:
    ap = argparse.ArgumentParser(description="PyTorch full-backprop trainer for Tier-2a ConvNeXt-Tiny-T2a")
    ap.add_argument("--train-per-class", type=int, default=48)
    ap.add_argument("--val-per-class", type=int, default=12)
    ap.add_argument("--epochs", type=int, default=6)
    ap.add_argument("--batch-size", type=int, default=32)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--out", default="/tmp/tier2a_trained.safetensors")
    args = ap.parse_args()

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
    info = tm.export_safetensors_int8(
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
