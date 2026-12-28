#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python streaming multi-shard 1M / 10M training orchestrator for
# Urtext Studio OMR (ConvNeXt-Tiny-T2a, 32 classes, MPBD P=3).
# Keeps peak RAM/disk constant (~615 MB) by rotating disjoint-seed UMC1 shards.
# Emits machine-readable `PROGRESS stage=... shard=K/N pct=... elapsed_s=... eta_s=...`
# lines picked up by `mac_git_bridge.sh` live heartbeats.
#
# Real-data policy: requires `--real-pgm-dir <dir>` (from real engravers via
# `render_all_engravers.sh`) unless `--allow-mock-smoke` is explicitly passed.
#
# Usage:
#   sh examples/urtext-studio-wasm/omr-tools/run_distill_scale.sh --scale <1m|10m> --real-pgm-dir <dir> [--out-dir <dir>]

set -eu

SCALE="1m"
OUT_DIR="examples/urtext-studio-wasm/omr-train-accelerate/.build/scale_run"
REAL_PGM_DIR=""
VAL_PGM_DIR=""
ALLOW_MOCK="0"
ALLOW_SAME_VAL_SMOKE="0"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --scale)                [ "$#" -ge 2 ] || { echo "error: --scale requires value" >&2; exit 2; }; SCALE="$2"; shift 2 ;;
    --out-dir)              [ "$#" -ge 2 ] || { echo "error: --out-dir requires value" >&2; exit 2; }; OUT_DIR="$2"; shift 2 ;;
    --real-pgm-dir)         [ "$#" -ge 2 ] || { echo "error: --real-pgm-dir requires value" >&2; exit 2; }; REAL_PGM_DIR="$2"; shift 2 ;;
    --val-pgm-dir)          [ "$#" -ge 2 ] || { echo "error: --val-pgm-dir requires value" >&2; exit 2; }; VAL_PGM_DIR="$2"; shift 2 ;;
    --allow-mock-smoke)     ALLOW_MOCK="1"; shift ;;
    --allow-same-val-smoke) ALLOW_SAME_VAL_SMOKE="1"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

case "$SCALE" in
  1m)  NUM_SHARDS=10;  STEPS_PER_SHARD=391; STUDENT_SHARDS=5;  STUDENT_STEPS=391 ;;
  10m) NUM_SHARDS=100; STEPS_PER_SHARD=391; STUDENT_SHARDS=50; STUDENT_STEPS=391 ;;
  *)   echo "error: --scale must be 1m or 10m" >&2; exit 2 ;;
esac

if [ -z "$REAL_PGM_DIR" ] && [ "$ALLOW_MOCK" != "1" ]; then
  echo "ERROR: refusing to train on mock/generated primitives. Pass --real-pgm-dir <dir> from render_all_engravers.sh (or --allow-mock-smoke for throughput-only tests)." >&2
  exit 1
fi
if [ -n "$REAL_PGM_DIR" ] && [ -z "$VAL_PGM_DIR" ]; then
  if [ "$ALLOW_SAME_VAL_SMOKE" = "1" ]; then
    VAL_PGM_DIR="$REAL_PGM_DIR"
  else
    echo "ERROR: refusing train/val leakage on identical --real-pgm-dir. Pass a held-out --val-pgm-dir <dir> (or --allow-same-val-smoke for smoke tests)." >&2
    exit 1
  fi
elif [ -n "$REAL_PGM_DIR" ] && [ "$VAL_PGM_DIR" = "$REAL_PGM_DIR" ] && [ "$ALLOW_SAME_VAL_SMOKE" != "1" ]; then
  echo "ERROR: --val-pgm-dir matches --real-pgm-dir (zero-leakage violation). Pass a held-out dir or --allow-same-val-smoke." >&2
  exit 1
fi

SHARD_COUNT=100032  # exact multiple of 32 (3,126/class, ~615 MB per shard)
VAL_COUNT=16384     # disjoint held-out validation shard (512/class)
TOTAL_SHARDS="$((NUM_SHARDS + STUDENT_SHARDS))"

TOOLS="examples/urtext-studio-wasm/omr-tools"
BUILD="$TOOLS/.build"
ACCEL_BUILD="examples/urtext-studio-wasm/omr-train-accelerate/.build"
mkdir -p "$BUILD" "$ACCEL_BUILD" "$OUT_DIR"

echo "=== Building safe-Rust UMC1 packer + Metal/MPS trainer ==="
if [ -n "$REAL_PGM_DIR" ]; then
  rustc --edition 2021 -O -D warnings "$TOOLS/render_real_umc1_crops.rs" -o "$BUILD/render_real_umc1_crops"
else
  rustc -O -D warnings "$TOOLS/gen_umc1_music_crops.rs" -o "$BUILD/gen_umc1_music_crops"
fi
clang -O3 -fobjc-arc -Wall -Wextra -Werror \
  -framework Metal -framework MetalPerformanceShaders -framework Foundation \
  examples/urtext-studio-wasm/omr-train-accelerate/src/t2a_metal_trainer.m \
  -o "$ACCEL_BUILD/t2a_metal_trainer"

pack_shard() {
  P_OUT="$1"
  P_COUNT="$2"
  P_SEED="$3"
  P_PGM_DIR="${4:-$REAL_PGM_DIR}"
  if [ -n "$P_PGM_DIR" ]; then
    "$BUILD/render_real_umc1_crops" --import-pgm-dir "$P_PGM_DIR" --out "$P_OUT" --count "$P_COUNT" --seed "$P_SEED" --artifact-rate 0.85 >/dev/null
  else
    "$BUILD/gen_umc1_music_crops" --out "$P_OUT" --count "$P_COUNT" --seed "$P_SEED" --artifact-rate 0.85 >/dev/null
  fi
}

emit_progress() {
  E_STAGE="$1"
  E_DONE="$2"
  E_STAGE_IDX="$3"
  E_STAGE_TOT="$4"
  E_NOW="$(date +%s)"
  E_ELAP="$((E_NOW - T0))"
  E_PCT="$((E_DONE * 100 / TOTAL_SHARDS))"
  E_ETA=0
  if [ "$E_DONE" -gt 0 ]; then
    E_ETA="$((E_ELAP * (TOTAL_SHARDS - E_DONE) / E_DONE))"
  fi
  echo "PROGRESS stage=$E_STAGE shard=$E_STAGE_IDX/$E_STAGE_TOT total=$E_DONE/$TOTAL_SHARDS pct=${E_PCT}% elapsed_s=${E_ELAP} eta_s=${E_ETA}"
}

VAL_SHARD="$OUT_DIR/val_16k.umc1"
CUR_SHARD="$OUT_DIR/current_shard.umc1"
RUN_LOG="$OUT_DIR/last_trainer.log"
TEACHER_CKPT="$OUT_DIR/teacher_t2a_32c.tch1"
STUDENT_CKPT="$OUT_DIR/student_mpbd_p3.tch1"
EXPORT_PATH="$OUT_DIR/ConvNeXt-Tiny-T2a_music_p3.safetensors"
trap 'rm -f "$CUR_SHARD" "$RUN_LOG"' EXIT INT TERM

AVAIL_MB="$(df -Pm "$OUT_DIR" | awk 'NR==2 {print $4}')"
if [ -n "$AVAIL_MB" ] && [ "$AVAIL_MB" -lt 750 ]; then
  echo "error: need >= 750 MB free in $OUT_DIR (found ${AVAIL_MB} MB)" >&2
  exit 1
fi

T0="$(date +%s)"
echo "=== Building disjoint held-out validation shard (count=$VAL_COUNT seed=999999 source=${REAL_PGM_DIR:-MOCK_SMOKE}) ==="
pack_shard "$VAL_SHARD" "$VAL_COUNT" 999999 "$VAL_PGM_DIR"

echo "=== Stage 1: Teacher ($NUM_SHARDS shards x $SHARD_COUNT = $((NUM_SHARDS * SHARD_COUNT)) unique samples) ==="
s=0
while [ "$s" -lt "$NUM_SHARDS" ]; do
  SEED="$((10000 + s * 7919))"
  emit_progress "teacher_pack" "$s" "$((s+1))" "$NUM_SHARDS"
  pack_shard "$CUR_SHARD" "$SHARD_COUNT" "$SEED"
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
    --data "$CUR_SHARD" $LOAD_ARG $VAL_ARG --save-teacher "$TEACHER_CKPT" > "$RUN_LOG"
  grep -E "METAL_TRAINER_OK|VAL_OK|TEACHER_SAVED|TEACHER_LOADED" "$RUN_LOG"
  grep -q "METAL_TRAINER_OK" "$RUN_LOG" || { echo "ERROR: missing METAL_TRAINER_OK on teacher shard $((s+1))" >&2; exit 1; }
  rm -f "$CUR_SHARD"
  s="$((s + 1))"
  emit_progress "teacher_done" "$s" "$s" "$NUM_SHARDS"
done

echo "=== Stage 2: MPBD P=3 Student ($STUDENT_SHARDS shards x $SHARD_COUNT = $((STUDENT_SHARDS * SHARD_COUNT)) unique samples) ==="
s=0
while [ "$s" -lt "$STUDENT_SHARDS" ]; do
  DONE_TOT="$((NUM_SHARDS + s))"
  SEED="$((500000 + s * 7919))"
  emit_progress "student_pack" "$DONE_TOT" "$((s+1))" "$STUDENT_SHARDS"
  pack_shard "$CUR_SHARD" "$SHARD_COUNT" "$SEED"
  LOAD_PATH="$TEACHER_CKPT"
  RESET_OPT="--reset-opt"
  if [ "$s" -gt 0 ]; then LOAD_PATH="$STUDENT_CKPT"; RESET_OPT=""; fi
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
    --data "$CUR_SHARD" --load-teacher "$LOAD_PATH" $RESET_OPT $VAL_ARG --save-teacher "$STUDENT_CKPT" $EXP_ARG > "$RUN_LOG"
  grep -E "METAL_TRAINER_OK|VAL_OK|MPBD_SAFETENSORS_EXPORT_OK|TEACHER_SAVED" "$RUN_LOG"
  grep -q "METAL_TRAINER_OK" "$RUN_LOG" || { echo "ERROR: missing METAL_TRAINER_OK on student shard $((s+1))" >&2; exit 1; }
  if [ -n "$EXP_ARG" ]; then
    grep -q "MPBD_SAFETENSORS_EXPORT_OK" "$RUN_LOG" || { echo "ERROR: missing MPBD_SAFETENSORS_EXPORT_OK on final student shard" >&2; exit 1; }
  fi
  rm -f "$CUR_SHARD"
  s="$((s + 1))"
  emit_progress "student_done" "$((NUM_SHARDS + s))" "$s" "$STUDENT_SHARDS"
done

T1="$(date +%s)"
[ -f "$OUT_DIR/val_history.log" ] && { echo "=== VAL_HISTORY ==="; tail -n 5 "$OUT_DIR/val_history.log"; }
echo "DISTILL_SCALE_COMPLETE scale=$SCALE source=${REAL_PGM_DIR:-MOCK_SMOKE} elapsed_s=$((T1 - T0)) sha=$(git rev-parse --short HEAD)"
ls -lh "$OUT_DIR"
