#!/bin/sh
# POSIX /bin/sh smoke test script for bare `ubuntu:24.04` containers
# (zero Python, zero `git`, explicit `rustc`/`cargo` probe).
set -eu

if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
    echo "error: rustc/cargo not found. Install Rust via https://rustup.rs before running." >&2
    exit 1
fi

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
CRATE_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

echo "rustc: $(rustc --version)"
echo "cargo: $(cargo --version)"

# Zero-Silence (-D warnings) build + full unit/integration test suite (offline)
RUSTFLAGS="-D warnings" cargo test --manifest-path "$CRATE_DIR/Cargo.toml" --offline --locked

# Verify zero #[allow(...)] suppressions and zero Python files in crate
if grep -rnE '#!?\[allow\(' "$CRATE_DIR/src" "$CRATE_DIR/tests" >/dev/null 2>&1; then
    echo "error: forbidden warning suppression directive detected" >&2
    exit 1
fi

if find "$CRATE_DIR" -name '*.py' | grep -q .; then
    echo "error: forbidden Python file detected" >&2
    exit 1
fi

echo "ok: rattle-build Zero-Silence smoke check passed"
