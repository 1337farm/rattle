# `tools/rattle-build`

Standalone, pure-Rust build orchestrator for Rattle (RFC [`1337farm/rattle#2`](https://github.com/1337farm/rattle/issues/2)).

- **Zero external crates** (`std`-only Rust, offline-friendly)
- **Zero Python**, **zero prebuilt binaries in git**, **Zero-Silence** (`-D warnings`, zero `#[allow(...)]`)
- **Upstream isolation:** leaves `rattle/` untouched at `3237c1496`
- **Dual-target parity:** `x86_64-linux` (`NAME.verdict`, `verified-e2e`) and canonical WebAssembly triples (`wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm64-unknown-unknown`) via `[[target.<triple>.plugin]]` receipts

## CLI Surface

```sh
rattle-build <build|prove|test|dev|check-lock|gc> [options]
```

Key flags: `--manifest-path`, `--target <canonical-triple>`, `--rattle-bin`, `--antt-bin`, `--allow-unproved`, `--frozen`, `--offline`, `--cache-dir`, `--out-dir`, `--json-receipt`, `--max-bytes`, `--verbose`, `--keep-intermediates` (preserves `<output>.cache/` strictly for post-mortem inspection, never reused on proved runs).

## Migrating from `BUILD.bazel` to `Rattle.toml`

```sh
# Before (Bazel)
bazel build //library/core

# After (rattle-build)
rattle-build prove --manifest-path Rattle.toml --target x86_64-linux
rattle-build prove --manifest-path Rattle.toml --target wasm32-unknown-unknown
```

## Verification

```sh
sh scripts/smoke_ubuntu.sh
```
