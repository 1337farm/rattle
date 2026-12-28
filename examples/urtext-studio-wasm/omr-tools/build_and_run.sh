#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Compile, unit-test, and run all zero-dependency pure Rust omr-tools binaries.
# Zero Python required.

set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
REPO_ROOT="$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)"
OUT_DIR="${OUT_DIR:-$SCRIPT_DIR/.build}"
mkdir -p "$OUT_DIR"

TOOLS="audit_conformance_guardian render_conformance_html build_holdout_spotcheck triage_review_queue check_conformance_docs generate_lilypond_source generate_abc_source generate_musicxml_source extract_svg_boxes check_oss_interchange_manifest verify_omr64m_spec no_new_python_guard gen_umc1_music_crops emit_engraver_snippets render_real_umc1_crops metal_worker_ipc train_driver check_lp226_ledger check_parity_diff"
for name in $TOOLS; do
  echo "[omr-tools] Testing $name (-D warnings)..."
  rustc --edition 2021 --test -D warnings "$SCRIPT_DIR/${name}.rs" -o "$OUT_DIR/${name}_test"
  "$OUT_DIR/${name}_test"
  echo "[omr-tools] Building $name (-O -D warnings)..."
  rustc --edition 2021 -O -D warnings "$SCRIPT_DIR/${name}.rs" -o "$OUT_DIR/${name}"
done

if [ "${RUN_CHECKS:-1}" = "1" ]; then
  CONF_JSON="$REPO_ROOT/examples/urtext-studio-wasm/omr/OMR_CONFORMANCE.json"
  "$OUT_DIR/audit_conformance_guardian" --conformance-json "$CONF_JSON" --strict-json
  "$OUT_DIR/render_conformance_html" --json "$CONF_JSON" --check
  "$OUT_DIR/check_conformance_docs" --md "$REPO_ROOT/examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.md" --html "$REPO_ROOT/examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.html"
  "$OUT_DIR/generate_lilypond_source" --check-all
  "$OUT_DIR/generate_abc_source" --check-all
  "$OUT_DIR/generate_musicxml_source" --check-all
  "$OUT_DIR/extract_svg_boxes" --self-check
  "$OUT_DIR/check_oss_interchange_manifest" --manifest "$REPO_ROOT/examples/urtext-studio-wasm/web/oss_interchange_manifest.json"
  "$OUT_DIR/verify_omr64m_spec"
  "$OUT_DIR/gen_umc1_music_crops" --self-check
  "$OUT_DIR/metal_worker_ipc"
  "$OUT_DIR/train_driver" --self-test
  "$OUT_DIR/check_lp226_ledger" --web-dir "$REPO_ROOT/examples/urtext-studio-wasm/web"
  "$OUT_DIR/check_parity_diff" --web-dir "$REPO_ROOT/examples/urtext-studio-wasm/web"
  "$OUT_DIR/emit_engraver_snippets" --self-test
  "$OUT_DIR/render_real_umc1_crops" --self-test
  for sh_f in "$SCRIPT_DIR"/run_distill_scale.sh "$SCRIPT_DIR"/render_all_engravers.sh "$SCRIPT_DIR"/run_engravers_smolvm.sh "$SCRIPT_DIR"/mac_git_bridge.sh "$SCRIPT_DIR"/git_update_signal.sh; do
    sh -n "$sh_f"
  done
  if command -v node >/dev/null 2>&1; then
    node --check "$SCRIPT_DIR/render_urtext_crops.mjs"
  fi
  "$OUT_DIR/no_new_python_guard" --root "$REPO_ROOT" --workflows-dir "$REPO_ROOT/.github/workflows"
fi
