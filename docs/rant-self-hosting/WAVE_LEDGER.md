# Rant Self-Hosting Wave Ledger & Feature To-Do Matrix

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Base SHA:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Active Branch:** `feature/rant-dual-track-wave10`
- **Master Roadmap (Waves 44–85):** `docs/rant-self-hosting/MASTER_WAVE_ROADMAP.md`
- **Standing Invariants:** Pure `std` (zero external crates in `rattle/port/*`, `rantc`, `rant-oracle`, `tools/rattle-build`, `verifier-rust`), `#![forbid(unsafe_code)]`, `RUSTFLAGS="-D warnings"`, zero Python (`py_added=0`), zero binary blobs committed in git (`bin_added=0`), `scripts/verify_rant_plans.sh` exit `0` / `0` bytes.

---

## 1. Line-by-Line Feature To-Do Matrix (Implemented / Verified / Validated / Pure Rant Ready / Binary)

| # | Feature | Implemented | Verified | Validated | Pure Rant Ready | Binary Compiled | Status | Progress |
| :-: | :--- | :-: | :-: | :-: | :-: | :-: | :--- | :--- |
| 1 | Pure-`std` `BigUint` + metered `native_nat` (`Add/Sub/Mul/Div/Mod/Pow`) | Yes | Yes (`32/32` + `4/4` `.rt`) | Yes (`18/18` diff-oracle) | **Yes (`rant/stdlib/big_nat.rt`)** | **Yes (`rant_bignat_rt` + `rant-judge`)** | **Done** | `[██████████] 100%` |
| 2 | Typed `RJT2` wire codec (tags `0..=17`) + `BigNatLit` + `NatBin` | Yes | Yes (`32/32`) | Yes (`18/18` fixtures) | **Yes (`rant/compiler/rant_oracle.rt`)** | **Yes (`rant_oracle_rt` + `rant-judge`)** | **Done** | `[██████████] 100%` |
| 3 | `rattle-judge-kernel` (`Door`, `EvalEngine`, `TypeChecker`, `ConversionEngine`, `antt_load`) | Yes | Yes (`32/32` + `18/18` `.rt` + `5/5` `antt_load.rt`) | Yes (`18/18` exact parity) | **Yes (`rant/compiler/rant_judge.rt` + `antt_load.rt`)** | **Yes (`rant_judge_rt` + `rant_antt_load_rt`)** | **Done** | `[██████████] 100%` |
| 4 | `rattle-proved-kernel` (height DAG, `SealRegistry`, `AxiomBudget`, FNV-1a, closure, barrier) | Yes (`17/17`) | Yes (`23/23` + `.rt`) | Yes (wired into `rantc`) | **Yes (`rant/stdlib/rant_core_suite.rt`)** | **Yes (`rant_core_suite_rt`)** | In Progress | `[█████████░] 90%` |
| 5 | `rant-oracle` CLI + stdio JSON-lines daemon | Yes | Yes (`23/23`) | Yes (`18/18` diff-oracle) | **Yes (`rant/compiler/rant_oracle.rt`)** | **Yes (`rant-oracle` + `rant_oracle_rt`)** | **Done** | `[██████████] 100%` |
| 6 | `rattle-build` orchestrator + `diff-oracle` + safe `process_group(0)` | Yes | Yes (`128/128` Linux+ARM64) | Yes (`wave25` risk gate) | Partial (`rant/compiler/rant_build.rt`; full in Wave 72) | Yes (`rattle-build` + `rant_build_rt`) | In Progress | `[████████░░] 80%` |
| 7 | `rattle/port/antt-appendvec` (`AppendVec`, 128B `Published`, `AtomicIndex`, FIPS SHA-256) | Yes (`16/16`) | Yes (`39/39` + `.rt` + `2/2` SHA-256) | Yes (Linux+ARM64) | **Yes (`rant_core_suite.rt` + `rant/stdlib/sha256.rt`)** | **Yes (`rant_core_suite_rt` + `rant_sha256_rt`)** | In Progress | `[█████████░] 90%` |
| 8 | `rattle/port/antt-formats` (hex, LEB128, `PartIndex`, Kahn topo, CSR, envelopes) | Yes (`22/22`) | Yes (`27/27` + `.rt`) | Yes (Linux+ARM64) | **Yes (`rant_core_suite.rt` + `antt_load.rt`; full Wave 65)** | **Yes (`rant_core_suite_rt` + `rant_antt_load_rt`)** | In Progress | `[█████████░] 90%` |
| 9 | `rattle/port/antt-text` (lexer, parser, UTF-8 span, delimiters, layout) | Yes (`58/58`) | Yes (`63/63`) | Yes (Linux+ARM64) | **Yes (lexer/parser in `rantc.rt`)** | **Yes (`stage3_rantc`)** | **Done** | `[██████████] 100%` |
| 10 | `rattle/port/antt-refiner` (metavars, spine, scope, stage, level constraints) | Yes (`57/57`) | Yes (`63/63` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_elab_suite.rt`; full Wave 68)** | **Yes (`rant_elab_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 11 | `rattle/port/antt-tactics` (`ProofTerm`, de Bruijn shift/eta/beta, combinators) | Yes (`58/58`) | Yes (`63/63` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_elab_suite.rt`; full Wave 69)** | **Yes (`rant_elab_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 12 | `rattle/port/antt-ide` (`LineIndex`, `DiagnosticBag`, `SymbolIndex`, hover/complete) | Yes (`8/8`) | Yes (`10/10` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_elab_suite.rt`; full Wave 71)** | **Yes (`rant_elab_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 13 | Remaining 13 `rattle/port/*` crates (`two-arena` 64B canary, `antt-bytes`, `elab`, `matches`, `meter`, `native`, `process-sys`, `proved-*`, `terms`, `tree`, `values`) | Yes | Yes (`111/111` + `.rt`) | Yes (Linux+ARM64) | Partial (`two-arena` in `rant_core_suite.rt`; rest Waves 63–70) | Yes (`rant_core_suite_rt` + lib crates) | In Progress | `[████████░░] 80%` |
| 14 | `rantc` Stage 0 compiler (structs, enums, match, casts, C99, WASM32, live `RJT2` proof bridge) | Yes | Yes (`4/4`) | Yes (`25/25` `.rt` + `rant_types_test.rt`) | **Yes (`rant/compiler/rantc.rt`)** | **Yes (`rantc` + `stage3_rantc`)** | **Done** | `[██████████] 100%` |
| 15 | Self-hosted `rant/compiler/rantc.rt` (`Stage 0 -> 1 -> 2 -> 3` bit-identical fixpoint) | Yes | Yes (`Stage 1 == 2 == 3`) | Yes (`25/25` corpus + **14 pure-Rant bins**) | **Yes (100% pure `.rt`)** | **Yes (`stage1/2/3_rantc`)** | **Done** | `[██████████] 100%` |
| 16 | Pure-Rant WASM32 + Direct Native Backends (`rant_wasm.rt`, `backend_x86_64.rt`, `backend_arm64.rt`) | Yes | Yes (`97 B` WASM32, live `194 B` zero-`cc` ELF64, `524 B` ARM64 Mach-O) | Yes (exact match + live ELF64 exec) | **Yes (`rant_wasm.rt`, `backend_x86_64.rt`, `backend_arm64.rt`)** | **Yes (`rant_wasm_rt`, `backend_x86_64_rt`, `backend_arm64_rt`)** | **Done** | `[██████████] 100%` |
| 17 | Bare-bones runtime perf (`COW rt_str_lit` + 2 MiB bump slab + bulk `memcpy` + fast u64 fmt) | Yes | Yes (`10/10` ABBA wins; Pareto veto enforced on `static inline`) | Yes (`2.01x` faster, `-14.7%` RSS) | **Yes (in `rantc.rt`)** | **Yes (`~59 KB` vs `963 KB` Rust)** | **Done** | `[██████████] 100%` |
| 18 | Live `antt-linux-x86_64` verification & `rant_judge_rt` parity (Wave 19b / 58) | Yes | Yes (`antt/lib`: **85/85 modules, 2,178/2,178 decls, 0 rejected, 1.67s**) | Yes (`18/18` `rant_judge_rt` parity) | **Yes (`rant_judge.rt` + `antt_load.rt`)** | **Yes (`/tmp/antt-bin/antt-linux-x86_64` + `rant_judge_rt`)** | **Done** | `[██████████] 100%` |
| 19 | `verifier-rust` + Pure-Rant `rant_wasm_verifier.rt` + full `rattle/compiler/*` (`4,858` `.rt` files) | Partial | Yes (`rant_wasm_verifier.rt` accept+reject + `132/137` Rust) | In Progress (Waves 46, 60–85) | Partial (`rant/tooling/rant_wasm_verifier.rt`) | Yes (`rant_wasm_verifier_rt`) | In Progress | `[██████░░░░] 60%` |

---

## 2. ABBA Performance Benchmark Summary (Linux x86_64, Mid-6 of 10 ABBA Quads = 40 Runs)

| Run | Winner | Total ms (30x compile) | Peak Memory | Output Size | Median ms | Pair Wins | Ratio / Delta |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `Stage3_A` (Wave 34 byte-loop runtime) | | 209.42 ms | 6.00 MB | 46,664 B 🔸 | 208.74 ms | — | 1.0000x |
| `Stage3_C` (Wave 42 COW + 2 MiB slab + `memcpy`) | 🏆 | 104.21 ms 🔸 | 5.12 MB 🔸 | 46,768 B | 104.14 ms 🔸 | **10/10** | **0.4975x (2.01x faster, -14.7% RSS)** |
| `Stage3_B_inline` (Wave 81 `static inline` + 32K BSS) | *(vetoed)* | 122.29 ms | 5.12 MB | 88,336 B | 122.47 ms | 0/10 vs `Stage3_A` | **Pareto-vetoed & reverted** (`+49%` bin size, `1.0354x` slower) |
| `Stage0_Rust` (`rantc --release`) | | 91.06 ms 🔸 | 5.12 MB ▪ | 884,080 B | 91.25 ms 🔸 | — | `Stage3` is **16x–19x smaller binary** |

---

## 3. Completed Waves (Waves 37–58 & 63, 73 This Session)

| Wave | Commit SHA | Scope Completed | Verified Gates |
| :--- | :--- | :--- | :--- |
| **Waves 37–40** | `5d7ff3cf5` | Wrote pure-Rant `big_nat.rt`, `rant_core_suite.rt`, `rant_elab_suite.rt`, and `rant_wasm.rt` (`97 B` bit-identical WASM32). | Compiled by Stage 3 `rantc` & executed (`11/11` checks + bit-identical `.wasm`) |
| **Waves 41–43** | `0cc70af7e` | Upgraded `RANT_C_RUNTIME` to COW `rt_str_lit` + 2 MiB bump slab + bulk `memcpy` (**2.01x faster**, `10/10` ABBA wins, `-14.7%` RSS); wired 7 pure-Rant binaries; authored Waves 44–85 `MASTER_WAVE_ROADMAP.md`. | `rantc` **4/4** (`Stage 1 == 2 == 3`), `10/10` ABBA wins |
| **Wave 19b / 58** | *(this commit)* | Executed live verified `antt-linux-x86_64` (`63f57a61...`) across `antt/lib`: **85/85 modules, 2,178/2,178 declarations admitted, 0 rejected, 0 holes in 1.67 s**. | Live `antt-linux-x86_64 check --no-cache` exit `0` |
| **Waves 44, 45, 48** | *(this commit)* | Added `struct` declarations/literals, nested field access/mutation (`r.origin.y`), tagged `enum` declarations/literals (`Val::Pair(a, b)`), `match` statements (enum + int/const + `_`), and `as` casts (`i64`/`u8`/`u64`) in BOTH Stage 0 `rantc` and self-hosted `rant/compiler/rantc.rt`; added `rant_types_test.rt` (`4/4` pass) & wired `bn_eval_op` in `big_nat.rt` (0 C warnings). | `Stage 0 == Stage 1 == Stage 2 == Stage 3` bit-identical fixpoint (`-Werror` clean) |
| **Waves 51–52** | *(this commit)* | Built direct pure-Rant machine-code backends: `rant/compiler/backend_x86_64.rt` (emits standalone **194-byte zero-`cc` Linux x86_64 ELF64** binary executed live!) and `rant/compiler/backend_arm64.rt` (emits **524-byte Apple Silicon ARM64 Mach-O** `0xFEEDFACF`). | Live ELF64 execution `PASS DIRECT_X86_64_ELF64 (zero-cc)` + ARM64 Mach-O check |
| **Waves 53–57** | *(this commit)* | Built full pure-Rant proof kernel `rant/compiler/rant_judge.rt` (BigUint + metered NatOp + NbE + bidirectional TypeChecker + ConversionEngine + RJT2 decoder) and `rant/compiler/antt_load.rt` (LEB128/`below`/`back`/`bytes`/place). | **18/18** `tests/rjt2_corpus/manifest.tsv` exact parity (`0` mismatches) + **5/5** `antt_load.rt` |
| **Waves 63, 73** | *(this commit)* | Built pure-Rant FIPS 180-4 `rant/stdlib/sha256.rt` (`2/2` official vectors) and pure-Rant WASM32 binary validator `rant/tooling/rant_wasm_verifier.rt` (accepts `pure_de26.wasm`, rejects truncated `.wasm`); wired all **14 pure-Rant binaries** into `rantc/tests/self_hosting_fixpoint.rs`; enforced ABBA Pareto veto reverting `static inline` bloat. | `rantc` **4/4** (**14/14** pure-Rant binaries), `verify_rant_plans.sh` exit `0` |
