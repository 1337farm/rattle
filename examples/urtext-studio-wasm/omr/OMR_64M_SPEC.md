# Urtext Studio OMR-64M: Audited Layer, Tensor & WASM Execution Spec

**Artifact:** `urtext-omr-64m-int8`  
**Status:** Audited & Approved Architecture Spec (`feat/wasm-target`)  
**Updated:** 2026-12-25 (post-audit arithmetic & edge-case fixes)

## 1. Executive Summary & System Invariants

- **Total parameters:** `62,847,168` (`61,996,800` static INT8 weights + `850,368` FP32 norms/biases/queries/stem/LayerScale + `189,072` FP32 per-channel quantization scales).
- **Serialized footprint:** `63,809,888` bytes (`63.81 MB` decimal / `60.85 MiB` binary, `< 64.00 MB` hard cap):
  - **Shard A (`urtext_omr_trunk_v14.safetensors` — `53.84 MB`):** Modules 1–3 (single-pass full-system vision trunk, 2D axial-window RoPE transformer, 4-voice notation + score-text OCR heads).
  - **Shard B (`urtext_omr_zoom_v14.safetensors` — `9.97 MB`):** Module 4 (high-entropy local cross-attention refiner invoked strictly on flagged intervals).
- **Hard invariants enforced:**
  - Zero `requestAnimationFrame` loops & zero JS ML runtimes: pure Rust (`wasm32-unknown-unknown +simd128`) execution inside `1337farm/rattle` (`< 380 KB` binary overhead, replacing `12+ MB` of `onnxruntime-web`).
  - **Zero human-in-the-loop tier:** deterministic Rust multi-voice WFST + Zoom Refiner resolves ambiguities autonomously.
  - **Pure relational `.urtext` anchors:** `(staff_index, measure_index, voice_index, note_index_in_measure)`; zero pixel coordinates emitted.
  - **100% SIMD128 lane alignment:** every hidden dimension (`96, 144, 192, 384, 512, 1024, 1536, 2048`) is an exact multiple of 16 bytes.

## 2. Module Rollup (Audited & Verified)

| Module | Shard | Total Params | INT8 Weights | FP32 + Scales | Serialized Size |
| --- | --- | --- | --- | --- | --- |
| **1. Anisotropic ConvNeXt Trunk** (16× vert, 4× horiz) | A | `13,350,112` | `13,308,512` | `67,840` | `13.580 MB` |
| **2. 10× 2D Axial-Window RoPE Transformer** (`d=512, h=8`) | A | `31,523,840` | `31,457,280` | `112,640` | `31.908 MB` |
| **3. Factorized 4-Voice Notation + Score-Text Heads** | A | `8,215,632` | `8,189,952` | `39,840` | `8.349 MB` |
| **4. High-Entropy Zoom Cross-Attention Refiner** (32 queries) | B | `9,757,584` | `9,713,664` | `64,800` | `9.973 MB` |
| **Total (`urtext-omr-64m-int8`)** | **A + B** | **`62,847,168`** | **`61,996,800`** | **`285,120`** | **`63.810 MB`** |

### Key Module Design Choices
- **Module 1 (ConvNeXt Trunk):** Anisotropic `(2, 1)` downsampling at Stages `1→2` and `3→4` compresses vertical height `16×` (`128 px → 8` pitch-zone rows/staff) while preserving horizontal resolution at `4×` (`4 px/column`). Input Stem (`3→96`, `1,440` params) stays FP32 to preserve sub-pixel `signed_staff_dist` geometry.
- **Module 2 (Axial-Window RoPE):** `32` dims vertical y-RoPE + `32` dims horizontal x-RoPE; 2-matrix GELU FFN (`512→2048→512`). Odd layers (`L1,3,5,7,9`): vertical-local `[8S × 32]` windows (cross-staff beams & chords). Even layers (`L2,4,6,8`): shifted horizontal `[1 × 128]` windows (key/accidental/tie propagation). `L10`: full-width `[1 × T]` closure (clef/8va/volta spans).
- **Module 3 (Heads):** 4 simultaneous voices (`144`-dim SIMD-aligned factorized schema: `[0..51]` pitch, `[52..69]` head/clef/barline, `[70..85]` duration/beam/dot/tuplet, `[86..97]` accidental/stem, `[98..125]` chord intervals/articulations/ornaments, `[126..143]` spanning anchors) + 2 score-text CTC streams (`192` vocab incl. `<ppp>..<rfz>` ligatures).
- **Module 4 (Zoom Refiner):** Crops `Tap_S2` (`[1, 192, 32, 64]`) + `Tap_S3` (`[1, 384, 16, 32]`) → `M_zoom [1, 2560, 384]`, runs 4-layer cross-attention micro-decoder with 32 learned FP32 queries → `[1, 32, 144]`.

## 3. Audited WASM Arena & Edge-Case Fixes (Mandatory Before Rust Implementation)

1. **Corrected Ping-Pong Arena Math (with Width Tiling):**
   - Previous draft miscounted `2 × [1, 512, 64, 1024]` as `33.55 MB` (`33.55 MB` is **1** INT8 buffer; `2×` INT8 is **`67.11 MB`**, `2×` FP16 is **`134.22 MB`**, and untiled Stage 2 `pw1` `[1, 768, 64, 1024]` is **`50.33 MB`** INT8).
   - **Mandatory fix:** Tile ConvNeXt `pw1`/`pw2` along width `W` in `128`-column strips (with `3`-column halo for `7×7` depthwise) so peak ping-pong scratch drops to **`<= 16 MB`**, keeping total peak WASM linear RAM **well under `140 MB`** (safe on iOS Safari & mobile).
2. **`S > 2` Quartet / Orchestral Band Split:**
   - Everything is sized around `S = 2` (`H = 256`). For `S = 4` (`H = 512`), odd-layer attention `[32 × 32] = 1,024` tokens is `4×` cost and `Tap_S2`/`Tap_S3` doubles.
   - **Mandatory fix:** Cap native system pass at `S <= 4`, and split larger orchestral pages (`S > 4`) into overlapping `2–4` staff bands joined via cross-staff barline consensus.
3. **Module 4 Zoom Crop-Boundary Guard:**
   - Splicing `[t - 16 .. t + 16]` directly can double-emit noteheads sitting on the crop boundary.
   - **Mandatory fix:** Crop `32` columns for context, **accept spliced Zoom events strictly inside the inner core `[t - 12 .. t + 12]`**.
4. **Tuplet-Exact WFST Tick Resolution:**
   - Integer `1/64`-note ticks cannot represent triplets (`3:2`), quintuplets (`5:4`), or septuplets (`7:4`) exactly.
   - **Mandatory fix:** Use **`LCM(64, 3, 5, 7) = 6,720` ticks per whole note** (fits cleanly in `u16`) or rational `(num, den)` fractions inside the constrained Viterbi beam (`beam = 8`, `tau = 2.4 nats`, `anacrusis_exempt = true`).
5. **Voice-Crossing Hysteresis:**
   - Canonical vertical centroid voice ordering (Epoch 5+) breaks momentarily during Bach/piano voice crossings.
   - **Mandatory fix:** Allow a small voice-swap transition penalty in the WFST across barlines and slurs.

## 4. Training Pipeline & Commercial-Clean Data

- **Dataset (~65k works → 1.2M strips):** OpenScore (CC0 1.0), Mutopia (strictly PD/CC0), Urtext `05_glyphs.js`, and 3-gate sanitized PDMX (CC BY 4.0, `no_license_conflict == True`, composer `death_year <= 1955` & `pub_year <= 1930`, arrangement/OST blocklist). Split strictly by `(composer_id, work_id)`.
- **Styles & augmentations:** 6 stylesheets (`05_glyphs.js`, Bravura, Petaluma, Leland, Gonville, Emmentaler) + 3D cylindrical spine warp, reverse-page bleed-through (4–10% opacity), phone flash falloff, `Q=30..75` JPEG artifacts.
- **Schedule (30 epochs, ~200 H100-hrs ≈ `$520–$680`):**
  - Epochs `1–22`: bf16 trunk + heads (Hungarian voice matching Epochs `1–4`, canonical vertical ordering `5+`).
  - Epochs `23–28`: freeze Stem + Stage 1; train Module 4 Zoom Refiner on 6 hard RoIs/strip.
  - Epochs `29–30`: static INT8 QAT → export `urtext_omr_trunk_v14.safetensors` (`53.84 MB`) + `urtext_omr_zoom_v14.safetensors` (`9.97 MB`).
