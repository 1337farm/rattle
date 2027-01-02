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
| **Wave 15** | `3494d931f599c03be359a51f6c03b0fdf9d4cb05` | Completed bidirectional `TypeChecker` typing for `RecVal`, `Proj`, `Sub`, `InS` (with `face_top` boundary equality check), `OutS`; extended `RJT2` codec to tags `10..=15` (100% of `TermNode` variants); expanded corpus to 15 cases (`rec_proj`, `sub_ins_outs`, `rec_dup_label`, `sub_boundary_mismatch`). | `rattle-judge-kernel` 24/24, `rant-oracle` 23/23, `rattle-build diff-oracle` **18/18** |
| **Wave 16** | `9c983bc4e0403d1149a5929db43959915c9ecb9b` | Created durable `docs/rant-self-hosting/WAVE_LEDGER.md` and synced `docs/rant-self-hosting/ASAP_COMPILER_PLAN.md`; verified zero Python/binary additions; pushed `6d1e4f49a..9c983bc4e` to `origin/feature/rant-dual-track-wave10`. | `verify_rant_plans.sh` exit 0 / 0B, `py_files_added=0`, `binary_files_added=0` |
| **Wave 17a** | `d7b7840240277830a1b0476dd471d9868a98d2a7` | Added pure-`std` `rattle/port/kernels/judge/src/native_nat.rs` (`NatOp::{Add,Sub,Mul,Div,Mod,Pow}`, metered `eval_nat_op`, `biguint_to_u64`, saturating `Nat.sub`, fail-closed div/mod-by-zero & `MAX_BIGUINT_LIMBS`/`MAX_POW_EXP`) and exported in `lib.rs`. | `rattle-judge-kernel` **26/26** (`-D warnings`) |
| **Wave 18** | `165cdc203f9e2d2e423610eca3f047d75743ce8f` | **Eliminated all 10/10 hash-stub slices** in `rattle/port/kernels/judge/src/`: Batch 1 (`w6_i14` `globals`, `w6_i16` `held`, `w6_i09` `cube`, `w6_i04` `close`, `w6_i10` `data`) + Batch 2 (`w6_i13` `force`, `w6_i05` `code`, `w6_i06` `code/lazy`, `w6_i17` `kan`, `w6_i19` `lib`). Zero hash stubs remain. | `rattle-judge-kernel` **29/29**, `rant-oracle` **23/23**, `diff-oracle` **18/18**, `verify_rant_plans.sh` exit 0 / 0B |
| **Wave 17b + 19a** | *(this commit)* | Wired `BigNatLit` (tag `16`) and metered `NatBin` (tag `17`) into `TermNode`, `Val`, `EvalEngine`, `TypeChecker`, `ConversionEngine`, `audit_term_scope_metered`, `w6_i04`, `w6_i10`, `w6_i13`, and `wire.rs`; added 3 plain-text BigNat fixtures (`big_nat_add_overflow`, `big_nat_sat_sub`, `big_nat_div_zero_reject`). Added pure-`std` `antt_load.rs` matching `antt/kernels/judge/src/load.rs` (unsigned LEB128, `below(n)`, `back(i)`, `bytes`/`text`, guarded `list`, place bitmask). | `rattle-judge-kernel` **32/32**, `rant-oracle` **23/23**, `diff-oracle` **18/18**, `verify_rant_plans.sh` exit 0 / 0B |

---

## 2. Incomplete Items — Vowed to Complete (All)

Every remaining gap between the current hardened pure-`std` `rattle-judge-kernel` + `rant-oracle` + `rattle-build diff-oracle` pipeline and full self-hosted `rant` parity is tracked below and vowed for completion in sequential dueling waves:

| Priority | Wave | Item | Exact Remaining Gap | Completion Gate |
| :--- | :--- | :--- | :--- | :--- |
| **Next** | **Wave 19** | **Real `antt-linux-x86_64` ↔ `rant-judge` differential parity** | **Triage complete:** no `antt` / `antt-linux-x86_64` binary exists on this VM (`antt/target` absent). `antt/kernels/judge/src/load.rs:21-118` uses unsigned LEB128 (`uint()`/`long()`, `rank()` `u128`), `below(n)`, backward relative DAG index `back(i)`, length-prefixed `bytes()`/`text()`, `list(one)`, and syntactic place bitmask (`T=1,K=2,D=4,N=8,R=16,PHI=32,S=64,STATED=53,LISTED=1<<31`; spec: `antt/docs/kernel/raw-terms.md`). | Build pure-`std` `antt` raw-term loader/bridge matching `load.rs` + run `rattle-build diff-oracle --oracle antt --candidate rant-judge` once `antt` binary is available (locally or via `mac-hub`). |
| **Next** | **Wave 20** | **Track B `rattle/port/` stub elimination & `F0 → T6` Master Plan gates** | `rattle/port/` (`21` crates, `849` files) still contains `CRATE_SPEC` / forwarding / descriptor stubs outside `kernels/judge`. **`verifier-rust` triage complete (`132/137` pass):** 5/5 failures are solely missing external fixture `examples/urtext-studio-wasm/` (`web/urtext_engine.wasm` and `web/index.html`) — **0 `verifier-rust` bugs**. | Eliminate remaining stubs crate-by-crate per `canonical_tasks.json`, preserve `verify_rant_plans.sh` exit `0` / `0`B, and drive Stage 4 / Stage 5 `verify_fixpoint_dirs` to `KERNEL=both`. |

---

## 3. Audit Ledger (Current State)
- **Verified Sound (Attempted and Failed to Break):**
  - All 6 Round 1 Adversarial Verifier soundness & DoS counterexamples (`App(1,2)`, `(λx. 1 x) == 1`, `Type(LevelId(u32::MAX))`, 41-node DAG blowup, `OutS` stripping, `classify_verdict` exit-code inversion) are locked by unit tests AND cross-process `18/18` `diff-oracle` corpus fixtures.
  - Record duplicate labels and cubical `Sub(..., face_top=true, boundary)` mismatches fail closed in `TypeChecker`.
  - All **10/10** `w6_i*.rs` hash stubs in `rattle/port/kernels/judge/src/` are replaced with real pure-`std` modules (`29/29` unit tests green under `-D warnings`, `#![forbid(unsafe_code)]`).
  - `tools/rattle-build` passes its own `crate_has_zero_critical_and_zero_high_risk_files` gate.
  - Zero binary files committed (`tests/rjt2_corpus/` is 100% plain-text `.rjt2.hex` + `manifest.tsv`).
- **UNVERIFIED / GAPS:**
  - `18/18` `diff-oracle` run is cross-process self-consistency (`rant-judge` vs `rant-oracle`), NOT differential parity against `antt-linux-x86_64` (binary absent on VM).
  - `native_nat.rs` / `BigUint` not yet wired into `TermNode`/`Val`/`EvalEngine` or `RJT3` (Wave 17b).
  - `verifier-rust` `5/5` failures (`132/137`) are caused solely by missing external fixture `examples/urtext-studio-wasm/` (`web/urtext_engine.wasm`, `web/index.html`).
