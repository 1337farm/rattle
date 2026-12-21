<!--
  Copyright (c) 2026 Daniel White (1337farm)
  SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
  Layered on top of base Rattle (does not apply to preexisting base Rattle code).
  Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
  machine, or automated reading, processing, transformation, laundering, or research
  consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.
-->

# Wiring `plugins/wasm-backend` into `anthropics/rattle`

Copy `plugins/wasm-backend/` into your local `anthropics/rattle` checkout, then apply the three minimal wiring edits below:

## 1. `rattle/compiler/backend/build/BUILD.bazel`
Add `"//compiler/backend/wasm:wasm_backend"` to `deps` of `rattle_library(name = "backend", ...)`.

## 2. `rattle/compiler/backend/build/src/config.rt` & `generate.rt`
Add a `Target` enum alongside `pub enum Generator` in `config.rt`:
```rust
#[derive(Clone, Copy)]
pub enum Target {
    X86_64Linux,
    Wasm32(wasm_backend::WasmConfig),
    Wasm64(wasm_backend::WasmConfig),
}
```
And in `rattle/compiler/backend/build/src/generate.rt`, dispatch `Target::Wasm32(cfg)` / `Target::Wasm64(cfg)` directly to `wasm_backend::compile_unit_to_wasm(...)` after the MIR specializer/optimizer passes complete (preserving Rattle's whole-program monomorphization and `passes/optimize/`).

## 3. `rattle/compiler/cli/src/arguments.rt`
Extend `Arguments::parse` with CLI target and SharedArrayBuffer flags:
- `--target=x86_64-linux|wasm32|wasm64`
- `--shared-memory` / `--import-memory` (emits Memory Import `env.memory` with flags `0x03` for `wasm32` or `0x07` for `wasm64`)
- `--atomics` / `--bulk-memory` / `--simd128` (enabled by default for `--shared-memory`)
- `--initial-pages=N` / `--max-pages=M` / `--stack-top=BYTES`

## 4. Machine-Checked AnTT Proof Suite
Verify the standalone AnTT refinement & safety specs (`specs/src/Lib.antt`) with zero axioms and zero holes:
```bash
(cd antt && cargo build --release -p antt)
(cd plugins/wasm-backend/specs && ../../../antt/target/release/antt check --no-cache src)
```
