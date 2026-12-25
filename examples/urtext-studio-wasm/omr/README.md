# Urtext Studio Optical Music Recognition (OMR) v10

Command-line pipeline converting sheet music images (PDF rasterizations, scans, smartphone camera photos, and handwritten drafts) into editable **Urtext Studio DSL**, structured JSON reports, and color-coded visual QA overlays.

## Input Modes

| Mode | Best For | Preprocessing & Heuristics |
| --- | --- | --- |
| `engraved` | Crisp PDF exports, digital scans | Otsu binarization, tight deskew (`±3°`), vertical-run-preserving staff removal |
| `camera` | Smartphone / tablet photos | Morphological shadow normalization, NLM denoising, adaptive Gaussian threshold, deskew (`±8°`) |
| `handwritten` | Pencil / pen drafts, wavy staves | CLAHE contrast boost, gentle gap-closing, wider peak tolerance (`min_ratio = 0.16`, peak `0.24`), explicit low-confidence warnings |

## Usage

```bash
python3 omr_pipeline.py input.png \
  --mode engraved \
  --clef auto \
  --key auto \
  --out score.urtext \
  --json report.json \
  --debug-overlay overlay.png
```

## Outputs

- **`.urtext`**: Ready-to-load Urtext Studio DSL (`title:`, `clef:` or `voices:`/`clefs:`, `time:`, `key:`, `V1:`..`VN:` measures separated by `|`).
- **`.json`**: Stave geometry (`y_lines`, `staff_space`, `barlines_x`), skew angle, grouped `systems`, `per_staff_clefs`, detected `key_sig`/`time_sig`, note/rest detections, per-note confidence (`0.0–1.0`), and review warnings.
- **`overlay.png`**: Visual QA overlay — cyan staff lines, orange barlines, and detected noteheads colored green (`>= 0.75`), amber (`0.50–0.74`), or red (`< 0.50`).

## Scope & Version History

- **v1:** Skew recovery, 5-line staff detection (including short final systems), barline segmentation, filled and hollow notehead detection, diatonic pitch mapping across 9 clefs, optional Tesseract title OCR, and honest confidence scoring.
- **v2:** Augmentation dot detection, beamed 8th/16th rhythm decoding, `--key` / `apply_key_signature` pitch mapping, and improved handwritten 4-staff recall.
- **v3:** Automatic time-signature OCR (Tesseract `--psm 10`), automatic sharp key-signature counting, and quarter-rest recognition.
- **v4:** Automatic clef detection (`--clef auto`: treble/bass/alto with opening-barline skip) and flat (`b`) vs sharp (`#`) key-signature discrimination.
- **v5:** Multi-staff system grouping (`>= 82%` continuous vertical gap coverage), per-staff clef pitch mapping, and multi-voice DSL emission (`voices: N`, `clefs: ...`, `V1:`..`VN:`).
- **v6:** Shared `_find_staff_opening_x` preamble lookup across clef, key-signature, and time-signature detection so bracketed multi-staff full scores with left-margin instrument labels auto-detect `key` and `time`, plus 3× `INTER_CUBIC` upscaling for small time-signature digits.
- **v7:** Multi-zone header OCR (`title`, `subtitle`, `composer`, `part_header` with horizontal gap splitting), tempo marking + BPM OCR (`Allegretto`, `tempo: 108`), left-margin multi-staff part label OCR (`parts: Violin I, Violin II, Violin III, Viola`), and italic dynamic marking OCR (`p`, `pp`, `mp`, `mf`, `f`, `ff`).
- **v8:** Resolution-scaled camera shadow normalization & adaptive thresholding, Alto (C-clef) double-bar recognition (`_find_staff_opening_x` `1.15 sp` + speck-trimmed `below_sp` / `bar_density`), horizontal sharp-leg pairing in `detect_key_signature_auto`, `MORPH_CLOSE` digit retry + multi-staff time-sig voting, perspective-tolerant `group_systems`, repeat/final barline classification (`:|`, `|:`, `||`) in `detect_barlines`/`emit_dsl`, expanded ledger-line notehead ROI (`±3.5 sp`), `SCORE` non-part header filtering, and right-margin/clamped `ocr_dynamics`.
- **v9:** Relational-anchor remediation following dueling-agent audit — `filter_system_barlines` cross-staff consensus filter, left-edge opening system barline cutoff (`<= x_start + 0.35 sp`), orphaned trailing thick-bar absorption after `repeat_end`/`final`, intact `bin_inv` time-signature OCR retry (fixing decapitated `3/4` on camera scores), `ocr_dynamics` confidence gating (`>= 20` via `image_to_data`), `attach_dynamics_to_notes` relational binding `(staff_index, measure_index, note_index_in_measure, anchored_pitch)` with no cross-barline leaking, and `emit_dsl` inline `@mf`/`@p`/`tempotext:`/`:|`/`||` emission with zero pixel coordinates.
- **v10:** Slanted beam kernels (`-18°`, `-9°`, `0°`, `+9°`, `+18°`) in `_detect_beam_boxes`, thin ledger-line suppression (`_remove_ledger_lines`) preserving notehead/stem crossings, and the Tier-1 / Tier-2 triage scaffold (`triage_uncertain_elements`) keying low-confidence notes, low-confidence dynamics, and meter-sum mismatches strictly by relational anchors for targeted `tier2a_glyph` / `tier2b_measure_vlm` escalation. See `BENCHMARK_SETS.md` for the curated Mutopia + IMSLP sets.
- **v11:** Curvature- and stroke-thickness-gated slur/tie arc masking (`_detect_and_mask_slurs`, preserving thick straight/slanted beams) and relational in-measure accidental tracking (`apply_measure_accidentals`, propagating `#`/`b`/natural within each measure and resetting at barlines).
- **v12:** Conservative pixel-level local accidental detector (`_detect_local_accidental` / `annotate_local_accidentals`) recognizing `#`/`b`/natural directly left of noteheads (feeding `apply_measure_accidentals`), plus the batch score benchmark CLI (`omr/benchmark_omr.py`) reporting per-score Tier-1/Tier-2 escalation rates.
- **v13:** Double flat (`bb`, paired adjacent flats) and double sharp (`##` / `x` saltire cross) detection in `_detect_local_accidental`, in-measure propagation + `x` -> `##` canonicalization in `apply_measure_accidentals`, and fully automatic `rare_double_accidental` routing to `tier2a_glyph` in `triage_uncertain_elements` (no human-in-the-loop tier).
- **Planned next phases:** Natural/courtesy accidental tracking inside measures, flag/tuplet/tie/slur recognition, and a quantized neural-OMR model (ONNX/WASM) for dense engraved scores and cursive handwritten notation.
- **v10 (upstream + consensus):** Slanted beam kernels (`-18°`, `-9°`, `0°`, `+9°`, `+18°`), `_remove_ledger_lines`, `triage_uncertain_elements`, `BENCHMARK_SETS.md`, plus v9 remediation (`repeat_both`, `filter_system_barlines` dedup+propagation, `apply_key_signature` natural guard, in-measure accidentals, unbeamed flags, whole/half rests, relational ties `~`).
- **v11 (upstream):** Curvature- and stroke-thickness-gated slur/tie arc masking (`_detect_and_mask_slurs`) and relational in-measure accidental tracking (`apply_measure_accidentals`).
- **Planned next phases:** See `ROADMAP_V13_V20.md`.

## Regression Test

```bash
python3 test_omr_pipeline.py
```

*License: `LicenseRef-DanielWhite-Mandatory-Attribution-1.0` (`https://github.com/1337farm/licensing`)*

## Bundled PDF Fixtures & Examples

- `fixtures/`: 5 engraved proof PDFs (*The Holly and the Ivy* full scores and parts) used directly by `test_omr_pipeline.py` without external paths.
- `examples/`: 18 vector-engraved PDF examples generated from `../web/dual_suite/*.urtext` via `../web/render_pdf.py` covering clefs, key/time signatures, dynamics, dotted rhythms, cross-barline ties, chromatic accidentals, mixed rests, multi-beam runs, and 4-staff scores. See `examples/README.md` for the full index and baseline OMR v12 smoke counts.

### v11
- Adaptive short-width staff detection fallback (`0.13 * w` engraved / `0.12 * w` handwritten) fixing compact landscape 4-staff renders (`18/18` staves on `examples/`).
- Stem-vs-barline discrimination (`col_fill >= 0.88` + top/bottom staff-band contact).
- Stacked time-signature digit exclusion guard in `detect_key_signature_auto` (`key` recall jumped from `7/18` to `16/18`).
- Floating out-of-staff phantom notehead rejection (requires stem or ledger line `>= 1.55 * sp`).
- Placeholder, footer, URL, watermark, and copyright text scrubbing (`_is_placeholder_text`, `_is_footer_or_junk_text`, `_normalize_style_text`); `emit_dsl` omits unknown metadata instead of emitting synthetic boilerplate.
- Added reusable ground-truth scorer `examples/score_examples.py`.

### v12
- Upgraded `web/src/js/03_parser.js` with LIFO `slurStack` (`slurId` + `slurIds`), `@!` hairpin terminator, `@tr`/`@mord`/`@turn`/`@ferm` ornament routing, and fixed standalone `!art` attachment.
- Added relational-anchor CV detectors: `detect_slurs` (multi-pitch contour arcs separated from `detect_ties`), `detect_articulations` (`stac`, `ten`, `acc`, `marc`, `ferm`), `detect_hairpins` (`cresc`/`dim`), and `detect_ornaments` (`tr` + wavy `tr_span`).
- Added `_normalize_dynamic_ocr`, bottom-margin footer exclusion (`y > bottom_staff + 5.2 * sp`), and `_assert_no_pixel_coords_in_dsl`.
- Added `V12_SPEC.md` and `ROADMAP_V13_V20.md`.
