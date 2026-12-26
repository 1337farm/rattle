#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Turnkey GPU training pipeline for Urtext Studio OMR v2 — STRICTLY GENERATED SCORES ONLY.
# Zero real score downloads, zero Stage-0 heuristic labels, zero CC BY-SA / CC BY-NC data.
#
# Usage:
#   PAGES_PER_BUCKET=200 EPOCHS_TREE=40 EPOCHS_T2A=20 ./run_generated_omr_v2_gpu.sh
#
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK_DIR="${WORK_DIR:-/tmp/omr_v2_generated_run}"
OUT_WEIGHTS_DIR="${OUT_WEIGHTS_DIR:-${SCRIPT_DIR}/weights}"
PAGES_PER_BUCKET="${PAGES_PER_BUCKET:-200}"
LILYPOND_PAGES_PER_BUCKET="${LILYPOND_PAGES_PER_BUCKET:-100}"
SMUFL_FONTS_DIR="${SMUFL_FONTS_DIR:-}"
VEROVIO_FONTS="${VEROVIO_FONTS:-Bravura Leipzig}"
URTEXT_SAMPLES_PER_CLASS="${URTEXT_SAMPLES_PER_CLASS:-400}"
EPOCHS_TREE="${EPOCHS_TREE:-40}"
EPOCHS_T2A="${EPOCHS_T2A:-20}"
NUM_CLASSES="${NUM_CLASSES:-32}"
SEED="${SEED:-1337}"

mkdir -p "${WORK_DIR}/dataset" "${OUT_WEIGHTS_DIR}"

echo "[1/5] Generating native Urtext 05_glyphs.js crops (${URTEXT_SAMPLES_PER_CLASS}/class)..."
python3 "${SCRIPT_DIR}/generate_urtext_glyph_crops.py" \
  --out "${WORK_DIR}/urtext_glyphs.npz" \
  --per-class "${URTEXT_SAMPLES_PER_CLASS}" \
  --seed "${SEED}"

LY_ARGS=()
if command -v lilypond >/dev/null 2>&1; then
  echo "[2/5] Generating zero-noise Verovio + LilyPond (Emmentaler) multi-head dataset (${PAGES_PER_BUCKET} Verovio + ${LILYPOND_PAGES_PER_BUCKET} LilyPond pages/bucket)..."
  LY_ARGS+=(--lilypond-pages-per-bucket "${LILYPOND_PAGES_PER_BUCKET}")
else
  echo "[2/5] Generating zero-noise Verovio multi-head dataset (${PAGES_PER_BUCKET} pages/bucket; install lilypond via 'apt-get install -y lilypond' to also include Emmentaler)..."
fi
FONT_ARGS=(--fonts ${VEROVIO_FONTS})
if [[ -n "${SMUFL_FONTS_DIR}" && -d "${SMUFL_FONTS_DIR}" ]]; then
  FONT_ARGS+=(--verovio-resource-path "${SMUFL_FONTS_DIR}")
fi
python3 "${SCRIPT_DIR}/generate_hierarchical_omr_tree.py" \
  --out-dir "${WORK_DIR}/dataset" \
  --pages-per-bucket "${PAGES_PER_BUCKET}" \
  --urtext-crops-npz "${WORK_DIR}/urtext_glyphs.npz" \
  "${LY_ARGS[@]}" \
  "${FONT_ARGS[@]}" \
  --emit-npz \
  --seed "${SEED}"

DATASET_NPZ="${WORK_DIR}/dataset/tier2a_hierarchical_stress.npz"

echo "[3/5] Training joint multi-head OMR v2 Tree (L0 mask + L1 router + L1 CTC + L2 + Cycle-2 FiLM)..."
python3 "${SCRIPT_DIR}/train_omr_v2_tree.py" \
  --dataset-npz "${DATASET_NPZ}" \
  --out "${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_i8.safetensors" \
  --report-json "${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_report.json" \
  --num-classes "${NUM_CLASSES}" \
  --epochs "${EPOCHS_TREE}" \
  --batch-size 128 \
  --lr 0.002 \
  --backend auto \
  --save-pt "${WORK_DIR}/omr_tree_v2.pt" \
  --seed "${SEED}"

if python3 -c "import torch" 2>/dev/null; then
  echo "[4/5] Training ConvNeXt-Tiny-T2a backbone on generated-only NPZ (${EPOCHS_T2A} epochs)..."
  python3 "${SCRIPT_DIR}/train_tier2a_torch.py" \
    --dataset "${DATASET_NPZ}" \
    --out "${OUT_WEIGHTS_DIR}/ConvNeXt-Tiny-T2a_generated_v2_int8.safetensors" \
    --metadata-json "${OUT_WEIGHTS_DIR}/tier2a_generated_v2_report.json" \
    --holdout-json "${OUT_WEIGHTS_DIR}/tier2a_generated_v2_holdout.json" \
    --epochs "${EPOCHS_T2A}" \
    --seed "${SEED}"
else
  echo "[4/5] Skipping ConvNeXt-Tiny-T2a PyTorch run (torch not installed in this environment)."
fi

echo "[5/5] Verifying 16-byte SIMD128 .safetensors alignment & WASM arena budget..."
PYTHONPATH="${SCRIPT_DIR}" python3 - "${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_i8.safetensors" << 'PYEOF'
import sys
from omr_tree_v2_model import compute_tree_v2_arena_layout, verify_tree_v2_safetensors_alignment
path = sys.argv[1]
align = verify_tree_v2_safetensors_alignment(path)
arena = compute_tree_v2_arena_layout(weights_bytes=int(align["total_bytes"]))
assert arena.within_6mb_transient_budget, "Transient arena exceeded 6 MiB budget!"
print("VERIFIED:", align, "transient_bytes=", arena.transient_zone_bytes)
PYEOF

echo "DONE! Generated-only OMR v2 weights written to ${OUT_WEIGHTS_DIR}"
