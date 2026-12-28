#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python streaming multi-shard 1M / 10M training orchestrator for
# Urtext Studio OMR (ConvNeXt-Tiny-T2a, 32 classes, MPBD P=3).
# Keeps peak RAM/disk constant (~615 MB) by rotating disjoint-seed UMC1 shards.
#
# Usage:
#   sh examples/urtext-studio-wasm/omr-tools/run_distill_scale.sh --scale <1m|10m> [--out-dir <dir>]

set -eu

SCALE="1m"
OUT_DIR="examples/urtext-studio-wasm/omr-train-accelerate/.build/scale_run"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --scale) SCALE="$2"; shift 2 ;;
    --out-dir) OUT_DIR="$2"; shift 2 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

case "$SCALE" in
  1m)  NUM_SHARDS=10;  STEPS_PER_SHARD=391; STUDENT_SHARDS=5;  STUDENT_STEPS=391 ;;
  10m) NUM_SHARDS=100; STEPS_PER_SHARD=391; STUDENT_SHARDS=50; STUDENT_STEPS=391 ;;
  *)   echo "error: --scale must be 1m or 10m" >&2; exit 2 ;;
esac

SHARD_COUNT=100032  # exact multiple of 32 (3,126/class, ~615 MB per shard)
VAL_COUNT=16384     # disjoint held-out validation shard (512/class)

TOOLS="examples/urtext-studio-wasm/omr-tools"
BUILD="$TOOLS/.build"
ACCEL_BUILD="examples/urtext-studio-wasm/omr-train-accelerate/.build"
mkdir -p "$BUILD" "$ACCEL_BUILD" "$OUT_DIR"

echo "=== Building safe-Rust UMC1 generator + Metal/MPS trainer ==="
rustc -O -D warnings "$TOOLS/gen_umc1_music_crops.rs" -o "$BUILD/gen_umc1_music_crops"
clang -O3 -fobjc-arc -Wall -Wextra -Werror \
  -framework Metal -framework MetalPerformanceShaders -framework Foundation \
  examples/urtext-studio-wasm/omr-train-accelerate/src/t2a_metal_trainer.m \
  -o "$ACCEL_BUILD/t2a_metal_trainer"

VAL_SHARD="$OUT_DIR/val_16k.umc1"
CUR_SHARD="$OUT_DIR/current_shard.umc1"
TEACHER_CKPT="$OUT_DIR/teacher_t2a_32c.tch1"
STUDENT_CKPT="$OUT_DIR/student_mpbd_p3.tch1"
EXPORT_PATH="$OUT_DIR/ConvNeXt-Tiny-T2a_music_p3.safetensors"

echo "=== Generating disjoint held-out validation shard (count=$VAL_COUNT seed=999999) ==="
"$BUILD/gen_umc1_music_crops" --out "$VAL_SHARD" --count "$VAL_COUNT" --seed 999999 --artifact-rate 0.85

T0="$(date +%s)"
echo "=== Stage 1: Teacher ($NUM_SHARDS shards x $SHARD_COUNT = $((NUM_SHARDS * SHARD_COUNT)) unique samples) ==="
s=0
while [ "$s" -lt "$NUM_SHARDS" ]; do
  SEED="$((10000 + s * 7919))"
  "$BUILD/gen_umc1_music_crops" --out "$CUR_SHARD" --count "$SHARD_COUNT" --seed "$SEED" --artifact-rate 0.85 >/dev/null
  LOAD_ARG=""
  [ "$s" -gt 0 ] && LOAD_ARG="--load-teacher $TEACHER_CKPT"
  LR="$(awk -v s="$s" -v n="$NUM_SHARDS" 'BEGIN { p=s/n; printf "%.6f", 0.0001 + 0.0019 * 0.5 * (1 + cos(3.14159265 * p)) }')"
  MIN_LR="$(awk -v s="$s" -v n="$NUM_SHARDS" 'BEGIN { p=(s+1)/n; printf "%.6f", 0.0001 + 0.0019 * 0.5 * (1 + cos(3.14159265 * p)) }')"
  WARM=0
  [ "$s" -eq 0 ] && WARM=32
  VAL_ARG=""
  if [ "$s" -eq "$((NUM_SHARDS - 1))" ] || [ "$(( (s + 1) % 10 ))" -eq 0 ]; then
    VAL_ARG="--val $VAL_SHARD"
  fi
  echo "[Teacher shard $((s+1))/$NUM_SHARDS seed=$SEED lr=$LR->$MIN_LR]"
  # shellcheck disable=SC2086
  "$ACCEL_BUILD/t2a_metal_trainer" \
    --batch 256 --iters "$STEPS_PER_SHARD" --warmup "$WARM" --mpbd 0 --classes 32 \
    --uniform --label-smooth 0.05 --seed "$SEED" \
    --lr "$LR" --min-lr "$MIN_LR" \
    --data "$CUR_SHARD" $LOAD_ARG $VAL_ARG --save-teacher "$TEACHER_CKPT" \
    | grep -E "METAL_TRAINER_OK|VAL_OK|TEACHER_SAVED|TEACHER_LOADED"
  rm -f "$CUR_SHARD"
  s="$((s + 1))"
done

echo "=== Stage 2: MPBD P=3 Student ($STUDENT_SHARDS shards x $SHARD_COUNT = $((STUDENT_SHARDS * SHARD_COUNT)) unique samples) ==="
s=0
while [ "$s" -lt "$STUDENT_SHARDS" ]; do
  SEED="$((500000 + s * 7919))"
  "$BUILD/gen_umc1_music_crops" --out "$CUR_SHARD" --count "$SHARD_COUNT" --seed "$SEED" --artifact-rate 0.85 >/dev/null
  LOAD_PATH="$TEACHER_CKPT"
  [ "$s" -gt 0 ] && LOAD_PATH="$STUDENT_CKPT"
  LR="$(awk -v s="$s" -v n="$STUDENT_SHARDS" 'BEGIN { p=s/n; printf "%.6f", 0.00004 + 0.00076 * 0.5 * (1 + cos(3.14159265 * p)) }')"
  MIN_LR="$(awk -v s="$s" -v n="$STUDENT_SHARDS" 'BEGIN { p=(s+1)/n; printf "%.6f", 0.00004 + 0.00076 * 0.5 * (1 + cos(3.14159265 * p)) }')"
  WARM=0
  [ "$s" -eq 0 ] && WARM=16
  VAL_ARG=""
  EXP_ARG=""
  if [ "$s" -eq "$((STUDENT_SHARDS - 1))" ] || [ "$(( (s + 1) % 10 ))" -eq 0 ]; then
    VAL_ARG="--val $VAL_SHARD"
  fi
  if [ "$s" -eq "$((STUDENT_SHARDS - 1))" ]; then
    EXP_ARG="--export $EXPORT_PATH"
  fi
  echo "[Student MPBD P=3 shard $((s+1))/$STUDENT_SHARDS seed=$SEED lr=$LR->$MIN_LR]"
  # shellcheck disable=SC2086
  "$ACCEL_BUILD/t2a_metal_trainer" \
    --batch 256 --iters "$STUDENT_STEPS" --warmup "$WARM" --mpbd 1 --planes 3 --classes 32 \
    --uniform --label-smooth 0.10 --seed "$SEED" \
    --lr "$LR" --min-lr "$MIN_LR" \
    --data "$CUR_SHARD" --load-teacher "$LOAD_PATH" $VAL_ARG --save-teacher "$STUDENT_CKPT" $EXP_ARG \
    | grep -E "METAL_TRAINER_OK|VAL_OK|MPBD_SAFETENSORS_EXPORT_OK|TEACHER_SAVED"
  rm -f "$CUR_SHARD"
  s="$((s + 1))"
done

T1="$(date +%s)"
echo "DISTILL_SCALE_COMPLETE scale=$SCALE elapsed_s=$((T1 - T0)) sha=$(git rev-parse --short HEAD)"
ls -lh "$OUT_DIR"
