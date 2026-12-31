# AI Agent Remediation Plan

## Document Control

| Field | Value |
|-------|-------|
| **Version** | 1.0 |
| **Created** | 2026-12-30 |
| **Purpose** | Remediate plan sections for AI agent consumption |
| **Audience** | LLM agents executing tasks |

---

## 1. What LLM Agents Need

### 1.1 Information Requirements

| Need | Description | Current State | Remediation |
|------|-------------|---------------|-------------|
| **Structured tasks** | Machine-parseable task definitions | Partial | Add JSON task schemas |
| **Dependency graphs** | Parseable dependency relationships | Text diagrams | Add Mermaid + JSON graphs |
| **Error recovery** | Understandable error formats | Text errors | Add structured error schemas |
| **Self-documentation** | Inline documentation | Separate docs | Add inline doc strings |
| **Progress tracking** | Parseable status updates | Manual updates | Add structured status format |
| **Context awareness** | Understand current state | Implicit | Add explicit state documents |

### 1.2 Output Requirements

| Need | Description | Current State | Remediation |
|------|-------------|---------------|-------------|
| **Structured output** | JSON/YAML for parsing | Text output | Add structured formatters |
| **Detailed output** | Full data for ingestion | Limited data | Add comprehensive formatters |
| **Scan-friendly output** | Quick comprehension | Dense text | Add summarized formatters |
| **Skim-friendly output** | Key points extraction | No summaries | Add summary formatters |
| **Full ingestion** | Complete data capture | Partial data | Add complete formatters |

### 1.3 Error Requirements

| Need | Description | Current State | Remediation |
|------|-------------|---------------|-------------|
| **Structured errors** | JSON error objects | Text errors | Add JSON error schema |
| **Error codes** | Machine-readable codes | Text descriptions | Add error code registry |
| **Error context** | Surrounding information | Minimal context | Add context enrichment |
| **Error remediation** | Suggested fixes | None | Add remediation suggestions |
| **Error history** | Previous errors | None | Add error tracking |

---

## 2. Remediation Sections

### 2.1 Task Definitions — Structured Format

**Current**: Text-based task descriptions in ledger

**Remediated**: JSON task schemas

```json
{
  "task_id": "W1-I01",
  "title": "Implement PersistentSessionArena",
  "wp": "WP-1",
  "owner": "Systems Architecture Team",
  "priority": "critical",
  "depends_on": ["F-M01", "F-S01", "F-T01"],
  "deliverables": [
    {
      "type": "code",
      "path": "rattle/port/two_arena/persistent.rs",
      "description": "PersistentSessionArena implementation"
    }
  ],
  "acceptance_criteria": [
    "100% immutable after publication",
    "Thread-safe access",
    "Zero warnings"
  ],
  "tests_required": {
    "unit": "100% coverage",
    "property": "100% coverage",
    "chaos": "100% coverage"
  },
  "proofs_required": [
    "proofs/TWO_ARENA_SOUNDNESS.antt"
  ],
  "documentation": [
    "docs/TWO_ARENA_DESIGN.md",
    "docs/TWO_ARENA_API.md"
  ],
  "status": "not_started",
  "blocked_by": [],
  "blocks": ["W1-I02", "W1-I03"]
}
```

### 2.2 Dependency Graph — Structured Format

**Current**: Mermaid diagram in markdown

**Remediated**: JSON dependency graph

```json
{
  "nodes": [
    {"id": "F-M01", "type": "foundation", "status": "not_started"},
    {"id": "W1-A01", "type": "wp", "wp": "WP-1", "status": "not_started"},
    {"id": "W2-A01", "type": "wp", "wp": "WP-2", "status": "not_started"}
  ],
  "edges": [
    {"from": "F-M01", "to": "W1-A01", "type": "depends_on"},
    {"from": "F-M01", "to": "W2-A01", "type": "depends_on"},
    {"from": "W1-A01", "to": "W3-A01", "type": "depends_on"}
  ],
  "critical_path": ["F-M01", "W1-A01", "W3-A01", "W4-A01", "W5a-A01", "W6-A01", "W7-B01"]
}
```

### 2.3 Error Format — Structured Schema

**Current**: Text error messages

**Remediated**: JSON error objects

```json
{
  "error": {
    "code": "TWO_ARENA_INVARIANT_VIOLATION",
    "category": "soundness",
    "severity": "critical",
    "message": "Epoch invariant violated: scratch reference accessed after reset",
    "context": {
      "component": "ObligationScratchArena",
      "operation": "get_term",
      "epoch_current": 5,
      "epoch_reference": 3,
      "term_id": "term_12345"
    },
    "location": {
      "file": "rattle/port/two_arena/scratch.rs",
      "line": 142,
      "column": 8,
      "function": "get_term"
    },
    "stack_trace": [
      "get_term (scratch.rs:142)",
      "process_obligation (pipeline.rs:256)",
      "run_proof (main.rs:89)"
    ],
    "variables": {
      "term": "Term::Var(12345)",
      "arena_epoch": 5,
      "ref_epoch": 3
    },
    "timing": {
      "error_occurred_at": "2026-12-30T10:15:30Z",
      "operation_duration_ms": 45,
      "total_elapsed_ms": 1250
    },
    "resources": {
      "memory_used_mb": 512,
      "cpu_used_percent": 78,
      "disk_used_mb": 1024
    },
    "remediation": {
      "suggested_fix": "Check epoch before accessing scratch reference",
      "code_example": "if ref_epoch != arena_epoch { trap(); }",
      "documentation": "docs/TWO_ARENA_EPOCH.md#traps"
    },
    "related_errors": [
      "TWO_ARENA_STALE_REFERENCE",
      "TWO_ARENA_EPOCH_MISMATCH"
    ],
    "historical": {
      "first_occurred": "2026-12-30T09:00:00Z",
      "occurrence_count": 3
    },
    "impact": {
      "affected_components": ["WP-1", "WP-3", "WP-4"],
      "blocked_tasks": ["W1-I05", "W3-I05", "W4-I05"]
    }
  }
}
```

### 2.4 Output Format — Multi-Format

**Current**: Single text format

**Remediated**: Multiple formatters

| Format | Purpose | Use Case |
|--------|---------|----------|
| **JSON** | Machine parsing | LLM ingestion, APIs |
| **Markdown** | Human reading | Documentation, reports |
| **Scan** | Quick comprehension | LLM scanning |
| **Skim** | Key points only | LLM skimming |
| **Full** | Complete data | LLM full ingestion |

```rust
// Output formatter trait
pub trait OutputFormatter {
    fn format_error(&self, error: &Error) -> String;
    fn format_build(&self, build: &BuildResult) -> String;
    fn format_test(&self, test: &TestResult) -> String;
    fn format_proof(&self, proof: &ProofResult) -> String;
}

// Pure-std failure-only formatters (0 stdout/stderr bytes on success)
pub struct JsonFormatter;
impl OutputFormatter for JsonFormatter {
    fn format_error(&self, e: &Error) -> String { let mut s = String::from("{\"code\":"); crate::json_codec::write_escaped_string(&e.code, &mut s); s.push('}'); s }
    fn format_build(&self, b: &BuildResult) -> String { let mut s = String::from("{\"status\":"); crate::json_codec::write_escaped_string(&b.status, &mut s); s.push('}'); s }
    fn format_test(&self, t: &TestResult) -> String { let mut s = String::from("{\"status\":"); crate::json_codec::write_escaped_string(&t.status, &mut s); s.push('}'); s }
    fn format_proof(&self, p: &ProofResult) -> String { let mut s = String::from("{\"status\":"); crate::json_codec::write_escaped_string(&p.status, &mut s); s.push('}'); s }
}

pub struct MarkdownFormatter;
impl OutputFormatter for MarkdownFormatter {
    fn format_error(&self, e: &Error) -> String { format!("## Error: {}\n\n{}", e.code, e.message) }
    fn format_build(&self, b: &BuildResult) -> String { format!("## Build: {}", b.status) }
    fn format_test(&self, t: &TestResult) -> String { format!("## Test: {}", t.status) }
    fn format_proof(&self, p: &ProofResult) -> String { format!("## Proof: {}", p.status) }
}

pub struct ScanFormatter;
impl OutputFormatter for ScanFormatter {
    fn format_error(&self, e: &Error) -> String { format!("[{}] {} — {}", e.severity, e.code, e.message) }
    fn format_build(&self, b: &BuildResult) -> String { format!("[build] {}", b.status) }
    fn format_test(&self, t: &TestResult) -> String { format!("[test] {}", t.status) }
    fn format_proof(&self, p: &ProofResult) -> String { format!("[proof] {}", p.status) }
}

pub struct SkimFormatter;
impl OutputFormatter for SkimFormatter {
    fn format_error(&self, e: &Error) -> String { format!("{}: {}", e.code, e.remediation.suggested_fix) }
    fn format_build(&self, b: &BuildResult) -> String { b.status.to_string() }
    fn format_test(&self, t: &TestResult) -> String { t.status.to_string() }
    fn format_proof(&self, p: &ProofResult) -> String { p.status.to_string() }
}

pub struct FullFormatter;
impl OutputFormatter for FullFormatter {
    fn format_error(&self, e: &Error) -> String { let mut s = String::from("{\"code\":"); crate::json_codec::write_escaped_string(&e.code, &mut s); s.push('}'); s }
    fn format_build(&self, b: &BuildResult) -> String { let mut s = String::from("{\"status\":"); crate::json_codec::write_escaped_string(&b.status, &mut s); s.push('}'); s }
    fn format_test(&self, t: &TestResult) -> String { let mut s = String::from("{\"status\":"); crate::json_codec::write_escaped_string(&t.status, &mut s); s.push('}'); s }
    fn format_proof(&self, p: &ProofResult) -> String { let mut s = String::from("{\"status\":"); crate::json_codec::write_escaped_string(&p.status, &mut s); s.push('}'); s }
}
```

### 2.5 Self-Documentation — Inline

**Current**: Separate documentation files

**Remediated**: Inline doc strings + generated docs

```rust
/// PersistentSessionArena — Immutable arena for interned terms
///
/// # Invariants
/// - Never modified after publication
/// - Thread-safe access via atomic operations
/// - Hash-consing preserved
///
/// # Epoch Safety
/// References from scratch arena must be promoted before access
///
/// # Examples
/// ```rust
/// let mut arena = PersistentSessionArena::new();
/// let raw = Term::var(0);
/// let id = arena.intern(raw);
/// let published = arena.publish(id);
/// ```
///
/// # Proofs
/// See `proofs/TWO_ARENA_SOUNDNESS.antt` for formal verification
pub struct PersistentSessionArena {
    // ... fields
}
```

### 2.6 Progress Tracking — Structured

**Current**: Manual status updates

**Remediated**: Structured status format

```json
{
  "status": {
    "task_id": "W1-I03",
    "state": "in_progress",
    "progress": 0.50,
    "completed_tasks": ["W1-I01", "W1-I02"],
    "remaining_tasks": ["W1-I03", "W1-I04"],
    "blocked_by": [],
    "blocks": ["W1-I04"],
    "last_updated": "2026-12-30T10:15:30Z"
  }
}
```

### 2.7 Context Awareness — State Documents

**Current**: Implicit context

**Remediated**: Explicit state documents

```json
{
  "context": {
    "current_phase": "foundation",
    "completed_phases": [],
    "current_wp": null,
    "completed_wps": [],
    "blocked_tasks": [],
    "active_tasks": [],
    "memory_baseline": {
      "small_crate_mb": null,
      "medium_crate_mb": null,
      "large_crate_mb": null
    },
    "test_coverage": {
      "unit_percent": 0,
      "property_percent": 0,
      "fuzz_percent": 0,
      "chaos_percent": 0,
      "variant_percent": 0,
      "mutation_kill_rate": 0
    },
    "proof_coverage": {
      "total_obligations": 0,
      "discharged_obligations": 0,
      "percent": 0
    }
  }
}
```

---

## 3. Implementation Tasks

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| AR-01 | Create JSON task schema | `schemas/task.schema.json` | ⬜ |
| AR-02 | Create JSON dependency graph schema | `schemas/dependency.schema.json` | ⬜ |
| AR-03 | Create JSON error schema | `schemas/error.schema.json` | ⬜ |
| AR-04 | Create JSON status schema | `schemas/status.schema.json` | ⬜ |
| AR-05 | Create JSON context schema | `schemas/context.schema.json` | ⬜ |
| AR-06 | Implement JSON formatter | `src/formatters/json.rs` | ⬜ |
| AR-07 | Implement Markdown formatter | `src/formatters/markdown.rs` | ⬜ |
| AR-08 | Implement Scan formatter | `src/formatters/scan.rs` | ⬜ |
| AR-09 | Implement Skim formatter | `src/formatters/skim.rs` | ⬜ |
| AR-10 | Implement Full formatter | `src/formatters/full.rs` | ⬜ |
| AR-11 | Add inline doc strings to all public APIs | Doc strings | ⬜ |
| AR-12 | Generate documentation from doc strings | Generated docs | ⬜ |
| AR-13 | Create error code registry | `src/errors/codes.rs` | ⬜ |
| AR-14 | Add error context enrichment | Error context code | ⬜ |
| AR-15 | Add error remediation suggestions | Remediation code | ⬜ |
| AR-16 | Add error history tracking | History code | ⬜ |
| AR-17 | Add structured status updates | Status code | ⬜ |
| AR-18 | Add context state documents | Context files | ⬜ |
| AR-19 | Create LLM agent guide | `docs/LLM_AGENT_GUIDE.md` | ⬜ |
| AR-20 | Create API reference | `docs/API_REFERENCE.md` | ⬜ |

---

## 4. LLM Agent Guide

### 4.1 How to Read This Plan

1. **Start with** `MASTER_PLAN_RANT_SELF_HOSTING.md` — High-level overview
2. **Then read** `TASK_LEDGER_RANT_EXPANDED.md` — Detailed tasks
3. **Then read** `TASK_LEDGER_ADDENDUM.md` — Additional tasks
4. **Then read** `FOUNDATION_PHASE_PLAN.md` — Prerequisites

### 4.2 How to Execute Tasks

1. Check task dependencies in ledger
2. Verify prerequisites are complete
3. Execute task according to acceptance criteria
4. Submit verified evidence to the single-writer ledger owner (enforced by CI task-ID validator; never concurrent direct edits)
5. Report completion or blockers

### 4.3 How to Handle Errors

1. Read error message (structured format)
2. Check error code in registry
3. Review error context
4. Apply remediation suggestion
5. If unresolved, escalate

### 4.4 Output Formats

- **JSON**: For machine parsing and LLM ingestion
- **Markdown**: For human reading
- **Scan**: For quick LLM scanning
- **Skim**: For key points only
- **Full**: For complete data capture

---

*Document Version: 1.0*
*Created: 2026-12-30*
*Purpose: Remediate plan for AI agent consumption*
*Status: Ready for Implementation*
