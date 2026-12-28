#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python smolvm launcher for real multi-engraver rendering using
# `examples/urtext-studio-wasm/omr/Smolfile` (ubuntu:24.04).
# Uses `smolvm machine run --smolfile ... --volume ...` (smolvm 1.45.x CLI).
# Keeps all engravers (verovio, lilypond, musescore3, abcm2ps, chromium, node,
# rasterizers) strictly inside the VM — never installs packages onto macOS.
#
# Usage:
#   sh examples/urtext-studio-wasm/omr-tools/run_engravers_smolvm.sh [--out <shard.umc1>] [--count 100032] [--seed 1337] [--probe-only]

set -eu

REPO_ROOT="$(git rev-parse --show-toplevel)"
SMOLFILE="$REPO_ROOT/examples/urtext-studio-wasm/omr/Smolfile"
OUT_SHARD=""
COUNT="100032"
SEED="1337"
EXTRA_ARGS=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --out) [ "$#" -ge 2 ] || { echo "error: --out requires a value" >&2; exit 2; }; OUT_SHARD="$2"; shift 2 ;;
    --count) [ "$#" -ge 2 ] || { echo "error: --count requires a value" >&2; exit 2; }; COUNT="$2"; shift 2 ;;
    --seed) [ "$#" -ge 2 ] || { echo "error: --seed requires a value" >&2; exit 2; }; SEED="$2"; shift 2 ;;
    --probe-only) EXTRA_ARGS="$EXTRA_ARGS --probe-only"; shift ;;
    --urtext-only) EXTRA_ARGS="$EXTRA_ARGS --urtext-only"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

[ -f "$SMOLFILE" ] || { echo "ERROR: missing Smolfile at $SMOLFILE (run git sparse-checkout add examples/urtext-studio-wasm/omr)" >&2; exit 1; }

if ! command -v smolvm >/dev/null 2>&1; then
  echo "ERROR: smolvm binary not found on PATH. Refusing to install engravers directly on host." >&2
  exit 1
fi

VM_ARGS="--install-missing --count $COUNT --seed $SEED $EXTRA_ARGS"
if [ -n "$OUT_SHARD" ]; then
  VM_ARGS="$VM_ARGS --out $OUT_SHARD"
fi

echo "SMOLVM_LAUNCH smolfile=$SMOLFILE"
exec smolvm machine run --smolfile "$SMOLFILE" --volume "$REPO_ROOT:/workspace" \
  -- sh -lc "cd /workspace && sh examples/urtext-studio-wasm/omr-tools/render_all_engravers.sh $VM_ARGS"
