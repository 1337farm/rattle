# Urtext Studio OMR Directive (Remediated — Simple, Shippable Tooling First)

**Status:** Active (`feat/wasm-target`, locked at OMR v13 `9924ef0a3`, 39/39 tests passing)  
**Owner:** Daniel White (`1337farm/rattle`)  
**Updated:** 2026-12-24 (post peer-review / Negative Nancy audit)

## 1. What We Cut (And Why)

This plan deliberately **rejects** four seductive traps that sink solo/small-team OMR projects:

1. **No custom 1-bit / 1.58-bit ternary MoE from scratch.** Building STE quantization + sparse MoE routing + 6 domain experts + custom Rust/WASM LUT kernels is four hard research projects stacked together. Every layer can fail silently while burning weeks of GPU time. Standard **INT8 dense ONNX** works out of the box with browser SIMD today.
2. **No 100–300 MB browser model on Day 1.** Cold-loading 100–300 MB on mobile/cellular kills UX. Start with a **1–5 MB** glyph classifier for Tier 2a; only escalate to larger optional models (50–250 MB) if a hard benchmark proves Tier 1 + 1–5 MB Tier 2a plateaued.
3. **No unverified VLM pseudo-labels feeding training.** With no human tier, training a smaller model on confident VLM hallucinations causes silent model collapse. Supervised training uses **only verifiable ground truth** (Mutopia PD `.ly`/MIDI, OpenScore CC0 `.mxl`, Urtext `05_glyphs.js`, DeepScoresV2). Agents/VLMs are allowed strictly for *offline rule brainstorming*, never as unchecked ground truth.
4. **No blind IMSLP bulk scraping before Mutopia passes.** IMSLP is unlabeled and disallows `/wiki/Special:ImagefromIndex` in `robots.txt`. Mutopia gives **2,124+ LilyPond ground-truth scores** in a single `git clone`. Earn IMSLP complexity only after Mutopia hits >= 90–95%.

## 2. Core Non-Negotiables (Kept)

- **Fully automatic pipeline** (no human-in-the-loop tier unless strictly unavoidable).
- **Relational anchors only** (`staff_index`, `measure_index`, `note_index_in_measure`) — zero raw pixel coordinates in `.urtext`.
- **Custom vector glyphs (`05_glyphs.js`)** — no Bravura/SMuFL font lock-in.
- **Preserve vertical pitch geometry** — never squash measure strips into squares, never apply vertical flips/blind vertical crops; keep explicit staff-line distance info (`sp`-normalized).
- **Split train / val / test by composer + edition**, never randomly by measure (prevents font/paper leakage).
- **Explicit `NONE` / `TEXT` hard-negative class (20–30% of crops)** so lyric letters (`p`, `f`, `b`), dust, footers, and broken barlines don't trigger false symbols.

## 3. The 4-Step Pragmatic Plan (Simplest Tooling That Wins)

### Step 1 — Build the Ground-Truth Scoreboard (Zero ML)
- Clone **Mutopia Project PD/CC0** subset (20–50 diverse scores from `BENCHMARK_SETS.md`, excluding CC BY-SA from distributed weights).
- Render clean PDFs + generate degraded variants (`clean`, `cutoff`, `blurry`, `overlapping`, `staff_cut`, `skew_warp`, `lighting_bleed`, `ink_spread_fade`, `low_res_jpeg`).
- Score `omr_pipeline.py` automatically against true pitch/rhythm/barline/clef counts. **No model training before this scoreboard runs.**

### Step 2 — Fix the Top 3 Measured CV Bugs
- Fix whatever the Step 1 scoreboard actually flags (usually boring deterministic bugs in beaming, rests, chords, or C-clefs—not missing neural nets).

### Step 3 — One Boring Dense INT8 Glyph Classifier (Tier 2a, 1–5 MB ONNX)
- **Architecture:** Single small dense CNN (MobileNet-tiny / ResNet-tiny), **no MoE, no ternary, no custom WASM kernels**.
- **Classes (~20–35):** clefs (`treble`, `bass`, `alto`, `tenor`), accidentals (`#`, `b`, `n`, `##`, `bb`), dynamics (`ppp`–`fff`), rests, flags, digits (`0–9`), `C`, `C/`, and **`NONE`/`TEXT`** (20–30%).
- **Volume:** **500–2,000 crops/class** (~15k–60k total) spanning **Urtext `05_glyphs.js`**, **Mutopia PD**, and **DeepScoresV2**, balanced across all 9 degradation tags.
- **Runtime:** Standard **INT8 ONNX Runtime Web** (native WASM SIMD), invoked *only* on items flagged by `triage_uncertain_elements` (`low_note_conf`, `low_dynamic_conf`, `rare_double_accidental`).
- **Training cost:** **5–30 min** on a single consumer GPU (or ~15–45 min CPU).

### Step 4 — Escalation Gate (Only If Step 3 Plateaus)
Only consider a larger measure-level model (dense INT4/INT8 CRNN or LoRA fine-tuned small VLM, 50–250 MB) if Step 1+3 still fail **>10%** of measures on clean/degraded Mutopia or curated IMSLP stress pages due to dense polyphony, cross-staff beams, or handwriting. If that happens:
- Train on **OpenScore (CC0) + PDMX + Mutopia PD** (paired scan-vs-clean consistency where available, e.g., IMSLP Brahms `#84694`/`#84695`, Liszt `#156881`/`#156882`, Ravel `#246875`/`#246876`).
- Run *only* on `suggested_tier == "tier2b_measure_vlm"` crops, never the whole page.
- Score outputs with a deterministic **Urtext parser + meter-sum check** (`03_parser.js` equivalent).
- **Revisit trigger for custom 1.58-bit ternary MoE:** Only if a proven dense INT8/INT4 model exceeds your target deployment size/latency budget *and* you have >= 250k verified, license-clean measure pairs.

## 4. Required Degradation Tag Taxonomy

| Tag | Description | Share |
| --- | --- | --- |
| `clean` | Crisp vector / high-DPI render | 20% |
| `overlapping` | Colliding slurs, stems, beams, adjacent notes, lyrics, barlines | 15% |
| `blurry` | Gaussian / motion / phone-defocus blur | 12% |
| `staff_cut` | Gaps left by staff-line removal | 12% |
| `cutoff` | 10–35% edge truncation | 10% |
| `skew_warp` | ±8° tilt, perspective, sinusoidal page curl | 10% |
| `lighting_bleed` | Phone shadows, foxing tint, reverse-page bleed-through | 10% |
| `ink_spread_fade` | Ink bleed (dilation) vs. 2-pt filter dropout (erosion) | 7% |
| `low_res_jpeg` | Downscale + JPEG compression ringing | 4% |

## 5. License Red Lines

- **Distributed WASM weights:** PD / CC0 / compatible CC-BY only (**Mutopia PD**, **OpenScore CC0**, **Urtext `05_glyphs.js`**; verify DeepScoresV2 Zenodo clause before shipping).
- **Local eval only:** **CC BY-SA** (e.g., Rachmaninoff `id=1958`), **MUSCIMA++** (`CC-BY-NC-SA 4.0`).
- **IMSLP:** Filter **per file ID** for PD across US (<= 1930) & EU (author d. <= 1955); Stravinsky *Rite of Spring* is `Non-PD EU` until 2042.
