# OMR v12 Implementation Specification

Baseline: **OMR v11** on `feat/wasm-target` (`31/31` tests passing; `examples/score_examples.py`: staves `18/18`, clef `18/18`, key `16/18`, time `16/18`, exact note counts `8/18`).

## 1. `web/src/js/03_parser.js` Upgrades
- **Multi-slur LIFO stack**: replace single-boolean `slurActive` with `slurStack` pushing `{ id, noteIds, depth }`. Keep `ev.slurId` (innermost slur) for backwards compatibility alongside `ev.slurIds` (full open stack).
- **Unhandled `@` tags exposed by `dual_suite`**:
  - `@!` (hairpin terminator in `d33_hairpins_cresc_dim.urtext`): set `hairpinEnd = true` instead of falling through to `pendingDynamic`.
  - `@tr`, `@mord`, `@turn`, `@ferm` (`d32_ornaments_trill_study.urtext`): push to `pendingOrnaments` and merge into `ev.articulations` instead of `pendingDynamic`.
- **Standalone `!art` overwrite fix**: append into `lastEv.articulations` and refresh `lastEv.articulation = lastEv.articulations[0]` instead of writing dead `lastEv.art`.
- **Header `voices:` handling**: add explicit no-op/store in `03_parser.js` (or omit `voices:` in `emit_dsl` when redundant).

## 2. `web/urtext_io.js` Round-Trip Fixes
- **`exportMusicXML`**: emit interval-colored `<slur type="start|stop" number="N"/>`, `<tied type="start|stop"/>`, `<articulations>`/`<fermata/>`, `<ornaments>`, `<direction>` dynamics & `<wedge type="crescendo|diminuendo|stop"/>`, and full clef mapping (`treble`/`alto`/`tenor`/`bass`).
- **`exportMEI`**: emit `xml:id`, `tie="i|m|t"`, `<artic>`, and measure-level `<slur>`, `<dynam>`, `<hairpin>`, `<fermata>`, `<trill>` with `startid`/`endid`.
- **`importMusicXML`**: parse `<slur>`, `<articulations>`, `<fermata>`, `<ornaments>`, `<direction>` dynamics, and `<wedge>` hairpins.
- **`importLilyPond`**: preserve `\!` as `@!` instead of skipping it (`d33` round-trip).

## 3. New v12 CV Detectors (`omr_pipeline.py`)
All detectors emit **relational anchors only** (zero pixel coordinates in `.urtext` DSL):
1. `detect_slurs(no_staff, staves, notes, mode, existing_ties=None) -> List[DetectedSlur]`: quadratic-fitted multi-pitch contour arcs (`w_c >= 2.2 * sp` engraved, `w_c / h_c >= 2.4`, `fill <= 0.28`, residual `<= 0.22 * sp`), explicitly excluding same-pitch pairs already matched by `detect_ties`.
2. `detect_articulations(no_staff, staves, notes, mode) -> List[DetectedArticulation]`: `stac` (dot), `ten` (dash), `acc` (`>`), `marc` (`^`), `ferm` (arch+dot) above/below non-rest notes; excludes right-side augmentation dots.
3. `detect_hairpins(no_staff, staves, notes, mode) -> List[DetectedHairpin]`: `HoughLinesP` pairs (`2.5° <= |angle| <= 18.0°`, span `>= 3.2 * sp`, narrow gap `<= 0.35 * sp`, mouth `0.55..1.85 * sp`) anchored by `(staff_index, start_measure, start_note, end_measure, end_note)`. Emit `@<` / `@>` and `@!`.
4. `detect_ornaments(gray, no_staff, staves, notes, mode) -> List[DetectedOrnament]`: `tr` glyph above staff + optional wavy `tr_span` (`>= 4` midline zero-crossings) emitted as `!tr` or `@trill ... @trill*`.

## 4. Style-Variant OCR & Stricter Footer/Junk Omission
- Normalize dynamic/expression OCR confusions (`mƒ` → `mf`, `fƒ` → `ff`, `cresc.` → `@cresc`, `dim.`/`decresc.` → `@dim`, `rit.`/`rall.`/`accel.`/`espress.`).
- Exclude bottom margin `y > staves[-1].y_lines[-1] + 5.2 * sp` from dynamics, hairpins, and articulations.
- Preserve v11's `_is_placeholder_text` / `_is_footer_or_junk_text` omission and add a zero pixel-leak assertion on emitted DSL (`\d+\.\d+\s*px`, `bbox`, `x=`, `y=`).

## 5. v12 Test Cases
1. `parser_nested_slurs_stack`
2. `parser_hairpin_end_and_trill_tag` (`d32`, `d33`)
3. `urtext_io_roundtrip_d14_d15_d32_d33`
4. `omr_slur_vs_tie_separation`
5. `omr_articulations_five_classes`
6. `omr_hairpin_cresc_dim_anchors`
7. `omr_ornament_tr_and_wave`
8. `omr_footer_junk_omission_and_style_ocr`

## 6. v13 & v14 Scope Boundary
- **v13**: tuplets (`d10`), chords & dual-stem polyphony, grace notes, volta brackets (`[1.`, `[2.`), mid-score clef/key/meter changes, multi-page PDF stitching.
- **v14**: CV-first triage with per-measure structural confidence scoring and second-opinion escalation for low-confidence regions.
