#!/usr/bin/env bash
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

set -euo pipefail

# Build & verify pipeline for Rattle's native WebAssembly (wasm32 & wasm64) target.
# Usage:
#   ./scripts/build-wasm-target.sh          # Run AnTT proofs + V8 verifier + Bazel target if available
#   ./scripts/build-wasm-target.sh --serve  # Also start COOP/COEP local server for SharedArrayBuffer

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "==> [1/4] Checking AnTT formal proofs (plugins/wasm-backend/specs)..."
ANTT_BIN="${ANTT_BIN:-$ROOT_DIR/antt/target/release/antt}"
if [ -x "$ANTT_BIN" ]; then
  (
    cd "$ROOT_DIR/plugins/wasm-backend/specs"
    "$ANTT_BIN" check --no-cache src
  )
elif [ -f "$ROOT_DIR/antt/Cargo.toml" ]; then
  echo "    Building antt proof checker from ./antt ..."
  (cd "$ROOT_DIR/antt" && cargo build --release -p antt)
  (
    cd "$ROOT_DIR/plugins/wasm-backend/specs"
    "$ROOT_DIR/antt/target/release/antt" check --no-cache src
  )
else
  echo "    Skipping AnTT check (./antt not present)."
fi

echo "==> [2/4] Running V8 SharedArrayBuffer / Atomics / Memory64 verifier..."
(
  cd "$ROOT_DIR/verifier-rust"
  cargo test --release -- --nocapture
)

if command -v bazel >/dev/null 2>&1 && [ -f "$ROOT_DIR/rattle/MODULE.bazel" -o -f "$ROOT_DIR/rattle/WORKSPACE" ]; then
  echo "==> [3/4] Building Bazel target //compiler/backend/wasm:wasm_backend..."
  (
    cd "$ROOT_DIR/rattle"
    bazel build --define checked=off //compiler/backend/wasm:wasm_backend
    bazel test --define checked=off //compiler/backend/wasm:wasm_backend_unit_test
  )
else
  echo "==> [3/4] Skipping Bazel build (run inside bootstrapped anthropics/rattle checkout with bazel)."
fi

if [[ "${1:-}" == "--serve" ]]; then
  echo "==> [4/4] Starting COOP/COEP local dev server on http://127.0.0.1:8080 ..."
  python3 - << 'PY'
import http.server, socketserver

class CoopCoepHandler(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Resource-Policy", "cross-origin")
        super().end_headers()

socketserver.TCPServer.allow_reuse_address = True
with socketserver.TCPServer(("127.0.0.1", 8080), CoopCoepHandler) as httpd:
    print("Serving with COOP/COEP headers at http://127.0.0.1:8080")
    httpd.serve_forever()
PY
else
  echo "==> [4/4] Done. Pass --serve to launch a COOP/COEP SharedArrayBuffer dev server."
fi
