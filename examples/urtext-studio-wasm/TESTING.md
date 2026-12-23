<!--
SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
https://github.com/1337farm/licensing
-->
# Urtext Studio WASM — Testing, Chrome Flags & Parity Counts

## Headless Chrome Workarounds
1. **`file://` ES module loading (`--allow-file-access-from-files`):**
   - `index.html` uses `<script type="module">` to import `urtext_wasm_bridge.mjs`.
   - Launching headless Chrome directly against a `file://` URI without flags fails module loading.
   - **Fix:** Always pass `--allow-file-access-from-files` (as done in `run_audit_cdp.py`, `check_visual_quality.py`, `check_coverage_assertions.py`, `compare_svg_engines.py`, `test_edge_case_stress.py`, `test_interactive_ui.py`, `test_interchange_corpus.py`, and `test_visual_regression_png.py`).
   - Example:
     ```bash
     google-chrome --headless=new --no-sandbox --disable-gpu \
       --allow-file-access-from-files --remote-debugging-port=9229 \
       "file://$(pwd)/examples/urtext-studio-wasm/web/index.html"
     ```
2. **Sandbox `localhost` HTTP block (`CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY`):**
   - Managed sandbox VMs enforce a Chrome `URLBlocklist` that blocks `http://127.0.0.1` navigation.
   - `test_coop_coep_browser.py` and `bench_zero_raf_browser.py` detect and report this explicitly; the Python HTTP/COOP/COEP server and PDF pool tests still pass locally, and full browser + `SharedArrayBuffer` Worker checks execute in GitHub Actions CI and local dev.

## Live `Run Sweep` Benchmark (Wave 86 Baseline)
Measured via headless Chrome (`--allow-file-access-from-files`) on the 202-score × 3-width (`390`/`768`/`1024`) × 3-transposition (`-5`/`0`/`+5`) matrix (`1,818` full engraves, `0` browser errors):
- **Async UI (`#btn-audit-sweep` with live progress bar):** `1818/1818 passed (0 failed)` in **`4.50 s` (`404/s`)** (`~0.58 s` overhead for `setTimeout(0)` paint yields).
- **Sync `runEngraverAudit()`:** **`3,919.1 ms` (`~464/s`)**, averaging **`~2.2 ms`** per full score engrave.

## Exact Parity Counts (Wave 85–86 Baseline)
| Benchmark / Reference | Urtext Studio | Target / Reference | Status / Gap |
| :--- | :--- | :--- | :--- |
| **Scenarios tracked (`parity_matrix.json`)** | `202` (`6` presets + `196` lab) | `202` IDs in `index.html` | `0` dangling, `0` untracked |
| **Matrix categories** | `35` covered | `36` total (`1` out-of-scope: historical/Guile) | `35/35` in-scope covered |
| **Elaine Gould — *Behind Bars*** | `20/20` chapters | `20` chapters | `0` partial, `0` missing (`100.0%`) |
| **LilyPond v2.26 `.ly` regression refs** | `102` tracked `.ly` patterns | `lilypond` binary | `0/36` SVG diffed (`NOT INSTALLED`) |
| **Verovio SVG parity** | `36/36` Urtext SVGs (`0` errors) | `verovio` binary | `0/36` SVG diffed (`NOT INSTALLED`) |
| **MuseScore SVG parity** | `36/36` Urtext SVGs (`0` errors) | `musescore` binary | `0/36` SVG diffed (`NOT INSTALLED`) |
| **CDP Matrix (`width × transpose`)** | `1818/1818` pass | `202 × 3 × 3 = 1818` | `0` failed, `0` browser errors |
| **Visual Quality (`getBBox`)** | `35/35` pass | `35` live scenarios | `0` collisions, `0` overflows |
| **Live SVG Coverage Assertions** | `25/25` pass | `25` assertions | `0` sparse (`< 3` scenarios) |
| **Interchange Corpus (L12)** | `40/40` pass | MusicXML `24`, MEI `16` | `0` failed |
| **Stress / Anti-Cheat / Internal** | `60/60`, `150` fuzz + `24` meta, `44/44` | `14`-layer gate | `0` failed |
