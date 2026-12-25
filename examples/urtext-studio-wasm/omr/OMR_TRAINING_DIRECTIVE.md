# Urtext Studio OMR Directive: Fully Automatic Tiered Recognition & Training Plan

**Status:** Active (`feat/wasm-target`, locked at `9924ef0a3` / OMR v13, 39/39 tests passing)  
**Owner:** Daniel White (`1337farm/rattle`)  
**Updated:** 2026-12-24

## 1. Core Architectural Mandate

1. **No human-in-the-loop tier** unless strictly unavoidable. Every ambiguity resolves through an automatic cascade:
   - **Tier 1 (Deterministic CV):** Fast, auditable OpenCV geometry (`detect_staves`, `filter_system_barlines`, `_remove_ledger_lines`, `_detect_and_mask_slurs`, `_detect_beam_boxes`, `_detect_local_accidental`, `apply_measure_accidentals`). Zero hallucinations, millisecond runtime.
   - **Tier 2a (Tiny ONNX Glyph Classifier, ~0.5–3 MB client-side WASM):** Escalates only low-confidence note/dynamic/accidental crops and rare symbols (`##`, `bb`, unusual C-clefs, ambiguous digits).
   - **Tier 2b (Optional Measure-Level SLM/VLM, LoRA fine-tuned):** Runs only on dense/corrupted measures flagged `suggested_tier == "tier2b_measure_vlm"` (meter-sum mismatch, cross-staff beams, colliding voices, heavy handwriting).
2. **Relational Anchors Only:** Scanned coordinates never leak into `.urtext` DSL. Every symbol attaches to `(staff_index, measure_index, note_index_in_measure)`; Urtext Studio's engraver (`07_engraver.js`) computes optical placement.
3. **No Font Lock-In:** Urtext Studio renders custom SVG vector paths (`web/src/js/05_glyphs.js`). Never train on a single font (e.g., Bravura alone).

## 2. Data Sources & License Hygiene

| Role | Source | Why | License Filter |
| --- | --- | --- | --- |
| Tier-2a supervised | **DeepScoresV2** | 255k pages, 151M instances, 135 classes, dense subset | Verify Zenodo commercial clause |
| Tier-2a in-domain | **Urtext `05_glyphs.js` + Mutopia PD** | Exact target SVG paths + `.ly`/PDF/MIDI ground truth (2,124+ pieces) | **PD / CC0 only** for distributed weights (CC BY-SA = eval only) |
| Tier-2b supervised | **OpenScore** + **PDMX** | Real engraved MusicXML/PDF pairs + lyrics (upsample >5-track scores) | **CC0** (OpenScore) / **CC-BY** (PDMX) |
| Warm-up curriculum | **Camera-PrIMuS** | 87k warped single-staff incipits | Single-staff only |
| Handwriting | **MUSCIMA++** | 91k symbols + relational graph | **CC-BY-NC-SA 4.0** (blocks commercial distributed weights) |
| Hard OOD eval + SSL | **IMSLP** (`BENCHMARK_SETS.md`) | Historical plates, copperplate wobble, bleed-through, autographs, paired scan vs. 2-pt filter | Per-file PD across US (<=1930) & EU (author d. <=1955); respect `robots.txt` (`Crawl-delay: 2`; do not automate `/wiki/Special:ImagefromIndex`) |

## 3. Agent-Assisted Bootstrapping Loop (Closing Gaps Without Manual Labeling)

When existing hand-labeled datasets are thin on a specific style or rare symbol (e.g., archaic C-clefs, `##`/`bb`, `n#`/`nb`, curly dynamics, old plate engravings):

1. **Fetch & crop:** Pull public-domain pages across eras (1700s copperplate → 19th-c. Breitkopf/Peters → modern LilyPond/MuseScore → phone photos) and extract candidate glyph/measure crops via Tier-1 CV.
2. **Multi-agent labeling + rationale capture:** Run Vision-LLM / specialist agents on uncertain crops to emit **both** `{label, confidence}` **and** `{visual_cues}` (e.g., *"two side-by-side stems with enclosed lower loops"*, *"compact saltire cross with thickened corner serifs and no vertical stems"*). Require multi-pass agreement before accepting a pseudo-label.
3. **Rule distillation back into Tier 1:** Audit high-agreement `visual_cues` and convert repeatable geometric invariants straight into deterministic OpenCV rules (zero runtime ML cost).
4. **Corpus growth for Tier 2a:** Feed consensus-labeled crops (tagged by era, style, and degradation) into the Tier-2a training split.

## 4. Required Hard Degradation / Tag Taxonomy & Target Counts

Every training crop and measure strip should be tagged with its exact degradation profile so we can measure recall per failure mode:

| Tag | Description | Target Share |
| --- | --- | --- |
| `clean` | Crisp vector/high-DPI engraved crop | 20% |
| `cutoff` | Edge truncation (10–35% clipped horizontally or vertically) | 10% |
| `blurry` | Gaussian / motion / phone-defocus blur | 12% |
| `overlapping` | Colliding slurs, stems, beams, adjacent noteheads, lyrics, or barlines | 15% |
| `staff_cut` | Broken gaps / horizontal erasure bands left by staff-line removal | 12% |
| `skew_warp` | ±8° rotation, mild perspective tilt, sinusoidal page curl | 10% |
| `lighting_bleed` | Uneven phone shadow gradients, foxing tint, reverse-page bleed-through | 10% |
| `ink_spread_fade` | Morphological dilation (ink bleed) vs. erosion (2-pt filter dropout) | 7% |
| `low_res_jpeg` | Downscale + JPEG compression ringing | 4% |

## 5. Dataset Sizing & Local Training Feasibility

| Tier | Architecture | Dataset Size Needed | Where to Train | Time Estimate |
| --- | --- | --- | --- | --- |
| **Tier 2a** (glyph/crop CNN → ONNX) | ~20–40 classes (clefs, `#/b/n/##/bb`, dynamics, rests, flags, digits, `C`, `C/`), ~0.5–3 MB quantized | **500–2,000 crops/class** (**15k–60k crops total**) across clean + all 8 degradation tags | **Local CPU or single consumer GPU** (or sandbox CPU for compact CNN prototype) | 5–30 min on consumer GPU; ~15–45 min on CPU for small CNN |
| **Tier 2b** (measure-level VLM/SLM) | Pretrained small VLM/SLM (500M–2B), **LoRA fine-tuned** on 1 CV-cropped measure → `.urtext` DSL | **50k–250k paired measure crops** from OpenScore + PDMX + Mutopia PD + degradations | Dedicated GPU (RTX 4090 / A100 / H100 class); **not** practical from scratch on CPU | Hours to days depending on GPU and LoRA rank |

## 6. Immediate Next Execution Steps

1. Write `omr/export_crops.py` to harvest labeled & triage-flagged glyph crops (clefs, accidentals, dynamics, time-sig digits, noteheads) with automatic degradation tags (`clean`, `cutoff`, `blurry`, `overlapping`, `staff_cut`, `skew_warp`, `lighting_bleed`, `ink_spread_fade`, `low_res_jpeg`).
2. Add a small synthetic/real **Tier-2a training script** (`omr/train_tier2a_onnx.py`) outputting a quantized ONNX model wired into `triage_uncertain_elements` as an automatic second opinion.
3. Run the agent-assisted rationale-capture loop on IMSLP/Mutopia hard crops and promote any repeatable geometric insight back into Tier-1 CV.
