# Rant Self-Hosting Wave Ledger & Feature To-Do Matrix

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Base SHA:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Active Branch:** `feature/rant-dual-track-wave10`
- **Standing Invariants:** Pure `std` (zero external crates in `rattle/port/*`, `rantc`, `rant-oracle`, `tools/rattle-build`, `verifier-rust`), `#![forbid(unsafe_code)]`, `RUSTFLAGS="-D warnings"`, zero Python (`py_added=0`), zero binary blobs committed in git (`bin_added=0`), `scripts/verify_rant_plans.sh` exit `0` / `0` bytes.

---

## 1. Line-by-Line Feature To-Do Matrix (Implemented / Verified / Validated / Pure Rant Ready / Binary)

| # | Feature | Implemented | Verified | Validated | Pure Rant Ready | Binary Compiled | Status | Progress |
| :-: | :--- | :-: | :-: | :-: | :-: | :-: | :--- | :--- |
| 1 | Pure-`std` `BigUint` + metered `native_nat` (`Add/Sub/Mul/Div/Mod/Pow`) | Yes | Yes (`32/32`) | Yes (`18/18` diff-oracle) | Partial (Rust port; `.rt` bigint next) | Yes (`rant-judge`) | In Progress | `[████████░░] 80%` |
| 2 | Typed `RJT2` wire codec (tags `0..=17`) + `BigNatLit` + `NatBin` | Yes | Yes (`32/32`) | Yes (`18/18` fixtures) | Yes (`rant/compiler/rant_oracle.rt`) | Yes (`rant_oracle_rt` + `rant-judge`) | **Done** | `[██████████] 100%` |
| 3 | `rattle-judge-kernel` (`Door`, `EvalEngine`, `TypeChecker`, `ConversionEngine`, `antt_load.rs`) | Yes | Yes (`32/32`) | Yes (`18/18` diff-oracle) | Partial (structural verifier in `.rt`; full NbE in `.rt` next) | Yes (`rant-judge`) | In Progress | `[████████░░] 80%` |
| 4 | `rattle-proved-kernel` (height DAG, `SealRegistry`, `AxiomBudget`, FNV-1a, closure, barrier) | Yes (`17/17` stubs replaced) | Yes (`23/23`) | Yes (wired into `rantc`) | Partial (FNV-1a in `.rt`; full DAG in `.rt` next) | Yes (linked in `rantc`) | In Progress | `[████████░░] 80%` |
| 5 | `rant-oracle` CLI + stdio JSON-lines daemon | Yes | Yes (`23/23`) | Yes (`18/18` diff-oracle) | Yes (`rant/compiler/rant_oracle.rt`) | Yes (`rant-oracle` + `rant_oracle_rt`) | **Done** | `[██████████] 100%` |
| 6 | `rattle-build` orchestrator + `diff-oracle` + safe `process_group(0)` | Yes | Yes (`128/128` Linux+macOS) | Yes (`wave25` risk gate) | Partial (`rant/compiler/rant_build.rt` receipt CLI) | Yes (`rattle-build` + `rant_build_rt`) | In Progress | `[████████░░] 80%` |
| 7 | `rattle/port/antt-appendvec` (`AppendVec`, 128B `Published`, `AtomicIndex`, SHA-256) | Yes (`16/16` stubs replaced) | Yes (`39/39`) | Yes (Linux+macOS) | Not yet (`.rt` port planned) | Yes (lib crate) | In Progress | `[███████░░░] 70%` |
| 8 | `rattle/port/antt-formats` (hex, LEB128, `PartIndex`, Kahn topo, CSR, envelopes) | Yes (`22/22` stubs replaced) | Yes (`27/27`) | Yes (Linux+macOS) | Not yet (`.rt` port planned) | Yes (lib crate) | In Progress | `[███████░░░] 70%` |
| 9 | `rattle/port/antt-text` (lexer, parser, UTF-8 span, delimiters, layout) | Yes (`58/58` stubs replaced) | Yes (`63/63`) | Yes (Linux+macOS) | Yes (lexer/parser in `rantc.rt`) | Yes (`stage3_rantc`) | **Done** | `[██████████] 100%` |
| 10 | `rattle/port/antt-refiner` (metavars, spine, scope, stage, level constraints) | Yes (`57/57` stubs replaced) | Yes (`63/63`) | Yes (Linux+macOS) | Not yet (`.rt` port planned) | Yes (lib crate) | In Progress | `[███████░░░] 70%` |
| 11 | `rattle/port/antt-tactics` (`ProofTerm`, de Bruijn shift/eta/beta, combinators) | Yes (`58/58` stubs replaced) | Yes (`63/63`) | Yes (Linux+macOS) | Not yet (`.rt` port planned) | Yes (lib crate) | In Progress | `[███████░░░] 70%` |
| 12 | `rattle/port/antt-ide` (`LineIndex`, `DiagnosticBag`, `SymbolIndex`, hover/complete) | Yes (`8/8` stubs replaced) | Yes (`10/10`) | Yes (Linux+macOS) | Not yet (`.rt` port planned) | Yes (lib crate) | In Progress | `[███████░░░] 70%` |
| 13 | Remaining 13 `rattle/port/*` crates (`antt-bytes`, `elab`, `matches`, `meter`, `native`, `process-sys`, `proved-*`, `terms`, `tree`, `values`, `two-arena`) | Yes | Yes (`111/111`) | Yes (Linux+macOS) | Not yet (`.rt` port planned) | Yes (lib crates) | In Progress | `[███████░░░] 70%` |
| 14 | `rantc` Stage 0 compiler (lexer, parser, typeck, C99, WASM32, `RJT2` proof bridge) | Yes | Yes (`4/4`) | Yes (`25/25` `.rt` corpus) | Yes (`rant/compiler/rantc.rt`) | Yes (`rantc` + `stage3_rantc`) | **Done** | `[██████████] 100%` |
| 15 | Self-hosted `rant/compiler/rantc.rt` (`Stage 0 -> 1 -> 2 -> 3` bit-identical fixpoint) | Yes | Yes (`Stage 1 == 2 == 3`) | Yes (`25/25` corpus parity) | **Yes (100% pure `.rt`)** | **Yes (`stage1/2/3_rantc`)** | **Done** | `[██████████] 100%` |
| 16 | Pure-`std` WASM32 binary emitter (`rantc emit-wasm`) | Yes | Yes (`25/25` `.rt` -> `.wasm`) | Yes (valid `\0asm` v1) | Partial (in Stage 0 `rantc`; `.rt` WASM emitter next) | Yes (`rantc`) | In Progress | `[████████░░] 80%` |
| 17 | Live `antt-linux-x86_64` <-> `rant-judge` differential parity (Wave 19b) | Partial (`antt_load.rs` ready) | Blocked (no `antt` bin on VM) | Pending | Pending | Pending | Blocked | `[████░░░░░░] 40%` |
| 18 | `verifier-rust` full suite (`132/137`; 5 tests need external `examples/urtext-studio-wasm/`) | Yes | Partial (`132/137`) | Blocked (external fixture) | Not yet | Yes (`verifier-rust`) | Blocked | `[█████████░] 96%` |
| 19 | Full replacement of `rattle/compiler/*` (`4,858` `.rt` files) & `antt/*` (`Stage 4/5` `KERNEL=both`) | Partial (self-hosting core live) | Pending | Pending | In Progress | In Progress | In Progress | `[███░░░░░░░] 30%` |

---

## 2. Completed Waves (Verified & Committed)

| Wave | Commit SHA | Scope Completed | Verified Gates |
| :--- | :--- | :--- | :--- |
| **Waves 10–16** | `922c8958f..9c983bc4e` | `diff_oracle.rs` + CLI, pure-`std` `BigUint`, typed `RJT2` codec (`0..=15`), `rant-judge` & `rant-oracle` CLIs, `15/15` corpus, `WAVE_LEDGER.md`. | `rattle-judge-kernel` 24/24, `rant-oracle` 23/23, `diff-oracle` 15/15 |
| **Wave 17a** | `d7b784024` | Pure-`std` `native_nat.rs` (`Add/Sub/Mul/Div/Mod/Pow`, saturating sub, div-by-zero fail-closed). | `rattle-judge-kernel` 26/26 |
| **Wave 18** | `165cdc203` | Eliminated all **10/10** hash stubs in `rattle/port/kernels/judge/src/`. | `rattle-judge-kernel` 29/29 |
| **Wave 17b + 19a** | `a37976046` | Wired `BigNatLit` (tag 16) & `NatBin` (tag 17) end-to-end + 3 fixtures; added `antt_load.rs`. | `rattle-judge-kernel` 32/32, `diff-oracle` 18/18 |
| **Waves 20–29** | `a635abb07..bf78f1868` | Eliminated **236/236** descriptor/CRATE_SPEC stubs across `antt-ide` (8), `kernels/proved` (17), `antt-appendvec` (16), `antt-formats` (22), `antt-text` (58), `antt-refiner` (57), `antt-tactics` (58). | **21/21** `rattle/port/*` crates (**431/431** tests) |
| **Wave 30** | `ec1719718` | Full `21/21` port workspace verification + `mac-hub` dispatch (`431/431` port + `23/23` oracle passed on ARM64; caught `wave17_consensus` macOS `pre_exec` race). | Linux & macOS ARM64 port crates `431/431` |
| **Wave 31** | `37b607f21` | Replaced `unsafe { cmd.pre_exec(setpgid) }` with safe `CommandExt::process_group(0)` (`posix_spawn` on macOS) + `ENV_LOCK` poison recovery. | `tools/rattle-build` **128/128** |
| **Wave 32** | `649fe8e64` | Built pure-`std` `#![forbid(unsafe_code)]` Stage 0 **`rantc`** compiler (lexer, parser, typeck, C99, WASM32, live `rattle-judge-kernel` `RJT2` + `rattle-proved-kernel` sealing). | `rantc` 3/3, `test-corpus` **25/25** `.rt` (RJT2 + C99 + WASM32) |
| **Waves 33–34** | `7155efca8` | Wrote self-hosted **`rant/compiler/rantc.rt`** in 100% pure Rant; achieved **Stage 0 -> 1 -> 2 -> 3 bit-identical self-hosting fixpoint** (`sha256=2f87b616...`) + `25/25` corpus parity. | `rantc` **4/4** (`self_hosting_fixpoint` PASS) |
| **Wave 35** | `753866f1e` | Added pure-Rant **`rant/compiler/rant_oracle.rt`** (exact `RJT2` tags `0..=17` verifier) and **`rant/compiler/rant_build.rt`** (FNV-1a receipt tool), both compiled & executed by **Stage 3 `rantc`**. | `rantc` **4/4** (Stage 3 compiles & runs `rant_oracle_rt` + `rant_build_rt`) |
| **Wave 36** | *(this commit)* | Updated `WAVE_LEDGER.md` with complete 19-row Feature To-Do Matrix, verified full gates, pushed to `origin/feature/rant-dual-track-wave10`, and verified on `mac-hub` ARM64. | Full Linux + macOS ARM64 gate |

---

## 3. Audit Ledger
- **Verified Sound (Attempted and Failed to Break):**
  - **Self-Hosting Fixpoint (`rant` compiling `rant`)**: `Stage 1 C == Stage 2 C == Stage 3 C` (`sha256=2f87b6166f7f60cf86dea1333b043d4f654d92e5ff0e1aa1bf2c26fde9f0acc7`); Stage 3 pure-Rant binary compiles all `25/25` `examples/rant/*.rt` identically to Stage 0 AND compiles `rant_oracle.rt` & `rant_build.rt` into working native binaries.
  - **All 21/21 `rattle/port/*` crates (`431/431` tests)**, `rantc` (`4/4`), `rant-oracle` (`23/23`), `tools/rattle-build` (`128/128`), `diff-oracle` (`18/18`), `scripts/verify_rant_plans.sh` (exit `0`), `py_added=0`, `bin_added=0`.
- **UNVERIFIED / GAPS:**
  - `18/18` `diff-oracle` is cross-process self-consistency (`rant-judge` vs `rant-oracle`), **not** differential parity against `antt-linux-x86_64` (absent on VM).
  - `verifier-rust` `5/5` failures (`132/137`) are caused solely by missing external fixture `examples/urtext-studio-wasm/`.
  - Self-hosted `rantc.rt` currently emits C99 (invoking host `cc` for native ELF/Mach-O); direct pure-Rant WASM32/ELF codegen and porting the remaining `rattle/port/*` crates + `rattle/compiler/*` into `.rt` remain for Waves 37+.
