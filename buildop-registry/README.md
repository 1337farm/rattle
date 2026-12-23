<!-- SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0 -->
<!-- Attribution & License: https://github.com/1337farm/licensing -->

# BuildOp Registry (`buildop-registry/`)

Shared, versioned, zero-dependency context cache of BuildOp facts, rules, lifecycle states, and remediation playbooks for languages, runtimes/JITs, and cross-cutting contracts.

## WARNING FOR LLM AGENTS (Context Cost Rule)

- **Do NOT read all packs, diffs, fixtures, or ledgers into context.** Doing so wastes tokens and degrades reasoning quality.
- **Always load the pre-built artifact** for your project profile in `dist/<profile>.spec.json` (and check `INDEX.json` first if you don't know which profile applies).
- **Need a snapshot/version other than `latest`/`main`?** Do **not** commit historical dumps. Run the builder locally to materialize the exact snapshot you need:
  ```bash
  ./verifier-rust/target/release/rattle_wasm_opt --registry-build buildop-registry --profile <profile> --out /tmp/<profile>.spec.json
  ```

## Directory Layout

- `INDEX.json` — Generated 1-line-per-pack catalog (`id`, `axis`, `version`, `hash`, `approx_tokens`).
- `dist/*.spec.json` — Committed pre-built profile specs (single-file fast context cache).
- `upstream/sources.lock.json` — Pinned upstream spec references (provenance only).
- `schema/` — Declarative contracts for packs, facts, rules, and profiles.
- `packs/languages/` — Host-agnostic language packs (`wasm`, `ecmascript`, `typescript`, `rust`, `rattle`, `python`, `shaders`).
- `packs/runtimes/` — Engine/JIT/host packs (`chromium/blink`, `chromium/cdp`, `chromium/nonstandard`, `chromium/v8`, `cpython`, `nodejs`, `webgpu-dawn` — 18 packs, 54 facts, 22 rules total).
- `packs/contracts/` — Cross-language invariants (`zero-raf`, `rsab-v1`, `workop-abi`, `zero-dep`).
- `profiles/` — Project compositions pinned deterministically left-to-right.

## Commands (Pure Rust, Zero External Deps)

```bash
./verifier-rust/target/release/rattle_wasm_opt --registry-check buildop-registry
./verifier-rust/target/release/rattle_wasm_opt --registry-build buildop-registry
./verifier-rust/target/release/rattle_wasm_opt --registry-diff <old.spec.json> <new.spec.json>
```
