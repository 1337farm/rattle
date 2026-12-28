#!/usr/bin/env sh
# Stage Urtext Studio + OMR Tooling & Conformance HTML reports into _site/
# Used by Netlify (netlify.toml) and compatible with GitHub Pages (_site/ layout).
set -eu

SITE_DIR="${1:-_site}"
mkdir -p "$SITE_DIR/urtext/omr"

# Verify OMR conformance HTML report is fresh via pure-Rust render_conformance_html
RENDER_HTML_BIN="${RENDER_HTML_BIN:-/tmp/render_conformance_html}"
if [ -x "$RENDER_HTML_BIN" ]; then
  "$RENDER_HTML_BIN" --check
elif command -v rustc >/dev/null 2>&1 && [ -f examples/urtext-studio-wasm/omr-tools/render_conformance_html.rs ]; then
  rustc --edition 2021 -O -D warnings examples/urtext-studio-wasm/omr-tools/render_conformance_html.rs -o "$RENDER_HTML_BIN"
  "$RENDER_HTML_BIN" --check
else
  echo "ERROR: render_conformance_html binary/rustc unavailable for freshness check" >&2
  exit 1
fi

# Stage OMR Tooling & Conformance HTML reports
cp examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.html "$SITE_DIR/urtext/omr/tooling.html"
cp examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.html "$SITE_DIR/urtext/omr/index.html"
cp examples/urtext-studio-wasm/omr/OMR_CONFORMANCE.html "$SITE_DIR/urtext/omr/conformance.html"

# Stage Urtext Studio web app assets when present
if [ -f examples/urtext-studio-wasm/web/index.html ]; then
  cp examples/urtext-studio-wasm/web/index.html "$SITE_DIR/urtext/index.html"
  cp examples/urtext-studio-wasm/web/urtext_engine.wasm "$SITE_DIR/urtext/urtext_engine.wasm"
  cp examples/urtext-studio-wasm/web/urtext_wasm_bridge.mjs "$SITE_DIR/urtext/urtext_wasm_bridge.mjs"
  cp examples/urtext-studio-wasm/web/urtext_worker.mjs "$SITE_DIR/urtext/urtext_worker.mjs"
  cp examples/urtext-studio-wasm/web/urtext_io.js "$SITE_DIR/urtext/urtext_io.js"
  cp examples/urtext-studio-wasm/web/urtext_synth_plugin.js "$SITE_DIR/urtext/urtext_synth_plugin.js"
  cp examples/urtext-studio-wasm/web/mic_worklet.js "$SITE_DIR/urtext/mic_worklet.js"
  cp examples/urtext-studio-wasm/web/coi-serviceworker.js "$SITE_DIR/urtext/coi-serviceworker.js"
  cp examples/urtext-studio-wasm/omr/omr_worker_rsab.mjs "$SITE_DIR/urtext/omr_worker_rsab.mjs"
  if [ ! -f plugins/wasm-backend/runtime/arena_packer.mjs ]; then
    echo "ERROR: plugins/wasm-backend/runtime/arena_packer.mjs missing (required by omr_wasm_bridge.mjs)" >&2
    exit 1
  fi
  cp plugins/wasm-backend/runtime/arena_packer.mjs "$SITE_DIR/urtext/arena_packer.mjs"
  sed 's|\.\./\.\./\.\./plugins/wasm-backend/runtime/arena_packer\.mjs|./arena_packer.mjs|g' \
    examples/urtext-studio-wasm/omr/omr_wasm_bridge.mjs > "$SITE_DIR/urtext/omr_wasm_bridge.mjs"
  if [ -f /tmp/omr_engine.wasm ]; then
    cp /tmp/omr_engine.wasm "$SITE_DIR/urtext/omr_engine.wasm"
  elif command -v rustc >/dev/null 2>&1 && [ -f examples/urtext-studio-wasm/omr-wasm/build.sh ]; then
    OUT_DIR="$(cd "$SITE_DIR/urtext" && pwd)" sh examples/urtext-studio-wasm/omr-wasm/build.sh
  fi
fi

# Stage showcase index if present, else route root index to OMR tooling status
if [ -f examples/wasm-dom-showcase/web/index.html ]; then
  cp examples/wasm-dom-showcase/web/index.html "$SITE_DIR/index.html"
  cp examples/wasm-dom-showcase/web/rattle_dom_showcase.wasm "$SITE_DIR/rattle_dom_showcase.wasm"
  cp plugins/wasm-backend/runtime/dom_runtime.mjs "$SITE_DIR/dom_runtime.mjs"
  cp examples/wasm-dom-showcase/web/webgpu_boids.mjs "$SITE_DIR/webgpu_boids.mjs"
  cp examples/wasm-dom-showcase/web/coi-serviceworker.js "$SITE_DIR/coi-serviceworker.js"
else
  cp examples/urtext-studio-wasm/omr/CONFORMANCE_GENERATORS.html "$SITE_DIR/index.html"
fi

echo "Staged OMR tooling & conformance reports into $SITE_DIR/urtext/omr/"
