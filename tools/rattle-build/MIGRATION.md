# Migrating from Bazel (`BUILD.bazel` / `MODULE.bazel`) to `rattle-build` (`Rattle.toml`)

`rattle-build` is a standalone, pure-Rust (`std`-only, zero external crate dependencies, zero Python) build and proof orchestrator for Rattle crates and workspaces on `x86_64-linux` and WebAssembly (`wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm64-unknown-unknown`) targets.

## 1. Quick Start: Converting `BUILD.bazel`

Use the built-in pure-Rust migrator to convert a `BUILD.bazel` target (`rattle_library`, `rattle_binary`, or `antt_library`) into a starter `Rattle.toml`:

```sh
rattle-build migrate-bazel path/to/BUILD.bazel > path/to/Rattle.toml
```

### Rule Mapping

| Bazel Rule | `Rattle.toml` `[package].kind` | Notes |
|---|---|---|
| `rattle_library(...)` | `kind = "lib"` | `uses_core`, `sliced`, `large`, `const_eval`, `needs_type_depth`, and `unproved_modules` are placed under `[build]`. |
| `rattle_binary(...)` | `kind = "bin"` | Same `[build]` attributes; proved binaries require a linked theorem before `verdict`. |
| `antt_library(...)` | `kind = "antt-only"` | Checked directly with `antt`; emits `<crate>.logic_hashes`. |

## 2. Multi-Crate Workspaces (`MODULE.bazel` → Root `Rattle.toml`)

Replace root `MODULE.bazel` workspace wiring with a root `Rattle.toml`:

```toml
[workspace]
members = ["crates/core_math", "crates/app"]
```

Workspace commands run across the full topological DAG under a shared `ResourceBudget`:

```sh
# Generate and pin Rattle.lock across all workspace members
rattle-build init-lock --manifest-path Rattle.toml --pin-toolchain

# Verify lockfile integrity (toolchain + all member source trees)
rattle-build check-lock --manifest-path Rattle.toml

# Prove all workspace members with frozen lockfile
rattle-build prove --manifest-path Rattle.toml --frozen --jobs 4
```

## 3. Target Triples & WebAssembly Configuration

Bare `wasm` is forbidden; always specify a canonical triple:
- `x86_64-linux` (Tier 1 native proved target)
- `wasm32-unknown-unknown` (freestanding 32-bit WebAssembly; `supports_syscalls = false`)
- `wasm32-wasip1` (WASI Preview 1; `supports_syscalls = true`)
- `wasm64-unknown-unknown` (64-bit WebAssembly; `has_64bit_pointers = true`)

OS-coupled stdlib crates (`os`, `access`, `heap`, `std`) are rejected fail-closed on all `wasm*` targets. OS-independent crates (`core`, `global`, `arena`, `bump`, `alloc`) are eligible for `wasm*`.

### Configuring a WebAssembly Backend Plugin

```toml
[[target."wasm32-unknown-unknown".plugin]]
executable = "/path/to/rattle-wasm-backend"
strip_custom = true
preserve_custom_sections = ["rattle_sab_layout"]
```

When `strip_custom = true` or `rattle_sab_layout` is listed in `preserve_custom_sections`, `rattle-build` parses the emitted `.wasm` binary to verify that custom section `id = 0` named `rattle_sab_layout` is present.

## 4. `Rattle.lock` Policy & Toolchain Pinning

- `Rattle.lock` pins release-artifact SHA-256 digests (`rattle_bin_sha256`, optional `antt_bin_sha256`) and per-package source-tree SHA-256 digests.
- `driver_bin_sha256` is **never** permitted in `Rattle.lock` (the orchestrator binary is hashed dynamically into CAS keys, not locked in source control).
- On Linux, static `musl`-linked `antt-linux-x86_64` binaries in `$RATTLE_RELEASE_CACHE` are preferred over dynamic glibc builds and verified against `.sha256` sidecars and ELF64 headers (`PT_INTERP` rejected).

## 5. Soundness & Policy Defaults

- `rattle-build prove` and `rattle-build dev` reject `--allow-unproved` fail-closed.
- `unproved_modules` taint propagates transitively across workspace dependencies.
- `rattle-build dev` runs in trial mode and never writes into the authoritative CAS (`rattle-cas-v1`).
- Use `rattle-build gc --max-bytes <bytes>` to prune LRU cache entries safely under advisory file locks.
