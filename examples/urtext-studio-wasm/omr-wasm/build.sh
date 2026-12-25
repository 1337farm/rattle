#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="${OUT_DIR:-/tmp}"
WASM_OUT="${OUT_DIR}/omr_engine.wasm"
TEST_BIN="${OUT_DIR}/omr_wasm_tests"

echo "[omr-wasm] Running host unit tests (-D warnings)..."
rustc --edition 2021 -D warnings --test "${HERE}/src/lib.rs" -o "${TEST_BIN}"
"${TEST_BIN}"

echo "[omr-wasm] Building #![no_std] wasm32-unknown-unknown +simd128..."
rustc --edition 2021 -D warnings \
  --crate-name omr_wasm --crate-type cdylib \
  --target wasm32-unknown-unknown \
  -C opt-level=3 -C lto=fat -C codegen-units=1 -C panic=abort \
  -C target-feature=+simd128 -C strip=symbols \
  "${HERE}/src/lib.rs" -o "${WASM_OUT}"

BYTES="$(wc -c < "${WASM_OUT}")"
echo "[omr-wasm] Built ${WASM_OUT} (${BYTES} bytes)"
