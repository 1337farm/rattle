# Urtext Studio OMR Benchmark & Training Sets (Mutopia + IMSLP + Labeled Corpora)

Last verified: 2026-12-24 (US PD cutoff: published <= 1930; EU PD cutoff: author died <= 1955).

## 1. Mutopia Project Ground-Truth Set (`.ly` + PDF + MIDI)

Canonical source: [MutopiaProject/MutopiaProject](https://github.com/MutopiaProject/MutopiaProject/) (bulk `ftp/` directory; 2,124+ cataloged pieces). Use **Public Domain / CC0** for distributed WASM model weights; keep **CC BY-SA** strictly for local non-distributed evaluation.

| # | Title & Composer | Staves / Clefs | License | LilyPond | URL | Primary Stress-Test |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Thirty Caprices: No. 1 — E. Cavallini | 1 staff (treble) | PD | 2.11.49 | [1463](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1463) | Fast beamed runs, slurs, ledger lines |
| 2 | Cello Suite No. 1 (BWV 1007) — J. S. Bach | 1 staff (bass) | PD | 2.18.2 | [517](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=517) | Bass clef, continuous 16ths, double stops |
| 3 | Cello Sonata No. 3, Op. 69 — L. v. Beethoven | 1 staff (bass/tenor/treble) | PD | 2.6.4.3 | [685](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=685) | Mid-staff tenor C-clef, `convert-ly` drift |
| 4 | WTC I, Praeludium I (BWV 846) — J. S. Bach | 2 staves (grand staff) | PD | 2.14.2 | [5](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=5) | 2-layer polyphony, cross-beat ties |
| 5 | WTC I, Fuga I (BWV 846) — J. S. Bach | 2 staves (4 voices) | PD | 2.16.1 | [4](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=4) | Counterpoint, stem directions, overlapping 2nds |
| 6 | String Quartet, Op. 76 No. 3 — F. J. Haydn | 4 staves (Vln/Vln/Vla/Vc) | PD | 2.18.2 | [385](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=385) | 4-staff bracket, alto C-clef, score vs. parts |
| 7 | Trio in E-flat, KV. 498 ("Kegelstatt") — W. A. Mozart | 4 staves + parts | PD | 2.16.1 | [250](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=250) | Transposing clarinet, alto clef, mixed brace+bracket |
| 8 | I've found a Friend — A. Sullivan | 4-part SATB hymn | PD | 2.10.33 | [1203](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1203) | Multi-verse lyrics colliding with staves |
| 9 | Ave Maria, D. 839 — F. Schubert | 3 staves (voice + piano) | PD | 2.11.34 | [1054](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1054) | Vocal melismas/lyrics over tuplets/arpeggios |
| 10 | Prelude Op. 23, No. 1 — S. Rachmaninoff | 2 staves (grand staff) | **CC BY-SA 4.0** (eval only) | 2.18.2 | [1958](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1958) | Dense Romantic chords, cross-staff beams, hairpins |

## 2. IMSLP Hard Engraving Stress Set (Unlabeled Eval & SSL)

Use **per-file** PD filtering (respect `robots.txt` `Crawl-delay: 2` and do NOT automate `/wiki/Special:ImagefromIndex`). Best used as an out-of-distribution stress eval set, self-supervised encoder adaptation, and free paired scan-vs-2pt-filtered robustness checks (Brahms `#84694`/`#84695`, Liszt `#156881`/`#156882`, Ravel `#246875`/`#246876`).

- **Beethoven, Piano Sonata No. 32, Op. 111** — [IMSLP](https://imslp.org/wiki/Piano_Sonata_No.32,_Op.111_(Beethoven,_Ludwig_van)) — Holograph ms. (`#396221`/`#396220`), 1822 Schlesinger (`#51325`), Breitkopf (`#51811`/`#994916`), Dover (`#00032`). Stress-tests autograph ink & 1822 engraving.
- **Bach, Goldberg Variations, BWV 988** — [IMSLP](https://imslp.org/wiki/Goldberg-Variationen,_BWV_988_(Bach,_Johann_Sebastian)) — 1741 Schmid *Handexemplar* (`#394103`/`#74598`/`#712788`), BGA (`#00823`). Stress-tests copperplate wobble, foxing, bleed-through, ornaments.
- **Bach, Art of Fugue, BWV 1080** — [IMSLP](https://imslp.org/wiki/Die_Kunst_der_Fuge,_BWV_1080_(Bach,_Johann_Sebastian)) — Holograph (`#535190`), 1751 first ed. (`#23444`), BGA (`#504269`/`#469177`). Stress-tests 4-staff C-clef open score.
- **Palestrina, Missa Papae Marcelli** — [IMSLP](https://imslp.org/wiki/Missa_Papae_Marcelli%2C_PdPWV_Mis013_(Palestrina%2C_Giovanni_Pierluigi_da)) — 1599 partbooks (`#949639`), copyist mss., Breitkopf (`#823650`). Stress-tests early print, C-clefs, 7-voice polyphony, Latin underlay.
- **Mozart, Requiem, K.626** — [IMSLP](https://imslp.org/wiki/Requiem_in_D_minor,_K.626_(Mozart,_Wolfgang_Amadeus)) — Partial autograph (`#914634`/`#293694`), Breitkopf (`#89746`/Dover `#758680`). Stress-tests multi-hand ms., chorus+orchestra, alto/tenor/bass trombone parts.
- **Brahms, 3 Intermezzi, Op. 117** — [IMSLP](https://imslp.org/wiki/3_Intermezzi,_Op.117_(Brahms,_Johannes)) — Simrock (`#23161`/`#311063`/`#511252`), Breitkopf (`#84694` vs. `#84695`), Peters (`#08448`). Stress-tests slur/stem collisions & 2-pt filter dropout.
- **Liszt, Transcendental Études, S.139** — [IMSLP](https://imslp.org/wiki/%C3%89tudes_d%27ex%C3%A9cution_transcendante,_S.139_(Liszt,_Franz)) — Breitkopf (`#67094`/`#67095`), Peters (`#156881` vs. `#156882`). Stress-tests tight chords, extreme ledgers, ossias, cross-staff beams.
- **Ravel, Gaspard de la nuit, M.55** — [IMSLP](https://imslp.org/wiki/Gaspard_de_la_nuit,_M.55_(Ravel,_Maurice)) — Durand (`#246875` vs. `#246876`), Dover (`#03178`). Stress-tests 3-staff grand systems, 7 sharps, tremolos.
- **Mahler, Symphony No. 2** — [IMSLP](https://imslp.org/wiki/Symphony_No.2%2C_GMW_30_(Mahler%2C_Gustav)) — Hofmeister/Dover (`#982399`), copyist ms. (`#394005`). Stress-tests 30–40+ staff orchestral + chorus layout.
- **Stravinsky, The Rite of Spring, K015** — [IMSLP](https://imslp.org/wiki/The_Rite_of_Spring,_K015_(Stravinsky,_Igor)) — 1921/1929 ed. (`#858822`/`#756159`), Dover (`#524674`). **Copyright trap:** PD in US/CA, `Non-PD EU` until 2042 (d. 1971). Stress-tests irregular/changing meters (`5/16`, `7/16`, `3/16`).

## 3. Recommended Tiered Roadmap (v10 -> v12+)

- **v10 (landed):** Slanted beam kernels (`-18°..+18°`), `_remove_ledger_lines`, and `triage_uncertain_elements` relational escalation scaffold (`tier1_confident_notes`, `tier2a_glyph`, `tier2b_measure_vlm`).
- **v11:** `_detect_and_mask_slurs` curvature/thinness filter + in-measure accidental tracking (`#`, `b`, `natural`) + Mutopia PD `.ly` -> `.urtext` automated eval harness.
- **v12:** Tier-2a tiny ONNX glyph classifier (~1–5 MB) trained on **DeepScoresV2** + **Mutopia PD** + **Urtext `05_glyphs.js`** with synthetic scan/bleed-through/2pt-filter augmentations (avoid **MUSCIMA++** CC-BY-NC-SA 4.0 for commercial weights).
- **v13+ (optional):** Tier-2b measure-level VLM/SLM trained on **OpenScore (CC0)** + **PDMX** (upsampling >5-track scores) running *only* on measures flagged `suggested_tier == "tier2b_measure_vlm"`.
