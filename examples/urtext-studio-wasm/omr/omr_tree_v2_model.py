#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Urtext Studio OMR v2 — 2-Cycle Supervised Tree-Routed Partial-Chunk Architecture.

Implements the formal remediated full-page OMR v2 architecture:
  1. L0 Page Root (256x352 -> 32x44 spatial grid):
     - Macro band segmentation (system/staff band, text/lyric band, blank pruning)
     - 128-d page-level context embedding (P_ctx)
  2. L1 Mid-Tile Router (64x64 fixed tiles, K-max capped):
     - Dispatches non-blank tiles to either Music Tile Head or Native Text/Lyric
       OCR CTC Head (SCORE_TEXT_VOCAB_192, 192 tokens including '<cut>')
  3. L2 Fine Ink Leaf Classifier (64x48x2 uint8, 1 sp = 8 px, ch0=ink, ch1=staff_pos):
     - Supports both 32-class (TIER2A_CLASSES) and 48-class (TIER2A_CLASSES_48)
       SIMD128-aligned heads
  4. Cycle-2 FiLM Top-Down Re-Query:
     - Modulates leaf features (gamma * feat + beta) using (P_ctx, L1_ctx) ONLY on
       the top 5-10% uncertain leaves (margin < tau_margin or ambiguous C-clef)
  5. Two-Zone Dynamic Bump Arena Layout Calculator:
     - Enforces PersistentZone + 64-byte 0xDEADBEEF canary redzone + TransientFrameZone
       (< 6 MB transient ceiling, 16-byte SIMD128 aligned)
  6. 16-byte SIMD128-aligned INT8 `.safetensors` exporter & verifier.
"""

from __future__ import annotations

from dataclasses import dataclass
import json
import math
import struct
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

import numpy as np

from omr64m_spec import SCORE_TEXT_VOCAB_192
from tier2a_model import (
    INPUT_C,
    INPUT_H,
    INPUT_W,
    SIMD_ALIGN,
    TIER2A_CLASSES,
    TIER2A_CLASSES_48,
    TIER2A_CLASSES_64,
    quantize_per_channel_i8,
    verify_safetensors_alignment,
)

# Canonical Tree-Routed Partial-Chunk dimensions
L0_INPUT_H = 352
L0_INPUT_W = 256
L0_GRID_H = 44   # 352 / 8
L0_GRID_W = 32   # 256 / 8
L0_MASK_CHANNELS = 3  # 0=staff_music, 1=text_lyric, 2=blank_bg
P_CTX_DIM = 128

L1_TILE_H = 64
L1_TILE_W = 64
L1_MAX_TILES_DEFAULT = 96
L1_CTX_DIM = 64
L1_TEXT_VOCAB_SIZE = len(SCORE_TEXT_VOCAB_192)  # 192 (exact SIMD128 multiple: 192 % 16 == 0)
assert L1_TEXT_VOCAB_SIZE == 192 and L1_TEXT_VOCAB_SIZE % SIMD_ALIGN == 0

MODEL_VERSION = "urtext-omr-tree-v2.1"


def get_active_conformance_provenance() -> Dict[str, str]:
    """Read active OMR_CONFORMANCE.json schema_version + sha256 so all training & weights pin to current version."""
    import hashlib
    import os
    conf_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "OMR_CONFORMANCE.json")
    if not os.path.isfile(conf_path):
        return {"model_version": MODEL_VERSION, "conformance_schema_version": "unknown", "conformance_sha256": "none"}
    with open(conf_path, "rb") as _fh:
        raw = _fh.read()
    sha = hashlib.sha256(raw).hexdigest()
    try:
        sv = str(json.loads(raw.decode("utf-8")).get("schema_version", "unknown"))
    except Exception:
        sv = "unknown"
    return {
        "model_version": MODEL_VERSION,
        "conformance_schema_version": sv,
        "conformance_sha256": sha,
    }


L2_LEAF_H = INPUT_H  # 64
L2_LEAF_W = INPUT_W  # 48
L2_LEAF_C = INPUT_C  # 2 (ch0=inverted ink, ch1=staff_pos)
L2_FEAT_DIM = 128
L2_INPUT_DIM_NANO = 96       # 8x6x2 mean pool (compact CI smoke profile)
L2_INPUT_DIM_HIGHRES = 768   # 16x12x4 (ch0 mean, ch0 max, ch1 staff_pos mean, ch0 local contrast; exact 12x64 FWHT)
L2_MAX_LEAVES_DEFAULT = 384

# Two-zone WASM bump arena constants (cross-project invariant)
ARENA_CANARY_BYTES = 64
ARENA_CANARY_SENTINEL = 0xDEADBEEF
TRANSIENT_BUDGET_BYTES = 6 * 1024 * 1024  # 6 MiB hard transient ceiling

# Cycle-2 FiLM re-query thresholds
DEFAULT_TAU_MARGIN = 0.25
DEFAULT_MAX_REQUERY_FRACTION = 0.10


def _align16(n: int) -> int:
    return (int(n) + SIMD_ALIGN - 1) & ~(SIMD_ALIGN - 1)


@dataclass(frozen=True)
class TreeV2ArenaLayout:
    """Collision-free two-zone WASM linear memory layout for Tree-Routed OMR v2."""
    persistent_weights_bytes: int
    persistent_zone_bytes: int
    canary_offset: int
    canary_bytes: int
    canary_sentinel: int
    transient_base: int
    l0_frame_bytes: int
    l1_tiles_bytes: int
    l2_leaves_bytes: int
    film_scratch_bytes: int
    transient_zone_bytes: int
    total_arena_bytes: int
    within_6mb_transient_budget: bool
    within_wasm32_4gb: bool = True


def compute_tree_v2_arena_layout(
    *,
    weights_bytes: int = 3_600_000,
    max_l1_tiles: int = L1_MAX_TILES_DEFAULT,
    max_l2_leaves: int = L2_MAX_LEAVES_DEFAULT,
    num_leaf_classes: int = 32,
) -> TreeV2ArenaLayout:
    """Compute exact 16-byte SIMD128-aligned two-zone WASM bump arena offsets."""
    if num_leaf_classes % SIMD_ALIGN != 0:
        raise ValueError(f"num_leaf_classes must be a multiple of {SIMD_ALIGN}, got {num_leaf_classes}")
    persistent_zone = _align16(weights_bytes + 4096)  # weights + descriptors
    canary_off = persistent_zone
    transient_base = _align16(canary_off + ARENA_CANARY_BYTES)

    # Transient buffers (reused/reset every page frame)
    l0_bytes = _align16(L0_INPUT_H * L0_INPUT_W + L0_GRID_H * L0_GRID_W * L0_MASK_CHANNELS * 4 + P_CTX_DIM * 4)
    l1_bytes = _align16(
        max_l1_tiles * (L1_TILE_H * L1_TILE_W + L1_CTX_DIM * 4 + 16 * L1_TEXT_VOCAB_SIZE * 2)
    )
    l2_bytes = _align16(
        max_l2_leaves * (L2_LEAF_H * L2_LEAF_W * L2_LEAF_C + L2_FEAT_DIM * 4 + num_leaf_classes * 4)
    )
    max_requery = max(1, int(math.ceil(max_l2_leaves * DEFAULT_MAX_REQUERY_FRACTION)))
    film_bytes = _align16(max_requery * (2 * L2_FEAT_DIM * 4 + num_leaf_classes * 4))

    transient_zone = _align16(l0_bytes + l1_bytes + l2_bytes + film_bytes)
    total = transient_base + transient_zone
    return TreeV2ArenaLayout(
        persistent_weights_bytes=weights_bytes,
        persistent_zone_bytes=persistent_zone,
        canary_offset=canary_off,
        canary_bytes=ARENA_CANARY_BYTES,
        canary_sentinel=ARENA_CANARY_SENTINEL,
        transient_base=transient_base,
        l0_frame_bytes=l0_bytes,
        l1_tiles_bytes=l1_bytes,
        l2_leaves_bytes=l2_bytes,
        film_scratch_bytes=film_bytes,
        transient_zone_bytes=transient_zone,
        total_arena_bytes=total,
        within_6mb_transient_budget=(transient_zone <= TRANSIENT_BUDGET_BYTES),
        within_wasm32_4gb=(total <= (1 << 32)),
    )


def resolve_profile_dims(profile: str = "nano") -> Tuple[int, int, int, int, int]:
    """Return (p_ctx_dim, l1_ctx_dim, l2_feat_dim, l2_depth, ffn_mult) for a named OMR capacity profile.

    - ``nano`` keeps the exact compact 93,222-param layout (0 extra L2 residual blocks) for fast CI/smoke tests.
    - ``100mb``, ``250mb``, ``500mb``, and ``1gb`` scale L0/L1/L2 widths and instantiate ``l2_depth``
      residual FFN blocks (ffn_mult=4) matching ``MODEL_PROFILES`` in ``omr_mpbd.py``.
    """
    key = str(profile).strip().lower()
    if key == "nano":
        return (P_CTX_DIM, L1_CTX_DIM, L2_FEAT_DIM, 0, 4)
    from omr_mpbd import get_model_profile

    prof = get_model_profile(key)
    return (int(prof.l0_width), int(prof.l1_width), int(prof.l2_width), int(prof.l2_depth), 4)


CONV_STEM_CHANNELS: Tuple[int, int, int, int] = (2, 32, 64, 128)


def resolve_l2_input_dim(profile: str = "nano") -> int:
    """Return L2 leaf input descriptor width: 96 for nano CI smoke, 768 (16x12x4 or conv stem) for 100mb..1gb."""
    return L2_INPUT_DIM_NANO if str(profile).strip().lower() == "nano" else L2_INPUT_DIM_HIGHRES


def use_conv_stem_for_profile(profile: str = "nano") -> bool:
    """Production profiles (100mb..1gb) consume uncompressed (64,48,2) crops via a 3-layer FP32 Conv2D stem."""
    return str(profile).strip().lower() != "nano"


def init_tree_v2_weights(
    *,
    num_leaf_classes: int = 32,
    seed: int = 42,
    profile: str = "nano",
    dims_override: Optional[Tuple[int, int, int, int, int]] = None,
    l2_in_dim: Optional[int] = None,
    use_conv_stem: Optional[bool] = None,
) -> Dict[str, np.ndarray]:
    """Initialize deterministic FP32 weights for the 2-Cycle Tree-Routed OMR v2 model."""
    if num_leaf_classes not in (32, 48, 64):
        raise ValueError(f"num_leaf_classes must be 32, 48, or 64, got {num_leaf_classes}")
    p_dim, l1_dim, l2_dim, l2_depth, ffn_mult = (
        dims_override if dims_override is not None else resolve_profile_dims(profile)
    )
    in_dim = int(resolve_l2_input_dim(profile) if l2_in_dim is None else l2_in_dim)
    rng = np.random.default_rng(seed)

    def _w(shape: Tuple[int, ...], gain: float = 1.0) -> np.ndarray:
        fan_in = int(np.prod(shape[1:])) if len(shape) > 1 else shape[0]
        scale = float(np.sqrt(2.0 / max(1, fan_in))) * float(gain)
        return rng.normal(0.0, scale, size=shape).astype(np.float32)

    def _b(n: int) -> np.ndarray:
        return np.zeros((n,), dtype=np.float32)

    weights: Dict[str, np.ndarray] = {
        # L0 Page Root encoder (pooled 8x8 -> p_dim P_ctx + 3-class macro mask head)
        "l0.proj.w": _w((p_dim, 64)),
        "l0.proj.b": _b(p_dim),
        "l0.mask.w": _w((L0_MASK_CHANNELS, 16)),
        "l0.mask.b": _b(L0_MASK_CHANNELS),
        # L1 Mid-Tile Router (music vs text vs blank gate + l1_dim L1_ctx + 192-token CTC head)
        "l1.enc.w": _w((l1_dim, 64)),
        "l1.enc.b": _b(l1_dim),
        "l1.route.w": _w((3, l1_dim)),
        "l1.route.b": _b(3),
        "l1.ocr_ctc.w": _w((L1_TEXT_VOCAB_SIZE, l1_dim)),
        "l1.ocr_ctc.b": _b(L1_TEXT_VOCAB_SIZE),
        # L2 Fine Ink Leaf encoder (8x6 pooled ch0+ch1 = 96-d -> l2_dim leaf feat -> 32/48 classes)
        "l2.enc.w": _w((l2_dim, in_dim)),
        "l2.enc.b": _b(l2_dim),
        "l2.head.w": _w((num_leaf_classes, l2_dim)),
        "l2.head.b": _b(num_leaf_classes),
        # Cycle-2 FiLM Top-Down Re-Query modulator: (P_ctx || L1_ctx) -> (gamma, beta)
        "film.gamma.w": _w((l2_dim, p_dim + l1_dim)),
        "film.gamma.b": np.ones((l2_dim,), dtype=np.float32),
        "film.beta.w": _w((l2_dim, p_dim + l1_dim)),
        "film.beta.b": _b(l2_dim),
    }
    if l2_depth > 0:
        hidden = l2_dim * ffn_mult
        res_gain = 1.0 / math.sqrt(float(l2_depth))
        for i in range(l2_depth):
            weights[f"l2.blk{i}.fc1.w"] = _w((hidden, l2_dim))
            weights[f"l2.blk{i}.fc1.b"] = _b(hidden)
            weights[f"l2.blk{i}.fc2.w"] = _w((l2_dim, hidden), gain=res_gain)
            weights[f"l2.blk{i}.fc2.b"] = _b(l2_dim)
    stem_enabled = use_conv_stem_for_profile(profile) if use_conv_stem is None else bool(use_conv_stem)
    if stem_enabled:
        c0, c1, c2, c3 = CONV_STEM_CHANNELS
        for idx, (cin, cout) in enumerate(((c0, c1), (c1, c2), (c2, c3))):
            weights[f"l2.stem.{idx}.w"] = _w((cout, cin, 3, 3))
            weights[f"l2.stem.{idx}.b"] = _b(cout)
    return weights


def _softmax(x: np.ndarray, axis: int = -1) -> np.ndarray:
    m = np.max(x, axis=axis, keepdims=True)
    e = np.exp(x - m)
    return e / np.maximum(np.sum(e, axis=axis, keepdims=True), 1e-12)


def _gelu(x: np.ndarray) -> np.ndarray:
    return 0.5 * x * (1.0 + np.tanh(math.sqrt(2.0 / math.pi) * (x + 0.044715 * (x ** 3))))


def _pool_l0_features(l0_page: np.ndarray) -> np.ndarray:
    """Pool a 352x256 uint8 L0 page into a 64-d (8x8) normalized descriptor."""
    arr = np.asarray(l0_page, dtype=np.float32) / 255.0
    if arr.shape != (L0_INPUT_H, L0_INPUT_W):
        raise ValueError(f"Expected L0 shape {(L0_INPUT_H, L0_INPUT_W)}, got {arr.shape}")
    # 352 = 8 * 44, 256 = 8 * 32
    pooled = arr.reshape(8, 44, 8, 32).mean(axis=(1, 3)).reshape(64)
    return 1.0 - pooled  # ink density


def _pool_l2_leaf_batch(crops_bhwc: np.ndarray, *, out_dim: int = L2_INPUT_DIM_NANO) -> np.ndarray:
    """Vectorized post-crop feature compression for (N, 64, 48, 2) uint8 L2 leaves.

    - ``out_dim=96``:  8x6x2 mean pool (compact CI smoke layout).
    - ``out_dim=768``: 16x12x4 high-res descriptor preserving fine strokes & staff alignment:
        [ch0_mean (192), ch0_max (192), ch1_staff_mean (192), ch0_local_contrast (192)]
      where 768 = 12 * 64 (exact FWHT64 + 16-byte SIMD128 multiple, zero padding).
    """
    n = int(crops_bhwc.shape[0])
    if n == 0:
        return np.zeros((0, int(out_dim)), dtype=np.float32)
    if tuple(crops_bhwc.shape[1:]) != (L2_LEAF_H, L2_LEAF_W, L2_LEAF_C):
        raise ValueError(f"Expected L2 batch shape (N, {L2_LEAF_H}, {L2_LEAF_W}, {L2_LEAF_C}), got {crops_bhwc.shape}")
    arr = np.asarray(crops_bhwc, dtype=np.float32) * (1.0 / 255.0)
    if out_dim == L2_INPUT_DIM_NANO:
        return arr.reshape(n, 8, 8, 6, 8, 2).mean(axis=(2, 4)).reshape(n, L2_INPUT_DIM_NANO).astype(np.float32)
    if out_dim == L2_INPUT_DIM_HIGHRES:
        # 64 = 16 * 4, 48 = 12 * 4 -> (N, 16, 4, 12, 4, 2)
        grid = arr.reshape(n, 16, 4, 12, 4, 2)
        ch0 = grid[..., 0]
        ch1 = grid[..., 1]
        ch0_mean = ch0.mean(axis=(2, 4)).reshape(n, 192)
        ch0_max = ch0.max(axis=(2, 4)).reshape(n, 192)
        ch0_min = ch0.min(axis=(2, 4)).reshape(n, 192)
        ch0_contrast = ch0_max - ch0_min
        ch1_mean = ch1.mean(axis=(2, 4)).reshape(n, 192)
        return np.concatenate([ch0_mean, ch0_max, ch1_mean, ch0_contrast], axis=1).astype(np.float32)
    raise ValueError(f"Unsupported L2 input out_dim={out_dim}; expected {L2_INPUT_DIM_NANO} or {L2_INPUT_DIM_HIGHRES}")


def _pool_l2_leaf(crop_64x48x2: np.ndarray, *, out_dim: int = L2_INPUT_DIM_NANO) -> np.ndarray:
    """Pool a single 64x48x2 uint8 L2 leaf into a 96-d or 768-d normalized descriptor."""
    arr = np.asarray(crop_64x48x2)
    if arr.shape != (L2_LEAF_H, L2_LEAF_W, L2_LEAF_C):
        raise ValueError(f"Expected L2 shape {(L2_LEAF_H, L2_LEAF_W, L2_LEAF_C)}, got {arr.shape}")
    return _pool_l2_leaf_batch(arr[None, ...], out_dim=out_dim)[0]


def forward_l0_root(
    l0_page: np.ndarray,
    weights: Mapping[str, np.ndarray],
) -> Tuple[np.ndarray, float]:
    """Run L0 Page Root: returns (P_ctx[128], blank_pruned_ratio)."""
    feat64 = _pool_l0_features(l0_page)
    p_ctx = _gelu(feat64 @ weights["l0.proj.w"].T + weights["l0.proj.b"])
    # Estimate blank pruning ratio on 32x44 grid (cells with ink < 2%)
    arr = (255.0 - np.asarray(l0_page, dtype=np.float32)) / 255.0
    grid_ink = arr.reshape(L0_GRID_H, 8, L0_GRID_W, 8).mean(axis=(1, 3))
    blank_ratio = float(np.mean(grid_ink < 0.02))
    return p_ctx.astype(np.float32), round(blank_ratio, 4)


def forward_l1_tile_route(
    tile_64x64: np.ndarray,
    weights: Mapping[str, np.ndarray],
) -> Tuple[str, np.ndarray, np.ndarray]:
    """Route a 64x64 L1 tile -> (route_label, L1_ctx[64], ocr_logits[192])."""
    arr = (255.0 - np.asarray(tile_64x64, dtype=np.float32)) / 255.0
    if arr.shape != (L1_TILE_H, L1_TILE_W):
        raise ValueError(f"Expected L1 tile shape {(L1_TILE_H, L1_TILE_W)}, got {arr.shape}")
    feat64 = arr.reshape(8, 8, 8, 8).mean(axis=(1, 3)).reshape(64)
    l1_ctx = _gelu(feat64 @ weights["l1.enc.w"].T + weights["l1.enc.b"])
    route_logits = l1_ctx @ weights["l1.route.w"].T + weights["l1.route.b"]
    route_idx = int(np.argmax(route_logits))
    route_name = ("music", "text_lyric", "blank")[route_idx]
    ocr_logits = l1_ctx @ weights["l1.ocr_ctc.w"].T + weights["l1.ocr_ctc.b"]
    return route_name, l1_ctx.astype(np.float32), ocr_logits.astype(np.float32)


def _silu(x: np.ndarray) -> np.ndarray:
    x_clip = np.clip(x, -60.0, 60.0)
    return (x / (1.0 + np.exp(-x_clip))).astype(np.float32)


def _conv2d_3x3_s2_p1(x_nchw: np.ndarray, w: np.ndarray, b: np.ndarray) -> np.ndarray:
    """Exact Conv2d(kernel=3, stride=2, padding=1) in pure NumPy using 9-slice im2col."""
    n, cin, h, w_in = x_nchw.shape
    cout = int(w.shape[0])
    h_out = (h + 1) // 2
    w_out = (w_in + 1) // 2
    xp = np.pad(x_nchw, ((0, 0), (0, 0), (1, 1), (1, 1)), mode="constant")
    # Build (N, Cin, 3, 3, h_out, w_out) via 9 strided slices
    cols = np.empty((n, cin, 3, 3, h_out, w_out), dtype=np.float32)
    for ky in range(3):
        ys = slice(ky, ky + 2 * h_out, 2)
        for kx in range(3):
            xs = slice(kx, kx + 2 * w_out, 2)
            cols[:, :, ky, kx, :, :] = xp[:, :, ys, xs]
    # (N, h_out, w_out, Cin*9) @ (Cin*9, Cout) -> (N, Cout, h_out, w_out)
    cols_2d = np.transpose(cols, (0, 4, 5, 1, 2, 3)).reshape(n * h_out * w_out, cin * 9)
    w_2d = w.reshape(cout, cin * 9).T
    out = (cols_2d @ w_2d + b[None, :]).reshape(n, h_out, w_out, cout)
    return np.transpose(out, (0, 3, 1, 2)).astype(np.float32)


def forward_l2_conv_stem(crops_bhwc: np.ndarray, weights: Mapping[str, np.ndarray]) -> np.ndarray:
    """Run uncompressed (N, 64, 48, 2) uint8 crops through the 3-layer FP32 Conv2D stem -> (N, 768)."""
    n = int(crops_bhwc.shape[0])
    if n == 0:
        return np.zeros((0, L2_INPUT_DIM_HIGHRES), dtype=np.float32)
    if tuple(crops_bhwc.shape[1:]) != (L2_LEAF_H, L2_LEAF_W, L2_LEAF_C):
        raise ValueError(f"Expected L2 batch shape (N, {L2_LEAF_H}, {L2_LEAF_W}, {L2_LEAF_C}), got {crops_bhwc.shape}")
    x = np.transpose(np.asarray(crops_bhwc, dtype=np.float32) * (1.0 / 255.0), (0, 3, 1, 2))
    for idx in range(3):
        x = _silu(_conv2d_3x3_s2_p1(x, weights[f"l2.stem.{idx}.w"], weights[f"l2.stem.{idx}.b"]))
    # x is (N, 128, 8, 6) -> AdaptiveAvgPool2d((2, 3)) = exact 4x2 average pool -> (N, 768)
    pooled = x.reshape(n, CONV_STEM_CHANNELS[-1], 2, 4, 3, 2).mean(axis=(3, 5))
    return pooled.reshape(n, L2_INPUT_DIM_HIGHRES).astype(np.float32)


def forward_l2_cycle1_and_cycle2_film(
    crops_bhwc: np.ndarray,
    p_ctx: np.ndarray,
    l1_ctx: np.ndarray,
    weights: Mapping[str, np.ndarray],
    *,
    tau_margin: float = DEFAULT_TAU_MARGIN,
    max_requery_fraction: float = DEFAULT_MAX_REQUERY_FRACTION,
) -> Dict[str, object]:
    """Run Cycle-1 L2 leaf classification + selective Cycle-2 FiLM top-down re-query.

    Only leaves whose Cycle-1 top1-top2 probability margin < ``tau_margin`` (capped at
    ``max_requery_fraction`` of the batch, lowest-margin first) undergo Cycle-2 FiLM
    modulation ``gamma * feat + beta`` using ``(P_ctx, L1_ctx)``.
    """
    n = int(crops_bhwc.shape[0])
    if n == 0:
        num_cls = int(weights["l2.head.w"].shape[0])
        return {
            "logits": np.zeros((0, num_cls), dtype=np.float32),
            "probs": np.zeros((0, num_cls), dtype=np.float32),
            "pred_idx": np.zeros((0,), dtype=np.int64),
            "margins": np.zeros((0,), dtype=np.float32),
            "requeried_indices": [],
        }

    l2_in_dim = int(weights["l2.enc.w"].shape[1])
    if "l2.stem.0.w" in weights:
        pooled = forward_l2_conv_stem(crops_bhwc, weights)                      # (N, 768) from raw 64x48x2
    else:
        pooled = _pool_l2_leaf_batch(crops_bhwc, out_dim=l2_in_dim)             # (N, 96 or 768)
    feats = _gelu(pooled @ weights["l2.enc.w"].T + weights["l2.enc.b"])          # (N, l2_dim)
    l2_depth = 0
    while f"l2.blk{l2_depth}.fc1.w" in weights:
        l2_depth += 1
    if l2_depth > 0:
        res_scale = 1.0 / math.sqrt(float(l2_depth))
        for blk_i in range(l2_depth):
            h_blk = _gelu(feats @ weights[f"l2.blk{blk_i}.fc1.w"].T + weights[f"l2.blk{blk_i}.fc1.b"])
            feats = feats + res_scale * (h_blk @ weights[f"l2.blk{blk_i}.fc2.w"].T + weights[f"l2.blk{blk_i}.fc2.b"])
    logits = feats @ weights["l2.head.w"].T + weights["l2.head.b"]              # (N, C)
    probs = _softmax(logits, axis=-1)

    # Top-1 minus Top-2 margin per leaf
    part = np.sort(probs, axis=-1)
    margins = (part[:, -1] - part[:, -2]).astype(np.float32)

    # Select top uncertain leaves (margin < tau_margin), capped at max_requery_fraction
    uncertain = [i for i in range(n) if float(margins[i]) < tau_margin]
    uncertain.sort(key=lambda i: float(margins[i]))
    k_cap = max(1, int(math.ceil(n * max_requery_fraction))) if uncertain else 0
    requery_idx = uncertain[:k_cap]

    if requery_idx:
        ctx_vec = np.concatenate([p_ctx.reshape(-1), l1_ctx.reshape(-1)], axis=0).astype(np.float32)
        gamma = ctx_vec @ weights["film.gamma.w"].T + weights["film.gamma.b"]
        beta = ctx_vec @ weights["film.beta.w"].T + weights["film.beta.b"]
        mod_feats = feats[requery_idx] * gamma[None, :] + beta[None, :]
        logits[requery_idx] = mod_feats @ weights["l2.head.w"].T + weights["l2.head.b"]
        probs = _softmax(logits, axis=-1)
        part = np.sort(probs, axis=-1)
        margins = (part[:, -1] - part[:, -2]).astype(np.float32)

    return {
        "logits": logits.astype(np.float32),
        "probs": probs.astype(np.float32),
        "pred_idx": np.argmax(probs, axis=-1).astype(np.int64),
        "margins": margins,
        "requeried_indices": requery_idx,
    }


def export_tree_v2_safetensors_i8(
    weights: Mapping[str, np.ndarray],
    out_path: str,
    *,
    num_leaf_classes: int = 32,
    profile: str = "nano",
    metadata: Optional[Mapping[str, str]] = None,
) -> Dict[str, object]:
    """Export Tree-Routed OMR v2 weights to 16-byte SIMD128-aligned INT8 `.safetensors`."""
    entries: List[Tuple[str, str, Tuple[int, ...], bytes]] = []
    for name in sorted(weights.keys()):
        arr = np.asarray(weights[name], dtype=np.float32)
        if name.endswith(".w") and arr.ndim >= 2:
            q, scales = quantize_per_channel_i8(arr)
            entries.append((name, "I8", tuple(q.shape), q.tobytes()))
            entries.append((name + ".scale", "F32", tuple(scales.shape), scales.tobytes()))
        else:
            entries.append((name, "F32", tuple(arr.shape), arr.tobytes()))

    # Pack data payload with 16-byte SIMD128 alignment per tensor
    prov = get_active_conformance_provenance()
    header_meta: Dict[str, object] = {
        "__metadata__": {
            "arch": "urtext-omr-tree-v2",
            "quant_format": "int8_simd128",
            "model_profile": str(profile),
            "model_version": prov["model_version"],
            "conformance_schema_version": prov["conformance_schema_version"],
            "conformance_sha256": prov["conformance_sha256"],
            "num_leaf_classes": str(num_leaf_classes),
            "actual_param_count": str(sum(int(np.asarray(v).size) for v in weights.values())),
            "simd_align_bytes": str(SIMD_ALIGN),
            "canary_sentinel": f"0x{ARENA_CANARY_SENTINEL:08X}",
            "license_hygiene": "PD+CC0+SIL_OFL_1.1+URTEXT_GENERATED_CC0",
            **({k: str(v) for k, v in metadata.items()} if metadata else {}),
        }
    }
    data_chunks: List[bytes] = []
    cur = 0
    for name, dtype_str, shape, raw in entries:
        pad = _align16(cur) - cur
        if pad:
            data_chunks.append(b"\x00" * pad)
            cur += pad
        start = cur
        end = cur + len(raw)
        data_chunks.append(raw)
        cur = end
        header_meta[name] = {
            "dtype": dtype_str,
            "shape": list(shape),
            "data_offsets": [start, end],
        }

    # Pad JSON header with trailing spaces so (8 + len(header_bytes)) % 16 == 0
    header_bytes = json.dumps(header_meta, separators=(",", ":")).encode("utf-8")
    rem = (8 + len(header_bytes)) % SIMD_ALIGN
    if rem != 0:
        header_bytes += b" " * (SIMD_ALIGN - rem)

    with open(out_path, "wb") as f:
        f.write(struct.pack("<Q", len(header_bytes)))
        f.write(header_bytes)
        for ch in data_chunks:
            f.write(ch)

    from omr_mpbd import get_model_profile

    prof = get_model_profile(profile)
    return verify_tree_v2_safetensors_alignment(out_path, max_bytes=max(5_500_000, prof.disk_budget_bytes))


def verify_tree_v2_safetensors_alignment(
    path: str,
    *,
    max_bytes: int = 5_500_000,
    require_current_version: bool = True,
) -> Dict[str, object]:
    """Verify 16-byte SIMD128 header, offset, and I8 inner-dim alignment for Tree v2 safetensors."""
    with open(path, "rb") as f:
        data = f.read()
    if len(data) < 24 or len(data) > max_bytes:
        raise ValueError(f"Tree v2 safetensors size {len(data)} outside (24..{max_bytes}]")
    hdr_len = struct.unpack("<Q", data[:8])[0]
    data_base = 8 + hdr_len
    if data_base % SIMD_ALIGN != 0:
        raise ValueError(f"data_base {data_base} not {SIMD_ALIGN}-byte aligned")
    hdr = json.loads(data[8:data_base].decode("utf-8"))
    i8_cnt = 0
    f32_cnt = 0
    u64_cnt = 0
    for k, v in hdr.items():
        if k == "__metadata__":
            continue
        start, end = v["data_offsets"]
        if (data_base + start) % SIMD_ALIGN != 0:
            raise ValueError(f"Tensor {k} start {data_base + start} not {SIMD_ALIGN}-byte aligned")
        if end < start or data_base + end > len(data):
            raise ValueError(f"Tensor {k} offsets [{start}, {end}] out of bounds")
        elems = 1
        for d in v["shape"]:
            elems *= int(d)
        if v["dtype"] == "I8":
            if v["shape"][-1] % SIMD_ALIGN != 0:
                raise ValueError(f"I8 tensor {k} last dim {v['shape'][-1]} not % {SIMD_ALIGN}")
            if (end - start) != elems * 1:
                raise ValueError(f"I8 tensor {k} byte length {end - start} != expected {elems}")
            i8_cnt += 1
        elif v["dtype"] == "F32":
            if (end - start) != elems * 4:
                raise ValueError(f"F32 tensor {k} byte length {end - start} != expected {elems * 4}")
            f32_cnt += 1
        elif v["dtype"] == "U64":
            if (end - start) != elems * 8:
                raise ValueError(f"U64 tensor {k} byte length {end - start} != expected {elems * 8}")
            u64_cnt += 1
        else:
            raise ValueError(f"Unsupported tensor dtype {v['dtype']!r} for {k}")
    meta = hdr.get("__metadata__", {})
    if require_current_version:
        prov = get_active_conformance_provenance()
        if meta.get("model_version") != prov["model_version"]:
            raise ValueError(
                f"Safetensors model_version mismatch: got {meta.get('model_version')!r}, expected {prov['model_version']!r}"
            )
        if meta.get("conformance_schema_version") != prov["conformance_schema_version"]:
            raise ValueError(
                f"Safetensors conformance_schema_version mismatch: got {meta.get('conformance_schema_version')!r}, expected {prov['conformance_schema_version']!r}"
            )
        if meta.get("conformance_sha256") != prov["conformance_sha256"]:
            raise ValueError(
                f"Safetensors conformance_sha256 mismatch: got {meta.get('conformance_sha256')!r}, expected {prov['conformance_sha256']!r}"
            )
    return {
        "total_bytes": len(data),
        "data_base": data_base,
        "i8_tensors": i8_cnt,
        "f32_tensors": f32_cnt,
        "u64_tensors": u64_cnt,
        "metadata": meta,
    }


def class_names_for_head(num_leaf_classes: int) -> Tuple[str, ...]:
    if num_leaf_classes == 32:
        return TIER2A_CLASSES
    if num_leaf_classes == 48:
        return TIER2A_CLASSES_48
    if num_leaf_classes == 64:
        return TIER2A_CLASSES_64
    raise ValueError(f"Unsupported num_leaf_classes: {num_leaf_classes}")


def export_tree_v2_safetensors_mpbd(
    weights: Dict[str, np.ndarray],
    out_path: str,
    *,
    num_leaf_classes: int = 32,
    profile: str = "nano",
    l0_l1_planes: Optional[int] = None,
    l2_planes: Optional[int] = None,
    cals_iters: int = 6,
    metadata: Optional[Dict[str, str]] = None,
) -> Dict[str, object]:
    """Export Tree-Routed OMR v2 weights using MPBD v5.0 (P=2 L0/L1, P=3 L2, 64-elem FWHT).

    All 2D weight matrices in L0/L1/L2 are decomposed into pure {0, 1} bit-planes packed as
    contiguous U64 words with per-64-element-block F32 scales and offsets; 1D biases and FiLM
    vectors/matrices (`film.*`) stay F32. Every tensor offset is 16-byte SIMD128 aligned.
    """
    from omr_mpbd import get_model_profile, mpbd_encode_matrix

    prof = get_model_profile(profile)
    p_l0_l1 = int(prof.l0_planes if l0_l1_planes is None else l0_l1_planes)
    p_l2 = int(prof.l2_planes if l2_planes is None else l2_planes)
    prov = get_active_conformance_provenance()
    tensor_meta: Dict[str, Dict[str, object]] = {}
    data_chunks: List[bytes] = []
    offset = 0
    sqnrs: List[float] = []
    orig_in_map: Dict[str, int] = {}

    def _append_tensor(name: str, dtype: str, shape: List[int], raw: bytes) -> None:
        nonlocal offset
        pad = ((SIMD_ALIGN - (offset % SIMD_ALIGN)) % SIMD_ALIGN)
        if pad:
            data_chunks.append(b"\x00" * pad)
            offset += pad
        start = offset
        data_chunks.append(raw)
        offset += len(raw)
        tensor_meta[name] = {
            "dtype": dtype,
            "shape": shape,
            "data_offsets": [start, offset],
        }

    for key in sorted(weights.keys()):
        arr = np.asarray(weights[key], dtype=np.float32)
        is_film = key.startswith("film.") or key.startswith("film_")
        is_l2 = key.startswith("l2.") or key.startswith("l2_")
        if arr.ndim == 2 and not is_film:
            planes = p_l2 if is_l2 else p_l0_l1
            enc = mpbd_encode_matrix(arr, num_planes=planes, iters=cals_iters, use_fwht=True)
            sqnrs.append(enc.sqnr_db)
            orig_in_map[key] = int(enc.in_features)
            _append_tensor(
                f"{key}.planes_u64",
                "U64",
                list(enc.planes_u64.shape),
                np.ascontiguousarray(enc.planes_u64, dtype="<u8").tobytes(),
            )
            _append_tensor(
                f"{key}.scales",
                "F32",
                list(enc.scales.shape),
                np.ascontiguousarray(enc.scales, dtype="<f4").tobytes(),
            )
            _append_tensor(
                f"{key}.offsets",
                "F32",
                list(enc.offsets.shape),
                np.ascontiguousarray(enc.offsets, dtype="<f4").tobytes(),
            )
        else:
            raw = np.ascontiguousarray(arr, dtype="<f4").tobytes()
            _append_tensor(key, "F32", list(arr.shape), raw)

    avg_sqnr = float(sum(sqnrs) / max(1, len(sqnrs)))
    actual_params = sum(int(np.asarray(v).size) for v in weights.values())
    meta_dict: Dict[str, str] = {
        "arch": "urtext-omr-tree-v2",
        "format": "urtext_omr_tree_v2_mpbd_v5",
        "quant_format": f"mpbd_v5_p{p_l0_l1}_p{p_l2}",
        "model_profile": prof.name,
        "model_version": prov["model_version"],
        "conformance_schema_version": prov["conformance_schema_version"],
        "conformance_sha256": prov["conformance_sha256"],
        "num_leaf_classes": str(int(num_leaf_classes)),
        "actual_param_count": str(int(actual_params)),
        "mpbd_block_size": "64",
        "mpbd_fwht": "true",
        "mpbd_avg_sqnr_db": f"{avg_sqnr:.2f}",
        "mpbd_orig_in_json": json.dumps(orig_in_map, separators=(",", ":"), sort_keys=True),
        "simd_align_bytes": str(SIMD_ALIGN),
        "canary_sentinel": f"0x{ARENA_CANARY_SENTINEL:08X}",
        "license_hygiene": "PD+CC0+SIL_OFL_1.1+URTEXT_GENERATED_CC0",
    }
    if metadata:
        for k, v in metadata.items():
            sk = str(k)
            if sk not in ("model_profile", "quant_format", "mpbd_orig_in_json"):
                meta_dict[sk] = str(v)

    header_obj: Dict[str, object] = {"__metadata__": meta_dict}
    header_obj.update(tensor_meta)
    header_bytes = json.dumps(header_obj, separators=(",", ":"), sort_keys=True).encode("utf-8")
    pad_hdr = (SIMD_ALIGN - ((8 + len(header_bytes)) % SIMD_ALIGN)) % SIMD_ALIGN
    if pad_hdr:
        header_bytes += b" " * pad_hdr

    with open(out_path, "wb") as f:
        f.write(struct.pack("<Q", len(header_bytes)))
        f.write(header_bytes)
        for ch in data_chunks:
            f.write(ch)

    info = verify_tree_v2_safetensors_alignment(out_path, max_bytes=max(5_500_000, prof.disk_budget_bytes))
    info["mpbd_avg_sqnr_db"] = round(avg_sqnr, 3)
    return info


def load_tree_v2_safetensors_mpbd(
    path: str,
    *,
    max_bytes: int = 1_100_000_000,
    require_current_version: bool = True,
) -> Tuple[Dict[str, np.ndarray], Dict[str, str]]:
    """Load and reconstruct FP32 weights from an MPBD v5.0 `.safetensors` file for parity/inference."""
    from omr_mpbd import MPBD_BLOCK_SIZE, MpbdEncodedMatrix, mpbd_decode_matrix

    verify_tree_v2_safetensors_alignment(
        path,
        max_bytes=max_bytes,
        require_current_version=require_current_version,
    )
    with open(path, "rb") as f:
        data = f.read()
    hdr_len = struct.unpack("<Q", data[:8])[0]
    data_base = 8 + hdr_len
    hdr = json.loads(data[8:data_base].decode("utf-8"))
    meta: Dict[str, str] = {str(k): str(v) for k, v in hdr.get("__metadata__", {}).items()}
    use_fwht = meta.get("mpbd_fwht", "true").lower() == "true"
    orig_in_map: Dict[str, int] = json.loads(meta.get("mpbd_orig_in_json", "{}"))

    def _read_arr(entry: Dict[str, object]) -> np.ndarray:
        s, e = entry["data_offsets"]
        dt = entry["dtype"]
        np_dt = "<u8" if dt == "U64" else ("<f4" if dt == "F32" else "<i1")
        return np.frombuffer(data, dtype=np_dt, offset=data_base + s, count=(e - s) // np.dtype(np_dt).itemsize).reshape(entry["shape"]).copy()

    weights: Dict[str, np.ndarray] = {}
    mpbd_bases = set()
    for k in hdr.keys():
        if k == "__metadata__":
            continue
        if k.endswith(".planes_u64"):
            mpbd_bases.add(k[: -len(".planes_u64")])

    for base in sorted(mpbd_bases):
        planes_u64 = _read_arr(hdr[f"{base}.planes_u64"])
        scales = _read_arr(hdr[f"{base}.scales"])
        offsets = _read_arr(hdr[f"{base}.offsets"])
        out_f, num_blocks, num_planes = int(planes_u64.shape[0]), int(planes_u64.shape[1]), int(planes_u64.shape[2])
        padded_in = num_blocks * MPBD_BLOCK_SIZE
        orig_in = int(orig_in_map.get(base, padded_in))
        enc = MpbdEncodedMatrix(
            out_features=out_f,
            in_features=orig_in,
            padded_in=padded_in,
            num_planes=num_planes,
            planes_u64=planes_u64,
            scales=scales,
            offsets=offsets,
            sqnr_db=0.0,
            rel_mse=0.0,
            use_fwht=use_fwht,
        )
        weights[base] = mpbd_decode_matrix(enc)

    for k, entry in hdr.items():
        if k == "__metadata__":
            continue
        if k.endswith(".planes_u64") or k.endswith(".scales") or k.endswith(".offsets"):
            continue
        weights[k] = _read_arr(entry).astype(np.float32)

    return weights, meta
