# Canonical Task Graph Schema & LOC-Tiered Sizing Specification

**Status:** Authoritative — Normative Schema (v1.0.0)  
**Pinned Baseline:** `1337farm/rattle@feat/wasm-target` (`ad5c4ffbce4b62885369ac06bec749fd464c49c0`)  
**Source of Truth:** `docs/rant-self-hosting/canonical_tasks.json`  
**Validator:** `scripts/verify_rant_plans.sh` (Zero-Python: POSIX `sh` + `jq -e` + `tsort` + `grep`)

---

## 1. Authoritative Precedence

`docs/rant-self-hosting/canonical_tasks.json` is the **sole machine-readable source of truth** for task IDs, dependencies, team assignments, exclusive write paths, verification commands, and status. Markdown ledgers (`TASK_LEDGER_RANT_EXPANDED.md`, `TASK_LEDGER_ADDENDUM.md`) are human-readable views; any discrepancy is resolved in favor of `canonical_tasks.json` and flagged by `scripts/verify_rant_plans.sh`.

---

## 2. Canonical Task Graph JSON Schema (`canonical_task.schema.json`)

Every task object in `canonical_tasks.json` MUST satisfy:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "rattle://docs/rant-self-hosting/schemas/canonical_task.schema.json",
  "title": "RantCanonicalTaskGraph",
  "type": "object",
  "required": ["schema_version", "base_sha", "total_tasks", "sizing_policy", "tasks"],
  "additionalProperties": false,
  "properties": {
    "schema_version": { "const": "1.0.0" },
    "base_sha": { "type": "string", "pattern": "^[0-9a-f]{40}$" },
    "total_tasks": { "type": "integer", "minimum": 1 },
    "sizing_policy": { "type": "object" },
    "tasks": {
      "type": "array",
      "items": { "$ref": "#/$defs/task" }
    }
  },
  "$defs": {
    "task": {
      "type": "object",
      "required": [
        "id", "title", "phase", "wp", "tier", "team", "depends_on",
        "exclusive_write_paths", "inputs", "outputs",
        "verification_cmd", "acceptance_criteria", "status"
      ],
      "additionalProperties": false,
      "properties": {
        "id": {
          "type": "string",
          "pattern": "^(F-(M|S|T|C|P)[0-9]{2}|W([1-467]|5[a-p])-(A|D|I|B|T|DOC|R)[0-9]{2}|(DE|AG|NC|RE|AR)-[0-9]{2})$"
        },
        "title": { "type": "string", "minLength": 3 },
        "phase": {
          "enum": ["foundation", "core_ports", "expansion", "kernels", "fixpoint", "addendum", "remediation"]
        },
        "wp": {
          "type": "string",
          "pattern": "^(F|WP-[1-467]|WP-5[a-p]|ADD-(DE|AG|NC|RE)|AR)$"
        },
        "tier": {
          "enum": ["F0", "T0", "T1", "T2", "T3", "T4", "T5", "T6"]
        },
        "team": {
          "enum": [
            "foundation", "systems-arch", "sec-verif",
            "compiler-a", "compiler-b", "compiler-c", "compiler-d", "compiler-e", "compiler-f",
            "qa", "ledger-owner"
          ]
        },
        "depends_on": { "type": "array", "items": { "type": "string" }, "uniqueItems": true },
        "exclusive_write_paths": {
          "type": "array",
          "items": { "type": "string", "pattern": "^[^/*].*" },
          "minItems": 1,
          "uniqueItems": true
        },
        "inputs": { "type": "array", "items": { "type": "string" }, "uniqueItems": true },
        "outputs": { "type": "array", "items": { "type": "string" }, "minItems": 1, "uniqueItems": true },
        "verification_cmd": { "type": "string", "minLength": 1 },
        "acceptance_criteria": {
          "type": "array",
          "minItems": 1,
          "items": {
            "type": "object",
            "required": ["id", "metric", "numerator_expr", "denominator_expr", "operator", "threshold", "zero_output_required"],
            "additionalProperties": false,
            "properties": {
              "id": { "type": "string" },
              "metric": {
                "enum": [
                  "unit_line_cov", "property_cov", "fuzz_branch_cov",
                  "chaos_fault_cov", "variant_cov", "mutation_kill_rate",
                  "antt_proof_discharged", "zero_warnings", "zero_errors",
                  "zero_stdout_stderr", "byte_identical", "artifact_exists_sha256", "exit_code"
                ]
              },
              "numerator_expr": { "type": "string" },
              "denominator_expr": { "type": "string" },
              "operator": { "enum": ["==", ">=", "<="] },
              "threshold": { "type": ["integer", "number", "boolean"] },
              "zero_output_required": { "type": "boolean" }
            }
          }
        },
        "status": { "enum": ["not_started", "in_progress", "blocked", "completed"] }
      }
    }
  }
}
```

---

## 3. Deterministic LOC-Tiered Crate Task Sizing Rule

To eliminate synthetic busywork on tiny crates (e.g., 57-line `antt-proved-wide` or 104-line `antt-process-sys`) while keeping 100% finite verification gates on every crate, every `WP-5a..5p` crate is sized deterministically from its verified `src/` `.rs` line count at `1337farm/rattle@ad5c4ffbc`:

| Sizing Tier | Rule (`src/` `.rs` lines) | Tasks / Crate | Sub-Task Breakdown (`A / D / I / DOC / R`) | Assigned Crates (`WP-5a..5p`) |
|---|---|---:|---|---|
| **Compact (`XS/S`)** | `< 600` | **20** | `A:2, D:3, I:9, DOC:3, R:3` | `antt-proved-wide` (`57`), `antt-process-sys` (`104`), `antt-ide` (`432`), `antt-meter` (`509`) |
| **Standard (`M`)** | `600 .. 9,999` | **60** | `A:6, D:10, I:26, DOC:9, R:9` | `antt-native` (`1,685`), `antt-proved-store` (`2,125`), `antt-bytes` (`3,026`), `antt-formats` (`3,759`), `antt-tree` (`5,986`) |
| **Full (`L`)** | `>= 10,000` | **150** | `A:15, D:25, I:60, DOC:25, R:25` | `antt-proved-kernel` (`15,781`), `antt-values` (`32,282`), `antt-text` (`45,270`), `antt-matches` (`51,939`), `antt-refiner` (`59,403`), `antt-tactics` (`82,756`), `antt-elab` (`634,584`) |

*(Existing itemized/core WPs keep their established counts: `Foundation = 60`, `WP-1 = 100`, `WP-2 = 100`, `WP-3 (antt-appendvec) = 150`, `WP-4 (antt-terms) = 150`, `WP-6 (judge + proved + TCB gates) = 100`, `WP-7 (fixpoint + KERNEL=both) = 50`, `Addendum (DE/AG/NC/RE) = 200`, `AR = 20`. `TASK_LEDGER_AST_TOOLING.md` (`100` tasks) is **Deferred** to a post-fixpoint RFC and excluded from `canonical_tasks.json`.)*

**Exact Active Total in `canonical_tasks.json`:**
- Core & Foundation: `60 + 100 + 100 + 150 + 150 + 100 + 50 = 710`
- Expansion (`WP-5a..5p`, 16 crates): `(4 × 20) + (5 × 60) + (7 × 150) = 80 + 300 + 1,050 = 1,430`
- Addendum + Agent Remediation: `200 + 20 = 220`
- **Grand Active Total: `2,360` explicitly itemized tasks (`0` range placeholders, `0` approximate `~` counts).**

---

## 4. Primary-Source Crate Dependency DAG (Tiers `F0` → `T6`)

Verified directly from `rattle/bootstrap/image/Cargo.toml:21-26` and all 20 transitive `antt/**/Cargo.toml` manifests:

| Tier | Work Packages / Crates | Upstream Dependencies |
|---|---|---|
| **`F0`** | Foundation (`F-M01..15`, `F-S01..15`, `F-T01..15`, `F-C01..10`, `F-P01..05`) + `AR-01..20` | None (must reach 60/60 `completed` before `T0` starts) |
| **`T0`** | `WP-1` (Two-Arena), `WP-2` (DDC Oracle), `WP-3` (`antt-appendvec`), `WP-5b` (`antt-meter`), `WP-5d` (`antt-process-sys`), `WP-5k` (`antt-matches`), `WP-5m` (`antt-values`), `WP-5o` (`antt-proved-store`), `WP-5p` (`antt-proved-wide`), `WP-6` (`W6-A01..I20` `antt-judge` slice) | Foundation (`F0`) |
| **`T1`** | `WP-4` (`antt-terms` -> `WP-3` only), `WP-5f` (`antt-bytes` -> `WP-3`), `WP-5l` (`antt-tree` -> `WP-5k`), `WP-5n` (`antt-proved-kernel` -> `WP-5o`+`WP-5p`) | `WP-3`, `WP-5k`, `WP-5o`/`WP-5p` |
| **`T2`** | `WP-5g` (`antt-formats`), `WP-5h` (`antt-ide`), `WP-5i` (`antt-refiner`), `WP-6` (`W6-I21..R15` `antt-proved` assembly + dual-kernel parity) | `WP-5f`, `WP-5k`/`WP-5l`/`WP-5m`, `WP-5n`/`WP-5o`/`WP-5p`, `WP-2` (`W6-I40`) |
| **`T3`** | `WP-5e` (`antt-text`), `WP-5j` (`antt-tactics`) | `WP-4` (`antt-terms`), `WP-5f`/`WP-5h`, `WP-5i`/`WP-5l`/`WP-5m` |
| **`T4`** | `WP-5c` (`antt-native`) | `WP-4` (`antt-terms`), `WP-5e` (`antt-text`) |
| **`T5`** | `WP-5a` (`antt-elab`) | `WP-4`, `WP-5e..5m`, `WP-6` (`antt-judge` + `antt-proved`) |
| **`T6`** | `WP-7` (Stage 0–5 Fixpoint + `KERNEL=both` Recheck) + `ADD-*` final sign-off | All `T0..T5` WPs complete |

---

## 5. Seven Hard Graph Invariants (CI-Enforced by `scripts/verify_rant_plans.sh`)

1. `tasks.length == total_tasks` (exact integer equality).
2. All `id` values are globally unique (`0` duplicates).
3. Every `depends_on` entry resolves to a defined `id` in `canonical_tasks.json` (`0` dangling IDs).
4. Dependency graph is strictly acyclic (`tsort` exits `0`).
5. Within any parallel WP/team partition, `exclusive_write_paths` have **0 exact or directory-prefix collisions** (`a == b` or `b.starts_with(a + "/")`).
6. Zero calendar/cadence or velocity-estimate tokens anywhere in `canonical_tasks.json` or active docs (enforced by `scripts/verify_rant_plans.sh` Check 6).
7. Every `verification_cmd` is zero-Python (native Rust, `cargo`, `antt`, or POSIX `sh` only).
