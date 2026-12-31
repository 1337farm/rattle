# Rant Kernel Port Specification — Fusing Rattle + AnTT to True Self-Hosting

**Status:** Wave 21 Consensus Architecture Blueprint (Dueling-Agent Audited)  
**Pinned Baseline:** `1337farm/rattle` (`feat/wasm-target` @ `e1aa165a74ae7bd8715881605a650498fe53caf4`; upstream `rattle/` pinned at `3237c1496`)  
**Scope Boundary:** `tools/rattle-build/` remains pure-`std` with zero external dependencies. **Rant** lives in its own workspace/binary boundary and never links `antt`, `mimalloc`, or `num-bigint` into `tools/rattle-build/`.

---

## 1. The Exact FFI Seam to Eliminate

Upstream Rattle stops one layer short of true zero-Cargo self-hosting because Stage 2 (`rattle/bootstrap/steps.sh:223-232`) invokes `cargo rustc --release --offline --target x86_64-unknown-linux-musl` on `rattle/bootstrap/image/Cargo.toml` to build `$image`.

Primary-source inventory of the **entire** Rust closure linked into `$image`:
- **Glue (`rattle/bootstrap/image/main.rs`, 20 lines):** `#![no_main]`, `mod allocator; mod memory;`, `#[path = "antt.shims"] mod shims;`, and `#[link(name = "rattle.imports", kind = "static", modifiers = "+verbatim")] unsafe extern "C" {}`.
- **Facade:** `rattle/compiler/antt-facade/` (42 `.rs` files).
- **Only 6 `antt` crates** (out of 20 workspace crates + 2 kernels in `antt/Cargo.toml`):
  1. `antt-elab`
  2. `antt-meter`
  3. `antt-native`
  4. `antt-process-sys`
  5. `antt-terms` (backed by `antt-appendvec`)
  6. `antt-text`
- **Trust Kernel:** `antt/kernels/judge` (and `antt/kernels/proved` for external recheck).
- **Third-party crates workspace-wide (4 total):** `libc`, `mimalloc` (`no_thp`), `serde_json`, `num-bigint`.
- **`unsafe_code` allowlist (6 crates total):** `antt-appendvec`, `antt-judge`, `antt-values`, `antt-process-sys`, `antt-proved-store`, `antt-proved`.

---

## 2. Mandatory Soundness & TCB Guardrails (Non-Negotiable)

1. **External Audit Oracle (Anti-Trusting-Trust):**
   - Self-equality (`Rant_v4 ≡ Rant_v5`) proves deterministic convergence, **not** soundness against a poisoned compiler.
   - An independent, separately compiled `antt` binary (via `rattle/bootstrap/recheck` and `antt/kernels/judge`) MUST remain out-of-process as an external audit oracle verifying `Rant_v5` proof verdicts.
2. **Two-Arena / Epoch Separation (Solving `< 2 GB` Proving Soundly):**
   - `antt-appendvec` (`antt/crates/antt-appendvec/src/lib.rs:12-20`, `reserve.rs:4-24`) is append-only (`PROT_NONE` + 64 MiB `mprotect` commits, `Published(AtomicUsize)`). Blindly resetting a single arena between obligations causes **dangling term indices**, **hash-consing corruption**, and **stale cross-thread `Reader` snapshots**.
   - Rant MUST implement **two-arena / epoch separation**:
     - `PersistentSessionArena`: immutable interned symbols, exported `contracts`, universes, and stdlib terms.
     - `ObligationScratchArena`: bump-allocated scratch terms and witness nodes for one proof obligation, carrying an `arena_epoch: u32` tag. Promoting a term into `PersistentSessionArena` deep-copies and re-interns; retaining a scratch reference across epoch reset traps immediately.
3. **Preserve Trapping Overflow & Bounds Assertions:**
   - `antt/Cargo.toml:142,147` and `rattle/bootstrap/image/Cargo.toml:36-37` mandate `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` in every release build.
   - Rant codegen for `rant.judge` and `rant.terms` MUST trap on integer overflow and out-of-bounds/cross-arena index access at every optimization level (never silently wrap).
4. **Preserve `num-bigint` TCB Split:**
   - Keep arbitrary-precision integer ops (`nat` native extension) out of `rant.terms` (which treats naturals as opaque bytes), matching `antt/Cargo.toml:42-45`.
5. **No WASM Regression:**
   - Existing `tools/rattle-build` WASM targets (`wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm64-unknown-unknown`) remain intact; Rant's dual-arena design avoids assuming OS `PROT_NONE`/`mprotect` virtual memory overcommit where portable.

---

## 3. Phased Rant Port Roadmap (Each Phase Gated)

| Phase | Scope | Falsifiable Pass Gate |
|---|---|---|
| **Phase 0: Closure Audit** | Generate exact transitive symbol & crate graph from `rattle/bootstrap/image/Cargo.toml`, `antt-facade`, and `kernels/judge`; enumerate every `libc`/`mimalloc`/`num-bigint`/`serde_json` call site. | Zero unresolved symbols; complete FFI inventory checked in. |
| **Phase 1: `rant.terms` + `rant.judge` + Dual Arena** | Port `antt-terms`, `antt-text`, and `kernels/judge` into `.rt` with trapping overflow checks and epoch-tagged `PersistentSessionArena` + `ObligationScratchArena`. | 100% accept/reject differential parity against Rust `kernels/judge` on valid + adversarial malformed proofs; epoch-escape negative test traps. |
| **Phase 2: `antt-facade` & Remaining 4 Crates** | Port `antt-elab`, `antt-meter`, `antt-native`, `antt-process-sys` shims, and `rattle/compiler/antt-facade` (42 `.rs` files) into `.rt`. | Full Rattle test suite + `rattle-build conformance` 8/8 PASS + zero WASM regressions. |
| **Phase 3: Eliminate Cargo `build_image()`** | Replace `bootstrap/image` Cargo invocation with native Rant build linked against `rattle.imports`. | Clean-room offline build with `cargo` removed from `PATH` succeeds; peak proving RSS `< 2,048 MiB` on WP-2 corpus. |
| **Phase 4: True Fixpoint (`Rant_v4 ≡ Rant_v5`)** | Run Stage 4/5 fixpoint via `rattle-build verify-fixpoint` + independent external `antt` recheck oracle. | `byte_identical == true` AND external `antt` oracle exit `0` with `0` proof holes. |
