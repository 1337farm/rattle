# Dual-Track Plan: `rant` Kernel-First (Track A) + Master Plan (Track B)

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Pinned `BASE_SHA`:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Branch:** `feature/rant-dual-track-wave10`
- **Status:** Audited by 2-agent blind debate (Advocate vs Adversarial Verifier); all stale claims from v1 corrected.

---

## 1. Verified Repository State (`eb3410a9`)

| Asset | Path | Verified Fact | Role |
| :--- | :--- | :--- | :--- |
| Full `antt/` workspace | `antt/Cargo.toml` | `22` dirs in `antt/{crates,kernels}`, `1,086,919` `src/*.rs` lines (`antt-elab` = `634,584`, `antt-tactics` `grind`+`omega` = `36,833`) | Reference oracle + Track B full target |
| `judge` kernel | `antt/kernels/judge/src/` | **`20,663` lines** (`20,183` top-level + `264` `code/lazy.rs` + `216` `raw/tests.rs`), zero `antt-*` deps; **uses `libc` (`raw.rs`) + `num-bigint` (`native.rs:11`) and requires `panic = "unwind"` (`lib.rs:7-8`)** | **Track A** primary kernel target (finished terms only — no lexer/parser/tactics) |
| `rant-oracle` | `rant-oracle/src/*.rs` | **`2,987` lines**, 0 deps, `unsafe_code = "forbid"`, **`20/20` tests pass (`-D warnings`)**; IPC/JSON/replay wrapper taking `VerifierFn = fn(&[u8]) -> bool` (`w2_i01.rs:24`) | Track A/B out-of-process oracle IPC seam |
| `verifier-rust` | `verifier-rust/Cargo.toml` | 0 deps; unused import at `src/wasm_opt/tests.rs:1562` fixed in Wave 10 (`132/137` pass; 5 pre-existing fixture failures) | WASM encoder/optimizer/verifier |
| `tools/rattle-build` | `tools/rattle-build/src/*.rs` | `35`+ pure-`std` modules, 0 deps, **`-D warnings` PASS**; new `diff_oracle.rs` (`3/3` tests) added in Wave 10; `conformance.rs` is static structural checks only; `fixpoint.rs:263` compares **directories** (`verify_fixpoint_dirs`) | Differential harness, CAS, and fixpoint verifier |
| `rattle/port/` | `rattle/port/` | **`849` files** already present (being audited by Track B) | Existing port baseline (do not duplicate greenfield) |
| `docs/ports/` | `docs/ports/` | **`1,084` files** across 7 tracks | Pre-sliced specs for parallel waves |
| Plan CI gate | `scripts/verify_rant_plans.sh` | Exit `0`, `0` bytes stdout/stderr | Quiet-gate check for Track B |

---

## 2. Dual-Track Execution Split (Zero Collisions)

### Track A — Kernel-First Independent Verifier (No Throwaway Tactics)
1. **Wave 10 (Completed in this branch):**
   - Fixed `verifier-rust/src/wasm_opt/tests.rs:1562` unused import (`-D warnings` clean compile).
   - Added pure-`std` differential oracle harness `tools/rattle-build/src/diff_oracle.rs` (`3/3` tests pass, `-D warnings`) comparing `(exit_code, verdict)` and failing closed on negative cases.
2. **Next (Wave 11):**
   - Wire `rant-judge` (building on existing `rattle/port/kernels/judge/` — zero duplicate rewrite) against **finished proof terms exported by `antt-linux-x86_64`** via `diff_oracle.rs`.
   - Implement pure-`std` `BigUint` replacement for `num-bigint` (`native.rs:11`), and explicitly decide whether `rant-judge` retains `panic = "unwind"` or refactors `limit`/`door` to explicit `Result` propagation.
   - Plug the real `rant-judge` check function into `rant-oracle`'s `VerifierFn = fn(&[u8]) -> bool` seam (`w2_i01.rs:24`).

### Track B — Master Plan (`MASTER_PLAN_RANT_SELF_HOSTING.md`, 2,360 Tasks)
1. Audit `rattle/port/` (849 files) against `canonical_tasks.json` to separate real logic from stubs.
2. Remediate doc contradiction: `MASTER_PLAN_RANT_SELF_HOSTING.md:174,179` states `num-bigint` is never in proof kernels, contradicting `antt/Cargo.toml:42-45` (`kernels/judge` explicitly depends on `num-bigint`).
3. Keep `scripts/verify_rant_plans.sh` green (`0` bytes output, exit `0`) and execute `F0 → T0 → ... → T6` gates sequentially as Track A de-risks the `judge` + `rant-oracle` TCB seam.

---

## 3. Standing Rules
- Never re-invent `omega`/`grind` (`36,833` lines) or `antt-elab` (`634,584` lines) as throwaway Stream D code.
- Keep `tools/rattle-build`, `rant-oracle`, and `verifier-rust` zero-external-dep pure `std` and `-D warnings` clean.
- Use `verify_fixpoint_dirs` (directory trees) for Stage 4 / Stage 5 fixpoint checks, keeping `rattle_binary_formally_verified: false` until `KERNEL=both` proofs pass.
