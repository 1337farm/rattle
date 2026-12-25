# OMR v15–v20 Engineering Specifications

Consolidated from parallel architecture reviews; all versions enforce:
- **Vector glyphs only** (zero raw Unicode music glyph substitutes).
- **Relational anchors only** in emitted DSL (zero pixel coordinates).
- **Zero placeholder/footer/junk text** emitted in DSL.
- **Zero-rAF & RSAB v1** standards on all browser/WASM components.

## v15 — Lyrics, Chord Symbols, Rehearsal Marks & Figured Bass
- **Footer/margin exclusion**: above `y_top - 4.5*ss` (system 0), below `y_bot + 5.5*ss` (last system), side margins `< 6%` / `> 94%`.
- **Zones** (`ss = staff_space`): chord symbols `0.6–4.0*ss` above; boxed rehearsal marks `1.2–5.0*ss` above near barlines; lyrics `0.8–6.5*ss` below split into verse rows (`>= 1.6*ss` baseline gap, hyphen + melisma extenders); figured bass `0.7–5.5*ss` below bass staff.
- **DSL tokens**: `T|lyric|...`, `T|chord|...`, `T|reh|...`, `T|fb|...` anchored by `(staff_idx, measure_idx, beat, voice_idx, event_id)`.

## v16 — TAB, Percussion, Piano Pedaling, Fingerings & Bowings
- **TAB staves**: 4-/6-string frames, `"TAB"` clef check, fret numerals `0–24` centered on line (`<= 0.35*ss_tab`).
- **Percussion**: neutral clef + unpitched heads (`nh_x`, `nh_diamond`, `nh_triangle`, `nh_slash`, `nh_circled_x`).
- **Pedaling / Fingerings / Bowings**: `Ped.`/`*` & bracket notches (`ped_down`, `ped_change`, `ped_up`), digits `1–5`/`0`/`T`/`4-3`, ASCII vector tokens `down_bow` / `up_bow`.

## v17 — Camera/Phone & Handwritten Score Restoration
- **Stages**: perspective quad de-warp (skip if angle error `<= 1.5°`), cubic B-spline page-curl rectification, morphological illumination flattening (`k = round(2.5*ss)`), verso bleed-through suppression, adaptive Sauvola ink normalization (`w = round(3.0*ss)`), handwritten profile (`±8°` tolerance, softer bleed suppression).

## v18 — Browser/WASM Edge OMR Worker + Delegated Overlay Proofreader
- **RSAB v1 layout** (`"rattle_sab_layout"`, element-count `SabSlotDesc.len`): slots `ctrl` (canaries `0xDEADBEEF` / `gen ^ 0xA5A55A5A`), `imgTileIn`, `symRing` (SPSC power-of-2), `hitBounds`, `hitMeta`, `anchorGraph`, `utf8Scratch`.
- **Zero-rAF**: `Atomics.waitAsync` + pre-drain `Atomics.store(ctrl, offSignalState, 0)`; `HEAP_GROWTH_EPOCH` view rebind; non-shared `Uint8Array(8192)` `TextDecoder` scratch buffer.
- **Proofreader UI**: delegated `<svg data-page="...">` HitIndex (`noteHits` circle check before `measureRects`; zero per-note `.note-hit` DOM circles).

## v19 — Deterministic Rhythmic & Harmonic Constraint Solver (**IMPLEMENTED**)
- `omr_solver.mjs` + `test_omr_solver.mjs`: exact rational beat-sum verification (pickups, closing partials, dotted notes, tuplets), minimal-edit ranked proposals (`SET_DURATION` cost 1, `INSERT_REST` cost 2), chronological key + octave-scoped in-measure accidental + single-note cross-barline tie carry, and SHA-256 canonical JSON determinism.

## v20 — Full-Corpus Production Certification Gate
- Fail-closed gate orchestrating `66/66` `dual_suite` round-trip, engraved/multi-page/camera/handwritten thresholds, `0` warnings / `0` BuildOp defects / `raf=0` / `--verify-rsab` PASS, and zero-wildcard SHA-256 release bundle manifest.
