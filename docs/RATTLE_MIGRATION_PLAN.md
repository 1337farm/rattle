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
