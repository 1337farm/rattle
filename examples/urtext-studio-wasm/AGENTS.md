<!--
SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
https://github.com/1337farm/licensing
-->
# Urtext Studio WASM — Agent Instructions

Scoped agent guidelines for `examples/urtext-studio-wasm/`.
**Do not modify** upstream base Rattle (`3237c1496`, Apache-2.0) files at the repo root: `rattle/`, `antt/`, `x86-model/`, `LICENSE`, `README.md`, `AGENTS.md`, `CLAUDE.md`.

## Mandatory Invariants
- **Licensing header:** Every new or modified file under `examples/urtext-studio-wasm/` must carry `LicenseRef-DanielWhite-Mandatory-Attribution-1.0` referencing `https://github.com/1337farm/licensing`.
- **Zero `requestAnimationFrame`:** Never introduce `requestAnimationFrame` or `redrawRaf` anywhere in `examples/urtext-studio-wasm/web/*.{html,js,mjs}` (including comments). Use `setTimeout(0)` chunking for UI progress yields.
- **Dynamic Collision-Free Linear Memory Arena Packing:** Never use hardcoded offset gaps (e.g., `scratchBase + 65536`) or raw `scratchBase` reuse in WASM host bridges. Always pack linear memory dynamically via a two-zone bump arena (`PersistentZone` + 64-byte `0xDEADBEEF` canary redzone + `TransientFrameZone`, 16-byte SIMD128 alignment, single upfront `commitCapacity()` outside loops, `TypedArray` views materialized strictly after growth, and `finally { frame.end(); }` cursor reset + canary verification; see `src/wasm_arena_packer_core.rt` and `omr/omr_wasm_bridge.mjs`).
- **Zero Backwards Compatibility (Greenfield, Sole Consumer):** Across the entire project—all internal formats, checkpoints, IPC/wire protocols, schemas, configs, scripts, CLI flags, and APIs—do not maintain backwards compatibility, versioned names or extensions (e.g., using `.tch` rather than `.tch1`/`.tch2` is one example), legacy shims, mock escape hatches, or silent fallbacks. History is in the rearview mirror; this project is greenfield and the sole consumer. When any contract or format changes, update the single canonical implementation directly, delete the old path, and fail loudly on mismatch.
- **No secrets:** Never echo, log, commit, or write GitHub PATs or credentials to disk or `.git/config`.

## Headless Chrome / CDP Testing Workarounds
- **`file://` `<script type="module">` restriction:** Always pass `--allow-file-access-from-files` when launching headless Chrome against `file://.../examples/urtext-studio-wasm/web/index.html` (matches `run_audit_cdp.mjs`, `check_visual_quality.mjs`, `check_coverage_assertions.mjs`, `test_interactive_ui.mjs`, `compare_svg_engines.mjs`, and other CDP harnesses).
- **Managed VM `localhost` HTTP block (`CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY`):** Sandbox VMs may enforce a Chrome `URLBlocklist` blocking `http://127.0.0.1` navigation. This only prevents live browser COOP/COEP + `SharedArrayBuffer` Worker checks in `test_coop_coep_browser.mjs` and `bench_zero_raf_browser.mjs`; those HTTP server endpoints still execute locally, and the full browser Worker checks run in GitHub Actions CI and local dev.
- **Synchronous vs. async audit runner:** Keep `window.__urtextAudit.runEngraverAudit()` synchronous for automated CDP callers (`elapsedMs` is included as an additive field). UI button `#btn-audit-sweep` uses chunked `runEngraverAuditAsync()` (`setTimeout(0)`) for live progress updates without blocking the main thread.

## Verification Command
Run the full 14-layer gate from repo root:
```bash
node examples/urtext-studio-wasm/web/run_all_done.mjs
```
See `examples/urtext-studio-wasm/TESTING.md` for current parity counts and benchmark baselines.
