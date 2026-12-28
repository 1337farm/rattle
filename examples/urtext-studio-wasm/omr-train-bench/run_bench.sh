#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Run side-by-side Burn (wgpu/Metal) vs hand-rolled Apple Accelerate (cblas_sgemm AMX)
# ConvNeXt-Tiny-T2a training-step benchmark on Apple Silicon macOS.
# Zero Python required.

set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
OUT_DIR="$SCRIPT_DIR/.build"
mkdir -p "$OUT_DIR"

echo "[1/2] Building & running hand-rolled raw Apple Accelerate benchmark..."
if [ "$(uname -s)" = "Darwin" ]; then
  rustc --edition 2021 -O -D warnings -l framework=Accelerate \
    "$SCRIPT_DIR/apple-raw-bench/src/main.rs" -o "$OUT_DIR/apple_raw_bench"
  "$OUT_DIR/apple_raw_bench"
else
  echo "  (non-macOS host detected; running --smoke fallback only — run on Apple Silicon for real AMX/Metal numbers)"
  rustc --edition 2021 -O -D warnings \
    "$SCRIPT_DIR/apple-raw-bench/src/main.rs" -o "$OUT_DIR/apple_raw_bench"
  "$OUT_DIR/apple_raw_bench" --smoke
fi

echo "[2/2] Building & running Burn v0.22 benchmark (wgpu/Metal backend)..."
cd "$SCRIPT_DIR/burn-bench"
cargo run --release --features wgpu
