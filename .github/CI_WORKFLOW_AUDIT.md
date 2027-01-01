<!--
SPDX-FileCopyrightText: 2027 Daniel White (1337farm)
SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
https://github.com/1337farm/licensing
-->
# CI cost audit — rattle

Measured with the GitHub API on 2027-01-01 for 2026-12-19 to 2027-01-01
(14 days). "Billable" means runner minutes; all runs here used ubuntu (1x).

## Before

| Workflow | Runs | Runs from | Runner | Avg wall time | Billable min (14d, est.) |
| :--- | ---: | :--- | :--- | ---: | ---: |
| Rattle WebAssembly (wasm32 & wasm64) Target CI & Pages (`wasm-target.yml`) | 430 | push on `feat/wasm-target` | ubuntu | 1m35s | ~680 |
| Urtext Dual-Suite & LilyPond CI (`urtext-dual-suite-lilypond.yml`) | 56 | push on `feat/wasm-target` | ubuntu | 3m05s | ~170 |
| Validate GitHub Workflows (`validate-workflows.yml`) | 42 | push on `feat/wasm-target` | ubuntu | 23s | ~16 |
| Rattle Compiler Toolchain Bundle (`rattle-compiler-release.yml`) | 18 | push on `feat/wasm-target` | ubuntu | 30m17s | ~545 |
| Release AnTT (static musl) (`release-antt.yml`) | 3 | push | ubuntu | 14m11s | ~43 |
| **Total** | **549** | **546 push on `feat/wasm-target`, 3 tag push** | | | **~1,454** |

- Events measured: 549 push, 0 pull_request, 0 schedule, 0 workflow_dispatch.
- Pull requests in the repository at measurement: 0 (all states).
- Branches of the runs: 546 `feat/wasm-target`, 3 tag pushes.
- The `urtext-dual-suite-lilypond.yml` file was removed by commit `cb822e1a2`
  ("chore: remove Urtext Studio (moved to private repo 1337farm/urtext)").
  The runs stopped at 2026-12-28, but GitHub still lists the workflow as
  registered and active. No file exists to edit or delete.
- `chromium-ops-sync.yml` (weekly schedule + dispatch) had 0 runs in the window.
- `reusable-build-crate.yml` is `workflow_call` only; it has no own triggers.

### Base branch and protection check

- Repository default branch is `main`, not `feat/wasm-target`.
- `main` has only `rattle-compiler-release.yml`.
- `feat/wasm-target` has the 6 active workflow files and all 549 runs.
- Branch protection: none on `main` or `feat/wasm-target` (classic protection
  off), and the repository rulesets list is empty. There are no required check
  names.

## What this PR changes

1. **Duplicate push + PR triggers**: removed `feat/wasm-target` from the `push`
   branch lists in `wasm-target.yml`, `rattle-compiler-release.yml` and
   `release-antt.yml`. Push now runs on `main` (plus tags where configured);
   pull requests are covered by the `pull_request` trigger.
   `validate-workflows.yml` push is limited to `main`.
2. **Concurrency**: `cancel-in-progress` is true only for `pull_request` runs in
   `wasm-target.yml`, `validate-workflows.yml`, `rattle-compiler-release.yml`
   and `release-antt.yml`. Push runs finish. `chromium-ops-sync.yml` has a
   concurrency group with `cancel-in-progress: false`.
3. **Docs-only skip**: `wasm-target.yml`, `release-antt.yml` now also ignore
   `!docs/**`, `!LICENSE*`, `!THIRD_PARTY_NOTICES*` (they already ignored
   `!**/*.md`). Workflows do not start for docs-only changes.
4. **Draft PR skip**: `pull_request.types` now includes `ready_for_review`, and
   heavy jobs in `wasm-target.yml` and `validate-workflows.yml` skip while
   `github.event.pull_request.draft == true`. Skipped jobs keep their check name
   and run in full when the PR is marked ready.
5. **Timeouts**: explicit `timeout-minutes` on every job that had none:
   `wasm-target.yml` 5/20/20/10/60, `validate-workflows.yml` 5,
   `release-antt.yml` 45, `chromium-ops-sync.yml` 30. Existing timeouts are
   kept (`rattle-compiler-release.yml` 360, `reusable-build-crate.yml` 360).
6. **Caching**: existing caches are kept (Cargo via `Swatinem/rust-cache` and
   `actions/cache` for AnTT, compiler toolchain, rust-cache in Chromium sync,
   musl AnTT cache in release workflows). No job that lacked a useful cache was
   left without one.
7. **Dead workflow**: no one-off workflow files exist in the repository. The
   stale registered `urtext-dual-suite-lilypond.yml` has no file on any branch;
   it cannot be edited or deleted as a file.

No test or gate was removed. Check names are unchanged:
`Detect Changed Subsystems`, `Verify AnTT Formal Proofs (wasm_refinement & examples)`,
`Verify Changed WASM/Runtime & Stage Pages Artifact`,
`Publish Showcase to GitHub Pages`,
`Build //compiler/backend/wasm:wasm_backend (Bazel)`,
`Lint workflow YAML (actionlint)`,
`Build static antt (x86_64-unknown-linux-musl)`,
`build-toolchain`, `sync-and-diff`, `build-crate`.

## Cost before and after (measured / estimated)

| Change type | Before (billable min) | After (billable min, est.) |
| :--- | ---: | ---: |
| Push to `feat/wasm-target` (verifier-rust change) | ~31.9 (`wasm-target` 1.6 + `compiler-release` 30.3) | 0 (push no longer triggers; PR check covers it) |
| Push to `feat/wasm-target` (AnTT change) | ~46.1 (above + `release-antt` 14.2) | 0 |
| Normal code PR (wasm/verifier) | ~1.6 (`wasm-target` only) | ~1.6 (same check, caches kept) |
| Docs-only PR | 0 (path-filtered) | 0 |
| Draft PR | ~1.6 | 0 (runs on `ready_for_review`) |

Over 14 days, all 546 `feat/wasm-target` push runs are avoided. The measured
total drops from 549 runs (~1,454 billable min) to 0 automatic runs on that
branch, plus PR runs only when PRs are opened.

## Note for the owner

The measured event data does not match the "push + PR both fire" assumption in
the cross-repo audit: in this window rattle had 0 `pull_request` runs and 0
pull requests. Every run came from a push to `feat/wasm-target` (546) or a tag
(3). Removing `feat/wasm-target` from `push` therefore removes all 546 push
runs, not half. PRs remain covered by the `pull_request` trigger once they are
used. Direct pushes to `feat/wasm-target` will no longer run CI until a PR is
opened.
