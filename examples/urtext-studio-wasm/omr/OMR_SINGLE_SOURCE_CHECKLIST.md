# Urtext Studio OMR — Single-Source-of-Truth (Rattle/Rust) Migration Checklist

Goal: Eliminate all train/serve skew between training slice generation (`generate_hierarchical_omr_tree.py`) and browser/Node page inference (`omr_page_to_urtext.mjs`) by routing every pixel-to-tensor and layout stage through one shared `#![no_std]` Rattle/Rust (`omr-wasm`) implementation.

External tools permitted only where unavoidable: Verovio / LilyPond / WeasyPrint / PDFium (engraving & PDF rasterization) and PyTorch/MPS (GPU backpropagation & `.safetensors` export).

## Missing Items Added After Initial List
- [x] `omr_crop_cli.mjs` zero-dependency Node/WASM batch bridge so Python can invoke compiled `omr_engine.wasm` without `wasmtime`
- [x] `detect_polarity_inverted_u8`, `detect_active_page_bounds_u8`, `suppress_fold_creases_u8` ported into `omr-wasm/src/stage0.rs` + C-ABI exports + unit tests
- [x] `flatten_illumination_gray_u8`, `rotate_gray_bilinear_u8`, `detect_page_gutter_u8`, `detect_tear_offset_u8`, `detect_page_damage_strips_u8` ported into `omr-wasm/src/stage0_full.rs` + C-ABI exports + unit tests
- [x] `apply_training_crop_augmentation` separated cleanly from raw crop extraction in `generate_hierarchical_omr_tree.py`

## Phase 0 — Audit & Baseline
- [x] Inventory existing `omr-wasm/src/` Rust kernels and `examples/urtext-studio-wasm/src/*.rt` Rattle cores
- [x] Diff Python `_crop_64x48x2` vs JS `extractCrop64x48x2` vs `omr-wasm` `l1_tile_extract_u8`
- [x] Map `stage0.rs` & `omr_stage0_core.rt` against JS `prepareScorePageRgba`, `detectStavesFromGray`, `extractStaffSymbolWindows`, `inferScoreHeaderFromDetections`

## Phase 1 — Shared `extract_crop_64x48x2_u8` Kernel (Zero Train/Serve Skew for L2)
- [x] Implement `#![no_std]` `extract_crop_64x48x2_u8` (plus `floor_f32_i32`) in `examples/urtext-studio-wasm/omr-wasm/src/kernels.rs`
- [x] Export `omr_extract_crop_64x48x2_u8` C/WASM ABI from `examples/urtext-studio-wasm/omr-wasm/src/lib.rs` with zero heap allocation and bounds/overlap checks
- [x] Add host Rust unit tests (`40/40` passing with `-D warnings`)
- [x] Compile `omr_engine.wasm` (`wasm32-unknown-unknown +simd128`, `95,889` B; `urtext_engine.wasm` untouched at `5,549` B)
- [x] Add bit-exact cross-runtime parity test (`test_shared_crop_parity.mjs` — `2/2` bit-exact, `0` differing bytes)
- [x] Wire `omr_page_to_urtext.mjs` runtime caller via `createWasmCropExtractor(wasmExports)`
- [x] Wire `generate_hierarchical_omr_tree.py` via `extract_crops_via_wasm_batch` calling `omr_crop_cli.mjs` -> compiled `omr_engine.wasm`

## Phase 2 — Shared Stage-0 / Geometry & Preprocessing Kernels (`stage0.rs` & `stage0_full.rs`)
- [x] Port `detect_polarity_inverted_u8`, `detect_active_page_bounds_u8`, `suppress_fold_creases_u8` into `omr-wasm/src/stage0.rs` with C-ABI exports & host unit tests
- [x] Port `flatten_illumination_gray_u8`, `flatten_opponent_color_rgba_u8`, `compensate_yellow_tape_rgba_u8`, `suppress_colored_annotations_rgba_u8`, `rotate_gray_bilinear_u8`, `detect_page_quad_corners_u8`, `rectify_perspective_quad_u8`, `estimate_anisotropic_stretch_f32`, `detect_page_gutter_u8`, `detect_tear_offset_u8`, `detect_page_damage_strips_u8` into `omr-wasm/src/stage0_full.rs` with C-ABI exports & host unit tests
- [x] Port `detect_staves_from_gray_u8` into `omr-wasm/src/stage0_full.rs` with C-ABI export & host unit test
- [x] Port `infer_header_sig_from_detections` (time signature + key fifths) into `omr-wasm/src/stage0_full.rs` with C-ABI export & host unit test
- [x] Verify all 17 new/canonical WASM exports instantiate cleanly in `omr_engine.wasm` (`17/17 present`)

## Phase 3 — Post-Render Proof-Carrying Dataset Gate
- [x] Add Stage-B post-render contract check `validate_rendered_page_contract` inside `_build_page_payload`
- [x] Add `--manifest-jsonl` / `--min-pages-per-bucket` per-bucket census check to `audit_conformance_guardian.py`
- [x] Wire `test_shared_crop_parity.mjs` into `.github/workflows/wasm-target.yml` after `omr_engine.wasm` build

## Hard Constraints
- `examples/urtext-studio-wasm/web/urtext_engine.wasm` MUST stay untouched at `5,549` bytes
- Two-zone WASM bump arena (`PersistentZone` + 64-byte `0xDEADBEEF` canary + `TransientFrameZone`)
- Pickup measure `0`, first full measure `1`
- Zero force-push, zero PAT leakage, zero silent fallbacks

## Phase 4 — End-to-End Arena Canary, Bridge Wiring & CI Gate
- [x] Eliminate hardcoded `base = 16384` in `createWasmCropExtractor` (`omr_page_to_urtext.mjs`) and `omr_crop_cli.mjs` in favor of dynamic `__heap_base` / `transientBasePtr`
- [x] Reserve 64-byte `0xDEADBEEF` canary redzone between `PersistentZone` and `TransientFrameZone` in `omr_tree_v2_runner.mjs` and expose `wasmExports`, `transientBasePtr`, and `verifyCanary()`
- [x] Add `createWasmStage0Bridge(wasmExports, basePtrOverride)` wrapping all 16 Stage-0 / header exports in `omr_page_to_urtext.mjs` and surface `cropEngine` + `canaryOk` in `decodeSinglePageToUrtext`
- [x] Surface `cropEngine` and `canary=0xDEADBEEF (OK)` telemetry in `14_omr_import.js` and rebuild `web/index.html` (`981,278` B, 19 files)
- [x] Add `test_shared_stage0_wasm_e2e.mjs` verifying all `17/17` shared WASM exports live with intact `0xDEADBEEF` canary (`STAGE0_WASM_E2E_OK`)
- [x] Wire optional `use_wasm_crop` / `OMR_USE_WASM_CROP=1` directly into `extract_l2_leaf_crops` in `generate_hierarchical_omr_tree.py` (`PYTHON_USE_WASM_CROP_OK`)
- [x] Wire `test_shared_stage0_wasm_e2e.mjs` into `.github/workflows/wasm-target.yml` (`yaml.safe_load` PASS)

## Phase 5 — Wave 2 Python→Rust/WASM Shared Kernel Migration (`21/21` exports)
- [x] Port `compute_page_levels_u8` (`p75` paper white, `p01` ink black, `span`) into `omr-wasm/src/stage0_full.rs` + C-ABI export `omr_stage0_compute_page_levels_u8`
- [x] Port `build_l0_grid_mask_u8` (`44×32` 3-class L0 routing mask rasterizer) into `omr-wasm/src/stage0_full.rs` + C-ABI export `omr_build_l0_grid_mask_u8`
- [x] Port `letterbox_resize_u8` (aspect-preserving bilinear L1 `64×64` text/lyric tile resize) into `omr-wasm/src/stage0_full.rs` + C-ABI export `omr_letterbox_resize_u8`
- [x] Port `rectify_staff_curvature_gray_u8` (`GEOM-005` 3-band ink-centroid curvature deskew) into `omr-wasm/src/stage0_full.rs` + C-ABI export `omr_stage0_rectify_staff_curvature_u8`
- [x] Wire all 4 into `createWasmStage0Bridge` (`omr_page_to_urtext.mjs`) and verify `21/21` shared WASM exports live in `test_shared_stage0_wasm_e2e.mjs` (`STAGE0_WASM_E2E_OK`)

## Phase 6 — Wave 3 Final Portable Kernels (`24/24` exports)
- [x] Auto-generate `#![no_std]` `omr-wasm/src/text_vocab.rs` verbatim from `SCORE_TEXT_VOCAB_192` & `_SPECIAL_TEXT_TOKENS` + export `omr_encode_score_text_tokens` (`TEXT_VOCAB_PARITY_OK: 9/9 bit-exact`)
- [x] Port `estimate_skew_angle_deg_f32` (horizontal projection variance maximizer with `#![no_std]` Taylor sin/cos) into `omr-wasm/src/stage0_full.rs` + export `omr_stage0_estimate_skew_deg`
- [x] Port zero-alloc `extract_l1_tile_from_box_u8` (direct bbox crop + aspect-preserving bilinear letterbox) into `omr-wasm/src/stage0_full.rs` + export `omr_extract_l1_tile_from_box_u8`
- [x] Wire all 3 into `createWasmStage0Bridge` (`omr_page_to_urtext.mjs`) and verify `24/24` shared WASM exports live in `test_shared_stage0_wasm_e2e.mjs` (`STAGE0_WASM_E2E_OK`)

## External-Tool Boundary (Not Portable to `#![no_std]` Rust/WASM)
- PyTorch/MPS GPU training & `.safetensors` serialization (`train_*.py`, `omr_tree_v2_model.py`, `tier2a_model.py`)
- External engraving & PDF rasterization subprocesses (Verovio, LilyPond, MuseScore, WeasyPrint/PDFium)
