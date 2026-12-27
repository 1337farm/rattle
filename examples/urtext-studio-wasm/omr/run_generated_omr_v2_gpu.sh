#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Turnkey GPU training pipeline for Urtext Studio OMR v2 — STRICTLY GENERATED SCORES ONLY.
# Zero real score downloads, zero Stage-0 heuristic labels, zero CC BY-SA / CC BY-NC data.
#
# Engravers auto-enabled when present on PATH:
#   - Verovio (always on; cycles across 2 bundled + 8 fetched SIL OFL 1.1 SMuFL fonts = 10 fonts)
#   - LilyPond (Emmentaler/Feta)          [apt-get install -y lilypond]
#   - ABC (abc2svg / abcm2ps)             [apt-get install -y abcm2ps  OR  npm i -g abc2svg]
#   - VexFlow (MIT headless Node SVG)     [npm i vexflow jsdom]
#   - MuseScore 4 CLI (mscore/mscore4)    [apt-get install -y musescore3 / AppImage]
#   - Native Urtext 05_glyphs.js crops    (always on)
#   - Procedural handwritten_ink & vintage_plate degradations (always on)
#
# Usage:
#   PAGES_PER_BUCKET=200 EPOCHS_TREE=40 EPOCHS_T2A=20 ./run_generated_omr_v2_gpu.sh
#
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK_DIR="${WORK_DIR:-/tmp/omr_v2_generated_run}"
OUT_WEIGHTS_DIR="${OUT_WEIGHTS_DIR:-${SCRIPT_DIR}/weights}"
PAGES_PER_BUCKET="${PAGES_PER_BUCKET:-800}"
LILYPOND_PAGES_PER_BUCKET="${LILYPOND_PAGES_PER_BUCKET:-400}"
ABC_PAGES_PER_BUCKET="${ABC_PAGES_PER_BUCKET:-250}"
VEXFLOW_PAGES_PER_BUCKET="${VEXFLOW_PAGES_PER_BUCKET:-250}"
MUSESCORE_PAGES_PER_BUCKET="${MUSESCORE_PAGES_PER_BUCKET:-250}"
FETCH_SMUFL_FONTS="${FETCH_SMUFL_FONTS:-1}"
SMUFL_FONTS_DIR="${SMUFL_FONTS_DIR:-${WORK_DIR}/smufl_fonts}"
VEROVIO_FONTS="${VEROVIO_FONTS:-Bravura Leipzig}"
URTEXT_SAMPLES_PER_CLASS="${URTEXT_SAMPLES_PER_CLASS:-1500}"
EPOCHS_TREE="${EPOCHS_TREE:-40}"
EPOCHS_T2A="${EPOCHS_T2A:-20}"
NUM_CLASSES="${NUM_CLASSES:-32}"
SEED="${SEED:-1337}"
PROFILE="${PROFILE:-1gb}"
QUANT="${QUANT:-mpbd}"
DISTILL_FROM="${DISTILL_FROM:-}"
DISTILL_TEMP="${DISTILL_TEMP:-2.0}"
DISTILL_ALPHA="${DISTILL_ALPHA:-0.5}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile) PROFILE="$2"; shift 2 ;;
    --profile=*) PROFILE="${1#*=}"; shift ;;
    --quant) QUANT="$2"; shift 2 ;;
    --quant=*) QUANT="${1#*=}"; shift ;;
    --distill-from) DISTILL_FROM="$2"; shift 2 ;;
    --distill-from=*) DISTILL_FROM="${1#*=}"; shift ;;
    --distill-temp) DISTILL_TEMP="$2"; shift 2 ;;
    --distill-temp=*) DISTILL_TEMP="${1#*=}"; shift ;;
    --distill-alpha) DISTILL_ALPHA="$2"; shift 2 ;;
    --distill-alpha=*) DISTILL_ALPHA="${1#*=}"; shift ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

if [[ "${PROFILE}" == "nano" && "${QUANT}" == "int8" ]]; then
  OUT_ST_FILE="${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_i8.safetensors"
else
  OUT_ST_FILE="${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_${PROFILE}_${QUANT}.safetensors"
fi

mkdir -p "${WORK_DIR}/dataset" "${OUT_WEIGHTS_DIR}"

if [[ "${FETCH_SMUFL_FONTS}" == "1" ]]; then
  echo "[0/5] Fetching 8 SIL OFL 1.1 SMuFL fonts (Leland, Gootville, Petaluma, MuseJazz, FinaleMaestro, FinaleBroadway, Sebastian, GoldenAge)..."
  python3 "${SCRIPT_DIR}/fetch_smufl_ofl_fonts.py" \
    --out-dir "${SMUFL_FONTS_DIR}" \
    --fonts all || echo "  (Warning: SMuFL font fetch skipped/partial; continuing with available fonts)"
fi

echo "[1/5] Generating native Urtext 05_glyphs.js crops (${URTEXT_SAMPLES_PER_CLASS}/class)..."
python3 "${SCRIPT_DIR}/generate_urtext_glyph_crops.py" \
  --out "${WORK_DIR}/urtext_glyphs.npz" \
  --per-class "${URTEXT_SAMPLES_PER_CLASS}" \
  --seed "${SEED}"

ENGRAVER_ARGS=()
ENABLED_ENGRAVERS="Verovio"

if command -v lilypond >/dev/null 2>&1; then
  ENGRAVER_ARGS+=(--lilypond-pages-per-bucket "${LILYPOND_PAGES_PER_BUCKET}")
  ENABLED_ENGRAVERS+="+LilyPond(${LILYPOND_PAGES_PER_BUCKET}/bkt)"
fi
if command -v abc2svg >/dev/null 2>&1 || command -v abcm2ps >/dev/null 2>&1; then
  ENGRAVER_ARGS+=(--abc-pages-per-bucket "${ABC_PAGES_PER_BUCKET}")
  ENABLED_ENGRAVERS+="+ABC(${ABC_PAGES_PER_BUCKET}/bkt)"
fi
if command -v node >/dev/null 2>&1 && node "${SCRIPT_DIR}/generate_vexflow_omr_tree.mjs" --check >/dev/null 2>&1; then
  ENGRAVER_ARGS+=(--vexflow-pages-per-bucket "${VEXFLOW_PAGES_PER_BUCKET}")
  ENABLED_ENGRAVERS+="+VexFlow(${VEXFLOW_PAGES_PER_BUCKET}/bkt)"
fi
if command -v mscore4 >/dev/null 2>&1 || command -v mscore3 >/dev/null 2>&1 || command -v mscore >/dev/null 2>&1 || command -v musescore4 >/dev/null 2>&1 || command -v musescore3 >/dev/null 2>&1 || command -v musescore >/dev/null 2>&1; then
  ENGRAVER_ARGS+=(--musescore-pages-per-bucket "${MUSESCORE_PAGES_PER_BUCKET}")
  ENABLED_ENGRAVERS+="+MuseScore(${MUSESCORE_PAGES_PER_BUCKET}/bkt)"
fi

FONT_ARGS=(--fonts ${VEROVIO_FONTS})
if [[ -n "${SMUFL_FONTS_DIR}" && -d "${SMUFL_FONTS_DIR}" ]]; then
  FONT_ARGS+=(--smufl-fonts-dir "${SMUFL_FONTS_DIR}")
fi

echo "[2/5] Generating zero-noise multi-engraver dataset [${ENABLED_ENGRAVERS}] (${PAGES_PER_BUCKET} Verovio pages/bucket)..."
python3 "${SCRIPT_DIR}/generate_hierarchical_omr_tree.py" \
  --out-dir "${WORK_DIR}/dataset" \
  --pages-per-bucket "${PAGES_PER_BUCKET}" \
  --urtext-crops-npz "${WORK_DIR}/urtext_glyphs.npz" \
  ${ENGRAVER_ARGS[@]+"${ENGRAVER_ARGS[@]}"} \
  "${FONT_ARGS[@]}" \
  --emit-npz \
  --seed "${SEED}"

DATASET_NPZ="${WORK_DIR}/dataset/tier2a_hierarchical_stress.npz"

DISTILL_ARGS=()
if [[ -n "${DISTILL_FROM}" ]]; then
  DISTILL_ARGS=(--distill-from "${DISTILL_FROM}" --distill-temp "${DISTILL_TEMP}" --distill-alpha "${DISTILL_ALPHA}")
fi
echo "[3/5] Training joint multi-head OMR v2 Tree (L0 mask + L1 router + L1 CTC + L2 + Cycle-2 FiLM)..."
python3 "${SCRIPT_DIR}/train_omr_v2_tree.py" \
  --dataset-npz "${DATASET_NPZ}" \
  --out "${OUT_ST_FILE}" \
  --profile "${PROFILE}" \
  --quant "${QUANT}" \
  --report-json "${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_${PROFILE}_report.json" \
  --num-classes "${NUM_CLASSES}" \
  --epochs "${EPOCHS_TREE}" \
  --batch-size 128 \
  --lr 0.002 \
  --backend auto \
  --save-pt "${OUT_WEIGHTS_DIR}/omr_tree_v2_${PROFILE}.pt" \
  ${DISTILL_ARGS[@]+"${DISTILL_ARGS[@]}"} \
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
PYTHONPATH="${SCRIPT_DIR}" python3 - "${OUT_ST_FILE}" "${PROFILE}" << 'PYEOF'
import sys
from omr_tree_v2_model import compute_tree_v2_arena_layout, verify_tree_v2_safetensors_alignment
path = sys.argv[1]
from omr_mpbd import get_model_profile
prof = get_model_profile(sys.argv[2])
align = verify_tree_v2_safetensors_alignment(path, max_bytes=max(5_500_000, prof.disk_budget_bytes))
arena = compute_tree_v2_arena_layout(weights_bytes=int(align["total_bytes"]))
assert arena.within_6mb_transient_budget, "Transient arena exceeded 6 MiB budget!"
print("VERIFIED:", align, "transient_bytes=", arena.transient_zone_bytes)
PYEOF

echo "DONE! Generated-only OMR v2 weights written to ${OUT_WEIGHTS_DIR}"
