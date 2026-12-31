> **Status: DEFERRED — Post-Fixpoint Tooling RFC (Dueling-Agent Audit R10)**  
> Removed from the Foundation Phase and self-hosting `$image` critical path. `AST-N01..20` covers only 20 basic AST nodes (omitting lifetimes, generics, closures, macros, `unsafe`, and cubical/dependent-type terms) and `C01..C08` duplicates `rattle/compiler/`. Revisit only after WP-7 byte-identical self-hosting fixpoint is verified.

# Formal AST & Tooling — Task Addendum

## Addendum Control

| Field | Value |
|-------|-------|
| **Version** | 1.0 |
| **Created** | 2026-12-30 |
| **Purpose** | Add formal AST and tooling tasks |
| **Total Additional Tasks** | **~100** |

---

## Addendum Summary

| Category | Tasks | Status |
|----------|-------|--------|
| **Formal AST Definition** | ~30 | ⬜ Not Started |
| **AST Implementation** | ~30 | ⬜ Not Started |
| **Parser/Compiler Tooling** | ~20 | ⬜ Not Started |
| **Verification Tooling** | ~20 | ⬜ Not Started |
| **Total Addendum** | **~100** | **⬜ Not Started** |

---

## Formal AST Definition Tasks (~30)

### AST Schema Design (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| AST-D01 | Define AST node types | AST type specification | ⬜ |
| AST-D02 | Define AST node structure | Node structure spec | ⬜ |
| AST-D03 | Define AST properties | Property specification | ⬜ |
| AST-D04 | Define AST invariants | Invariant specification | ⬜ |
| AST-D05 | Define AST transformations | Transformation spec | ⬜ |
| AST-D06 | Define AST serialization | Serialization spec | ⬜ |
| AST-D07 | Define AST deserialization | Deserialization spec | ⬜ |
| AST-D08 | Define AST validation | Validation spec | ⬜ |
| AST-D09 | Define AST equivalence | Equivalence spec | ⬜ |
| AST-D10 | Define AST optimization | Optimization spec | ⬜ |

### AST Node Types (20 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| AST-N01 | Define Literal node | Literal AST node | ⬜ |
| AST-N02 | Define Identifier node | Identifier AST node | ⬜ |
| AST-N03 | Define BinaryOp node | BinaryOp AST node | ⬜ |
| AST-N04 | Define UnaryOp node | UnaryOp AST node | ⬜ |
| AST-N05 | Define Call node | Call AST node | ⬜ |
| AST-N06 | Define Function node | Function AST node | ⬜ |
| AST-N07 | Define Struct node | Struct AST node | ⬜ |
| AST-N08 | Define Enum node | Enum AST node | ⬜ |
| AST-N09 | Define Trait node | Trait AST node | ⬜ |
| AST-N10 | Define Impl node | Impl AST node | ⬜ |
| AST-N11 | Define Module node | Module AST node | ⬜ |
| AST-N12 | Define Use node | Use AST node | ⬜ |
| AST-N13 | Define If node | If AST node | ⬜ |
| AST-N14 | Define Match node | Match AST node | ⬜ |
| AST-N15 | Define Loop node | Loop AST node | ⬜ |
| AST-N16 | Define While node | While AST node | ⬜ |
| AST-N17 | Define For node | For AST node | ⬜ |
| AST-N18 | Define Return node | Return AST node | ⬜ |
| AST-N19 | Define Break node | Break AST node | ⬜ |
| AST-N20 | Define Continue node | Continue AST node | ⬜ |

---

## AST Implementation Tasks (~30)

### AST Data Structures (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| AST-I01 | Implement AST node trait | `src/ast/node.rs` | ⬜ |
| AST-I02 | Implement Literal node | `src/ast/literal.rs` | ⬜ |
| AST-I03 | Implement Identifier node | `src/ast/identifier.rs` | ⬜ |
| AST-I04 | Implement BinaryOp node | `src/ast/binary_op.rs` | ⬜ |
| AST-I05 | Implement UnaryOp node | `src/ast/unary_op.rs` | ⬜ |
| AST-I06 | Implement Call node | `src/ast/call.rs` | ⬜ |
| AST-I07 | Implement Function node | `src/ast/function.rs` | ⬜ |
| AST-I08 | Implement Struct node | `src/ast/struct.rs` | ⬜ |
| AST-I09 | Implement Enum node | `src/ast/enum.rs` | ⬜ |
| AST-I10 | Implement Trait node | `src/ast/trait.rs` | ⬜ |
| AST-I11 | Implement Impl node | `src/ast/impl.rs` | ⬜ |
| AST-I12 | Implement Module node | `src/ast/module.rs` | ⬜ |
| AST-I13 | Implement Use node | `src/ast/use.rs` | ⬜ |
| AST-I14 | Implement control flow nodes | `src/ast/control_flow.rs` | ⬜ |
| AST-I15 | Implement AST visitor pattern | `src/ast/visitor.rs` | ⬜ |

### AST Operations (15 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| AST-I16 | Implement AST serialization | `src/ast/serialize.rs` | ⬜ |
| AST-I17 | Implement AST deserialization | `src/ast/deserialize.rs` | ⬜ |
| AST-I18 | Implement AST validation | `src/ast/validate.rs` | ⬜ |
| AST-I19 | Implement AST equivalence | `src/ast/equivalence.rs` | ⬜ |
| AST-I20 | Implement AST transformation | `src/ast/transform.rs` | ⬜ |
| AST-I21 | Implement AST optimization | `src/ast/optimize.rs` | ⬜ |
| AST-I22 | Implement AST pretty printing | `src/ast/pretty.rs` | ⬜ |
| AST-I23 | Implement AST diffing | `src/ast/diff.rs` | ⬜ |
| AST-I24 | Implement AST querying | `src/ast/query.rs` | ⬜ |
| AST-I25 | Implement AST rewriting | `src/ast/rewrite.rs` | ⬜ |
| AST-I26 | Write unit tests — AST nodes | Test files | ⬜ |
| AST-I27 | Write unit tests — AST operations | Test files | ⬜ |
| AST-I28 | Write property tests — AST invariants | Test files | ⬜ |
| AST-I29 | Write AnTT proofs — AST correctness | `.antt` files | ⬜ |
| AST-I30 | Verify 100% AST coverage | Coverage report | ⬜ |

---

## Parser/Compiler Tooling Tasks (~20)

### Parser Implementation (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| P01 | Implement lexer | `src/parser/lexer.rs` | ⬜ |
| P02 | Implement token definitions | `src/parser/token.rs` | ⬜ |
| P03 | Implement parser combinators | `src/parser/combinators.rs` | ⬜ |
| P04 | Implement expression parser | `src/parser/expression.rs` | ⬜ |
| P05 | Implement statement parser | `src/parser/statement.rs` | ⬜ |
| P06 | Implement type parser | `src/parser/type.rs` | ⬜ |
| P07 | Implement module parser | `src/parser/module.rs` | ⬜ |
| P08 | Implement error recovery | `src/parser/error.rs` | ⬜ |
| P09 | Write parser tests | Test files | ⬜ |
| P10 | Verify parser correctness | Verification report | ⬜ |

### Compiler Tooling (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| C01 | Implement semantic analyzer | `src/compiler/semantic.rs` | ⬜ |
| C02 | Implement type checker | `src/compiler/type_check.rs` | ⬜ |
| C03 | Implement borrow checker | `src/compiler/borrow.rs` | ⬜ |
| C04 | Implement lifetime checker | `src/compiler/lifetime.rs` | ⬜ |
| C05 | Implement MIR generator | `src/compiler/mir.rs` | ⬜ |
| C06 | Implement code generator | `src/compiler/codegen.rs` | ⬜ |
| C07 | Implement optimizer | `src/compiler/optimize.rs` | ⬜ |
| C08 | Implement linker | `src/compiler/link.rs` | ⬜ |
| C09 | Write compiler tests | Test files | ⬜ |
| C10 | Verify compiler correctness | Verification report | ⬜ |

---

## Verification Tooling Tasks (~20)

### Proof Verification Tooling (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| V01 | Implement proof obligation extractor | `src/verification/extract.rs` | ⬜ |
| V02 | Implement proof obligation serializer | `src/verification/serialize.rs` | ⬜ |
| V03 | Implement proof obligation deserializer | `src/verification/deserialize.rs` | ⬜ |
| V04 | Implement proof checker interface | `src/verification/checker.rs` | ⬜ |
| V05 | Implement proof result parser | `src/verification/result.rs` | ⬜ |
| V06 | Implement proof receipt generator | `src/verification/receipt.rs` | ⬜ |
| V07 | Implement proof verification | `src/verification/verify.rs` | ⬜ |
| V08 | Write verification tests | Test files | ⬜ |
| V09 | Verify verification correctness | Verification report | ⬜ |
| V10 | Create `docs/VERIFICATION_TOOLING.md` | Documentation | ⬜ |

### Testing Tooling (10 tasks)

| ID | Task | Deliverable | Status |
|----|------|-------------|--------|
| T01 | Implement test runner | `src/testing/runner.rs` | ⬜ |
| T02 | Implement test reporter | `src/testing/reporter.rs` | ⬜ |
| T03 | Implement coverage analyzer | `src/testing/coverage.rs` | ⬜ |
| T04 | Implement mutation analyzer | `src/testing/mutation.rs` | ⬜ |
| T05 | Implement chaos injector | `src/testing/chaos.rs` | ⬜ |
| T06 | Implement fuzz driver | `src/testing/fuzz.rs` | ⬜ |
| T07 | Implement property tester | `src/testing/property.rs` | ⬜ |
| T08 | Write testing tool tests | Test files | ⬜ |
| T09 | Verify testing tool correctness | Verification report | ⬜ |
| T10 | Create `docs/TESTING_TOOLING.md` | Documentation | ⬜ |

---

## Addendum Statistics

| Category | Task Count |
|----------|------------|
| Formal AST Definition | 30 |
| AST Implementation | 30 |
| Parser/Compiler Tooling | 20 |
| Verification Tooling | 20 |
| **Total Addendum** | **100** |
| **Active Plan Total (`canonical_tasks.json` = 2,360; this ledger adds 100 Deferred Post-Fixpoint tasks)** | **1,200** |
| **Grand Total** | **1,780 catalog total (1,680 active + 100 deferred here)** |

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

*Addendum Version: 1.0*
*Created: 2026-12-30*
*Purpose: Add formal AST and tooling tasks*
*Total Tasks: 1,780 catalog total (1,680 active + 100 deferred here)*
*Status: Ready for Team Assignment*
