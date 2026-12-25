<!-- SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0 -->
<!-- Attribution & License: https://github.com/1337farm/licensing -->

# BuildOp Agent Extension Guide (`rattle.build_op.v2`)

This guide defines how any developer or LLM agent extends `rattle_wasm_opt --buildop` to cover a **new language, compiler backend, JIT runtime, or platform specification** while preserving the repository's hard invariants:

- **Zero external crates** in `verifier-rust/Cargo.toml` (`[dependencies]` stays empty).
- **100% clean-room original Rust + AnTT** (zero Python runtime dependency for WorkOp/BuildOp tooling).
- **Base Rattle untouched** (`rattle/`, `antt/`, `x86-model/`, `LICENSE`, `README.md`, `AGENTS.md`, `CLAUDE.md`).
- **Mandatory license header** on every new/modified layered file:
  `LicenseRef-DanielWhite-Mandatory-Attribution-1.0` (`https://github.com/1337farm/licensing`).
- **Zero `.unwrap()`** in `verifier-rust/src/wasm_opt/*.rs`.

## 1. Two-Sided Architecture

Rather than building heavy, monolithic AST parsers for every language, BuildOp separates **Spec Facts** from **Code Frontends** over one shared analysis core:

1. **Spec Side (Offline / Spec-Level ASTs):**
   Parse authoritative machine-readable spec files into compact Rust `const` tables (no runtime network calls):
   - **W3C / WHATWG vs. Chromium-only APIs:** Blink WebIDL (`third_party/blink/renderer/**/*.idl`) extended attributes (`[Exposed=...]`, `[CEReactions]`, `[AllowShared]`, `[Transferable]`, `[Measure]`) + `third_party/blink/public/mojom/use_counter/metrics/web_feature.mojom` + `webdx_feature.mojom`.
   - **CSS Layout / Paint / Compositor Costs:** `third_party/blink/renderer/core/css/css_properties.json5`.
   - **CDP Multi-Target & V8 Internals:** `browser_protocol.pdl` + `js_protocol.pdl` (`Target.setAutoAttach`, `Profiler`, `HeapProfiler`, `LayerTree.snapshotCommandLog`).
   - **Binary ABI Specs (`RSAB`, `WorkOp`, `BrowserWorkOp`, `PlatformWorkOp`):** Keep exact byte sizes aligned with `plugins/wasm-backend/specs/src/{WorkOp.antt, SabLayout.antt}`.

2. **Code Side (Thin Clean-Room Frontends):**
   Every frontend lowers into the shared `BuildOpReport` and reuses `analyze_call_graph(&adj)` (iterative Tarjan SCC + condensed DAG depth):
   - **`.wasm`:** Structured CFG opcode decoder (`build_op.rs`) — separates unconditional `br 0` (`0x0C`) from conditional `br_if 0` (`0x0D`) fallthrough, `br_table` (`0x0E`), `return` (`0x0F`), `unreachable` (`0x00`), tail calls (`0x12`/`0x13`), EH (`0x08`/`0x0A`), and GC allocs (`0xFB`).
   - **`.js`/`.mjs`/`.cjs`/`.ts`/`.tsx`/`.html`:** State-machine lexer masking (`mask_non_code_keep_newlines(..., true)`) + JS/TS call graph + Chrome-only/Node sync I/O spec facts (`build_op_ext.rs`).
   - **`.rs` (Rust) & `.rt` (Rattle):** Brace-language lexer masking + `unsafe`, `.unwrap()`/`.expect()`/`panic!()`, unbounded `loop {}`, recursion SCCs, loop allocations, `.await` in loops, and Rattle `requires`/`ensures` contract counts (`build_op_ext.rs`).
   - **`.py` (Python):** Indentation-aware frontend detecting `def`/`async def`, recursion SCCs, unbounded `while True:`, `eval`/`exec`, and blocking calls in loops (`build_op_ext.rs`).
   - **`.wgsl`/`.glsl`:** Unbounded loop and non-uniform barrier divergence checks (`build_op.rs`).

## 2. Adding a New Language, JIT, or Runtime Frontend

To add coverage for a new target (e.g., LuaJIT, Zig, C/C++, Swift, WebGPU IR, or a custom bytecode VM):

1. **Create or extend a frontend function** in `verifier-rust/src/wasm_opt/build_op_ext.rs`:
   ```rust
   pub fn analyze_<lang>_build_op(src: &str, label: &str, report: &mut BuildOpReport)
   ```
2. **Mask non-code first:** Always strip comments and string/template/regex literals while preserving `\n` before scanning for tokens, API symbols, or control-flow keywords.
3. **Reuse `analyze_call_graph(&adj)`:**
   - Extract callables into a `Vec` indexed `0..n`.
   - Omit *guaranteed tail calls* (e.g., WASM `return_call` / `return_call_indirect`) from the stack-growing adjacency list; count them separately.
   - Emit `<LANG>_DIRECT_RECURSION` for `cg.direct_self_loops` and `<LANG>_MUTUAL_RECURSION` for `cg.mutual_sccs`.
4. **Classify unbounded loops conservatively (zero false positives):**
   - Flag a loop as `<LANG>_UNBOUNDED_LOOP` (`Error`) **only** when there is an unconditional back-edge / always-true condition AND zero reachable outward exits (`break`, `return`, conditional fallthrough `br_if 0`, `throw`, or `unreachable`).
5. **Emit actionable baseline remediation facts:**
   Every `BuildOpDiagnostic` must contain:
   - `code`: stable `UPPER_SNAKE_CASE` identifier
   - `severity`: `Error` | `Warn` | `Info`
   - `target`: `file::symbol` (or `file#script[idx]::symbol`)
   - `measured`: exact numeric/boolean fact (e.g., `scc_size=2 members=[a, b]`)
   - `remediation`: concrete change a developer or LLM agent can execute immediately
6. **Wire the extension** in `visit_build_op` (`verifier-rust/src/wasm_opt/build_op.rs`).
7. **Add AnTT proof obligations** in `plugins/wasm-backend/specs/src/WorkOp.antt` (or a new module exported from `Lib.antt`) for any new control-flow rule, ABI invariant, or aggregation bound.
8. **Verify all three gates before committing:**
   ```bash
   (cd verifier-rust && cargo test)
   (cd plugins/wasm-backend/specs && /path/to/antt check --no-cache src)
   ./verifier-rust/target/release/rattle_wasm_opt --buildop <project-dir> --json
   ```

## 3. JSON Output Contract (`rattle.build_op.v2`)

Run `rattle_wasm_opt --buildop <dir> --json` to consume structured findings directly in CI or LLM agent loops. All `rattle.build_op.v1` summary keys remain intact; v2 adds:
- `wasm_tail_calls`, `wasm_gc_alloc_in_loops`
- `chrome_only_apis`, `node_sync_io`
- `rust_files`, `rust_funcs`, `rust_direct_recursion`, `rust_mutual_recursion_sccs`, `rust_unbounded_loops`, `rust_unsafe_blocks`, `rust_panic_calls`, `rust_alloc_in_loops`, `rust_await_in_loops`
- `rattle_files`, `rattle_funcs`, `rattle_direct_recursion`, `rattle_mutual_recursion_sccs`, `rattle_unbounded_loops`, `rattle_unsafe_blocks`, `rattle_contracts`
- `python_files`, `python_funcs`, `python_direct_recursion`, `python_mutual_recursion_sccs`, `python_unbounded_loops`, `python_dynamic_eval`

## 4. WASM Host Linear-Memory Arena Packing Invariants

All WASM host bridges scanned by `--buildop` MUST enforce collision-free dynamic linear-memory packing (reference core: `examples/urtext-studio-wasm/src/wasm_arena_packer_core.rt`):
- **Zero hardcoded offset gaps:** Never separate persistent slabs (model weights, static LUTs) from transient call buffers with fixed constants (e.g., `scratchBase + 65536`).
- **Mathematically disjoint zones + redzone:** Partition linear memory past `__heap_base` into `PersistentZone` (`[arenaBase .. persistentCursor)`, 16-byte SIMD128 aligned) + **64-byte `0xDEADBEEF` canary redzone** + `TransientFrameZone` (`[align16(canaryBase + 64) .. transientCursor)`).
- **Single upfront `memory.grow()` (`mem_grow_loop = 0`):** Declare all transient buffers inside `beginFrame()`, perform at most one upfront `commitCapacity()` growth check outside all loops, materialize all `TypedArray`/`DataView` handles strictly **after** `commitCapacity()` (eliminating detached-buffer hazards), and reset `transientCursor = transientBase` + verify the 64-byte canary in `finally { frame.end(); }`.
