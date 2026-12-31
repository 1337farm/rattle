# Multi-AI-Team Dispatch Protocol & Foundation Day-1 Runbook

**Status:** Authoritative — Execution Protocol (v1.0.0)  
**Pinned Baseline:** `1337farm/rattle@feat/wasm-target` (`ad5c4ffbce4b62885369ac06bec749fd464c49c0`)  
**Canonical Task Graph:** `docs/rant-self-hosting/canonical_tasks.json`  
**Technical Contracts:** `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md`

---

## 1. Zero-Conflict Exclusive Write-Path Partitions (11 Teams)

No AI team may modify any path outside its assigned `exclusive_write_paths`. Every task `t` additionally owns its exact single self-receipt file `artifacts/receipts/<task-id>.json` (never the `artifacts/receipts/` directory prefix; `ledger-owner` reads/archives receipts at merge without claiming directory ownership). Any diff touching an unowned path or another task's receipt file triggers an **immediate hard-halt** (0 retries) at the `ledger-owner` gate.

| Team ID | Owned WPs | Exclusive Write Paths (Disjoint Prefixes) | Forbidden Paths |
|---|---|---|---|
| `foundation` | `F` (`F-M/S/T/C/P`) | `artifacts/foundation/`, `docs/MEMORY_BASELINE.md`, `docs/TESTING_STRATEGY.md`, `docs/TARGET_CONFIRMATION.md`, `docs/DELIVERY_PLAN.md`, `docs/TEAM_CAPACITY_ASSESSMENT.md`, `docs/EXTERNAL_ORACLE_ARCHITECTURE.md`, `docs/EXTERNAL_ORACLE_THREAT_MODEL.md`, `tools/rattle-testkit/` | `tools/rattle-build/src/`, `antt/`, `rattle/port/`, `rant-oracle/` |
| `systems-arch` | `WP-1` | `rattle/port/two-arena/`, `proofs/two-arena/`, `docs/TWO_ARENA_DESIGN.md`, `docs/TWO_ARENA_API.md`, `docs/ports/systems-arch/`, `tests/two_arena/` | `rattle/port/antt-*/`, `rant-oracle/`, `tools/rattle-build/` |
| `sec-verif` | `WP-2`, `WP-6` | `rant-oracle/`, `rattle/port/kernels/`, `proofs/oracle/`, `proofs/kernels/`, `docs/KERNEL_TRUST_BOUNDARY.md`, `docs/EXTERNAL_ORACLE_VERIFICATION.md` | `tools/rattle-build/Cargo.toml`, `rattle/port/two-arena/` |
| `compiler-a` | `WP-3`, `WP-5f`, `WP-5g`, `WP-5h` | `rattle/port/antt-appendvec/`, `rattle/port/antt-bytes/`, `rattle/port/antt-formats/`, `rattle/port/antt-ide/`, `proofs/antt-appendvec/`, `proofs/antt-bytes/`, `proofs/antt-formats/`, `proofs/antt-ide/`, `docs/ports/compiler-a/` | All other `rattle/port/*` |
| `compiler-b` | `WP-4`, `WP-5k`, `WP-5l` | `rattle/port/antt-terms/`, `rattle/port/antt-matches/`, `rattle/port/antt-tree/`, `proofs/antt-terms/`, `proofs/antt-matches/`, `proofs/antt-tree/`, `docs/ports/compiler-b/` | All other `rattle/port/*` |
| `compiler-c` | `WP-5a`, `WP-5e` | `rattle/port/antt-elab/`, `rattle/port/antt-text/`, `proofs/antt-elab/`, `proofs/antt-text/`, `docs/ports/compiler-c/` | All other `rattle/port/*` |
| `compiler-d` | `WP-5b`, `WP-5d`, `WP-5m` | `rattle/port/antt-meter/`, `rattle/port/antt-process-sys/`, `rattle/port/antt-values/`, `proofs/antt-meter/`, `proofs/antt-process-sys/`, `proofs/antt-values/`, `docs/ports/compiler-d/` | All other `rattle/port/*` |
| `compiler-e` | `WP-5c`, `WP-5i`, `WP-5j` | `rattle/port/antt-native/`, `rattle/port/antt-refiner/`, `rattle/port/antt-tactics/`, `proofs/antt-native/`, `proofs/antt-refiner/`, `proofs/antt-tactics/`, `docs/ports/compiler-e/` | All other `rattle/port/*` |
| `compiler-f` | `WP-5n`, `WP-5o`, `WP-5p` | `rattle/port/antt-proved-kernel/`, `rattle/port/antt-proved-store/`, `rattle/port/antt-proved-wide/`, `proofs/antt-proved-kernel/`, `proofs/antt-proved-store/`, `proofs/antt-proved-wide/`, `docs/ports/compiler-f/` | `rattle/port/kernels/judge/` |
| `qa` | `WP-7`, `ADD-DE`, `ADD-NC`, `ADD-RE` | `docs/FIXPOINT_VERIFICATION.md`, `docs/BENCHMARK_REPORT.md`, `docs/SECURITY_AUDIT.md`, `docs/MEMORY_PROFILING_REPORT.md`, `proofs/fixpoint/`, `docs/examples/`, `examples/rant/`, `docs/diagnostics/`, `tools/rattle-build/tests/fixpoint.rs` | `rattle/port/`, `rant-oracle/` |
| `ledger-owner` | `AR`, `ADD-AG`, ledger merges | `docs/rant-self-hosting/`, `docs/agents/`, `AGENT.md`, `scripts/verify_rant_plans.sh` | All `rattle/port/` and `rant-oracle/` source paths |

**Workspace placement invariant:** `tools/rattle-testkit/` and `rant-oracle/` live in their own Cargo workspace manifests (strictly outside `antt/Cargo.lock` so `rattle/bootstrap/steps.sh:48-51` `require_same_crates` is never disturbed, and strictly outside `tools/rattle-build/Cargo.toml` so `tools/rattle-build/` remains pure-`std` with empty `[dependencies]`).

---

## 2. Branching, Single-Writer Merge Queue & Handoff Receipt

1. **Branch Naming:** `feature/rant-<wp-lower>-<task-id-lower>` (e.g., `feature/rant-f-f-m02`). Direct commits to `feat/wasm-target` or `main` are forbidden.
2. **Single-Writer Ledger Merge Queue:**
   - Worker AI teams NEVER edit `docs/rant-self-hosting/canonical_tasks.json` or any Markdown ledger directly.
   - Upon finishing a task, the worker team writes a signed handoff receipt JSON to `artifacts/receipts/<task-id>.json` and pushes its feature branch.
   - `ledger-owner` processes receipts sequentially (FIFO by topological tier):
     1. Verifies `git diff --name-only BASE..HEAD` is a strict subset of `task.exclusive_write_paths`.
     2. Verifies all `depends_on` tasks are `completed` in `canonical_tasks.json`.
     3. Re-runs `task.verification_cmd` (wrapping `cargo test`/`cargo build`/`recheck.sh` via `./scripts/quiet_gate.sh` so passing runs emit literally `0` bytes stdout and `0` bytes stderr) and verifies exit `0`, `stdout_bytes == 0`, `stderr_bytes == 0`, and exact SHA-256 of every declared output.
     4. For any `WP-6`/`WP-7`/`recheck.sh` task, verifies `kernel_mode == "both"` (`KERNEL=both`) and pinned `oracle_binary_sha256`.
     5. Updates `canonical_tasks.json` (`status: "completed"`), runs `scripts/verify_rant_plans.sh`, and dispatches `1337farm/mac-hub@mac-signal` (`mode: auto`, `gates: cmd`) to merge into `feat/wasm-target`.

### Handoff Receipt JSON Schema (`receipt.schema.json`)

```json
{
  "schema_version": "1.0.0",
  "task_id": "F-M02",
  "wp": "F",
  "team": "foundation",
  "branch": "feature/rant-f-f-m02",
  "base_sha": "ad5c4ffbce4b62885369ac06bec749fd464c49c0",
  "commit_sha": "0000000000000000000000000000000000000000",
  "attempt": 1,
  "status": "pass",
  "kernel_mode": "not_required",
  "oracle_binary_sha256": null,
  "gates": {
    "unit_tests": "124/124",
    "unit_line_cov": "100/100",
    "property_tests": "0/0",
    "fuzz_branches": "0/0",
    "chaos_faults": "0/0",
    "variant_cases": "0/0",
    "mutation_killed": "0/0",
    "antt_proofs_admitted": "0/0 (0 rejected, 0 holes)",
    "stdout_bytes": 0,
    "stderr_bytes": 0
  },
  "outputs": [
    { "path": "artifacts/foundation/f-m02.json", "sha256": "<64-hex>", "bytes": 0 }
  ],
  "verification_cmd": "...",
  "exit_code": 0
}
```

---

## 3. Circuit Breakers & Escalation

- **Max Retries:** `2` retries per task (`3` total attempts). On the 3rd failure, emit a failure receipt (`status: "blocked"`), halt immediately, and escalate to `ledger-owner`.
- **Immediate Hard-Halt (`0` retries):**
  1. Any file modified outside `exclusive_write_paths`.
  2. Any external dependency added to `tools/rattle-build/Cargo.toml`.
  3. Any Python file (`.py`) added to `tools/rattle-build/` or CI gate scripts.
  4. Any non-zero `rejected` or `holes` count from `antt check --no-cache`.
  5. Any removal of `overflow-checks = true` or `package.antt-appendvec.debug-assertions = true`.
  6. Any `recheck.sh` invocation omitting `KERNEL=both`.

---

## 4. Foundation Phase Day-1 Nut-and-Bolt Runbook (All 60 `F-*` Tasks)

### Prerequisite Build (Zero-Output Verified)
```sh
set -euo pipefail
RUSTFLAGS="-D warnings" cargo build --release --offline --locked --quiet --manifest-path tools/rattle-build/Cargo.toml
```

### 4.1 Memory Profiling (`F-M01..F-M15`)
> **Host Profiler Note:** `/usr/bin/time`, `valgrind`, and `heaptrack` are not guaranteed present in sandboxed VMs. Use `./tools/rattle-build/target/release/rattle-build profile-step` (pure-`std` `/proc/<pid>/status` `VmHWM`/`VmRSS` + `--json`) as the **primary profiler**, and `./tools/rattle-build/target/release/rattle-build cutoff-report` for `F-M15`. Record allocation-site flamegraphs (`heaptrack`) as `[ENV_GATE]` when unavailable.

- **`F-M01`:** Inventory available profilers into `artifacts/foundation/tools.txt` and build release `rattle-build`.
- **`F-M02..F-M04`:** Run `rattle-build profile-step --json` on `antt check --no-cache` against `tools/rattle-build/proofs/Lib.antt` (`small-stdlib-typing`), `FormalInvariants.antt` (`crate3k-typing`), and `tools/rattle-build/proofs/` (`large-stdlib-theorem`) -> `artifacts/foundation/f-m0{2,3,4}.json`.
- **`F-M05..F-M07`:** Run `rattle-build profile-step --json` on `cargo build --offline --locked --manifest-path antt/Cargo.toml -p {antt-process-sys,antt-terms,antt-elab}` -> `artifacts/foundation/f-m0{5,6,7}.json`.
- **`F-M08..F-M13`:** Capture `rattle-build bootstrap-plan --profile low-ram --json` and profile `rattle/bootstrap/steps.sh` Stages `0..5` -> `artifacts/foundation/f-m08.json`..`f-m13.json` (emit explicit `[ENV_GATE]` receipt if musl/antt stage0 binary is absent on host).
- **`F-M14`:** Rank top-10 peak RSS consumers from `f-m02..13.json` into `docs/MEMORY_BASELINE.md` and emit `artifacts/foundation/samples.kv` for `F-M15`.
- **`F-M15`:** Run `rattle-build cutoff-report --input artifacts/foundation/samples.kv --json > artifacts/foundation/f-m15.json`.

### 4.2 Security Architecture (`F-S01..F-S15`)
- Authoritative wire schema, 7-code exit table (`0..6`), parent-spawned anonymous `socketpair` + pinned upstream Rust `judge` DDC flow, and `SO_PEERCRED` UID-only ACL are locked in `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md` §2.
- `F-S01..F-S08` produce `docs/EXTERNAL_ORACLE_ARCHITECTURE.md` and `artifacts/foundation/schemas/oracle_ipc.schema.json`.
- `F-S09..F-S15` produce `docs/EXTERNAL_ORACLE_THREAT_MODEL.md` (mapping `TV-01..TV-08` 1:1 to mitigations and test IDs, including Stage-1 `antt.shims`/`rattle.imports` sandbox-escape mitigation per `rattle/bootstrap/recheck/README.md:28`) and `artifacts/foundation/f-s15-security-review.md`.

### 4.3 Testing Framework (`F-T01..F-T15`)
- Build standalone pure-`std` zero-dependency crate **`tools/rattle-testkit/`** with compilable traits/runners for `PropertyTest<T>`, `Fuzzer`, `FaultRegistry` (`F_1..F_m`), `VariantSuite` (`V_1..V_p`), and AST/token-aware `Mutator`.
- Verification gate: `RUSTFLAGS="-D warnings" cargo test --offline --locked --quiet --manifest-path tools/rattle-testkit/Cargo.toml` (exit `0`, 0 warnings, 100% unit pass).
- Produce `docs/TESTING_STRATEGY.md` containing the finite registry definitions (`I_1..I_k`, `F_1..F_m`, `V_1..V_p`, `B_1..B_b`, AST mutation operator catalog).

### 4.4 Target Confirmation & Foundation Sign-Off (`F-C01..F-C10`, `F-P01..F-P05`)
- Produce the three canonical deliverables (single canonical filename set — zero aliases):
  1. `docs/TARGET_CONFIRMATION.md` (empirical RSS thresholds from `docs/MEMORY_BASELINE.md` vs. `recheck/README.md:40` 33–41 GB reality; signed finite-registry thresholds for every WP).
  2. `docs/DELIVERY_PLAN.md` (strictly gate-ordered `F0 -> T0 -> T1 -> T2 -> T3 -> T4 -> T5 -> T6`, zero timelines).
  3. `docs/TEAM_CAPACITY_ASSESSMENT.md` (critical-path parallelism across the 11 teams, zero velocity/calendar estimates).
- Foundation exit gate: `60/60` `F-*` tasks `completed` in `canonical_tasks.json` AND `scripts/verify_rant_plans.sh` exits `0`.
