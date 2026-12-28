#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python smolvm launcher for real multi-engraver rendering using
# `examples/urtext-studio-wasm/omr/Smolfile` (ubuntu:24.04).
# Keeps all engravers (verovio, lilypond, musescore, abcm2ps, chromium, node,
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
    --out) OUT_SHARD="$2"; shift 2 ;;
    --count) COUNT="$2"; shift 2 ;;
    --seed) SEED="$2"; shift 2 ;;
    --probe-only) EXTRA_ARGS="$EXTRA_ARGS --probe-only"; shift ;;
    --urtext-only) EXTRA_ARGS="$EXTRA_ARGS --urtext-only"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

[ -f "$SMOLFILE" ] || { echo "ERROR: missing Smolfile at $SMOLFILE" >&2; exit 1; }

if ! command -v smolvm >/dev/null 2>&1; then
  echo "ERROR: smolvm binary not found on PATH. Refusing to install engravers directly on host." >&2
  exit 1
fi

VM_ARGS="--install-missing --count $COUNT --seed $SEED $EXTRA_ARGS"
if [ -n "$OUT_SHARD" ]; then
  VM_ARGS="$VM_ARGS --out $OUT_SHARD"
fi

echo "SMOLVM_LAUNCH smolfile=$SMOLFILE"
exec smolvm run --smolfile "$SMOLFILE" --mount "$REPO_ROOT:/workspace" --workdir /workspace \
  -- sh -lc "sh examples/urtext-studio-wasm/omr-tools/render_all_engravers.sh $VM_ARGS"
