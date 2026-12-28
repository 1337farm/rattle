# Urtext Studio OMR Score Preprocessing & Defect Conformance Matrix

Source of truth: [`OMR_PREPROCESS_CONFORMANCE.json`](./OMR_PREPROCESS_CONFORMANCE.json) (`v2.0.0`, **34 items** across 6 categories).
Policy: **zero rubber-stamping** — every item marked `implemented` must reference real code and pass its executable check in `test_omr_preprocess_conformance.mjs` (or `omr-wasm` host tests).

| Status | Count |
| --- | ---: |
| `implemented` | 28 |
| `partial` | 1 |
| `gap` | 5 |

## 1. Illumination & Photometric
- [x] **ILLUM-001** Global dim/gray exposure and uneven background brightness (`implemented` — Gray paper (p50=175) with dark ink (20) normalizes to white paper >= 245 and finds all staves)
- [x] **ILLUM-002** Hard diagonal or handheld cast shadows across staves (`implemented` — Strong diagonal shadow (-95 gray drop) still detects 100% of staves after flattening)
- [x] **ILLUM-003** Specular glare / flash hotspots washing out ink (`implemented` — 1/4-scale trimmed quartile [P56..P81] excludes clipped flash spikes; tracks glareClippedFrac telemetry)
- [x] **ILLUM-004** Ink fading and low-contrast iron-gall / pencil notation (`implemented` — Faded ink (gray=145 on paper=190) stretches cleanly and detects staff + symbol windows)
- [x] **ILLUM-005** Lens vignetting / darkened page corners (`implemented` — Radial corner darkening (-80 gray) flattens uniformly without false corner ink)

## 2. Paper, Color & Stain
- [x] **PAPER-001** Yellowed parchment / aged browning (`implemented` — Coarse opponent-color C2_bg + w2=0.85 normalizes yellowed parchment to >=245 white)
- [x] **PAPER-002** Coffee / water / tea ring stains (`implemented` — Warm-sepia stain-vector guard attenuates translucent coffee rings while preserving dark ink)
- [x] **PAPER-003** Foxing spots, mold speckles, dust, and binder-hole punches (`implemented` — 3x3 isolated speckle filter clears foxing/dust (<0.5% false-ink rate))
- [x] **PAPER-004** Bleed-through / show-through ink from reverse side (`implemented` — Hermite bleed-lift suppresses faint reverse-page ink while preserving foreground strokes)
- [x] **PAPER-005** Paper fiber / laid-line texture noise (`implemented` — Adaptive MAD_Y/MAD_C deadzones suppress paper fiber texture (<0.5% false-ink rate))

## 3. Geometry, Orientation & Warp
- [x] **GEOM-001** 90 / 180 / 270 degree rotation and mirror flips (`implemented` — All 8 dihedral D4 orientations permute bijectively with zero pixel loss)
- [x] **GEOM-002** Small tilt / skew (within +/-3.5 deg) (`implemented` — 2.2 deg tilted staff deskews within 0.35 deg error and recovers full staff comb)
- [x] **GEOM-003** Steep handheld tilt (+/-3.5 to +/-15 deg) (`implemented` — 3-stage coarse-to-fine +/-15° deskew with vertical-gradient gating & GEOM-002 guard)
- [ ] **GEOM-004** Perspective trapezoid / camera foreshortening (`gap` — Detect 4-corner page quad and apply bilinear/homography rectification)
- [~] **GEOM-005** Curled corners and book-spine curvature (`partial` — WASM curl warp kernel implemented; automatic curved-staff polyline tracker pending)
- [ ] **GEOM-006** Non-uniform anisotropic stretch (scanner drum / copy drift) (`gap` — Normalize global X/Y aspect using detected notehead/staff-space ratio)
- [ ] **GEOM-007** Fold lines and hard creases crossing staves (`gap` — Suppress continuous dark/light crease seams without cutting staff lines)

## 4. Physical Damage, Tears & Gaps
- [x] **DAMAGE-001** Rips / tears and missing paper wedges (`implemented` — Detects dark missing wedges/rips inside active staff bands (0 false positives on Holly photo))
- [x] **DAMAGE-002** Gaps, erased sections, white-out, and opaque patches (`implemented` — Detects clipped-white erased gaps with intact empty-measure negative control)
- [x] **DAMAGE-003** Split pages / two-page book spreads and center gutter (`implemented` — Splits 2-page spreads via gutter crossings/shadow/NCC with single-portrait negative control)
- [x] **DAMAGE-004** Offset / misaligned margins, cropped borders, and dark tabletop frame (`implemented` — Detects dark tabletop border frame and returns active page bbox)
- [x] **DAMAGE-005** Torn/shifted page halves with vertical staff offset (`implemented` — 8-strip NCC lag step detector finds torn/shifted halves vs intact negative control)
- [ ] **DAMAGE-006** Yellowed cellophane tape strips across notation (`gap` — Compensate rectangular tape sheen/chroma shift without erasing underlying ink)
- [ ] **DAMAGE-007** Handwritten pencil markings, fingerings, bowings, and margin scribbles (`gap` — Separate faint/colored annotations from printed engraving ink)

## 5. Composite & Segmentation
- [x] **SEG-001** Combined multi-defect stack (shadow + gray paper + tilt) (`implemented` — Synthetic gray paper + diagonal shadow + 1.8 deg tilt recovers staff & all 4 notes)
- [x] **SEG-002** Multi-system / grand-staff / SATB detection (`implemented` — Detects all 8 staves across 2 SATB systems (also verified 8/8 on real phone photo))
- [x] **SEG-003** Slurred / beamed wide symbol span splitting (`implemented` — Splits wide beamed/slurred spans via valley, stem & stride fallback (51 -> 264 windows on Holly photo))
- [x] **SEG-004** Overlapping/crowded chords and ledger-line preservation (`implemented` — Shared-stem chord veto + adaptive inter-staff ledger-line preservation in 64x48x2 ch0)
- [x] **SEG-005** Title, header, copyright, and lyric-line exclusion (`implemented` — Excludes inter-staff lyric bands while preserving dynamics & low ledger notes)

## 6. Ink Color, Polarity & Printing
- [x] **COLOR-001** Grayscale / low-toner or missing-channel (C/M/Y) monochrome notation ink (`implemented` — Low-knee opponent luma normalization recovers low-toner gray & faded ink)
- [x] **COLOR-002** Inverted polarity: white or light notation printed on dark or colored paper (`implemented` — Interior 3-gate polarity inversion recovers white-on-navy without inverting dark-bordered white pages)
- [x] **COLOR-003** Multi-color or alternating-color notation (e.g., red/white/blue alternating notes, color-coded notes, rainbow staves) (`implemented` — Symmetric opponent chroma distance recovers rainbow staves & alternating red/blue notes)
- [x] **COLOR-004** Colored ink on tinted/colored paper with low luminance contrast but high chroma contrast (`implemented` — Recovers iso-luminant colored ink on tinted paper via chromatic distance dC)
- [x] **COLOR-005** Halftone screening and CMYK channel misregistration / color fringing on stems, beams, and staff lines (`implemented` — 3x3 chroma-only binomial smoothing suppresses CMYK fringing without blurring Y staff lines)
