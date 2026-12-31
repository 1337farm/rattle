# Rant Self-Hosting — Gate-Ordered Delivery Plan (`F-P05`)

**Authoritative Task Graph:** `docs/rant-self-hosting/canonical_tasks.json` (`2,360` tasks; `0` cycles; `0` write-path collisions)  
**CI Gate:** `scripts/verify_rant_plans.sh` (`12/12` checks) + `scripts/quiet_gate.sh` (`0` bytes stdout/stderr on success)

## Topological Execution Gates (Zero Timelines)

1. **Gate `F0` (Foundation + Agent Remediation — `80` tasks):** `F-M01..15`, `F-S01..15`, `F-T01..15`, `F-C01..10`, `F-P01..05` (`foundation`) + `AR-01..20` (`ledger-owner`). Exit gate: `tools/rattle-testkit/` 100% passing, `oracle_ipc.schema.json` valid, `MEMORY_BASELINE.md` + `TESTING_STRATEGY.md` + `TARGET_CONFIRMATION.md` + `DELIVERY_PLAN.md` + `TEAM_CAPACITY_ASSESSMENT.md` verified.
2. **Gate `T0` (Leaf Core & Judge Kernel — `820` tasks):** Parallel dispatch of `WP-1` (`systems-arch`), `WP-2` (`sec-verif`), `WP-3` (`compiler-a`), `WP-6` `W6-A01..I20` `antt-judge` (`sec-verif`), and leaf crates `WP-5b/d/k/m/o/p`.
3. **Gate `T1` (`420` tasks):** `WP-4` (`antt-terms` -> `WP-3`), `WP-5f` (`antt-bytes`), `WP-5l` (`antt-tree`), `WP-5n` (`antt-proved-kernel`).
4. **Gate `T2` (`280` tasks):** `WP-5g`, `WP-5h`, `WP-5i`, and `WP-6` `W6-I21..R15` (`antt-proved` assembly + `W6-I40` dual-kernel parity).
5. **Gate `T3` (`300` tasks):** `WP-5e` (`antt-text`), `WP-5j` (`antt-tactics`).
6. **Gate `T4` (`60` tasks):** `WP-5c` (`antt-native`).
7. **Gate `T5` (`150` tasks):** `WP-5a` (`antt-elab`, `634,584` `src/` lines).
8. **Gate `T6` (`250` tasks):** `WP-7` Stage 0–5 fixpoint (`KERNEL=both` `recheck.sh` + `rattle-build verify-fixpoint`) + `ADD-DE/AG/NC/RE` (`200` tasks).
