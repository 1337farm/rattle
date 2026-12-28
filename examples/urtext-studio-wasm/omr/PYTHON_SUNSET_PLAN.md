# Urtext Studio OMR — Python Sunset Directive & Inventory

**Directive**: Sunset Python across Urtext Studio OMR. All new pixel, preprocessing, tensor-slicing, text-encoding, WFST, layout, and audit logic MUST be written in `#![no_std]` Rust/Rattle (`omr-wasm` / Rust CLI) — zero new Python modules.

**Current Python Footprint**: `35` files, `19,384` lines in `examples/urtext-studio-wasm/omr/`.

## Already Ported & Verified in `omr-wasm` (`24/24` live WASM exports, `42/42` Rust host tests)
- `omr_extract_crop_64x48x2_u8` (bit-exact vs JS, `0` differing bytes)
- `omr_encode_score_text_tokens` (`SCORE_TEXT_VOCAB_192`, `9/9` bit-exact vs Python)
- `omr_build_l0_grid_mask_u8` (`44×32` 3-class L0 routing mask)
- `omr_extract_l1_tile_from_box_u8` & `omr_letterbox_resize_u8` (L1 `64×64` text/lyric tiles)
- `omr_stage0_compute_page_levels_u8`, `omr_stage0_estimate_skew_deg`, `omr_stage0_rectify_staff_curvature_u8`
- Full Stage-0 preprocessing & geometry suite (`detect_polarity_inverted`, `detect_active_page_bounds`, `suppress_fold_creases`, `flatten_illumination`, `flatten_opponent_color_rgba`, `compensate_yellow_tape_rgba`, `suppress_colored_annotations_rgba`, `rotate_gray_bilinear`, `detect_page_quad_corners`, `rectify_perspective_quad`, `detect_page_gutter`, `detect_tear_offset`, `detect_page_damage_strips`, `estimate_anisotropic_stretch`, `detect_staves_from_gray`, `infer_header_sig`)

## Remaining Python Files & Sunset Target

| File | Lines | Category | Sunset Target |
| --- | ---: | --- | --- |
| `audit_conformance_guardian.py` | 351 | Tooling / Audit (portable to pure Rust binary) | Rust CLI (`omr-tools`) |
| `build_holdout_spotcheck.py` | 217 | Tooling / Audit (portable to pure Rust binary) | Rust CLI (`omr-tools`) |
| `export_tier2a_crops.py` | 309 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `fetch_openscore_cc0.py` | 277 | Asset Fetcher (portable to Rust/curl script) | Shell / Rust CLI |
| `fetch_smufl_ofl_fonts.py` | 371 | Asset Fetcher (portable to Rust/curl script) | Shell / Rust CLI |
| `generate_abc_omr_tree.py` | 336 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `generate_conformance_datasets.py` | 2019 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `generate_hierarchical_omr_tree.py` | 2022 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `generate_lilypond_omr_tree.py` | 418 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `generate_musescore_omr_tree.py` | 262 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `generate_urtext_glyph_crops.py` | 382 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `generate_vexflow_omr_tree.py` | 161 | Dataset Orchestration (port driver to Rust CLI; keep Verovio/LilyPond subprocesses) | Rust CLI calling `omr_engine.wasm` + engravers |
| `omr64m_bridge.py` | 378 | Core Logic (HIGH PRIORITY — already largely in `omr-wasm`) | `omr-wasm/src/` (sunset `.py` after parity gate) |
| `omr64m_spec.py` | 551 | Core Logic (HIGH PRIORITY — already largely in `omr-wasm`) | `omr-wasm/src/` (sunset `.py` after parity gate) |
| `omr64m_wfst.py` | 471 | Core Logic (HIGH PRIORITY — already largely in `omr-wasm`) | `omr-wasm/src/` (sunset `.py` after parity gate) |
| `omr_mpbd.py` | 505 | Core Logic (HIGH PRIORITY — already largely in `omr-wasm`) | `omr-wasm/src/` (sunset `.py` after parity gate) |
| `omr_tree_v2_model.py` | 809 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `omr_v2_fullpage_runner.py` | 307 | Runner / Misc | Node/WASM runner (`omr_tree_v2_runner.mjs`) |
| `omr_v2_preprocess.py` | 1591 | Core Logic (HIGH PRIORITY — already largely in `omr-wasm`) | `omr-wasm/src/` (sunset `.py` after parity gate) |
| `render_conformance_html.py` | 741 | Tooling / Audit (portable to pure Rust binary) | Rust CLI (`omr-tools`) |
| `test_antt_spec_anticheat.py` | 620 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_export_tier2a_crops.py` | 89 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_generate_conformance_datasets.py` | 300 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_omr64m.py` | 330 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_omr64m_anticheat.py` | 258 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_omr_mpbd.py` | 542 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_omr_v2_tooling.py` | 600 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `test_tier2a_model.py` | 196 | Test suite (port to Rust/Node test harness) | omr-wasm `#[test]` / `node` E2E |
| `tier2a_model.py` | 283 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `train_omr_v2_tree.py` | 1572 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `train_tier2a.py` | 227 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `train_tier2a_mutopia_gpu.py` | 412 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `train_tier2a_streaming_1gb.py` | 478 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `train_tier2a_torch.py` | 681 | GPU Training / Model (external PyTorch/MPS boundary) | Burn/Candle Rust (future) or retain thin MPS trainer |
| `triage_review_queue.py` | 318 | Tooling / Audit (portable to pure Rust binary) | Rust CLI (`omr-tools`) |

## Sunset Progress Log
- **`omr-tools/audit_conformance_guardian.rs`** (zero-dependency Rust, `rustc --edition 2021 -O -D warnings`): replaces Python `--strict-json` and `--manifest-jsonl` census gates (`2/2` unit tests, `894 items | implemented=15 partial=81 gap=798 | rubber_stamped_gap=0 | rubber_stamped_partial=0`).
- **`omr-tools/render_conformance_html.rs`** (zero-dependency Rust, `rustc --edition 2021 -O -D warnings`): schema validator & HTML renderer (`1/1` unit test, `894 items | implemented=15 partial=81 gap=798 | score=6.2%`).
- **`omr-tools/build_holdout_spotcheck.rs`** (zero-dependency Rust, `rustc --edition 2021 -O -D warnings`): offline Canvas holdout spot-check HTML generator with `</script` escaping (`1/1` unit test).
- **`omr-tools/triage_review_queue.rs`** (zero-dependency Rust, `rustc --edition 2021 -O -D warnings`): lowest-confidence diverse selector & offline triage queue HTML generator (`1/1` unit test).
- **`omr-tools/build_and_run.sh` + CI switch (`.github/workflows/wasm-target.yml`)**: replaced Python `audit_conformance_guardian.py --strict-json` and `render_conformance_html.py --check` CI gates with pure Rust `omr-tools` binaries (`5/5` unit tests, `-O -D warnings`).
- **`omr-tools/check_conformance_docs.rs` + CI zero-Python milestone**: replaced final 2 `python3` lines in `.github/workflows/wasm-target.yml` (`generate_conformance_datasets.py --check-docs --check-html` and inline SHA-256 check) with pure Rust `check_conformance_docs` and Node `crypto` (`ZERO_PYTHON_IN_CI_OK`, `6/6` `omr-tools` unit tests `-O -D warnings`).
- **Deleted 3 superseded legacy Python files (`aedede3`, `-1,276 LOC`)**: `render_conformance_html.py`, `build_holdout_spotcheck.py`, `triage_review_queue.py` (down to `32` `.py` files / `18,108` lines).
- **`omr-tools/generate_lilypond_source.rs`** (zero-dependency Rust, `-O -D warnings`): procedural `.ly` generator covering all **9** `STRESS_BUCKETS` (including pickup measure `0` `\partial` and all 3 multi-part topologies: `grand_staff_piano`, `satb_choir_bracket`, `trio_organ_mixed`); `7/7` `omr-tools` unit tests green.
- **`omr-tools/no_new_python_guard.rs`** (zero-dependency Rust, wired into `build_and_run.sh` / CI): hard-fails on any new `.py` outside the frozen 32-file legacy allowlist, any resurrected deleted `.py` (`build_holdout_spotcheck.py`, `render_conformance_html.py`, `triage_review_queue.py`), or any `python` reference in `.github/workflows/wasm-target.yml` (`NO_NEW_PYTHON_GUARD_OK: 32/32 legacy .py remaining | 0 new | 0 resurrected | 0 in CI`; negative tests verified).
- **`omr-tools/no_new_python_guard.rs` tightened to zero-tolerance repo-wide ban (`3429ffe`)**: removed allowlist; walks entire `--root` (skipping `.git`, `target`, `.build`, `node_modules`, `__pycache__`) and scans all `.github/workflows/*.{yml,yaml}` for `python`.
- **`.github/workflows/validate-workflows.yml` cleared of Python**: removed redundant PyYAML `python3` step; Go `actionlint` retained (**0** Python refs in both `wasm-target.yml` and `validate-workflows.yml`).
- **Deleted `omr-wasm/test_diff_py_wasm_anticheat.py`**: `examples/urtext-studio-wasm/omr-wasm/` now has **0** `.py` files.
- **`omr-tools/generate_abc_source.rs`** (zero-dependency Rust, `-O -D warnings`, `1/1` test): procedural ABC generator covering all **9** `STRESS_BUCKETS`.
- **`omr-tools/generate_musicxml_source.rs`** (zero-dependency Rust, `-O -D warnings`, `1/1` test): procedural MusicXML 3.1 generator covering all **9** `STRESS_BUCKETS` (pickup measure `0` implicit, `grand_staff_piano`, `satb_choir_bracket`, `trio_organ_mixed`, 5 C-clefs).
- **`omr-tools/extract_svg_boxes.rs`** (zero-dependency Rust, `-O -D warnings`, `2/2` tests): semantic SVG box extractor covering both VexFlow (`vf-*`) and MuseScore (`Note`, `Clef`, `StaffLines`, `NoteDot`, `Fermata`, etc.) classes.
- **`omr-tools/check_oss_interchange_manifest.rs`** (zero-dependency Rust, `-O -D warnings`, `2/2` tests): strict zero-wildcard validator for `web/oss_interchange_manifest.json`.
- **`omr-tools/verify_omr64m_spec.rs`** (zero-dependency Rust, `-O -D warnings`, `2/2` tests): verifies OMR-64M caps, SIMD128 alignment, `0xDEADBEEF` canary redzone, and Tree-v2 two-zone bump arena (`transient=3819264B/6291456B`, `60.71%`).
- **`web/serve_coi.mjs`** (zero-dependency Node): COOP/COEP/CORP static server + `/healthz` replacing `web/serve_coi.py` static serving.
- **PyTorch Replacement Evaluation**: recommended **Burn (`v0.22+` + CubeCL/wgpu)** as primary zero-Python cross-platform trainer (single Rust model definition for Metal/WebGPU/CPU/WASM, zero train/serve skew) and **`mlx-rs` (Apple MLX)** if prioritizing raw Apple Silicon MacBook unified-memory throughput.
