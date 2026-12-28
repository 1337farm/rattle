# Urtext Studio OMR — Single-Source-of-Truth (Rattle/Rust) Migration Checklist

Goal: Eliminate all train/serve skew between training slice generation (`generate_hierarchical_omr_tree.py`) and browser/Node page inference (`omr_page_to_urtext.mjs`) by routing every pixel-to-tensor and layout stage through one shared `#![no_std]` Rattle/Rust (`omr-wasm`) implementation.

External tools permitted only where unavoidable: Verovio / LilyPond / WeasyPrint / PDFium (engraving & PDF rasterization) and PyTorch/MPS (GPU backpropagation & `.safetensors` export).

## Missing Items Added After Initial List
- [x] `omr_crop_cli.mjs` zero-dependency Node/WASM batch bridge so Python can invoke compiled `omr_engine.wasm` without `wasmtime`
- [x] `detect_polarity_inverted_u8`, `detect_active_page_bounds_u8`, `suppress_fold_creases_u8` ported into `omr-wasm/src/stage0.rs` + C-ABI exports + unit tests
- [ ] `flattenIlluminationGray`, `estimateDeskewAngleRad`, `rotateGray`, `detectPageGutter`, `detectTearOffset`, `detectPageDamage` (previously omitted from Phase 2 list)
- [ ] Separate training-only affine augmentation (`±3.5°`, `0.90–1.10`) cleanly after raw WASM crop extraction

## Phase 0 — Audit & Baseline
- [x] Inventory existing `omr-wasm/src/` Rust kernels and `examples/urtext-studio-wasm/src/*.rt` Rattle cores
- [x] Diff Python `_crop_64x48x2` vs JS `extractCrop64x48x2` vs `omr-wasm` `l1_tile_extract_u8` (identified 3 skew points: `INTER_AREA` vs bilinear, rounded `y1-y0` vs float `2*halfH`, levels normalization)
- [x] Map `stage0.rs` & `omr_stage0_core.rt` against JS `prepareScorePageRgba`, `detectStavesFromGray`, `extractStaffSymbolWindows`, `inferScoreHeaderFromDetections`

## Phase 1 — Shared `extract_crop_64x48x2_u8` Kernel (Zero Train/Serve Skew for L2)
- [x] Implement `#![no_std]` `extract_crop_64x48x2_u8` (plus `floor_f32_i32`) in `examples/urtext-studio-wasm/omr-wasm/src/kernels.rs`
- [x] Export `omr_extract_crop_64x48x2_u8` C/WASM ABI from `examples/urtext-studio-wasm/omr-wasm/src/lib.rs` with zero heap allocation and bounds/overlap checks
- [x] Add host Rust unit tests (`39/39` passing with `-D warnings`)
- [x] Compile `omr_engine.wasm` (`wasm32-unknown-unknown +simd128`, `78,891` B; `urtext_engine.wasm` untouched at `5,549` B)
- [x] Add bit-exact cross-runtime parity test (`test_shared_crop_parity.mjs` — `2/2` bit-exact, `0` differing bytes)
- [x] Wire `omr_page_to_urtext.mjs` runtime caller via `createWasmCropExtractor(wasmExports)` to call `omr_extract_crop_64x48x2_u8` directly when WASM exports are present
- [x] Wire `generate_hierarchical_omr_tree.py` via `extract_crops_via_wasm_batch` calling `omr_crop_cli.mjs` -> compiled `omr_engine.wasm` (roundtrip verified)

## Phase 2 — Shared Stage-0 / Geometry & Preprocessing Kernels
- [x] Port `detect_polarity_inverted_u8`, `detect_active_page_bounds_u8`, `suppress_fold_creases_u8` into `omr-wasm/src/stage0.rs` with C-ABI exports & host unit tests
- [ ] Port `flattenOpponentColorRgba`, `detectPageQuadCorners`, `rectifyPerspectiveQuadGray`, `rectifyStaffCurvatureGray`, `estimateAnisotropicStretch`, `compensateYellowTapeRgba`, `suppressColoredAnnotationsRgba` into `omr-wasm/src/stage0.rs`
- [ ] Port `detectStavesFromGray` & `extractStaffSymbolWindows` into `omr-wasm/src/stage0.rs`
- [ ] Port `inferScoreHeaderFromDetections` & `symbolsToUrtextDsl` into shared Rust/Rattle module

## Phase 3 — Post-Render Proof-Carrying Dataset Gate
- [x] Add Stage-B post-render contract check `validate_rendered_page_contract` inside `_build_page_payload` (actual staff count, non-empty ink variance, L0 music cells, non-empty L2)
- [x] Add `--manifest-jsonl` / `--min-pages-per-bucket` per-bucket census check to `audit_conformance_guardian.py`
- [x] Wire `test_shared_crop_parity.mjs` into `.github/workflows/wasm-target.yml` after `omr_engine.wasm` build

## Hard Constraints
- `examples/urtext-studio-wasm/web/urtext_engine.wasm` MUST stay untouched at `5,549` bytes
- Two-zone WASM bump arena (`PersistentZone` + 64-byte `0xDEADBEEF` canary + `TransientFrameZone`)
- Pickup measure `0`, first full measure `1`
- Zero force-push, zero PAT leakage, zero silent fallbacks
