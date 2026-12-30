# Upstream `anthropics/rattle@3237c1496` CLI & Build Contract (`W10.0`)

Extracted verbatim from `anthropics/rattle` commit `3237c1496bb7566637d2bacf51c67d8c984d4e56`:
- `rattle/compiler/cli/src/arguments.rt` (840 lines)
- `rattle/bazel/proofs.bzl` (356 lines)
- `rattle/bazel/checked.bzl` (62 lines)
- `rattle/bazel/hash_library.sh` (25 lines)
- `rattle/bazel/run_tests.sh` (72 lines)

> **Gap closed:** `rattle/bazel/checked.sh` and `rattle/bazel/limits.bzl` were subsequently extracted and pinned below (Sections 6–7). `checked_release_mode = take|record` remains fail-closed until a pure-`std` `tar` reader/writer is implemented.

---

## 1. Subcommands (`arguments.rt:17-34`)

- `build` — build executable (default dev build; supports `--unproved` in orchestrator policy)
- `interface ROOT` — write what other crates are checked against
- `codegen-interface ROOT` — write the layouts that other crates' code needs
- `shims` — emit shims
- `mir ROOT` — write the crate's MIR
- `bodies ROOT` — write the crate's MIR, for the next two steps
- `export BODIES` — write the generic and inline bodies that other crates may copy
- `object`, `imports`, `link`, `interpret`
- `expand ROOT` — write what the crate's macros write outside its bodies
- `logic` — check the logic into a folder, for the steps below
- `contracts ROOT` — check the crate's `specs/`, and write what other crates' proofs rely on
- `theorem ROOT` — check the crate's `proofs/` and any `--spec`, and write its theorem
- `typing` — type-check a shared crate's untyped theorem against transitive `--contracts`
- `verdict` — check `main`'s contract of the whole program and compile the proved MIR (or emit MIR with `--mir`)
- `test-list` — list test entries `<id> <name> <expected> <text>`

---

## 2. Exact Verified Flags & Arities (`arguments.rt:41-141`, `proofs.bzl:86-291`)

### Crate Condition Flags (`crate_words`, `proofs.bzl:86-99`)
- `--crate-name NAME` — crate identifier
- `--library-crates NAME,...` — standard library crates (emitted on `contracts` step)
- `--feature CRATE/NAME` — make `cfg(feature = "NAME")` hold in `CRATE`'s `.rs` files (repeatable)
- `--no-debug-assertions CRATE` — emitted when `debug_assertions = false`
- `--edition CRATE/YEAR` — Rust edition of `CRATE`'s `.rs` files (e.g. `my_crate/2021`)
- `--env CRATE/NAME=VALUE` — compile-time `env!("NAME")` value in `CRATE` (repeatable)
- `--tests` — keep crate's tests for harness and read `ForTests.antt`

### Prover / Logic Flags (`_prover_action`, `proofs.bzl:104-144`)
- `--threads COUNT` — worker thread count (default `1`, or up to one per processor for `build`)
- `--axiom MODULE.NAME` — allow proofs to use `Prim.Axiom.lem`, `Prim.Axiom.ac`, or an axiom of a `--logic`
- `--axiom PATH` — foreign function contract axiom for `verdict` with `--image` (dotless rejected without `--image`)
- `--logic-hashes FILE` — list of logic libraries with their hashes (`hash_library.sh` format)
- `--logic NAME=FOLDER` — logic library directory, ordered after those it imports (repeatable)
- `--checked-logic FOLDER` — output directory of the `logic` step
- `--output FILE` — step output path

### Step-Specific Flags
- `interface`: `--codegen-output FILE` (MUST end in `.rtc`)
- `bodies`: `--export-output FILE` (MUST end in `.rtg`)
- `contracts`:
  - `--interface FILE` (repeatable)
  - `--codegen-interface FILE` (repeatable)
  - `--contracts FILE` (direct deps + stdlib)
  - `--antt NAME=FILE` (for `specs/` and `proofs/Impls.antt` / `proofs/Impls/**/*`; `proofs/Impls*` uses `../proofs/Impls*`; `lemmas/<p>` maps to `Lemmas/<p>`)
  - `--untracked` (omits proof-source tracking when the build system tracks inputs)
  - Positional: `ROOT`
  - Extra outputs: `.contracts.layouts`, `.contracts.below`, `.contracts.records`
- `theorem`:
  - Same crate/dep flags as `contracts`
  - `--antt NAME=FILE` (from `proofs/`)
  - `--spec NAME=FILE` (non-shared binary crates without own contracts)
  - `--if-io-tests INTERFACE` (when `root` is `//bazel/harness:with_io.rt`)
  - `--trial` (report unproved items without writing theorem)
  - `--no-callees` (with `--trial` and `--only`)
  - `--unproved-module MODULE` (repeatable)
  - `--processor NAME` (`""`, `"x86-64-v3"`, or `"x86-64-v4+vbmi2+vnni+vpopcntdq"`)
  - `--sliced` (shared library crates with `sliced = true`)
  - `NAME.tests` runs a second `theorem` producing `NAME.linked-theorem` with `direct + [contracts]`
- `typing`:
  - `--contracts FILE` (all transitive contracts below)
  - `--sliced` (when `sliced = true`)
  - Positional: untyped `NAME.theorem`
- `verdict`:
  - `--mir` (write verified MIR instead of executable)
  - `--processor NAME`
  - `--bodies FILE` (repeatable; optimizer hints)
  - `--axiom ...`
  - `--image FILE`
  - Positional: theorems in postorder (for `sliced = true` libs, `verdict` consumes the *untyped* `NAME.theorem`; otherwise `NAME.typed`)
- Limits (`limits_for`, `proofs.bzl:146-148`):
  - `needs_type_depth` overrides `--max-type-depth` **only** on `contracts` and `theorem`.
- Sidecar cache (`proofs.bzl:165-166`):
  - `<output>.cache/` MUST be wiped unconditionally before every proved step.
- Checked logic staging (`proofs.bzl:311`):
  - `cp -RL {base}/. {output} && chmod -R u+w {output}` before invoking `rattle logic`.

---

## 3. `checked.bzl` Contract (`checked.bzl:1-62`)

- Build flag: `--define checked=off|record|take` (default `off`).
- Applies **only** to `//library/<name>:<name>`, `//bazel:checked_logic`, `//bazel:checked_linux_logic`, and the `.theorem` output of `NAME.tests`.
- `take` copies trusted outputs from `build/checked`; `record` runs normally and packs outputs into `<basename>.record` with `no-cache`.
- Because `bazel/checked.sh` is not extracted, `rattle-build` fails closed on `take`/`record`.

---

## 4. `hash_library.sh` Format (`hash_library.sh:1-25`)

```text
payload = concat(file_bytes || 0x00)
digest  = sha256(u64_le(len(payload)) || payload)
output  = "<NAME> <64-hex> <PATH_1> <PATH_2> ..."
```

---

## 5. `run_tests.sh` Exit Code Protocol (`run_tests.sh:1-72`)

- `50` — test returned (pass if expected empty; fail `"didn't panic"` if expected `panics`)
- `51` — returned an error
- `52` — harness lacks the test (retry with `io_harness`)
- `124` — timed out
- `132` — `SIGILL` panic (matches `panics:132` with hex-encoded panic message substring)
- `133` — `SIGTRAP` out of stack/memory

---

## 6. Pinned `rattle/bazel/checked.sh` Archive Contract (`checked.sh:1-81`)

- **Invocation:** `checked.sh MODE BIN REPOSITORY COMPILER INPUTS OUTPUTS COMMAND FOLDER ARGUMENT...`
- **Path normalization (`portable`):**
  - `external/$REPOSITORY/` → `/`
  - `external/$REPOSITORY+` → `external/+`
  - `$BIN/` → `/BIN/`
  - Rejects any input path containing `external/$REPOSITORY/` or `external/$REPOSITORY+`, and any arg containing `BIN/`.
- **Cache key:** `sha256(sha256sum(compiler) || portable(argc, args...) || sort_z(portable(sha256sum(inputs)...)))` (NUL-terminated).
- **Archive path:** `<FOLDER>/<key>.tar`.
- **Archive member safety:**
  - `has_only_files`: only regular files and directories (`^[^-d]` rejected); no leading `/` or `..` path segments.
  - Trailing `key` member inside the tar MUST equal `<key>` verbatim (detects truncation or rename).
  - Unpack (`--no-same-owner --no-same-permissions -mxf`) into a temp dir under `$BIN`, re-verify every non-directory is a regular file with `nlink == 1`, then move into place.
- **Deterministic record flags:** `--sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner --mode=u=rwX,go=rX,a-st --hard-dereference`.
- **Orchestrator status:** Archive format is now pinned verbatim; `checked_release_mode = take|record` remains fail-closed until a pure-`std` `tar` reader/writer is implemented.

## 7. `rattle/bazel/limits.bzl` Verification (`limits.bzl:1-50`)

- All 16 keys in `src/manifest.rs::LIMIT_KEYS` match `rattle/bazel/limits.bzl::LIMITS` **16/16 identically** in exact order.
