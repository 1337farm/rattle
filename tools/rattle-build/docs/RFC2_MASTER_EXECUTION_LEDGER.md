# `tools/rattle-build/` — RFC `#2` Master Audit & Commodity-Agent Execution Ledger (Waves 0–16)

- **Repository & Branch:** `1337farm/rattle` — target branch `feat/wasm-target`
- **Pinned Audited Base SHA:** `3b3a3ae4c937dd45cbe51bab46513d5f3970de20` (47/47 tests passing, `-D warnings`, hygiene `0/0/0/0`)
- **Upstream Compiler Pin:** `anthropics/rattle` @ `3237c1496bb7566637d2bacf51c67d8c984d4e56` (MUST remain untouched)
- **Audit Method:** `@dueling-agent-waves` 2-round blind debate (Work Plan Architect vs. Adversarial Work Plan Red-Teamer) cross-checked against RFC `1337farm/rattle#2` (body + all 3 comments by `@apenugon` and `@1337farm`) and `tools/rattle-build/{Cargo.toml,src/*,tests/*,scripts/*}`.

---

## 0. Standing Commodity-Agent Contract (READ BEFORE TOUCHING ANY FILE)

Every commodity agent picking up a ticket from this ledger MUST obey these non-negotiable rules:

1. **Zero External Dependencies (`std`-only):** `[dependencies]` in `tools/rattle-build/Cargo.toml` MUST remain empty. **HARD BAN** on adding `libc`, `wasmparser`, `goblin`, `object`, `proptest`, `quickcheck`, `arbitrary`, `serde`, `toml`, `sha2`, `kani`, or any other crate.
2. **Zero-Silence & Zero-Python & Zero-Binaries:**
   - Zero `#[allow(...)]` or `#![allow(...)]` anywhere in `src/` or `tests/`.
   - Zero `.py` files anywhere in `tools/rattle-build/`.
   - Zero prebuilt binaries (`.wasm`, `.so`, `.dylib`, `.exe`, compiled artifacts) committed to git.
3. **Never Break Existing 47 Tests:** Every ticket must pass the full suite:
   ```sh
   RUSTFLAGS="-D warnings" cargo test --offline --locked --manifest-path tools/rattle-build/Cargo.toml
   RUSTFLAGS="-D warnings" cargo build --release --offline --locked --manifest-path tools/rattle-build/Cargo.toml
   sh tools/rattle-build/scripts/smoke_ubuntu.sh
   ```
   Report exact `N/N` counts per test binary (never "tests passed").
4. **File-Ownership Lock:** Only edit files listed in your ticket's `Owned Files`. If a ticket is marked `Sequential`, wait for all `Depends On` tickets to merge first.
5. **Respect `[ENV_GATE]` Tickets:** Never fabricate a stub/mock to satisfy an `[ENV_GATE]` ticket. In particular, **HARD BAN** on any stub/mock checker ever setting `has_checked_wasm_refinement_theorem = true` in production code.
6. **Git Promotion Protocol (`mac-hub`):**
   - Never push directly to `main` or `feat/wasm-target`.
   - Build a clean git-plumbing commit on top of live `origin/feat/wasm-target` (`DEL_COUNT=0` outside `tools/rattle-build/`), push to `feature/rattle-build-wave<N>`, and dispatch `1337farm/mac-hub` (`mac-signal` `request.json`, `mode: "auto"`, `target_branch: "feat/wasm-target"`).
   - Author/committer identity: `Daniel White <1337farm@users.noreply.github.com>`.
   - Never echo, print, log, or commit any PAT/token.

---

## 1. Completed Baseline (Waves 0–8 — Merged on `feat/wasm-target`)

| Wave | Scope | Merged SHA | `mac-signal` | Tests | Status |
|---|---|---|---|---|---|
| **Wave 0** | Standalone pure-Rust `tools/rattle-build/` bootstrap (RFC `#2`) | `d3b36976f` | — | 21/21 | `[x]` Merged |
| **Waves 1–4** | CLI flags, `init-lock`/`check-lock`/`gc`, negative soundness matrix, `bazel_migrate`, `probe_fork_hooks`, hygiene audit | `6fa488bfe` | `42a191a` | 27/27 | `[x]` Merged |
| **Wave 5** | `ResourceBudget` admission control, FIFO fairness, oversized exclusivity, `cli_threads` clamp, `InputSnapshot` TOCTOU/`lemmas/`, fail-closed `prove`/`dev --allow-unproved` | `52964c9e2` | `9a1773e` | 33/33 | `[x]` Merged |
| **Wave 6** | Parallel workspace DAG (`src/workspace.rs`), dep-digest propagation, CAS `gc()` live-ref protection, `AnttOnly` & `lemmas` wiring | `6af34b770` | `a0a27ac` | 39/39 | `[x]` Merged |
| **Wave 7** | Streaming 64 KiB `hash_dir_tree` (ABBA 10/10 wins, -2.65% Mid-6, -85.5% Peak RSS) + CAS hardlink inode mode fix | `b0603d3bf` | `970b5f6` | 41/41 | `[x]` Merged |
| **Wave 8** | Platform-gated `O_NOFOLLOW`/`O_NONBLOCK`, `atomic_write_bytes` cleanup + parent `fsync`, strict JSON/TOML/lockfile validation, `test_runner` >64 KiB stderr deadlock & UTF-8 panic fixes, `bazel_migrate` hardening | `3b3a3ae4c` | `63b6407` | 47/47 | `[x]` Merged |

---

## 2. Execution Graph (Offline-Runnable vs. `[ENV_GATE]` Tracks)

Commodity agents can execute **all Offline-Runnable waves immediately** without waiting on external binaries:
- **Immediate Offline Track:** `Wave 9` → `Wave 10A` → `Wave 11` → `Wave 12` → `Wave 13A` → `Wave 14A` → `Wave 15A`
- **External-Artifact Track (`[ENV_GATE]`):**
  - `W10.0` (upstream `3237c1496` source) → `Wave 10B`
  - `Wave 13B` (`antt` / `kani` / `tlc` checker installed)
  - `Wave 14B` (`RATTLE_LIVE_TEST=1` with real `rattle 3237c1496` + static `musl` `antt-linux-x86_64`)
  - `Wave 15B` (real independent Wasm refinement checker + real `bazel` for 10-pair ABBA)
  - `Wave 16` (final Linux Tier 1 + macOS Tier 2 `mac-hub` sign-off)

---

## 3. Detailed Commodity-Agent Todo Checklist (Waves 9–16)

### Wave 9 — Critical Soundness & Correctness Defect Closure `[OFFLINE]`

**Batch A (Parallel, strictly disjoint files):** `W9.1a`, `W9.2`, `W9.3a`, `W9.4`, `W9.5`, `W9.6`
**Batch B (Sequential after Batch A):** `W9.7` (wires `src/pipeline.rs`, `src/cas.rs` metadata, and updates all 3 `CasKeyInputs` struct-literal callers + `make_mock_wasm_plugin`)

- [x] **`W9.1a` — Injective CAS Key Framing, Dedup & Env Scrubbing**
  - **Owned Files:** `src/cas.rs:20-130`, `src/cas.rs:164-174`
  - **Depends On:** None (Batch A)
  - **Defect:** `feed(h, k, v)` hashes `k || "=" || v || "\0"` without length prefixes (non-injective); list fields are sorted without `.dedup()`; `logic_axioms` and `host_syscall_table_sha256` are missing; `build.env` is hashed raw.
  - **Exact Spec:**
    1. Add `pub host_syscall_table_sha256: String` and `pub logic_axioms: Vec<String>` to `CasKeyInputs`.
    2. Replace `feed(h: &mut Sha256, k: &str, v: &str)` with:
       ```rust
       fn feed(h: &mut Sha256, k: &str, v: &str) {
           h.update(&(k.len() as u64).to_le_bytes());
           h.update(k.as_bytes());
           h.update(&(v.len() as u64).to_le_bytes());
           h.update(v.as_bytes());
       }
       ```
    3. For `plugin_bin_sha256s`, `features`, `axioms`, `logic_axioms`, and `unproved_modules`: `.sort(); .dedup();` and feed `<name>_count` before elements.
    4. Add `pub fn scrub_env(env: &BTreeMap<String, String>) -> BTreeMap<String, String>` stripping non-semantic ambient vars (`TMPDIR`, `TMP`, `TEMP`, `HOME`, `PWD`, `OLDPWD`, `USER`, `LOGNAME`, `SHELL`, `TERM`, `COLORTERM`, `NO_COLOR`, `LANG`, `LC_ALL`, `TZ`, `COLUMNS`, `LINES`, `RUST_BACKTRACE`, `SHLVL`, `_`) while preserving `GLIBC_TUNABLES` and all user semantic vars; call `scrub_env(&self.env)` inside `action_key()`.
  - **Do NOT:** Remove `rattle-cas-v1\0` domain separator, drop `GLIBC_TUNABLES`, or modify `src/logic.rs::hash_library_bytes`.
  - **Falsifiable Test:** `tests/wave9_soundness.rs::cas_key_injective_dedup_and_scrub` — assert `("a\0b","c")` vs `("a","b\0c")` and `("a=b","c")` vs `("a","b=c")` differ; duplicate list entries produce identical keys; `TMPDIR` changes do not change key; `logic_axioms` and `host_syscall_table_sha256` changes do change key.

- [x] **`W9.2` — Monolithic-vs-Cutoff Soundness Guard & Transitive `unproved_modules` Taint**
  - **Owned Files:** `src/workspace.rs:201-230`, `src/workspace.rs:262-324`, `tests/wave6_workspace_cas_antt.rs:208-217`
  - **Depends On:** None (Batch A)
  - **Defect:** `upstream_dep_digest` returns the 6-file `LibraryCutoffTuple` for `Lib -> Lib`, which feeds the monolithic CAS action *including `verdict`* (violating `LibraryCutoffTuple::is_valid_for_step(Verdict) == false`); `unproved_modules` is not propagated transitively across workspace deps.
  - **Exact Spec:**
    1. Update `upstream_dep_digest` signature to accept `consumer_runs_verdict_or_body_step: bool`. Return `tuple.digest()` ONLY when `upstream_kind == CrateKind::Lib && downstream_kind == CrateKind::Lib && !consumer_runs_verdict_or_body_step` and all 6 cutoff files exist; otherwise return `artifact_sha256.to_string()`.
    2. In `run_workspace_pipeline()`, pass `consumer_runs_verdict_or_body_step = true` (until step-level CAS splitting lands in Wave `10B`).
    3. Compute transitive taint `tainted_unproved: BTreeMap<String, BTreeSet<String>>` across topological levels (`self.unproved_modules ∪ ⋃_{d ∈ deps} taint[d]`). If `!opts.base_opts.allow_unproved && manifest.package.kind != CrateKind::AnttOnly && !dep_taint.is_empty()`, fail closed with `Err(Error::Policy(...))` before spawning the worker.
    4. Update `tests/wave6_workspace_cas_antt.rs:208-217` to assert **both** `false` (cutoff-eligible Lib→Lib) and `true` (monolithic / Lib→Bin full digest).
  - **Do NOT:** Delete `LibraryCutoffTuple` or allow intermediate `Lib` crates to strip upstream taint.
  - **Falsifiable Test:** `tests/wave9_soundness.rs::workspace_cutoff_disabled_for_monolithic_and_taints_unproved`.

- [x] **`W9.3a` — Plugin Tier Gate, Strict `axioms` Parsing & Pure-Rust `.wasm` `"rattle_sab_layout"` Section Parser**
  - **Owned Files:** `src/plugin.rs:92-128`, `src/plugin.rs:152-222`
  - **Depends On:** None (Batch A)
  - **Defect:** `VerifiedWasmRefinement` is not gated on `has_checked_wasm_refinement_theorem`; `axioms` uses `.filter_map(Json::as_str)` silently dropping non-strings; `"rattle_sab_layout"` is never parsed from emitted `.wasm` bytes.
  - **Exact Spec:**
    1. In `PluginReceipt::parse_and_validate()` (`L94-102`), reject **both** `VerificationTier::VerifiedE2e` and `VerificationTier::VerifiedWasmRefinement` on `wasm*` when `!has_checked_wasm_refinement_theorem`.
    2. In `L119-128`, reject any non-string element in receipt `axioms` with `Err(Error::PluginFailed(...))` (remove `filter_map`).
    3. Implement pure-`std` `pub fn wasm_has_custom_section(bytes: &[u8], target_name: &str) -> Result<bool>` with strict bounds-checked unsigned LEB128 parsing (verify `\0asm\x01\0\0\0` magic, reject >5-byte/35-bit varints, reject truncated section lengths or trailing garbage past `section_end`, match section `id == 0` UTF-8 name == `target_name`).
    4. In `run_target_plugin()`, when `spec.strip_custom` is `true` or `spec.preserve_custom_sections` includes `"rattle_sab_layout"`, read `output_path` and fail with `Err(Error::PluginFailed(...))` if `wasm_has_custom_section(&bytes, "rattle_sab_layout")?` is `false`.
  - **Do NOT:** Add `wasmparser` to `Cargo.toml` or panic on malformed `.wasm` bytes.
  - **Falsifiable Test:** `tests/wave9_soundness.rs::plugin_blocks_spoofed_refinement_and_checks_sab_section` (covers spoofed `verified-wasm-refinement`, non-string `axioms`, valid custom section `id=0` `"rattle_sab_layout"`, missing custom section, and truncated LEB128).

- [x] **`W9.4` — `HostFacts` Full Capability Poset & Explicit `VerificationTier::is_at_least()`**
  - **Owned Files:** `src/target.rs:129-167`, `src/target.rs:178-211`
  - **Depends On:** None (Batch A)
  - **Defect:** `validate_requirements()` only rejects `has_64bit_pointers = true` on `wasm32`; `VerificationTier` derives `PartialOrd, Ord` in reverse strength order.
  - **Exact Spec:**
    1. Reject: `is_wasm() && supports_mapping`, `is_wasm() && supports_threads`, `(Wasm32UnknownUnknown | Wasm64UnknownUnknown) && supports_syscalls`, `is_64bit() && !has_64bit_pointers`, `!is_64bit() && has_64bit_pointers`.
    2. Remove `PartialOrd, Ord` from `VerificationTier`; add `pub fn rank(self) -> u8` (`Unproved=0`, `VerifiedMirOnly=1`, `VerifiedWasmRefinement=2`, `VerifiedE2e=3`), `pub fn is_at_least(self, required: Self) -> bool`, and `pub fn weakest(a: Self, b: Self) -> Self`.
  - **Do NOT:** Reject `supports_syscalls = true` on `Wasm32Wasip1` or re-derive `Ord`.
  - **Falsifiable Test:** `tests/wave9_soundness.rs::host_facts_contradictions_and_tier_rank`.

- [x] **`W9.5` — Fix `bazel_migrate` `[build]` Section Placement**
  - **Owned Files:** `src/bazel_migrate.rs:40-75`, `src/bazel_migrate.rs:366-399`, `tests/wave8_codecs_lock_runner.rs:215-245`
  - **Depends On:** None (Batch A)
  - **Defect:** Emits `uses_core`, `sliced`, `large`, `const_eval`, `needs_type_depth` under `[package]` instead of `[build]`, causing `Manifest::parse()` to silently drop them.
  - **Exact Spec:** Emit single `[build]` header after `[package]` (`name`, optional `crate_name`, `kind`) and place `uses_core`, `sliced`, `large`, `const_eval`, `needs_type_depth`, and `unproved_modules` inside `[build]`. Assert `Manifest::parse(&toml)` round-trip preserves all 6 fields in unit & Wave 8 tests.
  - **Do NOT:** Emit duplicate `[build]` headers.
  - **Falsifiable Test:** `cargo test --offline --locked --manifest-path tools/rattle-build/Cargo.toml bazel_migrate::tests`.

- [x] **`W9.6` — Strict `Manifest` String Array/Map Type Checking**
  - **Owned Files:** `src/manifest.rs:378-387`, `src/manifest.rs:413-423`
  - **Depends On:** None (Batch A)
  - **Defect:** `parse_str_arr` and `parse_str_map` use `filter_map(TomlVal::as_str)` / `if let Some(s) = v.as_str()`, silently dropping non-string items in `unproved_modules`, `features`, `axioms`, and `env`.
  - **Exact Spec:** Return `Err(Error::Config(...))` on any non-string element in `parse_str_arr` or non-string value in `parse_str_map`.
  - **Falsifiable Test:** `tests/wave9_soundness.rs::manifest_rejects_non_string_array_and_env_entries`.

- [x] **`W9.7` — Wire New `CasKeyInputs`, Multi-Plugin Chaining, CAS-Hit `effective_tier` & Existing Test Updates**
  - **Owned Files:** `src/cas.rs:296-373`, `src/pipeline.rs:219-295`, `src/pipeline.rs:503-525`, `tests/soundness_and_e2e.rs:88,103-134`, `tests/wave2_soundness_cli.rs:199-228`
  - **Depends On:** `W9.1a`, `W9.3a`, `W9.4` (Batch B — Sequential)
  - **Exact Spec:**
    1. Persist `verification_tier` and `proof_holes` in CAS action JSON via `keep_with_meta` / `take_with_meta` (keeping `keep`/`take` delegates backward-compatible).
    2. Populate `host_syscall_table_sha256` and `logic_axioms` at `src/pipeline.rs:219-252`, `tests/soundness_and_e2e.rs:103-134`, and `tests/wave2_soundness_cli.rs:199-228`.
    3. Update `make_mock_wasm_plugin` (`tests/soundness_and_e2e.rs:88`) to emit a valid minimal LEB128 custom section `id=0` named `"rattle_sab_layout"` after `\0asm\x01\0\0\0`.
    4. Execute **all** plugins in `[[target.<triple>.plugin]]` sequentially, folding `effective_tier` with `VerificationTier::weakest`, and restore `effective_tier` + `proof_holes` on CAS hit (`src/pipeline.rs:268-295`).
  - **Falsifiable Test:** `tests/wave9_soundness.rs::pipeline_runs_all_plugins_and_preserves_tier_on_cas_hit` + full 47+ existing test suite green.

---

### Wave 10A — Workspace CLI, Stdlib Gating & CAS LRU/Locking `[OFFLINE]`

*Can run immediately after Wave 9 without waiting on `W10.0`.*
**Parallelism:** `W10A.1` (`src/main.rs`), `W10A.2` (`src/stdlib.rs`, `src/pipeline.rs`), `W10A.3` (`src/cas.rs`) are disjoint and run in parallel.

- [x] **`W10A.1` — Wire `[workspace]` Dispatch into `main.rs`**
  - **Owned Files:** `src/main.rs:118-198`
  - **Exact Spec:** Detect `[workspace]` in `Rattle.toml` via `parse_toml`; dispatch `build`/`prove` to `workspace::run_workspace_pipeline()` and `init-lock`/`check-lock` across all sorted workspace members.
  - **Falsifiable Test:** `tests/wave10_workspace_cli.rs::cli_workspace_init_check_and_build`.

- [x] **`W10A.2` — Wire `STD_LIBRARIES` & Forbid OS-Coupled Crates on `wasm*`**
  - **Owned Files:** `src/stdlib.rs:158-168`, `src/pipeline.rs:132-155`
  - **Exact Spec:** Check `lookup_stdlib` on current `crate_name` and all `manifest.dependencies` keys; if `spec.os_coupled && !spec.supports_target(opts.target)`, fail closed with `Err(Error::Policy(...))`.
  - **Falsifiable Test:** `tests/wave10_workspace_cli.rs::rejects_os_coupled_stdlib_on_wasm` (`os`, `access`, `heap`, `std` fail on all 3 `wasm*` triples; `core`, `global`, `arena`, `bump`, `alloc` pass).

- [x] **`W10A.3` — CAS `take()` True-LRU `mtime` Touch & `gc()` Lock-Safe Eviction**
  - **Owned Files:** `src/cas.rs:309-509`
  - **Exact Spec:**
    1. On `CasStore::take` / `take_with_meta` hit, update action file `mtime` in pure `std` so LRU reflects last use.
    2. In `CasStore::gc()`, acquire locks **before** unlinking objects and re-verify live refcounts under lock (or hold a global `<cache>/v1/locks/gc.lock` + sorted action locks) to close the TOCTOU race with concurrent `keep()`.
    3. Increment `stats.actions_removed` / `stats.objects_removed` ONLY when `fs::remove_file(...)` returns `Ok(())`.
  - **Falsifiable Test:** `tests/wave10_cas_ops.rs::cas_gc_lru_and_accurate_counters` (insert A, B, C; hit A; GC 1 entry; assert B evicted and A, C retained).

---

### Wave 10.0 & Wave 10B — Upstream `3237c1496` CLI Contract & Full Step Wiring

- [x] **`W10.0` `[ENV_GATE: upstream 3237c1496 source access]` — Extract Verbatim CLI & `checked.bzl` Contract**
  - **Owned Files:** `tools/rattle-build/docs/upstream_3237c1496_contract.md` (new read-only reference)
  - **Exact Spec:** Extract verbatim flag names, arity, and positional args from `anthropics/rattle@3237c1496` (`rattle/compiler/cli/src/arguments.rt`, `rattle/bazel/proofs.bzl`, `rattle/bazel/checked.bzl`). **Do NOT** synthesize flags from memory.

- [x] **`W10B.1` — Wire Dead Soundness Hooks in `pipeline.rs`**
  - **Owned Files:** `src/pipeline.rs:298-325`, `src/pipeline.rs:403-478`, `src/pipeline.rs:526-545`
  - **Depends On:** `W10.0`, `W10A`
  - **Exact Spec:** Wire `validate_antt_stdlib_dirs()`, `stage_checked_logic()` (`chmod -R u+w`) for proved crates, `validate_transitive_contracts_before_typing()` (`#1471`), `is_impls_proof_path()` in `contracts` key, `--image` for dotless `--axiom`, and `checked_release_mode` (fail-closed `Err(Error::Config("checked_release_mode take/record unsupported until checked.bzl format pinned"))` unless `W10.0` pins exact archive format).
  - **Falsifiable Test:** `tests/wave10_pipeline_flags.rs::soundness_hooks_fire_on_proved_crates`.

- [x] **`W10B.2` — Full `rattle` CLI Step Emission, Step-Level CAS Split, Timeouts & Opt-in `RLIMIT_AS`**
  - **Owned Files:** `src/pipeline.rs:338-655`, `src/steps.rs:216-225`
  - **Depends On:** `W10B.1`
  - **Exact Spec:** Emit verified `W10.0` flags for `rattle mir` (`const_eval`), `rattle object`/shims/imports, binary `theorem --spec`, dual test `theorem` (`NAME.theorem` + `NAME.linked-theorem`), `--logic NAME=FOLDER`, `--extern`, `--edition`, `--features`, `--debug-assertions`, `--contracts.layouts`, `rattle_test` harness build (`--if-io-tests`), wall-clock timeout poll loop in `invoke_rattle()`, and optional `rlimit_as_bytes`. Preserve `tests/wave5_scheduler_and_policy.rs:73-138` (`verdict` receives `.theorem`, `--threads 2` when `--jobs 2`).
  - **Falsifiable Test:** `tests/wave10_pipeline_flags.rs::emits_full_upstream_cli_flags_and_enforces_timeout`.

---

### Wave 11 — Rust Conformity, `unsafe` Minimization & Portability `[OFFLINE]`

**Parallelism:** All 4 tickets own strictly disjoint files and run in parallel.

- [x] **`W11.1` — `scheduler.rs` Async-Signal Safety, `getpid` Removal & macOS Memory Probe**
  - **Owned Files:** `src/scheduler.rs:261-272`, `src/scheduler.rs:336-384`
  - **Exact Spec:** Remove `extern "C" { fn getpid() }` (use `std::process::id() as i32`); replace heap-allocating `io::Error::other(...)` inside `cmd.pre_exec` with `io::Error::from_raw_os_error(3 /* ESRCH */)`; guard `RLimit` layout with `#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]`; add macOS `sysctl` / `vm_stat` memory probe fallback.
  - **Falsifiable Test:** `cargo test --offline --locked --manifest-path tools/rattle-build/Cargo.toml scheduler::tests`.

- [x] **`W11.2` — `fs_safe.rs` Zero-`unsafe` `File::lock()`, `O_NOFOLLOW` TOCTOU Closure & Windows Fail-Closed Lock**
  - **Owned Files:** `src/fs_safe.rs:81-143`, `src/fs_safe.rs:167-225`, `src/fs_safe.rs:375-475`
  - **Exact Spec:**
    1. Adopt Rust 1.89+ `std::fs::File::lock()` (eliminating `extern "C" { fn flock }` completely while retaining `O_NOFOLLOW | O_NONBLOCK` + `(st_ino, st_dev)` verification; verify blocking behavior on `O_NONBLOCK` fd with a two-thread contention test).
    2. Open files with `O_NOFOLLOW` on Unix in `hash_dir_tree`, `hash_file`, and `copy_then_hash`.
    3. Use `symlink_metadata` in `chmod_tree_user_writable`.
    4. In `#[cfg(not(unix))] open_lock_file_nofollow`, use `File::lock()` (cross-platform in Rust 1.89!) or fail closed instead of silently skipping mutual exclusion.
  - **Falsifiable Test:** `tests/wave11_portability.rs::fs_safe_lock_contention_and_nofollow_reads`.

- [x] **`W11.3` — `test_runner.rs` Unix Process-Group Kill & Clean `stderr_handle` Join**
  - **Owned Files:** `src/test_runner.rs:174-228`
  - **Exact Spec:** Place child in its own Unix process group (`setpgid(0, 0)` in `pre_exec`), call `killpg(-pid, SIGKILL)` on timeout, reap with `child.wait()`, and `.join()` `stderr_handle` (removing detached `drop(stderr_handle)`).
  - **Falsifiable Test:** `tests/wave11_portability.rs::timeout_kills_grandchild_and_joins_stderr`.

- [x] **`W11.4` — Explicit MSRV `rust-version = "1.89"`, `[lints.clippy]` & `smoke_ubuntu.sh` Lint Gates**
  - **Owned Files:** `tools/rattle-build/Cargo.toml:1-23`, `tools/rattle-build/scripts/smoke_ubuntu.sh`
  - **Exact Spec:** Add `rust-version = "1.89"` and `[lints.clippy]` to `Cargo.toml`; run `cargo fmt --check` and `cargo clippy --all-targets --offline --locked -- -D warnings` in `smoke_ubuntu.sh` (mandatory when `STRICT_LINTS=1` or when components are present; clear warning only on bare containers lacking `rustfmt`/`clippy`).
  - **Falsifiable Test:** `STRICT_LINTS=1 sh tools/rattle-build/scripts/smoke_ubuntu.sh`.

---

### Wave 12 — Deterministic Pure-`std` Property & Adversarial Fuzz Suite `[OFFLINE]`

- [x] **`W12.1` — `tests/wave12_fuzz_and_properties.rs` (Zero External Crates)**
  - **Owned Files:** `tools/rattle-build/tests/wave12_fuzz_and_properties.rs` (new)
  - **Exact Spec:** Implement a deterministic `SplitMix64` PRNG (fixed seed printed on failure) running ≥10,000 adversarial inputs per target across: `json_codec::parse_json`, `toml_codec::parse_toml`, `Lockfile::parse`, `bazel_migrate::migrate_bazel_text` (every `Ok(toml)` must pass `Manifest::parse`), `CasStore` (corrupt JSON + concurrent `keep`/`take`/`gc`), and `ResourceBudget` (8-thread random mix proving ceiling/conservation/zero-deadlock under 10s watchdog).
  - **Do NOT:** Add `proptest`, `quickcheck`, `arbitrary`, or wall-clock seeds.
  - **Falsifiable Test:** `cargo test --offline --locked --manifest-path tools/rattle-build/Cargo.toml --test wave12_fuzz_and_properties`.

---

### Wave 13 — Formal Proof Audit of Orchestrator Core Invariants

- [x] **`W13A.1` `[OFFLINE]` — Exhaustive Finite-Domain Rust Model-Checking Harnesses**
  - **Owned Files:** `tools/rattle-build/tests/wave13_exhaustive_models.rs` (new)
  - **Exact Spec:** Exhaustively enumerate bounded state spaces in pure `std` for all 6 invariants (CAS key framing injectivity over alphabet `{a, =, \0}`, all 4-node DAGs/cycles for `build_workspace_plan`, `ResourceBudget` finite state transitions, all `(TargetTriple, HostFacts)` 5-bit combinations + `VerificationTier` poset, 6-file cutoff non-interference, and transitive `unproved_modules` taint monotonicity). Explicitly label as **bounded exhaustive tests**, not unbounded formal proofs.
  - **Falsifiable Test:** `cargo test --offline --locked --manifest-path tools/rattle-build/Cargo.toml --test wave13_exhaustive_models`.

- [ ] **`W13B.1` `[ENV_GATE: antt / kani / tlc installed]` — Machine-Checked Formal Specs**
  - **Owned Files:** `tools/rattle-build/specs/formal/` (new)
  - **Exact Spec:** Author and execute machine-checked specs for the 6 invariants (`cas_key_injectivity`, `workspace_dag`, `resource_budget`, `host_facts_tier`, `cutoff_noninterference`, `unproved_taint_monotonicity`). **Never mark `[x]`** until actual checker exit `0` output with zero proof holes is attached.

---

### Wave 14 — Toolchain Integrity (`14A` Offline) & Live Compiler Parity (`14B` `[ENV_GATE]`)

- [x] **`W14A.1` `[OFFLINE]` — Release-Cache Lookup, `.sha256` Sidecar & Pure-`std` ELF64 Static/Musl Verifier**
  - **Owned Files:** `src/toolchain.rs:25-94`, `tests/wave14_toolchain_elf.rs` (new)
  - **Exact Spec:** Add release-cache fallback lookup; parse `.sha256` sidecar (supporting bare 64-hex and `sha256sum` `<hex>  <filename>\n`, rejecting path traversal or filename mismatch); implement pure-`std` ELF64 header + program-header scanner confirming `e_machine` and absence of `PT_INTERP` (static musl) without `goblin`/`object`.
  - **Falsifiable Test:** `cargo test --offline --locked --manifest-path tools/rattle-build/Cargo.toml --test wave14_toolchain_elf` (synthetic static ELF passes, synthetic `PT_INTERP` ELF rejected, bad `.sha256` rejected).

- [ ] **`W14B.1` `[ENV_GATE: RATTLE_LIVE_TEST=1 + real rattle 3237c1496 + static musl antt]` — Live Compiler & 9-Crate Stdlib Parity**
  - **Owned Files:** `tools/rattle-build/tests/wave14_live_compiler.rs` (new, `#[ignore]`d unless `RATTLE_LIVE_TEST=1`)
  - **Exact Spec:**
    1. Byte-for-byte `hash_library_dir()` parity vs. `rattle/bazel/hash_library.sh` on all 9 stdlib crates.
    2. Hello-world `.rt` build & run (exit `0`).
    3. 5 OS-independent crates (`core`, `global`, `arena`, `bump`, `alloc`) on `x86_64-linux` and `wasm32-unknown-unknown` (`.verdict.mir`).
    4. 4 OS-coupled crates (`os`, `access`, `heap`, `std`) on `x86_64-linux` (and fail-closed rejection on `wasm*`).
    5. Live `rattle_test` parity vs. `rattle/bazel/run_tests.sh` (`plain.rt` + lazy `with_io.rt` on exit `52`).

---

### Wave 15 — Migration Guide, Fork Hooks (`15A` Offline) & WASM Refinement / Bazel ABBA (`15B` `[ENV_GATE]`)

- [x] **`W15A.1` `[OFFLINE]` — Standalone `MIGRATION.md` Guide**
  - **Owned Files:** `tools/rattle-build/MIGRATION.md` (new)
  - **Exact Spec:** Document `BUILD.bazel` / `MODULE.bazel` → `Rattle.toml` migration for `x86_64-linux` and `wasm*`, `rattle-build migrate-bazel` usage, and `Rattle.lock` policy.

- [x] **`W15A.2` `[OFFLINE]` — Strict Token-Based `probe_fork_hooks` & Forward-Compat Receipt Fields**
  - **Owned Files:** `src/toolchain.rs:95-121`, `src/logic.rs:91-136`, `src/plugin.rs:12-45`
  - **Exact Spec:** Tighten `probe_fork_hooks` to match exact subcommand/flag tokens (rejecting prose false positives while preserving `tests/wave2_soundness_cli.rs:309-314`); add optional `refinement_theorem_sha256`, `refinement_checker_bin_sha256`, `refinement_checked_logic_sha256`, `wasm_semantics_spec_sha256` fields to `PluginReceipt` (keeping `has_checked_wasm_refinement_theorem = false` hardcoded until `W15B.1`).

- [ ] **`W15B.1` `[ENV_GATE: real Wasm refinement checker + Bazel]` — Independent Refinement Checker & 10-Pair Bazel ABBA Benchmark**
  - **Exact Spec:** Wire independent refinement checker execution over `(input_mir_sha256, output_wasm_sha256, host_facts_sha256)` — only flipping `has_checked_wasm_refinement_theorem = true` on real checker exit `0` + `proof_holes == 0`. Run 10-pair `ABBA` benchmarks vs. Bazel (Cold, Warm no-op `<100ms` median, Single-file edit, Proof-only edit) with Pareto budget verification. **HARD BAN** on stub/mock checkers.

---

### Wave 16 — Final Independent Audit, Cross-Platform Sign-Off & RFC `#2` Closeout `[ENV_GATE]`

- [ ] **`W16.1` — Tier 1 (Linux `x86_64`) & Tier 2 (macOS `mac-hub` / Windows) Final Gate Matrix**
  - Report Tier 1 (Linux `rattle` + `antt` live E2E) and Tier 2 (macOS/Windows orchestrator-only `cargo test`) separately.
  - Verify `STRICT_LINTS=1 sh tools/rattle-build/scripts/smoke_ubuntu.sh`, `0` `#[allow(...)]`, `0` `.py`, `0` binaries, `0` external deps, formal proof exit `0` logs, live compiler/stdlib parity, published ABBA report, and post RFC `#2` closeout comment.

---

## 4. Audit Closing Sections

### Verified Sound (Attempted and Failed to Break)
- `Cargo.toml:1-22`: Zero external dependencies, `warnings = "deny"`, `unsafe_op_in_unsafe_fn = "deny"`, zero `#[allow(...)]` across `src/` and `tests/`.
- Non-test `src/`: Zero `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `unreachable!()`.
- `src/sha256.rs:168-170`, `src/toml_codec.rs:201-241`, `src/json_codec.rs:102-118`, `src/cas.rs` hardlink mode preservation (`0o444`/`0o555`) & `gc()` live-object protection.

### UNVERIFIED / GAPS
- `rattle`, `antt`, `bazel`, `kani`, and `tlc` binaries are not installed on this sandbox (`W13B`, `W14B`, `W15B` gated).
- Live macOS/Windows execution is not runnable on this Linux `x86_64` host (`W16.1` Tier 2 gated via `mac-hub`).

---

### Wave 17 — Dueling-Agent Consensus Refactor & Soundness Hardening (`BASE_SHA=1152061d0db5c5a0fefb974aa6423fed33fca998`)

- **Shared `src/proc_exec.rs`:** Consolidated `unsafe` `setpgid(0, 0)` + `killpg(pgid, SIGKILL)` behind one audited boundary with bounded `mpsc::recv_timeout(200ms)` stderr draining (1 MiB cap) and `stdout(Stdio::null())` on both timed and untimed paths.
- **`src/pipeline.rs` (`87 [CRITICAL] -> 59 [HIGH]`, `unsafe: 2 -> 0`, `ffi: 2 -> 0`, `io: 6 -> 2`):**
  - Fixed `[BLOCKER 1]`: guarded `write_checked_tar` with `!opts.dev_trial` so `dev --trial` never poisons `RATTLE_CHECKED_DIR`.
  - Fixed `[BLOCKER 2]`: called `maybe_record_checked_tar` on warm CAS hits as well as cold runs.
  - Fixed `[HIGH 3]`: failed closed with `Error::Policy` on `checked_release_mode = take|record` when target has plugins (preventing silent loss of plugin `verification_tier`/`proof_holes`).
  - Fixed `[LOW 18]`: strict `parse_optional_u64_env` returning `Error::Config` on invalid non-empty values; preserved real `step.as_str()` on timeout errors.
  - Decomposed `run_crate_pipeline_with_budget` into shallow helpers (`prepare_build`, `try_take_checked_tar`, `try_take_cas`, `run_antt_only`, `run_unproved_build`, `run_proved_pipeline`, `run_wasm_verdict_and_plugins`, `run_native_verdict`, `finalize_and_record`) and wired live `RATTLE_OP_TRACE` (`TraceSession`) with zero overhead when unset.
- **`src/test_runner.rs` (`60 [HIGH] -> 24 [LOW]`, `unsafe: 2 -> 0`, `ffi: 2 -> 0`, `io: 5 -> 1`):**
  - Routed through `proc_exec`, attached `attach_linux_process_guardrails(&mut cmd, None)`, and separated signal termination from normal exit codes (`SIGILL = 128+4 = 132` can no longer masquerade as `EXIT_PANIC = 132`).
- **`src/checked_tar.rs`:**
  - Fixed `[HIGH 4]` OOM octal size bounds (`MAX_TAR_MEMBER_BYTES` + remaining file bytes as `u64`).
  - Fixed `[HIGH 5]` strictly trailing unique `key`, duplicate member rejection, and parent-dir `symlink_metadata` check.
  - Fixed `[HIGH 6]` executable mode preservation (`0o755`/`0o644` on Unix).
  - Fixed `[MEDIUM 9]` `Component::CurDir` rejection (`./key`), `[MEDIUM 10]` unique `create_new(true)` temp file + cleanup on error, `[MEDIUM 11]` `bin_dir == "/"` guard + symmetric `BIN/` and `external/<repo>` checks, and `[LOW 18]` second zero-block check.
- **`src/op_debug.rs`:** Enforced `EVENT_AFTER_TERMINAL`, `SELF_PARENT`, `CHILD_AFTER_PARENT_TERMINAL`, `REPARENTED_OP`, emitted real `Start` seq on `ORPHAN_OPEN_OP`, and rejected wrong-type `elapsed_us`/`detail` in JSONL.
- **`src/risk.rs`:** Fixed `[HIGH 8]` top-level line-start `#[cfg(test)] mod` stripping (so `risk.rs` accurately analyzes all 402 LOC of itself without truncating), added comment/string-aware scanner, and skipped symlinks in `collect_rs_files`.
- **Gate Matrix (local, `tools/rattle-build`):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **87/87 passed** (22 unit + 65 integration; +5 in `tests/wave17_consensus.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: **exit `0`**, zero warnings.
  - `rattle-build conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall / Pure complete **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `rattle-build risk-report --root src`: 26 files, 8,910 LOC, 323 fn, **`unsafe=3`**, **`ffi=3`**, max=`59 [HIGH]` (**0 `CRITICAL` files**).
- **Deferred / Gaps (Wave 17):**
  - `[MEDIUM 15]` intermediate filename target-triple disambiguation deferred (preserving existing `out_dir/<crate>.theorem` paths asserted by `wave5`/`wave10` tests).
  - `[ENV_GATE]` tickets `W13B.1`, `W14B.1`, `W15B.1`, `W16.1` remain open until live `antt`, `rattle`, `bazel`, and macOS/Windows runners execute.

---

### Wave 18 — Offline Polish, Spec-vs-Code Drift Fix & Massive Pure-`std` Fuzz Suite (`BASE_SHA=a06c7c8f83e954deeea195ad6c45a476f00aeebd`)

- **3-Headed Verification Tooling Audit (AnTT + Kani + TLC — Audit Only, Not Implemented):**
  - **Option A (Single Fused Solver/Kernel):** `NO-GO` (incompatible logics, multiplicative TCB, violates pure-`std` zero-dep rule).
  - **Option B (Shared Spec DSL/IR transpiling to `.antt` + `#[kani::proof]` + `.tla`):** `NO-GO` (erases AnTT inductive proofs, Kani real-Rust layout/UB checking, and TLC temporal fairness `[]`/`<>`/`WF_vars`; adds an unverified meta-TCB).
  - **Option C (Thin pure-`std` orchestration driver `rattle-build verify-formal` with 3 pluggable subprocess heads, separate per-head verdicts, CAS caching, and SHA-256 pinning):** `GO` when ready, with hard guardrails (never conflate bounded Kani/TLC checks with unbounded AnTT proof in `VerificationTier`, fail closed on missing/null `proof_holes` or `axioms`, pin checker binary SHA-256s).
- **Offline Track Fixes Landed:**
  - `proofs/FormalInvariants.antt`: Fixed live `VerificationTier` rank inversion (`VerifiedWasmRefinement = 2`, `VerifiedE2e = 3` now matches `src/target.rs:236-243`).
  - `src/conformance.rs`: Upgraded `strip_cfg_test` to line-start `#[cfg(test)]` followed by `mod` (prevents self-truncation on string literals).
  - `src/checked_tar.rs`: Tightened `parse_octal` to accept strictly ASCII octal digits `0..=7` (rejects `"+10"`).
  - `src/logic.rs`: Tightened `parse_optional_recipe_json` `deps` array parsing to fail closed on non-string entries.
  - `src/toolchain.rs`: Checked `usize::try_from(e_phoff_u64)` in `verify_elf64_static_musl`.
  - `src/manifest.rs`: Checked `u32::try_from` on `build.threads` (prevents `u64 >= 2^32` wrapping to `0`).
  - `src/main.rs`: Documented `conformance`, `debug-trace`, and `risk-report` subcommands & flags in `print_usage()`.
  - `docs/RFC2_MASTER_EXECUTION_LEDGER.md`: Removed stale `checked_release_mode` unimplemented note and updated header.
- **Massive Pure-`std` Fuzz Suite (`tests/wave18_massive_fuzz.rs`, ~75,000+ deterministic `SplitMix64` iterations in ~1.3s):**
  - 11 new adversarial fuzz/property tests covering `checked_tar` binary ustar (4k), `toolchain` ELF64 + sidecar (10k), `op_debug` JSONL + lifecycle (10k), `risk` Rust lexer (10k), `manifest` structured+raw TOML (10k), `plugin` receipt + WASM LEB128 (10k), `test_runner` list/hex/signal-vs-exit (10k), `steps`/`target`/`stdlib` combinatorial (10k), `logic` hash-library + recipe (5k), `fs_safe`/`cas` traversal + delimiter smuggling (1k), and `sha256` streaming + `conformance` ledger parser (5k).

---

### Wave 19 — Option C 3-Headed Formal Verification Driver Scaffold (`BASE_SHA=9c32cc95fc4934e461ab515a36ac7d8d519b2d99`)

- **Architecture (Pure-`std`, Zero External Deps):**
  - `src/formal_verify.rs`: Implemented the Option C 3-headed formal verification orchestration driver (`FormalHead::{Antt, Kani, Tlc}`, `FormalManifest`, `FormalBackends`, `run_formal_verification`, `FormalReceipt` JSON/text rendering).
  - Hard soundness guardrails enforced in code:
    - Separate per-head `guarantee_level` (`antt` = `"unbounded-proof"`, `kani` = `"bounded-model-check"`, `tlc` = `"finite-state-model"`) — bounded model checks never collapse into unbounded proof or `VerificationTier::is_proved()`.
    - Domain-separated CAS (`rattle-formal-v1\0`) pinning obligation ID, head, guarantee level, backend binary SHA-256, spec SHA-256, sorted source file SHA-256s, and bound parameters.
    - AnTT hole rejection (`sorry` / `admit` / `unsolved hole` / `proof hole` rejected even on exit `0`).
    - Kani invoked without `--no-unwinding-assertions`; TLC invoked deterministically with `-workers 1`.
    - Subprocess execution routed through `proc_exec::run_command` + `attach_linux_process_guardrails` with bounded timeout and process-group kill.
    - Missing backends report `skipped_env_gate` (`overall_complete: false`) and fail closed under `--strict`.
- **Manifest & CLI Wiring:**
  - `proofs/manifest.toml`: Registered all 8 formal obligations (`cas_key_injectivity`, `workspace_dag`, `resource_budget`, `host_facts_tier`, `cutoff_noninterference`, `unproved_taint_monotonicity`, `op_debug_invariants`, `risk_model_bounds`) across 20 head assignments.
  - `src/lib.rs`: Exported `pub mod formal_verify;`.
  - `src/main.rs`: Wired `rattle-build verify-formal` (`--manifest`, `--crate-root`, `--cache-dir`, `--head`, `--obligation`, `--json`, `--strict`) and updated `print_usage()`.
- **Tests (`tests/wave19_formal_driver.rs`):**
  - Verified `proofs/manifest.toml` parsing (8 obligations, 20 head entries), missing-backend `ENV_GATE` + `--strict` fail-closed behavior, and 3-head stub execution covering CAS hit, source-edit invalidation, AnTT proof-hole rejection on exit `0`, and bounded timeout kill.
- **Gate Matrix (local, `tools/rattle-build`):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **102/102 passed** (23 unit + 79 integration; +1 unit in `formal_verify.rs`, +3 integration in `tests/wave19_formal_driver.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: **exit `0`**, zero warnings.
  - `rattle-build conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall / Pure complete **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `rattle-build risk-report --root src`: 27 files, 9,744 LOC, 346 fn, **`unsafe=3`**, **`ffi=3`**, max=`59 [HIGH]` (**0 `CRITICAL` files**).
  - `rattle-build verify-formal --json`: `schema="rattle-formal-receipt-v1"`, `overall_complete=false`, `skipped_env_gate=20` (`W13B.1` remains `[ ] [ENV_GATE]` until live `antt` / `cargo-kani` / `tla2tools.jar` execute).

---

### Wave 20 — Bare-Metal Toolchain Spec Remediation & WP-1/WP-2/WP-6 Implementation (`BASE_SHA=d498b0c6b2c5303b7d43f50e6434d5e6d4bef93e`)

- **Dueling-Agent Primary-Source Spec Audit & Remediation (`docs/BARE_METAL_TOOLCHAIN_SPEC.md`):**
  - Audited Issues #4 (`BARE_METAL_TOOLCHAIN_SPEC.md`) and #3 (`RATTLE_SELF_HOSTING_SPEC.md`) against `rattle/bootstrap.sh`, `rattle/bootstrap/steps.sh`, `rattle/reference/stage0/stage0.sh`, `rattle/bazel/proofs.bzl`, `rattle/bootstrap/README.md`, and `rattle/compiler/cli/rattle/profile.txt` (verified present: `10,950` lines, `1,928,017` bytes).
  - Removed bogus Bazelisk requirement (`steps.sh` parses `BUILD.bazel` via `sed`), disclosed Stage 2 Cargo `build_image()` + unverified final binary (`bootstrap/README.md:31`), replaced flat `<= 2 GB` / `< 100 MB` targets with 3-tier RAM budgets grounded in `proofs.bzl:47-64` (`Tier 1 <= 100 MB` CAS hit; `Tier 2 <= 2,048 MB` small stdlib / `4.3 GiB` Stage 1 floor; `Tier 3 >= 32 GiB` full proving `[ENV_GATE]`), vetoed `mmap` and prover-RAM `64 KB` source streaming claims, deferred upstream AnTT/compiler proof-streaming (WP-5), and enforced WASM non-regression on `feat/wasm-target`.
- **Work Package Implementation (`src/bare_metal.rs`, `src/lib.rs`, `src/main.rs`, `tests/wave20_bare_metal.rs`):**
  - **WP-1 (`rattle-build bootstrap-plan`):** Memory- & disk-aware Stage 0..5 planner parsing `/proc/meminfo`, enforcing `4.3 GiB` Stage 1 and `32 GiB` full-prove `[ENV_GATE]` ceilings, isolating per-stage `ANTT_CACHE_DIR`, and scrubbing `HERMETIC_UNSET_VARS`.
  - **WP-2 (`rattle-build profile-step`):** Pure-`std` `/proc/<pid>/status` (`VmHWM`/`VmRSS`) peak RSS profiler with `ProofBudgetClass` (`proofs.bzl:47-64`) classification and JSONL output (`rattle-mem-profile-v1`).
  - **WP-6 (`rattle-build verify-fixpoint`):** Streaming 64 KiB Stage 4 == Stage 5 directory verifier with symlink rejection and explicit `"rattle_binary_formally_verified": false` attestation.
- **Gate Matrix (local, `tools/rattle-build`):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **106/106 passed** (24 unit + 82 integration; +1 unit in `bare_metal.rs`, +3 integration in `tests/wave20_bare_metal.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: **exit `0`**, zero warnings.
  - `rattle-build conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall / Pure complete **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `rattle-build risk-report --root src`: 28 files, 10,650 LOC, 377 fn, **`unsafe=3`**, **`ffi=3`**, max=`60 [HIGH]` (**0 `CRITICAL` files**; `bare_metal.rs` = `55 [HIGH]`, `unsafe=0`, `ffi=0`).
