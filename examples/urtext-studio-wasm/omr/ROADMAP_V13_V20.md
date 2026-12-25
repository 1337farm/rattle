# OMR v13–v20 Roadmap (`examples/urtext-studio-wasm`)

Cross-cutting invariants across every version:
- **Vector glyphs only** — canonical Urtext DSL tokens rendered as SVG vector paths (zero raw Unicode music glyph substitutes).
- **Relational anchors only** — staff, voice, measure, and note-index anchors only (zero pixel coordinates in emitted DSL).
- **Tiered CV-first triage** — deterministic CV runs first; only low-confidence or ambiguous measures escalate for second-opinion diff/merge.
- **Zero junk text** — headers, footers, page numbers, watermarks, URLs, copyright stamps, and placeholder strings are stripped prior to DSL emission.
- **Zero-rAF & WASM hygiene** — edge-triggered `Atomics.waitAsync` + pre-drain `Atomics.store(0)`, RSAB v1 invariants, zero BuildOp defects.

## v13 — Complex Rhythm, Polyphony, Repeats & Multi-Page Stitching
- **Goal**: Expand engraved OMR to classical polyphony, irregular rhythms, structural repeats, and multi-page PDF scores.
- **Deliverables**:
  - Bracketed/unbracketed tuplet numerals (`3`, `5`, `6`, `7`) and beams.
  - Dual-stem voices (stem-up/stem-down split), reduced-size grace notes, volta brackets (`[1.`, `[2.`), and mid-score clef/key/meter changes.
  - Multi-page PDF ingestion linking consecutive systems across page breaks with persistent clef/key/meter/tie/slur carry-over and per-page header/footer stripping.
  - Iterative (non-recursive) `collectMeiLayerTokens` hygiene in `urtext_io.js`.
- **Gate**: `>= 95%` measure-level pitch/duration accuracy on new v13 fixtures; clean 3+ page stitching; zero pixel coords or footer leakage.

## v14 — CV-First Measure Triage & Second-Opinion Escalation
- **Goal**: Score every measure in CV first and escalate only low-confidence regions for targeted second-opinion diff/merge.
- **Deliverables**:
  - Per-measure confidence vector (staff continuity, stem attachment, beat-sum residual, glyph density, accidental/key ambiguity).
  - Selective cropper (with 1-measure context margin) invoking second-opinion recognition with deterministic relational diff/merge.
  - Machine-readable triage ledger (CV-accepted %, escalated %, merged %, unresolved flags).
- **Gate**: Escalate `<= 20%` of measures on clean engraved PDFs while catching `>= 90%` of injected CV faults; deterministic re-run output.

## v15 — Text & Harmonic Layers (Lyrics, Chord Symbols, Rehearsal Marks, Figured Bass)
- **Goal**: Recognize and relationally attach non-note text/harmonic layers without polluting musical streams.
- **Deliverables**:
  - Zone-classified OCR bands (above-staff chords/rehearsal boxes, inter-staff lyrics with hyphens/melisma, below-bass figured bass).
  - Parser/IO support for verse-indexed lyrics, boxed rehearsal marks (`[A]`, `B`), chord symbols, and continuo stacks.
  - Vector-only rendering verification for boxed marks and accidentals in figured bass.
- **Gate**: `>= 95%` beat/note attachment accuracy on v15 fixtures; `0%` header/footer/watermark leakage.

## v16 — Specialized Notation (Tablature, Percussion, Pedaling, Fingerings, Bowings)
- **Goal**: Support guitar/bass TAB, unpitched percussion, piano pedaling, fingerings, and string bowings.
- **Deliverables**:
  - 4-/6-string TAB staves (fret digits + rhythm stems/ties), percussion clefs and unpitched noteheads (`x`, diamond, triangle, slash).
  - Piano pedal marks (`Ped.` / `*` / brackets), fingerings (`1`–`5`), and vector bowing symbols (down/up-bow).
  - Dedicated fixtures in `omr/examples/` and `web/dual_suite/`.
- **Gate**: `>= 95%` fret/string and percussion notehead classification; `0` raw Unicode music codepoints in emitted DSL/SVG.

## v17 — Camera/Phone & Handwritten Score Restoration
- **Goal**: Restore non-flat, shadowed, bleed-through, and handwritten captures into clean normalized staff images before CV triage.
- **Deliverables**:
  - Perspective/page-curl spline de-warping and adaptive deskew.
  - Shadow/vignette illumination flattening, verso bleed-through suppression, and stroke-preserving ink normalization.
  - Dedicated handwritten profile with wider tilt/aspect tolerances and aggressive v14 escalation routing.
- **Gate**: `>= 98%` staff-line recall and `>= 90%` note F1 on camera captures (`>= 80%` handwritten pre-escalation, `>= 92%` post-escalation); zero engraved regression.

## v18 — Browser/WASM Edge OMR Pipeline & Interactive Overlay Proofreader
- **Goal**: Run CV/triage kernels client-side in a Zero-rAF WASM Worker over SharedArrayBuffer with click-to-fix relational proofreading.
- **Deliverables**:
  - RSAB v1 worker pipeline signaled via `Atomics.waitAsync` + pre-drain `Atomics.store(0)` (zero `requestAnimationFrame`).
  - Delegated HitIndex confidence overlays on rendered SVG/source views (zero per-note DOM hitbox circles).
  - Click-to-fix relational anchor editing triggering event-driven WASM re-engrave + audio timeline refresh.
- **Gate**: `0` `rAF`, `0` BuildOp defects, `--verify-rsab` PASS, `0` browser console/page errors.

## v19 — Self-Checking Rhythmic/Harmonic Constraint Solver & Regression Harness
- **Goal**: Detect and repair musically impossible OMR output using deterministic rhythmic and harmonic constraints.
- **Deliverables**:
  - Per-measure/per-voice beat-sum solver (handling pickups, tuplets, mid-score meter changes) with minimal-edit repair proposals.
  - Key-signature/accidental carry-over consistency checker and cross-voice vertical alignment checks.
  - Hash-deterministic regression harness tracking exact measure/note accuracy deltas across every commit.
- **Gate**: `>= 90%` detection and `>= 75%` single-step repair on injected faults; `100%` deterministic DSL output.

## v20 — Full-Corpus Production Certification & Release Packaging
- **Goal**: Certify the end-to-end OMR + Urtext Studio WASM stack for production release.
- **Deliverables**:
  - Full `66/66` `dual_suite` round-trip certification (Urtext/LilyPond/MusicXML/MEI) with zero Unicode substitutes, zero pixel coords, zero junk text.
  - Multi-domain benchmark gates (engraved, multi-page, camera, handwritten) in CI.
  - Reproducible release bundle (`.wasm`, JS/UI bundle, CLI runner, SHA-256 ledger manifest, parity matrix).
- **Gate**: `66/66` `dual_suite` PASS; `0` warnings, `0` BuildOp defects, `0` `rAF`, `0` browser errors.
