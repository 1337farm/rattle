# Rant Self-Hosting Wave Ledger (Complete / Incomplete / Vowed to Complete)

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Base SHA:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Active Branch:** `feature/rant-dual-track-wave10`
- **Standing Invariants:** Pure `std` (zero external crates in `rattle/port/*`, `rant-oracle`, `tools/rattle-build`, `verifier-rust`), `#![forbid(unsafe_code)]`, `RUSTFLAGS="-D warnings"`, zero Python, zero binary blobs in git (plain-text `.rjt2.hex` fixtures), `scripts/verify_rant_plans.sh` exit `0` / `0` bytes.

---

## 1. Completed Waves (Verified & Committed)

| Wave | Commit SHA | Scope Completed | Verified Gates |
| :--- | :--- | :--- | :--- |
| **Wave 10** | `922c8958f1f8cff62bb06a9c5bf41361a3299478` | Audited dual-track plan; added pure-`std` `tools/rattle-build/src/diff_oracle.rs`; fixed unused import in `verifier-rust/src/wasm_opt/tests.rs:1562`; resolved `num-bigint` doc contradiction in `MASTER_PLAN_RANT_SELF_HOSTING.md:174,179`. | `diff_oracle` 3/3, `rant-oracle` 20/20, `verify_rant_plans.sh` exit 0 / 0B |
| **Wave 11** | `6d1e4f49a11ef6281032445fed86ac9c6043248a` | Added pure-`std` `BigUint` (`bigint.rs`) and initial wire verifier (`wire.rs`) in `rattle-judge-kernel`; wired `rattle-judge-kernel` into `rant-oracle`'s `VerifierFn = fn(&[u8]) -> bool` seam (`judge_seam.rs`). | `rattle-judge-kernel` 20/20, `rant-oracle` 21/21, `verify_rant_plans.sh` exit 0 / 0B |
| **Wave 12** | `66286169afbd63e54178c53d9561ed0b3b909435` | 2-round dueling red-team hardening: upgraded wire format to typed **`RJT2`** (mandatory `ty: u32` root + `TermNode::Ann` tag 9 + `Door::judge_typed_equal`), gated η-rule on `Some(Val::Pi(..))`, added `Val::NeutralOutS`, memoized + metered `audit_term_scope_metered` (killing 41-node $2^{41}$ DAG DoS) & `mentions_var`, remapped `LevelId` via `levels.nat` (`<= MAX_WRITTEN`), bounded `BigUint` (`MAX_DEC_DIGITS`, `MAX_BIGUINT_LIMBS`, `MAX_POW_EXP`), shipped `rant-judge` CLI binary. | `rattle-judge-kernel` 23/23, `rant-oracle` 21/21, `rant-judge` CLI 4/4, `verify_rant_plans.sh` exit 0 / 0B |
| **Wave 13** | `a8e3def2aa7c15d4891bb87e6af063cb92efe11f` | Hardened `diff_oracle::classify_verdict` strictly on `exit_code`; added fail-closed `run_diff_corpus_checked` and traversal-safe `load_corpus_manifest`; wired `rattle-build diff-oracle` subcommand (`main.rs` kept below HIGH risk threshold); added `.hex` plain-text fixture loader + 11-case `tests/rjt2_corpus/manifest.tsv`. | `rattle-build` `diff_oracle` 5/5 + `wave25` risk gate 4/4, `diff-oracle` 11/11 + negative `false` rc=1 |
| **Wave 14** | `e7b87f0ea4a000fa8b3c3701348b0e706776b453` | Shipped standalone `rant-oracle` CLI binary (`--verify-file <path>`, bounded `--serve-stdio` JSON-lines loop with flush + replay protection); added `rant-oracle/tests/cli_e2e.rs`. | `rant-oracle` 23/23 (21 unit + 2 CLI E2E), `rattle-build diff-oracle` (`rant-judge` vs `rant-oracle --verify-file`) **11/11** |
| **Wave 15** | `3494d931f599c03be359a51f6c03b0fdf9d4cb05` | Completed bidirectional `TypeChecker` typing for `RecVal`, `Proj`, `Sub`, `InS` (with `face_top` boundary equality check), `OutS`; extended `RJT2` codec to tags `10..=15` (100% of `TermNode` variants); expanded corpus to 15 cases (`rec_proj`, `sub_ins_outs`, `rec_dup_label`, `sub_boundary_mismatch`). | `rattle-judge-kernel` 24/24, `rant-oracle` 23/23, `rattle-build diff-oracle` **15/15** |

---

## 2. Incomplete Items — Vowed to Complete (All)

Every remaining gap between the current hardened pure-`std` `rattle-judge-kernel` (`2,600+` lines) + `rant-oracle` + `rattle-build diff-oracle` pipeline and full self-hosted `rant` parity is tracked below and vowed for completion in sequential dueling waves:

| Priority | Wave | Item | Exact Remaining Gap | Completion Gate |
| :--- | :--- | :--- | :--- | :--- |
| **Next** | **Wave 17** | **Native `BigUint` arithmetic in `EvalEngine` + `RJT3`** | `bigint.rs` (`BigUint`) is tested standalone but `TermNode::NatLit(u64)` / `Val::NatLit(u64)` still cap at `u64` and `EvalEngine` has no native `Nat.{add,sub,mul,div,mod,pow}` reduction rules. | Wire `BigUint` literals + native `Nat` ops into `TermNode`/`Val`/`EvalEngine` with metered bounds and `RJT3` (or `RJT2` tagged extension) + corpus cases `> u64::MAX`. |
| **Next** | **Wave 18** | **Replace the 10 hash-stub slices in `rattle/port/kernels/judge/src/`** | `w6_i{04,05,06,09,10,13,14,16,17,19}.rs` are still 22-line `WordsHasher` stubs (`antt/kernels/judge/src/` equivalents = `5,819`L: `close`, `code`, `code/lazy`, `cube`, `data`, `force`, `globals`, `held`, `kan`, `lib`). | Replace stubs slice-by-slice with real pure-`std` implementations (`globals`, `data`, `cube`, `kan`, `force`, `close`, `held`, `code` bytecode VM), keeping `-D warnings` and zero unsafe. |
| **Next** | **Wave 19** | **Real `antt-linux-x86_64` ↔ `rant-judge` differential parity** | Current `15/15` corpus compares `rant-judge` vs `rant-oracle` (self-consistency over shared `rattle-judge-kernel`). No finished-term exporter from `antt` to `RJT2`/`RJT3` exists yet. | Export finished proof terms from `antt-linux-x86_64` and run `rattle-build diff-oracle --oracle antt --candidate rant-judge` with `0` mismatches across positive + negative proofs. |
| **Next** | **Wave 20** | **Track B `rattle/port/` stub elimination & `F0 → T6` Master Plan gates** | `rattle/port/` (`21` crates, `849` files) still contains `CRATE_SPEC` / forwarding / descriptor stubs in `antt-appendvec`, `antt-terms`, `kernels/proved`, and downstream crates; `verifier-rust` has 5 pre-existing fixture failures (`132/137`). | Eliminate stubs crate-by-crate per `canonical_tasks.json`, preserve `verify_rant_plans.sh` exit `0` / `0`B, and drive Stage 4 / Stage 5 `verify_fixpoint_dirs` to `KERNEL=both`. |

---

## 3. Audit Ledger (Current State)
- **Verified Sound (Attempted and Failed to Break):**
  - All 6 Round 1 Adversarial Verifier soundness & DoS counterexamples (`App(1,2)`, `(λx. 1 x) == 1`, `Type(LevelId(u32::MAX))`, 41-node DAG blowup, `OutS` stripping, `classify_verdict` exit-code inversion) are now locked by unit tests AND cross-process `15/15` `diff-oracle` corpus fixtures.
  - Record duplicate labels and cubical `Sub(..., face_top=true, boundary)` mismatches fail closed in `TypeChecker`.
  - `tools/rattle-build` passes its own `crate_has_zero_critical_and_zero_high_risk_files` gate.
  - Zero binary files committed (`tests/rjt2_corpus/` is 100% plain-text `.rjt2.hex` + `manifest.tsv`).
- **UNVERIFIED / GAPS:**
  - `15/15` `diff-oracle` run is cross-process self-consistency (`rant-judge` vs `rant-oracle`), NOT differential parity against `antt-linux-x86_64`.
  - 10 `w6_i*.rs` slices in `rattle/port/kernels/judge` remain hash stubs.
  - 5 pre-existing `verifier-rust` fixture failures remain untouched.
