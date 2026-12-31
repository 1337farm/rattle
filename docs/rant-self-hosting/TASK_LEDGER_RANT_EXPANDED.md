# RANT Self-Hosting — Expanded Task Ledger

## Ledger Control

| Field | Value |
|-------|-------|
| **Version** | 2.0 (Expanded) |
| **Created** | 2026-12-30 |
| **Source** | `MASTER_PLAN_RANT_SELF_HOSTING.md` |
| **Status** | Active |
| **Total Tasks** | **2,360 active itemized tasks** (authoritative graph: `canonical_tasks.json`; 100 AST tasks deferred) |

---

## Ledger Summary

| Category | Tasks | Status |
|----------|-------|--------|
| **Foundation Phase** | 60 | ⬜ Not Started |
| **WP-1: Two-Arena** | 100 | ⬜ Not Started |
| **WP-2: External Oracle** | 100 | ⬜ Not Started |
| **WP-3: antt-appendvec** | 150 | ⬜ Not Started |
| **WP-4: antt-terms** | 150 | ⬜ Not Started |
| **WP-5: Remaining Crates** | 1,430 (`WP-5a..5p` across all 16 crates via LOC-tiered sizing in `canonical_tasks.json`) | ⬜ Not Started |
| **WP-6: Kernel Port** | 100 | ⬜ Not Started |
| **WP-7: Fixpoint** | 50 | ⬜ Not Started |
| **Total (this ledger: `410` itemized + `1,050` range-expanded)** | **1,460** (`1,680` active incl. 200 Addendum + 20 AR; `1,780` incl. 100 deferred AST) | **⬜ Not Started** |

---

## Foundation Phase Tasks (60)

### Memory Profiling (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| F-M01 | Inventory host profilers and build release `rattle-build` (`profile-step` + `cutoff-report`) | Tools installed | ⬜ |
| F-M02 | Profile AnTT proof checking — small proofs | Memory report | ⬜ |
| F-M03 | Profile AnTT proof checking — medium proofs | Memory report | ⬜ |
| F-M04 | Profile AnTT proof checking — large proofs | Memory report | ⬜ |
| F-M05 | Profile Rattle compiler — small crate build | Memory report | ⬜ |
| F-M06 | Profile Rattle compiler — medium crate build | Memory report | ⬜ |
| F-M07 | Profile Rattle compiler — large crate build | Memory report | ⬜ |
| F-M08 | Profile bootstrap Stage 0 (AnTT build) | Memory report | ⬜ |
| F-M09 | Profile bootstrap Stage 1 (Rattle v1) | Memory report | ⬜ |
| F-M10 | Profile bootstrap Stage 2 (full compiler) | Memory report | ⬜ |
| F-M11 | Profile bootstrap Stage 3 (dev build) | Memory report | ⬜ |
| F-M12 | Profile bootstrap Stage 4 (O3 build) | Memory report | ⬜ |
| F-M13 | Profile bootstrap Stage 5 (fixpoint) | Memory report | ⬜ |
| F-M14 | Identify top 10 memory consumers | Hotspot list | ⬜ |
| F-M15 | Measure per-proof-obligation memory | Memory breakdown | ⬜ |

### Security Architecture (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| F-S01 | Analyze IPC mechanism options | Comparison document | ⬜ |
| F-S02 | Select IPC mechanism (Unix sockets) | Selection decision | ⬜ |
| F-S03 | Design SO_PEERCRED authentication | Auth protocol spec | ⬜ |
| F-S04 | Design message format (JSON) | Message schema | ⬜ |
| F-S05 | Design error handling | Error spec | ⬜ |
| F-S06 | Design timeout handling | Timeout spec | ⬜ |
| F-S07 | Design retry logic | Retry spec | ⬜ |
| F-S08 | Create `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` *(owned by `F-S08` in Foundation; WP-2 updates only)* | Architecture doc | ⬜ |
| F-S09 | Create `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` *(owned by `F-S09` in Foundation; WP-2 updates only)* | Threat model | ⬜ |
| F-S10 | Identify attack vectors | Attack list | ⬜ |
| F-S11 | Define mitigations | Mitigation spec | ⬜ |
| F-S12 | Design replay attack prevention | Nonce spec | ⬜ |
| F-S13 | Design malformed message handling | Validation spec | ⬜ |
| F-S14 | Design DoS protection | DoS spec | ⬜ |
| F-S15 | Security review | Review document | ⬜ |

### Testing Framework (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| F-T01 | Design property testing framework | Framework spec | ⬜ |
| F-T02 | Implement property framework | `tests/property_framework.rs` | ⬜ |
| F-T03 | Design fuzzing framework | Framework spec | ⬜ |
| F-T04 | Implement fuzzing framework | `tests/fuzz_framework.rs` | ⬜ |
| F-T05 | Design chaos engineering framework | Framework spec | ⬜ |
| F-T06 | Implement chaos framework | `tests/chaos_framework.rs` | ⬜ |
| F-T07 | Design mutation testing framework | Framework spec | ⬜ |
| F-T08 | Implement mutation framework | `tests/mutation_framework.rs` | ⬜ |
| F-T09 | Implement variant testing framework | `tests/variant_framework.rs` | ⬜ |
| F-T10 | Test property framework | Framework tests | ⬜ |
| F-T11 | Test fuzzing framework | Framework tests | ⬜ |
| F-T12 | Test chaos framework | Framework tests | ⬜ |
| F-T13 | Test mutation framework | Framework tests | ⬜ |
| F-T14 | Test variant framework | Framework tests | ⬜ |
| F-T15 | Create `docs/TESTING_STRATEGY.md` | Strategy document | ⬜ |

### Target Confirmation (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| F-C01 | Analyze memory profiling results | Analysis document | ⬜ |
| F-C02 | Derive realistic RAM targets | Target specification | ⬜ |
| F-C03 | Confirm 100% unit coverage target | Target confirmation | ⬜ |
| F-C04 | Confirm 100% property coverage target | Target confirmation | ⬜ |
| F-C05 | Confirm 100% fuzz coverage target | Target confirmation | ⬜ |
| F-C06 | Confirm 100% chaos coverage target | Target confirmation | ⬜ |
| F-C07 | Confirm 100% variant coverage target | Target confirmation | ⬜ |
| F-C08 | Confirm 100% mutation kill rate | Target confirmation | ⬜ |
| F-C09 | Create `docs/TARGET_CONFIRMATION.md` | Target document | ⬜ |
| F-C10 | Stakeholder review | Review document | ⬜ |

### Planning (5 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| F-P01 | Create delivery plan | `docs/DELIVERY_PLAN.md` | ⬜ |
| F-P02 | Assess team capacity | `docs/TEAM_CAPACITY_ASSESSMENT.md` | ⬜ |
| F-P03 | Assign teams to WPs | Assignment document | ⬜ |
| F-P04 | Define success metrics | Metrics document | ⬜ |
| F-P05 | Foundation phase sign-off | Sign-off document | ⬜ |

---

## WP-1: Two-Arena / Epoch Separation (100 tasks)

### Analysis (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W1-A01 | Analyze antt-appendvec arena structure | Analysis document | ⬜ |
| W1-A02 | Analyze arena allocation patterns | Pattern analysis | ⬜ |
| W1-A03 | Analyze arena deallocation patterns | Pattern analysis | ⬜ |
| W1-A04 | Analyze thread safety requirements | Safety analysis | ⬜ |
| W1-A05 | Analyze epoch requirements | Epoch analysis | ⬜ |
| W1-A06 | Analyze trap requirements | Trap analysis | ⬜ |
| W1-A07 | Analyze promotion requirements | Promotion analysis | ⬜ |
| W1-A08 | Analyze memory invariants | Invariant list | ⬜ |
| W1-A09 | Analyze performance requirements | Performance analysis | ⬜ |
| W1-A10 | Analyze compatibility requirements | Compatibility analysis | ⬜ |

### Design (20 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W1-D01 | Design PersistentSessionArena structure | Data structure spec | ⬜ |
| W1-D02 | Design ObligationScratchArena structure | Data structure spec | ⬜ |
| W1-D03 | Design epoch tag mechanism | Epoch spec | ⬜ |
| W1-D04 | Design trap mechanism | Trap spec | ⬜ |
| W1-D05 | Design promotion protocol | Protocol spec | ⬜ |
| W1-D06 | Design deep-copy mechanism | Copy spec | ⬜ |
| W1-D07 | Design re-interning mechanism | Intern spec | ⬜ |
| W1-D08 | Design atomic publication | Publication spec | ⬜ |
| W1-D09 | Design thread safety model | Safety spec | ⬜ |
| W1-D10 | Design memory invariants | Invariant spec | ⬜ |
| W1-D11 | Design performance optimizations | Optimization spec | ⬜ |
| W1-D12 | Design compatibility layer | Compatibility spec | ⬜ |
| W1-D13 | Design error handling | Error spec | ⬜ |
| W1-D14 | Design structured failure diagnostics/telemetry | structured failure diagnostics spec | ⬜ |
| W1-D15 | Design testing hooks | Testing spec | ⬜ |
| W1-D16 | Design API specification | API spec | ⬜ |
| W1-D17 | Design migration path | Migration spec | ⬜ |
| W1-D18 | Design rollback strategy | Rollback spec | ⬜ |
| W1-D19 | Design documentation structure | Doc structure | ⬜ |
| W1-D20 | Design review process | Review process | ⬜ |

### Implementation (40 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W1-I01 | Implement PersistentSessionArena | Rust/Rattle code | ⬜ |
| W1-I02 | Implement ObligationScratchArena | Rust/Rattle code | ⬜ |
| W1-I03 | Implement epoch tagging | Epoch code | ⬜ |
| W1-I04 | Implement trap mechanism | Trap code | ⬜ |
| W1-I05 | Implement promotion protocol | Promotion code | ⬜ |
| W1-I06 | Implement deep-copy | Copy code | ⬜ |
| W1-I07 | Implement re-interning | Intern code | ⬜ |
| W1-I08 | Implement atomic publication | Publication code | ⬜ |
| W1-I09 | Implement thread safety | Safety code | ⬜ |
| W1-I10 | Implement memory invariants | Invariant checks | ⬜ |
| W1-I11 | Implement performance optimizations | Optimization code | ⬜ |
| W1-I12 | Implement compatibility layer | Compatibility code | ⬜ |
| W1-I13 | Implement error handling | Error code | ⬜ |
| W1-I14 | Implement structured failure diagnostics/telemetry | structured failure diagnostics code | ⬜ |
| W1-I15 | Implement testing hooks | Testing code | ⬜ |
| W1-I16 | Implement API | API code | ⬜ |
| W1-I17 | Implement migration path | Migration code | ⬜ |
| W1-I18 | Implement rollback strategy | Rollback code | ⬜ |
| W1-I19 | Implement documentation | Doc code | ⬜ |
| W1-I20 | Implement review process | Review code | ⬜ |
| W1-I21 | Write unit tests — PersistentSessionArena | Test file | ⬜ |
| W1-I22 | Write unit tests — ObligationScratchArena | Test file | ⬜ |
| W1-I23 | Write unit tests — Epoch mechanism | Test file | ⬜ |
| W1-I24 | Write unit tests — Trap mechanism | Test file | ⬜ |
| W1-I25 | Write unit tests — Promotion protocol | Test file | ⬜ |
| W1-I26 | Write property tests — Invariants | Test file | ⬜ |
| W1-I27 | Write property tests — Epoch safety | Test file | ⬜ |
| W1-I28 | Write property tests — Thread safety | Test file | ⬜ |
| W1-I29 | Write chaos tests — Fault injection | Test file | ⬜ |
| W1-I30 | Write chaos tests — Race conditions | Test file | ⬜ |
| W1-I31 | Write variant tests — Edge cases | Test file | ⬜ |
| W1-I32 | Write variant tests — Boundary conditions | Test file | ⬜ |
| W1-I33 | Write AnTT soundness proofs | `.antt` file | ⬜ |
| W1-I34 | Write AnTT invariant proofs | `.antt` file | ⬜ |
| W1-I35 | Write AnTT trap proofs | `.antt` file | ⬜ |
| W1-I36 | Verify AnTT proofs pass | Verification result | ⬜ |
| W1-I37 | Verify 100% unit coverage | Coverage report | ⬜ |
| W1-I38 | Verify 100% property coverage | Coverage report | ⬜ |
| W1-I39 | Verify 100% chaos coverage | Coverage report | ⬜ |
| W1-I40 | Verify 100% variant coverage | Coverage report | ⬜ |

### Documentation (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W1-DOC01 | Create `docs/TWO_ARENA_DESIGN.md` | Design document | ⬜ |
| W1-DOC02 | Create `docs/TWO_ARENA_SOUNDNESS.md` | Soundness document | ⬜ |
| W1-DOC03 | Create `docs/TWO_ARENA_API.md` | API document | ⬜ |
| W1-DOC04 | Create `docs/TWO_ARENA_INVARIANTS.md` | Invariant document | ⬜ |
| W1-DOC05 | Create `docs/TWO_ARENA_EPOCH.md` | Epoch document | ⬜ |
| W1-DOC06 | Create `docs/TWO_ARENA_TRAP.md` | Trap document | ⬜ |
| W1-DOC07 | Create `docs/TWO_ARENA_PROMOTION.md` | Promotion document | ⬜ |
| W1-DOC08 | Create `docs/TWO_ARENA_THREAD_SAFETY.md` | Safety document | ⬜ |
| W1-DOC09 | Create `docs/TWO_ARENA_PERFORMANCE.md` | Performance document | ⬜ |
| W1-DOC10 | Create `docs/TWO_ARENA_COMPATIBILITY.md` | Compatibility document | ⬜ |
| W1-DOC11 | Create `docs/TWO_ARENA_TESTING.md` | Testing document | ⬜ |
| W1-DOC12 | Create `docs/TWO_ARENA_MIGRATION.md` | Migration document | ⬜ |
| W1-DOC13 | Create `docs/TWO_ARENA_ROLLBACK.md` | Rollback document | ⬜ |
| W1-DOC14 | Create `docs/TWO_ARENA_REVIEW.md` | Review document | ⬜ |
| W1-DOC15 | Peer review | Review feedback | ⬜ |

### Review (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W1-R01 | Code review — PersistentSessionArena | Review feedback | ⬜ |
| W1-R02 | Code review — ObligationScratchArena | Review feedback | ⬜ |
| W1-R03 | Code review — Epoch mechanism | Review feedback | ⬜ |
| W1-R04 | Code review — Trap mechanism | Review feedback | ⬜ |
| W1-R05 | Code review — Promotion protocol | Review feedback | ⬜ |
| W1-R06 | Design review — Architecture | Review feedback | ⬜ |
| W1-R07 | Design review — Invariants | Review feedback | ⬜ |
| W1-R08 | Design review — Thread safety | Review feedback | ⬜ |
| W1-R09 | Security review — Trap mechanism | Review feedback | ⬜ |
| W1-R10 | Performance review — Optimizations | Review feedback | ⬜ |
| W1-R11 | Testing review — Coverage | Review feedback | ⬜ |
| W1-R12 | Documentation review | Review feedback | ⬜ |
| W1-R13 | Address review feedback | Feedback resolution | ⬜ |
| W1-R14 | Final approval | Approval document | ⬜ |
| W1-R15 | Gate 1 sign-off | Gate document | ⬜ |

---

## WP-2: External Audit Oracle (100 tasks)

### Analysis (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W2-A01 | Analyze current oracle architecture | Analysis document | ⬜ |
| W2-A02 | Analyze trust boundary | Boundary analysis | ⬜ |
| W2-A03 | Analyze IPC requirements | IPC analysis | ⬜ |
| W2-A04 | Analyze authentication requirements | Auth analysis | ⬜ |
| W2-A05 | Analyze threat vectors | Threat analysis | ⬜ |
| W2-A06 | Analyze failure modes | Failure analysis | ⬜ |
| W2-A07 | Analyze performance requirements | Performance analysis | ⬜ |
| W2-A08 | Analyze security requirements | Security analysis | ⬜ |
| W2-A09 | Analyze compatibility requirements | Compatibility analysis | ⬜ |
| W2-A10 | Analyze testing requirements | Testing analysis | ⬜ |

### Design (20 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W2-D01 | Design Unix socket IPC | IPC spec | ⬜ |
| W2-D02 | Design SO_PEERCRED authentication | Auth spec | ⬜ |
| W2-D03 | Design message protocol | Protocol spec | ⬜ |
| W2-D04 | Design error handling | Error spec | ⬜ |
| W2-D05 | Design timeout handling | Timeout spec | ⬜ |
| W2-D06 | Design retry logic | Retry spec | ⬜ |
| W2-D07 | Design nonce generation | Nonce spec | ⬜ |
| W2-D08 | Design replay protection | Replay spec | ⬜ |
| W2-D09 | Design malformed message handling | Validation spec | ⬜ |
| W2-D10 | Design DoS protection | DoS spec | ⬜ |
| W2-D11 | Design audit trail | Audit spec | ⬜ |
| W2-D12 | Design binary integrity check | Integrity spec | ⬜ |
| W2-D13 | Design failure fallback | Fallback spec | ⬜ |
| W2-D14 | Design testing hooks | Testing spec | ⬜ |
| W2-D15 | Design API specification | API spec | ⬜ |
| W2-D16 | Design migration path | Migration spec | ⬜ |
| W2-D17 | Design rollback strategy | Rollback spec | ⬜ |
| W2-D18 | Design documentation structure | Doc structure | ⬜ |
| W2-D19 | Design review process | Review process | ⬜ |
| W2-D20 | Design threat model | Threat model spec | ⬜ |

### Implementation (40 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W2-I01 | Implement Unix socket server | Socket code | ⬜ |
| W2-I02 | Implement Unix socket client | Socket code | ⬜ |
| W2-I03 | Implement SO_PEERCRED authentication | Auth code | ⬜ |
| W2-I04 | Implement message serialization | Serialization code | ⬜ |
| W2-I05 | Implement message deserialization | Deserialization code | ⬜ |
| W2-I06 | Implement error handling | Error code | ⬜ |
| W2-I07 | Implement timeout handling | Timeout code | ⬜ |
| W2-I08 | Implement retry logic | Retry code | ⬜ |
| W2-I09 | Implement nonce generation | Nonce code | ⬜ |
| W2-I10 | Implement replay protection | Replay code | ⬜ |
| W2-I11 | Implement message validation | Validation code | ⬜ |
| W2-I12 | Implement DoS protection | DoS code | ⬜ |
| W2-I13 | Implement audit trail | Audit code | ⬜ |
| W2-I14 | Implement binary integrity check | Integrity code | ⬜ |
| W2-I15 | Implement failure fallback | Fallback code | ⬜ |
| W2-I16 | Implement testing hooks | Testing code | ⬜ |
| W2-I17 | Implement API | API code | ⬜ |
| W2-I18 | Implement migration path | Migration code | ⬜ |
| W2-I19 | Implement rollback strategy | Rollback code | ⬜ |
| W2-I20 | Implement documentation | Doc code | ⬜ |
| W2-I21 | Write unit tests — Socket server | Test file | ⬜ |
| W2-I22 | Write unit tests — Socket client | Test file | ⬜ |
| W2-I23 | Write unit tests — Authentication | Test file | ⬜ |
| W2-I24 | Write unit tests — Message protocol | Test file | ⬜ |
| W2-I25 | Write unit tests — Error handling | Test file | ⬜ |
| W2-I26 | Write chaos tests — Network failure | Test file | ⬜ |
| W2-I27 | Write chaos tests — Timeout | Test file | ⬜ |
| W2-I28 | Write chaos tests — Malformed messages | Test file | ⬜ |
| W2-I29 | Write chaos tests — Replay attacks | Test file | ⬜ |
| W2-I30 | Write chaos tests — DoS attacks | Test file | ⬜ |
| W2-I31 | Write security tests — Spoofing | Test file | ⬜ |
| W2-I32 | Write security tests — Injection | Test file | ⬜ |
| W2-I33 | Write AnTT oracle soundness proofs | `.antt` file | ⬜ |
| W2-I34 | Write AnTT trust boundary proofs | `.antt` file | ⬜ |
| W2-I35 | Write AnTT authentication proofs | `.antt` file | ⬜ |
| W2-I36 | Verify AnTT proofs pass | Verification result | ⬜ |
| W2-I37 | Verify 100% unit coverage | Coverage report | ⬜ |
| W2-I38 | Verify 100% chaos coverage | Coverage report | ⬜ |
| W2-I39 | Verify security tests pass | Test result | ⬜ |
| W2-I40 | Verify threat model complete | Threat model review | ⬜ |

### Documentation (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W2-DOC01 | Create `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` *(owned by `F-S08` in Foundation; WP-2 updates only)* | Architecture document | ⬜ |
| W2-DOC02 | Create `docs/EXTERNAL_ORACLE_PROTOCOL.md` | Protocol document | ⬜ |
| W2-DOC03 | Create `docs/EXTERNAL_ORACLE_TRUST.md` | Trust document | ⬜ |
| W2-DOC04 | Create `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` *(owned by `F-S09` in Foundation; WP-2 updates only)* | Threat model | ⬜ |
| W2-DOC05 | Create `docs/EXTERNAL_ORACLE_AUTH.md` | Auth document | ⬜ |
| W2-DOC06 | Create `docs/EXTERNAL_ORACLE_MESSAGES.md` | Message document | ⬜ |
| W2-DOC07 | Create `docs/EXTERNAL_ORACLE_ERRORS.md` | Error document | ⬜ |
| W2-DOC08 | Create `docs/EXTERNAL_ORACLE_TIMEOUTS.md` | Timeout document | ⬜ |
| W2-DOC09 | Create `docs/EXTERNAL_ORACLE_RETRY.md` | Retry document | ⬜ |
| W2-DOC10 | Create `docs/EXTERNAL_ORACLE_AUDIT.md` | Audit document | ⬜ |
| W2-DOC11 | Create `docs/EXTERNAL_ORACLE_INTEGRITY.md` | Integrity document | ⬜ |
| W2-DOC12 | Create `docs/EXTERNAL_ORACLE_FALLBACK.md` | Fallback document | ⬜ |
| W2-DOC13 | Create `docs/EXTERNAL_ORACLE_TESTING.md` | Testing document | ⬜ |
| W2-DOC14 | Create `docs/EXTERNAL_ORACLE_MIGRATION.md` | Migration document | ⬜ |
| W2-DOC15 | Create `docs/EXTERNAL_ORACLE_REVIEW.md` | Review document | ⬜ |

### Review (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W2-R01 | Code review — Socket implementation | Review feedback | ⬜ |
| W2-R02 | Code review — Authentication | Review feedback | ⬜ |
| W2-R03 | Code review — Message protocol | Review feedback | ⬜ |
| W2-R04 | Code review — Error handling | Review feedback | ⬜ |
| W2-R05 | Code review — Timeout handling | Review feedback | ⬜ |
| W2-R06 | Security review — Threat model | Review feedback | ⬜ |
| W2-R07 | Security review — Authentication | Review feedback | ⬜ |
| W2-R08 | Security review — Message validation | Review feedback | ⬜ |
| W2-R09 | Security review — DoS protection | Review feedback | ⬜ |
| W2-R10 | Security review — Replay protection | Review feedback | ⬜ |
| W2-R11 | Testing review — Coverage | Review feedback | ⬜ |
| W2-R12 | Testing review — Security tests | Review feedback | ⬜ |
| W2-R13 | Documentation review | Review feedback | ⬜ |
| W2-R14 | Address review feedback | Feedback resolution | ⬜ |
| W2-R15 | Final approval | Approval document | ⬜ |

---

## WP-3: antt-appendvec Port (150 tasks)

### Analysis (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W3-A01 | Analyze lib.rs structure | Analysis document | ⬜ |
| W3-A02 | Analyze index.rs structure | Analysis document | ⬜ |
| W3-A03 | Analyze lib.rs (`Published(AtomicUsize)`) structure | Analysis document | ⬜ |
| W3-A04 | Analyze reserve.rs (+ `sha_ni.rs`) structure | Analysis document | ⬜ |
| W3-A05 | Analyze libc dependencies | Dependency map | ⬜ |
| W3-A06 | Analyze mmap/mprotect usage | Usage analysis | ⬜ |
| W3-A07 | Analyze atomic operations | Atomic analysis | ⬜ |
| W3-A08 | Analyze thread safety | Safety analysis | ⬜ |
| W3-A09 | Analyze memory invariants | Invariant list | ⬜ |
| W3-A10 | Analyze performance characteristics | Performance analysis | ⬜ |
| W3-A11 | Analyze test coverage | Coverage analysis | ⬜ |
| W3-A12 | Analyze API surface | API analysis | ⬜ |
| W3-A13 | Analyze error handling | Error analysis | ⬜ |
| W3-A14 | Analyze compatibility | Compatibility analysis | ⬜ |
| W3-A15 | Analyze migration requirements | Migration analysis | ⬜ |

### Design (25 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W3-D01 | Design Rattle AppendVec structure | Data structure spec | ⬜ |
| W3-D02 | Design Rattle arena structure | Data structure spec | ⬜ |
| W3-D03 | Design Rattle Published structure | Data structure spec | ⬜ |
| W3-D04 | Design Rattle reservation structure | Data structure spec | ⬜ |
| W3-D05 | Design memory management approach | Approach spec | ⬜ |
| W3-D06 | Design append-only invariant | Invariant spec | ⬜ |
| W3-D07 | Design atomic publication | Publication spec | ⬜ |
| W3-D08 | Design lazy commit | Commit spec | ⬜ |
| W3-D09 | Design thread safety model | Safety spec | ⬜ |
| W3-D10 | Design error handling | Error spec | ⬜ |
| W3-D11 | Design testing hooks | Testing spec | ⬜ |
| W3-D12 | Design API specification | API spec | ⬜ |
| W3-D13 | Design migration path | Migration spec | ⬜ |
| W3-D14 | Design rollback strategy | Rollback spec | ⬜ |
| W3-D15 | Design documentation structure | Doc structure | ⬜ |
| W3-D16 | Design review process | Review process | ⬜ |
| W3-D17 | Design property test strategy | Property spec | ⬜ |
| W3-D18 | Design fuzz test strategy | Fuzz spec | ⬜ |
| W3-D19 | Design chaos test strategy | Chaos spec | ⬜ |
| W3-D20 | Design variant test strategy | Variant spec | ⬜ |
| W3-D21 | Design mutation test strategy | Mutation spec | ⬜ |
| W3-D22 | Design AnTT proof strategy | Proof spec | ⬜ |
| W3-D23 | Design equivalence verification | Verification spec | ⬜ |
| W3-D24 | Design performance optimization | Optimization spec | ⬜ |
| W3-D25 | Design compatibility layer | Compatibility spec | ⬜ |

### Implementation (60 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W3-I01 | Implement AppendVec structure | `lib.rt` | ⬜ |
| W3-I02 | Implement arena structure | `arena.rt` | ⬜ |
| W3-I03 | Implement Published structure | `published.rt` | ⬜ |
| W3-I04 | Implement reservation structure | Reservation code | ⬜ |
| W3-I05 | Implement append operation | Append code | ⬜ |
| W3-I06 | Implement get operation | Get code | ⬜ |
| W3-I07 | Implement len operation | Len code | ⬜ |
| W3-I08 | Implement is_empty operation | IsEmpty code | ⬜ |
| W3-I09 | Implement atomic publication | Publication code | ⬜ |
| W3-I10 | Implement load operation | Load code | ⬜ |
| W3-I11 | Implement store operation | Store code | ⬜ |
| W3-I12 | Implement lazy commit | Commit code | ⬜ |
| W3-I13 | Implement memory invariants | Invariant checks | ⬜ |
| W3-I14 | Implement thread safety | Safety code | ⬜ |
| W3-I15 | Implement error handling | Error code | ⬜ |
| W3-I16 | Implement structured failure diagnostics | structured failure diagnostics code | ⬜ |
| W3-I17 | Implement testing hooks | Testing code | ⬜ |
| W3-I18 | Implement API | API code | ⬜ |
| W3-I19 | Implement migration path | Migration code | ⬜ |
| W3-I20 | Implement rollback strategy | Rollback code | ⬜ |
| W3-I21 | Implement documentation | Doc code | ⬜ |
| W3-I22 | Write unit tests — AppendVec | Test file | ⬜ |
| W3-I23 | Write unit tests — Arena | Test file | ⬜ |
| W3-I24 | Write unit tests — Published | Test file | ⬜ |
| W3-I25 | Write unit tests — Reservation | Test file | ⬜ |
| W3-I26 | Write unit tests — Append | Test file | ⬜ |
| W3-I27 | Write unit tests — Get | Test file | ⬜ |
| W3-I28 | Write unit tests — Len | Test file | ⬜ |
| W3-I29 | Write unit tests — IsEmpty | Test file | ⬜ |
| W3-I30 | Write unit tests — Publication | Test file | ⬜ |
| W3-I31 | Write unit tests — Load | Test file | ⬜ |
| W3-I32 | Write unit tests — Store | Test file | ⬜ |
| W3-I33 | Write unit tests — Commit | Test file | ⬜ |
| W3-I34 | Write property tests — Append-only | Test file | ⬜ |
| W3-I35 | Write property tests — Atomicity | Test file | ⬜ |
| W3-I36 | Write property tests — Thread safety | Test file | ⬜ |
| W3-I37 | Write fuzz tests — Random appends | Test file | ⬜ |
| W3-I38 | Write fuzz tests — Random gets | Test file | ⬜ |
| W3-I39 | Write fuzz tests — Concurrent access | Test file | ⬜ |
| W3-I40 | Write chaos tests — Memory pressure | Test file | ⬜ |
| W3-I41 | Write chaos tests — Thread races | Test file | ⬜ |
| W3-I42 | Write variant tests — Edge cases | Test file | ⬜ |
| W3-I43 | Write variant tests — Boundary conditions | Test file | ⬜ |
| W3-I44 | Write mutation tests | Test file | ⬜ |
| W3-I45 | Write AnTT correctness proofs | `.antt` file | ⬜ |
| W3-I46 | Write AnTT append-only proofs | `.antt` file | ⬜ |
| W3-I47 | Write AnTT atomicity proofs | `.antt` file | ⬜ |
| W3-I48 | Write AnTT thread safety proofs | `.antt` file | ⬜ |
| W3-I49 | Verify AnTT proofs pass | Verification result | ⬜ |
| W3-I50 | Verify 100% unit coverage | Coverage report | ⬜ |
| W3-I51 | Verify 100% property coverage | Coverage report | ⬜ |
| W3-I52 | Verify 100% fuzz coverage | Coverage report | ⬜ |
| W3-I53 | Verify 100% chaos coverage | Coverage report | ⬜ |
| W3-I54 | Verify 100% variant coverage | Coverage report | ⬜ |
| W3-I55 | Verify 100% mutation kill rate | Coverage report | ⬜ |
| W3-I56 | Verify behavior equivalence | Equivalence result | ⬜ |
| W3-I57 | Verify zero warnings | Build output | ⬜ |
| W3-I58 | Verify zero errors | Build output | ⬜ |
| W3-I59 | Verify zero unsafe | Code analysis | ⬜ |
| W3-I60 | Verify style compliance | Lint output | ⬜ |

### Documentation (25 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W3-DOC01 | Create `docs/ANTT_APPENDVEC_EQUIVALENCE.md` | Equivalence document | ⬜ |
| W3-DOC02 | Create `docs/ANTT_APPENDVEC_ARCHITECTURE.md` | Architecture document | ⬜ |
| W3-DOC03 | Create `docs/ANTT_APPENDVEC_API.md` | API document | ⬜ |
| W3-DOC04 | Create `docs/ANTT_APPENDVEC_INVARIANTS.md` | Invariant document | ⬜ |
| W3-DOC05 | Create `docs/ANTT_APPENDVEC_THREAD_SAFETY.md` | Safety document | ⬜ |
| W3-DOC06 | Create `docs/ANTT_APPENDVEC_PERFORMANCE.md` | Performance document | ⬜ |
| W3-DOC07 | Create `docs/ANTT_APPENDVEC_TESTING.md` | Testing document | ⬜ |
| W3-DOC08 | Create `docs/ANTT_APPENDVEC_MIGRATION.md` | Migration document | ⬜ |
| W3-DOC09 | Create `docs/ANTT_APPENDVEC_ROLLBACK.md` | Rollback document | ⬜ |
| W3-DOC10 | Create `docs/ANTT_APPENDVEC_REVIEW.md` | Review document | ⬜ |
| W3-DOC11 | Create `docs/ANTT_APPENDVEC_PROOFS.md` | Proof document | ⬜ |
| W3-DOC12 | Create `docs/ANTT_APPENDVEC_ERRORS.md` | Error document | ⬜ |
| W3-DOC13 | Create `docs/ANTT_APPENDVEC_COMPATIBILITY.md` | Compatibility document | ⬜ |
| W3-DOC14 | Create `docs/ANTT_APPENDVEC_USAGE.md` | Usage document | ⬜ |
| W3-DOC15 | Create `docs/ANTT_APPENDVEC_EXAMPLES.md` | Examples document | ⬜ |
| W3-DOC16 | Create `docs/ANTT_APPENDVEC_TROUBLESHOOTING.md` | Troubleshooting document | ⬜ |
| W3-DOC17 | Create `docs/ANTT_APPENDVEC_FAQ.md` | FAQ document | ⬜ |
| W3-DOC18 | Create `docs/ANTT_APPENDVEC_CHANGELOG.md` | Changelog document | ⬜ |
| W3-DOC19 | Create `docs/ANTT_APPENDVEC_LICENSE.md` | License document | ⬜ |
| W3-DOC20 | Create `docs/ANTT_APPENDVEC_CONTRIBUTING.md` | Contributing document | ⬜ |
| W3-DOC21 | Create `docs/ANTT_APPENDVEC_README.md` | README document | ⬜ |
| W3-DOC22 | Create `docs/ANTT_APPENDVEC_SPEC.md` | Specification document | ⬜ |
| W3-DOC23 | Create `docs/ANTT_APPENDVEC_DESIGN.md` | Design document | ⬜ |
| W3-DOC24 | Create `docs/ANTT_APPENDVEC_IMPLEMENTATION.md` | Implementation document | ⬜ |
| W3-DOC25 | Peer review | Review feedback | ⬜ |

### Review (25 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| W3-R01 | Code review — AppendVec | Review feedback | ⬜ |
| W3-R02 | Code review — Arena | Review feedback | ⬜ |
| W3-R03 | Code review — Published | Review feedback | ⬜ |
| W3-R04 | Code review — Reservation | Review feedback | ⬜ |
| W3-R05 | Code review — Append operation | Review feedback | ⬜ |
| W3-R06 | Code review — Get operation | Review feedback | ⬜ |
| W3-R07 | Code review — Publication | Review feedback | ⬜ |
| W3-R08 | Code review — Thread safety | Review feedback | ⬜ |
| W3-R09 | Code review — Error handling | Review feedback | ⬜ |
| W3-R10 | Design review — Architecture | Review feedback | ⬜ |
| W3-R11 | Design review — Invariants | Review feedback | ⬜ |
| W3-R12 | Design review — API | Review feedback | ⬜ |
| W3-R13 | Security review | Review feedback | ⬜ |
| W3-R14 | Performance review | Review feedback | ⬜ |
| W3-R15 | Testing review — Unit | Review feedback | ⬜ |
| W3-R16 | Testing review — Property | Review feedback | ⬜ |
| W3-R17 | Testing review — Fuzz | Review feedback | ⬜ |
| W3-R18 | Testing review — Chaos | Review feedback | ⬜ |
| W3-R19 | Testing review — Variant | Review feedback | ⬜ |
| W3-R20 | Testing review — Mutation | Review feedback | ⬜ |
| W3-R21 | Proof review — AnTT | Review feedback | ⬜ |
| W3-R22 | Documentation review | Review feedback | ⬜ |
| W3-R23 | Address review feedback | Feedback resolution | ⬜ |
| W3-R24 | Final approval | Approval document | ⬜ |
| W3-R25 | Gate 2 sign-off | Gate document | ⬜ |

---

## WP-4: antt-terms Port (150 tasks)

*[Similar structure to WP-3 with 150 tasks for antt-terms port]*

### Analysis (15 tasks)
- W4-A01 through W4-A15: Source analysis tasks

### Design (25 tasks)
- W4-D01 through W4-D25: Design tasks

### Implementation (60 tasks)
- W4-I01 through W4-I60: Implementation and testing tasks

### Documentation (25 tasks)
- W4-DOC01 through W4-DOC25: Documentation tasks

### Review (25 tasks)
- W4-R01 through W4-R25: Review tasks

---

## WP-5: Remaining Crates Port (~300 tasks)

*[5 crates × 60 tasks each = 300 tasks]*

### WP-5a: antt-elab Port (60 tasks)
- W5a-A01 through W5a-A15: Analysis tasks
- W5a-D01 through W5a-D25: Design tasks
- W5a-I01 through W5a-I60: Implementation and testing tasks
- W5a-DOC01 through W5a-DOC25: Documentation tasks
- W5a-R01 through W5a-R25: Review tasks

### WP-5b: antt-meter Port (60 tasks)
- W5b-A01 through W5b-A15: Analysis tasks
- W5b-D01 through W5b-D25: Design tasks
- W5b-I01 through W5b-I60: Implementation and testing tasks
- W5b-DOC01 through W5b-DOC25: Documentation tasks
- W5b-R01 through W5b-R25: Review tasks

### WP-5c: antt-native Port (60 tasks)
- W5c-A01 through W5c-A15: Analysis tasks
- W5c-D01 through W5c-D25: Design tasks
- W5c-I01 through W5c-I60: Implementation and testing tasks
- W5c-DOC01 through W5c-DOC25: Documentation tasks
- W5c-R01 through W5c-R25: Review tasks

### WP-5d: antt-process-sys Port (60 tasks)
- W5d-A01 through W5d-A15: Analysis tasks
- W5d-D01 through W5d-D25: Design tasks
- W5d-I01 through W5d-I60: Implementation and testing tasks
- W5d-DOC01 through W5d-DOC25: Documentation tasks
- W5d-R01 through W5d-R25: Review tasks

### WP-5e: antt-text Port (60 tasks)
- W5e-A01 through W5e-A15: Analysis tasks
- W5e-D01 through W5e-D25: Design tasks
- W5e-I01 through W5e-I60: Implementation and testing tasks
- W5e-DOC01 through W5e-DOC25: Documentation tasks
- W5e-R01 through W5e-R25: Review tasks

---

## WP-6: Kernel Port (100 tasks)

*[Similar structure to WP-3/WP-4 with 100 tasks for kernel port]*

### Analysis (10 tasks)
- W6-A01 through W6-A10: Analysis tasks

### Design (20 tasks)
- W6-D01 through W6-D20: Design tasks

### Implementation (40 tasks)
- W6-I01 through W6-I40: Implementation and testing tasks

### Documentation (15 tasks)
- W6-DOC01 through W6-DOC15: Documentation tasks

### Review (15 tasks)
- W6-R01 through W6-R15: Review tasks

---

## WP-7: Fixpoint Verification (50 tasks)

### Build & Verification (20 tasks)
- W7-B01 through W7-B20: Build and verification tasks

### Testing (15 tasks)
- W7-T01 through W7-T15: Testing tasks

### Documentation (10 tasks)
- W7-DOC01 through W7-DOC10: Documentation tasks

### Review (5 tasks)
- W7-R01 through W7-R05: Review tasks

---

## Ledger Statistics

| Category | Task Count |
|----------|------------|
| Foundation Phase | 50 |
| WP-1 (Two-Arena) | 100 |
| WP-2 (External Oracle) | 100 |
| WP-3 (antt-appendvec) | 150 |
| WP-4 (antt-terms) | 150 |
| WP-5 (5 crates) | 300 |
| WP-6 (Kernel Port) | 100 |
| WP-7 (Fixpoint) | 50 |
| **Total (`410` itemized + `1,050` range-expanded)** | **1,460** |

---

## Status Legend

| Symbol | Meaning |
|--------|---------|
| ⬜ | Not Started |
| 🟡 | In Progress |
| ✅ | Completed |
| ❌ | Blocked |
| ⏭️ | Skipped (not applicable) |

---

*Ledger Version: 2.0 (Expanded)*
*Created: 2026-12-30*
*Source: `MASTER_PLAN_RANT_SELF_HOSTING.md`*
*Total Tasks: ~1,000*
*Status: Ready for Team Assignment*
