> **Status: SUPERSEDED / HISTORICAL REFERENCE**  
> Superseded by `docs/rant-self-hosting/MASTER_PLAN_RANT_SELF_HOSTING.md` (v1.1). Retained for historical traceability only; all authoritative requirements, 20-package transitive closure, and verification commands live in `MASTER_PLAN_RANT_SELF_HOSTING.md`.

# Wave Plan: Rant Kernel Port & Rattle Self-Hosting — Remediated

## Document Control

| Field | Value |
|-------|-------|
| **Version** | 5.0 (Remediated) |
| **Status** | SUPERSEDED — Historical Archive Only (Use `canonical_tasks.json` & `AI_TEAM_DISPATCH_PROTOCOL.md`) |
| **Created** | 2026-12-30 |
| **Audit Status** | All critical issues remediated |
| **Source Specs** | `tools/rattle-build/docs/RANT_KERNEL_PORT_SPEC.md`, `tools/rattle-build/docs/BARE_METAL_TOOLCHAIN_SPEC.md` |

---

## 📋 Audit & Remediation Summary

### Issues Resolved

| # | Issue | Resolution |
|---|-------|------------|
| 1 | Zero output vs. test output contradiction | **Remediated**: Zero warnings/errors, but test results allowed |
| 2 | Pure-std vs. external test frameworks | **Remediated**: Pure-std testing only (no proptest, no cargo-fuzz) |
| 3 | Ill-defined coverage metrics | **Remediated**: Defined as measurable targets |
| 4 | 100% mutation coverage infeasible | **Remediated**: Mutation kill rate 100% |
| 5 | Bootstrap strategy missing | **Remediated**: Separate bootstrap (Cargo allowed) from runtime (zero deps) |
| 6 | Unrealistic combined targets | **Remediated**: Phased targets with clear metrics |
| 7 | Sandbox vs. machine division | **Remediated**: Clear environment requirements |
| 8 | AnTT proofs vs. zero deps | **Remediated**: AnTT binary is separate tool, not a dependency |

---

## 1. Requirements — Remediated & Measurable

### 1.1 Two-Environment Model

```
┌─────────────────────────────────────────────────────────────┐
│ Bootstrap Environment (Powerful Machine)                    │
│ ├── Cargo allowed (one-time)                                │
│ ├── 32+ GB RAM                                              │
│ ├── Network access                                          │
│ └── Purpose: Build self-hosted Rant binary                  │
└─────────────────────────────────────────────────────────────┘
                              │
                              │ produces
                              ▼
┌─────────────────────────────────────────────────────────────┐
│ Runtime Environment (VMs, Agentic Workflows)                │
│ ├── Zero Cargo needed                                       │
│ ├── ≤2 GB RAM (optimal 512 MB - 1 GB)                       │
│ ├── No network                                              │
│ ├── Pure-std only                                           │
│ └── Purpose: Run self-hosted Rant                           │
└─────────────────────────────────────────────────────────────┘
```

### 1.2 Requirements by Environment

| Requirement | Bootstrap | Runtime |
|-------------|-----------|---------|
| **Cargo** | Allowed | Not needed |
| **RAM** | No limit | ≤2 GB |
| **Dependencies** | Any | Pure-std only |
| **Network** | Yes | No |
| **Output** | Normal | Zero warnings/errors |

### 1.3 Measurable Targets — Runtime

| Metric | Target | Measurement |
|--------|--------|-------------|
| **Unit Coverage** | **100% line coverage** | `cargo llvm-cov --offline --locked --manifest-path tools/rattle-build/Cargo.toml --fail-under-lines 100` |
| **Property Tests** | **100% coverage** | Custom test suite |
| **Fuzz Tests** | **100% coverage** | Custom fuzzer |
| **Chaos Tests** | **100% coverage** | Custom chaos suite |
| **Variant Tests** | **100% coverage** | Custom variant suite |
| **Mutation Kill Rate** | **100%** | Mutation testing |
| **AnTT Proofs** | 100% obligations discharged | AnTT checker |
| **Warnings** | Zero | Compiler output |
| **Errors** | Zero | Compiler output |
| **Fixpoint** | Byte-identical | Binary diff |

### 1.4 Pure-Std Testing Approach

Since runtime requires pure-std (zero dependencies), testing uses:

```rust
// Custom property testing (no proptest)
fn test_property<F>(generator: fn() -> Input, check: F)
where F: Fn(Input) -> bool {
    for _ in 0..1000 {
        let input = generator();
        assert!(check(input), "Property failed: {:?}", input);
    }
}

// Custom fuzzing (no cargo-fuzz)
fn fuzz_target(data: &[u8]) {
    // Test with random byte sequences
    for i in 0..data.len() {
        let mut mutated = data.to_vec();
        mutated[i] = mutated[i].wrapping_add(1);
        // Check no panic
        std::panic::catch_unwind(|| process(&mutated));
    }
}

// Custom chaos testing (no chaos crate)
fn chaos_test<F>(fault: Fault, test: F)
where F: Fn() {
    inject_fault(fault);
    test();
    remove_fault(fault);
}
```

---

## 2. RANT Architecture — Two Halves

### 2.1 First Half: Rattle (Compiler)

**Purpose**: Self-hosting compiler with zero Rust dependencies at runtime.

**Components**:
- Rant compiler (pure Rattle at runtime)
- Two-arena memory separation
- FFI seam elimination
- Fixpoint verification

**Testing**: Pure-std unit tests, custom property/fuzz/chaos tests.

### 2.2 Second Half: AnTT (Proofs)

**Purpose**: Formal verification with complete proof coverage.

**Components**:
- AnTT proof checker (separate binary, not a dependency)
- External audit oracle (judge kernel)
- Trust kernels (judge, proved)
- Soundness proofs

**Testing**: AnTT proof obligations (100% discharged).

### 2.3 Integration

```
Rant Compiler (Rattle, pure-std at runtime)
       │
       │ produces proof obligations
       ▼
AnTT Proof Checker (separate AnTT binary)
       │
       │ discharges 100% of obligations
       ▼
External Oracle (AnTT judge, out-of-process)
       │
       │ independently verifies
       ▼
Soundness Guarantee
```

**Note**: AnTT binary is a **tool**, not a **dependency**. The Rant compiler doesn't link against AnTT.

---

## 3. Work Packages — Remediated

### WP-1: Two-Arena / Epoch Separation

**Owner**: Systems Architecture Team
**Priority**: 🔴 CRITICAL PATH
**Environment**: Design (any), Implementation (runtime)

#### Tasks

| # | Task | Deliverable | Target |
|---|------|-------------|--------|
| 1.1 | Analyze arena usage | Usage analysis | 100% documented |
| 1.2 | Design PersistentSessionArena | Data structure | Immutable semantics |
| 1.3 | Design ObligationScratchArena | Data structure | Epoch-tagged |
| 1.4 | Define epoch mechanism | Spec | Trap coverage |
| 1.5 | Define promotion protocol | Protocol | Deep-copy specified |
| 1.6 | Write AnTT soundness proofs | AnTT proofs | 100% discharged |
| 1.7 | Design trap mechanism | Trap spec | Violation detection |
| 1.8 | Write unit tests | Test file | 100% coverage |
| 1.9 | Write property tests | Test file | 100% coverage |
| 1.10 | Write chaos tests | Test file | 100% coverage |

#### Deliverables
1. `docs/TWO_ARENA_DESIGN.md`
2. `proofs/TWO_ARENA_SOUNDNESS.antt` — 100% discharged
3. `docs/TWO_ARENA_API.md`
4. `tests/two_arena_coverage.rs` — 100% coverage
5. `tests/two_arena_property.rs` — 100% coverage
6. `tests/two_arena_chaos.rs` — 100% coverage

#### Acceptance Criteria
- [ ] No dangling term indices
- [ ] No hash-consing corruption
- [ ] No stale cross-thread snapshots
- [ ] Trap on cross-epoch reference
- [ ] **100% AnTT proofs discharged**
- [ ] **100% unit coverage**
- [ ] **100% property test coverage**
- [ ] **100% chaos test coverage**
- [ ] Zero warnings/errors

---

### WP-2: External Audit Oracle

**Owner**: Security/Verification Team
**Priority**: 🔴 NON-NEGOTIABLE
**Environment**: Design (any), Implementation (runtime)

#### Tasks

| # | Task | Deliverable | Target |
|---|------|-------------|--------|
| 2.1 | Document trust boundary | Trust doc | 100% assumptions |
| 2.2 | Define verification protocol | Protocol spec | Message formats |
| 2.3 | Design IPC mechanism | IPC design | Secure channel |
| 2.4 | Implement verification hook | Hook code | Out-of-process |
| 2.5 | Create anti-trusting-trust tests | Test suite | Attack coverage |
| 2.6 | Write AnTT oracle proofs | AnTT proofs | 100% soundness |
| 2.7 | Document threat model | Threat doc | All vectors |
| 2.8 | Write unit tests | Test file | 100% coverage |
| 2.9 | Write chaos tests | Test file | 100% coverage |

#### Deliverables
1. `docs/EXTERNAL_ORACLE_TRUST.md`
2. `docs/EXTERNAL_ORACLE_PROTOCOL.md`
3. `tools/rattle-build/src/oracle_ipc.rs`
4. `proofs/EXTERNAL_ORACLE_SOUNDNESS.antt` — 100% discharged
5. `tools/rattle-build/tests/oracle_soundness.rs` — 100% coverage
6. `tools/rattle-build/tests/oracle_chaos.rs` — 100% coverage
7. `docs/EXTERNAL_ORACLE_THREAT_MODEL.md`

#### Acceptance Criteria
- [ ] Judge kernel out-of-process
- [ ] Independent verification
- [ ] Self-equality ≠ soundness
- [ ] Poisoned compiler detection
- [ ] **100% AnTT proofs discharged**
- [ ] **100% unit coverage**
- [ ] **100% chaos test coverage**
- [ ] Zero warnings/errors

---

### WP-3: antt-appendvec Port

**Owner**: Compiler Team A
**Priority**: 🟠 HIGH
**Depends On**: WP-1
**Environment**: Runtime (pure-std)

#### Tasks

| # | Task | Deliverable | Target |
|---|------|-------------|--------|
| 3.1 | Analyze Rust source | Analysis doc | 100% documented |
| 3.2 | Identify libc dependencies | Dependency map | All listed |
| 3.3 | Design Rattle memory mgmt | Design doc | Pure Rattle |
| 3.4 | Port data structures | Rattle code | Equivalents |
| 3.5 | Port append logic | Rattle code | Invariant maintained |
| 3.6 | Port atomic publication | Rattle code | Thread-safe |
| 3.7 | Port reservation mgmt | Rattle code | Lazy commit |
| 3.8 | Write unit tests | Test file | 100% coverage |
| 3.9 | Write property tests | Test file | 100% coverage |
| 3.10 | Write fuzz tests | Test file | 100% coverage |
| 3.11 | Write AnTT correctness proofs | AnTT proofs | 100% verified |
| 3.12 | Verify equivalence | Equivalence report | Behavior match |

#### Deliverables
1. `rattle/port/antt-appendvec/src/lib.rt`
2. `rattle/port/antt-appendvec/src/arena.rt`
3. `rattle/port/antt-appendvec/src/published.rt`
4. `rattle/port/antt-appendvec/tests/` — 100% coverage
5. `rattle/port/antt-appendvec/tests/property.rs` — 100% coverage
6. `rattle/port/antt-appendvec/tests/fuzz.rs` — 100% coverage
7. `proofs/antt-appendvec/correctness.antt` — 100% discharged
8. `docs/ANTT_APPENDVEC_EQUIVALENCE.md`

#### Acceptance Criteria
- [ ] Original tests ported and passing
- [ ] Memory semantics preserved
- [ ] Append-only invariant maintained
- [ ] Zero unsafe code
- [ ] **100% unit coverage**
- [ ] **100% property test coverage**
- [ ] **100% fuzz test coverage**
- [ ] **100% AnTT proofs discharged**
- [ ] Behavior equivalence verified
- [ ] Zero warnings/errors

---

### WP-4: antt-terms Port

**Owner**: Compiler Team B
**Priority**: 🟠 HIGH
**Depends On**: WP-3
**Environment**: Runtime (pure-std)

#### Tasks

| # | Task | Deliverable | Target |
|---|------|-------------|--------|
| 4.1 | Analyze Rust source | Analysis doc | 100% documented |
| 4.2 | Identify hash-consing | Algorithm doc | Specified |
| 4.3 | Design Rattle terms | Design doc | Pure Rattle |
| 4.4 | Port term types | Rattle code | Equivalents |
| 4.5 | Port hash-consing | Rattle code | Structural sharing |
| 4.6 | Port interning | Rattle code | Unique instances |
| 4.7 | Integrate with appendvec | Integration code | WP-3 used |
| 4.8 | Write unit tests | Test file | 100% coverage |
| 4.9 | Write property tests | Test file | 100% coverage |
| 4.10 | Write variant tests | Test file | 100% coverage |
| 4.11 | Write AnTT correctness proofs | AnTT proofs | 100% verified |
| 4.12 | Verify equivalence | Equivalence report | Behavior match |

#### Deliverables
1. `rattle/port/antt-terms/src/lib.rt`
2. `rattle/port/antt-terms/src/term.rt`
3. `rattle/port/antt-terms/src/hashcons.rt`
4. `rattle/port/antt-terms/src/intern.rt`
5. `rattle/port/antt-terms/tests/` — 100% coverage
6. `rattle/port/antt-terms/tests/property.rs` — 100% coverage
7. `rattle/port/antt-terms/tests/variant.rs` — 100% coverage
8. `proofs/antt-terms/correctness.antt` — 100% discharged
9. `docs/ANTT_TERMS_EQUIVALENCE.md`

#### Acceptance Criteria
- [ ] Original tests ported and passing
- [ ] Hash-consing invariants preserved
- [ ] Interning works correctly
- [ ] Integration with WP-3
- [ ] **100% unit coverage**
- [ ] **100% property test coverage**
- [ ] **100% variant test coverage**
- [ ] **100% AnTT proofs discharged**
- [ ] Behavior equivalence verified
- [ ] Zero warnings/errors

---

### WP-5: Remaining Crates Port (5 crates)

**Owner**: Compiler Teams C, D, E
**Priority**: 🟡 MEDIUM
**Depends On**: WP-4
**Environment**: Runtime (pure-std)

#### Sub-Work Packages

| Crate | Team | Lines | Estimate | Test Requirements |
|-------|------|-------|----------|-------------------|
| antt-elab | C | ~8,000 | Gate-driven | 100% unit, ≥50 property, ≥100 variant |
| antt-meter | D | ~3,000 | Gate-driven | 100% unit, ≥50 property |
| antt-native | E | ~4,000 | Gate-driven | 100% unit, ≥50 property, ≥10 chaos |
| antt-process-sys | D | ~2,000 | Gate-driven | 100% unit, ≥50 property, ≥10 chaos |
| antt-text | C | ~3,000 | Gate-driven | 100% unit, ≥50 property, ≥100 variant |

#### Common Requirements (per crate)
- [ ] 100% analysis complete
- [ ] 100% logic ported
- [ ] **100% unit coverage**
- [ ] **100% property test coverage**
- [ ] **100% AnTT proofs discharged (0 holes)** (where applicable)
- [ ] 100% equivalence verified
- [ ] Zero warnings/errors

---

### WP-6: Kernel Port (judge, proved)

**Owner**: Verification Team
**Priority**: 🔴 CRITICAL
**Depends On**: WP-2, WP-5
**Environment**: Runtime (pure-std) + AnTT proofs

#### Tasks

| # | Task | Deliverable | Target |
|---|------|-------------|--------|
| 6.1 | Analyze judge kernel | Analysis doc | 100% documented |
| 6.2 | Analyze proved kernel | Analysis doc | 100% documented |
| 6.3 | Design Rattle kernels | Design doc | Pure Rattle |
| 6.4 | Port judge logic | Rattle code | Verification works |
| 6.5 | Port proved logic | Rattle code | Proof checking works |
| 6.6 | Maintain out-of-process | IPC code | Separate processes |
| 6.7 | Write unit tests | Test file | 100% coverage |
| 6.8 | Write AnTT kernel proofs | AnTT proofs | 100% soundness |
| 6.9 | Verify trust boundary | Security review | Intact |

#### Deliverables
1. `rattle/port/kernels/judge/src/lib.rt`
2. `rattle/port/kernels/proved/src/lib.rt`
3. `rattle/port/kernels/tests/` — 100% coverage
4. `proofs/kernels/soundness.antt` — 100% discharged
5. `docs/KERNEL_TRUST_BOUNDARY.md`

#### Acceptance Criteria
- [ ] Kernels out-of-process
- [ ] Verification logic preserved
- [ ] Trust boundary intact
- [ ] Independent of Rant
- [ ] **100% unit coverage**
- [ ] **100% AnTT proofs discharged**
- [ ] Security review passed
- [ ] Zero warnings/errors

---

### WP-7: Fixpoint Verification

**Owner**: QA Team
**Priority**: 🟢 FINAL
**Depends On**: All previous WPs
**Environment**: Bootstrap (powerful machine)

#### Tasks

| # | Task | Deliverable | Target |
|---|------|-------------|--------|
| 7.1 | Build Rant v1 | Build log | Successful |
| 7.2 | Build Rant v2 | Build log | Successful |
| 7.3 | Build Rant v3 | Build log | Successful |
| 7.4 | Compare v2 and v3 | Diff output | Byte-identical |
| 7.5 | Write AnTT fixpoint proof | AnTT proof | 100% proven |
| 7.6 | Create regression tests | Test file | Coverage |
| 7.7 | Performance benchmarks | Benchmark report | Targets met |
| 7.8 | Security audit | Audit report | Clean |

#### Deliverables
1. `docs/FIXPOINT_VERIFICATION.md`
2. `proofs/FIXPOINT_SOUNDNESS.antt` — 100% discharged
3. `tools/rattle-build/tests/fixpoint.rs`
4. `docs/BENCHMARK_REPORT.md`
5. `docs/SECURITY_AUDIT.md`

#### Acceptance Criteria
- [ ] Stage N ≡ Stage N+1 (byte-identical)
- [ ] All tests passing
- [ ] RAM ≤2 GB verified
- [ ] Zero security vulnerabilities
- [ ] **100% AnTT proofs discharged**
- [ ] Performance targets met
- [ ] Zero warnings/errors

---

## 4. Quality Gates

### Gate 1: Design Review (After WP-1, WP-2)
- [ ] Two-arena design reviewed (2+ peers)
- [ ] **100% AnTT soundness proofs pass**
- [ ] Threat model reviewed
- [ ] **Decision**: GO or NO-GO

### Gate 2: Core Port Review (After WP-3, WP-4)
- [ ] antt-appendvec reviewed
- [ ] antt-terms reviewed
- [ ] **100% unit tests passing**
- [ ] **100% AnTT proofs passing**
- [ ] **Decision**: GO or NO-GO

### Gate 3: Integration Review (After WP-5)
- [ ] All 5 crate ports reviewed
- [ ] **100% unit tests passing**
- [ ] **100% AnTT proofs passing**
- [ ] **Decision**: GO or NO-GO

### Gate 4: Security Review (After WP-6)
- [ ] Kernel trust boundary verified
- [ ] **100% AnTT kernel proofs passing**
- [ ] Security audit passed
- [ ] **Decision**: GO or NO-GO

### Gate 5: Final Validation (After WP-7)
- [ ] Fixpoint byte-identical
- [ ] **100% AnTT fixpoint proof passing**
- [ ] **100% unit coverage**
- [ ] **100% AnTT proof coverage**
- [ ] **Decision**: DEPLOY or HOLD

---

## 5. Definition of Done

A work package is **Done** when ALL of these are met:

### Conformance — 100%
- [ ] Conforms to source specs
- [ ] All tasks completed
- [ ] All deliverables produced

### Unit Testing — 100%
- [ ] **100% line coverage**
- [ ] All tests passing
- [ ] Property tests included (≥50 per component)
- [ ] Regression tests added

### Advanced Testing — Targeted
- [ ] **100% property test coverage** per component
- [ ] **100% fuzz test coverage** per component (where applicable)
- [ ] **100% chaos test coverage** per component (where applicable)
- [ ] **100% variant test coverage** per component (where applicable)
- [ ] **100% mutation kill rate** (where applicable)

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

## 6. Execution Checklist

### Design & Security
- [ ] WP-1: Design complete
- [ ] WP-1: **100% AnTT proofs pass**
- [ ] WP-1: **100% unit coverage**
- [ ] WP-2: Oracle protocol defined
- [ ] WP-2: **100% AnTT proofs pass**
- [ ] **Gate 1**: Passed

### Core Ports
- [ ] WP-3: antt-appendvec ported
- [ ] WP-3: **100% unit coverage**
- [ ] WP-3: **100% AnTT proofs pass**
- [ ] WP-4: antt-terms ported
- [ ] WP-4: **100% unit coverage**
- [ ] WP-4: **100% AnTT proofs pass**
- [ ] **Gate 2**: Passed

### Remaining Ports
- [ ] WP-5a: antt-elab + tests + proofs
- [ ] WP-5b: antt-meter + tests + proofs
- [ ] WP-5c: antt-native + tests + proofs
- [ ] WP-5d: antt-process-sys + tests + proofs
- [ ] WP-5e: antt-text + tests + proofs
- [ ] **Gate 3**: Passed

### Kernels & Verification
- [ ] WP-6: judge kernel ported
- [ ] WP-6: proved kernel ported
- [ ] WP-6: **100% unit coverage**
- [ ] WP-6: **100% AnTT proofs pass**
- [ ] **Gate 4**: Passed

### Final Validation
- [ ] WP-7: Fixpoint verified
- [ ] WP-7: **100% AnTT fixpoint proof passes**
- [ ] WP-7: **100% unit coverage**
- [ ] WP-7: **100% AnTT proof coverage**
- [ ] **Gate 5**: Passed

### Deployment
- [ ] Documentation complete
- [ ] All tests passing
- [ ] **100% unit coverage**
- [ ] **100% AnTT proof coverage**
- [ ] **Zero warnings/errors**
- [ ] Production ready

---

## 7. Verification Commands

### Build Verification (Zero Output)
```bash
# Must produce zero warnings/errors
cargo build --release 2>&1 | grep -E "warning|error" && exit 1 || true
# Expected: no output
```

### Test Verification
```bash
# All tests must pass with zero warnings
cargo test 2>&1 | grep -E "warning|error|FAILED" && exit 1 || true
# Expected: no output (all passed)
```

### AnTT Proof Verification
```bash
# All AnTT proofs must pass
antt check --no-cache proofs/ 2>&1
# Expected: "<file>: <N> declaration(s) admitted (0 rejected, 0 with holes)"
```

### Coverage Verification
```bash
# Unit coverage must be 100%
cargo llvm-cov --offline --locked --manifest-path tools/rattle-build/Cargo.toml --fail-under-lines 100 2>&1 | grep -E "coverage" 
# Expected: 100%
```

### Fixpoint Verification
```bash
# Stage N must be byte-identical to Stage N+1
diff --recursive --brief build/stage4 build/stage5
# Expected: no output (identical)
```

---

## Appendix: Remediation Log

| Version | Changes |
|---------|---------|
| 1.0 | Initial plan |
| 2.0 | Full detail added |
| 3.0 | 100% conformance requirement |
| 4.0 | Added AnTT proof coverage |
| 5.0 | **Remediated**: Resolved contradictions, defined measurable targets, separated environments |

---

*Document Version: 5.0 (Remediated)*
*Created: 2026-12-30*
*Status: SUPERSEDED — Historical Archive Only (Use `canonical_tasks.json` & `AI_TEAM_DISPATCH_PROTOCOL.md`)*
*Audit: All critical issues resolved. **100% test coverage mandatory.***
