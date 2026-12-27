#!/usr/bin/env python3
"""Tier-2a dense INT8 glyph/accidental/key-sig classifier (`ConvNeXt-Tiny-T2a`).

Pure NumPy + stdlib implementation matching `omr-wasm/src/kernels.rs` and
`omr-wasm/src/safetensors.rs` bit-for-bit:
- Input: 64x48x2 INT8 (portrait 4:3, 1 sp = 8 px, ch0=ink, ch1=staff_pos)
- Architecture: 4x4/s4 stem (K=32->64) + 3 ConvNeXt stages (2x64, 2x128, 3x256, exp=3)
  + GAP -> 32-class FC head (100% SIMD128 16-byte aligned).
- Serialized size: ~1.71 MB INT8 `.safetensors` (squarely in 1-5 MB target).
"""

from __future__ import annotations

import json
import math
import os
import struct
from typing import Dict, List, Mapping, Sequence, Tuple

import numpy as np

SCHEMA_VERSION = "urtext-tier2a-convnext-i8-v1"
SIMD_ALIGN = 16
INPUT_H = 64
INPUT_W = 48
INPUT_C = 2
CROP_SCALE_PX_PER_SP = 8.0
CROP_PADDING_SP = {"left": 2.35, "right": 0.80, "top": 1.65, "bottom": 1.65}

# 32-class taxonomy (% 16 == 0); canonical "##" instead of "x"; explicit NONE/TEXT hard negatives
TIER2A_CLASSES: Tuple[str, ...] = (
    # Clefs (0..2) + Explicit bad-crop rejection (3)
    "clef_treble", "clef_bass", "clef_c", "BAD_CROP_BEAM_SLUR",
    # Accidentals (4..8)
    "acc_#", "acc_b", "acc_n", "acc_##", "acc_bb",
    # Noteheads (9..11)
    "nh_solid", "nh_half", "nh_whole",
    # Rests (12..15)
    "rest_1_2", "rest_4", "rest_8", "rest_16_plus",
    # Flags (16..18)
    "flag_8", "flag_16", "flag_32_plus",
    # Meter / digits (19..24)
    "digit_2", "digit_3", "digit_4", "digit_6", "digit_8", "time_C",
    # Dynamics (25..28)
    "dyn_p", "dyn_f", "dyn_mp_mf", "dyn_pp_ff",
    # Hard negatives & catch-all (29..31)
    "NONE_DUST_STAFF", "TEXT_LYRIC", "OTHER_SYMBOL",
)
assert len(TIER2A_CLASSES) == 32 and len(TIER2A_CLASSES) % SIMD_ALIGN == 0

# Backward-compatible aliases for legacy manifests/scripts
TIER2A_CLASS_ALIASES: Dict[str, str] = {
    "clef_alto": "clef_c",
    "clef_tenor": "clef_c",
    "clef_soprano": "clef_c",
    "clef_mezzo": "clef_c",
    "clef_baritone": "clef_c",
}

# Phase 4 expanded 48-class SIMD128-aligned L2 leaf taxonomy (48 % 16 == 0)
TIER2A_CLASSES_48: Tuple[str, ...] = TIER2A_CLASSES + (
    "augmentation_dot", "nh_breve", "clef_perc", "time_cut",
    "nh_diamond", "nh_xhead", "nh_slash", "nh_tri", "nh_sq",
    "orn_trill", "orn_mordent", "orn_turn", "fermata",
    "tremolo", "barline_repeat", "acc_cautionary",
)
assert len(TIER2A_CLASSES_48) == 48 and len(TIER2A_CLASSES_48) % SIMD_ALIGN == 0

# v2.2 expanded 64-class SIMD128-aligned L2 leaf taxonomy (64 % 16 == 0)
# Directly addresses v2.1 OOF audit: splits the `dyn_pp_ff` false-positive magnet
# and adds dedicated classes for drawn hairpins, articulations, and dynamic words.
TIER2A_CLASSES_64: Tuple[str, ...] = TIER2A_CLASSES_48 + (
    "dyn_pp_ppp", "dyn_ff_fff", "dyn_sfz_fp",
    "hairpin_cres", "hairpin_dim", "hairpin_niente",
    "artic_stacc", "artic_accent", "artic_tenuto", "artic_marcato", "artic_staccatissimo",
    "cresc_dim_word", "slur_tie_span", "beam_group", "ledger_line_note", "tuplet_bracket",
)
assert len(TIER2A_CLASSES_64) == 64 and len(TIER2A_CLASSES_64) % SIMD_ALIGN == 0
assert len(set(TIER2A_CLASSES_64)) == 64

C_CLEF_LINE_NAMES: Dict[int, str] = {
    1: "soprano",
    2: "mezzo",
    3: "alto",
    4: "tenor",
    5: "baritone",
}


def resolve_c_clef_line(
    y_notch: float,
    staff_y_lines: Sequence[float],
    *,
    ambiguity_threshold_sp: float = 0.35,
) -> Tuple[str, int, float, bool]:
    """Resolve a detected ``clef_c`` notch Y coordinate to its 1..5 C4 staff line.

    ``staff_y_lines`` may be ordered top-to-bottom (image Y increasing downward, as in
    ``StaffInfo.y_lines`` where index 0 is line 5 and index 4 is line 1) or bottom-to-top.
    Returns ``(clef_name, line_index_1_to_5, residual_sp, is_ambiguous)``.
    """
    if len(staff_y_lines) != 5:
        raise ValueError(f"expected 5 staff lines, got {len(staff_y_lines)}")
    lines_sorted_top_to_bot = sorted(float(y) for y in staff_y_lines)
    y_line5 = lines_sorted_top_to_bot[0]
    y_line1 = lines_sorted_top_to_bot[-1]
    sp = max(1e-6, (y_line1 - y_line5) / 4.0)
    raw_line = 1.0 + (y_line1 - float(y_notch)) / sp
    line_idx = int(max(1, min(5, round(raw_line))))
    residual_sp = abs(raw_line - float(line_idx))
    return C_CLEF_LINE_NAMES[line_idx], line_idx, round(residual_sp, 4), (residual_sp > ambiguity_threshold_sp)

STAGE_SPECS: Tuple[Tuple[int, int, int], ...] = (
    # (num_blocks, channels, expansion)
    (2, 64, 3),
    (2, 128, 3),
    (3, 256, 3),
)


def quantize_per_channel_i8(w_fp32: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """Symmetric per-channel INT8 PTQ along axis 0 (out_channels)."""
    w = np.asarray(w_fp32, dtype=np.float32)
    flat = w.reshape(w.shape[0], -1)
    max_abs = np.maximum(np.max(np.abs(flat), axis=1), 1e-8)
    scales = (max_abs / 127.0).astype(np.float32)
    q = np.clip(np.rint(flat / scales[:, None]), -127, 127).astype(np.int8).reshape(w.shape)
    return q, scales


def init_tier2a_weights(seed: int = 42) -> Dict[str, np.ndarray]:
    """Initialize deterministic FP32 weights + biases matching ConvNeXt-Tiny-T2a."""
    rng = np.random.default_rng(seed)
    params: Dict[str, np.ndarray] = {}

    def _init_w(name: str, shape: Tuple[int, ...]) -> None:
        fan_in = int(np.prod(shape[1:])) if len(shape) > 1 else shape[0]
        std = math.sqrt(2.0 / max(1, fan_in))
        params[f"{name}.w"] = (rng.standard_normal(shape) * std).astype(np.float32)
        params[f"{name}.b"] = np.zeros((shape[0],), dtype=np.float32)

    # Stem 4x4/s4: K=4*4*2=32 -> 64
    _init_w("stem", (64, 32))
    prev_c = 64
    for s_idx, (n_blk, c, exp) in enumerate(STAGE_SPECS):
        if s_idx > 0:
            _init_w(f"ds{s_idx - 1}", (c, 4 * prev_c))
        for b_idx in range(n_blk):
            pfx = f"s{s_idx}.b{b_idx}"
            # DWConv7x7 packed as [49, C] (exact layout expected by omr-wasm)
            params[f"{pfx}.dw.w"] = (rng.standard_normal((49, c)) * 0.1).astype(np.float32)
            params[f"{pfx}.dw.b"] = np.zeros((c,), dtype=np.float32)
            _init_w(f"{pfx}.pw1", (exp * c, c))
            _init_w(f"{pfx}.pw2", (c, exp * c))
        prev_c = c
    _init_w("head", (len(TIER2A_CLASSES), prev_c))
    return params


def export_safetensors_int8(
    fp32_params: Mapping[str, np.ndarray],
    out_path: str,
    extra_meta: Mapping[str, str] | None = None,
) -> Dict[str, object]:
    """Quantize weights per-channel to INT8 and write 16-byte-aligned `.safetensors`."""
    tensors: List[Tuple[str, str, List[int], bytes]] = []
    int8_bytes = 0
    fp32_bytes = 0

    for name in sorted(fp32_params.keys()):
        arr = np.asarray(fp32_params[name], dtype=np.float32)
        if name.endswith(".w"):
            if ".dw.w" in name:
                # [49, C]: quantize per channel along axis 1, store [49, C] I8 + [C] F32 scales
                max_abs = np.maximum(np.max(np.abs(arr), axis=0), 1e-8)
                scales = (max_abs / 127.0).astype(np.float32)
                q = np.clip(np.rint(arr / scales[None, :]), -127, 127).astype(np.int8)
            else:
                q, scales = quantize_per_channel_i8(arr)
            raw_q = np.ascontiguousarray(q, dtype=np.int8).tobytes()
            raw_s = np.ascontiguousarray(scales, dtype="<f4").tobytes()
            tensors.append((name, "I8", list(q.shape), raw_q))
            tensors.append((name[:-2] + ".s", "F32", list(scales.shape), raw_s))
            int8_bytes += len(raw_q)
            fp32_bytes += len(raw_s)
        else:
            raw_b = np.ascontiguousarray(arr, dtype="<f4").tobytes()
            tensors.append((name, "F32", list(arr.shape), raw_b))
            fp32_bytes += len(raw_b)

    # Order I8 tensors first (all multiples of 16 bytes), then F32 tensors (4-byte aligned)
    tensors.sort(key=lambda t: (0 if t[1] == "I8" else 1, t[0]))

    header: Dict[str, object] = {
        "__metadata__": {
            "schema": SCHEMA_VERSION,
            "input_shape": f"{INPUT_H}x{INPUT_W}x{INPUT_C}",
            "num_classes": str(len(TIER2A_CLASSES)),
            "crop_scale_px_per_sp": str(CROP_SCALE_PX_PER_SP),
            "simd_alignment": str(SIMD_ALIGN),
            "license_gate": "PD+CC0+URTEXT",
            **(dict(extra_meta) if extra_meta else {}),
        }
    }
    payload_chunks: List[bytes] = []
    offset = 0
    for name, dtype, shape, raw in tensors:
        align = SIMD_ALIGN if dtype == "I8" else 4
        pad = (align - (offset % align)) % align
        if pad:
            payload_chunks.append(b"\x00" * pad)
            offset += pad
        start = offset
        end = offset + len(raw)
        header[name] = {"dtype": dtype, "shape": shape, "data_offsets": [start, end]}
        payload_chunks.append(raw)
        offset = end

    header_bytes = json.dumps(header, separators=(",", ":")).encode("utf-8")
    # Pad header with trailing spaces so (8 + len(header_bytes)) % 16 == 0
    hdr_pad = (SIMD_ALIGN - ((8 + len(header_bytes)) % SIMD_ALIGN)) % SIMD_ALIGN
    header_bytes += b" " * hdr_pad

    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(struct.pack("<Q", len(header_bytes)))
        f.write(header_bytes)
        for chunk in payload_chunks:
            f.write(chunk)

    total_bytes = 8 + len(header_bytes) + offset
    return {
        "path": out_path,
        "total_bytes": total_bytes,
        "header_bytes": len(header_bytes),
        "int8_bytes": int8_bytes,
        "fp32_bytes": fp32_bytes,
        "tensor_count": len(tensors),
    }


def verify_safetensors_alignment(path: str) -> Dict[str, object]:
    """Validate 1-5 MB size cap, 16-byte I8 alignment, and exact payload bounds."""
    with open(path, "rb") as f:
        data = f.read()
    if len(data) < 8:
        raise ValueError("safetensors file too short")
    header_len = struct.unpack("<Q", data[:8])[0]
    data_base = 8 + header_len
    if data_base % SIMD_ALIGN != 0:
        raise ValueError(f"data_base {data_base} not {SIMD_ALIGN}-byte aligned")
    header = json.loads(data[8:data_base].decode("utf-8"))
    payload_len = len(data) - data_base
    i8_count = 0
    f32_count = 0
    for k, v in header.items():
        if k == "__metadata__":
            continue
        dt = v["dtype"]
        s, e = v["data_offsets"]
        if e < s or e > payload_len:
            raise ValueError(f"tensor {k} offsets out of range: [{s}, {e}] > {payload_len}")
        file_off = data_base + s
        if dt == "I8":
            if file_off % SIMD_ALIGN != 0:
                raise ValueError(f"I8 tensor {k} at {file_off} not 16-byte aligned")
            if v["shape"][-1] % SIMD_ALIGN != 0:
                raise ValueError(f"I8 tensor {k} last dim {v['shape'][-1]} not % 16")
            i8_count += 1
        elif dt == "F32":
            if file_off % 4 != 0:
                raise ValueError(f"F32 tensor {k} at {file_off} not 4-byte aligned")
            f32_count += 1
        else:
            raise ValueError(f"unsupported dtype {dt} for {k}")
    if not (1_000_000 <= len(data) <= 5_000_000):
        raise ValueError(f"Tier-2a model size {len(data)} outside 1-5 MB target")
    return {
        "total_bytes": len(data),
        "data_base": data_base,
        "i8_tensors": i8_count,
        "f32_tensors": f32_count,
    }
