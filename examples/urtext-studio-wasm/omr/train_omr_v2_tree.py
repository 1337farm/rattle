#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""End-to-end joint multi-head trainer, out-of-fold auditor, and INT8 exporter for Urtext Studio OMR v2.

Consumes the Zero-Noise Generated-Only Multi-Engraver Tree Factory archive
(`tier2a_hierarchical_stress.npz` from `generate_hierarchical_omr_tree.py`) directly.

Jointly trains all 4 tree heads with exact tensor-name & shape parity with `omr_tree_v2_model.py`:
  1. L0 Page Root (`l0.proj`, `l0.mask`): 3-class macro grid segmentation (staff_music / text_lyric / blank_bg)
     + 128-d page-level context embedding (`P_ctx`).
  2. L1 Mid-Tile Router (`l1.enc`, `l1.route`): 3-class tile dispatch (music / text_lyric / blank)
     + 64-d tile context embedding (`L1_ctx`).
  3. L1 Native Text/Lyric CTC OCR (`l1.ocr_ctc`): 192-token `SCORE_TEXT_VOCAB_192` trained with
     `nn.CTCLoss(blank=0, zero_infinity=True)` over 8 horizontal slice timesteps per 64x64 text tile.
  4. L2 Fine Ink Leaf Classifier (`l2.enc`, `l2.head`) + Cycle-2 FiLM (`film.gamma`, `film.beta`):
     class-balanced Cycle-1 CE + joint Cycle-2 FiLM top-down modulation conditioned on `(P_ctx, L1_ctx)`.

Backends:
  - `torch`: Full PyTorch GPU/CPU training (AdamW, cosine LR, optional CUDA AMP, grad clipping,
    resumable `.pt` checkpoints, and per-channel INT8 PTQ export).
  - `numpy`: Zero-dependency pure-NumPy multi-head trainer for fast local verification, calibration,
    quantization SNR auditing, and 16-byte SIMD128 `.safetensors` verification.
  - `auto` (default): Uses `torch` when installed, otherwise falls back cleanly to `numpy`.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
os.environ.setdefault("PYTORCH_ENABLE_MPS_FALLBACK", "1")
import sys
import time
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

import numpy as np

from omr_tree_v2_model import (
    MODEL_VERSION,
    get_active_conformance_provenance,
    L0_GRID_H,
    L0_GRID_W,
    L0_INPUT_H,
    L0_INPUT_W,
    L0_MASK_CHANNELS,
    L1_CTX_DIM,
    L1_TEXT_VOCAB_SIZE,
    L1_TILE_H,
    L1_TILE_W,
    L2_FEAT_DIM,
    P_CTX_DIM,
    class_names_for_head,
    compute_tree_v2_arena_layout,
    export_tree_v2_safetensors_i8,
    export_tree_v2_safetensors_mpbd,
    forward_l2_cycle1_and_cycle2_film,
    init_tree_v2_weights,
    CONV_STEM_CHANNELS,
    resolve_l2_input_dim,
    use_conv_stem_for_profile,
    resolve_profile_dims,
    _pool_l0_features,
    _pool_l2_leaf,
    _pool_l2_leaf_batch,
    _softmax,
)
from tier2a_model import quantize_per_channel_i8


def compute_class_weights(y: np.ndarray, num_classes: int, *, power: float = 0.5) -> np.ndarray:
    """Inverse-frequency smoothed class weights to boost rare long-tail symbols."""
    counts = np.bincount(y.astype(np.int64), minlength=num_classes).astype(np.float32)
    weights = np.ones((num_classes,), dtype=np.float32)
    present = counts > 0
    if np.any(present):
        med = float(np.median(counts[present]))
        weights[present] = np.clip((med / counts[present]) ** power, 0.5, 6.0)
    return weights


def compute_ptq_quantization_snr(weights: Mapping[str, np.ndarray]) -> Dict[str, float]:
    """Measure per-channel INT8 PTQ reconstruction SNR (dB) and cosine similarity."""
    snrs: List[float] = []
    cosines: List[float] = []
    for name, arr in sorted(weights.items()):
        if not (name.endswith(".w") and arr.ndim >= 2):
            continue
        w = np.asarray(arr, dtype=np.float32)
        q, scales = quantize_per_channel_i8(w)
        w_hat = q.astype(np.float32) * scales.reshape((-1,) + (1,) * (w.ndim - 1))
        err = w - w_hat
        sig_pow = float(np.sum(w * w)) + 1e-12
        err_pow = float(np.sum(err * err)) + 1e-12
        snrs.append(10.0 * math.log10(sig_pow / err_pow))
        dot = float(np.sum(w * w_hat))
        denom = math.sqrt(sig_pow * (float(np.sum(w_hat * w_hat)) + 1e-12))
        cosines.append(dot / max(denom, 1e-12))
    return {
        "mean_snr_db": round(float(np.mean(snrs)) if snrs else 0.0, 2),
        "min_snr_db": round(float(np.min(snrs)) if snrs else 0.0, 2),
        "mean_cosine_sim": round(float(np.mean(cosines)) if cosines else 1.0, 6),
    }


def audit_oof_anomalies(
    probs: np.ndarray,
    y_true: np.ndarray,
    *,
    class_names: Sequence[str],
    top_k: int = 20,
    loss_threshold: float = 2.0,
) -> Dict[str, object]:
    """Cleanlab-inspired out-of-fold / validation anomaly & hard-example auditor."""
    n = int(len(y_true))
    if n == 0:
        return {"total_checked": 0, "flagged_count": 0, "flagged_examples": []}
    p_true = np.clip(probs[np.arange(n), y_true], 1e-7, 1.0)
    losses = -np.log(p_true)
    pred = np.argmax(probs, axis=-1)
    order = np.argsort(-losses)
    flagged: List[Dict[str, object]] = []
    for idx in order[:top_k]:
        i = int(idx)
        if float(losses[i]) < loss_threshold and int(pred[i]) == int(y_true[i]):
            continue
        flagged.append({
            "val_index": i,
            "true_class": class_names[int(y_true[i])] if int(y_true[i]) < len(class_names) else str(int(y_true[i])),
            "pred_class": class_names[int(pred[i])] if int(pred[i]) < len(class_names) else str(int(pred[i])),
            "true_prob": round(float(p_true[i]), 4),
            "pred_prob": round(float(probs[i, pred[i]]), 4),
            "ce_loss": round(float(losses[i]), 4),
        })
    return {
        "total_checked": n,
        "flagged_count": int(np.sum((losses >= loss_threshold) | (pred != y_true))),
        "flagged_examples": flagged,
    }


def _extract_l0_cell_features(l0_pages: np.ndarray) -> np.ndarray:
    """Extract per-cell 16-d features (4x4 pooled ink density inside each 8x8 block): (P, 44, 32, 16)."""
    if len(l0_pages) == 0:
        return np.zeros((0, L0_GRID_H, L0_GRID_W, 16), dtype=np.float32)
    arr = (255.0 - np.asarray(l0_pages, dtype=np.float32)) / 255.0
    # (P, 44, 4, 2, 32, 4, 2) -> mean over (3, 6) -> (P, 44, 32, 4, 4) -> (P, 44, 32, 16)
    p = arr.shape[0]
    blk = arr.reshape(p, L0_GRID_H, 4, 2, L0_GRID_W, 4, 2).mean(axis=(3, 6))
    return np.transpose(blk, (0, 1, 3, 2, 4)).reshape(p, L0_GRID_H, L0_GRID_W, 16).astype(np.float32)


def _extract_l1_tile_features(l1_tiles: np.ndarray) -> np.ndarray:
    """Extract 64-d (8x8 pooled ink density) descriptor per 64x64 L1 tile: (T, 64)."""
    if len(l1_tiles) == 0:
        return np.zeros((0, 64), dtype=np.float32)
    arr = (255.0 - np.asarray(l1_tiles, dtype=np.float32)) / 255.0
    t = arr.shape[0]
    return arr.reshape(t, 8, 8, 8, 8).mean(axis=(2, 4)).reshape(t, 64).astype(np.float32)


def _extract_l1_ctc_slice_features(l1_tiles: np.ndarray, num_steps: int = 16) -> np.ndarray:
    """Extract `num_steps` horizontal slice 64-d features per 64x64 text tile for CTC decoding: (T, num_steps, 64)."""
    if len(l1_tiles) == 0:
        return np.zeros((0, num_steps, 64), dtype=np.float32)
    arr = (255.0 - np.asarray(l1_tiles, dtype=np.float32)) / 255.0
    t, h, w = arr.shape[0], arr.shape[1], arr.shape[2]
    if w % num_steps != 0:
        raise ValueError(f"Tile width {w} must be divisible by num_steps={num_steps}")
    strip_w = w // num_steps
    # Pool each (64 x strip_w) vertical strip to (16 x 4) = 64-d feature vector
    if strip_w >= 4 and strip_w % 4 == 0:
        strips = arr.reshape(t, 16, h // 16, num_steps, 4, strip_w // 4).mean(axis=(2, 5))  # (T, 16, num_steps, 4)
        return np.transpose(strips, (0, 2, 1, 3)).reshape(t, num_steps, 64).astype(np.float32)
    # Fallback for strip_w < 4: pool height to (64 // strip_w) so (h_out * strip_w == 64)
    h_out = 64 // strip_w
    strips = arr.reshape(t, h_out, h // h_out, num_steps, strip_w).mean(axis=2)
    return np.transpose(strips, (0, 2, 1, 3)).reshape(t, num_steps, 64).astype(np.float32)


def _macro_accuracy(preds: np.ndarray, y_true: np.ndarray) -> float:
    if len(y_true) == 0:
        return 0.0
    accs: List[float] = []
    for c in np.unique(y_true):
        m = y_true == c
        if np.any(m):
            accs.append(float(np.mean(preds[m] == y_true[m])))
    return float(np.mean(accs)) if accs else 0.0


def _gelu_np(x: np.ndarray) -> np.ndarray:
    return (0.5 * x * (1.0 + np.tanh(math.sqrt(2.0 / math.pi) * (x + 0.044715 * (x ** 3))))).astype(np.float32)


def _gelu_grad_np(x: np.ndarray) -> np.ndarray:
    k = math.sqrt(2.0 / math.pi)
    t = np.tanh(k * (x + 0.044715 * (x ** 3)))
    sech2 = 1.0 - t * t
    return (0.5 * (1.0 + t) + 0.5 * x * sech2 * k * (1.0 + 3.0 * 0.044715 * (x ** 2))).astype(np.float32)


def _train_numpy_multihead(
    X_tr: np.ndarray,
    y_tr: np.ndarray,
    X_va: np.ndarray,
    y_va: np.ndarray,
    *,
    l0_pages: np.ndarray,
    l0_masks: np.ndarray,
    l1_tiles: np.ndarray,
    l1_route_y: np.ndarray,
    leaf_page_idx_tr: np.ndarray,
    leaf_page_idx_va: np.ndarray,
    weights: Dict[str, np.ndarray],
    epochs: int = 12,
    lr: float = 0.08,
    batch_size: int = 64,
    weight_decay: float = 1e-4,
    seed: int = 42,
) -> Tuple[Dict[str, np.ndarray], Dict[str, float]]:
    """Pure-NumPy multi-head trainer (L0 mask + L1 router + L2 leaf + Cycle-2 FiLM)."""
    rng = np.random.default_rng(seed)
    num_classes = int(weights["l2.head.w"].shape[0])
    cls_w = compute_class_weights(y_tr, num_classes)

    # 1. Train L0 macro mask head (`l0.mask.w`, `l0.mask.b`) when L0_mask supervision is present
    l0_mask_acc = 0.0
    if len(l0_pages) > 0 and len(l0_masks) == len(l0_pages):
        F_l0 = _extract_l0_cell_features(l0_pages).reshape(-1, 16)
        Y_l0 = l0_masks.reshape(-1).astype(np.int64)
        Wm = weights["l0.mask.w"].copy()
        bm = weights["l0.mask.b"].copy()
        l0_w = compute_class_weights(Y_l0, L0_MASK_CHANNELS)
        for ep in range(max(4, epochs)):
            perm = rng.permutation(len(F_l0))
            ep_lr = lr * 0.5 * (1.0 + math.cos(math.pi * ep / max(1, epochs)))
            for start in range(0, len(F_l0), 512):
                bi = perm[start : start + 512]
                xb, yb = F_l0[bi], Y_l0[bi]
                probs = _softmax(xb @ Wm.T + bm, axis=-1)
                sw = l0_w[yb]
                dlog = probs.copy()
                dlog[np.arange(len(bi)), yb] -= 1.0
                dlog *= (sw[:, None] / max(1.0, float(np.sum(sw))))
                Wm -= ep_lr * (dlog.T @ xb + weight_decay * Wm)
                bm -= ep_lr * np.sum(dlog, axis=0)
        weights["l0.mask.w"] = Wm.astype(np.float32)
        weights["l0.mask.b"] = bm.astype(np.float32)
        l0_mask_acc = float(np.mean(np.argmax(F_l0 @ Wm.T + bm, axis=-1) == Y_l0))

    # 2. Train L1 tile router (`l1.enc`, `l1.route`) when L1_tiles supervision is present
    l1_route_acc = 0.0
    if len(l1_tiles) > 0 and len(l1_route_y) == len(l1_tiles):
        F_l1 = _extract_l1_tile_features(l1_tiles)
        Y_l1 = l1_route_y.astype(np.int64)
        We = weights["l1.enc.w"].copy()
        be = weights["l1.enc.b"].copy()
        Wr = weights["l1.route.w"].copy()
        br = weights["l1.route.b"].copy()
        l1_w = compute_class_weights(Y_l1, 3)
        for ep in range(max(4, epochs)):
            perm = rng.permutation(len(F_l1))
            ep_lr = lr * 0.5 * (1.0 + math.cos(math.pi * ep / max(1, epochs)))
            for start in range(0, len(F_l1), batch_size):
                bi = perm[start : start + batch_size]
                xb, yb = F_l1[bi], Y_l1[bi]
                z1 = xb @ We.T + be
                h1 = _gelu_np(z1)
                probs = _softmax(h1 @ Wr.T + br, axis=-1)
                sw = l1_w[yb]
                dlog = probs.copy()
                dlog[np.arange(len(bi)), yb] -= 1.0
                dlog *= (sw[:, None] / max(1.0, float(np.sum(sw))))
                gWr = dlog.T @ h1 + weight_decay * Wr
                gbr = np.sum(dlog, axis=0)
                dz1 = (dlog @ Wr) * _gelu_grad_np(z1)
                We -= ep_lr * (dz1.T @ xb + weight_decay * We)
                be -= ep_lr * np.sum(dz1, axis=0)
                Wr -= ep_lr * gWr
                br -= ep_lr * gbr
        weights["l1.enc.w"] = We.astype(np.float32)
        weights["l1.enc.b"] = be.astype(np.float32)
        weights["l1.route.w"] = Wr.astype(np.float32)
        weights["l1.route.b"] = br.astype(np.float32)
        l1_h = np.maximum(0.0, F_l1 @ We.T + be)
        l1_route_acc = float(np.mean(np.argmax(l1_h @ Wr.T + br, axis=-1) == Y_l1))

    # 3. Train L2 leaf head (`l2.enc`, `l2.head`) + Cycle-2 FiLM (`film.gamma`, `film.beta`)
    F_tr = np.stack([_pool_l2_leaf(X_tr[i]) for i in range(len(X_tr))], axis=0).astype(np.float32)
    F_va = np.stack([_pool_l2_leaf(X_va[i]) for i in range(len(X_va))], axis=0).astype(np.float32) if len(X_va) else np.zeros((0, 96), dtype=np.float32)

    # Precompute page context embeddings P_ctx for FiLM conditioning
    if len(l0_pages) > 0:
        P_all = np.stack([
            np.maximum(0.0, _pool_l0_features(l0_pages[p]) @ weights["l0.proj.w"].T + weights["l0.proj.b"])
            for p in range(len(l0_pages))
        ], axis=0).astype(np.float32)
    else:
        P_all = np.zeros((0, P_CTX_DIM), dtype=np.float32)

    def _ctx_for_leaves(pidx: np.ndarray) -> np.ndarray:
        out = np.zeros((len(pidx), P_CTX_DIM + L1_CTX_DIM), dtype=np.float32)
        if len(P_all) > 0:
            valid = (pidx >= 0) & (pidx < len(P_all))
            out[valid, :P_CTX_DIM] = P_all[pidx[valid]]
        return out

    C_tr = _ctx_for_leaves(leaf_page_idx_tr)
    C_va = _ctx_for_leaves(leaf_page_idx_va)

    W1 = weights["l2.enc.w"].copy()
    b1 = weights["l2.enc.b"].copy()
    W2 = weights["l2.head.w"].copy()
    b2 = weights["l2.head.b"].copy()
    Wg = weights["film.gamma.w"].copy()
    bg = weights["film.gamma.b"].copy()
    Wb = weights["film.beta.w"].copy()
    bb = weights["film.beta.b"].copy()

    n = len(F_tr)
    init_loss = 0.0
    final_loss = 0.0
    for ep in range(epochs):
        perm = rng.permutation(n)
        ep_lr = lr * 0.5 * (1.0 + math.cos(math.pi * ep / max(1, epochs)))
        ep_loss = 0.0
        for start in range(0, n, batch_size):
            bidx = perm[start : start + batch_size]
            xb, yb, cb = F_tr[bidx], y_tr[bidx], C_tr[bidx]
            bs = len(bidx)
            sw = cls_w[yb]
            sw_norm = sw / max(1.0, float(np.sum(sw)))

            # Cycle-1 forward
            z1 = xb @ W1.T + b1
            h1 = _gelu_np(z1)
            probs1 = _softmax(h1 @ W2.T + b2, axis=-1)
            p_y1 = np.clip(probs1[np.arange(bs), yb], 1e-7, 1.0)
            ep_loss += float(np.sum(-np.log(p_y1) * sw))

            dlog1 = probs1.copy()
            dlog1[np.arange(bs), yb] -= 1.0
            dlog1 *= sw_norm[:, None]

            # Cycle-2 FiLM forward (joint modulation)
            gamma = cb @ Wg.T + bg
            beta = cb @ Wb.T + bb
            h2 = h1 * gamma + beta
            probs2 = _softmax(h2 @ W2.T + b2, axis=-1)
            dlog2 = probs2.copy()
            dlog2[np.arange(bs), yb] -= 1.0
            dlog2 *= (0.5 * sw_norm[:, None])

            gW2 = dlog1.T @ h1 + dlog2.T @ h2 + weight_decay * W2
            gb2 = np.sum(dlog1 + dlog2, axis=0)
            dh2 = dlog2 @ W2
            dh1 = (dlog1 @ W2) + (dh2 * gamma)
            dz1 = dh1 * _gelu_grad_np(z1)

            dgamma = dh2 * h1
            gWg = dgamma.T @ cb + weight_decay * Wg
            gbg = np.sum(dgamma, axis=0)
            gWb = dh2.T @ cb + weight_decay * Wb
            gbb = np.sum(dh2, axis=0)

            W2 -= ep_lr * gW2
            b2 -= ep_lr * gb2
            W1 -= ep_lr * (dz1.T @ xb + weight_decay * W1)
            b1 -= ep_lr * np.sum(dz1, axis=0)
            Wg -= (0.25 * ep_lr) * gWg
            bg -= (0.25 * ep_lr) * gbg
            Wb -= (0.25 * ep_lr) * gWb
            bb -= (0.25 * ep_lr) * gbb

        avg_loss = ep_loss / max(1, n)
        if ep == 0:
            init_loss = avg_loss
        final_loss = avg_loss

    weights["l2.enc.w"] = W1.astype(np.float32)
    weights["l2.enc.b"] = b1.astype(np.float32)
    weights["l2.head.w"] = W2.astype(np.float32)
    weights["l2.head.b"] = b2.astype(np.float32)
    weights["film.gamma.w"] = Wg.astype(np.float32)
    weights["film.gamma.b"] = bg.astype(np.float32)
    weights["film.beta.w"] = Wb.astype(np.float32)
    weights["film.beta.b"] = bb.astype(np.float32)

    def _eval_split(F_s: np.ndarray, C_s: np.ndarray, y_s: np.ndarray) -> Tuple[float, float, float]:
        if len(y_s) == 0:
            return 0.0, 0.0, 0.0
        h1 = _gelu_np(F_s @ W1.T + b1)
        p1 = np.argmax(h1 @ W2.T + b2, axis=-1)
        h2 = h1 * (C_s @ Wg.T + bg) + (C_s @ Wb.T + bb)
        p2 = np.argmax(h2 @ W2.T + b2, axis=-1)
        return float(np.mean(p1 == y_s)), float(np.mean(p2 == y_s)), _macro_accuracy(p2, y_s)

    tr_c1, tr_c2, _ = _eval_split(F_tr, C_tr, y_tr)
    va_c1, va_c2, va_macro = _eval_split(F_va, C_va, y_va)
    return weights, {
        "train_init_loss": round(init_loss, 4),
        "train_final_loss": round(final_loss, 4),
        "train_acc": round(tr_c1, 4),
        "val_acc": round(va_c1, 4),
        "cycle2_val_acc": round(va_c2, 4),
        "val_macro_acc": round(va_macro, 4),
        "l0_mask_acc": round(l0_mask_acc, 4),
        "l1_route_acc": round(l1_route_acc, 4),
        "l1_ctc_loss": 0.0,
    }


def build_torch_tree_v2_module(
    num_leaf_classes: int,
    *,
    profile: str = "nano",
    dims_override: Optional[Tuple[int, int, int, int, int]] = None,
    l2_in_dim: Optional[int] = None,
    use_conv_stem: Optional[bool] = None,
    grad_checkpoint: Optional[bool] = None,
):
    """Build a profile-scaled PyTorch OmrTreeV2Module matching ``omr_tree_v2_model.py``."""
    os.environ.setdefault("PYTORCH_ENABLE_MPS_FALLBACK", "1")
    import torch
    import torch.nn as nn
    import torch.nn.functional as F
    import torch.utils.checkpoint as cp

    p_dim, l1_dim, l2_dim, l2_depth, ffn_mult = (
        dims_override if dims_override is not None else resolve_profile_dims(profile)
    )
    stem_enabled = use_conv_stem_for_profile(profile) if use_conv_stem is None else bool(use_conv_stem)
    resolved_l2_in = (
        768
        if stem_enabled
        else int(resolve_l2_input_dim(profile) if l2_in_dim is None else l2_in_dim)
    )

    class OmrTreeV2Module(nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.num_leaf_classes = int(num_leaf_classes)
            self.profile = str(profile)
            self.p_dim = int(p_dim)
            self.l1_dim = int(l1_dim)
            self.use_conv_stem = bool(stem_enabled)
            self.l2_in_dim = int(resolved_l2_in)
            self.l2_dim = int(l2_dim)
            self.l2_depth = int(l2_depth)
            self.ffn_mult = int(ffn_mult)
            self.grad_checkpoint = (self.l2_depth >= 8) if grad_checkpoint is None else bool(grad_checkpoint)
            self.dropout_p = 0.1 if self.l2_depth >= 8 else 0.0

            self.l0_proj = nn.Linear(64, self.p_dim)
            self.l0_mask = nn.Linear(16, L0_MASK_CHANNELS)
            self.l1_enc = nn.Linear(64, self.l1_dim)
            self.l1_route = nn.Linear(self.l1_dim, 3)
            self.l1_ocr_ctc = nn.Linear(self.l1_dim, L1_TEXT_VOCAB_SIZE)
            if self.use_conv_stem:
                c0, c1, c2, c3 = CONV_STEM_CHANNELS
                self.l2_stem = nn.Sequential(
                    nn.Conv2d(c0, c1, kernel_size=3, stride=2, padding=1),
                    nn.BatchNorm2d(c1),
                    nn.SiLU(inplace=True),
                    nn.Conv2d(c1, c2, kernel_size=3, stride=2, padding=1),
                    nn.BatchNorm2d(c2),
                    nn.SiLU(inplace=True),
                    nn.Conv2d(c2, c3, kernel_size=3, stride=2, padding=1),
                    nn.BatchNorm2d(c3),
                    nn.SiLU(inplace=True),
                    nn.AdaptiveAvgPool2d((2, 3)),
                )
            else:
                self.l2_stem = None
            self.l2_enc = nn.Linear(self.l2_in_dim, self.l2_dim)
            self.l2_blocks = nn.ModuleList([
                nn.ModuleDict({
                    "fc1": nn.Linear(self.l2_dim, self.l2_dim * self.ffn_mult),
                    "fc2": nn.Linear(self.l2_dim * self.ffn_mult, self.l2_dim),
                })
                for _ in range(self.l2_depth)
            ])
            if self.l2_depth > 0:
                res_gain = 1.0 / math.sqrt(float(self.l2_depth))
                with torch.no_grad():
                    for blk in self.l2_blocks:
                        blk["fc2"].weight.mul_(res_gain)
                        nn.init.zeros_(blk["fc2"].bias)
                        nn.init.zeros_(blk["fc1"].bias)
            self.l2_head = nn.Linear(self.l2_dim, self.num_leaf_classes)
            self.film_gamma = nn.Linear(self.p_dim + self.l1_dim, self.l2_dim)
            self.film_beta = nn.Linear(self.p_dim + self.l1_dim, self.l2_dim)
            nn.init.ones_(self.film_gamma.bias)
            nn.init.zeros_(self.film_beta.bias)

        def encode_l2(self, x_in: "torch.Tensor", lin_fn=None) -> "torch.Tensor":
            _call = (lambda layer, inp, planes: layer(inp)) if lin_fn is None else lin_fn
            if self.use_conv_stem and self.l2_stem is not None and x_in.ndim == 4:
                x_in = self.l2_stem(x_in).flatten(1)
            feat = F.gelu(_call(self.l2_enc, x_in, 3))
            if self.l2_depth > 0:
                res_scale = 1.0 / math.sqrt(float(self.l2_depth))
                drop_p = self.dropout_p if self.training else 0.0
                for blk in self.l2_blocks:
                    if self.grad_checkpoint and self.training and feat.requires_grad:
                        def _run_blk(h: "torch.Tensor", _b=blk) -> "torch.Tensor":
                            h1 = F.gelu(_call(_b["fc1"], h, 3))
                            if drop_p > 0.0:
                                h1 = F.dropout(h1, p=drop_p, training=True)
                            return h + res_scale * _call(_b["fc2"], h1, 3)
                        feat = cp.checkpoint(_run_blk, feat, use_reentrant=False)
                    else:
                        h1 = F.gelu(_call(blk["fc1"], feat, 3))
                        if drop_p > 0.0:
                            h1 = F.dropout(h1, p=drop_p, training=True)
                        feat = feat + res_scale * _call(blk["fc2"], h1, 3)
            return feat

        def export_to_numpy_dict(self) -> Dict[str, np.ndarray]:
            def _np(t: "torch.Tensor") -> np.ndarray:
                return t.detach().cpu().numpy().astype(np.float32)

            out: Dict[str, np.ndarray] = {
                "l0.proj.w": _np(self.l0_proj.weight),
                "l0.proj.b": _np(self.l0_proj.bias),
                "l0.mask.w": _np(self.l0_mask.weight),
                "l0.mask.b": _np(self.l0_mask.bias),
                "l1.enc.w": _np(self.l1_enc.weight),
                "l1.enc.b": _np(self.l1_enc.bias),
                "l1.route.w": _np(self.l1_route.weight),
                "l1.route.b": _np(self.l1_route.bias),
                "l1.ocr_ctc.w": _np(self.l1_ocr_ctc.weight),
                "l1.ocr_ctc.b": _np(self.l1_ocr_ctc.bias),
                "l2.enc.w": _np(self.l2_enc.weight),
                "l2.enc.b": _np(self.l2_enc.bias),
                "l2.head.w": _np(self.l2_head.weight),
                "l2.head.b": _np(self.l2_head.bias),
                "film.gamma.w": _np(self.film_gamma.weight),
                "film.gamma.b": _np(self.film_gamma.bias),
                "film.beta.w": _np(self.film_beta.weight),
                "film.beta.b": _np(self.film_beta.bias),
            }
            for i, blk in enumerate(self.l2_blocks):
                out[f"l2.blk{i}.fc1.w"] = _np(blk["fc1"].weight)
                out[f"l2.blk{i}.fc1.b"] = _np(blk["fc1"].bias)
                out[f"l2.blk{i}.fc2.w"] = _np(blk["fc2"].weight)
                out[f"l2.blk{i}.fc2.b"] = _np(blk["fc2"].bias)
            if self.use_conv_stem and self.l2_stem is not None:
                # Fold BatchNorm2d into Conv2d (w, b) for exact eval-mode FP32 export
                for idx, (ci, bi) in enumerate(((0, 1), (3, 4), (6, 7))):
                    conv = self.l2_stem[ci]
                    bn = self.l2_stem[bi]
                    inv_std = torch.rsqrt(bn.running_var.detach() + bn.eps)
                    scale = bn.weight.detach() * inv_std
                    w_fold = conv.weight.detach() * scale.view(-1, 1, 1, 1)
                    b_raw = conv.bias.detach() if conv.bias is not None else torch.zeros_like(bn.running_mean)
                    b_fold = (b_raw - bn.running_mean.detach()) * scale + bn.bias.detach()
                    out[f"l2.stem.{idx}.w"] = _np(w_fold)
                    out[f"l2.stem.{idx}.b"] = _np(b_fold)
            return out

    return OmrTreeV2Module()


def _train_torch_multihead(
    X_tr: np.ndarray,
    y_tr: np.ndarray,
    X_va: np.ndarray,
    y_va: np.ndarray,
    *,
    l0_pages: np.ndarray,
    l0_masks: np.ndarray,
    l1_tiles: np.ndarray,
    l1_route_y: np.ndarray,
    l1_ctc_targets: np.ndarray,
    l1_ctc_lengths: np.ndarray,
    l1_page_idx: Optional[np.ndarray] = None,
    leaf_page_idx_tr: np.ndarray,
    leaf_page_idx_va: np.ndarray,
    num_leaf_classes: int,
    profile: str = "nano",
    dims_override: Optional[Tuple[int, int, int, int, int]] = None,
    grad_checkpoint: Optional[bool] = None,
    epochs: int = 12,
    lr: float = 2e-3,
    batch_size: int = 64,
    weight_decay: float = 1e-4,
    seed: int = 42,
    use_amp: bool = True,
    resume_pt: Optional[str] = None,
    init_backbone_from: Optional[str] = None,
    distill_from: Optional[str] = None,
    distill_temp: float = 2.0,
    distill_alpha: float = 0.5,
    save_pt: Optional[str] = None,
    quant: str = "int8",
    use_conv_stem: Optional[bool] = None,
    crop_jitter_px: int = 3,
    affine_aug: bool = True,
) -> Tuple[Dict[str, np.ndarray], Dict[str, object]]:
    """Full PyTorch GPU/MPS/CPU joint multi-head trainer (L0 + L1 Router + L1 CTC-16 + L2 + Cycle-2 FiLM + KD)."""
    # Must be set BEFORE importing torch for Apple Silicon MPS CTCLoss fallback
    os.environ.setdefault("PYTORCH_ENABLE_MPS_FALLBACK", "1")
    import torch
    import torch.nn as nn
    import torch.nn.functional as F

    torch.manual_seed(seed)
    if torch.cuda.is_available():
        device = torch.device("cuda")
    elif hasattr(torch.backends, "mps") and torch.backends.mps.is_available():
        device = torch.device("mps")
    else:
        device = torch.device("cpu")
    amp_enabled = bool(use_amp and device.type == "cuda")

    model = build_torch_tree_v2_module(
        num_leaf_classes,
        profile=profile,
        dims_override=dims_override,
        use_conv_stem=use_conv_stem,
        grad_checkpoint=grad_checkpoint,
    ).to(device)
    p_dim = model.p_dim
    l1_dim = model.l1_dim
    prov = get_active_conformance_provenance()

    def _verify_ckpt_provenance(ckpt_obj: Mapping[str, object], label: str) -> None:
        ckpt_schema = ckpt_obj.get("conformance_schema_version")
        ckpt_sha = ckpt_obj.get("conformance_sha256")
        ckpt_mver = ckpt_obj.get("model_version")
        if not ckpt_schema or ckpt_schema != prov["conformance_schema_version"]:
            raise ValueError(
                f"Refusing to load {label} trained on schema {ckpt_schema!r} "
                f"(active schema is {prov['conformance_schema_version']!r}). Train fresh on current schema."
            )
        if not ckpt_sha or ckpt_sha != prov["conformance_sha256"]:
            raise ValueError(
                f"Refusing to load {label} with mismatched conformance_sha256 {ckpt_sha!r} "
                f"(active is {prov['conformance_sha256']!r})."
            )
        if not ckpt_mver or ckpt_mver != prov["model_version"]:
            raise ValueError(
                f"Refusing to load {label} with mismatched model_version {ckpt_mver!r} "
                f"(active is {prov['model_version']!r})."
            )

    if resume_pt and os.path.isfile(resume_pt):
        ckpt = torch.load(resume_pt, map_location=device)
        _verify_ckpt_provenance(ckpt, "resume checkpoint")
        if "model" in ckpt:
            model.load_state_dict(ckpt["model"], strict=False)
    elif init_backbone_from and os.path.isfile(init_backbone_from):
        # Schema-bump transfer: load ONLY matching backbone encoder shapes (skip classification/CTC heads)
        ckpt = torch.load(init_backbone_from, map_location=device)
        src_sd = ckpt.get("model", ckpt) if isinstance(ckpt, dict) else {}
        cur_sd = model.state_dict()
        backbone_prefixes = ("l0_proj.", "l1_enc.", "l2_stem.", "l2_enc.", "l2_blocks.", "film_gamma.", "film_beta.")
        loaded_sd = {
            k: v for k, v in src_sd.items()
            if k.startswith(backbone_prefixes) and k in cur_sd and tuple(v.shape) == tuple(cur_sd[k].shape)
        }
        if not loaded_sd:
            raise ValueError(
                f"init_backbone_from {init_backbone_from!r} matched 0 compatible backbone tensors "
                f"(expected prefixes {backbone_prefixes})."
            )
        cur_sd.update(loaded_sd)
        model.load_state_dict(cur_sd, strict=True)

    # Optional frozen teacher for Teacher -> Student KL-divergence distillation
    teacher = None
    teacher_profile: Optional[str] = None
    if distill_from:
        t_ckpt = torch.load(distill_from, map_location=device)
        if not isinstance(t_ckpt, dict) or "model" not in t_ckpt:
            raise ValueError(f"--distill-from checkpoint {distill_from!r} is missing a 'model' state dict.")
        _verify_ckpt_provenance(t_ckpt, "distillation teacher")
        t_cls = int(t_ckpt.get("num_leaf_classes", -1))
        if t_cls != num_leaf_classes:
            raise ValueError(
                f"Distillation teacher num_leaf_classes={t_cls} != student num_leaf_classes={num_leaf_classes}."
            )
        teacher_profile = str(t_ckpt.get("model_profile", "nano"))
        t_dims_raw = t_ckpt.get("dims")
        t_dims = tuple(int(x) for x in t_dims_raw) if t_dims_raw is not None else None
        t_l2_in = t_ckpt.get("l2_in_dim")
        if t_l2_in is None and "l2_enc.weight" in t_ckpt["model"]:
            t_l2_in = int(t_ckpt["model"]["l2_enc.weight"].shape[1])
        t_use_stem = t_ckpt.get("use_conv_stem")
        if t_use_stem is None:
            t_use_stem = any(k.startswith("l2_stem.") for k in t_ckpt["model"].keys())
        teacher = build_torch_tree_v2_module(
            num_leaf_classes,
            profile=teacher_profile,
            dims_override=t_dims,
            l2_in_dim=int(t_l2_in) if t_l2_in is not None else None,
            use_conv_stem=bool(t_use_stem),
            grad_checkpoint=False,
        ).to(device)
        teacher.load_state_dict(t_ckpt["model"], strict=True)
        teacher.eval()
        for p in teacher.parameters():
            p.requires_grad_(False)
        if str(t_ckpt.get("quant", "")).lower() == "mpbd":
            from omr_mpbd import mpbd_ste_quantize_torch as _t_mpbd_q
            with torch.no_grad():
                for layer_p2 in (teacher.l0_proj, teacher.l0_mask, teacher.l1_enc, teacher.l1_route, teacher.l1_ocr_ctc):
                    layer_p2.weight.copy_(_t_mpbd_q(layer_p2.weight, num_planes=2, use_fwht=True))
                for layer_p3 in (teacher.l2_enc, teacher.l2_head):
                    layer_p3.weight.copy_(_t_mpbd_q(layer_p3.weight, num_planes=3, use_fwht=True))
                for blk in teacher.l2_blocks:
                    blk["fc1"].weight.copy_(_t_mpbd_q(blk["fc1"].weight, num_planes=3, use_fwht=True))
                    blk["fc2"].weight.copy_(_t_mpbd_q(blk["fc2"].weight, num_planes=3, use_fwht=True))

    # Vectorized chunked post-crop feature extraction (supports 250K-1M+ samples cleanly in RAM)
    def _pool_chunked(X_arr: np.ndarray, out_dim: int, to_fp16_host: bool = False) -> "torch.Tensor":
        n_tot = int(len(X_arr))
        out_dt = np.float16 if to_fp16_host else np.float32
        buf = np.empty((n_tot, out_dim), dtype=out_dt)
        chunk = 16384
        for c0 in range(0, n_tot, chunk):
            c1 = min(n_tot, c0 + chunk)
            pooled_c = _pool_l2_leaf_batch(X_arr[c0:c1], out_dim=out_dim)
            buf[c0:c1] = pooled_c.astype(out_dt, copy=False)
        t_out = torch.from_numpy(buf)
        return t_out if to_fp16_host else t_out.to(device)

    # Fused on-the-fly geometric augmentation on raw (B, 2, 64, 48) crops:
    # all-direction +-crop_jitter_px translation + +-5deg rotation + +-10% anisotropic stretch + +-6deg shear/skew.
    def _augment_crops_affine(x_bchw: "torch.Tensor") -> "torch.Tensor":
        if crop_jitter_px <= 0 and not affine_aug:
            return x_bchw
        B, _C, H, W = x_bchw.shape
        dev = x_bchw.device
        # Keep 15% of crops unwarped so clean digital PDFs stay sharp
        apply_mask = (torch.rand((B,), device=dev) < 0.85).to(x_bchw.dtype)
        # All-direction translation in [-crop_jitter_px, +crop_jitter_px] px
        if crop_jitter_px > 0:
            dx = (torch.rand((B,), device=dev) * 2.0 - 1.0) * float(crop_jitter_px) * apply_mask
            dy = (torch.rand((B,), device=dev) * 2.0 - 1.0) * float(crop_jitter_px) * apply_mask
        else:
            dx = torch.zeros((B,), device=dev)
            dy = torch.zeros((B,), device=dev)
        tx = 2.0 * dx / float(W)
        ty = 2.0 * dy / float(H)
        if affine_aug:
            angle = (torch.rand((B,), device=dev) * 2.0 - 1.0) * (5.0 * math.pi / 180.0) * apply_mask
            sx = 1.0 + (torch.rand((B,), device=dev) * 2.0 - 1.0) * 0.10 * apply_mask
            sy = 1.0 + (torch.rand((B,), device=dev) * 2.0 - 1.0) * 0.10 * apply_mask
            shx = (torch.rand((B,), device=dev) * 2.0 - 1.0) * math.tan(6.0 * math.pi / 180.0) * apply_mask
            shy = (torch.rand((B,), device=dev) * 2.0 - 1.0) * math.tan(6.0 * math.pi / 180.0) * apply_mask
            cos_a = torch.cos(angle)
            sin_a = torch.sin(angle)
            # Compose scale + shear + rotation into 2x2 matrix A
            a00 = (cos_a + sin_a * shy) / sx
            a01 = (cos_a * shx - sin_a) / sy
            a10 = (sin_a + cos_a * shy) / sx
            a11 = (sin_a * shx + cos_a) / sy
        else:
            a00 = torch.ones((B,), device=dev)
            a01 = torch.zeros((B,), device=dev)
            a10 = torch.zeros((B,), device=dev)
            a11 = torch.ones((B,), device=dev)
        theta = torch.stack(
            [
                torch.stack([a00, a01, tx], dim=-1),
                torch.stack([a10, a11, ty], dim=-1),
            ],
            dim=1,
        ).to(dtype=x_bchw.dtype)
        grid = F.affine_grid(theta, size=x_bchw.size(), align_corners=False)
        return F.grid_sample(x_bchw, grid, mode="bilinear", padding_mode="zeros", align_corners=False)

    def _raw_u8_to_nchw(x_u8: "torch.Tensor") -> "torch.Tensor":
        return x_u8.to(device=device, dtype=torch.float32).mul_(1.0 / 255.0).permute(0, 3, 1, 2).contiguous()

    n_train = int(len(X_tr))
    stream_host_fp16 = n_train > 100_000
    need_raw_tr = bool(model.use_conv_stem or (teacher is not None and teacher.use_conv_stem))
    X_tr_u8_host = torch.from_numpy(np.ascontiguousarray(X_tr)) if need_raw_tr else None
    F_tr = None if model.use_conv_stem else _pool_chunked(X_tr, model.l2_in_dim, to_fp16_host=stream_host_fp16)
    if teacher is None or teacher.use_conv_stem:
        F_tr_teacher = None
    elif (not model.use_conv_stem) and teacher.l2_in_dim == model.l2_in_dim:
        F_tr_teacher = F_tr
    else:
        F_tr_teacher = _pool_chunked(X_tr, teacher.l2_in_dim, to_fp16_host=stream_host_fp16)
    yt = torch.from_numpy(y_tr.astype(np.int64)).to(device)
    pidx_tr = torch.from_numpy(leaf_page_idx_tr.astype(np.int64)).to(device)

    has_val = len(X_va) > 0
    X_va_u8_host = torch.from_numpy(np.ascontiguousarray(X_va)) if (has_val and model.use_conv_stem) else None
    F_va = _pool_chunked(X_va, model.l2_in_dim, to_fp16_host=False) if (has_val and not model.use_conv_stem) else None
    yv = torch.from_numpy(y_va.astype(np.int64)).to(device) if has_val else None
    pidx_va = torch.from_numpy(leaf_page_idx_va.astype(np.int64)).to(device) if has_val else None

    def _encode_l2_eval_chunked(x_u8_host: Optional["torch.Tensor"], f_mat: Optional["torch.Tensor"], limit: Optional[int] = None) -> "torch.Tensor":
        if model.use_conv_stem:
            assert x_u8_host is not None
            n_ev = min(len(x_u8_host), limit) if limit is not None else len(x_u8_host)
            chunks = []
            for c0 in range(0, n_ev, 256):
                c1 = min(n_ev, c0 + 256)
                xb = _raw_u8_to_nchw(x_u8_host[c0:c1])
                chunks.append(model.encode_l2(xb, lin_fn=_lin))
            return torch.cat(chunks, dim=0)
        assert f_mat is not None
        if limit is not None:
            return model.encode_l2(f_mat[:limit].to(device, dtype=torch.float32), lin_fn=_lin)
        return model.encode_l2(f_mat, lin_fn=_lin)

    has_l0 = len(l0_pages) > 0
    F_l0_page = torch.from_numpy(np.stack([_pool_l0_features(l0_pages[i]) for i in range(len(l0_pages))], axis=0)).to(device) if has_l0 else None
    has_l0_mask = has_l0 and len(l0_masks) == len(l0_pages)
    F_l0_cells = torch.from_numpy(_extract_l0_cell_features(l0_pages).reshape(-1, 16)).to(device) if has_l0_mask else None
    Y_l0_cells = torch.from_numpy(l0_masks.reshape(-1).astype(np.int64)).to(device) if has_l0_mask else None

    has_l1 = len(l1_tiles) > 0 and len(l1_route_y) == len(l1_tiles)
    F_l1 = torch.from_numpy(_extract_l1_tile_features(l1_tiles)).to(device) if has_l1 else None
    Y_l1 = torch.from_numpy(l1_route_y.astype(np.int64)).to(device) if has_l1 else None

    ctc_steps = 16  # Matches WASM arena budget (16 * L1_TEXT_VOCAB_SIZE) & avoids dropping strings len 9..16
    ctc_mask = (l1_ctc_lengths > 0) & (l1_ctc_lengths <= ctc_steps) if (has_l1 and len(l1_ctc_lengths) == len(l1_tiles)) else np.zeros((0,), dtype=bool)
    has_ctc = bool(np.any(ctc_mask))
    if has_ctc:
        F_ctc = torch.from_numpy(_extract_l1_ctc_slice_features(l1_tiles[ctc_mask], num_steps=ctc_steps)).to(device)
        T_ctc = torch.from_numpy(l1_ctc_targets[ctc_mask].astype(np.int64)).to(device)
        L_ctc = torch.from_numpy(l1_ctc_lengths[ctc_mask].astype(np.int64)).to(device)
    else:
        F_ctc = T_ctc = L_ctc = None
    l1_pidx_t = torch.from_numpy(l1_page_idx.astype(np.int64)).to(device) if (has_l1 and l1_page_idx is not None and len(l1_page_idx) == len(l1_tiles)) else None

    cls_w = torch.from_numpy(compute_class_weights(y_tr, num_leaf_classes)).to(device)
    l0_cls_w = torch.from_numpy(compute_class_weights(l0_masks.reshape(-1), L0_MASK_CHANNELS)).to(device) if has_l0_mask else None
    l1_cls_w = torch.from_numpy(compute_class_weights(l1_route_y, 3)).to(device) if has_l1 else None
    ctc_criterion = nn.CTCLoss(blank=0, zero_infinity=True)

    eff_wd = max(weight_decay, 1e-2) if model.l2_depth >= 8 else weight_decay
    opt = torch.optim.AdamW(model.parameters(), lr=min(lr, 3e-3), weight_decay=eff_wd)
    warmup_ep = max(1, int(round(epochs * 0.05))) if (epochs >= 10 and model.l2_depth >= 4) else 0

    def _lr_lambda(ep_idx: int) -> float:
        if warmup_ep > 0 and ep_idx < warmup_ep:
            return float(ep_idx + 1) / float(warmup_ep)
        rem = max(1, epochs - warmup_ep)
        prog = min(1.0, float(ep_idx - warmup_ep) / float(rem))
        return 0.05 + 0.95 * 0.5 * (1.0 + math.cos(math.pi * prog))

    sched = torch.optim.lr_scheduler.LambdaLR(opt, lr_lambda=_lr_lambda)
    ce_label_smoothing = 0.05 if model.l2_depth >= 4 else 0.0
    scaler = torch.amp.GradScaler("cuda", enabled=amp_enabled)

    use_mpbd_qat = str(quant).lower() == "mpbd"
    if use_mpbd_qat:
        from omr_mpbd import mpbd_ste_quantize_torch

    def _lin(layer: "nn.Linear", x_in: "torch.Tensor", planes: int) -> "torch.Tensor":
        if use_mpbd_qat:
            wq = mpbd_ste_quantize_torch(layer.weight, num_planes=planes, use_fwht=True)
            return F.linear(x_in, wq, layer.bias)
        return layer(x_in)

    def _kl_distill(s_logits: "torch.Tensor", t_logits: "torch.Tensor", temp: float) -> "torch.Tensor":
        log_p_s = F.log_softmax(s_logits.float() / temp, dim=-1)
        p_t = F.softmax(t_logits.float() / temp, dim=-1)
        return F.kl_div(log_p_s, p_t, reduction="batchmean") * (temp * temp)

    def _pool_page_l1_ctx(
        l1_h_b: "torch.Tensor",
        t_idx_b: "torch.Tensor",
        n_pg: int,
        dim: int,
    ) -> Optional["torch.Tensor"]:
        if l1_pidx_t is None or n_pg <= 0:
            return None
        tp = l1_pidx_t[t_idx_b]
        tvalid = (tp >= 0) & (tp < n_pg)
        if not torch.any(tvalid):
            return None
        l1_sum = torch.zeros((n_pg, dim), device=device, dtype=l1_h_b.dtype)
        l1_cnt = torch.zeros((n_pg, 1), device=device, dtype=l1_h_b.dtype)
        l1_sum.index_add_(0, tp[tvalid], l1_h_b[tvalid])
        l1_cnt.index_add_(0, tp[tvalid], torch.ones((int(tvalid.sum()), 1), device=device, dtype=l1_h_b.dtype))
        return l1_sum / torch.clamp(l1_cnt, min=1.0)

    init_loss = 0.0
    final_loss = 0.0
    last_ctc_loss = 0.0
    last_kd_loss = 0.0
    best_val_acc = -1.0
    best_state_cpu: Optional[Dict[str, "torch.Tensor"]] = None

    _log_t0_wall = float(os.environ["OMR_RUN_T0"]) if os.environ.get("OMR_RUN_T0", "").isdigit() else time.time()

    def _log_train(msg: str) -> None:
        _el = max(0, int(time.time() - _log_t0_wall))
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

    def _fmt_eta_tr(seconds: float) -> str:
        s = max(0, int(round(seconds)))
        d, rem = divmod(s, 86400)
        h, rem = divmod(rem, 3600)
        m, sec = divmod(rem, 60)
        if d > 0:
            return f"{d}d{h:02d}h{m:02d}m"
        return f"{h}h{m:02d}m{sec:02d}s" if h > 0 else (f"{m}m{sec:02d}s" if m > 0 else f"{sec}s")

    def _hw_telemetry_tr() -> str:
        parts: List[str] = []
        ncpu = os.cpu_count() or 1
        try:
            parts.append(f"CPU={os.getloadavg()[0]:.1f}/{ncpu}")
        except OSError:
            pass
        if device.type == "mps":
            try:
                alloc_gb = torch.mps.current_allocated_memory() / (1024.0 ** 3)
                drv_gb = torch.mps.driver_allocated_memory() / (1024.0 ** 3)
                parts.append(f"MPS={alloc_gb:.2f}G(drv {drv_gb:.2f}G)")
            except Exception:
                pass
        elif device.type == "cuda":
            try:
                alloc_gb = torch.cuda.memory_allocated(device) / (1024.0 ** 3)
                tot_gb = torch.cuda.get_device_properties(device).total_memory / (1024.0 ** 3)
                parts.append(f"CUDA={alloc_gb:.2f}/{tot_gb:.1f}G")
            except Exception:
                pass
        try:
            if os.path.exists("/proc/meminfo"):
                mem_tot = mem_avail = 0
                with open("/proc/meminfo", "r", encoding="utf-8") as mf:
                    for line in mf:
                        if line.startswith("MemTotal:"):
                            mem_tot = int(line.split()[1])
                        elif line.startswith("MemAvailable:"):
                            mem_avail = int(line.split()[1])
                if mem_tot > 0:
                    parts.append(f"RAM={(mem_tot - mem_avail)/(1024.0**2):.1f}/{mem_tot/(1024.0**2):.1f}G")
            else:
                import resource
                # macOS ru_maxrss is in bytes
                rss_gb = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / (1024.0 ** 3)
                parts.append(f"RSS={rss_gb:.1f}G")
        except Exception:
            pass
        return " ".join(parts)

    _train_t0 = time.monotonic()
    _total_batches = max(1, (n_train + batch_size - 1) // batch_size)
    if n_train >= 256:
        _stem_tag = "conv_64x48x2" if model.use_conv_stem else f"pooled_{model.l2_in_dim}"
        _aug_tag = f"±{crop_jitter_px}px+affine" if (model.use_conv_stem and affine_aug) else (f"±{crop_jitter_px}px" if model.use_conv_stem else "none")
        _log_train(
            f"[TRAIN] profile={profile} quant={quant} stem={_stem_tag} aug={_aug_tag} | "
            f"train={n_train:,} val={len(y_va):,} | epochs={epochs} batch={batch_size} device={device}"
        )

    for ep in range(epochs):
        _ep_t0 = time.monotonic()
        _last_batch_log = _ep_t0
        model.train()
        perm = torch.randperm(n_train, device=device)
        ep_loss_t = torch.tensor(0.0, device=device)
        last_ctc_t = torch.tensor(0.0, device=device)
        last_kd_t = torch.tensor(0.0, device=device)

        for _b_idx, start in enumerate(range(0, n_train, batch_size), start=1):
            bi = perm[start : start + batch_size]
            opt.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", enabled=amp_enabled):
                # L0 page embeddings + macro mask supervision (P=2 in MPBD QAT)
                loss_l0 = torch.tensor(0.0, device=device)
                if has_l0 and F_l0_page is not None:
                    p_ctx_all = F.gelu(_lin(model.l0_proj, F_l0_page, 2))
                else:
                    p_ctx_all = None
                if has_l0_mask and F_l0_cells is not None and Y_l0_cells is not None:
                    c_idx = torch.randint(0, len(F_l0_cells), (min(512, len(F_l0_cells)),), device=device)
                    loss_l0 = F.cross_entropy(_lin(model.l0_mask, F_l0_cells[c_idx], 2), Y_l0_cells[c_idx], weight=l0_cls_w)

                # L1 router + page-matched L1_ctx + L1 CTC-16 text OCR (P=2 in MPBD QAT)
                loss_l1_route = torch.tensor(0.0, device=device)
                loss_l1_ctc = torch.tensor(0.0, device=device)
                l1_page_ctx: Optional["torch.Tensor"] = None
                t_idx: Optional["torch.Tensor"] = None
                l1_route_logits: Optional["torch.Tensor"] = None
                if has_l1 and F_l1 is not None and Y_l1 is not None:
                    t_idx = torch.randint(0, len(F_l1), (min(batch_size, len(F_l1)),), device=device)
                    l1_h = F.gelu(_lin(model.l1_enc, F_l1[t_idx], 2))
                    l1_route_logits = _lin(model.l1_route, l1_h, 2)
                    loss_l1_route = F.cross_entropy(l1_route_logits, Y_l1[t_idx], weight=l1_cls_w)
                    if p_ctx_all is not None:
                        l1_page_ctx = _pool_page_l1_ctx(l1_h, t_idx, len(p_ctx_all), l1_dim)
                if has_ctc and F_ctc is not None and T_ctc is not None and L_ctc is not None:
                    ci = torch.randint(0, len(F_ctc), (min(32, len(F_ctc)),), device=device)
                    ctc_h = F.gelu(_lin(model.l1_enc, F_ctc[ci], 2))
                    ctc_logp = F.log_softmax(_lin(model.l1_ocr_ctc, ctc_h, 2), dim=-1).transpose(0, 1)
                    in_lens = torch.full((len(ci),), ctc_steps, dtype=torch.long, device=device)
                    if device.type == "mps":
                        # aten::_ctc_loss is unimplemented on MPS; run tiny CTC slice explicitly on CPU
                        loss_l1_ctc = ctc_criterion(
                            ctc_logp.float().cpu(), T_ctc[ci].cpu(), in_lens.cpu(), L_ctc[ci].cpu()
                        ).to(device)
                    else:
                        loss_l1_ctc = ctc_criterion(ctc_logp.float(), T_ctc[ci], in_lens, L_ctc[ci])
                    last_ctc_t = loss_l1_ctc.detach()

                # L2 Cycle-1 + Cycle-2 FiLM joint modulation (L2 at P=3, FiLM kept FP32)
                bi_cpu = bi.cpu() if (stream_host_fp16 or need_raw_tr) else bi
                x_raw_batch: Optional["torch.Tensor"] = None
                if need_raw_tr and X_tr_u8_host is not None:
                    x_raw_batch = _augment_crops_affine(_raw_u8_to_nchw(X_tr_u8_host[bi_cpu]))
                if model.use_conv_stem:
                    assert x_raw_batch is not None
                    x_batch = x_raw_batch
                else:
                    assert F_tr is not None
                    x_batch = F_tr[bi_cpu].to(device, dtype=torch.float32) if stream_host_fp16 else F_tr[bi]
                feat = model.encode_l2(x_batch, lin_fn=_lin)
                logits_c1 = _lin(model.l2_head, feat, 3)
                loss_c1 = F.cross_entropy(logits_c1, yt[bi], weight=cls_w, label_smoothing=ce_label_smoothing)

                ctx_vec = torch.zeros((len(bi), p_dim + l1_dim), device=device, dtype=feat.dtype)
                if p_ctx_all is not None:
                    p_b = pidx_tr[bi]
                    valid = (p_b >= 0) & (p_b < len(p_ctx_all))
                    if torch.any(valid):
                        ctx_vec[valid, :p_dim] = p_ctx_all[p_b[valid]].to(ctx_vec.dtype)
                        if l1_page_ctx is not None:
                            ctx_vec[valid, p_dim:] = l1_page_ctx[p_b[valid]].to(ctx_vec.dtype)
                gamma = model.film_gamma(ctx_vec)
                beta = model.film_beta(ctx_vec)
                logits_c2 = _lin(model.l2_head, feat * gamma + beta, 3)
                loss_c2 = F.cross_entropy(logits_c2, yt[bi], weight=cls_w, label_smoothing=ce_label_smoothing)

                # Optional Teacher -> Student KL-divergence soft-logit distillation
                if teacher is not None:
                    with torch.no_grad():
                        if teacher.use_conv_stem:
                            assert x_raw_batch is not None
                            t_x_batch = x_raw_batch
                        elif (not model.use_conv_stem) and (F_tr_teacher is F_tr):
                            t_x_batch = x_batch
                        else:
                            assert F_tr_teacher is not None
                            t_x_batch = F_tr_teacher[bi_cpu].to(device, dtype=torch.float32) if stream_host_fp16 else F_tr_teacher[bi]
                        t_feat = teacher.encode_l2(t_x_batch)
                        t_logits_c1 = teacher.l2_head(t_feat)
                        t_l1_logits = None
                        t_l1_h = None
                        if t_idx is not None and F_l1 is not None:
                            t_l1_h = F.gelu(teacher.l1_enc(F_l1[t_idx]))
                            t_l1_logits = teacher.l1_route(t_l1_h)
                        t_ctx = torch.zeros((len(bi), teacher.p_dim + teacher.l1_dim), device=device, dtype=t_feat.dtype)
                        if has_l0 and F_l0_page is not None:
                            t_p_all = F.gelu(teacher.l0_proj(F_l0_page))
                            t_l1_page_ctx = (
                                _pool_page_l1_ctx(t_l1_h, t_idx, len(t_p_all), teacher.l1_dim)
                                if (t_l1_h is not None and t_idx is not None)
                                else None
                            )
                            p_b = pidx_tr[bi]
                            valid = (p_b >= 0) & (p_b < len(t_p_all))
                            if torch.any(valid):
                                t_ctx[valid, :teacher.p_dim] = t_p_all[p_b[valid]].to(t_ctx.dtype)
                                if t_l1_page_ctx is not None:
                                    t_ctx[valid, teacher.p_dim:] = t_l1_page_ctx[p_b[valid]].to(t_ctx.dtype)
                        t_logits_c2 = teacher.l2_head(t_feat * teacher.film_gamma(t_ctx) + teacher.film_beta(t_ctx))

                    kl_c1 = _kl_distill(logits_c1, t_logits_c1, distill_temp)
                    kl_c2 = _kl_distill(logits_c2, t_logits_c2, distill_temp)
                    loss_c1 = (1.0 - distill_alpha) * loss_c1 + distill_alpha * kl_c1
                    loss_c2 = (1.0 - distill_alpha) * loss_c2 + distill_alpha * kl_c2
                    if t_l1_logits is not None and l1_route_logits is not None:
                        kl_l1 = _kl_distill(l1_route_logits, t_l1_logits, distill_temp)
                        loss_l1_route = (1.0 - distill_alpha) * loss_l1_route + distill_alpha * kl_l1
                    last_kd_t = (0.5 * (kl_c1 + kl_c2)).detach()

                total_loss = loss_c1 + 0.5 * loss_c2 + 0.25 * loss_l0 + 0.25 * loss_l1_route + 0.25 * loss_l1_ctc

            scaler.scale(total_loss).backward()
            scaler.unscale_(opt)
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            scaler.step(opt)
            scaler.update()
            ep_loss_t = ep_loss_t + loss_c1.detach() * len(bi)
            if n_train >= 4096:
                _now_b = time.monotonic()
                if (_now_b - _last_batch_log) >= 15.0 or (_b_idx < _total_batches and _b_idx % max(1, _total_batches // 5) == 0):
                    _last_batch_log = _now_b
                    _bpct = 100.0 * _b_idx / float(_total_batches)
                    _seen = min(n_train, _b_idx * batch_size)
                    _rate = _seen / max(1e-3, _now_b - _ep_t0)
                    _ep_eta_s = max(0, n_train - _seen) / max(1e-3, _rate)
                    _tot_eta_s = _ep_eta_s + float(max(0, epochs - ep - 1)) * (float(n_train) / max(1e-3, _rate))
                    _hw = _hw_telemetry_tr()
                    _log_train(
                        f"[TRAIN] Ep {ep + 1}/{epochs} batch {_b_idx}/{_total_batches} ({_bpct:5.1f}%) | "
                        f"loss={float(loss_c1.detach().item()):.4f} | lr={opt.param_groups[0]['lr']:.1e} | {_rate:,.0f} crops/s | "
                        f"epETA {_fmt_eta_tr(_ep_eta_s)} totETA {_fmt_eta_tr(_tot_eta_s)}"
                        + (f" | {_hw}" if _hw else "")
                    )
        sched.step()
        avg_l = float(ep_loss_t.item()) / max(1, n_train)
        last_ctc_loss = float(last_ctc_t.item())
        last_kd_loss = float(last_kd_t.item())
        if ep == 0:
            init_loss = avg_l
        final_loss = avg_l

        # Track best validation checkpoint
        if has_val and yv is not None:
            model.eval()
            with torch.no_grad():
                va_pred_ep = _lin(model.l2_head, _encode_l2_eval_chunked(X_va_u8_host, F_va), 3).argmax(dim=-1)
                va_acc_ep = float((va_pred_ep == yv).float().mean().item())
            if va_acc_ep >= best_val_acc:
                best_val_acc = va_acc_ep
                best_state_cpu = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
                if save_pt:
                    os.makedirs(os.path.dirname(os.path.abspath(save_pt)), exist_ok=True)
                    torch.save(
                        {
                            "model": best_state_cpu,
                            "optimizer": opt.state_dict(),
                            "scheduler": sched.state_dict(),
                            "epochs": epochs,
                            "epoch_completed": ep + 1,
                            "best_val_acc": best_val_acc,
                            "num_leaf_classes": num_leaf_classes,
                            "model_profile": str(profile),
                            "dims": [model.p_dim, model.l1_dim, model.l2_dim, model.l2_depth, model.ffn_mult],
                            "l2_in_dim": int(model.l2_in_dim),
                            "use_conv_stem": bool(model.use_conv_stem),
                            "quant": str(quant),
                            "grad_checkpoint": bool(model.grad_checkpoint),
                            "distilled_from_profile": teacher_profile,
                            "model_version": prov["model_version"],
                            "conformance_schema_version": prov["conformance_schema_version"],
                            "conformance_sha256": prov["conformance_sha256"],
                        },
                        save_pt,
                    )
        if n_train >= 256:
            _ep_sec = time.monotonic() - _ep_t0
            _tot_sec = time.monotonic() - _train_t0
            _eta = (_tot_sec / float(ep + 1)) * float(epochs - ep - 1)
            _ep_pct = 100.0 * (ep + 1) / float(epochs)
            _val_str = f"val_acc={va_acc_ep*100:.2f}% best={best_val_acc*100:.2f}%" if (has_val and yv is not None) else "val=n/a"
            _hw = _hw_telemetry_tr()
            _log_train(
                f"[TRAIN] Epoch {ep + 1}/{epochs} ({_ep_pct:5.1f}%) | "
                f"loss={avg_l:.4f} | {_val_str} | {_ep_sec:.1f}s/ep | ETA {_fmt_eta_tr(_eta)}" + (f" | {_hw}" if _hw else "")
            )

    if best_state_cpu is not None:
        model.load_state_dict({k: v.to(device) for k, v in best_state_cpu.items()})

    if save_pt:
        os.makedirs(os.path.dirname(os.path.abspath(save_pt)), exist_ok=True)
        torch.save(
            {
                "model": {k: v.detach().cpu() for k, v in model.state_dict().items()},
                "optimizer": opt.state_dict(),
                "scheduler": sched.state_dict(),
                "epochs": epochs,
                "best_val_acc": best_val_acc,
                "num_leaf_classes": num_leaf_classes,
                "model_profile": str(profile),
                "dims": [model.p_dim, model.l1_dim, model.l2_dim, model.l2_depth, model.ffn_mult],
                "l2_in_dim": int(model.l2_in_dim),
                "use_conv_stem": bool(model.use_conv_stem),
                "quant": str(quant),
                "grad_checkpoint": bool(model.grad_checkpoint),
                "distilled_from_profile": teacher_profile,
                "model_version": prov["model_version"],
                "conformance_schema_version": prov["conformance_schema_version"],
                "conformance_sha256": prov["conformance_sha256"],
            },
            save_pt,
        )

    weights = model.export_to_numpy_dict()

    model.eval()
    with torch.no_grad():
        eval_n = min(n_train, 16384) if (stream_host_fp16 or model.use_conv_stem) else n_train
        tr_pred = _lin(model.l2_head, _encode_l2_eval_chunked(X_tr_u8_host, F_tr, limit=eval_n), 3).argmax(dim=-1)
        tr_acc = float((tr_pred == yt[:eval_n]).float().mean().item())
        l0_mask_acc = float((_lin(model.l0_mask, F_l0_cells, 2).argmax(dim=-1) == Y_l0_cells).float().mean().item()) if has_l0_mask else 0.0
        l1_route_acc = float((_lin(model.l1_route, F.gelu(_lin(model.l1_enc, F_l1, 2)), 2).argmax(dim=-1) == Y_l1).float().mean().item()) if has_l1 else 0.0
        if has_val and yv is not None and pidx_va is not None:
            va_feat = _encode_l2_eval_chunked(X_va_u8_host, F_va)
            va_p1 = _lin(model.l2_head, va_feat, 3).argmax(dim=-1)
            va_acc = float((va_p1 == yv).float().mean().item())
            va_ctx = torch.zeros((len(yv), p_dim + l1_dim), device=device)
            if has_l0 and F_l0_page is not None:
                p_all = F.gelu(_lin(model.l0_proj, F_l0_page, 2))
                v_mask = (pidx_va >= 0) & (pidx_va < len(p_all))
                if torch.any(v_mask):
                    va_ctx[v_mask, :p_dim] = p_all[pidx_va[v_mask]]
            if has_l1 and F_l1 is not None:
                va_ctx[:, p_dim:] = F.gelu(_lin(model.l1_enc, F_l1, 2)).mean(dim=0)
            va_p2 = _lin(model.l2_head, va_feat * model.film_gamma(va_ctx) + model.film_beta(va_ctx), 3).argmax(dim=-1)
            va_c2_acc = float((va_p2 == yv).float().mean().item())
            va_macro = _macro_accuracy(va_p2.cpu().numpy(), y_va)
        else:
            va_acc = va_c2_acc = va_macro = 0.0

    metrics_out: Dict[str, object] = {
        "train_init_loss": round(init_loss, 4),
        "train_final_loss": round(final_loss, 4),
        "train_acc": round(tr_acc, 4),
        "val_acc": round(va_acc, 4),
        "cycle2_val_acc": round(va_c2_acc, 4),
        "val_macro_acc": round(va_macro, 4),
        "l0_mask_acc": round(l0_mask_acc, 4),
        "l1_route_acc": round(l1_route_acc, 4),
        "l1_ctc_loss": round(last_ctc_loss, 4),
        "grad_checkpoint": bool(model.grad_checkpoint),
        "l2_depth": int(model.l2_depth),
        "l2_input_dim": int(model.l2_in_dim),
        "l2_input_mode": "conv_stem_64x48x2" if model.use_conv_stem else f"pooled_{model.l2_in_dim}",
        "crop_jitter_px": int(crop_jitter_px) if model.use_conv_stem else 0,
        "affine_aug": bool(affine_aug and model.use_conv_stem),
        "device": str(device),
    }
    if teacher is not None:
        metrics_out["distill_kl_loss"] = round(last_kd_loss, 4)
        metrics_out["distilled_from_profile"] = teacher_profile
    return weights, metrics_out


def train_and_export_omr_v2(
    dataset_npz: str,
    out_safetensors: str,
    *,
    report_json: Optional[str] = None,
    num_leaf_classes: int = 64,
    epochs: int = 12,
    batch_size: int = 64,
    lr: float = 0.08,
    backend: str = "auto",
    seed: int = 42,
    use_amp: bool = True,
    resume_pt: Optional[str] = None,
    init_backbone_from: Optional[str] = None,
    distill_from: Optional[str] = None,
    distill_temp: float = 2.0,
    distill_alpha: float = 0.5,
    grad_checkpoint: Optional[bool] = None,
    dims_override: Optional[Tuple[int, int, int, int, int]] = None,
    save_pt: Optional[str] = None,
    profile: str = "nano",
    quant: str = "int8",
    use_conv_stem: Optional[bool] = None,
    crop_jitter_px: int = 3,
    affine_aug: bool = True,
    allow_unpinned_dataset: bool = False,
) -> Dict[str, object]:
    """Train Tree-Routed OMR v2 on a generated-only hierarchical NPZ, audit, and export aligned safetensors."""
    t0 = time.monotonic()
    if resume_pt and init_backbone_from:
        raise ValueError("Cannot pass both --resume-pt and --init-backbone-from together; choose one.")
    if resume_pt and not os.path.isfile(resume_pt):
        raise FileNotFoundError(f"--resume-pt checkpoint not found: {resume_pt!r}")
    if init_backbone_from and not os.path.isfile(init_backbone_from):
        raise FileNotFoundError(f"--init-backbone-from checkpoint not found: {init_backbone_from!r}")
    if distill_from and not os.path.isfile(distill_from):
        raise FileNotFoundError(f"--distill-from teacher checkpoint not found: {distill_from!r}")
    if distill_temp <= 0.0:
        raise ValueError(f"--distill-temp must be > 0, got {distill_temp}")
    if not (0.0 < distill_alpha <= 1.0):
        raise ValueError(f"--distill-alpha must be in (0, 1], got {distill_alpha}")

    with open(dataset_npz, "rb") as _df:
        dataset_npz_sha256 = hashlib.sha256(_df.read()).hexdigest()

    data = np.load(dataset_npz)
    _active_prov = get_active_conformance_provenance()
    req_keys = ("conformance_schema_version", "conformance_sha256", "target_model_version")
    missing_prov = [k for k in req_keys if k not in data.files]
    if missing_prov and not allow_unpinned_dataset:
        raise ValueError(
            f"Refusing to train on unpinned dataset missing provenance keys {missing_prov}. "
            f"Regenerate dataset on active schema {_active_prov['conformance_schema_version']!r} "
            f"or pass --allow-unpinned-dataset."
        )
    if "conformance_schema_version" in data.files:
        ds_schema = str(np.asarray(data["conformance_schema_version"]).reshape(-1)[0])
        if ds_schema != _active_prov["conformance_schema_version"]:
            raise ValueError(
                f"Refusing to train on outdated dataset schema {ds_schema!r} "
                f"(active schema is {_active_prov['conformance_schema_version']!r})."
            )
    if "conformance_sha256" in data.files:
        ds_sha = str(np.asarray(data["conformance_sha256"]).reshape(-1)[0])
        if ds_sha != _active_prov["conformance_sha256"]:
            raise ValueError(
                f"Refusing to train on dataset with mismatched conformance_sha256 {ds_sha!r} "
                f"(active is {_active_prov['conformance_sha256']!r})."
            )
    if "target_model_version" in data.files:
        ds_mver = str(np.asarray(data["target_model_version"]).reshape(-1)[0])
        if ds_mver != _active_prov["model_version"]:
            raise ValueError(
                f"Refusing to train on dataset targeting model {ds_mver!r} "
                f"(active is {_active_prov['model_version']!r})."
            )
    X = data["X"]
    y = data["y"].astype(np.int64)
    if "train_idx" in data.files and "val_idx" in data.files:
        tr_idx = data["train_idx"].astype(np.int64)
        va_idx = data["val_idx"].astype(np.int64)
    else:
        n = len(X)
        cut = max(1, int(round(n * 0.85)))
        tr_idx = np.arange(0, cut, dtype=np.int64)
        va_idx = np.arange(cut, n, dtype=np.int64)

    X_tr, y_tr = X[tr_idx], y[tr_idx]
    X_va, y_va = X[va_idx], y[va_idx]

    l0_pages = data["L0"] if "L0" in data.files else np.zeros((0, L0_INPUT_H, L0_INPUT_W), dtype=np.uint8)
    l0_masks = data["L0_mask"] if "L0_mask" in data.files else np.zeros((0, L0_GRID_H, L0_GRID_W), dtype=np.uint8)
    l1_tiles = data["L1_tiles"] if "L1_tiles" in data.files else np.zeros((0, L1_TILE_H, L1_TILE_W), dtype=np.uint8)
    l1_route_y = data["L1_route_y"] if "L1_route_y" in data.files else np.zeros((0,), dtype=np.uint8)
    l1_ctc_targets = data["L1_ctc_targets"] if "L1_ctc_targets" in data.files else np.zeros((0, 16), dtype=np.uint16)
    l1_ctc_lengths = data["L1_ctc_lengths"] if "L1_ctc_lengths" in data.files else np.zeros((0,), dtype=np.uint8)
    l1_page_idx = data["L1_page_idx"].astype(np.int32) if "L1_page_idx" in data.files else np.full((len(l1_tiles),), -1, dtype=np.int32)
    leaf_page_idx = data["leaf_page_idx"].astype(np.int32) if "leaf_page_idx" in data.files else np.full((len(X),), -1, dtype=np.int32)
    leaf_pidx_tr = leaf_page_idx[tr_idx]
    leaf_pidx_va = leaf_page_idx[va_idx]

    resolved_backend = backend
    if resolved_backend == "auto":
        try:
            import torch  # noqa: F401
            resolved_backend = "torch"
        except Exception:
            resolved_backend = "numpy"

    if resolved_backend == "torch":
        weights, metrics = _train_torch_multihead(
            X_tr, y_tr, X_va, y_va,
            l0_pages=l0_pages,
            l0_masks=l0_masks,
            l1_tiles=l1_tiles,
            l1_route_y=l1_route_y,
            l1_ctc_targets=l1_ctc_targets,
            l1_ctc_lengths=l1_ctc_lengths,
            l1_page_idx=l1_page_idx,
            leaf_page_idx_tr=leaf_pidx_tr,
            leaf_page_idx_va=leaf_pidx_va,
            num_leaf_classes=num_leaf_classes,
            profile=profile,
            dims_override=dims_override,
            grad_checkpoint=grad_checkpoint,
            epochs=epochs,
            lr=lr,
            batch_size=batch_size,
            seed=seed,
            use_amp=use_amp,
            resume_pt=resume_pt,
            init_backbone_from=init_backbone_from,
            distill_from=distill_from,
            distill_temp=distill_temp,
            distill_alpha=distill_alpha,
            save_pt=save_pt,
            quant=quant,
            use_conv_stem=use_conv_stem,
            crop_jitter_px=crop_jitter_px,
            affine_aug=affine_aug,
        )
    else:
        if resume_pt or init_backbone_from or distill_from:
            raise ValueError(
                "--resume-pt, --init-backbone-from, and --distill-from require the PyTorch backend (--backend torch)."
            )
        _, _, _, req_depth, _ = dims_override if dims_override is not None else resolve_profile_dims(profile)
        if req_depth > 0:
            raise ValueError(
                f"Profile {profile!r} (l2_depth={req_depth}) requires the PyTorch backend (--backend torch). "
                "Use --profile nano for the pure-NumPy smoke backend."
            )
        weights = init_tree_v2_weights(
            num_leaf_classes=num_leaf_classes,
            seed=seed,
            profile=profile,
            dims_override=dims_override,
        )
        weights, metrics = _train_numpy_multihead(
            X_tr, y_tr, X_va, y_va,
            l0_pages=l0_pages,
            l0_masks=l0_masks,
            l1_tiles=l1_tiles,
            l1_route_y=l1_route_y,
            leaf_page_idx_tr=leaf_pidx_tr,
            leaf_page_idx_va=leaf_pidx_va,
            weights=weights,
            epochs=epochs,
            lr=lr,
            batch_size=batch_size,
            seed=seed,
        )

    # Run Cycle-1 + selective Cycle-2 FiLM validation pass & OOF anomaly audit
    p_ctx_zero = np.zeros((int(weights["l0.proj.w"].shape[0]),), dtype=np.float32)
    l1_ctx_zero = np.zeros((int(weights["l1.enc.w"].shape[0]),), dtype=np.float32)
    val_out = forward_l2_cycle1_and_cycle2_film(X_va, p_ctx_zero, l1_ctx_zero, weights)
    class_names = class_names_for_head(num_leaf_classes)
    oof_audit = audit_oof_anomalies(val_out["probs"], y_va, class_names=class_names)
    is_mpbd = str(quant).lower() == "mpbd"
    os.makedirs(os.path.dirname(os.path.abspath(out_safetensors)), exist_ok=True)
    extra_meta: Dict[str, str] = {
        "backend": resolved_backend,
        "epochs": str(epochs),
        "dataset_npz_sha256": dataset_npz_sha256,
        "training_corpus": "generated_only_zero_real_scores",
        "l2_input_dim": str(int(weights["l2.enc.w"].shape[1])),
    }
    if distill_from:
        extra_meta["distilled_from_profile"] = str(metrics.get("distilled_from_profile", "unknown"))
        extra_meta["distill_temp"] = str(distill_temp)
        extra_meta["distill_alpha"] = str(distill_alpha)

    if is_mpbd:
        align_info = export_tree_v2_safetensors_mpbd(
            weights,
            out_safetensors,
            num_leaf_classes=num_leaf_classes,
            profile=profile,
            cals_iters=0 if resolved_backend == "torch" else 6,
            metadata={
                **extra_meta,
                "quant_mode": "qat_ste_fwht" if resolved_backend == "torch" else "ptq_cals_fwht",
            },
        )
        ptq_snr = {
            "format": "mpbd_v5_p2_p3",
            "mean_snr_db": float(align_info.get("mpbd_avg_sqnr_db", 0.0)),
        }
    else:
        ptq_snr = compute_ptq_quantization_snr(weights)
        align_info = export_tree_v2_safetensors_i8(
            weights,
            out_safetensors,
            num_leaf_classes=num_leaf_classes,
            profile=profile,
            metadata=extra_meta,
        )
    arena = compute_tree_v2_arena_layout(
        weights_bytes=int(align_info["total_bytes"]),
        num_leaf_classes=num_leaf_classes,
    )

    report: Dict[str, object] = {
        "schema_version": "omr-tree-v2-train-report-v2",
        "model_version": get_active_conformance_provenance()["model_version"],
        "conformance_schema_version": get_active_conformance_provenance()["conformance_schema_version"],
        "conformance_sha256": get_active_conformance_provenance()["conformance_sha256"],
        "training_corpus_policy": "generated_only_zero_real_scores",
        "backend": resolved_backend,
        "model_profile": str(profile),
        "quant_format": "mpbd_v5_p2_p3" if str(quant).lower() == "mpbd" else "int8_simd128",
        "dataset_npz": dataset_npz,
        "dataset_npz_sha256": dataset_npz_sha256,
        "out_safetensors": out_safetensors,
        "num_leaf_classes": num_leaf_classes,
        "train_samples": int(len(X_tr)),
        "val_samples": int(len(X_va)),
        "l0_pages": int(len(l0_pages)),
        "l1_tiles": int(len(l1_tiles)),
        "l1_ctc_text_tiles": int(np.sum(l1_ctc_lengths > 0)) if len(l1_ctc_lengths) else 0,
        "epochs": epochs,
        "elapsed_s": round(time.monotonic() - t0, 3),
        "metrics": metrics,
        "cycle2_val_requeried": len(val_out["requeried_indices"]),
        "ptq_quantization_snr": ptq_snr,
        "safetensors_alignment": align_info,
        "wasm_arena_budget": {
            "persistent_zone_bytes": arena.persistent_zone_bytes,
            "canary_offset": arena.canary_offset,
            "canary_bytes": arena.canary_bytes,
            "transient_zone_bytes": arena.transient_zone_bytes,
            "within_6mb_transient_budget": arena.within_6mb_transient_budget,
        },
        "oof_anomaly_audit": {
            "total_checked": oof_audit["total_checked"],
            "flagged_count": oof_audit["flagged_count"],
            "top_flagged": oof_audit["flagged_examples"][:5],
        },
    }
    if report_json:
        os.makedirs(os.path.dirname(os.path.abspath(report_json)), exist_ok=True)
        with open(report_json, "w", encoding="utf-8") as rf:
            json.dump(report, rf, indent=2, sort_keys=True)
    return report


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Train & export Urtext Studio OMR v2 (Tree-Routed INT8, Generated-Only)")
    ap.add_argument("--dataset-npz", required=True, help="Path to tier2a_hierarchical_stress.npz")
    ap.add_argument("--out", required=True, help="Output path for 16-byte aligned INT8 .safetensors")
    ap.add_argument("--report-json", default=None, help="Optional JSON training & quantization audit report path")
    ap.add_argument("--num-classes", type=int, default=64, choices=[32, 48, 64])
    ap.add_argument("--epochs", type=int, default=12)
    ap.add_argument("--batch-size", type=int, default=64)
    ap.add_argument("--lr", type=float, default=0.08)
    ap.add_argument("--backend", default="auto", choices=["auto", "torch", "numpy"])
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--no-amp", action="store_true", help="Disable CUDA AMP mixed precision in torch backend")
    ap.add_argument("--resume-pt", default=None, help="Optional PyTorch checkpoint to resume from (strict schema+sha256 match)")
    ap.add_argument("--init-backbone-from", default=None, help="Optional PyTorch checkpoint for backbone-only transfer across schema bumps")
    ap.add_argument("--distill-from", default=None, help="Optional frozen teacher .pt checkpoint for KL-divergence student distillation")
    ap.add_argument("--distill-temp", type=float, default=2.0, help="Softmax temperature T for KL-divergence distillation (default: 2.0)")
    ap.add_argument("--distill-alpha", type=float, default=0.5, help="Blend weight alpha for soft teacher KL loss vs hard CE (default: 0.5)")
    ap.add_argument("--grad-checkpoint", action="store_true", help="Force PyTorch gradient checkpointing on L2 blocks (auto-enabled when l2_depth >= 8)")
    ap.add_argument("--profile", default="nano", choices=["nano", "100mb", "250mb", "500mb", "1gb"], help="Model capacity profile")
    ap.add_argument("--quant", default="int8", choices=["int8", "mpbd"], help="Weight quantization format (int8 or MPBD v5.0 multi-plane binary)")
    ap.add_argument("--save-pt", default=None, help="Optional PyTorch checkpoint path to save")
    ap.add_argument("--crop-jitter", type=int, default=3, help="On-the-fly all-direction random crop shift in pixels (default: 3, 0 to disable)")
    ap.add_argument("--no-affine-aug", action="store_true", help="Disable on-the-fly rotation/stretch/skew affine augmentation")
    ap.add_argument("--allow-unpinned-dataset", action="store_true", help="Allow training on legacy NPZ lacking provenance keys")
    args = ap.parse_args(argv)

    rep = train_and_export_omr_v2(
        args.dataset_npz,
        args.out,
        report_json=args.report_json,
        num_leaf_classes=args.num_classes,
        epochs=args.epochs,
        batch_size=args.batch_size,
        lr=args.lr,
        backend=args.backend,
        seed=args.seed,
        use_amp=not args.no_amp,
        resume_pt=args.resume_pt,
        init_backbone_from=args.init_backbone_from,
        distill_from=args.distill_from,
        distill_temp=args.distill_temp,
        distill_alpha=args.distill_alpha,
        grad_checkpoint=True if args.grad_checkpoint else None,
        profile=args.profile,
        quant=args.quant,
        save_pt=args.save_pt,
        crop_jitter_px=args.crop_jitter,
        affine_aug=not args.no_affine_aug,
        allow_unpinned_dataset=args.allow_unpinned_dataset,
    )
    print(json.dumps(rep, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
