# Urtext Studio OMR Conformance Generators & Coverage Flows

Auto-generated from `OMR_CONFORMANCE.json` (`v4.0.0`, **825 atomic items across 25 categories**, **3650 total item-to-tool coverage links**). Verify freshness via:

```bash
python3 examples/urtext-studio-wasm/omr/generate_conformance_datasets.py --check-docs
```

All generated outputs carry strict license tag **`URTEXT-GENERATED-CC0`** (zero copyrighted scans or non-OFL fonts).

## 1. Engraving & Sample-Data Tool Registry (13 Tools)

| Tool ID | Title | Kind | Covered Items | Outputs | Variation Axes |
| :--- | :--- | :--- | ---: | :--- | :--- |
| `verovio_mei` | Verovio MEI 5.1 Live Engraver | `engraver` | 726 | `.mei, .svg, .png` | smufl_font, scale, page_width, key_sig, clef, meter |
| `lilypond` | LilyPond Engraving Source & SVG Pipeline | `engraver` | 624 | `.ly, .svg (when lilypond present)` | key_sig, clef, meter, voices, staff_size, feathered_beams |
| `musicxml_musescore` | MusicXML 4.0 / MuseScore Pipeline | `engraver` | 705 | `.musicxml, .svg (when MuseScore present)` | transposition, key_sig, clef, meter, divisions, dynamics |
| `abc` | ABC 2.1 Folk / Lead-Sheet / Modal Engraver | `engraver` | 442 | `.abc, .svg (when abc2svg/abcm2ps present)` | key_mode, meter, unit_len, chords, lyrics, gracings |
| `vexflow` | VexFlow Browser/Node Engraving Spec | `engraver` | 442 | `.vexflow.json` | clef, key_sig, meter, stave_width, beaming, accidentals |
| `smufl_glyph_atlas` | SMuFL 1.4/1.5 Glyph & Codepoint Atlas | `glyph_spec` | 322 | `.smufl.json, _glyph.png` | smufl_font, point_size, rotation_jitter, stroke_weight |
| `degradation_augmenter` | Capture-Physics & Media Degradation Augmenter | `cv_physics` | 49 | `_clean.png, _degraded.png` | severity(mild/medium/severe), rotation_deg, spine_curvature, blur_sigma, pencil_color, bleed_alpha |
| `collision_synthesizer` | 15-Geometry Touching-Ink Collision Synthesizer | `cv_collision` | 15 | `_clean.png, _collision.png` | collision_geometry(QA-001..QA-015), overlap_px, severity, speckle_density, scale_ratio |
| `world_chart_svg` | Non-Western & Specialized Chart Vector Renderer | `world_chart` | 22 | `.svg, .png` | script_layout(horizontal/vertical/grid), tala_cycle, scale_system, density |
| `pdf_engineering_gen` | PDF Engineering & Multi-Page Document Corpus Generator | `pdf_corpus` | 41 | `.pdf` | page_count, orientation(portrait/landscape), rotate_flag(0/90/180/270), cropbox_margin, encryption, corrupt_mode |
| `playback_fixture_gen` | Performance & Playback Realization Golden Fixture Generator | `playback_qa` | 140 | `_playback.json` | tempo_bpm, swing_ratio, ornament_era(Baroque/Romantic), cc64_half_pedal, cc11_curve, repeat_passes |
| `ml_eval_fixture_gen` | ML Evaluation, Calibration & Benchmarking Suite Generator | `ml_eval` | 36 | `_eval.json` | smufl_font_slice, quant_tier(FP32/INT8/INT4), calibration_bins, split_seed |
| `interop_ops_fixture_gen` | Interoperability, Accessibility & Production Ops Fixture Generator | `interop_ops` | 86 | `.mxl, .mnx.json, .gmn, _iiif.json, _aria.svg, _ops.json` | format_variant, aria_verbosity, backend_tier(WebGPU/WebNN/SIMD128/scalar), fault_injection |

## 2. Category-by-Category Multi-Tool Coverage Matrix (25 Categories)

| Category ID | Category Name | Items | Supporting Generators (Item Count) |
| :--- | :--- | ---: | :--- |
| `staff-geometry` | 1. Staff, System & Barline Geometry | 33 | `verovio_mei` (33), `lilypond` (33), `musicxml_musescore` (33), `vexflow` (33), `smufl_glyph_atlas` (20), `playback_fixture_gen` (3) |
| `clefs` | 2. Clefs & Clef Changes | 42 | `verovio_mei` (42), `lilypond` (42), `musicxml_musescore` (42), `abc` (42), `vexflow` (42), `smufl_glyph_atlas` (36), `playback_fixture_gen` (1) |
| `key-signatures` | 3. Key Signatures (Including Odd, Rare & Non-Standard Keys) | 43 | `verovio_mei` (43), `lilypond` (43), `musicxml_musescore` (43), `abc` (43), `vexflow` (43), `smufl_glyph_atlas` (7), `playback_fixture_gen` (18) |
| `time-signatures` | 4. Time Signatures & Meter | 47 | `verovio_mei` (47), `lilypond` (47), `musicxml_musescore` (47), `abc` (47), `vexflow` (47), `smufl_glyph_atlas` (24), `playback_fixture_gen` (5) |
| `pitch-notes-accidentals` | 5. Pitch, Noteheads, Durations & Accidentals | 40 | `verovio_mei` (40), `lilypond` (40), `musicxml_musescore` (40), `abc` (40), `vexflow` (40), `smufl_glyph_atlas` (27) |
| `rhythm-beams-tuplets-rests` | 6. Rhythm, Beaming, Tuplets, Grace Notes & Rests | 55 | `verovio_mei` (55), `lilypond` (55), `musicxml_musescore` (55), `abc` (55), `vexflow` (55), `smufl_glyph_atlas` (28), `playback_fixture_gen` (4) |
| `ties-slurs-pedals` | 7. Ties, Slurs, Phrasing, Glissandi, Arpeggios & Pedals | 21 | `verovio_mei` (21), `lilypond` (21), `musicxml_musescore` (21), `abc` (21), `vexflow` (21), `smufl_glyph_atlas` (9), `playback_fixture_gen` (8) |
| `articulations-dynamics-ornaments` | 8. Articulations, Dynamics, Hairpins, Ornaments & Spanners | 40 | `verovio_mei` (40), `lilypond` (40), `musicxml_musescore` (40), `abc` (40), `vexflow` (40), `smufl_glyph_atlas` (31), `playback_fixture_gen` (17) |
| `repeats-navigation` | 9. Repeats, Navigation & Form | 18 | `verovio_mei` (18), `lilypond` (18), `musicxml_musescore` (18), `abc` (18), `vexflow` (18), `smufl_glyph_atlas` (7), `playback_fixture_gen` (8) |
| `vocal-choral-hymnal` | 10. Vocal, Choral, Opera & Hymnal Notation | 37 | `verovio_mei` (37), `lilypond` (37), `musicxml_musescore` (37), `abc` (37), `vexflow` (37), `smufl_glyph_atlas` (10), `playback_fixture_gen` (1) |
| `jazz-pop-commercial` | 11. Jazz, Pop, Lead Sheets & Commercial Notation | 30 | `verovio_mei` (30), `lilypond` (30), `musicxml_musescore` (30), `abc` (30), `vexflow` (30), `smufl_glyph_atlas` (14), `playback_fixture_gen` (11) |
| `tablature-fretted` | 12. Fretted Strings & Tablature (TAB) | 36 | `verovio_mei` (36), `lilypond` (36), `musicxml_musescore` (36), `vexflow` (36), `smufl_glyph_atlas` (9), `playback_fixture_gen` (5) |
| `instrument-specific` | 13. Instrument-Specific Classical & Studio Notation | 69 | `verovio_mei` (69), `lilypond` (69), `musicxml_musescore` (69), `abc` (69), `smufl_glyph_atlas` (33), `playback_fixture_gen` (18) |
| `contemporary-early-world` | 14. Editorial, Archival & Pedagogical Apparatus | 14 | `verovio_mei` (14), `lilypond` (14), `musicxml_musescore` (14), `smufl_glyph_atlas` (6), `playback_fixture_gen` (2) |
| `page-structure-metadata` | 15. Page Structure, Document Metadata & Multi-Page Layout | 24 | `verovio_mei` (24), `musicxml_musescore` (24), `pdf_engineering_gen` (24) |
| `physical-media-degradation` | 16. Real-World Capture, Degradation & Physical Media | 34 | `verovio_mei` (34), `degradation_augmenter` (34), `pdf_engineering_gen` (4) |
| `semantic-reconstruction-export` | 17. Semantic Reconstruction, Export & WASM Production Gates | 35 | `verovio_mei` (35), `musicxml_musescore` (35), `playback_fixture_gen` (7), `interop_ops_fixture_gen` (35) |
| `microtonal-tuning` | 18. Microtonal & Alternate Tuning Systems | 36 | `verovio_mei` (36), `lilypond` (36), `musicxml_musescore` (36), `smufl_glyph_atlas` (32) |
| `contemporary-electroacoustic-film` | 19. Contemporary, Electroacoustic & Film/Media Scoring | 16 | `verovio_mei` (16), `lilypond` (16), `musicxml_musescore` (16), `smufl_glyph_atlas` (8), `playback_fixture_gen` (3) |
| `historical-early-western` | 20. Historical & Early Western Notation | 25 | `verovio_mei` (25), `lilypond` (25), `musicxml_musescore` (25), `smufl_glyph_atlas` (21) |
| `non-western-world` | 21. Non-Western & World Music Notation Systems | 22 | `lilypond` (22), `world_chart_svg` (22), `playback_fixture_gen` (3) |
| `omr-failure-modes-qa` | 22. OMR Glyph-Collision, PDF Engineering & QA Hardening | 48 | `verovio_mei` (15), `degradation_augmenter` (15), `collision_synthesizer` (15), `pdf_engineering_gen` (13), `ml_eval_fixture_gen` (20), `interop_ops_fixture_gen` (33) |
| `playback-performance-ux` | 23. Performance & Playback Realization Semantics | 26 | `musicxml_musescore` (26), `playback_fixture_gen` (26) |
| `ml-eval-benchmarking` | 24. ML Evaluation, Calibration & Benchmarking Science | 16 | `verovio_mei` (16), `ml_eval_fixture_gen` (16) |
| `interop-accessibility-deployment` | 25. Interoperability, Accessibility & Production Deployment | 18 | `musicxml_musescore` (18), `interop_ops_fixture_gen` (18) |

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
