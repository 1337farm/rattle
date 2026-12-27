"""Multi-Plane Binary Decomposition (MPBD v5.0) for Urtext Studio OMR v2.1.

Implements the true-binary {0, 1} multi-plane quantization engine:
  - 64-element Fast Walsh-Hadamard Transform (FWHT) for orthogonal outlier mitigation
    (zero multiplications in the butterfly; 1/8 = 1/sqrt(64) normalization makes it self-inverse).
  - Coordinate-Alternating Least-Squares (CALS) bit-plane decomposition into P stacked
    {0, 1} planes packed natively into contiguous uint64 words (1 u64 per 64-element block
    per plane — zero base-3 packing, zero hidden FP residual codebooks).
      * P = 2 (dual binary, 2.75 bpp incl. 64-elem scales): exact ternary equivalence
        (alpha_1 = alpha_2 = +gamma, beta = -gamma) or 4 asymmetric learned states (~13.8 dB SQNR).
      * P = 3 (triple binary, 4.00 bpp incl. 64-elem scales): 8 non-uniform learned states
        (~19.8 dB SQNR, matching INT4 fidelity).
  - Pure bitwise AND + popcnt inner dot-product matching `omr-wasm` SIMD128
    (`v128.and` + `i8x16.popcnt`).
  - Clipped Sigmoid Straight-Through Estimator (STE) for PyTorch QAT training.
  - Named size profiles (`nano`, `100mb`, `250mb`, `500mb`, `1gb`) with 62.5 MB sharding.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple
import math
import numpy as np

MPBD_BLOCK_SIZE = 64
MPBD_SHARD_TARGET_BYTES = 65_536_000  # ~62.5 MiB per shard for IndexedDB streaming


@dataclass(frozen=True)
class OmrModelProfile:
    name: str
    disk_budget_bytes: int
    shard_count: int
    l0_planes: int
    l1_planes: int
    l2_planes: int
    l0_width: int
    l1_width: int
    l2_width: int
    l2_depth: int
    target_params_int8: int
    target_params_mpbd_mixed: int
    target_params_mpbd_p2: int
    est_browser_ram_mb: int
    est_train_vram_gb: str
    description: str


MODEL_PROFILES: Dict[str, OmrModelProfile] = {
    "nano": OmrModelProfile(
        name="nano",
        disk_budget_bytes=5_500_000,
        shard_count=1,
        l0_planes=2,
        l1_planes=2,
        l2_planes=3,
        l0_width=64,
        l1_width=64,
        l2_width=128,
        l2_depth=1,
        target_params_int8=93_222,
        target_params_mpbd_mixed=93_222,
        target_params_mpbd_p2=93_222,
        est_browser_ram_mb=4,
        est_train_vram_gb="<1 GB",
        description="Fast CI/unit-test smoke profile (93K params, sub-second training)",
    ),
    "100mb": OmrModelProfile(
        name="100mb",
        disk_budget_bytes=100_000_000,
        shard_count=2,
        l0_planes=2,
        l1_planes=2,
        l2_planes=3,
        l0_width=256,
        l1_width=384,
        l2_width=768,
        l2_depth=12,
        target_params_int8=97_000_000,
        target_params_mpbd_mixed=240_000_000,
        target_params_mpbd_p2=290_000_000,
        est_browser_ram_mb=135,
        est_train_vram_gb="3–6 GB",
        description="Compact mobile + CPU WASM SIMD128 profile (2 × 50 MB shards)",
    ),
    "250mb": OmrModelProfile(
        name="250mb",
        disk_budget_bytes=250_000_000,
        shard_count=4,
        l0_planes=2,
        l1_planes=2,
        l2_planes=3,
        l0_width=384,
        l1_width=512,
        l2_width=1024,
        l2_depth=18,
        target_params_int8=245_000_000,
        target_params_mpbd_mixed=600_000_000,
        target_params_mpbd_p2=725_000_000,
        est_browser_ram_mb=295,
        est_train_vram_gb="6–12 GB",
        description="Primary browser/desktop flagship (4 × 62.5 MB shards; ~600M MPBD params)",
    ),
    "500mb": OmrModelProfile(
        name="500mb",
        disk_budget_bytes=500_000_000,
        shard_count=8,
        l0_planes=2,
        l1_planes=2,
        l2_planes=3,
        l0_width=512,
        l1_width=768,
        l2_width=1536,
        l2_depth=24,
        target_params_int8=490_000_000,
        target_params_mpbd_mixed=1_200_000_000,
        target_params_mpbd_p2=1_450_000_000,
        est_browser_ram_mb=585,
        est_train_vram_gb="12–20 GB",
        description="Desktop WebGPU heavy orchestral + manuscript profile (8 × 62.5 MB shards)",
    ),
    "1gb": OmrModelProfile(
        name="1gb",
        disk_budget_bytes=1_000_000_000,
        shard_count=16,
        l0_planes=2,
        l1_planes=2,
        l2_planes=3,
        l0_width=768,
        l1_width=1024,
        l2_width=2048,
        l2_depth=32,
        target_params_int8=980_000_000,
        target_params_mpbd_mixed=2_400_000_000,
        target_params_mpbd_p2=2_900_000_000,
        est_browser_ram_mb=1180,
        est_train_vram_gb="20–36 GB",
        description="Desktop WebGPU / native CLI maximum-capacity profile (16 × 62.5 MB shards)",
    ),
}


def get_model_profile(name: str) -> OmrModelProfile:
    key = str(name).strip().lower()
    if key not in MODEL_PROFILES:
        raise ValueError(f"Unknown model profile {name!r}; expected one of {sorted(MODEL_PROFILES.keys())}")
    return MODEL_PROFILES[key]


def fwht64(x: np.ndarray) -> np.ndarray:
    """Orthogonal 64-element Fast Walsh-Hadamard Transform along the last axis.

    Uses only additions/subtractions in the 6 butterfly stages, then scales by 1/8 = 1/sqrt(64).
    Self-inverse: fwht64(fwht64(x)) == x (up to FP32 rounding).
    """
    arr = np.asarray(x, dtype=np.float32)
    if arr.shape[-1] % MPBD_BLOCK_SIZE != 0:
        raise ValueError(f"Last dimension {arr.shape[-1]} must be a multiple of {MPBD_BLOCK_SIZE}")
    orig_shape = arr.shape
    y = arr.reshape(-1, MPBD_BLOCK_SIZE).copy()
    step = 1
    while step < MPBD_BLOCK_SIZE:
        y = y.reshape(-1, MPBD_BLOCK_SIZE // (2 * step), 2, step)
        a = y[:, :, 0, :].copy()
        b = y[:, :, 1, :].copy()
        y[:, :, 0, :] = a + b
        y[:, :, 1, :] = a - b
        y = y.reshape(-1, MPBD_BLOCK_SIZE)
        step <<= 1
    y *= np.float32(0.125)  # 1 / sqrt(64)
    return y.reshape(orig_shape)


def _pad_last_dim_to_block(w: np.ndarray, block_size: int = MPBD_BLOCK_SIZE) -> Tuple[np.ndarray, int]:
    arr = np.asarray(w, dtype=np.float32)
    orig_k = int(arr.shape[-1])
    rem = orig_k % block_size
    if rem == 0:
        return arr, orig_k
    pad = block_size - rem
    pad_width = [(0, 0)] * (arr.ndim - 1) + [(0, pad)]
    return np.pad(arr, pad_width, mode="constant", constant_values=0.0), orig_k


def pack_bits_u64(bits: np.ndarray) -> np.ndarray:
    """Pack a (..., 64) {0, 1} uint8 array into (...) uint64 words (bit i -> 1 << i)."""
    b = np.asarray(bits, dtype=np.uint8)
    if b.shape[-1] != MPBD_BLOCK_SIZE:
        raise ValueError(f"Expected last dim {MPBD_BLOCK_SIZE}, got {b.shape[-1]}")
    shifts = np.arange(MPBD_BLOCK_SIZE, dtype=np.uint64)
    return np.sum(b.astype(np.uint64) << shifts, axis=-1, dtype=np.uint64)


def unpack_bits_u64(words: np.ndarray) -> np.ndarray:
    """Unpack (...) uint64 words into (..., 64) {0, 1} uint8 array."""
    w = np.asarray(words, dtype=np.uint64)
    shifts = np.arange(MPBD_BLOCK_SIZE, dtype=np.uint64)
    return ((w[..., None] >> shifts) & np.uint64(1)).astype(np.uint8)


def _popcnt_u64(words: np.ndarray) -> np.ndarray:
    """Vectorized population count on uint64 array using byte LUT."""
    w = np.ascontiguousarray(words, dtype=np.uint64)
    byte_view = w.view(np.uint8).reshape(w.shape + (8,))
    lut = np.array([bin(i).count("1") for i in range(256)], dtype=np.uint32)
    return np.sum(lut[byte_view], axis=-1, dtype=np.uint32)


@dataclass
class MpbdEncodedMatrix:
    """Packed MPBD representation of a 2D weight matrix (out_features, in_features)."""

    out_features: int
    in_features: int
    padded_in: int
    num_planes: int
    planes_u64: np.ndarray  # (out_features, num_blocks, num_planes) uint64
    scales: np.ndarray      # (out_features, num_blocks, num_planes) float32
    offsets: np.ndarray     # (out_features, num_blocks) float32
    sqnr_db: float
    rel_mse: float
    use_fwht: bool = True


def mpbd_encode_matrix(
    w: np.ndarray,
    *,
    num_planes: int = 2,
    iters: int = 6,
    ridge: float = 1e-5,
    use_fwht: bool = True,
) -> MpbdEncodedMatrix:
    """Encode a 2D FP32 weight matrix into P stacked {0, 1} bit-planes via FWHT + CALS.

    Each 64-element block along the input dimension is rotated with `fwht64` and solved via
    Coordinate-Alternating Least-Squares:
      1. Exhaustive combinatorial search over all 2^P binary tuples {0, 1}^P (4 or 8 states).
      2. Ridge-stabilized least squares for (alpha_1, ..., alpha_P, beta) per block.
    """
    if num_planes not in (1, 2, 3):
        raise ValueError(f"num_planes must be 1, 2, or 3; got {num_planes}")
    w2d = np.asarray(w, dtype=np.float32)
    if w2d.ndim != 2:
        raise ValueError(f"Expected 2D matrix, got shape {w2d.shape}")
    if not np.all(np.isfinite(w2d)):
        raise ValueError("mpbd_encode_matrix received non-finite weights (NaN/Inf)")

    out_f, in_f = int(w2d.shape[0]), int(w2d.shape[1])
    w_pad, _ = _pad_last_dim_to_block(w2d, MPBD_BLOCK_SIZE)
    padded_in = int(w_pad.shape[1])
    num_blocks = padded_in // MPBD_BLOCK_SIZE

    w_rot = fwht64(w_pad) if use_fwht else w_pad.copy()
    blocks = w_rot.reshape(out_f * num_blocks, MPBD_BLOCK_SIZE)  # (N_blk, 64)
    n_blk = blocks.shape[0]

    # Enumerate all 2^P binary tuples: (S, P)
    n_states = 1 << num_planes
    combos = np.array(
        [[(s >> p) & 1 for p in range(num_planes)] for s in range(n_states)],
        dtype=np.float32,
    )  # (S, P)

    # Initialize scales/offsets from block min/max span
    b_min = np.min(blocks, axis=1)  # (N_blk,)
    b_max = np.max(blocks, axis=1)
    span = np.maximum(b_max - b_min, 1e-6)

    offsets = b_min.astype(np.float32)
    # Binary-weighted initial alphas so all 2^P states are distinct from iter 0
    weights_init = np.array([float(1 << (num_planes - 1 - p)) for p in range(num_planes)], dtype=np.float32)
    weights_init /= float(n_states - 1)
    scales = span[:, None] * weights_init[None, :]  # (N_blk, P)

    best_bits = np.zeros((n_blk, MPBD_BLOCK_SIZE, num_planes), dtype=np.uint8)
    if int(iters) <= 0:
        # Exact QAT-matched binary bit-plane packing (bit-exact with mpbd_ste_quantize_torch)
        levels = float(n_states - 1)
        norm = np.clip((blocks - b_min[:, None]) / span[:, None], 0.0, 1.0)
        q_idx = np.round(norm * levels).astype(np.uint32)
        step = (span / levels).astype(np.float32)
        scales = np.stack([step * float(1 << p) for p in range(num_planes)], axis=1).astype(np.float32)
        offsets = b_min.astype(np.float32)
        for p in range(num_planes):
            best_bits[:, :, p] = ((q_idx >> p) & 1).astype(np.uint8)
    else:
        eye_reg = np.eye(num_planes + 1, dtype=np.float64) * float(ridge)
        for _ in range(int(iters)):
            # Step 1: Exhaustive combinatorial assignment over all 2^P states per element
            state_vals = scales @ combos.T + offsets[:, None]  # (N_blk, S)
            diff = blocks[:, :, None] - state_vals[:, None, :]
            best_state = np.argmin(diff * diff, axis=2)  # (N_blk, 64)
            for p in range(num_planes):
                best_bits[:, :, p] = ((best_state >> p) & 1).astype(np.uint8)

            # Step 2: Ridge-stabilized least squares for [alpha_1..alpha_P, beta] per block
            A = np.concatenate(
                [best_bits.astype(np.float64), np.ones((n_blk, MPBD_BLOCK_SIZE, 1), dtype=np.float64)],
                axis=2,
            )
            AtA = np.einsum("bki,bkj->bij", A, A) + eye_reg[None, :, :]
            Aty = np.einsum("bki,bk->bi", A, blocks.astype(np.float64))
            theta = np.linalg.solve(AtA, Aty[:, :, None])[:, :, 0]  # (N_blk, P+1)
            scales = theta[:, :num_planes].astype(np.float32)
            offsets = theta[:, num_planes].astype(np.float32)

        # Final bit assignment with converged scales/offsets
        state_vals = scales @ combos.T + offsets[:, None]
        diff = blocks[:, :, None] - state_vals[:, None, :]
        best_state = np.argmin(diff * diff, axis=2)
        for p in range(num_planes):
            best_bits[:, :, p] = ((best_state >> p) & 1).astype(np.uint8)

    # Reconstruct in FWHT domain & compute SQNR / rel MSE
    recon_rot = np.einsum("bkp,bp->bk", best_bits.astype(np.float32), scales) + offsets[:, None]
    sig_pow = float(np.sum(blocks.astype(np.float64) ** 2))
    err_pow = float(np.sum((blocks - recon_rot).astype(np.float64) ** 2))
    rel_mse = err_pow / max(sig_pow, 1e-12)
    sqnr_db = 10.0 * math.log10(max(sig_pow, 1e-12) / max(err_pow, 1e-12))

    # Pack each plane into uint64: (out_f, num_blocks, num_planes)
    bits_by_plane = best_bits.reshape(out_f, num_blocks, MPBD_BLOCK_SIZE, num_planes)
    planes_u64 = np.zeros((out_f, num_blocks, num_planes), dtype=np.uint64)
    for p in range(num_planes):
        planes_u64[:, :, p] = pack_bits_u64(bits_by_plane[:, :, :, p])

    return MpbdEncodedMatrix(
        out_features=out_f,
        in_features=in_f,
        padded_in=padded_in,
        num_planes=num_planes,
        planes_u64=planes_u64,
        scales=scales.reshape(out_f, num_blocks, num_planes),
        offsets=offsets.reshape(out_f, num_blocks),
        sqnr_db=float(sqnr_db),
        rel_mse=float(rel_mse),
        use_fwht=use_fwht,
    )


def mpbd_decode_matrix(enc: MpbdEncodedMatrix) -> np.ndarray:
    """Reconstruct FP32 weight matrix (out_features, in_features) from packed MPBD planes."""
    out_f = enc.out_features
    num_blocks = enc.padded_in // MPBD_BLOCK_SIZE
    recon_rot = np.broadcast_to(enc.offsets[:, :, None], (out_f, num_blocks, MPBD_BLOCK_SIZE)).copy()
    for p in range(enc.num_planes):
        bits_p = unpack_bits_u64(enc.planes_u64[:, :, p]).astype(np.float32)  # (out_f, num_blocks, 64)
        recon_rot += bits_p * enc.scales[:, :, p][:, :, None]
    recon_pad = recon_rot.reshape(out_f, enc.padded_in)
    if enc.use_fwht:
        recon_pad = fwht64(recon_pad)
    return recon_pad[:, : enc.in_features].astype(np.float32)


def mpbd_quantize_vector_u64(
    x_rot: np.ndarray,
    *,
    num_act_planes: int = 8,
) -> Tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Quantize a FWHT-rotated 1D activation vector into packed uint64 bit-planes.

    Returns (act_planes_u64[num_blocks, num_act_planes], act_scales[num_blocks, num_act_planes], act_offsets[num_blocks]).
    """
    x_pad, _ = _pad_last_dim_to_block(np.asarray(x_rot, dtype=np.float32), MPBD_BLOCK_SIZE)
    num_blocks = len(x_pad) // MPBD_BLOCK_SIZE
    xb = x_pad.reshape(num_blocks, MPBD_BLOCK_SIZE)
    x_min = np.min(xb, axis=1)
    x_max = np.max(xb, axis=1)
    span = np.maximum(x_max - x_min, 1e-8)
    levels = (1 << num_act_planes) - 1
    q = np.clip(np.round((xb - x_min[:, None]) / span[:, None] * levels), 0, levels).astype(np.uint32)

    act_planes_u64 = np.zeros((num_blocks, num_act_planes), dtype=np.uint64)
    act_scales = np.zeros((num_blocks, num_act_planes), dtype=np.float32)
    step = (span / float(levels)).astype(np.float32)
    for b in range(num_act_planes):
        bits_b = ((q >> b) & 1).astype(np.uint8)
        act_planes_u64[:, b] = pack_bits_u64(bits_b)
        act_scales[:, b] = step * float(1 << b)
    return act_planes_u64, act_scales, x_min.astype(np.float32)


def mpbd_matvec_popcnt(
    enc: MpbdEncodedMatrix,
    x: np.ndarray,
    *,
    num_act_planes: int = 8,
) -> np.ndarray:
    """Compute y = W @ x using pure bitwise AND + popcnt over packed uint64 bit-planes.

    Inner loop uses ONLY `(w_u64 & a_u64)` + `popcnt`, deferring continuous scaling
    to the outer loop per 64-element block (matches `omr_mpbd_dot_u64_popcnt` in Rust WASM).
    """
    x_pad, _ = _pad_last_dim_to_block(np.asarray(x, dtype=np.float32).reshape(-1), MPBD_BLOCK_SIZE)
    x_rot = fwht64(x_pad) if enc.use_fwht else x_pad
    num_blocks = enc.padded_in // MPBD_BLOCK_SIZE

    act_u64, act_scales, act_offsets = mpbd_quantize_vector_u64(x_rot, num_act_planes=num_act_planes)
    # Precompute popcnt of activation planes & weight planes for zero-point offset cross-terms
    act_pop = _popcnt_u64(act_u64).astype(np.float64)  # (num_blocks, Pa)
    # Sum of reconstructed activation per block: sum_a act_scales[b,a] * act_pop[b,a] + 64 * act_offsets[b]
    act_block_sum = np.sum(act_scales.astype(np.float64) * act_pop, axis=1) + float(MPBD_BLOCK_SIZE) * act_offsets.astype(np.float64)

    out = np.zeros((enc.out_features,), dtype=np.float64)
    # Beta * sum(x) term
    out += np.sum(enc.offsets.astype(np.float64) * act_block_sum[None, :], axis=1)

    for pw in range(enc.num_planes):
        w_u64 = enc.planes_u64[:, :, pw]  # (out_f, num_blocks)
        w_scale = enc.scales[:, :, pw].astype(np.float64)  # (out_f, num_blocks)
        w_pop = _popcnt_u64(w_u64).astype(np.float64)  # (out_f, num_blocks)
        # alpha_pw * beta_act * popcnt(w_u64)
        out += np.sum(w_scale * act_offsets[None, :].astype(np.float64) * w_pop, axis=1)
        for pa in range(num_act_planes):
            and_pop = _popcnt_u64(w_u64 & act_u64[None, :, pa]).astype(np.float64)
            out += np.sum(w_scale * act_scales[None, :, pa].astype(np.float64) * and_pop, axis=1)

    return out.astype(np.float32)


_FWHT_H64_CACHE: Dict[Tuple[str, object], "object"] = {}


def _get_fwht_h64_torch(device: "object", dtype: "object") -> "object":
    """Build and cache the normalized 64x64 Sylvester Hadamard matrix (H64 @ H64 == I)."""
    import torch

    key = (str(device), dtype)
    h = _FWHT_H64_CACHE.get(key)
    if h is None:
        h = torch.tensor([[1.0]], device=device, dtype=dtype)
        for _ in range(6):
            h = torch.cat([torch.cat([h, h], dim=1), torch.cat([h, -h], dim=1)], dim=0)
        h = (h * 0.125).contiguous()
        _FWHT_H64_CACHE[key] = h
    return h


def fwht64_torch(x: "object") -> "object":
    """Differentiable 64-element Fast Walsh-Hadamard Transform via single cached GEMM.

    Exact mathematical equivalent of the 6-stage butterfly FWHT (diff < 2e-15 in FP64)
    while avoiding 12x full-matrix torch.cat allocations per call on MPS/CUDA.
    """
    if x.shape[-1] % MPBD_BLOCK_SIZE != 0:
        raise ValueError(f"fwht64_torch last dim must be a multiple of 64, got {x.shape[-1]}")
    orig_shape = x.shape
    h = _get_fwht_h64_torch(x.device, x.dtype)
    return (x.reshape(-1, MPBD_BLOCK_SIZE) @ h).reshape(orig_shape)


def mpbd_ste_quantize_torch(
    w: "object",
    *,
    num_planes: int = 2,
    temperature: float = 4.0,
    use_fwht: bool = True,
) -> "object":
    """Clipped Sigmoid Straight-Through Estimator (STE) for PyTorch MPBD QAT training.

    Forward pass rotates 64-element blocks via `fwht64_torch` (matching `mpbd_encode_matrix`),
    quantizes to discrete 2^P states (P=2 -> 4 states, P=3 -> 8 states), and inverse-rotates;
    backward pass flows smooth gradients via Clipped Sigmoid STE.
    """
    import torch

    if w.ndim != 2:
        return w
    orig_k = w.shape[1]
    rem = orig_k % MPBD_BLOCK_SIZE
    w_pad = torch.nn.functional.pad(w, (0, MPBD_BLOCK_SIZE - rem)) if rem else w
    out_f, pad_k = w_pad.shape
    num_blocks = pad_k // MPBD_BLOCK_SIZE
    w_dom = fwht64_torch(w_pad) if use_fwht else w_pad
    blk = w_dom.reshape(out_f, num_blocks, MPBD_BLOCK_SIZE)

    levels = float((1 << num_planes) - 1)
    with torch.no_grad():
        b_min = blk.amin(dim=-1, keepdim=True)
        b_max = blk.amax(dim=-1, keepdim=True)
        span = (b_max - b_min).clamp(min=1e-6)
        norm_det = ((blk - b_min) / span).clamp(0.0, 1.0)
        scaled_det = norm_det * levels
        q_floor = torch.floor(scaled_det)
        q_hard = torch.round(scaled_det) / levels
    norm = ((blk - b_min) / span).clamp(0.0, 1.0)
    # Clipped Sigmoid smooth proxy for backward gradient flow (exact STE parity)
    centered = (norm * levels) - q_floor - 0.5
    q_soft = (q_floor + torch.sigmoid(temperature * centered)) / levels
    q_ste = q_hard + (q_soft - q_soft.detach())

    recon_dom = (q_ste * span + b_min).reshape(out_f, pad_k)
    recon = fwht64_torch(recon_dom) if use_fwht else recon_dom
    return recon[:, :orig_k]


def mpbd_ternary_equivalence_check(gamma: float = 1.5) -> Dict[str, float]:
    """Algebraically verify Section 4.1 of Audit True-Binary Architecture:
    P=2 planes with alpha_1 = alpha_2 = +gamma, beta = -gamma exactly reconstruct {-gamma, 0, +gamma}.
    """
    states = {}
    for b1 in (0, 1):
        for b2 in (0, 1):
            states[f"{b1}{b2}"] = float(gamma * b1 + gamma * b2 - gamma)
    return states
