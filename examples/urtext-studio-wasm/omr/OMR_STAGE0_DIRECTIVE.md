# OMR Stage 0 Canonicalization & Preparation Directive

**Status:** Authoritative Engineering Directive (Pre-OMR Gate)
**Applies to:** `omr_pipeline.py`, `omr-wasm` (`tier2a` + `OMR-64M`), Rattle `.rt` cores, and all training/synthetic data generators.
**Core Principle:** *No staff detector, symbol classifier, or neural encoder may ever touch raw, uncanonicalized pixel data. Stage 0 must deliver a geometrically straight, artifact-free, resolution-normalized, theme- and polarity-invariant soft ink field + sub-pixel staff geometry—without introducing resampling blur, ringing, stair-stepping, or dot erosion.*

---

## 1. Non-Negotiable Directives (MUST / MUST NOT)

1. **Single-Pass Composed Geometric Resampling (ZERO Chained Warps)**
   - **MUST NOT** apply sequential lossy warps (e.g., `perspective_warp -> rotate -> resize -> dewarp_curl`). Each chained interpolation compounds blur, shifts thin 1-px staff lines, and creates Moiré ringing.
   - **MUST** solve all geometric parameters in continuous source coordinates first (`homography H`, `90°/180°/flip dihedral D`, `fine skew θ`, `book-spine curve y_warp(x, y)`, and `target scale s`), compose them into a **single dense backward sampling map `(map_x, map_y)`**, and execute **exactly ONE** high-order resample from the original source image.

2. **Canonical Resolution & Artifact-Free Upscaling**
   - **MUST** normalize every input (full page or sub-measure snippet) to a canonical staff-space resolution before analysis:
     - **Geometric / Path-Tracing Working Plane:** `sp_work = 16.0 px/sp` (minimum `12.0 px/sp`; upscale whenever `sp_src < 12.0 px/sp`, downsample with area/Lanczos anti-aliasing whenever `sp_src > 24.0 px/sp`).
     - **Tier-2a / OMR-64M Neural Crop Plane:** exact `8.0 px/sp` (`64×48×2` INT8), sampled directly from the canonical working plane (or composed directly from source in one pass).
   - **MUST** use **Lanczos-3** (or Catmull-Rom cubic with overshoot clamping `[min_nb, max_nb]` to prevent Gibbs ringing halos around crisp black/white edges) for upscaling low-DPI scans/screenshots, and **area-weighted / Lanczos downsampling** when shrinking high-DPI photos.
   - **MUST NOT** use nearest-neighbor scaling (creates jagged diagonal stems/beams) or aggressive unsharp masking (creates false double edges along staff lines).

3. **Soft Continuous Ink Channel First (No Premature 1-Bit Binarization)**
   - **MUST** preserve a continuous 8-bit/float soft ink field `ink(x, y) ∈ [0, 255]` (`0 = background`, `255 = maximum ink contrast`) throughout Stage 0 and feed **soft ink** into Tier-2a / OMR-64M crops so faint photocopy stems, thin flags, and hairline ledger lines survive intact.
   - **MUST** treat binary masks (`Sauvola` / hysteresis threshold) strictly as auxiliary working masks for connected-component layout and staff-line tracing—never as the sole representation of the score.

4. **Theme-, Polarity-, and Gradient-Agnostic Photometric Normalization**
   - **MUST NOT** assume black ink on white paper, global background color, or uniform illumination.
   - **MUST** compute a **local background field** `B_lab(x, y)` in CIELAB (`L*, a*, b*`) using a large-window local median (`diameter ≈ 3.0 sp`, evaluated at 1/4 scale and upscaled bilinearly) and extract the sign-agnostic adaptive chroma-weighted Delta-E residual:
     $$\text{ink}(x, y) = \sqrt{\Delta L^2 + w_c \cdot (\Delta a^2 + \Delta b^2)}$$
   - **Adaptive Chroma Weight `w_c`:**
     - Default `w_c = 0.35` on low-saturation/aged/yellowed scans so brown/yellow foxing stains and scanner chroma blotches do not leak into the ink map.
     - Automatically ramp `w_c -> 1.0` when strong chromatic foreground contrast (e.g., red staff lines, green notes, colored ink) is detected (`98th` percentile chroma residual exceeds calibrated threshold).
   - **Chromatic Staff-Line Bonus:** When staff lines and notes occupy distinct Lab hue clusters (e.g., red lines + green notes), Stage 0 MAY emit an optional auxiliary `chroma_staff_hint` mask to aid non-destructive staff removal without altering the canonical `ink(x, y)` contract.

5. **Photocopy Gutter, Bleed-Through & Dot-Safe Despeckling**
   - **MUST** detect and mask solid border-connected scanner-lid frames and dark book-gutter spine shadows (`thickness > 2.0 sp`, touching image edges) **before** orientation, skew, and barline estimation.
   - **MUST** apply soft-knee cubic Hermite verso bleed-through suppression to `ink(x, y)` so ghost notes from the reverse side of thin paper are lifted cleanly without thinning real stems.
   - **MUST NOT** run blind morphological opening or binary median filtering over the score (this destroys real augmentation dots `.` and staccato dots). Any despeckling of isolated toner dust (`area < 0.04 sp²`) **MUST** protect dot candidates adjacent to noteheads (`dx ∈ [+0.5 sp, +1.8 sp]`, `|dy| <= 0.6 sp`).

6. **Sub-Pixel Path Tracing & Straightness Without Stair-Stepping**
   - **MUST** achieve residual staff-line straightness `< 0.15 sp` across every staff—including curved book-spine photocopies and short sub-measure snippets—without introducing staircase kinks:
     1. **Sub-pixel Ridge Extraction:** Across overlapping vertical strips (`width ≈ 2.0–3.0 sp`, step `1.0 sp`), locate the 5 staff-line centers to sub-pixel accuracy via 3-point parabolic peak interpolation on the 1D horizontal-bridged vertical profile.
     2. **Smooth Curve / Path Fitting:** Fit each staff line `y_k(x)` with a **robust IRLS (Huber/Tukey) low-degree polynomial or clamped cubic B-spline** (degree ≤ 3, bounded curvature `|y''(x)| <= κ_max`), rejecting outlier strips corrupted by dense chords, clefs, or lyrics.
     3. **Non-Linear Dewarp Composition:** Convert the smooth vertical displacement field `δy(x, y) = y_k(x) - y_k_flat` (interpolated smoothly between staves) into the **single-pass backward sampling map `(map_x, map_y)`** so curved photocopies straighten in one continuous Lanczos-3 resample with zero stair-step artifacts.
   - **Stroke Path Tracing (Vector Centerlines):** For geometric pre-analysis (stems, beams, barlines, slurs, ledger lines), prefer **sub-pixel ridge / centerline path tracing** (Steger/Hessian ridge tracking or smooth contour skeletonization with RDP simplification `ε <= 0.08 sp`) over raw pixel bounding boxes. This yields exact stem angles, beam slopes, and slur arcs invariant to stroke thickness or photocopy ink spread.

7. **Dihedral Orientation & Chirality Solver (Full Pages & Sub-Measure Snippets)**
   - **Stage 0.1 — Staff Axis (`0°/180°` vs `90°/270°`):**
     - **MUST** use a **5-peak periodic comb score** (autocorrelation / matched 5-line filter at candidate `sp`) along rows vs. columns—never raw projection variance alone, which fails on narrow 1-beat crops with tall vertical stems.
   - **Stage 0.2 — Mirror / Flip Detection (`flip_h` / `flip_v`) without Requiring a Clef:**
     - **MUST** measure two universal engraving chirality invariants on detected noteheads + stems:
       1. **Stem attachment handedness:** valid upright/180° scores attach up-stems on the **right** (`d`) and down-stems on the **left** (`p`); mirrored scores flip this to `b`/`q`.
       2. **Notehead ellipse orientation:** valid solid/half noteheads tilt upward left-to-right (`/` ≈ `-20°` to `-30°`); mirrored scores tilt downward (`\`).
     - Trigger mirror correction only when combined chirality log-odds exceed threshold `τ_mirror` with `>= 2` agreeing stemmed/tilted noteheads (or a high-confidence mirrored clef/digit).
   - **Stage 0.3 — Upside-Down (`0°` vs `180°`) Disambiguation:**
     - Combine asymmetric cues in priority order: (a) left vs. right preamble clefs, time-signature digits, and key signatures; (b) eighth/16th flags (always point right); (c) augmentation dots (right of notehead) and accidentals (left of notehead); (d) asymmetric rests (`r:4`, `r:8`, `r:16`) and dynamics/text.
     - **Explicit Ambiguity Guardrail:** On bare fragments containing *only* unflagged, undotted, accidental-free quarter/half notes with no clef, rest, or text, `0°` and `180°` are both musically valid. Stage 0 **MUST** keep `0°` and set `orientation_ambiguous_180 = true` in the metadata report rather than guessing.

8. **Zero Pixel Coordinates in `.urtext` & Full Provenance Telemetry**
   - Stage 0 outputs a canonical soft ink buffer + `Stage0Report` JSON (`scale_applied`, `sp_src`, `sp_canonical`, `rot_deg`, `flip_mode`, `curl_max_px`, `color_mode`, `w_c_used`, `gutter_masked`, `orientation_ambiguous_180`, `straightness_residual_sp`).
   - **MUST NOT** leak any pixel coordinates or Stage 0 warp parameters into the `.urtext` DSL output.

---


9. **Content-First Frame (Compound / Nested Photocopy Rotation)**
   - **MUST NOT** treat outer paper edges or scanner-lid borders as the authoritative horizontal reference. A score photocopied crooked (`+3°`) and then scanned/photographed crooked (`-4°`) has conflicting outer-border vs. inner-content angles.
   - **MUST** use outer quad detection *only* for projective keystone estimation when clearly distinct from the content frame, and **MUST always solve final rotation `θ` (across full `[-15°, +15°]` post-axis range) and curl directly from the interior 5-line staff combs**.

10. **Physical Paper Waves vs. Deliberate Musical Wavy Lines (2D Coherence Separation)**
    - **MUST** separate physical distortion (book-spine curl, humidity ripples, wavy scans, lens bow) from deliberate musical waves (trill `~~~~`, glissando/vibrato waves, arpeggio squiggles, or intentionally curved contemporary staves) using **2D spatial-frequency & parallel-staff coherence**:
      - **Physical paper wave (FLATTEN):** low-frequency (`wavelength λ >= 12 sp`), bounded curvature (`|y''(x)| <= κ_max`), **all 5 lines of a staff move in lockstep**, and adjacent staves share a smoothly varying 2D deformation field `δy(x, y)`.
      - **Deliberate musical wave (PRESERVE):** high-frequency (`λ <= 3 sp`, e.g., trill/vibrato/glissando) OR isolated to a single line/symbol while the 5 staff lines (or neighboring staves) do not move in parallel.
    - **MUST** reject any non-coherent or high-frequency oscillation from the dewarp field `δy(x, y)` so trill lines, vibrato waves, and artistic wavy notation are **never** flattened out. If an entire staff exhibits deliberate high-curvature artistic bending (`|y''(x)| > κ_max`, incoherent with neighboring staves), Stage 0 **MUST** flag `deliberate_staff_curve_detected = true` and track pitches in the local tangent frame instead of forcing a destructive warp.

## 2. Exact Ordered Stage 0 Pipeline Flow

```
Raw Input (RGB / RGBA / Gray, full page or <=1-measure snippet)
   │
   ▼
[Step 1] Border-Connected Gutter & Scanner-Frame Masking
   │     (detect & ignore solid edge regions > 2.0 sp thick)
   ▼
[Step 2] Scale-Adaptive Local CIELAB-Median Delta-E -> Soft Ink Field
   │     (handles white-on-black, yellowed aged paper, rainbow gradients,
   │      red/green themes; adaptive chroma weight w_c in [0.35, 1.0])
   ▼
[Step 3] Coarse Staff-Space (sp_src) & 5-Line Periodic Axis Detection
   │     (determines 0°/180° vs 90°/270° even on 1-beat narrow snippets)
   ▼
[Step 4] Continuous Geometry Estimation (NO WARPING YET)
   │     - Perspective quad H (if full page & max edge deviation > 1.5°)
   │     - Fine skew θ ∈ [-8°, +8°] (0.05° precision)
   │     - Sub-pixel 5-line ridge tracking + IRLS spline curl field δy(x, y)
   │     - Canonical scale factor s = sp_work / sp_src (clamped, upscaling low-DPI)
   ▼
[Step 5] SINGLE-PASS Composed Backward Resample (Lanczos-3 + Overshoot Clamp)
   │     - Produces artifact-free, straight, canonical-resolution soft ink plane
   ▼
[Step 6] Dihedral Chirality & 180° Orientation Verification
   │     - Stem-side (d/p vs b/q) + notehead tilt (/ vs \) mirror check
   │     - Chiral glyph / flag / dot / accidental / clef 0° vs 180° check
   │     - Exact 90°/180°/flip permutation (lossless index remap, zero blur!)
   ▼
[Step 7] Verso Bleed-Through Soft-Knee Lift & Dot-Safe Despeckle
   │     - Output: Canonical Soft Ink Plane + Sub-Pixel Staff Splines + Stage0Report
   ▼
Downstream OMR (Geometric Pipeline / Tier-2a 64×48×2 WASM / OMR-64M Tiled Strip)
```

*(Note: Step 6's `180°` rotation and `flip_h`/`flip_v` are **exact lossless pixel index permutations**—zero interpolation blur!)*

---

## 3. Implementation & Rattle (`.rt`) / WASM Architecture

- **Pure Decision Logic in Rattle (`.rt`):** Create `examples/urtext-studio-wasm/src/omr_stage0_core.rt` (`#![dialect(Rust)]`, zero-alloc) holding:
  - Adaptive chroma weight calculation `compute_chroma_weight(chroma_p98, luma_p98)`.
  - Canonical scale factor & Lanczos-3 / Catmull-Rom clamped 1D kernel weights.
  - 5-line periodic comb scorer (`score_5line_comb`).
  - Chirality log-odds decision rules (`decide_mirror_and_180` with `orientation_ambiguous_180` guardrail).
  - Dot-safe despeckle proximity predicate (`is_protected_augmentation_dot`).
- **WASM SIMD128 Acceleration (`omr-wasm`):** Port the hot inner loops (1/4-scale local median, weighted Delta-E, single-pass Lanczos-3 backward sampler) into `#![no_std]` `omr-wasm` operating directly over the RSAB v1 `imgTileIn` arena (Zero-rAF, bounded loops, `diags(err=0 warn=0 info=0)`).
- **Python Reference & Training Parity:** Wire Stage 0 into `omr/omr_pipeline.py` and add `aged_yellow_foxing`, `photocopy_speckle_dropout`, `rainbow_gradient_bg`, and `rainbow_gradient_ink` stress profiles to `omr/train_tier2a.py`.

---

## 4. Mandatory Acceptance Gates (Before Merging Stage 0)

Every build must pass an automated synthetic + real-photo Stage 0 torture suite:

| Gate | Test Case | Required Metric |
| :--- | :--- | :--- |
| **G1a — Straightness & Compound Skew** | Skewed (`±12°`), compound nested photocopy+camera rotation, sideways (`90°/270°`), and curved/wavy paper (`6 px` arch, `λ >= 12 sp`) | Residual staff-line straightness error `< 0.15 sp` across 100% of staves; outer crooked border ignored |
| **G1b — Deliberate Wave Preservation** | Trill `~~~~`, vibrato/glissando waves (`λ <= 3 sp`), and single wavy graphic line above straight staves | Dewarp field rejects high-frequency/non-coherent waves (`0%` flattening of musical waves) |
| **G2 — Zero Resampling Artifacts** | Low-DPI (`sp = 5 px`) upscaled to `16 px/sp` + rotated `4.3°` | Single-pass resample verified; zero double-edge ringing; stem width variance `< 15%` |
| **G3 — Color & Gradient Invariance** | White-on-black, red-lines/green-notes, diagonal rainbow background, rainbow-fill lines | Staff + notehead recall `>= 98%` vs. clean black-on-white baseline |
| **G4 — Aged & Photocopy Scans** | Yellowed paper + foxing stains + black book-gutter border + toner dust + verso bleed | Gutter rejected `100%`; augmentation dot recall `100%`; false speckle notes `0` |
| **G5 — Short Snippets & Chirality** | 1-measure and 2-beat snippets under `90°`, `180°`, `270°`, `flip_h`, `flip_v` | Mirror detected `100%` when `>= 2` stemmed notes exist; bare symmetric snippet flags `orientation_ambiguous_180 = true` |
| **G6 — Regression Lock** | Existing `score_examples.py` (`18/18`, `140/140`), `test_omr_pipeline.py` (`44/44`), Holly & Ivy photo | Zero regressions on engraved PDFs or smartphone photos |

---

## 5. Mandatory WASM Linear Memory Packing & Zero-Collision Arena Invariant

- **MUST NOT** place Stage 0 tile buffers, WFST decode scratch buffers, or zoom-window arrays at raw `scratchBase` or fixed magic offsets (such as `scratchBase + 65536`) relative to persistent Tier-2a/OMR-64M weights.
- **MUST** allocate all WASM linear memory past `__heap_base` through the two-zone dynamic arena packer (`examples/urtext-studio-wasm/src/wasm_arena_packer_core.rt` / `createLinearArenaPacker` in `omr_wasm_bridge.mjs`):
  - **Persistent Zone** (`[arenaBase .. persistentCursor)`, 16-byte SIMD128 aligned) for model weights and reusable inference arenas.
  - **64-Byte `0xDEADBEEF` Canary Redzone** (`canaryBase = align16(persistentCursor)`) verified fail-closed after every transient frame and persistent inference call.
  - **Transient Frame Zone** (`[align16(canaryBase + 64) .. transientCursor)`) scoped strictly to `beginFrame()` -> `alloc(..., 16)` -> single upfront `commitCapacity()` (zero `memory.grow()` in loops, all `TypedArray` views materialized strictly after growth) -> `finally { frame.end(); }`.
