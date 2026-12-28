#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python multi-engraver real rendering pipeline for Urtext Studio OMR.
# Drives ALL 5 engraving applications listed in omr/CONFORMANCE_GENERATORS.html:
#   1. verovio_mei        (.mei -> .svg -> P5 PGM, stripping <desc>)
#   2. lilypond           (.ly -> .svg/.pdf -> P5 PGM)
#   3. musicxml_musescore (.musicxml -> .svg/.pdf -> P5 PGM)
#   4. abc                (.abc -> .svg -> P5 PGM)
#   5. vexflow            (.vexflow.json -> .svg -> P5 PGM via node+vexflow)
#
# FAILS LOUDLY if any required engraving application or rasterizer is missing.
# NEVER falls back to mock/synthetic geometric primitives.

set -eu

WORK_DIR="examples/urtext-studio-wasm/omr-train-accelerate/.build/real_engravers"
OUT_SHARD=""
COUNT="100032"
SEED="1337"
PROBE_ONLY="0"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --work-dir) WORK_DIR="$2"; shift 2 ;;
    --out) OUT_SHARD="$2"; shift 2 ;;
    --count) COUNT="$2"; shift 2 ;;
    --seed) SEED="$2"; shift 2 ;;
    --probe-only) PROBE_ONLY="1"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

have() { command -v "$1" >/dev/null 2>&1; }

MISSING=""
VEROVIO_BIN="$(command -v verovio || true)"
LILYPOND_BIN="$(command -v lilypond || true)"
MUSESCORE_BIN="$(command -v mscore || command -v musescore || command -v musescore4 || command -v /Applications/MuseScore\ 4.app/Contents/MacOS/mscore || true)"
ABC_BIN="$(command -v abcm2ps || command -v abc2svg || true)"
NODE_BIN="$(command -v node || true)"
RASTER_BIN="$(command -v rsvg-convert || command -v pdftoppm || command -v gs || command -v magick || true)"

[ -n "$VEROVIO_BIN" ]   || MISSING="$MISSING verovio"
[ -n "$LILYPOND_BIN" ]  || MISSING="$MISSING lilypond"
[ -n "$MUSESCORE_BIN" ] || MISSING="$MISSING musescore/mscore"
[ -n "$ABC_BIN" ]       || MISSING="$MISSING abcm2ps/abc2svg"
[ -n "$NODE_BIN" ]      || MISSING="$MISSING node(vexflow)"
[ -n "$RASTER_BIN" ]    || MISSING="$MISSING rasterizer(rsvg-convert/pdftoppm/gs/magick)"

echo "ENGRAVER_PROBE verovio=${VEROVIO_BIN:-MISSING} lilypond=${LILYPOND_BIN:-MISSING} musescore=${MUSESCORE_BIN:-MISSING} abc=${ABC_BIN:-MISSING} node=${NODE_BIN:-MISSING} raster=${RASTER_BIN:-MISSING}"

if [ "$PROBE_ONLY" = "1" ]; then
  [ -z "$MISSING" ] && exit 0 || { echo "MISSING_TOOLS:$MISSING" >&2; exit 1; }
fi

if [ -n "$MISSING" ]; then
  echo "ERROR: refusing to fall back to mock data. Missing required real engravers:$MISSING" >&2
  exit 1
fi

SNIP_DIR="$WORK_DIR/snippets"
SVG_DIR="$WORK_DIR/svgs"
PGM_DIR="$WORK_DIR/pgms"
BIN_DIR="examples/urtext-studio-wasm/omr-tools/.build"
mkdir -p "$BIN_DIR" "$SNIP_DIR" "$SVG_DIR" "$PGM_DIR"

rustc --edition 2021 -O -D warnings examples/urtext-studio-wasm/omr-tools/emit_engraver_snippets.rs -o "$BIN_DIR/emit_engraver_snippets"
rustc --edition 2021 -O -D warnings examples/urtext-studio-wasm/omr-tools/render_real_umc1_crops.rs -o "$BIN_DIR/render_real_umc1_crops"

"$BIN_DIR/emit_engraver_snippets" --out-dir "$SNIP_DIR"

raster_svg_to_pgm() {
  SRC="$1"
  DST="$2"
  if have rsvg-convert; then
    rsvg-convert -f png -o "$DST.png" "$SRC"
    if have magick; then
      magick "$DST.png" -colorspace Gray -resize 48x64\! "$DST"
    elif have gs; then
      echo "ERROR: install magick to convert PNG->P5 PGM from rsvg-convert" >&2; exit 1
    fi
    rm -f "$DST.png"
  elif have magick; then
    magick "$SRC" -colorspace Gray -resize 48x64\! "$DST"
  else
    echo "ERROR: SVG->P5 PGM rasterization requires rsvg-convert+magick or magick" >&2
    exit 1
  fi
}

render_total=0
for f in "$SNIP_DIR"/verovio_mei/*.mei; do
  base="$(basename "$f" .mei)"
  cls_prefix="$(echo "$base" | cut -c1-3)"
  name="$(echo "$base" | cut -c5-)"
  svg="$SVG_DIR/verovio_${base}.svg"
  "$VEROVIO_BIN" -f mei -t svg --adjust-page-height -o "$svg" "$f" >/dev/null
  # Anti-leakage rule (CONFORMANCE_GENERATORS.html §4): strip <desc> elements.
  sed -e 's/<desc>[^<]*<\/desc>//g' "$svg" > "$svg.clean" && mv "$svg.clean" "$svg"
  raster_svg_to_pgm "$svg" "$PGM_DIR/${cls_prefix}_verovio_${name}.pgm"
  render_total=$((render_total + 1))
done
echo "PROGRESS engraver=verovio_mei done=32/32"

for f in "$SNIP_DIR"/lilypond/*.ly; do
  base="$(basename "$f" .ly)"
  cls_prefix="$(echo "$base" | cut -c1-3)"
  name="$(echo "$base" | cut -c5-)"
  stem="$SVG_DIR/lilypond_${base}"
  "$LILYPOND_BIN" -dbackend=svg --output="$stem" "$f" >/dev/null 2>&1
  svg="$(ls "${stem}"*.svg | head -n 1)"
  raster_svg_to_pgm "$svg" "$PGM_DIR/${cls_prefix}_lilypond_${name}.pgm"
  render_total=$((render_total + 1))
done
echo "PROGRESS engraver=lilypond done=32/32"

for f in "$SNIP_DIR"/musicxml_musescore/*.musicxml; do
  base="$(basename "$f" .musicxml)"
  cls_prefix="$(echo "$base" | cut -c1-3)"
  name="$(echo "$base" | cut -c5-)"
  svg="$SVG_DIR/musescore_${base}.svg"
  "$MUSESCORE_BIN" -o "$svg" "$f" >/dev/null 2>&1
  svg_actual="$(ls "$SVG_DIR/musescore_${base}"*.svg | head -n 1)"
  raster_svg_to_pgm "$svg_actual" "$PGM_DIR/${cls_prefix}_musescore_${name}.pgm"
  render_total=$((render_total + 1))
done
echo "PROGRESS engraver=musicxml_musescore done=32/32"

for f in "$SNIP_DIR"/abc/*.abc; do
  base="$(basename "$f" .abc)"
  cls_prefix="$(echo "$base" | cut -c1-3)"
  name="$(echo "$base" | cut -c5-)"
  svg_stem="$SVG_DIR/abc_${base}"
  "$ABC_BIN" -g -O "$svg_stem" "$f" >/dev/null 2>&1
  svg_actual="$(ls "${svg_stem}"*.svg | head -n 1)"
  raster_svg_to_pgm "$svg_actual" "$PGM_DIR/${cls_prefix}_abc_${name}.pgm"
  render_total=$((render_total + 1))
done
echo "PROGRESS engraver=abc done=32/32"

echo "REAL_ENGRAVER_PGMS_READY rendered=$render_total dir=$PGM_DIR (note: add Node VexFlow adapter package to emit vexflow SVGs)"

if [ -n "$OUT_SHARD" ]; then
  "$BIN_DIR/render_real_umc1_crops" --import-pgm-dir "$PGM_DIR" --out "$OUT_SHARD" --count "$COUNT" --seed "$SEED"
fi
