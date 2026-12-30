# `rattle-build`

Standalone pure-Rust build and proof orchestrator for Rattle (RFC `1337farm/rattle#2`), with **zero Bazel**, **zero Python**, **zero external crate dependencies** (`std` only), and **Zero-Silence** defaults (`-D warnings`, zero `#[allow(...)]`).

## Subcommands

```sh
rattle-build build         [--manifest-path Rattle.toml] [--target <triple>] [--frozen] [--offline] [--allow-unproved] [--jobs <n>] [--max-mem-mb <n>]
rattle-build prove         [--manifest-path Rattle.toml] [--target <triple>] [--frozen] [--offline] [--jobs <n>] [--max-mem-mb <n>]
rattle-build test          [--manifest-path Rattle.toml]
rattle-build dev           [--manifest-path Rattle.toml]
rattle-build init-lock     [--manifest-path Rattle.toml] [--pin-toolchain]
rattle-build check-lock    [--manifest-path Rattle.toml]
rattle-build gc            [--cache-dir .rattle-cache] [--max-bytes <n>]
rattle-build migrate-bazel <path/to/BUILD.bazel>
```

Canonical targets: `x86_64-linux`, `wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm64-unknown-unknown`.

## Key Soundness & Portability Rules

- Upstream `rattle/` stays untouched at `3237c1496bb7566637d2bacf51c67d8c984d4e56`.
- `Rattle.lock` never pins `driver_bin_sha256`; `rattle_bin_sha256` and `antt_bin_sha256` are optional release-artifact pins (`--pin-toolchain`).
- Real-directory staging (`follow_links(false)`): symlinks in `antt/lib` or `antt/third_party` fail fast.
- `<output>.cache/` is wiped unconditionally before every proved step (including retries).
- WASM plugins with `strip_custom = true` must preserve `"rattle_sab_layout"`, and cannot claim `verified-e2e` without a checked Wasm refinement theorem.
- Optional fork hooks (`contract-list`, `prove/recipe.json` `--recipe`) are capability-probed via `probe_fork_hooks()` without breaking upstream `3237c1496`.

## Verification

```sh
RUSTFLAGS="-D warnings" cargo test --offline
sh scripts/smoke_ubuntu.sh
```
