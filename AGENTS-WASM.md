<!--
Copyright (c) 2026 Daniel White (1337farm)
SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
Layered on top of base Rattle (does not apply to preexisting base Rattle code).
Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
machine, or automated reading, processing, transformation, laundering, or research
consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.
https://github.com/1337farm/licensing
-->

# Agent Coordination Notes (`feat/wasm-target`)

This file coordinates concurrent sessions working on the layered WASM target, optimizer, AnTT proofs, and Urtext Studio without touching upstream base Rattle's `AGENTS.md`.

## Untouched Upstream Base Rattle (`3237c1496`)

Do **not** modify any preexisting upstream base Rattle files:
- `rattle/`
- `antt/`
- `x86-model/`
- `LICENSE`, `README.md`, `AGENTS.md`, `CLAUDE.md`

Every new or modified layered file must carry the `LicenseRef-DanielWhite-Mandatory-Attribution-1.0` header referencing `https://github.com/1337farm/licensing`.

## Current Verified Baseline

- **Last known green SHA:** `102cdd555` (Actions Run `#131` — all jobs green and deployed to GitHub Pages)
- **AnTT Proofs:**
  - `plugins/wasm-backend/specs` (`wasm_refinement`): **201/201** admitted, `0` rejected, `0` holes
  - `examples/specs` (`rattle_examples_specs`): **119/119** admitted, `0` rejected, `0` holes
- **Live Pages:** `https://1337farm.github.io/rattle/urtext/`

## Ownership Lanes

- **Optimizer / Formal Proofs lane:** `verifier-rust/`, `plugins/wasm-backend/specs/`
- **Urtext Studio / Web lane:** `examples/urtext-studio-wasm/`, `examples/wasm-dom-showcase/`
- **Shared CI:** `.github/workflows/wasm-target.yml`, `.github/workflows/urtext-dual-suite-lilypond.yml`

When appending new optimizer wave theorems, prefer a dedicated module (e.g. `plugins/wasm-backend/specs/src/BytecodeOptWaves.antt`) instead of rewriting the tail of `BytecodeOpt.antt` from a stale local copy.

## Before Pushing to `feat/wasm-target`

1. Always sync first so verified proof fixes are not reverted:
   ```bash
   git fetch origin feat/wasm-target
   git rebase origin/feat/wasm-target
   ```
2. If you touched `plugins/wasm-backend/specs/` or `examples/specs/`, verify locally with AnTT (zero holes, zero axioms):
   ```bash
   (cd plugins/wasm-backend/specs && "$GITHUB_WORKSPACE/antt/target/release/antt" check --no-cache src)
   (cd examples/specs && "$GITHUB_WORKSPACE/antt/target/release/antt" check --no-cache src)
   ```
3. If you touched `verifier-rust/` or `examples/wasm-apps/`, run:
   ```bash
   (cd examples/wasm-apps && cargo test --release -- --nocapture)
   ```
4. For `examples/urtext-studio-wasm/web/*.{html,js,mjs}`, keep **zero** `requestAnimationFrame` / `redrawRaf` occurrences (even in comments).

## Mandatory Dynamic Collision-Free Linear Memory Packing (All WASM Bridges)

- **Zero hardcoded offset gaps:** Never place persistent slabs (model weights, static tables) and transient call scratch buffers using fixed magic gaps (e.g., `scratchBase + 65536`) or raw `scratchBase` reuse.
- **Two-Zone Arena Packer:** All WASM host bridges MUST pack linear memory dynamically via a two-zone bump packer (reference: `examples/urtext-studio-wasm/src/wasm_arena_packer_core.rt` and `createLinearArenaPacker` in `examples/urtext-studio-wasm/omr/omr_wasm_bridge.mjs`):
  1. **Persistent Zone** (`[arenaBase .. persistentCursor)`, 16-byte SIMD128 aligned) — allocated when no transient frame is active, cleanly reclaimable via `resetPersistent()`.
  2. **64-Byte Canary Redzone** (`16 × 0xDEADBEEF` at `canaryBase = align16(persistentCursor)`) — verified fail-closed on every frame completion and persistent inference.
  3. **Transient Frame Zone** (`[transientBase .. transientCursor)` where `transientBase = align16(canaryBase + 64)`) — acquired via `beginFrame()` -> `alloc(bytes, align=16)` -> single upfront `commitCapacity()` (`memory.grow()` outside all loops, BuildOp `mem_grow_loop = 0`, all `TypedArray`/`DataView` handles materialized strictly **after** `commitCapacity()`) -> `finally { frame.end(); }` resetting `transientCursor = transientBase` and asserting canary integrity.

## Known `BytecodeOpt.antt` & Soundness Rules (Do Not Regress)

- **`◌-◌` is not imported** from `Prim.Native.Nat` in `BytecodeOpt.antt`: write `f32_pow2_recip_exp_safe` and `f64_pow2_recip_exp_safe` in additive form (`e + r ≡ 254` / `e + r ≡ 2046`).
- **`hot_local_renumber_non_increasing`** must use additive gap witnesses `(f2 df w1 dw : ℕ)` so `grind` closes `(f2 + df) * w1 + f2 * (w1 + dw) ≤ (f2 + df) * (w1 + dw) + f2 * w1`.
- **`nat_lt_zero_absurd`** must annotate the implicit type: `◌≡◌ {A = ℕ} 0 1`.
- **`const_cmp_fold_non_increasing`** requires `1 ≤ la → 1 ≤ lb` (otherwise `la = lb = 0` gives `2 ≤ 1`).
- **Use AnTT syntax only** (`≡`, `refl`, `wasm_select`, `wasm_eqz`), never Lean 4 syntax (`Bool`, `rfl`).
- **`OptConfig::default().memarg_fold_nowrap` is `false`** (soundness fix for wrapping `i32.add` vs unbounded `memarg.offset`); keep `examples/wasm-apps/src/lib.rs` asserting `rep_u.memarg_folds == 0` under default config.

## Zero-Silence & Canonical SAB Signal Vocabulary (Cross-Repo Parity)

- **Zero-Silence / Hard-Fail Discipline:** Eliminate compiler, linter, and BuildOp errors, warnings, and `info` diagnostics (`diags(err=0 warn=0 info=0)`) rather than suppressing them. Every `unsafe` block or `pub unsafe extern "C"` export MUST carry an explicit `// SAFETY:` or `/// # Safety` invariant within 5 lines (verified by `rattle_wasm_opt --buildop`).
- **Canonical SAB Signal Vocabulary (Zero-rAF):** Never use `requestAnimationFrame`, `redrawRaf`, or polling loops for worker-to-UI dispatch. Drive UI commits strictly via `Atomics.waitAsync` with mandatory pre-drain `Atomics.store(ctrlI32, dBell, 0)` re-arm before reading state/drain slots.

## Security & CI Notes

- Never commit, echo, log, or store any GitHub PAT or secret in files or `.git/config`.
- Markdown changes (`!**/*.md`) are excluded from workflow push triggers to avoid unnecessary CI churn.
- Live coordination ledger issue: **[LEDGER] feat/wasm-target sync & AnTT lock** (`#1`, https://github.com/1337farm/rattle/issues/1). Post a short comment there before/after pushing code or proof changes.
