# Bare Metal Toolchain Specification — Remediated (Rattle Self-Hosting & Low-RAM Operations)

**Status:** Remediated via Dueling-Agent Primary-Source Audit (Wave 20)  
**Pinned Baseline:** `1337farm/rattle` (`feat/wasm-target` @ `d498b0c6b2c5303b7d43f50e6434d5e6d4bef93e`; upstream `rattle/` pinned at `3237c1496bb7566637d2bacf51c67d8c984d4e56`)  
**Supersedes:** Draft summaries in GitHub Issues #4 (`BARE_METAL_TOOLCHAIN_SPEC.md`) and #3 (`RATTLE_SELF_HOSTING_SPEC.md`), which referenced missing root `.md` files and unmeasured memory assumptions.

---

## 1. Executive Summary & Scope Hygiene

**Goal:** Deliver a reproducible, pure-Rust (`std`-only, zero external crate dependencies) bare-metal orchestration and verification toolchain for Rattle self-hosting on Linux `x86_64`, enforcing:
1. **Byte-identical self-hosting fixpoint (`Stage 4 ≡ Stage 5`):** verified via streaming 64 KiB SHA-256 + byte-exact tree comparison.
2. **Honest 3-tier RAM governance** grounded in upstream `rattle/bazel/proofs.bzl:36-64` and `rattle/bootstrap/steps.sh:133-201` (replacing the unsubstantiated flat `<= 2 GB` / `< 100 MB` claims).
3. **Explicit trust-chain and dependency accounting:** distinguishing runtime use of a built `rattle` binary (zero Cargo/Bazel) from rebuilding Stage 2's statically linked Rust AnTT `$image` (`rattle/bootstrap/steps.sh:223-232`).
4. **WASM Non-Regression (Remediated Scope):** WASM bare-metal self-hosting bootstrap is deferred, **but** existing `tools/rattle-build` WASM target support on `feat/wasm-target` (`wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm64-unknown-unknown`) MUST NOT regress.

---

## 2. Primary-Source Audit Critique & Remediations

| Draft Claim (Issues #3 / #4) | Primary-Source Ground Truth (`1337farm/rattle@d498b0c6`) | Disposition & Remediation |
|---|---|---|
| Issue #3 Phase 0: "Install Bazelisk" | Neither `rattle/bootstrap.sh` nor `rattle/bootstrap/steps.sh` invokes `bazel`; `dependencies()` (`steps.sh:31-34`) parses `BUILD.bazel` via `sed`. | **REMOVED.** Document POSIX shell + `sed` + offline Cargo (`x86_64-unknown-linux-musl`). |
| Issue #4 Goal 3: "Zero external deps (no Cargo/rustup/Bazel after bootstrap)" | Post-bootstrap compilation of user crates needs zero Cargo/Bazel. However, Stage 2 `build_image()` (`steps.sh:223-232`) invokes `cargo rustc --release --offline --target x86_64-unknown-linux-musl` linking `antt` + `compiler/antt-facade` into `$image`, and `bootstrap/README.md:31` explicitly warns the final `rattle` binary is **not formally verified**. | **REMEDIATED.** Split runtime dependency-free execution from full source-to-image rebuild; stamp `"rattle_binary_formally_verified": false` on fixpoint receipts. |
| Issue #4: Flat `<= 2 GB` large crate build & `< 100 MB` incremental build | `rattle/bazel/proofs.bzl:47-64` measures per-step peaks: small stdlib `typing=800 MB`, `contracts=1,200 MB`, `theorem=2,000 MB`; 3k-line crate `theorem=4,400 MB`, `verdict=5,000 MB`; large stdlib `theorem=7,900 MB`; large user `theorem=12,500 MB`; compiler `contracts=2,400–6,700 MB`, `verdict=8,000 MB` (~80% of actual peak ≈ `10 GB`). | **REMEDIATED.** Replaced with the 3-Tier RAM Budget in Section 3. `< 100 MB` applies strictly to CAS cache-hit / orchestrator overhead. |
| Issue #3: "1 job = ~4 GiB (feasible in 5.9 GB sandbox)" | `steps.sh:139` uses `4.3 GiB`/job (`fit = int(MemAvailable / 4.3e6)`). `stage0.sh:37` runs `Theorem.antt` with `--memory-limit 256GiB` ("antt frees no memory while it evaluates", `stage0.sh:8-9`). `steps.sh:170-181` (`compile()`) spawns unbounded background jobs; `optimize()` (`steps.sh:196`) caps at `$(nproc)` ignoring `JOBS`. | **REMEDIATED.** Full bootstrap/proving is `[ENV_GATE: >= 32 GiB RAM, >= 20 GiB free disk]`. Orchestrator enforces strict `max_jobs` and `--max-ram-mb` ceilings. |
| Issue #4 Strategy 1: Streaming 64 KB source I/O (`80–90%` RAM savings) | `stage0.sh:82,98` already chunks sources at 30–40 KB; `profile.txt` is 1.93 MB. Peak RAM is live proof/type-checker term graphs (`1.9–12.5 GB`), not file buffers. | **VETOED for prover RAM; ACCEPTED for orchestrator.** Use 64 KiB streaming I/O in `tools/rattle-build` to keep orchestrator/CAS/fixpoint RSS `< 100 MB`. |
| Issue #4 Strategy 4: `mmap` (`50–80%` RAM savings) | Read-only `mmap` does not reduce active working-set RSS and introduces `SIGBUS` / TOCTOU hazards on mutated files, violating pure-`std` safe file I/O. | **VETOED.** Use safe 64 KiB buffered streaming (`std::io::Read`). |
| Issue #4 Strategies 2 & 3: Per-function MIR (`90%+`) & proof streaming (`95%+`) | Requires rewriting upstream `antt` (no-GC evaluator) and `rattle/compiler` (`.rt` prover/inliner). Even per-obligation checking retains `contracts` (`1.9–7.5 GB`). | **DEFERRED** to upstream `antt`/`rattle` RFCs; revisit trigger: WP-2 live profiling shows `--threads 1` still exceeds host ceiling. |
| Issue #4 Strategy 5: Incremental compilation (`90%+` RAM savings) | Crate-level contracts-only cutoff already exists in `rattle/bazel/proofs.bzl:6-9` and `tools/rattle-build/src/cas.rs`. It saves rebuild CPU/time and avoids spawning untouched crates, not single-crate proof peak RAM. | **REMEDIATED.** Track CAS-hit cutoff metrics in `tools/rattle-build`. |

---

## 3. Tiered RAM Budgets (Grounded in `proofs.bzl:47-64` & `steps.sh:139`)

| Tier | Workload | Measured Upstream Baseline | Enforced Target | Status |
|---|---|---|---|---|
| **Tier 1** | Orchestrator + CAS Cache Hit / Contracts-Only Cutoff (unchanged crates) | 0 compiler/prover subprocesses spawned (`proofs.bzl:6-9`, `cas.rs`) | **`<= 100 MB` RSS** | **Enforceable now** in `tools/rattle-build` |
| **Tier 2** | Single-crate unproved compilation (`--baseline` / `--unproved`) or small stdlib `typing`/`contracts` (`jobs=1`) | Small stdlib: `typing=800 MB`, `contracts=1,200 MB`, `theorem=2,000 MB`; Stage 1 `compile_with_antt`: `4.3 GiB`/job (`steps.sh:139`) | **`<= 2,048 MB`** (small crates, `jobs=1`); **`4,403 MB`** floor for Stage 1 AnTT | **Needs WP-2 live RSS profiling** for unproved & `--threads 1` |
| **Tier 3** | Full Proving & Complete Stage 0..5 Fixpoint Bootstrap | 3k-line `theorem=4,400 MB`, `verdict=5,000 MB`; compiler `contracts=2,400–6,700 MB`, `verdict=8,000 MB` (~10 GB peak); large user `theorem=12,500 MB` (`_PROOF_THREADS=12`, `_LARGE_THEOREM_THREADS=4`) | **`>= 32 GiB` host RAM** + **`>= 20 GiB` free disk** | **`[ENV_GATE]`** (refused by default on `< 32 GiB` unless `--allow-oversubscribe`) |

---

## 4. Resolved Open Questions (Issues #4 & #3)

1. **Can bootstrap work in a 5.9–7.8 GB RAM sandbox with 1-job parallelism?** **No** for full Stage 0..5 + proving (`steps.sh:139` needs `4.3 GiB`/job for Stage 1, `stage0.sh:37` sets `--memory-limit 256GiB` on `Theorem.antt`, `steps.sh:170-181` has unbounded job fanout, compiler `verdict` reserves `8,000 MB`, and the current sandbox has only `325 MB` free disk).
2. **Can we obtain a prebuilt Rattle binary?** `rattle/bootstrap.sh` accepts `./bootstrap.sh <path/to/rattle>` to skip `compile_with_antt`, but binaries are forbidden in git and external release availability is unverified (`[ENV_GATE]`).
3. **Actual memory usage per operation?** Measured in `rattle/bazel/proofs.bzl:47-64` (see Section 3); unproved compile-only and `--threads 1..2` peaks are to be measured by WP-2 (`rattle-build profile-step`).
4. **Most memory-intensive proof types?** Ranked by `proofs.bzl:47-64`: (1) `theorem` (`12,500 MB` large user / `7,900 MB` large stdlib), (2) `verdict` (`8,000 MB` compiler / `5,000 MB` 3k-line), (3) `contracts` (`7,500 MB` large user / `6,700 MB` large compiler), (4) `typing` (`3,500 MB` large user). Memory spikes highest when proofs fail (`proofs.bzl:43`).
5. **Incremental compilation granularity?** Crate-level contracts-only cutoff (`proofs.bzl:6-9`), already implemented in `tools/rattle-build/src/cas.rs`.
6. **Does `rattle/compiler/cli/rattle/profile.txt` exist?** **Yes** — verified at `d498b0c6`: `10,950` lines, `1,928,017` bytes (`c <hex> <hex>` call-edge format).

---

## 5. Hermetic Fixpoint Hygiene Requirements (`Stage 4 ≡ Stage 5`)

Any orchestrator driving Stages 0..5 MUST enforce all determinism invariants from `rattle/bootstrap.sh` and `rattle/bootstrap/steps.sh`:
- Force `LC_ALL=C` and unset `CARGO_ENCODED_RUSTFLAGS`, `ANTT`, `TIME`, `MAX_TYPE_DEPTH`, `SEARCH_DEPTH`, `MAX_MACRO_DEPTH` (`steps.sh:10-14`).
- Isolate `ANTT_CACHE_DIR` per stage (`bootstrap.sh:28` warns concurrent builds sharing an AnTT cache overwrite each other's modules).
- Build `$image` with a clean environment (`env -i`, `steps.sh:227`) and link with `-Clink-arg=--build-id=sha1`.
- Enforce bounded concurrency (`--max-jobs`, `--max-ram-mb`) on both `compile` and `optimize` phases (remediating `steps.sh:170-181` and `steps.sh:196`).
- Verify `Stage 4 ≡ Stage 5` via streaming 64 KiB byte-exact comparison with symlink rejection (`require_plain_files`, `steps.sh:145-150`).

---

## 6. Remediated Work Packages (`tools/rattle-build/`, Pure-`std`, Zero External Deps)

| WP | Scope | Deliverable | Status |
|---|---|---|---|
| **WP-1** | Memory- & disk-aware Stage 0..5 bootstrap planner, preflight (`profile.txt`, `/proc/meminfo`, hermetic env scrub, per-stage `ANTT_CACHE_DIR`), and `[ENV_GATE]` RAM refusal | `src/bare_metal.rs` + `rattle-build bootstrap-plan` | **Implemented (Wave 20)**; live 32 GB run is `[ENV_GATE]` |
| **WP-2** | Pure-`std` `/proc/<pid>/status` (`VmHWM`/`VmRSS`) peak RSS profiler + `proofs.bzl` budget classifier + JSONL output | `src/bare_metal.rs` + `rattle-build profile-step` | **Implemented (Wave 20)**; live compiler profiling is `[ENV_GATE]` |
| **WP-3** | Bounded 64 KiB streaming I/O across orchestrator CAS, tar, and fixpoint verification (zero `mmap`, zero `fs::read` on large artifacts) | `src/bare_metal.rs` (64 KiB streaming verifier) + existing `cas.rs` / `checked_tar.rs` | **Active (Wave 20+)** |
| **WP-4** | Crate-level contracts-only incremental cutoff metrics + `proofs.bzl` memory-aware scheduler integration | `src/scheduler.rs` + `src/cas.rs` | **Existing cutoff verified; metrics follow-up** |
| **WP-5** | Upstream AnTT arena/GC & Rattle obligation-by-obligation proof streaming | Upstream `antt/` & `rattle/compiler/` RFC | **DEFERRED** (revisit after WP-2 `--threads 1` data) |
| **WP-6** | Streaming 64 KiB Stage 4 ≡ Stage 5 fixpoint verifier, symlink rejection, WASM non-regression, and `rattle_binary_formally_verified: false` attestation | `src/bare_metal.rs` + `rattle-build verify-fixpoint` + `tests/wave20_bare_metal.rs` | **Implemented (Wave 20)**; live fixpoint run is `[ENV_GATE]` |
