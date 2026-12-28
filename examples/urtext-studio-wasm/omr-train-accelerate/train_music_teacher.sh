#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python POSIX launcher for Urtext Studio OMR music-score teacher training
# on Apple Silicon (Metal FP16 + FP32 dW accumulation + optional MPBD v5.0 CALS export).
#
# Usage:
#   MODE=teacher STEPS=96 BATCH=256 ./train_music_teacher.sh
#   MODE=mpbd PLANES=3 STEPS=96 BATCH=256 EXPORT_PATH=.build/t2a_p3.safetensors ./train_music_teacher.sh
#
# Note: 12 epochs * 24,576 samples / batch 256 = 1,152 steps (~79 s on Apple M6).

set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
SRC="$SCRIPT_DIR/src/t2a_metal_trainer.m"
BUILD_DIR="$SCRIPT_DIR/.build"
BIN="$BUILD_DIR/t2a_metal_trainer"
CFG="$SCRIPT_DIR/teacher_config.json"

MODE="${MODE:-teacher}"
BATCH="${BATCH:-256}"
EPOCHS="${EPOCHS:-12}"
SAMPLES_PER_EPOCH="${SAMPLES_PER_EPOCH:-24576}"
WARMUP="${WARMUP:-3}"
PLANES="${PLANES:-3}"
OUT_DIR="${OUT_DIR:-$BUILD_DIR/runs}"

if [ -z "${STEPS:-}" ]; then
  STEPS=$(( (EPOCHS * SAMPLES_PER_EPOCH + BATCH - 1) / BATCH ))
fi

case "$MODE" in
  teacher)
    MPBD=0
    EXPORT_DEFAULT=""
    ;;
  mpbd)
    MPBD=1
    EXPORT_DEFAULT="$OUT_DIR/ConvNeXt-Tiny-T2a_music_p${PLANES}.safetensors"
    ;;
  *)
    echo "ERROR: MODE must be 'teacher' or 'mpbd' (got '$MODE')" >&2
    exit 2
    ;;
esac

EXPORT_PATH="${EXPORT_PATH:-$EXPORT_DEFAULT}"
mkdir -p "$BUILD_DIR" "$OUT_DIR"

echo "=== Urtext Music-Score Trainer (zero-Python POSIX) ==="
echo "config=$CFG mode=$MODE mpbd=$MPBD planes=$PLANES batch=$BATCH steps=$STEPS warmup=$WARMUP"

clang -O3 -fobjc-arc -Wall -Wextra -Werror \
  -framework Metal -framework MetalPerformanceShaders -framework Foundation \
  "$SRC" -o "$BIN"

T0="$(date +%s)"
if [ -n "$EXPORT_PATH" ]; then
  "$BIN" --batch "$BATCH" --iters "$STEPS" --warmup "$WARMUP" --mpbd "$MPBD" --planes "$PLANES" --export "$EXPORT_PATH" | tee "$OUT_DIR/${MODE}_last.log"
else
  "$BIN" --batch "$BATCH" --iters "$STEPS" --warmup "$WARMUP" --mpbd "$MPBD" --planes "$PLANES" | tee "$OUT_DIR/${MODE}_last.log"
fi
T1="$(date +%s)"
ELAPSED=$((T1 - T0))

MANIFEST="$OUT_DIR/${MODE}_run_manifest.json"
cat > "$MANIFEST" << EOF
{
  "schema": "urtext.omr.teacher_run_manifest.v1",
  "mode": "$MODE",
  "mpbd": $MPBD,
  "planes": $PLANES,
  "batch": $BATCH,
  "steps": $STEPS,
  "warmup": $WARMUP,
  "elapsed_s": $ELAPSED,
  "export_path": "$EXPORT_PATH",
  "config_path": "$CFG",
  "finished_at_utc": "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
}
EOF
echo "TEACHER_RUN_MANIFEST=$MANIFEST elapsed_s=$ELAPSED"
