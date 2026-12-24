# Urtext Studio Optical Music Recognition (OMR) v1

Command-line pipeline converting sheet music images (PDF rasterizations, scans, smartphone camera photos, and handwritten drafts) into editable **Urtext Studio DSL**, structured JSON reports, and color-coded visual QA overlays.

## Input Modes

| Mode | Best For | Preprocessing & Heuristics |
| --- | --- | --- |
| `engraved` | Crisp PDF exports, digital scans | Otsu binarization, tight deskew (`±3°`), vertical-run-preserving staff removal |
| `camera` | Smartphone / tablet photos | Morphological shadow normalization, NLM denoising, adaptive Gaussian threshold, deskew (`±8°`) |
| `handwritten` | Pencil / pen drafts, wavy staves | CLAHE contrast boost, gentle gap-closing, wider peak tolerance, explicit low-confidence warnings |

## Usage

```bash
python3 omr_pipeline.py input.png \
  --mode engraved \
  --clef bass \
  --out score.urtext \
  --json report.json \
  --debug-overlay overlay.png
```

## Outputs

- **`.urtext`**: Ready-to-load Urtext Studio DSL (`title:`, `clef:`, `V1:` measures separated by `|`).
- **`.json`**: Stave geometry (`y_lines`, `staff_space`, `barlines_x`), skew angle, note detections, per-note confidence (`0.0–1.0`), and review warnings.
- **`overlay.png`**: Visual QA overlay — cyan staff lines, orange barlines, and detected noteheads colored green (`>= 0.75`), amber (`0.50–0.74`), or red (`< 0.50`).

## Current v1 Scope & Roadmap

- **Implemented in v1:** skew recovery, 5-line staff detection (including short final systems), barline segmentation, filled notehead detection (morphological opening), hollow notehead detection (`RETR_CCOMP` interior hole contours), diatonic pitch mapping across 9 clefs, optional Tesseract title OCR, and honest confidence scoring.
- **Planned next phases:** key signature / accidental recognition (`#`, `b`, `n`), beam / flag / tuplet / dot rhythm decoding (8th/16th/dotted durations), multi-staff polyphony & system brace grouping, and a quantized neural-OMR model (ONNX/WASM) for dense engraved scores and cursive handwritten notation.

## Regression Test

```bash
python3 test_omr_pipeline.py
```

*License: `LicenseRef-DanielWhite-Mandatory-Attribution-1.0` (`https://github.com/1337farm/licensing`)*
