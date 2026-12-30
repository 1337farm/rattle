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

# Optional (or mandatory when STRICT_LINTS=1) rustfmt and clippy gates
STRICT_LINTS="${STRICT_LINTS:-0}"
if cargo fmt --version >/dev/null 2>&1; then
    cargo fmt --manifest-path "$CRATE_DIR/Cargo.toml" -- --check
elif [ "$STRICT_LINTS" = "1" ]; then
    echo "error: STRICT_LINTS=1 but rustfmt is not installed" >&2
    exit 1
else
    echo "warn: rustfmt not installed in this container; skipping cargo fmt --check" >&2
fi

if cargo clippy --version >/dev/null 2>&1; then
    cargo clippy --manifest-path "$CRATE_DIR/Cargo.toml" --all-targets --offline --locked -- -D warnings
elif [ "$STRICT_LINTS" = "1" ]; then
    echo "error: STRICT_LINTS=1 but clippy is not installed" >&2
    exit 1
else
    echo "warn: clippy not installed in this container; skipping cargo clippy" >&2
fi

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
