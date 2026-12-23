<!-- SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0 -->
<!-- Attribution & License: https://github.com/1337farm/licensing -->

# Rattle-Dialect (`.rt`) BuildOp & Registry Core

Clean-room `#![dialect(Rust)]` ports of the core BuildOp and Registry v2 logic, ready to compile natively with `rattle` once a prebuilt `rattle` binary is supplied:

- `build_op_core.rt` — `WasmCfFrame` (`br 0` vs `br_if 0` fallthrough soundness aligned with `WorkOp.antt`), iterative Tarjan SCC `analyze_call_graph`, and `fnv1a_hex`.
- `registry_core.rt` — Acyclic pack DAG `topo_resolve` and `classify_bump` (`buildop.diff.v1`).

## Current Build Status

No prebuilt `rattle` compiler binary is present in this environment (bootstrapping from source takes 4–6 hours on 12 cores / 32 GiB RAM). Until one is supplied, run the matching zero-dependency Rust build flow via `verifier-rust/` (`rattle_wasm_opt`).

You can still statically analyze these `.rt` files today:

```bash
./verifier-rust/target/release/rattle_wasm_opt --buildop plugins/wasm-backend/rattle-src --json
```
- `spec_ingest_core.rt`: pure Spec-AST classification, lowercase hex check, FNV-1a step, and JSON depth guard (`#![dialect(Rust)]`).
