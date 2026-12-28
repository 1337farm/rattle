# Urtext Studio OMR Score Preprocessing & Defect Conformance Matrix

Source of truth: [`OMR_PREPROCESS_CONFORMANCE.json`](./OMR_PREPROCESS_CONFORMANCE.json) (`v1.1.0`, **34 items** across 6 categories).
Policy: **zero rubber-stamping** — every item marked `implemented` must reference real code and pass its executable check in `test_omr_preprocess_conformance.mjs` (or `omr-wasm` host tests).

| Status | Count |
| --- | ---: |
| `implemented` | 9 |
| `partial` | 6 |
| `gap` | 19 |

## 1. Illumination & Photometric (`ILLUM`)
- [x] **ILLUM-001** Global dim/gray exposure and uneven background brightness (`flattenIlluminationGray`)
- [x] **ILLUM-002** Hard diagonal or handheld cast shadows across staves (`flattenIlluminationGray`)
- [ ] **ILLUM-003** Specular glare / flash hotspots washing out ink (`gap`)
- [x] **ILLUM-004** Ink fading and low-contrast iron-gall / pencil notation (`flattenIlluminationGray`)
- [x] **ILLUM-005** Lens vignetting / darkened page corners (`flattenIlluminationGray`)

## 2. Paper, Color & Stain (`PAPER`)
- [~] **PAPER-001** Yellowed parchment / aged browning (`partial` — needs RGB blue-channel chroma weighting)
- [~] **PAPER-002** Coffee / water / tea ring stains (`partial` — needs RGB chroma ring mask)
- [ ] **PAPER-003** Foxing spots, mold speckles, dust, and binder-hole punches (`gap`)
- [x] **PAPER-004** Bleed-through / show-through ink from reverse side (`omr_stage0_bleed_lift_u8` in `omr-wasm`)
- [~] **PAPER-005** Paper fiber / laid-line texture noise (`partial` — needs directional texture filter)

## 3. Geometry, Orientation & Warp (`GEOM`)
- [x] **GEOM-001** 90 / 180 / 270 degree rotation and mirror flips (`omr_stage0_permute_dihedral_u8` in `omr-wasm`)
- [x] **GEOM-002** Small tilt / skew within ±3.5° (`estimateDeskewAngleRad` + `rotateGray`)
- [ ] **GEOM-003** Steep handheld tilt ±3.5° to ±15° (`gap`)
- [ ] **GEOM-004** Perspective trapezoid / camera foreshortening (`gap`)
- [~] **GEOM-005** Curled corners and book-spine curvature (`partial` — `omr_stage0_warp_affine_curl_u8` ready; auto curved-staff tracker pending)
- [ ] **GEOM-006** Non-uniform anisotropic stretch (`gap`)
- [ ] **GEOM-007** Fold lines and hard creases crossing staves (`gap`)

## 4. Physical Damage, Tears & Gaps (`DAMAGE`)
- [ ] **DAMAGE-001** Rips / tears and missing paper wedges (`gap`)
- [ ] **DAMAGE-002** Gaps, erased sections, white-out, and opaque patches (`gap`)
- [ ] **DAMAGE-003** Split pages / two-page book spreads and center gutter (`gap`)
- [ ] **DAMAGE-004** Offset / misaligned margins, cropped borders, and dark tabletop frame (`gap`)
- [ ] **DAMAGE-005** Torn/shifted page halves with vertical staff offset (`gap`)
- [ ] **DAMAGE-006** Yellowed cellophane tape strips across notation (`gap`)
- [ ] **DAMAGE-007** Handwritten pencil markings, fingerings, bowings, and margin scribbles (`gap`)

## 5. Composite & Segmentation (`SEG`)
- [x] **SEG-001** Combined multi-defect stack: shadow + gray paper + tilt (`prepareScorePageGray`)
- [x] **SEG-002** Multi-system / grand-staff / SATB detection (`detectStavesFromGray`, 8/8 on *The Holly and the Ivy*)
- [ ] **SEG-003** Slurred / beamed wide symbol span splitting (`gap` — next immediate priority)
- [ ] **SEG-004** Overlapping/crowded chords and ledger-line preservation (`gap`)
- [~] **SEG-005** Title, header, copyright, and lyric-line exclusion (`partial`)

## 6. Ink Color, Polarity & Printing (`COLOR`)
- [~] **COLOR-001** Grayscale / low-toner or missing-channel (C/M/Y) monochrome notation ink (`partial` — luma normalization helps gray ink; RGB channel recovery pending)
- [ ] **COLOR-002** Inverted polarity: white/light notation on dark or colored paper (`gap`)
- [ ] **COLOR-003** Multi-color / alternating-color notation: red/white/blue alternating notes, color-coded notes, rainbow staves (`gap`)
- [ ] **COLOR-004** Colored ink on tinted/colored paper with low luminance contrast (`gap`)
- [ ] **COLOR-005** Halftone screening & CMYK channel misregistration / color fringing (`gap`)
