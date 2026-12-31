# Rant Self-Hosting — Testing Strategy & Finite Registries (`F-T15`)

**Crate:** `tools/rattle-testkit/` (`#![forbid(unsafe_code)]`, pure-`std`, empty `[dependencies]`, `0` `#[allow]`, `0` non-test panics, `RUSTFLAGS="-D warnings"`)  
**Zero-Output Gate:** `./scripts/quiet_gate.sh env RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path tools/rattle-testkit/Cargo.toml` (`17/17` unit tests PASS, `0` bytes stdout/stderr)

## 1. Module Mapping (`canonical_tasks.json` `F-T01..F-T14`)

- `src/lib.rs` (`F-T01`): `TestOutcome` + flat `pub use` re-exports of normative `TECHNICAL_CONTRACTS.md` §4 API.
- `src/t02.rs` (`F-T02`): `PropertyTest<T>`, `SplitMix64`, `InvariantId`, `PropertySuite`.
- `src/t03.rs` (`F-T03`): `FuzzBranchId`, `FuzzStrategy`, `FuzzConfig`, `BranchCoverage`.
- `src/t04.rs` (`F-T04`): `Fuzzer` (Candidate A `run`/`mutate` + Candidate B zero-alloc `run_scratch`/`mutate_into`).
- `src/t05.rs` (`F-T05`): `FaultKind`, `FaultSpec`, `ALL_FAULTS`, `FAULT_CATALOG`.
- `src/t06.rs` (`F-T06`): `FaultRegistry`, `ChaosScenario`.
- `src/t07.rs` (`F-T07`): `TokenMutant`, `Mutator`, `MutationOperator`, `MutationScore`.
- `src/t08.rs` (`F-T08`): `ArithmeticTokenMutator`, `CatalogTokenMutator` (16 operators), `SliceTokenMutator` (Candidate B zero-alloc), `MutationRunner`.
- `src/t09.rs` (`F-T09`): `VariantCase`, `VariantOutcome`, `VariantSuite`.
- `src/t10.rs..src/t14.rs` (`F-T10..F-T14`): End-to-end property, fuzz, chaos, mutation, and variant validation suites.

## 2. Finite Coverage Registries (`100%` Denominators)

- **Property Invariants (`I_1..I_10`):** `Fuzzer::mutate` determinism (`I_1`), A-vs-B byte parity (`I_2`), length preservation (`I_3`), `SplitMix64` bounded determinism (`I_4`), IPC framing bounds `[1, 16_777_216]` (`I_5`), `u64` epoch `checked_add(1)` monotonicity (`I_6`), fail-closed oracle verdict (`I_7`), `FaultRegistry` orthogonality (`I_8`), `MutationScore` bounds (`I_9`), `SliceTokenMutator` vs `ArithmeticTokenMutator` tuple parity (`I_10`).
- **Fuzz Branches (`B_1..B_10`):** empty seed (`B_1`), 1-byte (`B_2`), `iter >= len` wrap (`B_3`), `usize::MAX` (`B_4`), `1 MiB` (`B_5`), frame len `0` (`B_6`), `16 MiB` (`B_7`), `16 MiB + 1` (`B_8`), truncated EOF (`B_9`), panicking target rollback (`B_10`).
- **Chaos Faults (`F_1..F_6`):** `IpcDisconnect` (`exit 6`), `TimeoutExpired` (`exit 5`), `OutOfMemory` (`exit 6`), `TruncatedFrame` (`exit 2`), `BadDigest` (`exit 4`), `EpochMismatch` (`exit 1`).
- **Variant Cases (`V_1..V_8`):** exit codes `0..=6`, `KERNEL=both`, fuzz sizes `0..1 MiB`, token density `0..100%`, epoch boundaries `0..u64::MAX`, framing bounds, suite outcomes, mutation kill states.
- **AST/Token Mutation Catalog (`16` operators):** `+`/`-`, `-`/`+`, `==`/`!=`, `<`/`<=`, `*`/`/`, `/`/`*`, `!=`/`==`, `<=`/`<`, `>`/`>=`, `>=`/`>`, `&&`/`||`, `||`/`&&`, `true`/`false`, `false`/`true`, `0`/`1`, `1`/`0`.

## 3. 10-Pair ABBA Benchmark Results (`A,B,B,A` × 5, Mid-6 Trimmed)

| Workload | Candidate A (Baseline) | Candidate B (Zero-Alloc) 🏆 | Mid-6 Delta | Pair Wins |
|---|---:|---:|---:|---:|
| `fuzz_4KiB_x50k` | `2.958 ms` | 🔸 **`0.117 ms`** | **`-96.03%`** | **`10/10`** |
| `fuzz_1MiB_x1k` | `39.800 ms` | 🔸 **`0.042 ms`** | **`-99.90%`** | **`10/10`** |
| `tok_1000_x10k` | `196.976 ms` | 🔸 **`11.718 ms`** | **`-94.05%`** | **`10/10`** |
