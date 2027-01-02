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
| 3 | `rattle-judge-kernel` (`Door`, `EvalEngine`, `TypeChecker`, `ConversionEngine`, `antt_load.rs`) | Yes | Yes (`32/32`) | Yes (`18/18` diff-oracle) | Partial (structural in `.rt`; full NbE in Waves 53–56) | Yes (`rant-judge`) | In Progress | `[████████░░] 80%` |
| 4 | `rattle-proved-kernel` (height DAG, `SealRegistry`, `AxiomBudget`, FNV-1a, closure, barrier) | Yes (`17/17`) | Yes (`23/23` + `.rt`) | Yes (wired into `rantc`) | **Yes (`rant/stdlib/rant_core_suite.rt`)** | **Yes (`rant_core_suite_rt`)** | In Progress | `[█████████░] 90%` |
| 5 | `rant-oracle` CLI + stdio JSON-lines daemon | Yes | Yes (`23/23`) | Yes (`18/18` diff-oracle) | **Yes (`rant/compiler/rant_oracle.rt`)** | **Yes (`rant-oracle` + `rant_oracle_rt`)** | **Done** | `[██████████] 100%` |
| 6 | `rattle-build` orchestrator + `diff-oracle` + safe `process_group(0)` | Yes | Yes (`128/128` Linux+ARM64) | Yes (`wave25` risk gate) | Partial (`rant/compiler/rant_build.rt`; full in Wave 72) | Yes (`rattle-build` + `rant_build_rt`) | In Progress | `[████████░░] 80%` |
| 7 | `rattle/port/antt-appendvec` (`AppendVec`, 128B `Published`, `AtomicIndex`, SHA-256) | Yes (`16/16`) | Yes (`39/39` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_core_suite.rt`; full Wave 64)** | **Yes (`rant_core_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 8 | `rattle/port/antt-formats` (hex, LEB128, `PartIndex`, Kahn topo, CSR, envelopes) | Yes (`22/22`) | Yes (`27/27` + `.rt`) | Yes (Linux+ARM64) | **Yes (LEB128+Kahn in `rant_core_suite.rt`; full Wave 65)** | **Yes (`rant_core_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 9 | `rattle/port/antt-text` (lexer, parser, UTF-8 span, delimiters, layout) | Yes (`58/58`) | Yes (`63/63`) | Yes (Linux+ARM64) | **Yes (lexer/parser in `rantc.rt`)** | **Yes (`stage3_rantc`)** | **Done** | `[██████████] 100%` |
| 10 | `rattle/port/antt-refiner` (metavars, spine, scope, stage, level constraints) | Yes (`57/57`) | Yes (`63/63` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_elab_suite.rt`; full Wave 68)** | **Yes (`rant_elab_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 11 | `rattle/port/antt-tactics` (`ProofTerm`, de Bruijn shift/eta/beta, combinators) | Yes (`58/58`) | Yes (`63/63` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_elab_suite.rt`; full Wave 69)** | **Yes (`rant_elab_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 12 | `rattle/port/antt-ide` (`LineIndex`, `DiagnosticBag`, `SymbolIndex`, hover/complete) | Yes (`8/8`) | Yes (`10/10` + `.rt`) | Yes (Linux+ARM64) | **Yes (core in `rant_elab_suite.rt`; full Wave 71)** | **Yes (`rant_elab_suite_rt`)** | In Progress | `[████████░░] 85%` |
| 13 | Remaining 13 `rattle/port/*` crates (`two-arena` 64B canary, `antt-bytes`, `elab`, `matches`, `meter`, `native`, `process-sys`, `proved-*`, `terms`, `tree`, `values`) | Yes | Yes (`111/111` + `.rt`) | Yes (Linux+ARM64) | Partial (`two-arena` in `rant_core_suite.rt`; rest Waves 63–70) | Yes (`rant_core_suite_rt` + lib crates) | In Progress | `[████████░░] 80%` |
| 14 | `rantc` Stage 0 compiler (lexer, parser, typeck, C99, WASM32, live `RJT2` proof bridge) | Yes | Yes (`4/4`) | Yes (`25/25` `.rt` corpus) | **Yes (`rant/compiler/rantc.rt`)** | **Yes (`rantc` + `stage3_rantc`)** | **Done** | `[██████████] 100%` |
| 15 | Self-hosted `rant/compiler/rantc.rt` (`Stage 0 -> 1 -> 2 -> 3` bit-identical fixpoint) | Yes | Yes (`Stage 1 == 2 == 3`) | Yes (`25/25` corpus + 7 bins) | **Yes (100% pure `.rt`)** | **Yes (`stage1/2/3_rantc`, `46.7 KB`)** | **Done** | `[██████████] 100%` |
| 16 | Pure-Rant WASM32 binary emitter (`rant/compiler/rant_wasm.rt` + `rantc emit-wasm`) | Yes | Yes (`25/25` + bit-identical `.wasm`) | Yes (`97 B` exact match) | **Yes (`rant/compiler/rant_wasm.rt`)** | **Yes (`rant_wasm_rt` + `rantc`)** | **Done** | `[██████████] 100%` |
| 17 | Bare-bones runtime perf (`COW rt_str_lit` + 2 MiB bump slab + bulk `memcpy`) | Yes | Yes (`10/10` ABBA wins) | Yes (`2.01x` faster, `-14.7%` RSS) | **Yes (in `rantc.rt`)** | **Yes (`46.7 KB` vs `884 KB` Rust)** | **Done** | `[██████████] 100%` |
| 18 | Live `antt-linux-x86_64` <-> `rant-judge` differential parity (Wave 19b / 58) | Partial (`antt-linux-x86_64` verified `63f57a61`) | In Progress | Pending (Wave 58) | Pending | Yes (`/tmp/antt-bin/antt-linux-x86_64`) | In Progress | `[██████░░░░] 60%` |
| 19 | `verifier-rust` (`132/137`; 5 tests need external `examples/urtext-studio-wasm/`) + full `rattle/compiler/*` (`4,858` `.rt` files) | Partial | Partial (`132/137`) | Pending (Waves 44–85) | In Progress | In Progress | In Progress | `[████░░░░░░] 40%` |

---

## 2. ABBA Performance Benchmark Summary (Wave 41–42, Linux x86_64, Mid-6 of 10 ABBA Quads = 40 Runs)

| Run | Winner | Total ms (30x compile) | Peak Memory | Output Size | Median ms | Pair Wins | Ratio / Delta |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `Stage3_A` (byte-loop runtime) | | 209.42 ms | 6.00 MB | 46,664 B 🔸 | 208.74 ms | — | 1.0000x |
| `Stage3_C` (COW + 2 MiB slab + `memcpy`) | 🏆 | 104.21 ms 🔸 | 5.12 MB 🔸 | 46,768 B | 104.14 ms 🔸 | **10/10** | **0.4975x (2.01x faster, -14.7% RSS)** |
| `Stage0_Rust` (`rantc --release`) | | 91.06 ms 🔸 | 5.12 MB ▪ | 884,080 B | 91.25 ms 🔸 | — | `Stage3_C` is **18.9x smaller binary** (`46.7 KB` vs `884.1 KB`) |

---

## 3. Completed Waves (Waves 37–43 This Cycle)

| Wave | Commit SHA | Scope Completed | Verified Gates |
| :--- | :--- | :--- | :--- |
| **Waves 37–40** | `5d7ff3cf5` | Wrote pure-Rant `big_nat.rt` (arbitrary-precision BigUint), `rant_core_suite.rt` (two-arena 64B canary, proved height DAG, LEB128/Kahn, AppendVec), `rant_elab_suite.rt` (refiner, tactics de Bruijn, IDE LineIndex), and `rant_wasm.rt` (bit-identical `97 B` WASM32 binary emitter). | All 4 compiled by **Stage 3 `rantc`** & executed (`11/11` checks + bit-identical `.wasm`) |
| **Waves 41–43** | `0cc70af7e` | Upgraded `RANT_C_RUNTIME` in both `codegen_c.rs` and `rantc.rt` to zero-copy COW `rt_str_lit` + 2 MiB bump slab + bulk `memcpy` (**2.01x faster**, `10/10` ABBA wins, `-14.7%` RSS); wired all **7 pure-Rant binaries** into `self_hosting_fixpoint.rs`; authored full **Waves 44–85** `MASTER_WAVE_ROADMAP.md`; fetched & SHA-256-verified `antt-linux-x86_64` (`63f57a61...`) into `/tmp/antt-bin/`. | `rantc` **4/4** (`Stage 1 == 2 == 3`, `sha256=4f24d348...`), `10/10` ABBA wins |
| **Wave 44** | *(this commit)* | Synced `WAVE_LEDGER.md` with updated 19-row Feature To-Do Matrix + ABBA table, pushed `origin/feature/rant-dual-track-wave10`, and verified on Apple Silicon ARM64 (`mac-hub`). | Linux x86_64 + macOS ARM64 `586/586` |
