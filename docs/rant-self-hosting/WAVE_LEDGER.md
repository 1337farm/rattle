# Rant Self-Hosting Wave Ledger (Complete / Incomplete / Vowed to Complete)

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Base SHA:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Active Branch:** `feature/rant-dual-track-wave10`
- **Standing Invariants:** Pure `std` (zero external crates in `rattle/port/*`, `rant-oracle`, `tools/rattle-build`, `verifier-rust`), `#![forbid(unsafe_code)]`, `RUSTFLAGS="-D warnings"`, zero Python, zero binary blobs in git (plain-text `.rjt2.hex` fixtures), `scripts/verify_rant_plans.sh` exit `0` / `0` bytes.

---

## 1. Completed Waves (Verified & Committed)

| Wave | Commit SHA | Scope Completed | Verified Gates |
| :--- | :--- | :--- | :--- |
| **Wave 10** | `922c8958f` | Audited dual-track plan; added pure-`std` `tools/rattle-build/src/diff_oracle.rs`; fixed unused import in `verifier-rust/src/wasm_opt/tests.rs:1562`; resolved `num-bigint` doc contradiction in `MASTER_PLAN_RANT_SELF_HOSTING.md:174,179`. | `diff_oracle` 3/3, `rant-oracle` 20/20, `verify_rant_plans.sh` exit 0 / 0B |
| **Wave 11** | `6d1e4f49a` | Added pure-`std` `BigUint` (`bigint.rs`) and initial wire verifier (`wire.rs`) in `rattle-judge-kernel`; wired `rattle-judge-kernel` into `rant-oracle`'s `VerifierFn = fn(&[u8]) -> bool` seam (`judge_seam.rs`). | `rattle-judge-kernel` 20/20, `rant-oracle` 21/21, `verify_rant_plans.sh` exit 0 / 0B |
| **Wave 12** | `66286169a` | 2-round dueling red-team hardening: typed **`RJT2`** (mandatory `ty: u32` + `TermNode::Ann` tag 9 + `Door::judge_typed_equal`), η-rule gated on `Some(Val::Pi(..))`, `Val::NeutralOutS`, memoized + metered `audit_term_scope_metered` & `mentions_var`, `LevelId` remapping (`<= MAX_WRITTEN`), `BigUint` bounds, `rant-judge` CLI binary. | `rattle-judge-kernel` 23/23, `rant-oracle` 21/21, `rant-judge` CLI 4/4 |
| **Wave 13** | `a8e3def2a` | Hardened `diff_oracle::classify_verdict` on `exit_code`; fail-closed `run_diff_corpus_checked` & traversal-safe `load_corpus_manifest`; wired `rattle-build diff-oracle` subcommand; added `.hex` loader + 11-case `tests/rjt2_corpus/manifest.tsv`. | `rattle-build` `diff_oracle` 5/5 + `wave25` risk gate 4/4, `diff-oracle` 11/11 |
| **Wave 14** | `e7b87f0ea` | Shipped standalone `rant-oracle` CLI binary (`--verify-file <path>`, bounded `--serve-stdio` JSON-lines loop with flush + replay protection) + `rant-oracle/tests/cli_e2e.rs`. | `rant-oracle` 23/23 (21 unit + 2 CLI E2E), `diff-oracle` 11/11 |
| **Wave 15** | `3494d931f` | Completed bidirectional `TypeChecker` typing for `RecVal`, `Proj`, `Sub`, `InS`, `OutS`; extended `RJT2` codec to tags `10..=15`; expanded corpus to 15 cases. | `rattle-judge-kernel` 24/24, `rant-oracle` 23/23, `diff-oracle` 15/15 |
| **Wave 16** | `9c983bc4e` | Created durable `docs/rant-self-hosting/WAVE_LEDGER.md` and synced `ASAP_COMPILER_PLAN.md`; verified zero Python/binary additions; pushed `6d1e4f49a..9c983bc4e`. | `verify_rant_plans.sh` exit 0 / 0B, `py_added=0`, `bin_added=0` |
| **Wave 17a** | `d7b784024` | Added pure-`std` `native_nat.rs` (`NatOp::{Add,Sub,Mul,Div,Mod,Pow}`, metered `eval_nat_op`, saturating `Nat.sub`, fail-closed div/mod-by-zero & `MAX_BIGUINT_LIMBS`/`MAX_POW_EXP`). | `rattle-judge-kernel` **26/26** (`-D warnings`) |
| **Wave 18** | `165cdc203` | Eliminated all **10/10** hash-stub slices in `rattle/port/kernels/judge/src/` (`w6_i{04,05,06,09,10,13,14,16,17,19}.rs`). | `rattle-judge-kernel` **29/29**, `rant-oracle` **23/23**, `diff-oracle` **15/15** |
| **Wave 17b + 19a** | `a37976046` | Wired `BigNatLit` (tag `16`) and metered `NatBin` (tag `17`) end-to-end across `TermNode`, `Val`, `EvalEngine`, `TypeChecker`, `ConversionEngine`, `audit`, `w6_i04`, `w6_i10`, `w6_i13`, and `wire.rs` + 3 BigNat `.rjt2.hex` fixtures. Added pure-`std` `antt_load.rs` matching `antt/kernels/judge/src/load.rs` (LEB128, `below`, `back`, `bytes`/`text`, guarded `list`, place bitmask). | `rattle-judge-kernel` **32/32**, `rant-oracle` **23/23**, `diff-oracle` **18/18** |
| **Wave 20** | `a635abb07` | Replaced all **8/8** descriptor stubs in `rattle/port/antt-ide` (`LineIndex`, `DiagnosticBag`, `SymbolIndex`, `hover_at`, `complete_prefix`, `encode_semantic_deltas`, `apply_edit`, `IdeCache`). | `rattle-antt-ide` **10/10** (`-D warnings`) |
| **Wave 21** | `c9a34bff7` | Replaced all **17/17** descriptor stubs in `rattle/port/kernels/proved` (height DAG verifier, `SealRegistry`, `AxiomBudget`, FNV-1a proof digest, cert framing, `IdAllocator`, `GiftReplayGuard`, `CommitJournal`, export manifest, `ConeDiff`, `TcbSummary`, work audit, signature check, closure, batch packed verifier, stage barrier, surface audit). | `rattle-proved-kernel` **23/23** (`-D warnings`) |
| **Wave 22** | `b0c73994d` | Replaced all **16/16** `CRATE_SPEC`-only obligation stubs (`w3_i45..w3_i60`) in `rattle/port/antt-appendvec` with executable `AppendVec`, `Published` 128B alignment, `Reader: Clone + Send + Sync`, `AtomicIndex`, and FIPS 180-4 SHA-256 verifiers. | `antt-appendvec` **39/39** (`-D warnings`) |
| **Wave 23** | `a2a2e0e82` | Replaced all **22/22** descriptor stubs (`w5g_i05..w5g_i26`) in `rattle/port/antt-formats` (hex codec, LEB128 decoder, module-name validator, archive diff, envelope parser, `PartIndex` slicer/binary search, cycle detector, Kahn topo sort, FNV-1a, record stream, TSV parser, checksummed envelope, CSR reachability). | `rattle-antt-formats` **27/27** (`-D warnings`) |
| **Waves 24–25** | `9401aea15` | Replaced all **58/58** descriptor stubs (`w5e_i03..w5e_i60`) in `rattle/port/antt-text` with pure-`std` lexer, parser, UTF-8 span, delimiter balance, quoting, and layout utilities. | `rattle-antt-text` **63/63** (`-D warnings`) |
| **Waves 26–27** | `7ae00590d` | Replaced all **57/57** descriptor stubs (`w5i_i04..w5i_i60`) in `rattle/port/antt-refiner` with pure-`std` metavariable, spine, scope, stage, level-constraint, and verdict helpers. | `rattle-antt-refiner` **63/63** (`-D warnings`) |
| **Waves 28–29** | `bf78f1868` | Replaced all **58/58** descriptor stubs (`w5j_i03..w5j_i60`) in `rattle/port/antt-tactics` with pure-`std` `ProofTerm` analysis, de Bruijn shifting/eta/beta checks, and tactic combinators. | `rattle-antt-tactics` **63/63** (`-D warnings`) |
| **Wave 30** | *(this commit)* | Full **21/21** `rattle/port/*` workspace verification (`431/431` tests, `-D warnings`, `#![forbid(unsafe_code)]`, zero external deps) + `rant-oracle` (`23/23`) + `tools/rattle-build` (`128/128`) + `diff-oracle` (`18/18`) + `verify_rant_plans.sh` exit `0` + `py_added=0`, `bin_added=0` + `WAVE_LEDGER.md` sync & `mac-hub` dispatch. | **21/21** port crates (**431/431**), `rant-oracle` **23/23**, `rattle-build` **128/128**, `diff-oracle` **18/18** |

---

## 2. Incomplete Items — Vowed to Complete (All)

| Priority | Wave | Item | Exact Remaining Gap | Completion Gate |
| :--- | :--- | :--- | :--- | :--- |
| **Blocked (external binary)** | **Wave 19b** | **Live `antt-linux-x86_64` ↔ `rant-judge` differential parity** | `antt_load.rs` pure-`std` LEB128/DAG decoder is shipped, but no `antt` / `antt-linux-x86_64` binary exists on this VM (`antt/target` absent). | Run `rattle-build diff-oracle --oracle antt --candidate rant-judge` with `0` mismatches once `antt` binary is available (locally or via `mac-hub`). |
| **Blocked (external fixture)** | **Wave 31** | **`verifier-rust` 5/5 missing external fixture** | `verifier-rust` passes `132/137`; all 5 failures are solely missing external fixture `examples/urtext-studio-wasm/` (`web/urtext_engine.wasm`, `web/index.html`) — **0 `verifier-rust` bugs**. | Supply `examples/urtext-studio-wasm/` or gate those 5 tests on fixture presence (`137/137`). |
| **Next** | **Wave 32+** | **Deepen `rattle/port/` full algorithmic parity & Stage 4/5 `verify_fixpoint_dirs` (`KERNEL=both`)** | All 21/21 crates now compile and test cleanly with **0** empty descriptor/hash stubs; full end-to-end Stage 4/5 self-hosting fixpoint (`KERNEL=both`) remains to be driven once `antt` binary is wired. | Stage 4/5 `verify_fixpoint_dirs` green with `KERNEL=both`. |

---

## 3. Audit Ledger (Current State)
- **Verified Sound (Attempted and Failed to Break):**
  - **21/21 `rattle/port/*` crates pass (`431/431` tests)** under `RUSTFLAGS="-D warnings"`, `#![forbid(unsafe_code)]`, zero external deps; **246/246** prior hash/descriptor/CRATE_SPEC-only stubs across Waves 18 & 20–29 replaced with real pure-`std` implementations + unit tests.
  - All 6 Round 1 Adversarial Verifier soundness & DoS counterexamples + BigNat overflow/saturating-sub/div-zero + records + cubical `Sub` boundary checks are locked by unit tests AND cross-process `18/18` `diff-oracle` fixtures.
  - `rant-oracle` (`23/23`), `tools/rattle-build` (`128/128`, including `wave25` risk gate), `scripts/verify_rant_plans.sh` (exit `0`), `py_added=0`, `bin_added=0`.
- **UNVERIFIED / GAPS:**
  - `18/18` `diff-oracle` is cross-process self-consistency (`rant-judge` vs `rant-oracle`), **not** differential parity against `antt-linux-x86_64` (absent on VM).
  - `verifier-rust` `5/5` failures (`132/137`) are caused solely by missing external fixture `examples/urtext-studio-wasm/`.
  - `mac-hub` formal gate on MacBook for tip SHA (dispatched via flat `/v1/jobs`).
