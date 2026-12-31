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

---

### Wave 21 — WP-4 Cutoff & Memory-Gate, Rant Kernel Port Spec & Single-Pass Fixpoint ABBA (`BASE_SHA=e1aa165a74ae7bd8715881605a650498fe53caf4`)

- **Pillar A (WP-4 Cutoff Attribution, Memory-Gated Scheduling & `main.rs` Risk Reduction):**
  - `src/cutoff.rs`: Pure-`std` contracts-only cutoff attribution (`ProofUnitSample`, `CutoffReport`, `estimate_cutoff_savings`, `parse_samples_kv`) enforcing `verdict_required` soundness guards and `read_above_guard` checks, plus `proofs.bzl` memory-gated admission (`MemoryGatePolicy`, `check_memory_gate`, `decimal_mb_to_mib_ceil`) capping concurrent heavy proof jobs and enforcing hard RAM/headroom ceilings.
  - `src/cli_bare_metal.rs` & `src/main.rs`: Extracted bare-metal and WP-4 CLI dispatch (`bootstrap-plan`, `profile-step`, `verify-fixpoint`, `cutoff-report`, `memory-gate`) out of `src/main.rs`, dropping `main.rs` risk from **`60 [HIGH]` → `49 [MEDIUM]`** and overall codebase max risk from `60` → `59 [HIGH]`.
- **Pillar B (Rant Kernel Port Specification — `docs/RANT_KERNEL_PORT_SPEC.md`):**
  - Mapped the exact primary-source FFI seam (`rattle/bootstrap/image/main.rs`, `rattle/bootstrap/image/Cargo.toml`, 6 linked `antt-*` crates, `rattle/compiler/antt-facade` 42 `.rs` files, `antt/kernels/{judge,proved}`) to fuse Rattle + AnTT into **Rant**, specifying 5 mandatory soundness/TCB guardrails (including `overflow-checks = true`, `antt-appendvec.debug-assertions = true`, and two-arena/epoch separation) and a 5-phase gated port roadmap.
- **Pillar C (Single-Pass `verify_fixpoint_dirs` + 10-Pair ABBA Counterbalanced Benchmark):**
  - `src/bare_metal.rs`: Upgraded `verify_fixpoint_dirs` from double-pass (hash all files, then re-open & re-read matching files via `stream_compare_exact_64k`) to single-pass 64 KiB heap-buffered `stream_hash_and_compare_64k` with `EINTR` retry, no early break on mismatch, asymmetric EOF draining, sorted `BTreeMap<String, _>` keys, and bit-identical `FixpointReport` JSON parity (`PARITY_ALL_MATCH=PASS`, `PARITY_DIFF_ASYMMETRIC=PASS`).
  - **10-Pair ABBA Benchmark (64 MiB Stage 4/Stage 5 fixture, 16 × 4 MiB, `A,B,B,A` × 5 after 1 discarded warmup per binary):**
    - Baseline `A` (Wave 20 double-pass): Mid-6 mean = **`578.54 ms`**, Median = **`578.49 ms`**, Peak RSS = `1,112 KB` (16 MiB `profile-step`).
    - Candidate `B` (Wave 21 single-pass): Mid-6 mean = **`562.90 ms`**, Median = **`563.75 ms`**, Peak RSS = `1,176 KB` (16 MiB `profile-step`).
    - **Winner: Candidate `B`** — **`8/10` pair wins**, **`-2.70%` Mid-6 wall time** on warm page cache (and ~50% disk read I/O elimination on cold storage), zero Pareto veto.
- **Gate Matrix (local, `tools/rattle-build`):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **111/111 passed** (26 unit + 85 integration; +2 unit in `cutoff.rs`, +3 integration in `tests/wave21_cutoff_and_fixpoint.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: **exit `0`**, zero warnings.
  - `rattle-build conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall / Pure complete **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `rattle-build risk-report --root src`: 30 files, 11,197 LOC, 395 fn, **`unsafe=3`**, **`ffi=3`**, max=`59 [HIGH]` (**0 `CRITICAL` files**; `main.rs` = `49 [MEDIUM]`, `cli_bare_metal.rs` = `25 [MEDIUM]`, `cutoff.rs` = `24 [LOW]`).
- **Verified Sound:**
  - Single-pass `verify_fixpoint_dirs` bit-identical JSON parity across all-match, byte-0 diff, asymmetric EOF, missing, and extra files (`tests/wave21_cutoff_and_fixpoint.rs` + ABBA parity gate).
  - WP-4 cutoff attribution refuses unsound savings when `verdict_required` or `read_above_guard` fails; memory-gate enforces exact decimal-MB→MiB ceil conversion, headroom reserve, and heavy-job concurrency caps.
  - Pure-`std` zero-external-dep, zero-`#[allow]`, zero-non-test-panic, zero-Python, and zero-binaries-in-git invariants verified via `conformance` (8/8 PASS).
- **UNVERIFIED / GAPS:**
  - Live `antt` / `cargo-kani` / `tla2tools.jar` execution (`W13B.1`), live upstream compiler parity (`W14B.1`), fork hooks (`W15B.1`), and full-prove `>= 32 GiB` Tier 3 bootstrap (`W16.1`) remain `[ENV_GATE]`.
  - Cold-disk (uncached) I/O speedup of single-pass `verify-fixpoint` is not separately benchmarked in this container (no root `drop_caches`); measured ABBA reflects warm page-cache SHA-256-dominated latency.
  - Rant kernel port (`docs/RANT_KERNEL_PORT_SPEC.md`) is specification-only in Wave 21; Phases 1–5 require upstream `rattle/` and `antt/` changes outside `tools/rattle-build/`.

---

### Wave 22 — Pure-Rust SHA-256 Hot-Path Optimization (10/10 ABBA), `fixpoint.rs` Extraction & Soundness Hardening (`BASE_SHA=Wave 21 local`)

- **2-Round Blind Debate Consensus (Advocate vs Adversarial Verifier):**
  - **Perf Candidate (`src/sha256.rs` — Isolated ABBA Winner 🏆):** Replaced per-block 64-byte stack copies (`[0u8; 64]`), `[u32; 64]` message schedule, and 6 register-shift copies/round with zero-copy `chunks_exact(64)` + free `compress_block(&mut [u32; 8], &[u8; 64])`, 16-word rolling schedule (`i & 15`, `(i+1) & 15`, `(i+9) & 15`, `(i+14) & 15`), 8×-unrolled `sha_round!` / `sched_word!` macros, and tightened `ch`/`maj` bitwise identities (`g ^ (e & (f ^ g))`, `(a & (b | c)) | (b & c)`). Zero `unsafe`, zero non-test panics, `src/sha256.rs` risk = `15 [LOW]`, stripped binary delta = `+7,984 B` (`+0.53%`).
  - **10-Pair ABBA Benchmark (64 MiB Stage 4/Stage 5 `verify-fixpoint` fixture, 16 × 4 MiB = 128 MiB hashed, `A,B,B,A` × 5 after 1 discarded warmup per binary):**
    - Baseline `A` (Wave 21 SHA-256): Mid-6 mean = **`583.21 ms`**, Median = **`582.87 ms`**, Peak RSS = `1,276 KB`, Stripped = `1,517,584 B`.
    - Candidate `B` (Wave 22 Optimized SHA-256): Mid-6 mean = **`528.93 ms`**, Median = **`528.58 ms`**, Peak RSS = `1,152 KB`, Stripped = `1,525,568 B`.
    - **Winner: Candidate `B`** — **`10/10` pair wins**, **`-9.31%` Mid-6 wall time** (`-54.28 ms`), **`-124 KB` lower peak RSS**, 100% bit-identical JSON parity, zero Pareto veto.
  - **WP-6 Extraction & Soundness Hardening (`src/fixpoint.rs`, `src/bare_metal.rs`, `src/lib.rs`):**
    - Extracted `FixpointReport` and `verify_fixpoint_dirs` to `src/fixpoint.rs` (re-exported via `bare_metal.rs` for 100% API compatibility), dropping `bare_metal.rs` from **`58 [HIGH]` → `44 [MEDIUM]`** (with `poll_proc_peak_kb` helper flattening `profile_command` nesting `5 → 4`) and landing `fixpoint.rs` at **`23 [LOW]`**.
    - Closed Round 1 Verifier lossy UTF-8 key collision (`out/\xff` vs `out/\xfe` collapsing to `\u{FFFD}`): `collect_plain_files` now fails closed with `Error::Policy` on non-UTF-8 paths.
    - Reused the two 64 KiB heap buffers across all files in `verify_fixpoint_dirs` and added `eof_a`/`eof_b` short-circuiting in `stream_hash_and_compare_64k`.
  - **WP-4 Fail-Closed Hardening (`src/cutoff.rs`):**
    - `parse_samples_kv` now enforces an explicit key allowlist (`ALLOWED_SAMPLE_KEYS`) and rejects unknown/typoed keys, duplicate keys within a line, and duplicate `unit` IDs across lines.
    - `decimal_mb_to_mib_ceil` upgraded to `u128` intermediate math, eliminating `u64::saturating_mul` under-provisioning on large MB inputs.
- **Gate Matrix (local, `tools/rattle-build`):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **114/114 passed** (26 unit + 88 integration; +3 integration in `tests/wave22_sha256_and_hardening.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: **exit `0`**, zero warnings.
  - `rattle-build conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall / Pure complete **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `rattle-build risk-report --root src`: 31 files, 11,297 LOC, 396 fn, **`unsafe=3`**, **`ffi=3`**, max=`59 [HIGH]` (**0 `CRITICAL` files**, `HIGH` files reduced from 6 → **5**; `bare_metal.rs` = `44 [MEDIUM]`, `fixpoint.rs` = `23 [LOW]`, `sha256.rs` = `15 [LOW]`).
- **Verified Sound (Attempted and Failed to Break):**
  - `sha256.rs` FIPS 180-4 vectors, block boundaries (`0, 1, 55, 56, 63, 64, 65, 119, 120, 127, 128, 1024`), arbitrary chunk-split streaming invariance (`1, 7, 13, 55, 56, 63, 64, 65, 4096`), 5,000-iter streaming fuzz (`wave18_massive_fuzz`), and `is_valid_sha256_hex` negatives.
  - `cutoff::parse_samples_kv` fail-closed rejection of duplicate keys, typoed keys, and duplicate unit IDs, plus exact `u128` `decimal_mb_to_mib_ceil` at `20_000_000_000_000` and `u64::MAX`.
  - `fixpoint::verify_fixpoint_dirs` fail-closed rejection of non-UTF-8 paths (Unix) and exact tree-SHA parity on asymmetric `> 64 KiB` vs `< 64 KiB` files.
- **UNVERIFIED / GAPS:**
  - `profile_command` (`/proc/<pid>/status` 5 ms polling) still cannot capture peak RSS of `< 5 ms` short-lived processes or forked grandchild process trees without `wait4(2)` / cgroup accounting.
  - `fixpoint.rs` validates `symlink_metadata` before `File::open` without `O_NOFOLLOW` + post-open `f.metadata()` TOCTOU hardening, and does not compare empty subdirs or POSIX executable mode bits.
  - `cutoff.rs` still retains `estimate_cutoff_savings` using conservative `budget_class.budget_mb()` (ignoring `peak_rss_mb`) and `verdict_still_required` only checking `body_or_proof_changed`; `risk.rs` lexer gaps (`br#"..."#`, indented `#[cfg(test)]`) remain for a future wave.
  - `W13B.1`, `W14B.1`, `W15B.1`, and `W16.1` remain `[ENV_GATE]`.

---

### Wave 23 — Compile-Time Unrolled SHA-256 (10/10 ABBA, -9.93%), Fixpoint TOCTOU Closure & `risk.rs` Lexer Soundness (`BASE_SHA=Wave 22 local`)

- **Isolated Perf Winner (`src/sha256.rs` — 🏆 10/10 ABBA):**
  - Marked `compress_block` `#[inline(never)]`, replaced `chunks_exact(4)` + `try_from` word-loading with direct 16-word `u32::from_be_bytes`, and unrolled all 64 rounds via compile-time constant `rounds8_init!` / `rounds8_sched!` / `rounds8_final!` macros (eliminating 8 dead stores in rounds `56..64` and keeping `K[i]`/`w[i]` compile-time constant).
  - **10-Pair ABBA Benchmark (64 MiB Stage 4/Stage 5 `verify-fixpoint` fixture, 16 × 4 MiB = 128 MiB hashed, `A,B,B,A` × 5 after 1 discarded warmup per binary):**
    - Baseline `A` (Wave 22 SHA-256): Mid-6 mean = **`521.91 ms`**, Median = **`521.50 ms`**, Peak RSS = `1,276 KB`, Stripped = `1,526,544 B`.
    - Candidate `B` (Wave 23 Compile-Time Unrolled SHA-256): Mid-6 mean = **`470.09 ms`**, Median = **`470.25 ms`**, Peak RSS = `1,284 KB`, Stripped = `1,531,496 B` (`+4,952 B` / `+0.32%`).
    - **Winner: Candidate `B`** — **`10/10` pair wins**, **`-9.93%` Mid-6 wall time** (`-51.82 ms`, cumulative `-19.4%` vs Wave 21's `583.21 ms`), `15 [LOW]` risk score, 100% bit-identical JSON parity, zero `unsafe`.
- **TOCTOU Symlink/FIFO Closure (`src/fs_safe.rs`, `src/fixpoint.rs`):**
  - Promoted `fs_safe::open_regular_nofollow` to `pub(crate)` and enforced post-open `file.metadata()?.is_file()` inside it (protecting `hash_file`, `copy_then_hash`, `hash_dir_tree`, and `fixpoint.rs` with cross-platform Unix `O_NOFOLLOW | O_NONBLOCK` — Linux `0x20000`/`0x8000` + macOS `0x0100`).
  - Added `validate_root_dir_no_symlink` in `fixpoint::verify_fixpoint_dirs` rejecting symlink roots before directory traversal and switched `stream_hash_file_64k` + `stream_hash_and_compare_64k` from `File::open` to `fs_safe::open_regular_nofollow`.
- **`risk.rs` Lexer & FFI Gate Soundness Fixes (`src/risk.rs`):**
  - `strip_cfg_test`: Handles indented `#[cfg(test)]` and skips intervening blank, comment (`//`), and attribute (`#[...]`) lines before `mod ` / `pub mod `.
  - `strip_comments_and_strings`: Replaced boolean `in_block_comment` with `block_comment_depth: usize` for nested Rust block comments (`/* outer /* inner */ */`), added `br"..."`/`br#"..."#`/`cr"..."`/`cr#"..."#` raw byte/C string support, and preserved valid multi-byte UTF-8 (`line[i..].chars().next()`) with Unicode-aware `c.is_alphanumeric()` in `count_keyword_token`.
  - `ffi_externs`: Switched from unstripped `trimmed_raw` to post-strip `code` token matching (`extern` without `crate`), catching `pub extern "C" fn`, `pub unsafe extern "C" fn`, and `extern "system" {` while ignoring comments and strings.
- **Gate Matrix (local, `tools/rattle-build`):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **116/116 passed** (26 unit + 90 integration; +2 integration in `tests/wave23_toctou_and_risk_lexer.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: **exit `0`**, zero warnings.
  - `rattle-build conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall / Pure complete **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `rattle-build risk-report --root src`: 31 files, 11,391 LOC, 397 fn, **`unsafe=3`**, **`ffi=3`**, max=`59 [HIGH]` (**0 `CRITICAL`**, `fixpoint.rs` = `24 [LOW]`, `sha256.rs` = `15 [LOW]`, `risk.rs` = `38 [MEDIUM]`, `fs_safe.rs` = `35 [MEDIUM]`).
- **Verified Sound (Attempted and Failed to Break):**
  - `sha256.rs` FIPS 180-4 vectors, block boundaries, split-streaming invariance, and 100% JSON parity with Wave 22 across 10/10 ABBA pairs.
  - `fixpoint.rs` root symlink rejection and `O_NOFOLLOW | O_NONBLOCK` + post-open `is_file()` enforcement.
  - `risk.rs` lexer immunity to `br#"..."#`/`cr#"..."#`, nested `/* /* */ */`, multi-byte UTF-8 identifiers (`caféfn`), indented `#[cfg(test)]` + doc comments, and detection of `pub extern "C" fn` / `pub unsafe extern "C" fn` / `extern "system" {` without false-positiving on `extern crate`.
- **UNVERIFIED / GAPS:**
  - Residual pure-`std` intermediate-directory symlink swap in `fixpoint.rs` (closing intermediate dir TOCTOU requires `openat(2)` + `O_DIRECTORY | O_NOFOLLOW` FFI).
  - `risk.rs::strip_cfg_test` still runs before string lexing (a multiline raw string containing a standalone `#[cfg(test)]` line followed by `mod tests` would truncate) and does not strip `#[cfg(test)] fn helper()`.
  - `W13B.1`, `W14B.1`, `W15B.1`, and `W16.1` remain `[ENV_GATE]`; macOS `O_NOFOLLOW` runtime execution awaits Mac Hub dispatch.

## Wave 24 — Soundness & CLI Hardening, `scheduler.rs`/`formal_verify.rs` Risk Reduction, and `sha256::compress_blocks` (2026-12-30)

- **Baseline SHA (`1337farm/rattle@feat/wasm-target`):** `f81124c5166d34ca0467019fd8a909f14d59128d`
- **2-Round Blind Debate Outcomes:**
  - **Accepted:**
    - `src/risk.rs`: Replaced tail-truncating `strip_cfg_test` with lexer-aware per-item `CfgTestSkip` state (immune to `#[cfg(test)]` inside multiline raw strings/block comments, `#[cfg(test)] mod helper;` forward declarations, and array-length `;` inside signatures like `fn foo(x: [u8; 2])`), plus bounded same-line `skip_char_literal` (`'\x7d'`, `'\u{7d}'`, `'é'`) preserving lifetimes (`<'a, 'b>`). Kept `risk.rs` at `48 [MEDIUM]`.
    - `src/cutoff.rs`: Fixed `verdict_still_required` to also trigger when `!s.read_above_unchanged`; switched `total_full_ms` / `total_saved_ms` accumulators to `u128` before clamping so `u64::MAX` saturation cannot distort `savings_bps`; rejected `peak_rss_mb=0` in `parse_samples_kv`.
    - `src/cli_bare_metal.rs`: Accepted `--json` on `profile-step`; rejected `0` on `--cpus`, `--max-jobs`, `--threads`, `--timeout-secs`, and `--max-concurrent-heavy`; added `--max-concurrent-heavy` and uniform `available_mib` + full policy fields to `memory-gate --json`; switched `cutoff-report --input` to `fs_safe::open_regular_nofollow` with a 16 MiB read cap.
    - `src/linux_guardrails.rs` + `src/scheduler.rs` + `src/lib.rs`: Extracted `attach_linux_process_guardrails` into `src/linux_guardrails.rs` (`26 [MEDIUM]`) and re-exported via `pub use` in `src/scheduler.rs`, dropping `scheduler.rs` from **`50 [HIGH]` → `31 [MEDIUM]`**.
    - `src/formal_verify.rs`: Extracted `opt_u32_min` and `opt_u64_default_min` helpers to flatten `FormalManifest::parse` nesting (`6 → 5`), dropping `formal_verify.rs` from **`53 [HIGH]` → `49 [MEDIUM]`**.
    - `src/sha256.rs` (Isolated ABBA Perf Winner): Added `#[inline(never)] fn compress_blocks` keeping `s[0..8]` live across all blocks of each 64 KiB chunk (`10/10` ABBA pair wins, `474.20 ms → 465.01 ms`, **`-1.94%`**, `0 KB` Peak RSS delta at `5,248 KB`, `+160 B` stripped binary size, 100% byte-identical JSON).
  - **Vetoed (Round 2 Cross-Exam):**
    - Adding `pub observed_peak_rss_mb: u64` to `UnitCutoffAttribution` (`src/cutoff.rs`) — breaks external struct-literal construction (public API preservation invariant; defer to `rattle-cutoff-report-v2`).
    - Checking `has_antt_hole_marker` on `stdout` in `src/formal_verify.rs` — `ProcOutcome::Exited` in `src/proc_exec.rs` redirects stdout to `Stdio::null()` and has no `stdout` field (defer to a dedicated `proc_exec` dual-stream capture wave).
- **Gate Matrix (Wave 24):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **120/120 passed** (26 unit + 94 integration, 0 failed, 0 ignored; added `tests/wave24_hardening_and_risk_reduction.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: exit `0`, 0 warnings.
  - `conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `risk-report --root src`: **32 files, 11,582 LOC, 407 fn, `unsafe=3`, `ffi=3`, max=`59 [HIGH]`, `0 CRITICAL`**; only **3 `HIGH` files** remain (`pipeline.rs` 59, `cas.rs` 57, `toml_codec.rs` 54).
- **Verified Sound (Attempted and Failed to Break):**
  - `decimal_mb_to_mib_ceil` `u128` ceiling arithmetic across full `u64` domain; `check_memory_gate` `allow_oversubscribe` vs `max_concurrent_heavy` enforcement; `ResourceBudget` oversized-job starvation guards; `sha256` FIPS 180-4 padding across all block boundaries (`0..131073` bytes) under `compress_blocks`; `risk.rs` nested block comments, raw-string `#` matching, and lifetime preservation (`<'a, 'b>`).
- **UNVERIFIED / GAPS:**
  - Remaining 3 `HIGH` risk files (`pipeline.rs` 59, `cas.rs` 57, `toml_codec.rs` 54) not refactored in Wave 24.
  - `src/formal_verify.rs`: manifest path-traversal validation (`../` / absolute paths) and `stdout` proof-hole capture (requires `proc_exec.rs` dual-stream support) deferred.
  - `src/scheduler.rs`: Linux `PR_SET_PDEATHSIG` spawning-thread-exit edge case and nested cgroup v2 namespace path (`/proc/self/cgroup`) deferred.
  - `src/risk.rs`: `collect_rs_files` still reads via `fs::read_to_string` instead of `open_regular_nofollow`.

## Wave 25 — Zero-HIGH Risk Crate (`max=49 [MEDIUM]`), Manifest Path-Traversal & Nofollow Soundness, and Lazy-Clone Fixpoint SHA-256 Elision (`10/10` ABBA, `-45.87%`) (2026-12-30)

- **Baseline SHA (`1337farm/rattle@feat/wasm-target`):** `f67397264373ca470c783f89a26588e18254d162`
- **2-Round Blind Debate Outcomes:**
  - **Accepted:**
    - **Pillar A (Zero-HIGH Risk Crate Refactoring, behavior-preserving, zero public API changes):**
      - `src/toml_codec.rs` (`54 [HIGH]` → `28 [MEDIUM]`): Extracted TOML value parsing/formatting into `src/toml_codec_value.rs` (`36 [MEDIUM]`, declared as `mod toml_codec_value;` in `src/lib.rs`).
      - `src/cas.rs` (`57 [HIGH]` → `43 [MEDIUM]`): Extracted CAS garbage-collection sweep into `src/cas_gc.rs` (`35 [MEDIUM]`, declared as `mod cas_gc;` in `src/lib.rs`), keeping `GcStats` and all public methods in `src/cas.rs`.
      - `src/pipeline.rs` (`59 [HIGH]` → `40 [MEDIUM]`): Extracted execution/build-step runner into `src/pipeline_exec.rs` (`31 [MEDIUM]`, declared as `mod pipeline_exec;` in `src/lib.rs`), keeping `PreparedBuild` and `TraceSession` `pub(crate)`.
    - **Pillar B (Manifest Path-Traversal & Nofollow Soundness):**
      - `src/fs_safe.rs` (`38 [MEDIUM]`): Added `validate_manifest_rel_path`, `validate_opt_manifest_rel_path`, `validate_manifest_rel_paths` (rejecting empty paths, leading `/`, `\` separators, Windows drive prefixes, `..` traversal, and NUL bytes) and `read_to_string_bounded_nofollow`.
      - `src/formal_verify.rs` (`49 [MEDIUM]`): Wired `validate_manifest_rel_paths` / `validate_opt_manifest_rel_path` into `FormalManifest::parse` for `source_files`, `antt_spec`, `kani_manifest`, `tla_spec`, and `tla_cfg`, and switched manifest loading to `fs_safe::read_to_string_bounded_nofollow`.
      - `src/risk.rs` (`48 [MEDIUM]`): Switched source file reads to `fs_safe::read_to_string_bounded_nofollow`.
    - **Pillar C (Isolated ABBA Perf Winner — `src/fixpoint.rs`):**
      - `stream_hash_and_compare_64k`: Lazy-clone SHA-256 elision — while Stage 4 and Stage 5 64 KiB chunks match byte-for-byte, hash only Stage 4 (`h4`) and lazily clone `h4` into `h5` on first divergence (or reuse `h4`'s digest when byte-identical), halving SHA-256 block compressions on matching fixpoint comparisons with 100% byte-identical JSON output across all identical, mid-file divergence, asymmetric-EOF, and 0-byte edge cases.
  - **Deferred (Round 2 Cross-Exam):**
    - `cas.rs` `gc` corrupt-JSON handling & `symlink_metadata`, `keep_with_meta` `rename` fallback, and `pipeline.rs` plugin `InputSnapshot` deferred to Wave 26 so Wave 25 structural splits remain strictly behavior-preserving.
- **Isolated 10-Pair ABBA Benchmark (`verify-fixpoint`, 64 MiB Stage 4/Stage 5 = 128 MiB compared, built on Wave 24 baseline `f67397264` prior to Pillar A/B):**
  - Baseline `A` (`f67397264`): Mid-6 `690.36 ms`, Median `683.80 ms`, Peak RSS `5,248 KB`, SHA-256 blocks `2,097,152`, Stripped `1,543,896 B`, Disk writes `0 B`, Pair wins `0/10`.
  - Candidate `B` (Lazy-clone SHA-256 elision): Mid-6 **`373.72 ms` (`-45.87%`, `1.85x`)**, Median **`374.37 ms`**, Peak RSS **`5,248 KB` (`0 KB` delta)**, SHA-256 blocks **`1,048,576` (`-50%`)**, Stripped **`1,544,200 B` (`+304 B`)**, Disk writes **`0 B`**, Pair wins **`10/10`**, 100% byte-identical JSON parity.
- **Gate Matrix (Wave 25):**
  - `RUSTFLAGS="-D warnings" cargo test --offline --locked`: **124/124 passed** (26 unit + 98 integration, 0 failed, 0 ignored; added `tests/wave25_zero_high_risk_and_soundness.rs`).
  - `RUSTFLAGS="-D warnings" cargo build --release --offline --locked`: exit `0`, 0 warnings.
  - `conformance`: Offline **21/21 (100.0%)**, `ENV_GATE` **1/5**, Overall **22/26 (84.6%)**, structural checks **8/8 PASS**.
  - `risk-report --root src`: **35 files, 11,689 LOC, 412 fn, `unsafe=3`, `ffi=3`, max=`49 [MEDIUM]`, `0 CRITICAL`, `0 HIGH`**.
- **Verified Sound (Attempted and Failed to Break):**
  - Zero `HIGH`/`CRITICAL` invariant across all 35 `src/` files enforced by regression test (`crate_has_zero_critical_and_zero_high_risk_files`).
  - `FormalManifest::parse` rejection of `../`, nested `../../`, absolute `/etc/passwd`, and backslash `\` paths across `source_files`, `antt_spec`, `kani_manifest`, `tla_spec`, and `tla_cfg`, plus symlink manifest rejection in `run_formal_verification`.
  - `fixpoint` lazy-clone SHA-256 elision parity across 0-byte identical, >128 KiB identical, mid-file divergence after identical 64 KiB prefix, asymmetric EOF after identical 128 KiB prefix, and 0-byte vs non-empty files.
- **UNVERIFIED / GAPS:**
  - `cas.rs` `gc` corrupt-JSON handling / `symlink_metadata`, `keep_with_meta` `rename` fallback, and `pipeline.rs` plugin `InputSnapshot` deferred to Wave 26.
  - `W13B.1`, `W14B.1`, `W15B.1`, and `W16.1` remain `[ENV_GATE]`; `formal_verify.rs` `stdout` proof-hole capture awaits `proc_exec.rs` dual-stream support; `scheduler.rs` Linux `PR_SET_PDEATHSIG` spawning-thread-exit edge case and nested cgroup v2 path remain deferred.
