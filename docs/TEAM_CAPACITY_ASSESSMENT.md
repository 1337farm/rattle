# Rant Self-Hosting — Team Capacity & Critical-Path Partition (`F-P03`)

**Authoritative Task Graph:** `docs/rant-self-hosting/canonical_tasks.json` (`2,360` active itemized tasks across `11` disjoint teams)

| Team ID | Assigned WPs | Tasks | Exclusive Disjoint Write Scope | Critical-Path Tier(s) |
|---|---|---:|---|---|
| `foundation` | `F` (`F-M/S/T/C/P`) | `60` | `artifacts/foundation/`, `tools/rattle-testkit/`, Foundation docs | `F0` |
| `ledger-owner` | `AR`, `ADD-AG` | `70` | `docs/rant-self-hosting/`, `docs/agents/`, `AGENT.md`, `scripts/verify_rant_plans.sh` | `F0`, `T6` |
| `systems-arch` | `WP-1` | `100` | `rattle/port/two-arena/`, `proofs/two-arena/`, `docs/ports/systems-arch/`, `tests/two_arena/` | `T0` |
| `sec-verif` | `WP-2`, `WP-6` | `200` | `rant-oracle/`, `rattle/port/kernels/`, `proofs/{oracle,kernels}/` | `T0`, `T2` |
| `compiler-a` | `WP-3`, `WP-5f/g/h` | `290` | `rattle/port/antt-{appendvec,bytes,formats,ide}/`, `docs/ports/compiler-a/` | `T0`, `T1`, `T2` |
| `compiler-b` | `WP-4`, `WP-5k/l` | `360` | `rattle/port/antt-{terms,matches,tree}/`, `docs/ports/compiler-b/` | `T0`, `T1` |
| `compiler-c` | `WP-5a`, `WP-5e` | `300` | `rattle/port/antt-{elab,text}/`, `docs/ports/compiler-c/` | `T3`, `T5` |
| `compiler-d` | `WP-5b/d/m` | `190` | `rattle/port/antt-{meter,process-sys,values}/`, `docs/ports/compiler-d/` | `T0` |
| `compiler-e` | `WP-5c/i/j` | `360` | `rattle/port/antt-{native,refiner,tactics}/`, `docs/ports/compiler-e/` | `T2`, `T3`, `T4` |
| `compiler-f` | `WP-5n/o/p` | `230` | `rattle/port/antt-proved-{kernel,store,wide}/`, `docs/ports/compiler-f/` | `T0`, `T1` |
| `qa` | `WP-7`, `ADD-DE/NC/RE` | `200` | `docs/FIXPOINT_VERIFICATION.md`, `proofs/fixpoint/`, `docs/examples/`, `examples/rant/`, `docs/diagnostics/` | `T6` |

**Zero-Timeline Rule:** Execution advances strictly by topological tier gates (`F0 -> T0 -> T1 -> T2 -> T3 -> T4 -> T5 -> T6`) with zero calendar or velocity estimates.
