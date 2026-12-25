# OMR Engraved PDF Examples & Proof Fixtures

All PDFs below are vector-engraved sheets (no rasterized glyph substitutes) ready for OMR regression testing, CLI experiments, and visual comparison against their source `.urtext` files.

## Proof Fixtures (`../fixtures/`)

| File | Layout | Purpose |
| :--- | :--- | :--- |
| `holly_part_v4_bassoon_portrait.pdf` | Portrait, 1 part | Single-part bass clef, D major, 3/4, header/tempo/dynamics OCR (primary test fixture) |
| `holly_full_score_3vln_1bsn_landscape.pdf` | Landscape, 4 staves | Full score 3 violins + bassoon, multi-staff system grouping & consensus barlines |
| `holly_part_v4_bass_portrait.pdf` | Portrait, 1 part | Single-part bass line reference |
| `holly_full_score_landscape.pdf` | Landscape | Earlier full score layout reference |
| `holly_and_ivy_1page.pdf` | 1-page compact | Condensed single-page score reference |

## Engraved Examples (`./`)

Generated from `../../web/dual_suite/*.urtext` via `../../web/render_pdf.py` (Chromium vector PDF output, `fit_one_page=True`).

| Example PDF | Source `.urtext` | Orientation | Focus / Feature | v10 Smoke (200 DPI) |
| :--- | :--- | :--- | :--- | :--- |
| `01_c_major_scale.pdf` | `d01_c_major_scale.urtext` | Portrait | Treble clef, C major scale, basic noteheads/stems | 1 staff, 9 notes |
| `02_g_major_bass_clef.pdf` | `d02_g_major_bass_clef.urtext` | Portrait | Bass clef, G major (1 sharp) | 1 staff, 5 notes (`bass`) |
| `03_alto_c_clef.pdf` | `d03_alto_c_clef.urtext` | Portrait | Alto C clef recognition | 1 staff, 6 notes (`alto`) |
| `04_dynamics_levels.pdf` | `d13_dynamics_levels.urtext` | Portrait | Dynamic markings (`pp`–`ff`) relational anchors | 1 staff, 7 notes |
| `05_compound_6_8_beamed.pdf` | `d17_compound_6_8_beamed.urtext` | Portrait | Compound 6/8 meter & beamed eighth groups | 1 staff, 10 notes |
| `06_eb_major_accent_study.pdf` | `d19_eb_major_accent_study.urtext` | Portrait | Eb major (3 flats) & accents | 1 staff, 8 notes |
| `07_grand_staff_piano_duo.pdf` | `d22_grand_staff_piano_duo.urtext` | Portrait | 2-staff grand staff system grouping | 2 staves, 11 notes |
| `08_dotted_rhythms_syncopation.pdf` | `d25_dotted_rhythms_syncopation.urtext` | Portrait | Augmentation dots & syncopation | 1 staff, 7 notes |
| `09_ties_cross_bar.pdf` | `d26_ties_cross_bar.urtext` | Portrait | Same-pitch & cross-barline ties (v10) | 1 staff, 5 notes |
| `10_accidentals_chromatic.pdf` | `d27_accidentals_chromatic.urtext` | Portrait | Sharps, flats, naturals & measure propagation (v10) | 1 staff, 9 notes |
| `11_rests_mixed_durations.pdf` | `d28_rests_mixed_durations.urtext` | Portrait | Whole, half & quarter rests (v10) | 1 staff, 7 notes |
| `12_odd_meter_5_4.pdf` | `d30_odd_meter_5_4.urtext` | Portrait | Asymmetric 5/4 meter validation | 1 staff, 8 notes (`5/4`) |
| `13_sixteenth_beamed_runs.pdf` | `d31_sixteenth_beamed_runs.urtext` | Portrait | Multi-beam sixteenth runs | 1 staff, 8 notes |
| `14_string_quartet_4staff.pdf` | `d34_string_quartet_4staff.urtext` | Landscape | 4-staff string quartet | Known v10 gap (`0` staves) |
| `15_cut_time_2_2_alla_breve.pdf` | `d39_cut_time_2_2_alla_breve.urtext` | Portrait | 2/2 alla breve meter | 1 staff, 6 notes (`2/2`) |
| `16_whole_half_chorale_d_major.pdf` | `d55_whole_half_chorale_d_major.urtext` | Portrait | D major whole/half hollow noteheads | 1 staff, 2 notes |
| `17_asymmetric_7_8_dance.pdf` | `d61_asymmetric_7_8_dance.urtext` | Portrait | Asymmetric 7/8 meter & beams | 1 staff, 10 notes |
| `18_quartet_a_major_capstone.pdf` | `d66_quartet_a_major_capstone.urtext` | Landscape | 4-staff A major capstone | 4 staves, 12 notes |

## Known v10 Baseline Gaps (Future Waves)

Running OMR v10 at 200 DPI across all 18 generated examples completes with zero crashes, and highlights clear recall targets for v11:
- `14_string_quartet_4staff.pdf` detected `0` staves on the compact landscape render.
- Key-signature, time-signature (`6/8`, `7/8`), dynamic-mark, and tie recall on tight 1-system engraved renders can be expanded against their exact ground-truth `.urtext` files in `../../web/dual_suite/`.
