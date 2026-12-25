# Rattle (`.rt`) Migration Plan — `1337farm/rattle`

**Date:** 2026-12-25  
**Branch:** `feat/wasm-target`  
**Scope:** Migrate all layered Python (`.py`) and non-Rattle compute code in `examples/` and `scripts/` to Rattle (`.rt`), while respecting upstream base boundaries (`antt/`, `rattle/`, `x86-model/` untouched per `AGENTS-WASM.md`) and unavoidable host/browser/GPU shims.

## 1. Grounded Repository Inventory (`2,434` Non-Rattle Files / `1,415,119` LOC)

| Directory | `.py` | `.rs` | `.js` | `.mjs` | `.sh` | Migration Policy |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `antt/` | 73 (36,345L) | 1,618 (1,241,249L) | 1 (291L) | — | 29 (2,218L) | **Upstream base — do not modify** |
| `rattle/` | — | 439 (36,279L) | 8 (789L) | — | 139 (13,975L) | **Upstream base — do not modify** |
| `x86-model/` | 1 (88L) | — | — | — | 14 (442L) | **Upstream base — do not modify** |
| `verifier-rust/` | — | 22 (29,270L) | — | — | — | **Host optimizer/verifier** (`.rt` mirrors in `plugins/wasm-backend/rattle-src/`) |
| `plugins/` | — | — | — | 6 (1,042L) | — | **Permanent thin browser/RSAB runtime shims** |
| `scripts/` | 1 (240L) | — | — | 3 (1,303L) | 1 (72L) | **CI/GitHub/CDP orchestration shims** |
| `examples/` | 36 (17,369L) | 10 (5,569L) | 19 (24,655L) | 13 (3,901L) | 1 (22L) | **Primary `.rt` migration surface** |

## 2. Hard Architectural Boundaries

- **Migratable to `.rt` (pure integer, rational, fixed-point, SIMD128, linear-memory kernels):**
  - `omr64m_spec.py` (arena sizing, `26,880`-tick math, orchestral band splitting)
  - `omr_solver.mjs` (`gcd`, exact rational arithmetic, accidental state)
  - `omr64m_wfst.py` & `omr-wasm/src/{arena,wfst}.rs` (Viterbi beam decoder, voice-crossing hysteresis)
  - `web/src/js/{01_constants,04_layout_math,06_pixel_guard}.js` (stateless layout/engraver math)
- **Permanent thin host shims (cannot run inside bare-metal WASM):**
  - Browser DOM/SVG/Canvas, WebAudio (`AudioWorklet`), WebGPU, Service Workers, Worker/SAB wiring (`09_app_ui.js`, `08_audio_engine.js`, `mic_worklet.js`, `coi-serviceworker.js`, `omr_worker_rsab.mjs`, `plugins/wasm-backend/runtime/*.mjs`).
  - Native imaging / PDF / headless Chrome CDP / offline training (`omr_pipeline.py` OpenCV/Tesseract, `train_tier2a.py`, `web/render_pdf.py`, `web/run_audit_cdp.py`).

## 3. Phased Execution Roadmap (Wave 22 → Wave 25)

1. **Wave 22 (Landed now):** Create `#![dialect(Rust)]` `.rt` cores for the two cleanest pure-math OMR modules:
   - `examples/urtext-studio-wasm/src/omr_spec_core.rt` (from `omr64m_spec.py`)
   - `examples/urtext-studio-wasm/src/omr_rational_core.rt` (from `omr_solver.mjs`)
2. **Wave 23:** Port `omr64m_wfst.py` + `04_layout_math.js` + `01_constants.js` pure numerical kernels to `.rt` cores and align `omr_wasm_bridge.mjs` struct offsets with shared constants.
3. **Wave 24:** Wire the prebuilt `rattle` compiler binary (`rattle-compiler-latest`) + `plugins/wasm-backend` into CI, compile all `examples/urtext-studio-wasm/src/*.rt` and `plugins/wasm-backend/rattle-src/*.rt` directly to `wasm32`, and extend `UrtextMemory.antt` for the 6-page OMR RSAB arena.
4. **Wave 25:** Retire duplicated Python/JS compute helpers once compiled `.rt` WASM modules pass bit-exact parity against all 18 engraved examples, `test_omr64m.py`, `test_omr_solver.mjs`, and `test_omr_wasm_rsab_parity.mjs`, leaving only thin host shims.

## Completed `.rt` Core Migrations (Waves 22–30)

All `#![dialect(Rust)]` cores below reside in `examples/urtext-studio-wasm/src/` and are type-checked under `rustc --edition 2021 -D warnings` with behavioral parity tests:

| Wave | `.rt` Core | Source Module Migrated | Key Invariants Covered |
| :--- | :--- | :--- | :--- |
| 22C | `omr_spec_core.rt` | `omr/omr64m_spec.py` | `26,880`-tick `u32` math, 16-B SIMD128 alignment, `<= 16 MB` ConvNeXt strip arena |
| 22C | `omr_rational_core.rt` | `omr/omr64m_spec.py` | Exact rational GCD/addition/multiplication without floating-point drift |
| 23B | `omr_wfst_core.rt` | `omr/omr64m_wfst.py` | Voice-crossing hysteresis (`1.25/0.35/0.15/0.10`), `r:1` rest closure, anacrusis, `tau=2.4` cadenza guard |
| 23B | `urtext_guitar_viterbi_core.rt` | `web/src/js/04_layout_math.js` | `GUITAR_STRINGS`, `avg_fret`, `span_cost`, `local_cost`, `1.35 * Δaf` Viterbi DP |
| 24B | `omr_key_sig_core.rt` | `omr/omr_pipeline.py` | Circle-of-fifths sharp/flat order, cross-staff majority consensus, preamble box filter |
| 24B | `omr_tier2a_core.rt` | `omr/tier2a_model.py` | 32-class taxonomy, hard-negative guards, `1 sp = 8 px` geometry, 70/15/15 group split |
| 25B | `urtext_parser_core.rt` | `web/src/js/03_parser.js` | Pitch/accidental parsing, circle-of-fifths transposition, 24 `DUR_MAP` entries, pickup measure numbering |
| 25B | `omr_zoom_core.rt` | `omr/omr64m_spec.py`, `omr64m_wfst.py` | Entropy zoom-window selection (`ZOOM_INNER_CORE=12`) & contiguous inner-core event splicing |
| 26 | `omr_stage0_core.rt` | `omr/omr_stage0.py` | Dual-coverage `w_c`, blank/gutter guards, 5-line comb, strip-tiered curl curvature/lockstep gates, Lanczos-3 clamped kernel, dihedral chirp/180° |
| 27 | `omr_staff_geometry_core.rt` | `omr/omr_pipeline.py` | 9 clef bottom-line steps, y->diatonic offset quantization, Euclidean pitch->MIDI, pickup `m0`->`m1` numbering, 5-line regularity |
| 28 | `omr_path_trace_core.rt` | `omr/omr_stage0_trace.py` | Iterative zero-alloc RDP (`ε=0.08 sp`), sagitta curvature, `sp`-only stroke primitive classification (staff/stem/beam/slur/notehead/dot) |
| 29 | `omr_rsab_pipeline_core.rt` | `omr/omr_wasm_bridge.mjs` | 32-class strict lane partition, hard-negative (`29`/`30`) rejection, zero-`libm` finite `safe_log_prob`, blank-tile guard, `m0`/`m1` pickup numbering |
| 30 | `wasm_arena_packer_core.rt` | `omr/omr_wasm_bridge.mjs` | Dynamic two-zone linear memory packer (`PersistentZone` + 64-B `0xDEADBEEF` canary redzone + `TransientFrameZone`), 16-B SIMD128 align, overflow-safe disjointness & single upfront growth |
