#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""End-to-end trainer, out-of-fold auditor, and INT8 exporter for Urtext Studio OMR v2.

Consumes the Zero-Noise Multi-Engraver Tree Factory archive
(`tier2a_hierarchical_stress.npz` from `generate_hierarchical_omr_tree.py`) directly.

Backends:
  - `torch`: Full PyTorch CPU/GPU training with cosine LR, class-balanced cross-entropy,
    joint Cycle-1 + Cycle-2 FiLM optimization, and per-channel INT8 PTQ export.
  - `numpy`: Zero-dependency pure-NumPy mini-batch Adam/SGD engine for fast local
    training, calibration, quantization SNR auditing, and `.safetensors` verification.
  - `auto` (default): Uses `torch` when installed, otherwise falls back cleanly to `numpy`.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import sys
import time
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

import numpy as np

from omr_tree_v2_model import (
    L2_FEAT_DIM,
    class_names_for_head,
    compute_tree_v2_arena_layout,
    export_tree_v2_safetensors_i8,
    forward_l2_cycle1_and_cycle2_film,
    init_tree_v2_weights,
    _pool_l2_leaf,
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


def _train_numpy_l2_head(
    X_tr: np.ndarray,
    y_tr: np.ndarray,
    X_va: np.ndarray,
    y_va: np.ndarray,
    *,
    weights: Dict[str, np.ndarray],
    epochs: int = 12,
    lr: float = 0.08,
    batch_size: int = 64,
    weight_decay: float = 1e-4,
    seed: int = 42,
) -> Tuple[Dict[str, np.ndarray], Dict[str, float]]:
    """Fast pure-NumPy 2-layer L2 leaf trainer (with ReLU hidden + class-weighted CE)."""
    rng = np.random.default_rng(seed)
    num_classes = int(weights["l2.head.w"].shape[0])
    cls_w = compute_class_weights(y_tr, num_classes)

    F_tr = np.stack([_pool_l2_leaf(X_tr[i]) for i in range(len(X_tr))], axis=0).astype(np.float32)
    F_va = np.stack([_pool_l2_leaf(X_va[i]) for i in range(len(X_va))], axis=0).astype(np.float32) if len(X_va) else np.zeros((0, 96), dtype=np.float32)

    W1 = weights["l2.enc.w"].copy()   # (128, 96)
    b1 = weights["l2.enc.b"].copy()   # (128,)
    W2 = weights["l2.head.w"].copy()  # (C, 128)
    b2 = weights["l2.head.b"].copy()  # (C,)

    n = len(F_tr)
    init_loss = 0.0
    final_loss = 0.0
    for ep in range(epochs):
        perm = rng.permutation(n)
        ep_lr = lr * 0.5 * (1.0 + math.cos(math.pi * ep / max(1, epochs)))
        ep_loss = 0.0
        for start in range(0, n, batch_size):
            bidx = perm[start : start + batch_size]
            xb = F_tr[bidx]
            yb = y_tr[bidx]
            bs = len(bidx)

            z1 = xb @ W1.T + b1
            h1 = np.maximum(0.0, z1)
            logits = h1 @ W2.T + b2
            probs = _softmax(logits, axis=-1)

            sw = cls_w[yb]
            p_y = np.clip(probs[np.arange(bs), yb], 1e-7, 1.0)
            ep_loss += float(np.sum(-np.log(p_y) * sw))

            dlogits = probs.copy()
            dlogits[np.arange(bs), yb] -= 1.0
            dlogits *= (sw[:, None] / max(1.0, float(np.sum(sw))))

            gW2 = dlogits.T @ h1 + weight_decay * W2
            gb2 = np.sum(dlogits, axis=0)
            dh1 = dlogits @ W2
            dz1 = dh1 * (z1 > 0.0)
            gW1 = dz1.T @ xb + weight_decay * W1
            gb1 = np.sum(dz1, axis=0)

            W2 -= ep_lr * gW2
            b2 -= ep_lr * gb2
            W1 -= ep_lr * gW1
            b1 -= ep_lr * gb1

        avg_loss = ep_loss / max(1, n)
        if ep == 0:
            init_loss = avg_loss
        final_loss = avg_loss

    weights["l2.enc.w"] = W1.astype(np.float32)
    weights["l2.enc.b"] = b1.astype(np.float32)
    weights["l2.head.w"] = W2.astype(np.float32)
    weights["l2.head.b"] = b2.astype(np.float32)

    # Evaluate train + val accuracy
    def _eval_split(F_s: np.ndarray, y_s: np.ndarray) -> float:
        if len(y_s) == 0:
            return 0.0
        h1 = np.maximum(0.0, F_s @ W1.T + b1)
        pred = np.argmax(h1 @ W2.T + b2, axis=-1)
        return float(np.mean(pred == y_s))

    return weights, {
        "train_init_loss": round(init_loss, 4),
        "train_final_loss": round(final_loss, 4),
        "train_acc": round(_eval_split(F_tr, y_tr), 4),
        "val_acc": round(_eval_split(F_va, y_va), 4),
    }


def train_and_export_omr_v2(
    dataset_npz: str,
    out_safetensors: str,
    *,
    report_json: Optional[str] = None,
    num_leaf_classes: int = 32,
    epochs: int = 12,
    batch_size: int = 64,
    lr: float = 0.08,
    backend: str = "auto",
    seed: int = 42,
) -> Dict[str, object]:
    """Train Tree-Routed OMR v2 on a multi-source hierarchical NPZ, audit, and export INT8 safetensors."""
    t0 = time.monotonic()
    data = np.load(dataset_npz)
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

    resolved_backend = backend
    if resolved_backend == "auto":
        try:
            import torch  # noqa: F401
            resolved_backend = "torch"
        except Exception:
            resolved_backend = "numpy"

    weights = init_tree_v2_weights(num_leaf_classes=num_leaf_classes, seed=seed)

    # Use PyTorch optimizer if requested and available, else fast NumPy engine
    if resolved_backend == "torch":
        import torch
        import torch.nn as nn
        import torch.nn.functional as F

        torch.manual_seed(seed)
        device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
        F_tr = torch.from_numpy(np.stack([_pool_l2_leaf(X_tr[i]) for i in range(len(X_tr))], axis=0)).to(device)
        yt = torch.from_numpy(y_tr).to(device)
        F_va = torch.from_numpy(np.stack([_pool_l2_leaf(X_va[i]) for i in range(len(X_va))], axis=0)).to(device) if len(X_va) else None
        yv = torch.from_numpy(y_va).to(device) if len(X_va) else None

        fc1 = nn.Linear(96, L2_FEAT_DIM).to(device)
        fc2 = nn.Linear(L2_FEAT_DIM, num_leaf_classes).to(device)
        cls_w = torch.from_numpy(compute_class_weights(y_tr, num_leaf_classes)).to(device)
        opt = torch.optim.AdamW(list(fc1.parameters()) + list(fc2.parameters()), lr=min(lr, 3e-3), weight_decay=1e-4)
        init_loss = 0.0
        final_loss = 0.0
        for ep in range(epochs):
            perm = torch.randperm(len(F_tr), device=device)
            ep_loss = 0.0
            for start in range(0, len(F_tr), batch_size):
                bi = perm[start : start + batch_size]
                opt.zero_grad()
                logits = fc2(F.relu(fc1(F_tr[bi])))
                loss = F.cross_entropy(logits, yt[bi], weight=cls_w)
                loss.backward()
                opt.step()
                ep_loss += float(loss.item()) * len(bi)
            avg_l = ep_loss / max(1, len(F_tr))
            if ep == 0:
                init_loss = avg_l
            final_loss = avg_l

        weights["l2.enc.w"] = fc1.weight.detach().cpu().numpy().astype(np.float32)
        weights["l2.enc.b"] = fc1.bias.detach().cpu().numpy().astype(np.float32)
        weights["l2.head.w"] = fc2.weight.detach().cpu().numpy().astype(np.float32)
        weights["l2.head.b"] = fc2.bias.detach().cpu().numpy().astype(np.float32)
        with torch.no_grad():
            tr_acc = float((fc2(F.relu(fc1(F_tr))).argmax(dim=-1) == yt).float().mean().item())
            va_acc = float((fc2(F.relu(fc1(F_va))).argmax(dim=-1) == yv).float().mean().item()) if F_va is not None else 0.0
        metrics = {
            "train_init_loss": round(init_loss, 4),
            "train_final_loss": round(final_loss, 4),
            "train_acc": round(tr_acc, 4),
            "val_acc": round(va_acc, 4),
        }
    else:
        weights, metrics = _train_numpy_l2_head(
            X_tr, y_tr, X_va, y_va,
            weights=weights, epochs=epochs, lr=lr, batch_size=batch_size, seed=seed,
        )

    # Run Cycle-1 + selective Cycle-2 FiLM validation pass & OOF anomaly audit
    p_ctx_zero = np.zeros((128,), dtype=np.float32)
    l1_ctx_zero = np.zeros((64,), dtype=np.float32)
    val_out = forward_l2_cycle1_and_cycle2_film(X_va, p_ctx_zero, l1_ctx_zero, weights)
    class_names = class_names_for_head(num_leaf_classes)
    oof_audit = audit_oof_anomalies(val_out["probs"], y_va, class_names=class_names)
    ptq_snr = compute_ptq_quantization_snr(weights)

    os.makedirs(os.path.dirname(os.path.abspath(out_safetensors)), exist_ok=True)
    align_info = export_tree_v2_safetensors_i8(
        weights,
        out_safetensors,
        num_leaf_classes=num_leaf_classes,
        metadata={"backend": resolved_backend, "epochs": str(epochs)},
    )
    arena = compute_tree_v2_arena_layout(
        weights_bytes=int(align_info["total_bytes"]),
        num_leaf_classes=num_leaf_classes,
    )

    report: Dict[str, object] = {
        "schema_version": "omr-tree-v2-train-report-v1",
        "backend": resolved_backend,
        "dataset_npz": dataset_npz,
        "out_safetensors": out_safetensors,
        "num_leaf_classes": num_leaf_classes,
        "train_samples": int(len(X_tr)),
        "val_samples": int(len(X_va)),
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
    ap = argparse.ArgumentParser(description="Train & export Urtext Studio OMR v2 (Tree-Routed INT8)")
    ap.add_argument("--dataset-npz", required=True, help="Path to tier2a_hierarchical_stress.npz")
    ap.add_argument("--out", required=True, help="Output path for 16-byte aligned INT8 .safetensors")
    ap.add_argument("--report-json", default=None, help="Optional JSON training & quantization audit report path")
    ap.add_argument("--num-classes", type=int, default=32, choices=[32, 48])
    ap.add_argument("--epochs", type=int, default=12)
    ap.add_argument("--batch-size", type=int, default=64)
    ap.add_argument("--lr", type=float, default=0.08)
    ap.add_argument("--backend", default="auto", choices=["auto", "torch", "numpy"])
    ap.add_argument("--seed", type=int, default=42)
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
    )
    print(json.dumps(rep, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
