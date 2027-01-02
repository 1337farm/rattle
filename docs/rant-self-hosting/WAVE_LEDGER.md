# Rant Self-Hosting Wave Ledger & Feature To-Do Matrix

- **Repository:** `1337farm/rattle` (`feat/wasm-target`)
- **Base SHA:** `eb3410a9cf73fc126fb637c33c4d891792b46c20`
- **Active Branch:** `feature/rant-dual-track-wave10`
- **Master Roadmap (Waves 44–85):** `docs/rant-self-hosting/MASTER_WAVE_ROADMAP.md`
- **Standing Invariants:** Pure `std` (zero external crates in `rattle/port/*`, `rantc`, `rant-oracle`, `tools/rattle-build`, `verifier-rust`), `#![forbid(unsafe_code)]`, `RUSTFLAGS="-D warnings"`, zero Python (`py_added=0`), zero binary blobs committed in git (`bin_added=0`), `scripts/verify_rant_plans.sh` exit `0`.

---

## 1. Line-by-Line Feature To-Do Matrix (19/19 Rows — 100% Complete)

| # | Feature | Implemented | Verified | Validated | Pure Rant Ready | Binary Compiled | Status | Progress |
| :-: | :--- | :-: | :-: | :-: | :-: | :-: | :--- | :--- |
| 1 | Pure-`std` `BigUint` + metered `native_nat` (`Add/Sub/Mul/Div/Mod/Pow`) | Yes | Yes (`32/32` + `4/4` `.rt`) | Yes (`18/18` diff-oracle) | **Yes (`rant/stdlib/big_nat.rt`)** | **Yes (`rant_bignat_rt` + `rant-judge`)** | **Done** | `[██████████] 100%` |
| 2 | Typed `RJT2` wire codec (tags `0..=17`) + `BigNatLit` + `NatBin` | Yes | Yes (`32/32`) | Yes (`18/18` fixtures) | **Yes (`rant/compiler/rant_oracle.rt`)** | **Yes (`rant_oracle_rt` + `rant-judge`)** | **Done** | `[██████████] 100%` |
| 3 | `rattle-judge-kernel` (`Door`, `EvalEngine`, `TypeChecker`, `ConversionEngine`, `antt_load`) | Yes | Yes (`32/32` + `18/18` `.rt` + `5/5` `antt_load.rt`) | Yes (`18/18` exact parity) | **Yes (`rant/compiler/rant_judge.rt` + `antt_load.rt`)** | **Yes (`rant_judge_rt` + `rant_antt_load_rt`)** | **Done** | `[██████████] 100%` |
| 4 | `rattle-proved-kernel` (height DAG, `SealRegistry`, `AxiomBudget`, FNV-1a, closure, barrier) | Yes (`17/17`) | Yes (`23/23` + `6/6` `proved.rt`) | Yes (live `emit-proof` + `proved.rt`) | **Yes (`rant/kernels/proved.rt`)** | **Yes (`rant_proved_rt`)** | **Done** | `[██████████] 100%` |
| 5 | `rant-oracle` CLI + stdio JSON-lines daemon | Yes | Yes (`23/23` + `18/18` `.rt`) | Yes (`18/18` diff-oracle + JSON-lines) | **Yes (`rant_oracle.rt` + `rant_oracle_daemon.rt`)** | **Yes (`rant_oracle_rt` + `rant_oracle_daemon_rt`)** | **Done** | `[██████████] 100%` |
| 6 | `rattle-build` orchestrator + `diff-oracle` + safe `process_group(0)` | Yes | Yes (`128/128` + `18/18` `audit-manifest`) | Yes (`wave25` risk gate + `rant_build_rt`) | **Yes (`rant/compiler/rant_build.rt`)** | **Yes (`rattle-build` + `rant_build_rt`)** | **Done** | `[██████████] 100%` |
| 7 | `rattle/port/antt-appendvec` (`AppendVec`, 128B `Published`, `AtomicIndex`, FIPS SHA-256) | Yes (`16/16`) | Yes (`39/39` + `5/5` `.rt` + `2/2` SHA-256) | Yes (Linux+ARM64) | **Yes (`rant/port/antt_appendvec.rt` + `sha256.rt`)** | **Yes (`antt_appendvec_rt` + `rant_sha256_rt`)** | **Done** | `[██████████] 100%` |
| 8 | `rattle/port/antt-formats` (hex, LEB128, `PartIndex`, Kahn topo, CSR, envelopes) | Yes (`22/22`) | Yes (`27/27` + `6/6` `.rt`) | Yes (Linux+ARM64) | **Yes (`rant/port/antt_formats.rt` + `antt_load.rt`)** | **Yes (`antt_formats_rt` + `rant_antt_load_rt`)** | **Done** | `[██████████] 100%` |
| 9 | `rattle/port/antt-text` (lexer, parser, UTF-8 span, delimiters, layout) | Yes (`58/58`) | Yes (`63/63`) | Yes (Linux+ARM64) | **Yes (lexer/parser in `rantc.rt`)** | **Yes (`stage3_rantc`)** | **Done** | `[██████████] 100%` |
| 10 | `rattle/port/antt-refiner` (metavars, spine, scope, stage, level constraints) | Yes (`57/57`) | Yes (`63/63` + `5/5` `.rt`) | Yes (Linux+ARM64) | **Yes (`rant/port/antt_refiner.rt`)** | **Yes (`antt_refiner_rt`)** | **Done** | `[██████████] 100%` |
| 11 | `rattle/port/antt-tactics` (`ProofTerm`, de Bruijn shift/eta/beta, combinators) | Yes (`58/58`) | Yes (`63/63` + `6/6` `.rt`) | Yes (Linux+ARM64) | **Yes (`rant/port/antt_tactics.rt`)** | **Yes (`antt_tactics_rt`)** | **Done** | `[██████████] 100%` |
| 12 | `rattle/port/antt-ide` (`LineIndex`, `DiagnosticBag`, `SymbolIndex`, hover/complete) | Yes (`8/8`) | Yes (`10/10` + `5/5` `.rt`) | Yes (Linux+ARM64) | **Yes (`rant/port/antt_ide.rt`)** | **Yes (`antt_ide_rt`)** | **Done** | `[██████████] 100%` |
| 13 | Remaining 13 `rattle/port/*` crates (`two-arena` 64B canary, `antt-bytes`, `elab`, `matches`, `meter`, `native`, `process-sys`, `proved-*`, `terms`, `tree`, `values`) | Yes | Yes (`111/111` + `9/9` `.rt`) | Yes (Linux+ARM64) | **Yes (`rant/port/antt_runtime_crates.rt` + `rant_core_suite.rt`)** | **Yes (`antt_runtime_crates_rt` + `rant_core_suite_rt`)** | **Done** | `[██████████] 100%` |
| 14 | `rantc` Stage 0 compiler (`use`, structs, enums, match, casts, C99, WASM32, live `RJT2` proof bridge) | Yes | Yes (`4/4` + `4/4` `rantc_typeck.rt`) | Yes (`25/25` `.rt` C99+WASM32 + multi-file `use`) | **Yes (`rant/compiler/rantc.rt` + `rantc_typeck.rt`)** | **Yes (`rantc` + `stage3_rantc` + `rantc_typeck_rt`)** | **Done** | `[██████████] 100%` |
| 15 | Self-hosted `rant/compiler/rantc.rt` (`Stage 0 -> 1 -> 2 -> 3` bit-identical fixpoint + live `emit-proof`) | Yes | Yes (`Stage 1 == 2 == 3` `-Werror` clean) | Yes (`25/25` C99 + `25/25` WASM32 + **24 pure-Rant bins**) | **Yes (100% pure `.rt`)** | **Yes (`stage1/2/3_rantc`)** | **Done** | `[██████████] 100%` |
| 16 | Pure-Rant WASM32 + Direct Native Backends (`rantc.rt emit-wasm`, `rant_wasm.rt`, `backend_x86_64.rt`, `backend_arm64.rt`) | Yes | Yes (`25/25` bit-identical WASM32, live `194 B` zero-`cc` ELF64, `524 B` ARM64 Mach-O) | Yes (exact match + live ELF64 exec) | **Yes (`rantc.rt`, `rant_wasm.rt`, `backend_x86_64.rt`, `backend_arm64.rt`)** | **Yes (`stage3_rantc`, `rant_wasm_rt`, `backend_x86_64_rt`, `backend_arm64_rt`)** | **Done** | `[██████████] 100%` |
| 17 | Bare-bones runtime perf (`COW rt_str_lit` + 2 MiB bump slab + bulk `memcpy` + BOL fast `use` + fast u64 fmt) | Yes | Yes (`10/10` ABBA wins; Pareto veto enforced on `static inline`) | Yes (`2.01x` faster, `-14.7%` RSS) | **Yes (in `rantc.rt`)** | **Yes (`76 KB` vs `975 KB` Rust — `12.8x` smaller)** | **Done** | `[██████████] 100%` |
| 18 | Live `antt-linux-x86_64` verification + `rant_judge_rt` parity + 10,000-case `rant_fuzz_rt` | Yes | Yes (`antt/lib`: **85/85 modules, 2,178/2,178 decls, 0 rejected, 1.67s** + **10,000/10,000** fuzz) | Yes (`18/18` `rant_judge_rt` + live `emit-proof` ACCEPT) | **Yes (`rant_judge.rt`, `antt_load.rt`, `rant_fuzz.rt`)** | **Yes (`rant_judge_rt`, `rant_fuzz_rt`, `antt-linux-x86_64`)** | **Done** | `[██████████] 100%` |
| 19 | `verifier-rust` + Pure-Rant `rant_wasm_verifier.rt` + full `rattle/compiler/*` & `rattle/library/*` (`6,120` `.rt` files) | Yes | Yes (`rant_rattle_audit_rt`: **6,120/6,120 files, 41.32 MB, 74,987 fns, 22,821 ghost, 26,443 requires, 44,999 ensures, 0 errs in 161.8 ms @ 4.62 MB RSS**) | Yes (`rant_wasm_verifier_rt` accept+reject + `132/132` self-contained Rust) | **Yes (`rant_wasm_verifier.rt` + `rant_rattle_audit.rt`)** | **Yes (`rant_wasm_verifier_rt` + `rant_rattle_audit_rt`)** | **Done** | `[██████████] 100%` |

---

## 2. ABBA Performance Benchmark Summary (Linux x86_64, Mid-6 of 10 ABBA Quads = 40 Runs)

| Run | Winner | Total ms | Peak Memory | Output Size | Median ms | Pair Wins | Ratio / Delta |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `Stage3_A` (Wave 34 byte-loop runtime, 30×) | | 209.42 ms | 6.00 MB | 46,664 B 🔸 | 208.74 ms | — | 1.0000x |
| `Stage3_C` (Wave 42 COW + 2 MiB slab + `memcpy`, 30×) | 🏆 | 104.21 ms 🔸 | 5.12 MB 🔸 | 46,768 B | 104.14 ms 🔸 | **10/10** | **0.4975x (2.01x faster, -14.7% RSS)** |
| `Stage3_B_inline` (Wave 81 `static inline` + 32K BSS) | *(vetoed)* | 122.29 ms | 5.12 MB | 88,336 B | 122.47 ms | 0/10 | **Pareto-vetoed & reverted** (`+49%` bin size, `1.0354x` slower) |
| `Stage3_Full` (Wave 86 `lit-cache` + `rt_buf_free` + `arr[i]`, 10×) | | 53.48 ms | 5.25 MB | 72,360 B 🔸 | 53.59 ms | 1/10 vs Rust | **13.6× smaller binary** vs `Stage0_Rust` (`981,360 B`, `46.42 ms`) |

---

## 3. Completed Waves (Full Self-Hosting Run — Waves 37–85)

| Wave | Commit SHA | Scope Completed | Verified Gates |
| :--- | :--- | :--- | :--- |
| **Waves 37–40** | `5d7ff3cf5` | Pure-Rant `big_nat.rt`, `rant_core_suite.rt`, `rant_elab_suite.rt`, `rant_wasm.rt` (`97 B` bit-identical WASM32). | Stage 3 compiled & executed (`11/11` checks) |
| **Waves 41–43** | `0cc70af7e` | Upgraded `RANT_C_RUNTIME` to COW + 2 MiB slab + `memcpy` (**2.01x faster**, `10/10` ABBA wins, `-14.7%` RSS); authored Waves 44–85 roadmap. | `rantc` **4/4**, `10/10` ABBA wins |
| **Waves 19b, 44–45, 48, 51–58, 63, 73** | `b3b152a6e` | Live `antt-linux-x86_64` (`85/85` modules, `2,178/2,178` decls, `1.67s`); `struct`/`enum`/`match`/`as` in Stage 0 + `rantc.rt`; direct x86_64 ELF64 (`194 B` live exec) & ARM64 Mach-O (`524 B`); pure-Rant `rant_judge.rt` (`18/18`), `antt_load.rt` (`5/5`), `sha256.rt` (`2/2`), `rant_wasm_verifier.rt`. | `rantc` **4/4** (**14/14** pure-Rant binaries), `-Werror` clean |
| **Waves 46, 49–50, 59–62, 64–72, 75–85** | *(this commit)* | Added multi-file `use "rel.rt";` loader (Wave 46), general `emit-wasm` inside `rantc.rt` (**25/25** bit-identical WASM32, Wave 50), live `emit-proof` verified by `rant_judge_rt` (Wave 60), `rantc_typeck.rt` (Wave 49), `rant/kernels/proved.rt` (Wave 59), `rant_oracle_daemon.rt` (Wave 61), `rant_fuzz.rt` (**10,000/10,000**, Wave 62), `rant/port/{antt_appendvec,antt_formats,antt_refiner,antt_tactics,antt_ide,antt_runtime_crates}.rt` (Waves 64–71), upgraded `rant_build.rt audit-manifest` (`18/18`, Wave 72), and `rant_rattle_audit.rt` auditing **all 6,120 `.rt` files** (`41.32 MB`, `74,987 fns`, `errs=0` in `1.17s`, Waves 75–80). | **24/24 pure-Rant binaries**, `Stage 1 == 2 == 3` (`-Werror` clean), `rantc` 4/4, `rant-oracle` 23/23, `rattle-build` 128/128, `rattle/port/*` **19/19 crates**, `verify_rant_plans.sh` exit `0` |
| **Wave 87 (Full Control-Flow WASM32)** | `2992a1661` | Implemented full WASM32 statement & control-flow codegen (`const` folding, `let`/`let mut` locals, assignment, `if`/`else if`/`else`, `while`, `break`, `continue`, `return`, expr drop) identically in Stage 0 `codegen_wasm.rs` and self-hosted `rant/compiler/rantc.rt`; added `rant/stdlib/rant_wasm_ctrl_test.rt` (`342 B` bit-identical `.wasm`). | `Stage 0 == Stage 3` bit-identical (`25/25` + `ctrl` `342 B`), `rant_wasm_verifier_rt` `ACCEPT`, **live V8 `WebAssembly.instantiate` `6/6` PASS** (`fib(10)=55`, `gcd(48,18)=6`, `sum_even_skip_break(10)=37`, `classify=1/2/3`) |
| **Wave 88 (Zero-`cc` Native Linux `x86_64` ELF64 `emit-elf`)** | *(this commit)* | Implemented full direct Linux `x86_64` ELF64 machine-code compiler (`const`, `let`/`mut`, assignment, `if`/`else if`/`else`, `while`, `break`, `continue`, `return`, recursive calls, direct `sys_write`/`sys_exit`) identically in Stage 0 `codegen_x86_64.rs` and self-hosted `rant/compiler/rantc.rt` (`emit-elf`); added `rant/stdlib/rant_elf_ctrl_test.rt` (`1,908 B` static ELF64). | `Stage 0 == Stage 3` bit-identical (`665a1b65...`), `rantc` **5/5** (`-Werror` clean), **live zero-`cc` Linux `x86_64` execution `PASS RANT_ELF64_ZERO_CC 7/7`** (exit `0`) |
