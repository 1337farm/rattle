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
    )


def init_tree_v2_weights(
    *,
    num_leaf_classes: int = 32,
    seed: int = 42,
) -> Dict[str, np.ndarray]:
    """Initialize deterministic FP32 weights for the compact 2-Cycle Tree-Routed OMR v2 model."""
    if num_leaf_classes not in (32, 48):
        raise ValueError(f"num_leaf_classes must be 32 or 48, got {num_leaf_classes}")
    rng = np.random.default_rng(seed)

    def _w(shape: Tuple[int, ...]) -> np.ndarray:
        fan_in = int(np.prod(shape[1:])) if len(shape) > 1 else shape[0]
        scale = float(np.sqrt(2.0 / max(1, fan_in)))
        return rng.normal(0.0, scale, size=shape).astype(np.float32)

    def _b(n: int) -> np.ndarray:
        return np.zeros((n,), dtype=np.float32)

    return {
        # L0 Page Root encoder (pooled 8x8 -> 128-d P_ctx + 3-class macro mask head)
        "l0.proj.w": _w((P_CTX_DIM, 64)),
        "l0.proj.b": _b(P_CTX_DIM),
        "l0.mask.w": _w((L0_MASK_CHANNELS, 16)),
        "l0.mask.b": _b(L0_MASK_CHANNELS),
        # L1 Mid-Tile Router (music vs text vs blank gate + 64-d L1_ctx + 192-token CTC head)
        "l1.enc.w": _w((L1_CTX_DIM, 64)),
        "l1.enc.b": _b(L1_CTX_DIM),
        "l1.route.w": _w((3, L1_CTX_DIM)),
        "l1.route.b": _b(3),
        "l1.ocr_ctc.w": _w((L1_TEXT_VOCAB_SIZE, L1_CTX_DIM)),
        "l1.ocr_ctc.b": _b(L1_TEXT_VOCAB_SIZE),
        # L2 Fine Ink Leaf encoder (8x6 pooled ch0+ch1 = 96-d -> 128-d leaf feat -> 32/48 classes)
        "l2.enc.w": _w((L2_FEAT_DIM, 96)),
        "l2.enc.b": _b(L2_FEAT_DIM),
        "l2.head.w": _w((num_leaf_classes, L2_FEAT_DIM)),
        "l2.head.b": _b(num_leaf_classes),
        # Cycle-2 FiLM Top-Down Re-Query modulator: (P_ctx[128] || L1_ctx[64]) -> (gamma[128], beta[128])
        "film.gamma.w": _w((L2_FEAT_DIM, P_CTX_DIM + L1_CTX_DIM)),
        "film.gamma.b": np.ones((L2_FEAT_DIM,), dtype=np.float32),
        "film.beta.w": _w((L2_FEAT_DIM, P_CTX_DIM + L1_CTX_DIM)),
        "film.beta.b": _b(L2_FEAT_DIM),
    }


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


def _pool_l2_leaf(crop_64x48x2: np.ndarray) -> np.ndarray:
    """Pool a 64x48x2 uint8 L2 leaf into a 96-d (8x6x2) normalized descriptor."""
    arr = np.asarray(crop_64x48x2, dtype=np.float32) / 255.0
    if arr.shape != (L2_LEAF_H, L2_LEAF_W, L2_LEAF_C):
        raise ValueError(f"Expected L2 shape {(L2_LEAF_H, L2_LEAF_W, L2_LEAF_C)}, got {arr.shape}")
    # 64 = 8 * 8, 48 = 6 * 8 -> (8, 6, 2) -> 96
    return arr.reshape(8, 8, 6, 8, 2).mean(axis=(1, 3)).reshape(96)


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

    pooled = np.stack([_pool_l2_leaf(crops_bhwc[i]) for i in range(n)], axis=0)  # (N, 96)
    feats = _gelu(pooled @ weights["l2.enc.w"].T + weights["l2.enc.b"])          # (N, 128)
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
            "model_version": prov["model_version"],
            "conformance_schema_version": prov["conformance_schema_version"],
            "conformance_sha256": prov["conformance_sha256"],
            "num_leaf_classes": str(num_leaf_classes),
            "simd_align_bytes": str(SIMD_ALIGN),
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

    return verify_tree_v2_safetensors_alignment(out_path)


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
        if v["dtype"] == "I8":
            if v["shape"][-1] % SIMD_ALIGN != 0:
                raise ValueError(f"I8 tensor {k} last dim {v['shape'][-1]} not % {SIMD_ALIGN}")
            i8_cnt += 1
        elif v["dtype"] == "F32":
            f32_cnt += 1
        elif v["dtype"] == "U64":
            u64_cnt += 1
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
    raise ValueError(f"Unsupported num_leaf_classes: {num_leaf_classes}")


def export_tree_v2_safetensors_mpbd(
    weights: Dict[str, np.ndarray],
    out_path: str,
    *,
    num_leaf_classes: int = 32,
    profile: str = "nano",
    l0_l1_planes: int = 2,
    l2_planes: int = 3,
    cals_iters: int = 6,
    metadata: Optional[Dict[str, str]] = None,
) -> Dict[str, object]:
    """Export Tree-Routed OMR v2 weights using MPBD v5.0 (P=2 L0/L1, P=3 L2, 64-elem FWHT).

    All 2D weight matrices in L0/L1/L2 are decomposed into pure {0, 1} bit-planes packed as
    contiguous U64 words with per-64-element-block F32 scales and offsets; 1D biases and FiLM
    vectors stay F32. Every tensor offset is 16-byte SIMD128 aligned.
    """
    from omr_mpbd import get_model_profile, mpbd_encode_matrix

    prof = get_model_profile(profile)
    prov = get_active_conformance_provenance()
    tensor_meta: Dict[str, Dict[str, object]] = {}
    data_chunks: List[bytes] = []
    offset = 0
    sqnrs: List[float] = []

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
        if arr.ndim == 2 and not key.startswith("film_"):
            planes = int(l2_planes) if key.startswith("l2_") else int(l0_l1_planes)
            enc = mpbd_encode_matrix(arr, num_planes=planes, iters=cals_iters, use_fwht=True)
            sqnrs.append(enc.sqnr_db)
            _append_tensor(f"{key}.planes_u64", "U64", list(enc.planes_u64.shape), np.ascontiguousarray(enc.planes_u64, dtype="<u8").tobytes())
            _append_tensor(f"{key}.scales", "F32", list(enc.scales.shape), np.ascontiguousarray(enc.scales, dtype="<f4").tobytes())
            _append_tensor(f"{key}.offsets", "F32", list(enc.offsets.shape), np.ascontiguousarray(enc.offsets, dtype="<f4").tobytes())
        else:
            raw = np.ascontiguousarray(arr, dtype="<f4").tobytes()
            _append_tensor(key, "F32", list(arr.shape), raw)

    avg_sqnr = float(sum(sqnrs) / max(1, len(sqnrs)))
    meta_dict: Dict[str, str] = {
        "format": "urtext_omr_tree_v2_mpbd_v5",
        "quant_format": f"mpbd_v5_p{l0_l1_planes}_p{l2_planes}",
        "model_profile": prof.name,
        "model_version": prov["model_version"],
        "conformance_schema_version": prov["conformance_schema_version"],
        "conformance_sha256": prov["conformance_sha256"],
        "num_leaf_classes": str(int(num_leaf_classes)),
        "mpbd_block_size": "64",
        "mpbd_fwht": "true",
        "mpbd_avg_sqnr_db": f"{avg_sqnr:.2f}",
        "simd_align": str(SIMD_ALIGN),
        "canary_sentinel": f"0x{ARENA_CANARY_SENTINEL:08X}",
    }
    if metadata:
        meta_dict.update({str(k): str(v) for k, v in metadata.items()})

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
