# Urtext Studio OMR Conformance Generators & Coverage Flows

Auto-generated from `OMR_CONFORMANCE.json` (`v4.1.0`, **894 atomic items across 25 categories**, **3969 total item-to-tool coverage links**). Verify freshness via:

```bash
python3 examples/urtext-studio-wasm/omr/generate_conformance_datasets.py --check-docs
```

All generated outputs carry strict license tag **`URTEXT-GENERATED-CC0`** (zero copyrighted scans or non-OFL fonts).

## 1. Engraving & Sample-Data Tool Registry (13 Tools)

| Tool ID | Title | Kind | Covered Items | Outputs | Variation Axes |
| :--- | :--- | :--- | ---: | :--- | :--- |
| `verovio_mei` | Verovio MEI 5.1 Live Engraver | `engraver` | 787 | `.mei, .svg, .png` | smufl_font, scale, page_width, key_sig, clef, meter |
| `lilypond` | LilyPond Engraving Source & SVG Pipeline | `engraver` | 677 | `.ly, .svg (when lilypond present)` | key_sig, clef, meter, voices, staff_size, feathered_beams |
| `musicxml_musescore` | MusicXML 4.0 / MuseScore Pipeline | `engraver` | 765 | `.musicxml, .svg (when MuseScore present)` | transposition, key_sig, clef, meter, divisions, dynamics |
| `abc` | ABC 2.1 Folk / Lead-Sheet / Modal Engraver | `engraver` | 478 | `.abc, .svg (when abc2svg/abcm2ps present)` | key_mode, meter, unit_len, chords, lyrics, gracings |
| `vexflow` | VexFlow Browser/Node Engraving Spec | `engraver` | 476 | `.vexflow.json` | clef, key_sig, meter, stave_width, beaming, accidentals |
| `smufl_glyph_atlas` | SMuFL 1.4/1.5 Glyph & Codepoint Atlas | `glyph_spec` | 327 | `.smufl.json, _glyph.png` | smufl_font, point_size, rotation_jitter, stroke_weight |
| `degradation_augmenter` | Capture-Physics & Media Degradation Augmenter | `cv_physics` | 52 | `_clean.png, _degraded.png` | severity(mild/medium/severe), rotation_deg, spine_curvature, blur_sigma, pencil_color, bleed_alpha |
| `collision_synthesizer` | 15-Geometry Touching-Ink Collision Synthesizer | `cv_collision` | 15 | `_clean.png, _collision.png` | collision_geometry(QA-001..QA-015), overlap_px, severity, speckle_density, scale_ratio |
| `world_chart_svg` | Non-Western & Specialized Chart Vector Renderer | `world_chart` | 23 | `.svg, .png` | script_layout(horizontal/vertical/grid), tala_cycle, scale_system, density |
| `pdf_engineering_gen` | PDF Engineering & Multi-Page Document Corpus Generator | `pdf_corpus` | 46 | `.pdf` | page_count, orientation(portrait/landscape), rotate_flag(0/90/180/270), cropbox_margin, encryption, corrupt_mode |
| `playback_fixture_gen` | Performance & Playback Realization Golden Fixture Generator | `playback_qa` | 187 | `_playback.json` | tempo_bpm, swing_ratio, ornament_era(Baroque/Romantic), cc64_half_pedal, cc11_curve, repeat_passes |
| `ml_eval_fixture_gen` | ML Evaluation, Calibration & Benchmarking Suite Generator | `ml_eval` | 42 | `_eval.json` | smufl_font_slice, quant_tier(FP32/INT8/INT4), calibration_bins, split_seed |
| `interop_ops_fixture_gen` | Interoperability, Accessibility & Production Ops Fixture Generator | `interop_ops` | 94 | `.mxl, .mnx.json, .gmn, _iiif.json, _aria.svg, _ops.json` | format_variant, aria_verbosity, backend_tier(WebGPU/WebNN/SIMD128/scalar), fault_injection |

## 2. Category-by-Category Multi-Tool Coverage Matrix (25 Categories)

| Category ID | Category Name | Items | Supporting Generators (Item Count) |
| :--- | :--- | ---: | :--- |
| `staff-geometry` | 1. Staff, System & Barline Geometry | 34 | `verovio_mei` (34), `lilypond` (34), `musicxml_musescore` (34), `vexflow` (34), `smufl_glyph_atlas` (20), `playback_fixture_gen` (4) |
| `clefs` | 2. Clefs & Clef Changes | 42 | `verovio_mei` (42), `lilypond` (42), `musicxml_musescore` (42), `abc` (42), `vexflow` (42), `smufl_glyph_atlas` (36), `playback_fixture_gen` (1) |
| `key-signatures` | 3. Key Signatures (Including Odd, Rare & Non-Standard Keys) | 47 | `verovio_mei` (47), `lilypond` (47), `musicxml_musescore` (47), `abc` (47), `vexflow` (47), `smufl_glyph_atlas` (7), `playback_fixture_gen` (19) |
| `time-signatures` | 4. Time Signatures & Meter | 49 | `verovio_mei` (49), `lilypond` (49), `musicxml_musescore` (49), `abc` (49), `vexflow` (49), `smufl_glyph_atlas` (24), `playback_fixture_gen` (10) |
| `pitch-notes-accidentals` | 5. Pitch, Noteheads, Durations & Accidentals | 44 | `verovio_mei` (44), `lilypond` (44), `musicxml_musescore` (44), `abc` (44), `vexflow` (44), `smufl_glyph_atlas` (29) |
| `rhythm-beams-tuplets-rests` | 6. Rhythm, Beaming, Tuplets, Grace Notes & Rests | 60 | `verovio_mei` (60), `lilypond` (60), `musicxml_musescore` (60), `abc` (60), `vexflow` (60), `smufl_glyph_atlas` (29), `playback_fixture_gen` (7) |
| `ties-slurs-pedals` | 7. Ties, Slurs, Phrasing, Glissandi, Arpeggios & Pedals | 23 | `verovio_mei` (23), `lilypond` (23), `musicxml_musescore` (23), `abc` (23), `vexflow` (23), `smufl_glyph_atlas` (9), `pdf_engineering_gen` (2), `playback_fixture_gen` (9) |
| `articulations-dynamics-ornaments` | 8. Articulations, Dynamics, Hairpins, Ornaments & Spanners | 42 | `verovio_mei` (42), `lilypond` (42), `musicxml_musescore` (42), `abc` (42), `vexflow` (42), `smufl_glyph_atlas` (32), `playback_fixture_gen` (20) |
| `repeats-navigation` | 9. Repeats, Navigation & Form | 21 | `verovio_mei` (21), `lilypond` (21), `musicxml_musescore` (21), `abc` (21), `vexflow` (21), `smufl_glyph_atlas` (7), `playback_fixture_gen` (15) |
| `vocal-choral-hymnal` | 10. Vocal, Choral, Opera & Hymnal Notation | 41 | `verovio_mei` (41), `lilypond` (41), `musicxml_musescore` (41), `abc` (41), `vexflow` (41), `smufl_glyph_atlas` (10), `playback_fixture_gen` (3) |
| `jazz-pop-commercial` | 11. Jazz, Pop, Lead Sheets & Commercial Notation | 31 | `verovio_mei` (31), `lilypond` (31), `musicxml_musescore` (31), `abc` (31), `vexflow` (31), `smufl_glyph_atlas` (14), `playback_fixture_gen` (11) |
| `tablature-fretted` | 12. Fretted Strings & Tablature (TAB) | 42 | `verovio_mei` (42), `lilypond` (42), `musicxml_musescore` (42), `vexflow` (42), `smufl_glyph_atlas` (9), `playback_fixture_gen` (11) |
| `instrument-specific` | 13. Instrument-Specific Classical & Studio Notation | 78 | `verovio_mei` (78), `lilypond` (78), `musicxml_musescore` (78), `abc` (78), `smufl_glyph_atlas` (33), `playback_fixture_gen` (27) |
| `contemporary-early-world` | 14. Editorial, Archival & Pedagogical Apparatus | 16 | `verovio_mei` (16), `lilypond` (16), `musicxml_musescore` (16), `smufl_glyph_atlas` (6), `playback_fixture_gen` (2) |
| `page-structure-metadata` | 15. Page Structure, Document Metadata & Multi-Page Layout | 25 | `verovio_mei` (25), `musicxml_musescore` (25), `degradation_augmenter` (1), `pdf_engineering_gen` (25) |
| `physical-media-degradation` | 16. Real-World Capture, Degradation & Physical Media | 36 | `verovio_mei` (36), `degradation_augmenter` (36), `pdf_engineering_gen` (4) |
| `semantic-reconstruction-export` | 17. Semantic Reconstruction, Export & WASM Production Gates | 36 | `verovio_mei` (36), `musicxml_musescore` (36), `playback_fixture_gen` (7), `interop_ops_fixture_gen` (36) |
| `microtonal-tuning` | 18. Microtonal & Alternate Tuning Systems | 38 | `verovio_mei` (38), `lilypond` (38), `musicxml_musescore` (38), `smufl_glyph_atlas` (32), `playback_fixture_gen` (2) |
| `contemporary-electroacoustic-film` | 19. Contemporary, Electroacoustic & Film/Media Scoring | 19 | `verovio_mei` (19), `lilypond` (19), `musicxml_musescore` (19), `smufl_glyph_atlas` (8), `playback_fixture_gen` (4) |
| `historical-early-western` | 20. Historical & Early Western Notation | 27 | `verovio_mei` (27), `lilypond` (27), `musicxml_musescore` (27), `smufl_glyph_atlas` (21), `playback_fixture_gen` (2) |
| `non-western-world` | 21. Non-Western & World Music Notation Systems | 23 | `lilypond` (23), `world_chart_svg` (23), `playback_fixture_gen` (4) |
| `omr-failure-modes-qa` | 22. OMR Glyph-Collision, PDF Engineering & QA Hardening | 51 | `verovio_mei` (17), `smufl_glyph_atlas` (1), `degradation_augmenter` (15), `collision_synthesizer` (15), `pdf_engineering_gen` (15), `playback_fixture_gen` (1), `ml_eval_fixture_gen` (23), `interop_ops_fixture_gen` (36) |
| `playback-performance-ux` | 23. Performance & Playback Realization Semantics | 28 | `musicxml_musescore` (28), `playback_fixture_gen` (28) |
| `ml-eval-benchmarking` | 24. ML Evaluation, Calibration & Benchmarking Science | 19 | `verovio_mei` (19), `ml_eval_fixture_gen` (19) |
| `interop-accessibility-deployment` | 25. Interoperability, Accessibility & Production Deployment | 22 | `musicxml_musescore` (22), `interop_ops_fixture_gen` (22) |

## 3. Parametric Variation Engine

Every call to `build_variation_profile(cat_id, item, var_idx, rng)` varies orthogonal axes while locking item-specific invariants:
- **Engraving & Layout**: SMuFL font (`Bravura`, `Leland`, `Petaluma`, `Leipzig`, `Gootville`), Verovio scale (`36`, `40`, `46`), page width (`950`, `1200`, `1450`), real `weasyprint`+`pypdfium2` SVG→PNG rasterization.
- **Musical Semantics**: 15 major/minor keys including odd keys (`5♯–7♯`, `5♭–7♭`), movable clefs (`G`/`F`/`C1–C5`/`perc`/`TAB` + `8va`/`8vb`/`15ma`/`15mb`), meters, pickup measure `0` (anacrusis) + full measure `1`, 1 vs 2 polyphonic voices, transposition semitones, tempo BPM (`60–152`).
- **Capture Physics (`degradation_augmenter`)**: 3 severity tiers (`mild`, `medium`, `severe`), rotation angle, cylindrical/TPS spine curvature, illumination shadow gradients, reverse bleed-through, RGB `red`/`blue`/`graphite` conductor pencil, archival stamps, PSF blur.
- **Touching-Ink Collisions (`collision_synthesizer`)**: All 15 bespoke geometries (`QA-001`..`QA-015`) with parametric overlap (`0`, `2`, `4 px`), dust density, and exact component bounding boxes:
  - `QA-001` stem fused to accidental · `QA-002` slur crossing stems/barlines · `QA-003` diagonal beam cutting ledger lines · `QA-004` lyric descenders colliding with low ledger lines · `QA-005` dynamic colliding with hairpin
  - `QA-006` key sig colliding with time sig · `QA-007` dense chord second-interval fusion · `QA-008` double-scan ghosting · `QA-009` broken 2 px beam gap · `QA-010` fragmented slur arc
  - `QA-011` augmentation dot vs. dust speckle · `QA-012` grace vs. main note scale collision · `QA-013` tight polyphony accidental association · `QA-014` barline vs. thick stem · `QA-015` tuplet digit colliding with beam

## 4. Standard Execution Flows

```bash
# 1. Dry-run multi-tool coverage plan (zero disk writes)
python3 examples/urtext-studio-wasm/omr/generate_conformance_datasets.py --plan-only

# 2. Generate 3 parametric variations per missing item across ALL supporting tools + real SVG->PNG + NPZ
python3 examples/urtext-studio-wasm/omr/generate_conformance_datasets.py \
  --out-dir /tmp/omr_conformance_samples --variations 3 --all-supporting-tools --emit-npz

# 3. Strict Anti-Cheat Policy: ALL SVGs are rasterized via weasyprint+pypdfium2 (zero placeholder fallback)
#    and ALL rendered images/SVGs/PDFs are stripped of item IDs, names, variation tags & PNG metadata chunks.

# 4. Regenerate / CI-verify this documentation file
python3 examples/urtext-studio-wasm/omr/generate_conformance_datasets.py --write-docs
python3 examples/urtext-studio-wasm/omr/generate_conformance_datasets.py --check-docs
```
