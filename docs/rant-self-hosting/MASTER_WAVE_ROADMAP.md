# Master Wave Roadmap: Waves 44–85 (100% Pure-Rant Self-Hosting, Conformance & Bare-Bones Performance)

This roadmap defines every wave from Wave 44 through Wave 85 so every feature across `rantc`, `rattle/port/*`, `rattle/compiler/*`, `antt/*`, `tools/rattle-build`, and `verifier-rust` has an explicit wave plan, gate, pure-Rant `.rt` target, native binary target, and ABBA performance target.

---

## Phase A: Language Completeness in Self-Hosted `rantc.rt` (Waves 44–52)
- **Wave 44**: Struct declarations (`struct Foo { a: u64, b: u64 }`), field access (`x.a`), and struct literals in both Stage 0 `rantc` and self-hosted `rant/compiler/rantc.rt`; preserve Stage 1 == Stage 2 == Stage 3 fixpoint.
- **Wave 45**: Tagged enum declarations (`enum Tag { A(u64), B }`) + `match` exhaustiveness in `rantc` and `rantc.rt`.
- **Wave 46**: Multi-file `use` / `mod` module loader & topological dependency resolver inside `rantc.rt` (eliminating single-file limits).
- **Wave 47**: Fixed-size arrays `[T; N]`, slices `&[T]`, and bounds-checked indexing `a[i]` in `rantc` and `rantc.rt`.
- **Wave 48**: Signed arithmetic (`i64`), wrapping/checked ops, and `u8`/`u32`/`u64` explicit casts (`as`).
- **Wave 49**: Type checker & mutability/arity/return-type verifier ported from `rantc/src/typeck.rs` into `rant/compiler/rantc_typeck.rt` (zero Rust typecheck dependency).
- **Wave 50**: General AST-driven WASM32 emitter integrated directly into `rant/compiler/rantc.rt` (`emit-wasm` for arbitrary `.rt` modules, not just canonical examples).
- **Wave 51**: Direct pure-Rant x86_64 ELF64 machine-code backend (`rant/compiler/backend_x86_64.rt`) — emit runnable Linux ELF64 binaries without `cc`.
- **Wave 52**: Direct pure-Rant ARM64 Mach-O backend (`rant/compiler/backend_arm64.rt`) — emit runnable macOS ARM64 binaries without `cc`, verified on `mac-hub`.

## Phase B: 100% Pure-Rant Proof Kernels & Differential Parity (Waves 53–62)
- **Wave 53**: Full pure-Rant `BigUint` + metered `NatOp` (`Add/Sub/Mul/Div/Mod/Pow`) library integrated into `rant/compiler/rant_judge.rt`.
- **Wave 54**: Pure-Rant NbE evaluator (`EvalEngine`: closures, `Lam`/`App`, `Let`, `RecVal`/`Proj`, `InS`/`OutS`, metered step budget) in `rant/compiler/rant_judge.rt`.
- **Wave 55**: Pure-Rant bidirectional `TypeChecker` + `ConversionEngine` (η-rule Pi gate, `NeutralOutS`, cubical `Sub` boundaries) in `rant/compiler/rant_judge.rt`.
- **Wave 56**: Differential `18/18` corpus parity gate: `rant_judge_rt` (compiled by Stage 3 `rantc`) == Rust `rant-judge` == `rant-oracle` (`0` mismatches).
- **Wave 57**: Pure-Rant `antt_load.rt` (LEB128 `long`/`uint`/`rank`, `below`, `back(i)`, `bytes`/`text`, guarded `list`, place bitmask).
- **Wave 58**: Live `antt-linux-x86_64` ↔ `rant_judge_rt` differential parity (Wave 19b closure once `antt` binary is provisioned locally or via `mac-hub`).
- **Wave 59**: Full pure-Rant `kernels/proved` (`rant/kernels/proved.rt`: height DAG, `SealRegistry`, `AxiomBudget`, `GiftReplayGuard`, `CommitJournal`, batch packed verifier).
- **Wave 60**: Wire live `rant_judge_rt` + `proved.rt` verification directly into `rant/compiler/rantc.rt` so Stage 3 self-compilation is proof-gated with zero Rust.
- **Wave 61**: Pure-Rant `rant-oracle` stdio JSON-lines daemon (`rant/compiler/rant_oracle_daemon.rt`) replacing `rant-oracle` Rust crate.
- **Wave 62**: Adversarial red-team fuzz wave on `rant_judge_rt` + `rantc.rt` (10,000+ malformed/boundary RJT2 & `.rt` cases, fail-closed, 0 panics).

## Phase C: 100% Pure-Rant Port of All 21 `rattle/port/*` Crates & Tooling (Waves 63–74)
- **Wave 63**: Full pure-Rant `two-arena.rt` (PersistentZone + 64B `0xDEADBEEF` canary + TransientFrameZone) + FIPS 180-4 SHA-256 in `rant/stdlib/sha256.rt`.
- **Wave 64**: Full pure-Rant `antt-appendvec.rt` + `antt-bytes.rt` + `antt-meter.rt`.
- **Wave 65**: Full pure-Rant `antt-formats.rt` (hex, LEB128, `PartIndex`, Kahn topo, CSR, checksummed envelopes, archive diff).
- **Wave 66**: Full pure-Rant `antt-text.rt` + `antt-tree.rt` (full syntax tree, UTF-8 spans, delimiter recovery, pretty-printer).
- **Wave 67**: Full pure-Rant `antt-terms.rt` + `antt-values.rt` + `antt-matches.rt` + `antt-native.rt`.
- **Wave 68**: Full pure-Rant `antt-refiner.rt` (full metavariable unification, spine/scope/stage/level solver).
- **Wave 69**: Full pure-Rant `antt-tactics.rt` (full `ProofTerm`, de Bruijn shift/eta/beta, tactic combinators).
- **Wave 70**: Full pure-Rant `antt-elab.rt` + `antt-proved-kernel.rt` + `antt-proved-store.rt` + `antt-proved-wide.rt` + `antt-process-sys.rt`.
- **Wave 71**: Full pure-Rant `antt-ide.rt` (LSP JSON-RPC server in `.rt`: `LineIndex`, `DiagnosticBag`, `SymbolIndex`, hover, completion, semantic deltas).
- **Wave 72**: Full pure-Rant `rattle-build` replacement (`rant/tooling/rant_build_full.rt`: manifest parser, CAS, checked tar, `diff-oracle`, risk analyzer, isolated process runner).
- **Wave 73**: Full pure-Rant `verifier-rust` WASM validator/optimizer replacement (`rant/tooling/rant_wasm_verifier.rt`) + closure of external `examples/urtext-studio-wasm/` fixture gate.
- **Wave 74**: Cross-crate pure-Rant integration suite: all 21 port crates + tooling compiled exclusively by Stage 3 `rantc` and verified on Linux x86_64 + macOS ARM64.

## Phase D: Full `rattle/compiler/*` Compatibility, Bare-Bones Performance & 100% Fixpoint (Waves 75–85)
- **Wave 75**: Parse & compile `rattle/library/core` (`.rt` stdlib) with pure-Rant `rantc`.
- **Wave 76**: Parse & compile `rattle/compiler/base`, `syntax`, `pool`, `limits`, `known` with pure-Rant `rantc`.
- **Wave 77**: Parse & compile `rattle/compiler/resolve`, `types`, `typeck`, `traits`, `borrowck` with pure-Rant `rantc`.
- **Wave 78**: Parse & compile `rattle/compiler/elaborate`, `mir`, `lower`, `body`, `encoding`, `engine`, `interpreter` with pure-Rant `rantc`.
- **Wave 79**: Parse & compile `rattle/compiler/backend`, `driver`, `proving`, `cli/rattle` with pure-Rant `rantc`.
- **Wave 80**: Stage 4/5 `verify_fixpoint_dirs` (`KERNEL=both`) full self-hosting bootstrap with zero Rust in the steady-state build loop.
- **Wave 81**: Bare-bones performance wave 1: zero-allocation streaming C99/ELF emitter inside `rantc.rt` (eliminate intermediate per-expression `RtBuf` handles; target `< 0.5 ms` per self-compile, beating Stage 0 Rust by `>= 2x` on 10-pair ABBA!).
- **Wave 82**: Bare-bones performance wave 2: arena-packed token stream + compact 16B `RtBuf` descriptor + `-O3` + LTO + binary stripping (target `< 32 KB` native binary, `< 3 MB` Peak RSS, Pareto-verified on Linux & macOS ARM64).
- **Wave 83**: Bare-bones performance wave 3: parallel multi-core crate compilation + incremental CAS cache in pure-Rant `rant_build_full.rt` (10-pair ABBA verified on Apple Silicon ARM64 `--exclusive`).
- **Wave 84**: Full security & soundness audit (`0` unsafe, `0` external deps, `0` Python, `0` committed binaries, `0` warnings, `0` stubs, `100%` test pass on Linux + macOS ARM64).
- **Wave 85**: Final promotion via `mac-hub` (`mode: "auto"`), full cryptographic SHA-256 fixpoint certificate, and closure of all 19 rows at `100%`.
