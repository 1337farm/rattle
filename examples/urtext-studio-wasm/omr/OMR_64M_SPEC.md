# Urtext Studio OMR-64M: Audited Layer, Tensor & WASM Execution Spec

**Artifact:** `urtext-omr-64m-int8`  
**Status:** Dueling-Agent Audited Reference Spec (`feat/wasm-target`)  
**Updated:** 2026-12-25 (reconciled Agent A schema/WFST audit + Agent B WASM/memory/compute audit)

## 1. Executive Summary & System Invariants

- **Total parameters (table-verified):** `62,847,168` (`62,669,408` static INT8 weights + `177,760` FP32 norms/biases/queries/stem/LayerScale + `107,360` FP32 per-channel quantization scales; `285,120` FP32+scale entries total).
  - *Audit fix (Agent B):* Prior draft line 9 printed stale counts (`61,996,800` INT8 + `850,368` FP32 + `189,072` scales = `66.15 MB`, exceeding the `64 MB` cap by `2.34 MB`). All counts now match Section 2's verified sum exactly.
- **Serialized footprint:** `63,809,888` bytes (`63.810 MB` decimal / `60.85 MiB` binary, `< 64.00 MB` hard cap, leaving `190,112` B for `.safetensors` JSON headers + 64-byte alignment):
  - **Shard A (`urtext_omr_trunk_v14.safetensors` — `53.837 MB`):** Modules 1–3 (single-pass full-system vision trunk, 2D axial-window RoPE transformer, 4-voice notation + score-text OCR heads).
  - **Shard B (`urtext_omr_zoom_v14.safetensors` — `9.973 MB`):** Module 4 (high-entropy local cross-attention refiner invoked strictly on flagged intervals).
- **Hard invariants enforced:**
  - Zero `requestAnimationFrame` loops & zero JS ML runtimes: pure Rust (`wasm32-unknown-unknown +simd128`) execution, isolated in a **separate `omr-wasm` crate** (`urtext_engine.wasm` remains untouched at `5,549` bytes, `max = 8` shared pages / `512 KiB`).
  - **Zero human-in-the-loop tier:** deterministic multi-voice WFST + Zoom Refiner resolves ambiguities autonomously.
  - **Pure relational `.urtext` anchors:** `(staff_index, measure_index, voice_index, note_index_in_measure)`; zero pixel coordinates emitted.
  - **100% SIMD128 lane alignment:** every hidden dimension (`96, 144, 192, 384, 512, 1024, 1536, 2048`) is an exact multiple of `16` bytes.
  - **Step-gated rollout:** per `OMR_TRAINING_DIRECTIVE.md`, validate the 1–5 MB Tier-2a INT8 glyph classifier and measure real browser `wasm32-simd128` GMAC/s before committing ~200 H100-hrs to the 64M trunk.

## 2. Module Rollup (Audited & Verified)

| Module | Shard | Total Params | INT8 Weights | FP32 + Scales | Serialized Size |
| --- | --- | --- | --- | --- | --- |
| **1. Anisotropic ConvNeXt Trunk** `(3,3,6,2)` | A | `13,350,112` | `13,308,512` | `67,840` | `13.580 MB` |
| **2. 10× 2D Axial-Window RoPE Transformer** (`d=512, h=8`) | A | `31,523,840` | `31,457,280` | `112,640` | `31.908 MB` |
| **3. Factorized 4-Voice Notation + Score-Text Heads** | A | `8,215,632` | `8,189,952` | `39,840` | `8.349 MB` |
| **4. High-Entropy Zoom Cross-Attention Refiner** (32 queries) | B | `9,757,584` | `9,713,664` | `64,800` | `9.973 MB` |
| **Total (`urtext-omr-64m-int8`)** | **A + B** | **`62,847,168`** | **`62,669,408`** | **`285,120`** | **`63.810 MB`** |

*Note on Module 2 LayerScale:* The `112,640` FP32+scale count equals `10 × (13d FP32 + 9d scales)`. Adding LayerScale (`2 × 512 × 10 = 10,240` FP32 params) would add `+40,960 B` (`31.949 MB`).

### Compute Cost Reality Check (Agent B)
- **Modules 1–3 (`S = 2, H = 256, W = 2048`):** **`~535.21 GMACs` (`~1.07 TFLOPs`)** (`M1 = 243.26G`, `M2 = 287.76G`, `M3 = 4.19–8.39G`).
- **Modules 1–3 (`S = 4, H = 512, W = 2048`):** **`~1,109.18 GMACs` (`~2.22 TFLOPs`)**.
- Single-core `wasm32-simd128` (`5–40 GMAC/s` sustained) requires **`13–107 s/system`** for `S = 2` (sub-second `~210 ms/system` is physically impossible on single-core WASM SIMD). Any future browser real-time trunk must target **`<= 3–15 GMACs`** or run asynchronously in Web Workers / server-side GPU.

## 3. Audited WASM Arena, Band-Split & Zoom Splice Rules

1. **Tiled ConvNeXt Ping-Pong Arena (`omr64m_spec.py` enforced):**
   - `S = 2` (`H = 256, W = 2048`): `128`-column strip + `3`-column halo (`eff_w = 134`) → **`9.58 MB` all-INT8** (`<= 16 MB` target). `pw1` must stay INT8 (FP32 jumps to `28.46 MB`).
   - `S = 4` (`H = 512, W = 2048`): `128`-column strip reaches **`19.17 MB` INT8** (breaks `16 MB`). **Mandatory fix:** shrink strip width to **`<= 96` columns** (`14.45 MB <= 16 MB`, or `64` cols = `9.6 MB` for extra headroom) for `S = 4`, or split orchestral pages into overlapping `S = 2` bands.
2. **`S > 4` Orchestral Band Split:**
   - Cap native pass at `S <= 4`; split larger scores into overlapping `2–4` staff bands joined via cross-staff barline consensus.
3. **Module 4 Zoom Crop-Boundary Guard:**
   - Crop `32` columns (`[t - 16 .. t + 16]`) for context; **strictly accept refined events inside the inner core `[t - 12 .. t + 12]`** and deduplicate boundary noteheads.

## 4. Audited 144-Dim Schema, `03_parser.js` Alignment & WFST Ticks (Agent A)

- **144-dim factorized slices (`52 + 18 + 16 + 12 + 28 + 18 = 144`, all indexed in `omr64m_spec.py`):**
  - `[0..51]` Pitch (diatonic/MIDI contour + rest + blank)
  - `[52..69]` Notehead / clef / barline (note: `diamond`/`xhead`/`slash`/`tri`/`sq` emit as `!diamond`/`!xhead`/`!rslash`/`!tri`/`!sq` in `03_parser.js`)
  - `[70..85]` Duration / beam / dot / tuplet (`breve` emits as `'0'`, never `'b'`; emit `dotCount` `0/1/2` rather than `dotted`)
  - `[86..97]` Accidental / stem (`#`, `b`, `n`, `##`/`x`, `bb`)
  - `[98..125]` Chord intervals + canonical articulations/ornaments (`03_parser.js` supports `30` canonical tokens)
  - `[126..143]` Spanning anchors (tie, slur, hairpin, ottava, pedal, trill-span, volta)
- **Score-text CTC (`192` vocab):** includes CTC blank at `0`, ASCII/Latin/punctuation, dynamic ligatures `<ppp>..<rfz>`, and tempo/expression tokens. Note: `omr_pipeline.py` should expand beyond `{ppp..fff}` to match `03_parser.js` dynamic acceptance (`sf`, `sfz`, `fp`, `rfz`, etc.).
- **Exact WFST Tick Resolution (`LCM(256, 3, 5, 7) = 26,880` ticks/whole, `u32` accumulators):**
  - *Audit fix (Agent A):* `6,720` (`LCM(64, 3, 5, 7)`) is **not** integer-exact for `32..` (`367.5`), `64.` (`157.5`), `64..` (`183.75`), `128*`, or `9:8` tuplets, and `u16` (`65,535`) overflows on even **1** double-dotted breve (`94,080` at `26,880`; `282,240` for 3 double-dotted breves — `70,560` was the legacy `6,720`-tick figure).
  - Default **`TICKS_PER_WHOLE = 26,880`** (`u32` accumulators) keeps all durations down to `128th`, `32..`, `64.`, `64..`, and `3:2`/`5:4`/`6:4`/`7:4` tuplets **100% integer-exact**, with `Fraction` fallback for rare `9:8`/`11:8` tuplets.
- **WFST decoding (`omr/omr64m_wfst.py`):** constrained Viterbi (`beam = 8`, `tau = 2.4 nats`, `anacrusis_exempt = True`), voice-crossing hysteresis penalty across barlines/slurs, in-measure accidental state reset at barlines, and unmetered cadenza fallback.
