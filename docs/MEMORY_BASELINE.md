# Rant Self-Hosting — Foundation Memory Baseline (`F-M14`)

**Baseline Commit:** `2e14381a7346605c53e50f26c2072f2a6b7ce775`  
**Primary Profiler:** `tools/rattle-build` (`profile-step`, `bootstrap-plan --profile low-ram --json`, `cutoff-report`)  
**Host Telemetry:** `MemTotal: 7,947 MiB` | `MemAvailable: 6,637 MiB` | `Swap: 0 MiB` | `2` CPUs | `rustc 1.100.1` | `antt`: absent (`[ENV_GATE]`)

## 1. Live `rattle-build profile-step` Measurement (`F-M01`)

- **Command:** `rattle-build profile-step --label rattle-testkit-test --budget small-stdlib-typing -- cargo test --offline --locked --quiet --manifest-path tools/rattle-testkit/Cargo.toml`
- **Measured Result (`rattle-mem-profile-v1`):** `peak_rss_kb = 15,464` (`peak_rss_mb = 16` MiB), `wall_ms = 937`, `exit_code = 0`, `oom_risk = "ok"` (budget `800` MiB).

## 2. Live `rattle-build bootstrap-plan --profile low-ram --json` Stage Budget (`F-M08..F-M13`)

| Stage | Name | `est_peak_mib` | `max_jobs` | `threads` | Host Status |
|---:|---|---:|---:|---:|---|
| 0 | `build-antt` | `2,048` | `1` | `1` | `[ENV_GATE]` (`nightly-2026-08-15` / musl target absent) |
| 1 | `bootstrap-compiler` | `4,403` | `1` | `1` | `[ENV_GATE]` (stage0 `antt` binary absent) |
| 2 | `compile-prover-image` | `8,000` | `1` | `1` | `[ENV_GATE]` (exceeds `6,637 MiB` available; `recheck/README.md:40` 33–41 GB full proof reality) |
| 3 | `dev-optimize` | `3,600` | `1` | `1` | `[ENV_GATE]` (requires Stage 2 image) |
| 4 | `o3-profile-stage4` | `3,600` | `1` | `1` | `[ENV_GATE]` (requires Stage 3 image) |
| 5 | `o3-fixpoint-stage5` | `3,600` | `1` | `1` | `[ENV_GATE]` (requires Stage 4 image) |

## 3. Live `rattle-build cutoff-report` Attribution (`F-M15`)

Executed against `artifacts/foundation/samples.kv` (`7` units):
- **`total_units`:** `7` | **`theorems_skipped`:** `5`
- **`total_saved_ms`:** `83,620 ms` (`savings_bps = 4,316` = `43.16%`)
- **`total_ram_avoided_mb`:** `17,800 MiB`

## 4. Top Peak-RSS Consumers & Two-Arena Justification

1. `compile-prover-image` (Stage 2 link + `antt-elab` `634,584` `src/` lines): `8,000 MiB` low-ram estimate (`33–41 GB` full proved rebuild per `rattle/bootstrap/recheck/README.md:40`).
2. `bootstrap-compiler` (Stage 1 `stage0.sh --unproved`): `4,403 MiB/job`.
3. `o3-profile-stage4` / `o3-fixpoint-stage5` / `dev-optimize`: `3,600 MiB/job`.
4. `build-antt` (Stage 0): `2,048 MiB`.
5. `large-stdlib-theorem` / `antt-terms` / `antt-appendvec`: bounded by two-arena `ObligationScratchArena` reset (`u64` epoch) + `PersistentSessionArena` promotion (`WP-1`).
