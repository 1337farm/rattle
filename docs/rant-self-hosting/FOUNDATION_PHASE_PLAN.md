# Foundation Phase Plan: Rant Self-Hosting — Pre-Implementation

## Document Control

| Field | Value |
|-------|-------|
| **Version** | 1.0 |
| **Status** | Required Before Implementation |
| **Created** | 2026-12-30 |
| **Purpose** | Establish baselines, specifications, and realistic targets |

---

## 1. Executive Summary

### 1.1 Purpose

Before beginning implementation of the Rant kernel port, we must establish:
1. **Memory baselines** — Current usage measurements
2. **Security architecture** — Complete IPC and trust specifications
3. **Testing strategy** — Validated pure-std approach
4. **Realistic targets** — Data-driven, not aspirational
5. **Phased delivery** — Dependency-ordered gates (no timelines)

### 1.2 Why This Phase is Required

The previous plans contained:
- Unsubstantiated RAM targets (≤2 GB without baseline)
- Incomplete security specifications (IPC mechanism undefined)
- Unvalidated testing approach (pure-std custom tests unproven)
- Underestimated scope (`~50,000+` claimed vs. `992,527` actual `src/` lines across 20 transitive `antt-*` packages + facade)

**This phase grounds all subsequent work in measurable reality.**

---

## 2. Memory Profiling

### 2.1 Objectives

Establish baseline memory measurements for:
- Current AnTT proof checking
- Current Rattle compiler operations
- Bootstrap process memory usage
- Identifying memory bottlenecks

### 2.2 Measurement Tasks

| # | Task | Tool | Deliverable |
|---|------|------|-------------|
| 2.1 | Profile AnTT proof checking | `/usr/bin/time -v`, `valgrind` | Memory usage report |
| 2.2 | Profile Rattle compiler build | `/usr/bin/time -v` | Memory usage report |
| 2.3 | Profile bootstrap stages | `/usr/bin/time -v` | Per-stage memory report |
| 2.4 | Identify top memory consumers | `heaptrack` | Hotspot analysis |
| 2.5 | Measure proof obligation memory | Custom instrumentation | Per-obligation memory |
| 2.6 | Measure arena memory usage | Custom instrumentation | Arena size report |

### 2.3 Deliverables

1. **`docs/MEMORY_BASELINE.md`**
   - Current memory usage per operation
   - Memory consumption breakdown
   - Identified bottlenecks
   - Recommendations for optimization

2. **`tools/rattle-build/tests/memory_profile.rs`**
   - Automated memory profiling tests
   - Baseline establishment
   - Regression detection

### 2.4 Success Criteria

- [ ] All major operations profiled
- [ ] Memory usage documented per operation
- [ ] Bottlenecks identified
- [ ] Baseline established for comparison
- [ ] Realistic optimization targets derived

---

## 3. Security Architecture

### 3.1 Objectives

Complete specification of the external audit oracle:
- IPC mechanism selection and implementation
- Authentication and authorization
- Threat model with attack vectors
- Failure mode analysis

### 3.2 IPC Mechanism Analysis

| Mechanism | Pros | Cons | Recommendation |
|-----------|------|------|----------------|
| **Pipes** | Simple, kernel-managed | No authentication, blocking | ❌ Reject |
| **Unix Sockets** | Authentication possible, bidirectional | More complex | ✅ **Recommended** |
| **Shared Memory** | Fast, low overhead | Security risk, complex | ❌ Reject |
| **Files** | Simple, persistent | Race conditions, no auth | ❌ Reject |
| **Network Sockets** | Standard, authenticated | Network dependency | ⚠️ Conditional |

**Selected**: Unix Domain Sockets with peer credentials

### 3.3 Authentication Design

```
Rant Compiler                    AnTT Judge Oracle
       │                               │
       │ 1. Connect to socket          │
       ├──────────────────────────────►│
       │                               │
       │ 2. SO_PEERCRED check          │
       │◄───────────────────────────────┤
       │    (verify process identity)  │
       │                               │
       │ 3. Send proof obligation      │
       ├──────────────────────────────►│
       │                               │
       │ 4. Receive verdict            │
       │◄───────────────────────────────┤
       │    (verified/unverified)      │
```

### 3.4 Threat Model

| Attack Vector | Description | Mitigation |
|---------------|-------------|------------|
| **Process spoofing** | Malicious process impersonates Rant | SO_PEERCRED verification |
| **Message injection** | Malicious messages to oracle | Message authentication |
| **Oracle compromise** | Oracle binary replaced | Binary integrity check |
| **Denial of service** | Oracle unavailable | Explicit timeout (ms) + **strict fail-closed** verdict (never fail-open) |
| **Information leakage** | Proof data exposed | Encrypted channel (optional) |

### 3.5 Deliverables

1. **`docs/EXTERNAL_ORACLE_ARCHITECTURE.md`**
   - IPC mechanism specification
   - Authentication protocol
   - Message formats
   - Error handling

2. **`docs/EXTERNAL_ORACLE_THREAT_MODEL.md`**
   - Attack vectors
   - Mitigations
   - Residual risks
   - Security review

3. **`rant-oracle/src/oracle_ipc.rs`**
   - Unix socket implementation
   - Peer credential verification
   - Message protocol
   - Timeout handling

4. **`tools/rattle-build/tests/oracle_security.rs`**
   - Spoofing attack tests
   - Injection attack tests
   - DoS resistance tests

### 3.6 Success Criteria

- [ ] IPC mechanism specified and implemented
- [ ] Authentication protocol defined
- [ ] Threat model complete with mitigations
- [ ] Security tests passing
- [ ] Security review approved

---

## 4. Testing Strategy Validation

### 4.1 Objectives

Validate that pure-std custom testing approaches are sufficient:
- Custom property-based testing
- Custom fuzzing
- Custom chaos engineering
- Mutation testing

### 4.2 Custom Testing Framework Design

```rust
// Pure-std property testing framework
pub struct PropertyTest {
    name: String,
    generator: fn() -> Input,
    check: fn(Input) -> bool,
    iterations: usize,
}

impl PropertyTest {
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

// Pure-std fuzzing framework
pub struct Fuzzer {
    target: fn(&[u8]),
    iterations: usize,
}

impl Fuzzer {
    pub fn run(&self, seed: &[u8]) -> TestResult {
        for i in 0..self.iterations {
            let mutated = mutate(seed, i);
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
}

// Pure-std chaos engineering framework
pub enum Fault {
    NetworkFailure,
    DiskFull,
    OutOfMemory,
    RaceCondition,
    Timeout,
}

pub fn inject_fault(fault: Fault) {
    match fault {
        Fault::NetworkFailure => { /* simulate network failure */ }
        Fault::DiskFull => { /* simulate disk full */ }
        Fault::OutOfMemory => { /* simulate OOM */ }
        Fault::RaceCondition => { /* increase thread contention */ }
        Fault::Timeout => { /* add artificial delay */ }
    }
}
```

### 4.3 Validation Tasks

| # | Task | Deliverable | Success Criteria |
|---|------|-------------|------------------|
| 4.1 | Implement property test framework | `tests/property_framework.rs` | Can generate and check properties |
| 4.2 | Implement fuzzing framework | `tests/fuzz_framework.rs` | Can mutate and detect crashes |
| 4.3 | Implement chaos framework | `tests/chaos_framework.rs` | Can inject faults |
| 4.4 | Implement mutation testing | `tests/mutation_framework.rs` | Can measure kill rate |
| 4.5 | Apply to sample component | Example tests | Demonstrates effectiveness |
| 4.6 | Benchmark performance | Benchmark report | Acceptable overhead |

### 4.4 Deliverables

1. **`tools/rattle-build/tests/property_framework.rs`**
2. **`tools/rattle-build/tests/fuzz_framework.rs`**
3. **`tools/rattle-build/tests/chaos_framework.rs`**
4. **`tools/rattle-build/tests/mutation_framework.rs`**
5. **`docs/TESTING_STRATEGY.md`**
   - Framework documentation
   - Usage examples
   - Best practices
   - Performance characteristics

### 4.5 Success Criteria

- [ ] All frameworks implemented
- [ ] Frameworks work on sample component
- [ ] Performance overhead acceptable (<10%)
- [ ] Documentation complete
- [ ] Team training completed

---

## 5. Target Confirmation

### 5.1 Objectives

Confirm 100% targets based on:
- Memory profiling results
- Testing framework capabilities
- Security architecture constraints
- Team velocity estimates

### 5.2 Target Confirmation

| Metric | Previous Target | Remediated Target | Rationale |
|--------|-----------------|-------------------|-----------|
| **Unit Coverage** | 100% | 100% | Mandatory per user requirement |
| **Property Tests** | 100% | 100% | Mandatory per user requirement |
| **Fuzz Iterations** | 100% | 100% | Mandatory per user requirement |
| **Chaos Scenarios** | 100% | 100% | Mandatory per user requirement |
| **Variant Tests** | 100% | 100% | Mandatory per user requirement |
| **Mutation Kill Rate** | 100% | 100% | Mandatory per user requirement |
| **AnTT Proofs** | 100% | 100% | Non-negotiable |
| **RAM Target** | ≤2 GB | Based on profiling | Data-driven |
| **Sequencing** | Unordered | Gate-driven phases (no timelines) | Dependency-ordered completion |

### 5.3 Delivery Plan

```
Phase 1 (Gate 1): Foundation
├── Memory profiling complete
├── Security architecture specified
├── Testing frameworks validated
├── Realistic targets established
└── Foundation profiling & specs complete (unblocks WP-1)

Phase 2 (Gate 2): Core Ports
├── WP-3: antt-appendvec port
├── WP-4: antt-terms port
└── Integration testing

Phase 3 (Gate 3): Expansion
├── WP-5: Remaining crates (phased)
├── WP-6: Kernel port
└── Security validation

Phase 4 (Gate 4): Finalization
├── WP-7: Fixpoint verification
├── Performance optimization
├── Security audit
└── Production deployment
```

### 5.4 Deliverables

1. **`docs/TARGET_CONFIRMATION.md`**
   - Data-driven target derivation
   - Rationale for each target
   - Measurement methodology

2. **`docs/DELIVERY_PLAN.md`**
   - Phase breakdown
   - Milestones
   - Dependencies
   - Resource requirements

3. **`docs/TEAM_CAPACITY_ASSESSMENT.md`**
   - Team capacity analysis
   - Velocity estimates
   - Risk factors
   - Mitigation strategies

### 5.5 Success Criteria

- [ ] All 100% targets confirmed
- [ ] Delivery plan created
- [ ] Team capacity assessed
- [ ] Risk factors identified
- [ ] Stakeholder approval obtained

---

## 6. Execution Checklist

### Memory Profiling & Security Design
- [ ] Memory profiling tasks complete
- [ ] `docs/MEMORY_BASELINE.md` created
- [ ] IPC mechanism selected
- [ ] `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` created
- [ ] `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` created

### Testing Strategy & Target Setting
- [ ] Testing frameworks implemented
- [ ] Frameworks validated on sample
- [ ] `docs/TESTING_STRATEGY.md` created
- [ ] 100% targets confirmed
- [ ] `docs/TARGET_CONFIRMATION.md` created

### Planning & Approval
- [ ] Delivery plan created
- [ ] `docs/DELIVERY_PLAN.md` created
- [ ] Team capacity assessed
- [ ] `docs/TEAM_CAPACITY_ASSESSMENT.md` created
- [ ] Stakeholder review completed
- [ ] Foundation Phase Complete

---

## 7. Dependencies

| Dependency | Owner | Status |
|------------|-------|--------|
| Memory profiling tools | Performance Team | Available |
| Security review team | Security Team | Available |
| Testing framework design | Systems Team | Available |
| Team velocity data | Coordinator | Available |
| Stakeholder availability | Coordinator | To be confirmed |

---

## 8. Risks

| Risk | Likelihood | Impact | Mitigation |
|------|------------|--------|------------|
| Profiling reveals >2 GB baseline | Medium | High | Adjust targets based on data |
| Security architecture too complex | Medium | High | Simplify IPC mechanism |
| Testing frameworks insufficient | Medium | Medium | Iterate on framework design |
| Scope expansion after profiling | Medium | High | Gate-driven decomposition across 20 transitive packages |
| Stakeholder delays | Low | Medium | Early engagement |

---

## 9. Success Metrics

| Metric | Target | Measurement |
|--------|--------|-------------|
| Memory baseline documented | 100% | Review sign-off |
| Security architecture complete | 100% | Security review |
| Testing frameworks validated | 100% | Demo on sample |
| Realistic targets established | 100% | Data-driven derivation |
| Phased plan approved | 100% | Stakeholder sign-off |
| Foundation gate completion | 60/60 `F-*` tasks verified | Canonical ledger |

---

## 10. References

- **Memory Profiling**: `docs/MEMORY_BASELINE.md` (to be created)
- **Security Architecture**: `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` (to be created)
- **Testing Strategy**: `docs/TESTING_STRATEGY.md` (to be created)
- **Target Confirmation**: `docs/TARGET_CONFIRMATION.md` (to be created)
- **Delivery Plan**: `docs/DELIVERY_PLAN.md` (to be created)
- **Source Specs**: `tools/rattle-build/docs/RANT_KERNEL_PORT_SPEC.md`, `tools/rattle-build/docs/BARE_METAL_TOOLCHAIN_SPEC.md`

---

*Document Version: 1.0*
*Created: 2026-12-30*
*Status: Required Before Implementation*
