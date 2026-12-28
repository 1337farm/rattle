#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python POSIX launcher for Urtext Studio OMR music-score teacher + MPBD student training
# on Apple Silicon (Metal FP16 + FP32 master AdamW + FP32 dW accumulation + cosine LR decay).
#
# Two-stage workflow:
#   1) Stage-1 FP16 Teacher (32 classes, saves FP32 master checkpoint):
#        MODE=teacher STEPS=1152 BATCH=256 DATA_PATH=train.umc1 ./train_music_teacher.sh
#   2) Stage-2 MPBD P=3 Student QAT (loads teacher checkpoint, exports U64 .safetensors):
#        MODE=mpbd PLANES=3 LOAD_TEACHER=.build/runs/teacher_t2a_32c.tch2 DATA_PATH=train.umc1 ./train_music_teacher.sh

set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
SRC="$SCRIPT_DIR/src/t2a_metal_trainer.m"
BUILD_DIR="$SCRIPT_DIR/.build"
BIN="$BUILD_DIR/t2a_metal_trainer"
CFG="$SCRIPT_DIR/teacher_config.json"

MODE="${MODE:-teacher}"
CLASSES="${CLASSES:-32}"
BATCH="${BATCH:-256}"
EPOCHS="${EPOCHS:-12}"
SAMPLES_PER_EPOCH="${SAMPLES_PER_EPOCH:-24576}"
WARMUP="${WARMUP:-3}"
LR="${LR:-0.002}"
MIN_LR="${MIN_LR:-0.0001}"
WD="${WD:-0.01}"
PLANES="${PLANES:-3}"
OUT_DIR="${OUT_DIR:-$BUILD_DIR/runs}"
DATA_PATH="${DATA_PATH:-}"
SAVE_TEACHER="${SAVE_TEACHER:-}"
LOAD_TEACHER="${LOAD_TEACHER:-}"

if [ -z "${STEPS:-}" ]; then
  STEPS=$(( (EPOCHS * SAMPLES_PER_EPOCH + BATCH - 1) / BATCH ))
fi

case "$MODE" in
  teacher)
    MPBD=0
    EXPORT_DEFAULT=""
    SAVE_TEACHER="${SAVE_TEACHER:-$OUT_DIR/teacher_t2a_${CLASSES}c.tch2}"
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
echo "config=$CFG mode=$MODE classes=$CLASSES mpbd=$MPBD planes=$PLANES batch=$BATCH steps=$STEPS lr=$LR->$MIN_LR"

clang -O3 -fobjc-arc -Wall -Wextra -Werror \
  -framework Metal -framework MetalPerformanceShaders -framework Foundation \
  "$SRC" -o "$BIN"

set -- --classes "$CLASSES" --batch "$BATCH" --iters "$STEPS" --warmup "$WARMUP" \
       --mpbd "$MPBD" --planes "$PLANES" --lr "$LR" --min-lr "$MIN_LR" --wd "$WD"
[ -n "$DATA_PATH" ]    && set -- "$@" --data "$DATA_PATH"
[ -n "$SAVE_TEACHER" ] && set -- "$@" --save-teacher "$SAVE_TEACHER"
[ -n "$LOAD_TEACHER" ] && set -- "$@" --load-teacher "$LOAD_TEACHER"
[ -n "$EXPORT_PATH" ]  && set -- "$@" --export "$EXPORT_PATH"

T0="$(date +%s)"
BIN_RC=0
"$BIN" "$@" > "$OUT_DIR/${MODE}_last.log" 2>&1 || BIN_RC=$?
cat "$OUT_DIR/${MODE}_last.log"
[ "$BIN_RC" -eq 0 ] || exit "$BIN_RC"
T1="$(date +%s)"
ELAPSED=$((T1 - T0))

MANIFEST="$OUT_DIR/${MODE}_run_manifest.json"
cat > "$MANIFEST" << EOF
{
  "schema": "urtext.omr.teacher_run_manifest.v1",
  "mode": "$MODE",
  "classes": $CLASSES,
  "mpbd": $MPBD,
  "planes": $PLANES,
  "batch": $BATCH,
  "steps": $STEPS,
  "warmup": $WARMUP,
  "lr": $LR,
  "min_lr": $MIN_LR,
  "elapsed_s": $ELAPSED,
  "data_path": "$DATA_PATH",
  "save_teacher": "$SAVE_TEACHER",
  "load_teacher": "$LOAD_TEACHER",
  "export_path": "$EXPORT_PATH",
  "config_path": "$CFG",
  "finished_at_utc": "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
}
EOF
echo "TEACHER_RUN_MANIFEST=$MANIFEST elapsed_s=$ELAPSED"
