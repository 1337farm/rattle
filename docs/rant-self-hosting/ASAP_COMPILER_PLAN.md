# Dual-Track Plan: `rant` Kernel-First (Track A) + Master Plan (Track B)

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Pinned `BASE_SHA`:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Branch:** `feature/rant-dual-track-wave10`
- **Live Ledger:** `docs/rant-self-hosting/WAVE_LEDGER.md` (tracks Complete / Incomplete / Vowed to Complete across every wave).

---

## 1. Verified Repository State (Post-Wave 15)

| Asset | Path | Verified Fact | Role |
| :--- | :--- | :--- | :--- |
| Full `antt/` workspace | `antt/Cargo.toml` | `22` dirs in `antt/{crates,kernels}`, `1,086,919` `src/*.rs` lines (`antt-elab` = `634,584`, `antt-tactics` `grind`+`omega` = `36,833`) | Reference oracle + Track B full target |
| `rattle-judge-kernel` + `rant-judge` bin | `rattle/port/kernels/judge/` | Pure `std`, 0 external deps, `#![forbid(unsafe_code)]`, **`24/24` tests pass (`-D warnings`)**; typed `RJT2` codec covering 100% of `TermNode` variants (tags `0..=15`), metered DAG-memoized scope audit, `BigUint` bounds, and `rant-judge` CLI binary (`0`/`1`/`2` exit contract). 10 `w6_i*.rs` slices remain hash stubs vs `antt/kernels/judge` (`20,663`L). | **Track A** standalone kernel verifier |
| `rant-oracle` + `rant-oracle` bin | `rant-oracle/` | Pure `std`, depends only on local path crate `rattle-judge-kernel`, `unsafe_code = "forbid"`, **`23/23` tests pass (`-D warnings`)**; wired to `rattle-judge-kernel::verify_wire_bytes` via `judge_seam.rs`; standalone CLI binary (`--verify-file`, bounded `--serve-stdio` with replay protection). | Track A/B out-of-process oracle IPC seam |
| `tools/rattle-build` | `tools/rattle-build/` | Pure `std`, 0 external deps, `-D warnings` clean, **0 HIGH/CRITICAL risk files**; exposes `rattle-build diff-oracle` subcommand with strict exit-code `classify_verdict`, fail-closed empty-corpus check, and `15/15` plain-text `.rjt2.hex` corpus (`tests/rjt2_corpus/manifest.tsv`). | Differential harness, CAS, and fixpoint verifier |
| `verifier-rust` | `verifier-rust/Cargo.toml` | 0 deps; unused import at `src/wasm_opt/tests.rs:1562` fixed in Wave 10 (`132/137` pass; 5 pre-existing fixture failures) | WASM encoder/optimizer/verifier |
| `rattle/port/` | `rattle/port/` | `21` standalone pure-`std` crates (`849+` files) | Existing port baseline (do not duplicate greenfield) |
| Plan CI gate | `scripts/verify_rant_plans.sh` | Exit `0`, `0` bytes stdout/stderr | Quiet-gate check for Track B |

---

## 2. Dual-Track Execution Status

### Track A — Kernel-First Independent Verifier (Zero Throwaway Tactics)
- **Completed (Waves 10–15):**
  - Wave 10 (`922c8958`): `diff_oracle.rs`, `verifier-rust` `-D warnings` fix, `MASTER_PLAN` `num-bigint` fix.
  - Wave 11 (`6d1e4f49`): pure-`std` `BigUint` + initial `wire.rs` + `rant-oracle` `judge_seam.rs`.
  - Wave 12 (`66286169`): 2-round red-team hardening (`RJT2` typed judgment, `TermNode::Ann`, η-rule Pi gate, `Val::NeutralOutS`, metered DAG-memoized scope audit, `LevelId` remapping, `BigUint` DoS caps, `rant-judge` CLI binary).
  - Wave 13 (`a8e3def2`): `rattle-build diff-oracle` subcommand, strict exit-code `classify_verdict`, fail-closed `load_corpus_manifest`, 11 plain-text `.rjt2.hex` fixtures.
  - Wave 14 (`e7b87f0e`): `rant-oracle` CLI binary (`--verify-file`, `--serve-stdio` replay protection) + `11/11` cross-process parity.
  - Wave 15 (`3494d931`): full `TermNode` typing (`RecVal`/`Proj`/`Sub`/`InS`/`OutS`) + `RJT2` tags `10..=15` + `15/15` cross-process parity. *(Note: `rant-judge` vs `rant-oracle` is cross-process self-consistency, not yet differential parity against `antt-linux-x86_64`.)*
- **Next Vowed Waves (Waves 17–19):**
  - Wave 17: Wire `BigUint` literals + native `Nat` arithmetic into `EvalEngine` & wire codec.
  - Wave 18: Replace the 10 hash-stub `w6_i*.rs` slices (`close`, `code`, `code/lazy`, `cube`, `data`, `force`, `globals`, `held`, `kan`, `lib`) in `rattle/port/kernels/judge`.
  - Wave 19: Export finished proof terms from `antt-linux-x86_64` and run real `rattle-build diff-oracle --oracle antt --candidate rant-judge`.

### Track B — Master Plan (`MASTER_PLAN_RANT_SELF_HOSTING.md`, 2,360 Tasks)
- Keep `scripts/verify_rant_plans.sh` green (`0` bytes output, exit `0`), eliminate stubs across `rattle/port/` crates per `canonical_tasks.json`, and execute `F0 → T0 → ... → T6` gates sequentially.

---

## 3. Standing Rules
- Never re-invent `omega`/`grind` (`36,833` lines) or `antt-elab` (`634,584` lines) as throwaway Stream D code.
- Keep `tools/rattle-build`, `rant-oracle`, `verifier-rust`, and `rattle/port/*` zero-external-dep pure `std`, `-D warnings` clean, zero Python, and zero binaries in git.
- Use `verify_fixpoint_dirs` (directory trees) for Stage 4 / Stage 5 fixpoint checks, keeping `rattle_binary_formally_verified: false` until `KERNEL=both` proofs pass.
