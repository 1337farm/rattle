# Rant Self-Hosting — Target Confirmation (`F-C10`)

**Baseline Commit:** `2e14381a7346605c53e50f26c2072f2a6b7ce775`  
**Evidence Sources:** `docs/MEMORY_BASELINE.md`, `docs/TESTING_STRATEGY.md`, `docs/EXTERNAL_ORACLE_ARCHITECTURE.md`, `docs/rant-self-hosting/TECHNICAL_CONTRACTS.md`

## Confirmed Quantitative Targets

| Metric | Confirmed Target | Enforcement Gate |
|---|---|---|
| Unit / Property / Fuzz / Chaos / Variant / Mutation | **`100%`** (finite registries `I_1..10`, `B_1..10`, `F_1..6`, `V_1..8`, 16 AST ops) | `tools/rattle-testkit/` + `scripts/quiet_gate.sh` |
| AnTT Proof Obligations | **`100%`** (`0` rejected, `0` holes) | `antt check --no-cache` |
| Compiler & Gate Output on Success | **`0` bytes** stdout & **`0` bytes** stderr (`RUSTFLAGS="-D warnings"`) | `scripts/quiet_gate.sh` + `scripts/verify_rant_plans.sh` |
| Python in Production / CI Gates | **`0`** files / **`0`** `verification_cmd` invocations | `scripts/verify_rant_plans.sh` Check 6 |
| Host RAM Reality (Bootstrap) | Empirical `low-ram` profile (`2,048–8,000 MiB/stage`); full proved rebuild requires `>=33–41 GB` (`recheck/README.md:40`); Two-Arena (`WP-1`) bounds per-obligation scratch RSS | `rattle-build bootstrap-plan` + `profile-step` + `cutoff-report` |
| Fixpoint & Dual-Kernel Parity | Stage 4 == Stage 5 byte-identical SHA-256 + mandatory `KERNEL=both` `recheck.sh` | `W7-B19`, `W7-B20`, `scripts/verify_rant_plans.sh` Check 12 |
