# MASTER PLAN: Rant Kernel Port & Rattle Self-Hosting

## Document Control

| Field | Value |
|-------|-------|
| **Version** | 1.1 (Master — Consolidated & Dueling-Agent Remediated) |
| **Authoritative Location** | `1337farm/rattle` (`feat/wasm-target`), `docs/rant-self-hosting/` |
| **Pinned Target Baseline** | `1337farm/rattle@c35bb1bc4384e4310f9898c03e64d8e7d76eb3bc` (Wave 25) |
| **Status** | Authoritative — For Team Execution |
| **Created** | 2026-12-30 |
| **Consolidates** | All previous plan documents |
| **Supersedes** | All individual wave plans |

---

## Table of Contents

1. [Executive Summary](#1-executive-summary)
2. [Vision & Goals](#2-vision--goals)
3. [Current State Audit](#3-current-state-audit)
4. [Architecture Overview](#4-architecture-overview)
5. [Two-Half Model: Rattle + AnTT](#5-two-half-model-rattle--antt)
6. [Environment Model](#6-environment-model)
7. [Work Packages — Complete](#7-work-packages--complete)
8. [Testing Strategy — 100% Coverage](#8-testing-strategy--100-coverage)
9. [AnTT Proof Strategy — 100% Coverage](#9-antt-proof-strategy--100-coverage)
10. [Security Architecture](#10-security-architecture)
11. [Memory Management](#11-memory-management)
12. [Quality Gates](#12-quality-gates)
13. [Definition of Done](#13-definition-of-done)
14. [Risk Register](#14-risk-register)
15. [Communication Protocol](#15-communication-protocol)
16. [Documentation Requirements](#16-documentation-requirements)
17. [Verification Commands](#17-verification-commands)
18. [Execution Checklist](#18-execution-checklist)
19. [Appendices](#19-appendices)

---

## 1. Executive Summary

### 1.1 Mission

Achieve **100% conformant Rant** — a self-hosting compiler and proof system where:
- **Rattle** (first half): Compiler builds itself to byte-identical fixpoint
- **AnTT** (second half): 100% of proof obligations discharged
- **Both halves**: 100% test coverage, zero warnings, zero errors

### 1.2 Non-Negotiable Requirements

| # | Requirement | Target |
|---|-------------|--------|
| 1 | **Conformance** | 100% to source specifications |
| 2 | **Unit Coverage** | **100%** — every unit tested |
| 3 | **Property Coverage** | **100%** — all invariants verified |
| 4 | **Fuzz Coverage** | **100%** — 100% grammar-branch coverage + 0 crashes across deterministic seed corpus & fixed-budget mutation schedule |
| 5 | **Chaos Coverage** | **100%** — 100% of enumerated Fault Point Registry (`F_1..F_m`) executed & passed |
| 6 | **Variant Coverage** | **100%** — 100% of enumerated Boundary Variant Registry (`V_1..V_p`) executed & passed |
| 7 | **Mutation Coverage** | **100%** — 100% of compilable, non-equivalent AST-level mutants killed (surviving equivalents require machine-checked equivalence proof) |
| 8 | **AnTT Proofs** | **100%** — 0 `admit`/holes across enumerated proof manifest + audited `TCB_AXIOMS` list |
| 9 | **Warnings** | **Zero** |
| 10 | **Errors** | **Zero** |
| 11 | **Info/Debug Output** | **Zero** (0 bytes stdout & stderr on success; structured minimal diagnostics on failure only) |
| 12 | **Security** | **100%** — trust boundaries verified |
| 13 | **Fixpoint** | **100%** — byte-identical self-compilation |

### 1.3 Principles

- **No timelines** — Focus on tasks and deliverables only
- **No MVP** — 100% conformance required
- **No partial delivery** — Complete implementation
- **No shortcuts** — All acceptance criteria must be met
- **No exceptions** — 100% means 100%

---

## 2. Vision & Goals

### 2.1 The Vision

```
Before Rant:
┌─────────────────────────────────────────────────────────────┐
│ Cargo + Rust + 32 GB RAM + Network                          │
│         │                                                   │
│         ▼                                                   │
│ Bootstrap (one-time, powerful machine)                      │
│         │                                                   │
│         ▼                                                   │
│ Rattle binary (depends on Rust toolchain)                   │
└─────────────────────────────────────────────────────────────┘

After Rant:
┌─────────────────────────────────────────────────────────────┐
│ Rant binary (self-hosted, pure Rattle + AnTT)               │
│         │                                                   │
│         ▼                                                   │
│ Runs on VMs (≤2 GB RAM), agentic workflows, offline         │
│         │                                                   │
│         ▼                                                   │
│ Self-compiles to byte-identical fixpoint                    │
└─────────────────────────────────────────────────────────────┘
```

### 2.2 Goals

| # | Goal | Measurement |
|---|------|-------------|
| 1 | **Self-hosting** | Rant builds itself to byte-identical fixpoint |
| 2 | **Zero dependencies** | No Cargo, rustup, or external tools at runtime |
| 3 | **Memory efficiency** | ≤2 GB RAM (target), based on profiling |
| 4 | **Complete verification** | 100% AnTT proof coverage |
| 5 | **Complete testing** | 100% unit/property/fuzz/chaos/variant/mutation coverage |
| 6 | **Clean output** | Zero warnings, errors, info/debug |
| 7 | **Security** | Independent external oracle verification |
| 8 | **Portability** | Runs on VMs and agentic workflows |

### 2.3 Non-Goals

- New WASM-hosted Rant compiler binary (deferred; however **No WASM Regression** on `feat/wasm-target` for `wasm32-unknown-unknown`, `wasm32-wasip1`, and `wasm64-unknown-unknown` is a mandatory guardrail per `tools/rattle-build/docs/RANT_KERNEL_PORT_SPEC.md`)
- Cross-platform Rant self-hosting (Linux x86_64 only for self-hosted `$image`; `tools/rattle-build/` remains macOS + Linux portable)
- GUI tools or IDEs
- Full antt workspace port (only $image closure)
- Timeline estimation or scheduling

---

## 3. Current State Audit

### 3.1 Repository State

| Item | Status |
|------|--------|
| **Branch** | `feat/wasm-target` @ `c35bb1bc4` (Wave 25) |
| **Tests** | `124/124` passing (26 unit + 98 integration; `0 HIGH` / `0 CRITICAL` risk) |
| **Upstream pin** | `3237c1496` — untouched |
| **rattle-build** | Pure-`std`, zero deps, `35` `src/` files, `11,689` LOC (`13,807` raw lines), `unsafe=3`, `ffi=3`, `max=49 [MEDIUM]` |
| **AnTT workspace** | 20 crates + 2 kernels |

### 3.2 FFI Seam Inventory

**Rust closure linked into $image**:

| Component | Exact `src/` Lines (`rattle@c35bb1bc4`) | Purpose / Coverage |
|-----------|----------------------------------------:|--------------------|
| Glue (`rattle/bootstrap/image/main.rs`) | 19 | Entry point |
| Facade (`rattle/compiler/antt-facade/`) | 9,525 (`13,803` incl. tests) | AnTT interface |
| `antt-appendvec` | 1,520 (`lib.rs`, `index.rs`, `reserve.rs`, `sha_ni.rs`, `tests.rs`) | Append-only arena (WP-3) |
| `antt-terms` | 19,085 | Term representation (WP-4) |
| `antt-elab` | 634,584 (`305,962` prod + `328,622` `src/tests/`) | Elaboration engine (WP-5a) |
| `antt-meter` | 509 | Resource metering (WP-5b) |
| `antt-native` | 1,685 | Native extensions (WP-5c) |
| `antt-process-sys` | 104 | Process syscalls (WP-5d) |
| `antt-text` | 45,270 | Text parsing (WP-5e) |
| `antt-judge` | 20,606 (`23,174` incl. tests) | Verification (WP-6 differential; independent Rust DDC oracle retained) |
| `antt-proved` (+ `kernel`/`store`/`wide`) | 20,056 (`20,751` incl. tests) | Proof checking (WP-6 incl. 3 nested sub-crates) |
| `antt-bytes` | 3,026 | Transitive closure (WP-5 expansion) |
| `antt-formats` | 3,759 | Transitive closure (WP-5 expansion) |
| `antt-ide` | 432 | Transitive closure (WP-5 expansion) |
| `antt-matches` | 51,939 | Transitive closure (WP-5 expansion) |
| `antt-refiner` | 59,403 | Transitive closure (WP-5 expansion) |
| `antt-tactics` | 82,756 | Transitive closure (WP-5 expansion) |
| `antt-tree` | 5,986 | Transitive closure (WP-5 expansion) |
| `antt-values` | 32,282 | Transitive closure (WP-5 expansion) |
| **Third-party** | External | `libc`, `mimalloc` (never in `antt-terms`/kernels), `serde_json` (never in kernels), `num-bigint` (never in `antt-terms`/kernels) |
| **Total (`20` transitive `antt-*` pkgs + facade)** | **992,527** (`1,040,181` incl. tests) | **Mandatory Foundation scoping baseline** |

> **Mandatory Guardrails (`tools/rattle-build/docs/RANT_KERNEL_PORT_SPEC.md`):**
> - Preserve `overflow-checks = true` (`antt/Cargo.toml:142`) and `package.antt-appendvec.debug-assertions = true` (`antt/Cargo.toml:147`, `rattle/bootstrap/image/Cargo.toml:36-37`).
> - Keep `num-bigint` out of `antt-terms` and proof kernels (`antt/Cargo.toml:42-45`).
> - Keep `tools/rattle-build/` strictly pure-`std` with zero external dependencies (`tools/rattle-build/Cargo.toml`); `rant-oracle` lives in a separate workspace/binary boundary.

### 3.3 AnTT Workspace Structure

| Category | Count | Examples |
|----------|-------|----------|
| Crates | 20 | antt, antt-appendvec, antt-elab, ... |
| Kernels | 2 | judge, proved |
| Tools | 1 | agda2antt |

**Note**: `rattle/bootstrap/image/Cargo.toml:20-25` lists 6 direct `antt-*` crates (`antt-elab`, `antt-meter`, `antt-native`, `antt-process-sys`, `antt-terms`, `antt-text`), which expand transitively to **20 `antt-*` packages** (including 3 nested `antt-proved-*` sub-crates). Foundation profiling establishes the reachable symbol closure.

---

## 4. Architecture Overview

### 4.1 Target Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Rant Compiler                            │
│  (Self-hosted, pure Rattle at runtime, zero Rust deps)      │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────────┐  ┌─────────────────┐                  │
│  │ Persistent      │  │ Obligation      │                  │
│  │ Session Arena   │  │ Scratch Arena   │                  │
│  │ (Immutable)     │  │ (Epoch-tagged)  │                  │
│  └─────────────────┘  └─────────────────┘                  │
├─────────────────────────────────────────────────────────────┤
│  Two-Arena Separation: Sound proving under memory limits    │
└─────────────────────────────────────────────────────────────┘
                              │
                              │ produces proof obligations
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                    AnTT Proof Checker                       │
│  (Separate binary/tool, not a dependency)                   │
├─────────────────────────────────────────────────────────────┤
│  • Discharges 100% of proof obligations                     │
│  • Verifies soundness                                       │
│  • Generates verification receipts                          │
└─────────────────────────────────────────────────────────────┘
                              │
                              │ verified by (out-of-process)
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                    External Audit Oracle                    │
│  (Independent AnTT judge kernel)                            │
├─────────────────────────────────────────────────────────────┤
│  • 100% independent verification                            │
│  • Self-equality ≠ soundness (enforced)                     │
│  • Anti-trusting-trust mechanism                            │
│  • Unix socket IPC with SO_PEERCRED authentication          │
└─────────────────────────────────────────────────────────────┘
```

### 4.2 Component Interaction

```
Rant Compiler (Rattle)
       │
       ├── Generates code
       │       │
       │       ▼
       │   Output binary
       │
       ├── Generates proof obligations
       │       │
       │       ▼
       │   AnTT Proof Checker (tool)
       │       │
       │       ├── Discharges obligations
       │       │
       │       └── Sends to External Oracle
       │               │
       │               ▼
       │           AnTT Judge (out-of-process)
       │               │
       │               └── Verdict: verified/unverified
       │
       └── Receives verification receipts
```

---

## 5. Two-Half Model: Rattle + AnTT

### 5.1 First Half: Rattle (Compiler)

**Purpose**: Self-hosting compiler with zero Rust dependencies at runtime.

**Components**:
- Rant compiler (pure Rattle)
- Two-arena memory separation
- FFI seam elimination
- Fixpoint verification
- Build orchestration

**Testing Requirements**:
- 100% unit test coverage
- 100% property test coverage
- 100% fuzz test coverage
- 100% chaos test coverage
- 100% variant test coverage
- 100% mutation kill rate

### 5.2 Second Half: AnTT (Proofs)

**Purpose**: Formal verification with complete proof coverage.

**Components**:
- AnTT proof checker (separate tool)
- External audit oracle (judge kernel)
- Trust kernels (judge, proved)
- Soundness proofs

**Testing Requirements**:
- 100% proof obligation coverage
- 100% soundness proof coverage
- 100% trust boundary verification

### 5.3 Integration Points

| Point | Description |
|-------|-------------|
| **Code Generation** | Rant produces output binaries |
| **Proof Generation** | Rant produces proof obligations |
| **Proof Checking** | AnTT checker discharges obligations |
| **External Verification** | Oracle independently verifies |
| **Receipt Generation** | Verification receipts produced |

---

## 6. Environment Model

### 6.1 Two Environments

```
┌─────────────────────────────────────────────────────────────┐
│ Bootstrap Environment (Powerful Machine)                    │
│ ├── Cargo allowed (one-time)                                │
│ ├── 32+ GB RAM                                              │
│ ├── Network access                                          │
│ ├── Purpose: Build self-hosted Rant binary                  │
- **Cadence:** Gate-driven (no timelines)
└─────────────────────────────────────────────────────────────┘
                              │
                              │ produces
                              ▼
┌─────────────────────────────────────────────────────────────┐
│ Runtime Environment (VMs, Agentic Workflows)                │
│ ├── Zero Cargo needed                                       │
│ ├── ≤2 GB RAM (target, based on profiling)                  │
│ ├── No network                                              │
│ ├── Pure-std only                                           │
│ ├── Purpose: Run self-hosted Rant                           │
- **Cadence:** Gate-driven (no timelines)
└─────────────────────────────────────────────────────────────┘
```

### 6.2 Environment Comparison

| Aspect | Bootstrap | Runtime |
|--------|-----------|---------|
| **Cargo** | Allowed | Not needed |
| **RAM** | No limit | ≤2 GB (target) |
| **Dependencies** | Any | Pure-std only |
| **Network** | Yes | No |
| **Output** | Normal | Zero warnings/errors |
| **Purpose** | Build Rant | Run Rant |

### 6.3 AnTT Binary Role

**AnTT is a tool, not a dependency**:
- Rant compiler does NOT link against AnTT
- AnTT binary is invoked separately for proof checking
- AnTT judge kernel runs as separate process
- This maintains independence and security

---

## 7. Work Packages — Complete

### WP-1: Two-Arena / Epoch Separation

**Owner**: Systems Architecture Team
**Priority**: 🔴 CRITICAL PATH
**Depends On**: Foundation Phase (all 60 `F-*` tasks complete)

#### Objective
Design and implement memory arena separation enabling sound proving under memory constraints.

#### Tasks

| # | Task | Deliverable |
|---|------|-------------|
| 1.1 | Analyze antt-appendvec arena usage | Usage analysis document |
| 1.2 | Design PersistentSessionArena | Data structure specification |
| 1.3 | Design ObligationScratchArena | Data structure specification |
| 1.4 | Define epoch mechanism | `arena_epoch: u64 /* non-wrapping checked_add; trap on overflow */` specification |
| 1.5 | Define promotion protocol | Protocol specification |
| 1.6 | Write AnTT soundness proofs | `proofs/TWO_ARENA_SOUNDNESS.antt` |
| 1.7 | Design trap mechanism | Trap specification |
| 1.8 | Write unit tests | `tests/two_arena_coverage.rs` |
| 1.9 | Write property tests | `tests/two_arena_property.rs` |
| 1.10 | Write chaos tests | `tests/two_arena_chaos.rs` |
| 1.11 | Write variant tests | `tests/two_arena_variant.rs` |
| 1.12 | Peer review | Review document |

#### Deliverables
1. `docs/TWO_ARENA_DESIGN.md` — Complete design
2. `proofs/TWO_ARENA_SOUNDNESS.antt` — 100% discharged
3. `docs/TWO_ARENA_API.md` — API specification
4. `tests/two_arena_coverage.rs` — 100% unit coverage
5. `tests/two_arena_property.rs` — 100% property coverage
6. `tests/two_arena_chaos.rs` — 100% chaos coverage
7. `tests/two_arena_variant.rs` — 100% variant coverage

#### Acceptance Criteria
- [ ] No dangling term indices across arena reset
- [ ] No hash-consing corruption
- [ ] No stale cross-thread Reader snapshots
- [ ] Trap on cross-epoch reference attempt
- [ ] **100% AnTT proof obligations discharged**
- [ ] **100% unit test coverage**
- [ ] **100% property test coverage**
- [ ] **100% chaos test coverage**
- [ ] **100% variant test coverage**
- [ ] Zero warnings/errors
- [ ] 100% peer review passed

---

### WP-2: External Audit Oracle (Diverse Double-Compilation / Independent Rust `judge` TCB)

**Owner**: Security/Verification Team
**Priority**: 🔴 NON-NEGOTIABLE
**Depends On**: Foundation Phase (parallel with WP-1)

#### Objective
Ensure AnTT judge kernel remains independent, out-of-process verifier of Rant proofs.

#### Tasks

| # | Task | Deliverable |
|---|------|-------------|
| 2.1 | Document trust boundary | Trust boundary document |
| 2.2 | Define verification protocol | Protocol specification |
| 2.3 | Design IPC mechanism | Unix socket specification |
| 2.4 | Implement peer authentication | SO_PEERCRED verification |
| 2.5 | Implement verification hook | Hook code |
| 2.6 | Create anti-trusting-trust tests | Test suite |
| 2.7 | Write AnTT oracle proofs | `proofs/EXTERNAL_ORACLE_SOUNDNESS.antt` |
| 2.8 | Document threat model | Threat model document |
| 2.9 | Write unit tests | `tests/oracle_soundness.rs` |
| 2.10 | Write chaos tests | `tests/oracle_chaos.rs` |
| 2.11 | Security review | Review document |

#### Deliverables
1. `docs/EXTERNAL_ORACLE_TRUST.md` — Trust boundary
2. `docs/EXTERNAL_ORACLE_PROTOCOL.md` — Protocol specification
3. `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` — Architecture
4. `rant-oracle/src/oracle_ipc.rs` — IPC implementation
5. `proofs/EXTERNAL_ORACLE_SOUNDNESS.antt` — 100% discharged
6. `tools/rattle-build/tests/oracle_soundness.rs` — 100% coverage
7. `tools/rattle-build/tests/oracle_chaos.rs` — 100% coverage
8. `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` — Threat model

#### Acceptance Criteria
- [ ] Judge kernel runs as separate process
- [ ] Rant proof verdicts independently verified
- [ ] Self-equality does not imply soundness
- [ ] Poisoned compiler detection works
- [ ] Unix socket IPC with SO_PEERCRED authentication
- [ ] **100% AnTT proof obligations discharged**
- [ ] **100% unit test coverage**
- [ ] **100% chaos test coverage**
- [ ] Zero warnings/errors
- [ ] 100% security review passed

---

### WP-3: antt-appendvec Port

**Owner**: Compiler Team A
**Priority**: 🟠 HIGH
**Depends On**: WP-1

#### Objective
Port `antt-appendvec` from Rust to Rattle, preserving memory management semantics.

#### Source Analysis

**Files**: `antt/crates/antt-appendvec/src/{lib.rs, index.rs, reserve.rs, sha_ni.rs, tests.rs}`
**Lines**: 1,520 (`lib.rs`: 420)

**Key Components**:
1. Append-only arena with `PROT_NONE` + 64 MiB `mprotect` commits
2. `Published(AtomicUsize)` for thread-safe publication
3. Lazy reservation management
4. Memory mapping via libc

#### Tasks

| # | Task | Deliverable |
|---|------|-------------|
| 3.1 | Analyze Rust source line-by-line | Analysis document |
| 3.2 | Identify libc dependencies | Dependency map |
| 3.3 | Design Rattle memory management | Design document |
| 3.4 | Port data structures | Rattle code |
| 3.5 | Port append logic | Rattle code |
| 3.6 | Port atomic publication | Rattle code |
| 3.7 | Port reservation management | Rattle code |
| 3.8 | Write unit tests | Test files |
| 3.9 | Write property tests | Test files |
| 3.10 | Write fuzz tests | Test files |
| 3.11 | Write chaos tests | Test files |
| 3.12 | Write variant tests | Test files |
| 3.13 | Write AnTT correctness proofs | `proofs/antt-appendvec/correctness.antt` |
| 3.14 | Verify behavior equivalence | Equivalence report |

#### Deliverables
1. `rattle/port/antt-appendvec/src/lib.rt`
2. `rattle/port/antt-appendvec/src/arena.rt`
3. `rattle/port/antt-appendvec/src/published.rt`
4. `rattle/port/antt-appendvec/tests/` — 100% coverage (all types)
5. `proofs/antt-appendvec/correctness.antt` — 100% discharged
6. `docs/ANTT_APPENDVEC_EQUIVALENCE.md`

#### Acceptance Criteria
- [ ] All original tests ported and passing
- [ ] Memory management semantics preserved
- [ ] Append-only invariant maintained
- [ ] Zero unaudited unsafe code (only audited `TCB_AXIOMS` mmap/mprotect shims permitted, with `overflow-checks = true` and debug-assertions preserved)
- [ ] **100% unit test coverage**
- [ ] **100% property test coverage**
- [ ] **100% fuzz test coverage**
- [ ] **100% chaos test coverage**
- [ ] **100% variant test coverage**
- [ ] **100% mutation kill rate**
- [ ] **100% AnTT proof obligations discharged**
- [ ] Behavior equivalence verified
- [ ] Zero warnings/errors

---

### WP-4: antt-terms Port

**Owner**: Compiler Team B
**Priority**: 🟠 HIGH
**Depends On**: WP-3

#### Objective
Port `antt-terms` from Rust to Rattle, preserving hash-consing and interning.

#### Source Analysis

**File**: `antt/crates/antt-terms/src/lib.rs`
**Lines**: ~5,000

**Key Components**:
1. Term representation (variables, applications, abstractions)
2. Hash-consing for structural sharing
3. Interning mechanism
4. Dependence on antt-appendvec

#### Tasks

| # | Task | Deliverable |
|---|------|-------------|
| 4.1 | Analyze Rust source | Analysis document |
| 4.2 | Identify hash-consing algorithm | Algorithm documentation |
| 4.3 | Design Rattle term representation | Design document |
| 4.4 | Port term types | Rattle code |
| 4.5 | Port hash-consing | Rattle code |
| 4.6 | Port interning | Rattle code |
| 4.7 | Integrate with appendvec port | Integration code |
| 4.8 | Write unit tests | Test files |
| 4.9 | Write property tests | Test files |
| 4.10 | Write fuzz tests | Test files |
| 4.11 | Write variant tests | Test files |
| 4.12 | Write AnTT correctness proofs | `proofs/antt-terms/correctness.antt` |
| 4.13 | Verify equivalence | Equivalence report |

#### Deliverables
1. `rattle/port/antt-terms/src/lib.rt`
2. `rattle/port/antt-terms/src/term.rt`
3. `rattle/port/antt-terms/src/hashcons.rt`
4. `rattle/port/antt-terms/src/intern.rt`
5. `rattle/port/antt-terms/tests/` — 100% coverage (all types)
6. `proofs/antt-terms/correctness.antt` — 100% discharged
7. `docs/ANTT_TERMS_EQUIVALENCE.md`

#### Acceptance Criteria
- [ ] All original tests ported and passing
- [ ] Hash-consing invariants preserved
- [ ] Interning works correctly
- [ ] Integration with WP-3
- [ ] **100% unit test coverage**
- [ ] **100% property test coverage**
- [ ] **100% fuzz test coverage**
- [ ] **100% variant test coverage**
- [ ] **100% mutation kill rate**
- [ ] **100% AnTT proof obligations discharged**
- [ ] Behavior equivalence verified
- [ ] Zero warnings/errors

---

### WP-5: Remaining Crates Port (5 crates)

**Owner**: Compiler Teams C, D, E
**Priority**: 🟡 MEDIUM
**Depends On**: WP-4

#### Sub-Work Packages

##### WP-5a: antt-elab Port
**Owner**: Compiler Team C
**Lines**: ~8,000

**Tasks**:
1. Analyze elaboration engine source
2. Port type checking logic
3. Port constraint solving
4. Write all test types (unit, property, fuzz, variant)
5. Write AnTT correctness proofs
6. Verify equivalence

**Deliverables**:
- `rattle/port/antt-elab/src/lib.rt`
- `rattle/port/antt-elab/tests/` — 100% coverage (all types)
- `proofs/antt-elab/correctness.antt` — 100% discharged
- `docs/ANTT_ELAB_EQUIVALENCE.md`

##### WP-5b: antt-meter Port
**Owner**: Compiler Team D
**Lines**: ~3,000

**Tasks**:
1. Analyze resource metering source
2. Port metering logic
3. Write all test types
4. Write AnTT correctness proofs
5. Verify equivalence

**Deliverables**:
- `rattle/port/antt-meter/src/lib.rt`
- `rattle/port/antt-meter/tests/` — 100% coverage (all types)
- `proofs/antt-meter/correctness.antt` — 100% discharged
- `docs/ANTT_METER_EQUIVALENCE.md`

##### WP-5c: antt-native Port
**Owner**: Compiler Team E
**Lines**: ~4,000

**Tasks**:
1. Analyze native extensions source
2. Port FFI logic
3. Write all test types
4. Write AnTT correctness proofs
5. Verify equivalence

**Deliverables**:
- `rattle/port/antt-native/src/lib.rt`
- `rattle/port/antt-native/tests/` — 100% coverage (all types)
- `proofs/antt-native/correctness.antt` — 100% discharged
- `docs/ANTT_NATIVE_EQUIVALENCE.md`

##### WP-5d: antt-process-sys Port
**Owner**: Compiler Team D
**Lines**: ~2,000

**Tasks**:
1. Analyze process syscalls source
2. Port system interface
3. Write all test types
4. Write AnTT correctness proofs
5. Verify equivalence

**Deliverables**:
- `rattle/port/antt-process-sys/src/lib.rt`
- `rattle/port/antt-process-sys/tests/` — 100% coverage (all types)
- `proofs/antt-process-sys/correctness.antt` — 100% discharged
- `docs/ANTT_PROCESS_SYS_EQUIVALENCE.md`

##### WP-5e: antt-text Port
**Owner**: Compiler Team C
**Lines**: ~3,000

**Tasks**:
1. Analyze text parsing source
2. Port parser logic
3. Write all test types
4. Write AnTT correctness proofs
5. Verify equivalence

**Deliverables**:
- `rattle/port/antt-text/src/lib.rt`
- `rattle/port/antt-text/tests/` — 100% coverage (all types)
- `proofs/antt-text/correctness.antt` — 100% discharged
- `docs/ANTT_TEXT_EQUIVALENCE.md`

#### Common Acceptance Criteria (per crate)
- [ ] 100% analysis complete
- [ ] 100% logic ported
- [ ] **100% unit test coverage**
- [ ] **100% property test coverage**
- [ ] **100% fuzz test coverage** (where applicable)
- [ ] **100% chaos test coverage** (where applicable)
- [ ] **100% variant test coverage**
- [ ] **100% mutation kill rate**
- [ ] **100% AnTT proof obligations discharged**
- [ ] 100% equivalence verified
- [ ] Zero warnings/errors

---

### WP-6: Kernel Port (judge, proved)

**Owner**: Verification Team
**Priority**: 🔴 CRITICAL
**Depends On**: WP-2, WP-5

#### Objective
Port trust kernels to Rattle while maintaining out-of-process independence.

#### Source Analysis

**Files**:
- `antt/kernels/judge/src/lib.rs`
- `antt/kernels/proved/src/lib.rs`

**Key Components**:
1. Verification logic
2. Trust boundary enforcement
3. Proof checking
4. Out-of-process execution model

#### Tasks

| # | Task | Deliverable |
|---|------|-------------|
| 6.1 | Analyze judge kernel source | Analysis document |
| 6.2 | Analyze proved kernel source | Analysis document |
| 6.3 | Design Rattle kernel equivalents | Design document |
| 6.4 | Port judge verification logic | Rattle code |
| 6.5 | Port proved kernel logic | Rattle code |
| 6.6 | Maintain out-of-process execution | IPC code |
| 6.7 | Write unit tests | Test files |
| 6.8 | Write property tests | Test files |
| 6.9 | Write chaos tests | Test files |
| 6.10 | Write AnTT kernel proofs | `proofs/kernels/soundness.antt` |
| 6.11 | Verify trust boundary | Security review |
| 6.12 | Integrate with oracle protocol | Integration code |

#### Deliverables
1. `rattle/port/kernels/judge/src/lib.rt`
2. `rattle/port/kernels/proved/src/lib.rt`
3. `rattle/port/kernels/tests/` — 100% coverage (all types)
4. `proofs/kernels/soundness.antt` — 100% discharged
5. `docs/KERNEL_TRUST_BOUNDARY.md`

#### Acceptance Criteria
- [ ] Kernels run as separate processes
- [ ] Verification logic preserved
- [ ] Trust boundary intact
- [ ] Independent of Rant compiler
- [ ] **100% unit test coverage**
- [ ] **100% property test coverage**
- [ ] **100% chaos test coverage**
- [ ] **100% AnTT proof obligations discharged**
- [ ] Security review passed
- [ ] Zero warnings/errors

---

### WP-7: Fixpoint Verification

**Owner**: QA Team
**Priority**: 🟢 FINAL
**Depends On**: All previous WPs

#### Objective
Verify byte-identical self-hosting fixpoint.

#### Tasks

| # | Task | Deliverable |
|---|------|-------------|
| 7.1 | Build Rant v1 using bootstrap | Build log |
| 7.2 | Build Rant v2 using Rant v1 | Build log |
| 7.3 | Build Rant v3 using Rant v2 | Build log |
| 7.4 | Compare v2 and v3 binaries | Diff output |
| 7.5 | Write AnTT fixpoint proof | `proofs/FIXPOINT_SOUNDNESS.antt` |
| 7.6 | Create regression test suite | Test files |
| 7.7 | Performance benchmarking | Benchmark report |
| 7.8 | Security audit | Audit report |
| 7.9 | Memory profiling | Profiling report |

#### Deliverables
1. `docs/FIXPOINT_VERIFICATION.md`
2. `proofs/FIXPOINT_SOUNDNESS.antt` — 100% discharged
3. `tools/rattle-build/tests/fixpoint.rs`
4. `docs/BENCHMARK_REPORT.md`
5. `docs/SECURITY_AUDIT.md`
6. `docs/MEMORY_PROFILING_REPORT.md`

#### Acceptance Criteria
- [ ] Stage N ≡ Stage N+1 (byte-identical)
- [ ] All tests passing
- [ ] RAM ≤2 GB verified (or documented actual)
- [ ] Zero security vulnerabilities
- [ ] **100% AnTT proof obligations discharged**
- [ ] **100% unit test coverage**
- [ ] Performance targets met
- [ ] Zero warnings/errors

---

## 8. Testing Strategy — 100% Coverage

### 8.1 Testing Pyramid

```
         /\
        /  \     AnTT Proofs (100%)
       /____\    Formal verification
      /      \
     /        \   Chaos Tests (100%)
    /          \  Fault injection
   /____________\
  /              \ Variant Tests (100%)
 /                \ Edge cases
/__________________\
/                  \ Property Tests (100%)
/                    \ Invariants
/______________________\
/                      \ Fuzz Tests (100%)
/                        \ Random inputs
/__________________________\
/                            \ Unit Tests (100%)
/                              \ Every unit
/________________________________\
```

### 8.2 Test Type Requirements

| Test Type | Coverage | Purpose | Implementation |
|-----------|----------|---------|----------------|
| **Unit Tests** | 100% | Every unit tested | `#[test]` functions |
| **Property Tests** | 100% | Invariants hold | Custom generators |
| **Fuzz Tests** | 100% | Random/malformed inputs | Custom mutators |
| **Chaos Tests** | 100% | Fault injection | Fault injection points |
| **Variant Tests** | 100% | Edge cases | Input variations |
| **Mutation Tests** | 100% kill rate | Test effectiveness | Mutant analysis |
| **AnTT Proofs** | 100% | Formal verification | AnTT obligations |

### 8.3 Pure-Std Testing Frameworks

Since runtime requires pure-std (zero dependencies), custom frameworks are used:

```rust
// Property testing framework
pub struct PropertyTest<Input> {
    name: String,
    generator: fn() -> Input,
    check: fn(Input) -> bool,
    iterations: usize,
}

impl<Input: std::fmt::Debug> PropertyTest<Input> {
    pub fn run(&self) -> TestResult {
        for i in 0..self.iterations {
            let input = (self.generator)();
            if !(self.check)(input) {
                return TestResult::Failure {
                    iteration: i,
                    input: format!("{:?}", input),
                };
            }
        }
        TestResult::Pass
    }
}

// Fuzzing framework
pub struct Fuzzer {
    target: fn(&[u8]),
    iterations: usize,
    seed: Vec<u8>,
}

impl Fuzzer {
    pub fn run(&self) -> TestResult {
        for i in 0..self.iterations {
            let mutated = self.mutate(&self.seed, i);
            let result = std::panic::catch_unwind(|| (self.target)(&mutated));
            if result.is_err() {
                return TestResult::Crash {
                    iteration: i,
                    input: mutated,
                };
            }
        }
        TestResult::Pass
    }

    fn mutate(&self, seed: &[u8], iteration: usize) -> Vec<u8> {
        // Simple mutation: flip bits, insert, delete
        let mut data = seed.to_vec();
        if data.is_empty() {
            data.push(iteration as u8);
        } else {
            let idx = iteration % data.len();
            data[idx] = data[idx].wrapping_add(1);
        }
        data
    }
}

// Chaos engineering framework
pub enum Fault {
    NetworkFailure,
    DiskFull,
    OutOfMemory,
    RaceCondition,
    Timeout,
    CorruptedData,
}

pub fn inject_fault(fault: Fault) {
    match fault {
        Fault::NetworkFailure => { /* simulate */ }
        Fault::DiskFull => { /* simulate */ }
        Fault::OutOfMemory => { /* simulate */ }
        Fault::RaceCondition => { /* simulate */ }
        Fault::Timeout => { /* simulate */ }
        Fault::CorruptedData => { /* simulate */ }
    }
}

pub fn remove_fault(fault: Fault) {
    // Cleanup after fault injection
}

// Mutation testing framework
pub struct Mutant {
    pub file: String,
    pub line: usize,
    pub original: String,
    pub mutated: String,
    pub killed: bool,
}

pub fn generate_mutants(source: &str) -> Vec<Mutant> {
    let mut mutants = Vec::new();
    for (line_num, line) in source.lines().enumerate() {
        // Mutation operators: remove, replace, insert
        if line.contains("+") {
            mutants.push(Mutant {
                file: "source".to_string(),
                line: line_num + 1,
                original: line.to_string(),
                mutated: line.replace("+", "-"),
                killed: false,
            });
        }
        if line.contains("-") {
            mutants.push(Mutant {
                file: "source".to_string(),
                line: line_num + 1,
                original: line.to_string(),
                mutated: line.replace("-", "+"),
                killed: false,
            });
        }
    }
    mutants
}

pub fn run_mutation_tests(source: &str, tests: &[Test]) -> MutationReport {
    let mutants = generate_mutants(source);
    let mut report = MutationReport::new();

    for mut_mutant in mutants {
        let killed = tests.iter().any(|test| {
            // Apply mutant and run test
            run_test_with_mutant(test, &mut_mutant) == TestResult::Failure
        });
        report.add_mutant(mut_mutant, killed);
    }

    report
}
```

### 8.4 Test Coverage Requirements

| Component | Unit | Property | Fuzz | Chaos | Variant | Mutation |
|-----------|------|----------|------|-------|---------|----------|
| WP-1 (Two-arena) | 100% | 100% | N/A | 100% | 100% | 100% |
| WP-2 (Oracle) | 100% | N/A | N/A | 100% | N/A | 100% |
| WP-3 (appendvec) | 100% | 100% | 100% | N/A | N/A | 100% |
| WP-4 (terms) | 100% | 100% | 100% | N/A | 100% | 100% |
| WP-5 (crates) | 100% | 100% | 100% | 100% | 100% | 100% |
| WP-6 (kernels) | 100% | 100% | N/A | 100% | N/A | 100% |
| WP-7 (fixpoint) | 100% | N/A | N/A | N/A | N/A | 100% |

**N/A**: Not applicable for this component type.

---

## 9. AnTT Proof Strategy — 100% Coverage

### 9.1 Proof Obligation Coverage

Every work package must produce AnTT proofs for:

| WP | Proof File | Proof Scope |
|----|------------|-------------|
| WP-1 | `proofs/TWO_ARENA_SOUNDNESS.antt` | Arena invariants, epoch safety, trap mechanism |
| WP-2 | `proofs/EXTERNAL_ORACLE_SOUNDNESS.antt` | Oracle independence, trust boundary, authentication |
| WP-3 | `proofs/antt-appendvec/correctness.antt` | Append-only invariant, atomic publication, memory safety |
| WP-4 | `proofs/antt-terms/correctness.antt` | Hash-consing correctness, interning uniqueness |
| WP-5a | `proofs/antt-elab/correctness.antt` | Elaboration correctness, type checking |
| WP-5b | `proofs/antt-meter/correctness.antt` | Metering accuracy, resource accounting |
| WP-5c | `proofs/antt-native/correctness.antt` | FFI correctness, native interface |
| WP-5d | `proofs/antt-process-sys/correctness.antt` | Syscall correctness, process interface |
| WP-5e | `proofs/antt-text/correctness.antt` | Parser correctness, text handling |
| WP-6 | `proofs/kernels/soundness.antt` | Kernel verification, trust boundary |
| WP-7 | `proofs/FIXPOINT_SOUNDNESS.antt` | Fixpoint determinism, byte-identity |

### 9.2 AnTT Proof Requirements

Each proof file must:
- [ ] **100%** of proof obligations discharged
- [ ] **100%** use AnTT tactics appropriately
- [ ] **100%** pass AnTT checker
- [ ] **100%** be independently verifiable
- [ ] **100%** documented with comments
- [ ] **100%** cover all invariants

### 9.3 Proof Verification

```bash
# Verify all AnTT proofs
cd /workspace/rattle
antt check --no-cache proofs/

# Expected output:
# <file>: <N> declaration(s) admitted (0 rejected, 0 with holes — exact `antt-cli/src/lib.rs:2425` format)
```

### 9.4 Proof Structure

Each proof file follows this structure:

```antt
-- Proof file header
-- Component: [Component Name]
-- Purpose: [What is being proven]
-- invariants: [List of invariants]

-- Import required modules
from AnTT.Prelude use *
from Component.Module use *

-- Invariant 1: [Description]
theorem invariant_1 : [Formal statement]
invariant_1 = [Proof]

-- Invariant 2: [Description]
theorem invariant_2 : [Formal statement]
invariant_2 = [Proof]

-- ... (all invariants proven)

-- Soundness theorem: [Overall soundness]
theorem soundness : [Overall formal statement]
soundness = [Proof using all invariants]
```

---

## 10. Security Architecture

### 10.1 External Oracle Design

```
┌─────────────────────────────────────────────────────────────┐
│                    Rant Compiler                            │
│  (Client)                                                   │
├─────────────────────────────────────────────────────────────┤
│  • Generates proof obligations                              │
│  • Connects to oracle via Unix socket                       │
│  • Authenticates using SO_PEERCRED                          │
│  • Sends obligations for verification                       │
│  • Receives verdicts                                        │
└──────────────────────┬──────────────────────────────────────┘
                       │ Unix Domain Socket
                       │ (SO_PEERCRED authentication)
                       ▼
┌─────────────────────────────────────────────────────────────┐
│                    AnTT Judge Oracle                        │
│  (Server, out-of-process)                                   │
├─────────────────────────────────────────────────────────────┤
│  • Independent verification                                 │
│  • Receives obligations from clients                        │
│  • Verifies using AnTT proof checker                        │
│  • Returns verdicts (verified/unverified)                   │
│  • Maintains audit trail                                    │
└─────────────────────────────────────────────────────────────┘
```

### 10.2 IPC Mechanism

**Selected**: Unix Domain Sockets with SO_PEERCRED

**Rationale**:
- Kernel-enforced peer credentials
- No shared secrets required
- Process identity verification
- Bidirectional communication
- Low overhead

### 10.3 Authentication Protocol

```
1. Rant Compiler connects to Unix socket
2. Oracle calls getsockopt(SO_PEERCRED) to get client PID
3. Oracle uses `SO_PEERCRED` **only** for local UID access control on a `0600` socket inside a `0700` dir (never as binary attestation); authoritative verification runs over a parent-spawned anonymous `socketpair` against a **Diverse Double-Compiled / pinned upstream Rust `judge` binary** (compiled outside Rant) with cryptographic proof-receipt verification
4. If verified: accept connection, proceed with protocol
5. If not verified: reject connection, log attempt
```

### 10.4 Message Protocol

**Message Format**: Length-prefixed JSON
```
[4-byte big-endian u32 length, max 16 MiB][JSON payload]
```

**Client → Server Messages**:
```
OBLIGATION: {
  "type": "obligation",
  "id": "uuid",
  "proof_file": "path/to/proof.antt",
  "obligation": "serialized obligation",
  "nonce": "random-uuid"
}

VERIFY: {
  "type": "verify",
  "proof_file": "path/to/proof.antt",
  "nonce": "random-uuid"
}

PING: {
  "type": "ping",
  "nonce": "random-uuid"
}
```

**Server → Client Messages**:
```
VERIFIED: {
  "type": "verified",
  "obligation_id": "uuid",
  "receipt": "verification-receipt-hash",
  "nonce": "random-uuid"
}

UNVERIFIED: {
  "type": "unverified",
  "obligation_id": "uuid",
  "reason": "error description",
  "nonce": "random-uuid"
}

ERROR: {
  "type": "error",
  "code": "error-code",
  "message": "error description",
  "nonce": "random-uuid"
}

PONG: {
  "type": "pong",
  "nonce": "random-uuid"
}
```

**Error Handling**:
- Malformed messages: Server responds with ERROR, closes connection
- Invalid nonce: Server responds with ERROR (replay protection)
- Timeout: Client retries up to 3 times, then fails
- Connection loss: Client reconnects with exponential backoff

### 10.5 Threat Model

| Attack Vector | Description | Mitigation |
|---------------|-------------|------------|
| **Process spoofing** | Malicious process impersonates Rant | SO_PEERCRED verification |
| **Message injection** | Malicious messages to oracle | Message format validation, length prefix checking, JSON schema validation |
| **Malformed messages** | Invalid JSON, wrong length prefix | Server responds with ERROR, closes connection |
| **Oracle compromise** | Oracle binary replaced | Binary integrity check (SHA-256) |
| **Denial of service** | Oracle unavailable | Explicit timeout (ms) + **strict fail-closed** verdict (`UNVERIFIED` / non-zero exit; never fail-open) |
| **Information leakage** | Proof data exposed | Encrypted channel (optional) |
| **Replay attack** | Old messages replayed | Nonce/timestamp in messages, server tracks seen nonces in a bounded table with TTL and **reject-on-full** (never evict active nonces to re-open replay) |

### 10.6 Security Requirements

- [ ] Unix socket with SO_PEERCRED authentication
- [ ] Message format validation
- [ ] Binary integrity checking
- [ ] Timeout handling (DoS protection)
- [ ] Audit trail logging
- [ ] Security review passed

---

## 11. Memory Management

### 11.1 Two-Arena Design

#### PersistentSessionArena
- **Purpose**: Immutable interned symbols, exported contracts, universes, stdlib terms
- **Lifecycle**: Never reset during session
- **Access**: Read-only after publication
- **Thread Safety**: Atomic publication via `Published(AtomicUsize)`

#### ObligationScratchArena
- **Purpose**: Bump-allocated scratch terms and witness nodes
- **Lifecycle**: Reset per proof obligation
- **Epoch tag**: `arena_epoch: u64 /* non-wrapping checked_add; trap on overflow */` — traps on stale references
- **Access**: Read-write during obligation, immutable after

#### Promotion Protocol
```
Scratch term → (deep-copy) → PersistentSessionArena → (atomic CAS / sharded-lock deduplicated re-intern with Acquire/Release on `Published(AtomicUsize)`)
```

#### Trap Mechanism
- Any scratch reference accessed after epoch reset → immediate trap
- Prevents dangling term indices
- Prevents hash-consing corruption
- Prevents stale cross-thread snapshots

### 11.2 Memory Invariants

| Invariant | Description | Proof |
|-----------|-------------|-------|
| **Immutability** | PersistentSessionArena never modified after publication | AnTT proof |
| **Epoch Safety** | Scratch references valid only within epoch | AnTT proof |
| **No Dangling** | No term indices reference freed memory | AnTT proof |
| **Hash-Consing** | Structural sharing preserved | AnTT proof |
| **Thread Safety** | Atomic publication, no races | AnTT proof |

### 11.3 Memory Targets

| Operation | Target RAM | Measurement |
|-----------|------------|-------------|
| Small crate build | To be determined by profiling | `/usr/bin/time -v` |
| Medium crate build | To be determined by profiling | `/usr/bin/time -v` |
| Large crate build | ≤2 GB (target) | `/usr/bin/time -v` |
| Proof checking | To be determined by profiling | AnTT profiler |
| Incremental build | To be determined by profiling | `/usr/bin/time -v` |

**Memory Profiling Plan** (Foundation Phase):
1. Profile current AnTT proof checking memory usage
2. Profile current Rattle compiler build memory usage
3. Profile bootstrap stages memory usage
4. Identify top memory consumers
5. Measure per-proof-obligation memory
6. Measure arena memory usage
7. Document baselines in `docs/MEMORY_BASELINE.md`
8. Derive realistic targets from baselines
9. Confirm targets in `docs/TARGET_CONFIRMATION.md`

---

## 12. Quality Gates

### Gate 1: Design Review
**When**: After WP-1, WP-2 complete

**Criteria**:
- [ ] Two-arena design reviewed by 2+ peers
- [ ] **100% AnTT soundness proofs pass**
- [ ] Threat model reviewed by security team
- [ ] IPC architecture reviewed
- [ ] **Decision**: GO or NO-GO

### Gate 2: Core Port Review
**When**: After WP-3, WP-4 complete

**Criteria**:
- [ ] antt-appendvec port code reviewed
- [ ] antt-terms port code reviewed
- [ ] **100% unit tests passing**
- [ ] **100% AnTT proofs passing**
- [ ] Behavior equivalence verified
- [ ] **Decision**: GO or NO-GO

### Gate 3: Integration Review
**When**: After WP-5 complete

**Criteria**:
- [ ] All 5 crate ports reviewed
- [ ] **100% unit tests passing**
- [ ] **100% AnTT proofs passing**
- [ ] No regressions
- [ ] **Decision**: GO or NO-GO

### Gate 4: Security Review
**When**: After WP-6 complete

**Criteria**:
- [ ] Kernel trust boundary verified
- [ ] **100% AnTT kernel proofs passing**
- [ ] External oracle integration tested
- [ ] Security audit passed
- [ ] **Decision**: GO or NO-GO

### Gate 5: Final Validation
**When**: After WP-7 complete

**Criteria**:
- [ ] Fixpoint byte-identical
- [ ] **100% AnTT fixpoint proof passing**
- [ ] **100% unit test coverage**
- [ ] **100% AnTT proof coverage**
- [ ] All quality metrics met
- [ ] **Decision**: DEPLOY or HOLD

---

## 13. Definition of Done

A work package is **Done** when ALL of these are met:

### Conformance — 100%
- [ ] Conforms to source specifications
- [ ] All tasks completed
- [ ] All deliverables produced

### Unit Testing — 100%
- [ ] **100% line coverage**
- [ ] All tests passing
- [ ] Property tests included
- [ ] Regression tests added

### Advanced Testing — 100%
- [ ] **100% property test coverage**
- [ ] **100% fuzz test coverage** (where applicable)
- [ ] **100% chaos test coverage** (where applicable)
- [ ] **100% variant test coverage** (where applicable)
- [ ] **100% mutation kill rate**

### AnTT Proofs — 100%
- [ ] **100% proof obligations discharged**
- [ ] AnTT checker passes
- [ ] Proofs independently verifiable
- [ ] Proofs documented

### Code Quality — Zero Output
- [ ] **Zero warnings**
- [ ] **Zero errors**
- [ ] **Zero info/debug output** (on success)
- [ ] Zero unsafe (unless allowed)
- [ ] Style compliant

### Security — 100%
- [ ] Trust boundary verified
- [ ] Security review passed
- [ ] Threat model updated

### Documentation — 100%
- [ ] Doc comments complete
- [ ] Design docs updated
- [ ] API docs complete

### Review — 100%
- [ ] Code review (2+ reviewers)
- [ ] Feedback incorporated
- [ ] Approval obtained

**If ANY item is not met, the work package is NOT complete.**

---

## 14. Risk Register

| ID | Risk | Likelihood | Impact | Mitigation | Owner |
|----|------|------------|--------|------------|-------|
| R1 | Two-arena design unsound | Medium | Critical | Formal proof review, peer review | WP-1 |
| R2 | Port introduces bugs | Medium | High | Comprehensive testing, equivalence checks | WP-3/4/5 |
| R3 | External oracle compromised | Low | Critical | Independent review, threat model | WP-2 |
| R4 | Fixpoint not byte-identical | Low | High | Debug profile, deterministic builds | WP-7 |
| R5 | RAM target not met | Medium | High | Iterative optimization, profiling | All |
| R6 | Upstream changes | Low | Medium | Pin to 3237c1496, monitor | All |
| R7 | Team capacity insufficient | Medium | Medium | Prioritize critical path | Coordinator |
| R8 | Scope creep | Medium | Medium | Strict WP boundaries | Coordinator |
| R9 | Testing framework insufficient | Medium | High | Validate frameworks early | Systems |
| R10 | Security architecture flawed | Low | Critical | Security review, threat modeling | WP-2 |

---

## 15. Communication Protocol

### 15.1 Status Reporting

**Gate-Transition Status** (async, event-driven — no calendar cadence):
```markdown
## Gate-Transition Status — [Team Name] — [Gate ID]

**Completed**:
- [Task 1]
- [Task 2]

**In Progress**:
- [Task 3]

**Blocked**:
- [Blocker 1] — [Impact]

**Next**:
- [Task 4]
```

**Summary** (periodic):
```markdown
## Summary — [Team Name] — [Period]

**Progress**:
- WP-X: [X]% complete
- Tests: [N/N] passing
- Coverage: [X]%
- Blockers: [N]

**Metrics**:
- Lines ported: [N]
- Test coverage: [X]%
- RAM usage: [X] MB
- AnTT proofs: [N/N] discharged
```

### 15.2 Escalation

| Severity | Response | Contact |
|----------|----------|---------|
| 🔴 Critical | Immediate | Coordinator |
| 🟠 High | Prompt | Team Lead |
| 🟡 Medium | Standard | Team |
| 🟢 Low | Async | Team |

### 15.3 Decision Log

All architectural decisions must be logged:
```markdown
## Decision: [Title]
**Date**: [Date]
**Deciders**: [Names]
**Context**: [Why decision needed]
**Options Considered**: [A, B, C]
**Decision**: [Chosen option]
**Rationale**: [Why]
**Consequences**: [Impact]
```

---

## 16. Documentation Requirements

### 16.1 Required Documents

| Document | Owner | Purpose |
|----------|-------|---------|
| `docs/TWO_ARENA_DESIGN.md` | WP-1 | Two-arena design specification |
| `docs/TWO_ARENA_SOUNDNESS.md` | WP-1 | Soundness proof documentation |
| `docs/TWO_ARENA_API.md` | WP-1 | API specification |
| `docs/EXTERNAL_ORACLE_TRUST.md` | WP-2 | Trust boundary documentation |
| `docs/EXTERNAL_ORACLE_PROTOCOL.md` | WP-2 | Protocol specification |
| `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` | WP-2 | Architecture document |
| `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` | WP-2 | Threat model |
| `docs/ANTT_APPENDVEC_EQUIVALENCE.md` | WP-3 | Equivalence report |
| `docs/ANTT_TERMS_EQUIVALENCE.md` | WP-4 | Equivalence report |
| `docs/ANTT_*_EQUIVALENCE.md` | WP-5 | Equivalence reports (5) |
| `docs/KERNEL_TRUST_BOUNDARY.md` | WP-6 | Trust boundary documentation |
| `docs/FIXPOINT_VERIFICATION.md` | WP-7 | Fixpoint verification |
| `docs/BENCHMARK_REPORT.md` | WP-7 | Performance benchmarks |
| `docs/SECURITY_AUDIT.md` | WP-7 | Security audit |
| `docs/MEMORY_PROFILING_REPORT.md` | WP-7 | Memory profiling |
| `docs/MEMORY_BASELINE.md` | Foundation | Memory baseline |
| `docs/TESTING_STRATEGY.md` | Foundation | Testing strategy |
| `docs/TARGET_CONFIRMATION.md` | Foundation | Target confirmation |
| `docs/DELIVERY_PLAN.md` | Foundation | Delivery plan |
| `docs/TEAM_CAPACITY_ASSESSMENT.md` | Foundation | Capacity assessment |

### 16.2 Documentation Standards

- **Format**: Markdown (.md)
- **Location**: `docs/` directory (or specified path)
- **Naming**: `UPPERCASE_WITH_UNDERSCORES.md`
- **Review**: Required before completion
- **Maintenance**: Updated on changes
- **Cross-references**: Link to related documents

---

## 17. Verification Commands

### 17.1 Build Verification (Zero Output)

```bash
# Must produce zero warnings/errors
set -euo pipefail
RUSTFLAGS="-D warnings" cargo build --release --offline --locked --quiet --manifest-path tools/rattle-build/Cargo.toml
# Expected: no output
```

### 17.2 Test Verification

```bash
# All tests must pass with zero warnings
set -euo pipefail
RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path tools/rattle-build/Cargo.toml
# Expected: no output (all passed)
```

### 17.3 AnTT Proof Verification

```bash
# All AnTT proofs must pass
antt check --no-cache tools/rattle-build/proofs/ 2>&1
# Expected: "<file>: <N> declaration(s) admitted (0 rejected, 0 with holes — exact `antt-cli/src/lib.rs:2425` format)"
```

### 17.4 Coverage Verification

```bash
# Unit coverage must be 100%
cargo llvm-cov --offline --locked --manifest-path tools/rattle-build/Cargo.toml --fail-under-lines 100
# Expected: 100%
```

### 17.5 Fixpoint Verification

```bash
# Stage N must be byte-identical to Stage N+1
./tools/rattle-build/target/release/rattle-build verify-fixpoint --stage4 <stage4_dir> --stage5 <stage5_dir>
# Expected: no output (identical)
```

### 17.6 Memory Verification

```bash
# Measure RAM usage
/usr/bin/time -v ./tools/rattle-build/target/release/rattle-build build --manifest-path <crate_manifest>
# Check: Maximum resident set size within target
```

### 17.7 Security Verification

```bash
# Verify oracle authentication
# Post-WP-2 (rant-oracle binary): ./rant-oracle test-auth
# Expected: authentication successful

# Verify oracle independence
# Post-WP-2 (rant-oracle binary): ./rant-oracle test-ddc-independence
# Expected: independent verification confirmed
```

---

## 18. Execution Checklist

### Foundation Phase (Prerequisite for all WPs)
- [ ] Memory profiling complete
- [ ] `docs/MEMORY_BASELINE.md` created
- [ ] IPC mechanism selected and specified
- [ ] `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` created
- [ ] `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` created
- [ ] Testing frameworks implemented
- [ ] Frameworks validated on sample
- [ ] `docs/TESTING_STRATEGY.md` created
- [ ] 100% targets confirmed
- [ ] `docs/TARGET_CONFIRMATION.md` created
- [ ] Delivery plan created
- [ ] `docs/DELIVERY_PLAN.md` created
- [ ] Team capacity assessed
- [ ] `docs/TEAM_CAPACITY_ASSESSMENT.md` created
- [ ] **Foundation Phase Complete**

**Note**: Foundation phase must complete before any WP begins. WP-1 design tasks are part of foundation, not separate.

### Design & Security
- [ ] WP-1: Two-arena design complete
- [ ] WP-1: **100% AnTT proofs pass**
- [ ] WP-1: **100% unit coverage**
- [ ] WP-1: **100% property coverage**
- [ ] WP-1: **100% chaos coverage**
- [ ] WP-1: **100% variant coverage**
- [ ] WP-2: Oracle protocol defined
- [ ] WP-2: **100% AnTT proofs pass**
- [ ] WP-2: **100% unit coverage**
- [ ] WP-2: **100% chaos coverage**
- [ ] **Gate 1**: Passed

### Core Ports
- [ ] WP-3: antt-appendvec ported
- [ ] WP-3: **100% unit coverage**
- [ ] WP-3: **100% property coverage**
- [ ] WP-3: **100% fuzz coverage**
- [ ] WP-3: **100% mutation kill rate**
- [ ] WP-3: **100% AnTT proofs pass**
- [ ] WP-4: antt-terms ported
- [ ] WP-4: **100% unit coverage**
- [ ] WP-4: **100% property coverage**
- [ ] WP-4: **100% fuzz coverage**
- [ ] WP-4: **100% variant coverage**
- [ ] WP-4: **100% mutation kill rate**
- [ ] WP-4: **100% AnTT proofs pass**
- [ ] **Gate 2**: Passed

### Remaining Ports
- [ ] WP-5a: antt-elab + all test types + proofs
- [ ] WP-5b: antt-meter + all test types + proofs
- [ ] WP-5c: antt-native + all test types + proofs
- [ ] WP-5d: antt-process-sys + all test types + proofs
- [ ] WP-5e: antt-text + all test types + proofs
- [ ] **Gate 3**: Passed

### Kernels & Verification
- [ ] WP-6: judge kernel ported
- [ ] WP-6: proved kernel ported
- [ ] WP-6: **100% unit coverage**
- [ ] WP-6: **100% property coverage**
- [ ] WP-6: **100% chaos coverage**
- [ ] WP-6: **100% AnTT proofs pass**
- [ ] **Gate 4**: Passed

### Final Validation
- [ ] WP-7: Fixpoint verified (byte-identical)
- [ ] WP-7: **100% AnTT fixpoint proof passes**
- [ ] WP-7: **100% unit coverage**
- [ ] WP-7: **100% AnTT proof coverage**
- [ ] WP-7: Performance benchmarks met
- [ ] WP-7: Security audit passed
- [ ] **Gate 5**: Passed

### Deployment
- [ ] All documentation complete
- [ ] All tests passing
- [ ] **100% unit coverage**
- [ ] **100% AnTT proof coverage**
- [ ] **Zero warnings/errors**
- [ ] Production ready
- [ ] Team sign-off obtained

---

## 19. Appendices

### Appendix A: Glossary

| Term | Definition |
|------|------------|
| **AnTT** | Proof language (Ant Typed Theory) |
| **Rattle** | Verified programming language / Rust dialect |
| **Rant** | Fused Rattle + AnTT self-hosting system |
| **FFI Seam** | Boundary between Rattle compiler and Rust AnTT image |
| **Two-Arena** | Memory separation design for sound proving |
| **Fixpoint** | Byte-identical self-compilation point |
| **External Oracle** | Independent AnTT judge for verification |
| **Epoch** | Version tag for scratch arena references |
| **Hash-Consing** | Structural sharing of identical terms |
| **Mutation Testing** | Test suite effectiveness measurement |
| **Chaos Engineering** | Fault injection testing |
| **Property Testing** | Invariant verification with generated inputs |
| **Fuzzing** | Random/malformed input testing |

### Appendix B: File Structure

```

├── docs/
│   ├── RANT_KERNEL_PORT_SPEC.md
│   ├── BARE_METAL_TOOLCHAIN_SPEC.md
│   ├── RFC2_MASTER_EXECUTION_LEDGER.md
│   ├── upstream_3237c1496_contract.md
│   ├── TWO_ARENA_DESIGN.md
│   ├── TWO_ARENA_SOUNDNESS.md
│   ├── TWO_ARENA_API.md
│   ├── EXTERNAL_ORACLE_TRUST.md
│   ├── EXTERNAL_ORACLE_PROTOCOL.md
│   ├── EXTERNAL_ORACLE_ARCHITECTURE.md
│   ├── EXTERNAL_ORACLE_THREAT_MODEL.md
│   ├── ANTT_APPENDVEC_EQUIVALENCE.md
│   ├── ANTT_TERMS_EQUIVALENCE.md
│   ├── ANTT_*_EQUIVALENCE.md (5 files)
│   ├── KERNEL_TRUST_BOUNDARY.md
│   ├── FIXPOINT_VERIFICATION.md
│   ├── BENCHMARK_REPORT.md
│   ├── SECURITY_AUDIT.md
│   ├── MEMORY_PROFILING_REPORT.md
│   ├── MEMORY_BASELINE.md
│   ├── TESTING_STRATEGY.md
│   ├── TARGET_CONFIRMATION.md
│   ├── DELIVERY_PLAN.md
│   └── TEAM_CAPACITY_ASSESSMENT.md
├── proofs/
│   ├── TWO_ARENA_SOUNDNESS.antt
│   ├── EXTERNAL_ORACLE_SOUNDNESS.antt
│   ├── FIXPOINT_SOUNDNESS.antt
│   ├── antt-appendvec/
│   │   └── correctness.antt
│   ├── antt-terms/
│   │   └── correctness.antt
│   ├── antt-elab/
│   │   └── correctness.antt
│   ├── antt-meter/
│   │   └── correctness.antt
│   ├── antt-native/
│   │   └── correctness.antt
│   ├── antt-process-sys/
│   │   └── correctness.antt
│   ├── antt-text/
│   │   └── correctness.antt
│   └── kernels/
│       └── soundness.antt
├── rattle/port/
│   ├── antt-appendvec/
│   │   ├── src/
│   │   │   ├── lib.rt
│   │   │   ├── arena.rt
│   │   │   └── published.rt
│   │   └── tests/
│   ├── antt-terms/
│   │   ├── src/
│   │   │   ├── lib.rt
│   │   │   ├── term.rt
│   │   │   ├── hashcons.rt
│   │   │   └── intern.rt
│   │   └── tests/
│   ├── antt-elab/
│   ├── antt-meter/
│   ├── antt-native/
│   ├── antt-process-sys/
│   ├── antt-text/
│   └── kernels/
│       ├── judge/
│       │   └── src/lib.rt
│       └── proved/
│           └── src/lib.rt
└── tools/rattle-build/
    ├── src/
    │   └── oracle_ipc.rs
    └── tests/
        ├── oracle_soundness.rs
        ├── oracle_chaos.rs
        ├── two_arena_coverage.rs
        ├── two_arena_property.rs
        ├── two_arena_chaos.rs
        ├── two_arena_variant.rs
        └── fixpoint.rs
```

### Appendix C: Team Assignments

| Team | Work Packages | Responsibility |
|------|---------------|----------------|
| Systems Architecture | WP-1 | Two-arena design |
| Security/Verification | WP-2, WP-6 | Oracle, kernels |
| Compiler Team A | WP-3 | antt-appendvec port |
| Compiler Team B | WP-4 | antt-terms port |
| Compiler Team C | WP-5a, WP-5e | antt-elab, antt-text |
| Compiler Team D | WP-5b, WP-5d | antt-meter, antt-process-sys |
| Compiler Team E | WP-5c | antt-native |
| QA | WP-7 | Fixpoint verification |
| Foundation Team | Foundation | Profiling, architecture, testing |
| Coordinator | All | Coordination, escalation |

### Appendix D: Contact Information

| Role | Contact |
|------|---------|
| Coordinator | [To be assigned] |
| Systems Architecture | [To be assigned] |
| Security/Verification | [To be assigned] |
| Compiler Teams | [To be assigned] |
| QA | [To be assigned] |
| Foundation Team | [To be assigned] |

---

*Document Version: 1.0 (Master — Consolidated)*
*Created: 2026-12-30*
*Status: Authoritative — For Team Execution*
*Consolidates: All previous plan documents*
*Requirements: **100% everywhere, zero output, no timelines***
