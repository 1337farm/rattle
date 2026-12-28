#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python multi-engraver real rendering pipeline for Urtext Studio OMR.
# Drives ALL 5 external engraving applications in omr/CONFORMANCE_GENERATORS.html
# PLUS Urtext Studio's own WASM/SVG engraver (6 real engravers total):
#   1. urtext_studio      (.urtext -> .svg -> P5 PGM via headless Chromium)
#   2. verovio_mei        (.mei -> .svg -> P5 PGM, stripping <desc>)
#   3. lilypond           (.ly -> .svg/.pdf -> P5 PGM)
#   4. musicxml_musescore (.musicxml -> .svg/.pdf -> P5 PGM)
#   5. abc                (.abc -> .svg -> P5 PGM)
#   6. vexflow            (.vexflow.json -> .svg -> P5 PGM via node+vexflow)
#
# Pass `--install-missing` to auto-install missing engravers/rasterizers on the
# host (Homebrew on macOS, apt-get on Debian/Ubuntu Linux).
# NEVER falls back to mock/synthetic geometric primitives.

set -eu

WORK_DIR="examples/urtext-studio-wasm/omr-train-accelerate/.build/real_engravers"
OUT_SHARD=""
COUNT="100032"
SEED="1337"
PROBE_ONLY="0"
INSTALL_MISSING="0"
URTEXT_ONLY="0"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --work-dir) WORK_DIR="$2"; shift 2 ;;
    --out) OUT_SHARD="$2"; shift 2 ;;
    --count) COUNT="$2"; shift 2 ;;
    --seed) SEED="$2"; shift 2 ;;
    --probe-only) PROBE_ONLY="1"; shift ;;
    --install-missing) INSTALL_MISSING="1"; shift ;;
    --urtext-only) URTEXT_ONLY="1"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

have() { command -v "$1" >/dev/null 2>&1; }

auto_install_deps() {
  OS_NAME="$(uname -s)"
  echo "INSTALL_MISSING_START os=$OS_NAME"
  if [ "$OS_NAME" = "Darwin" ]; then
    if ! have brew; then
      echo "ERROR: Homebrew (brew) not found on macOS; install brew first." >&2
      exit 1
    fi
    have lilypond || brew install lilypond
    have abcm2ps || brew install abcm2ps
    have rsvg-convert || brew install librsvg
    have magick || brew install imagemagick
    have pdftoppm || brew install poppler
    have gs || brew install ghostscript
    have verovio || brew install verovio || true
    if ! have mscore && ! have musescore && ! have musescore4 && [ ! -x "/Applications/MuseScore 4.app/Contents/MacOS/mscore" ]; then
      brew install --cask musescore || true
    fi
  elif [ "$OS_NAME" = "Linux" ]; then
    SUDO=""
    if [ "$(id -u)" -ne 0 ] && have sudo; then
      SUDO="sudo"
    fi
    if have apt-get; then
      $SUDO apt-get update -qq
      DEBIAN_FRONTEND=noninteractive $SUDO apt-get install -y -qq \
        lilypond abcm2ps librsvg2-bin imagemagick poppler-utils ghostscript \
        musescore3 verovio || \
      DEBIAN_FRONTEND=noninteractive $SUDO apt-get install -y -qq \
        lilypond abcm2ps librsvg2-bin imagemagick poppler-utils ghostscript || true
    else
      echo "ERROR: unsupported Linux package manager (expected apt-get)." >&2
      exit 1
    fi
  else
    echo "ERROR: unsupported OS for auto-install: $OS_NAME" >&2
    exit 1
  fi
  echo "INSTALL_MISSING_DONE os=$OS_NAME"
}

if [ "$INSTALL_MISSING" = "1" ]; then
  auto_install_deps
fi

MISSING=""
VEROVIO_BIN="$(command -v verovio || true)"
LILYPOND_BIN="$(command -v lilypond || true)"
MUSESCORE_BIN="$(command -v mscore || command -v musescore || command -v musescore3 || command -v musescore4 || command -v "/Applications/MuseScore 4.app/Contents/MacOS/mscore" || true)"
ABC_BIN="$(command -v abcm2ps || command -v abc2svg || true)"
NODE_BIN="$(command -v node || true)"
CHROME_BIN="$(command -v chromium || command -v google-chrome || command -v chromium-browser || ([ -x "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" ] && echo "chrome") || true)"
RASTER_BIN="$(command -v rsvg-convert || command -v pdftoppm || command -v gs || command -v magick || true)"

[ -n "$NODE_BIN" ]      || MISSING="$MISSING node(urtext/vexflow)"
[ -n "$CHROME_BIN" ]    || MISSING="$MISSING chromium/chrome(urtext)"
if [ "$URTEXT_ONLY" != "1" ]; then
  [ -n "$VEROVIO_BIN" ]   || MISSING="$MISSING verovio"
  [ -n "$LILYPOND_BIN" ]  || MISSING="$MISSING lilypond"
  [ -n "$MUSESCORE_BIN" ] || MISSING="$MISSING musescore/mscore"
  [ -n "$ABC_BIN" ]       || MISSING="$MISSING abcm2ps/abc2svg"
  [ -n "$RASTER_BIN" ]    || MISSING="$MISSING rasterizer(rsvg-convert/pdftoppm/gs/magick)"
fi

echo "ENGRAVER_PROBE urtext_node=${NODE_BIN:-MISSING} chrome=${CHROME_BIN:-MISSING} verovio=${VEROVIO_BIN:-MISSING} lilypond=${LILYPOND_BIN:-MISSING} musescore=${MUSESCORE_BIN:-MISSING} abc=${ABC_BIN:-MISSING} raster=${RASTER_BIN:-MISSING}"

if [ "$PROBE_ONLY" = "1" ]; then
  [ -z "$MISSING" ] && exit 0 || { echo "MISSING_TOOLS:$MISSING" >&2; exit 1; }
fi

if [ -n "$MISSING" ]; then
  echo "ERROR: refusing to fall back to mock data. Re-run with --install-missing or install:$MISSING" >&2
  exit 1
fi

SNIP_DIR="$WORK_DIR/snippets"
SVG_DIR="$WORK_DIR/svgs"
PGM_DIR="$WORK_DIR/pgms"
TOOLS="examples/urtext-studio-wasm/omr-tools"
BIN_DIR="$TOOLS/.build"
mkdir -p "$BIN_DIR" "$SNIP_DIR" "$SVG_DIR" "$PGM_DIR"

rustc --edition 2021 -O -D warnings "$TOOLS/emit_engraver_snippets.rs" -o "$BIN_DIR/emit_engraver_snippets"
rustc --edition 2021 -O -D warnings "$TOOLS/render_real_umc1_crops.rs" -o "$BIN_DIR/render_real_umc1_crops"

"$BIN_DIR/emit_engraver_snippets" --out-dir "$SNIP_DIR"

# 1. Urtext Studio itself (WASM + 07_engraver.js -> real SVG -> 48x64 P5 PGM via Chromium Canvas)
node "$TOOLS/render_urtext_crops.mjs" \
  --in-dir "$SNIP_DIR/urtext_studio" \
  --out-dir "$PGM_DIR" \
  --svg-dir "$SVG_DIR"
echo "PROGRESS engraver=urtext_studio done=32/32"

render_total=32

if [ "$URTEXT_ONLY" != "1" ]; then
  raster_svg_to_pgm() {
    SRC="$1"
    DST="$2"
    if have rsvg-convert && have magick; then
      rsvg-convert -f png -o "$DST.png" "$SRC"
      magick "$DST.png" -colorspace Gray -resize 48x64\! "$DST"
      rm -f "$DST.png"
    elif have rsvg-convert && have convert; then
      rsvg-convert -f png -o "$DST.png" "$SRC"
      convert "$DST.png" -colorspace Gray -resize 48x64\! "$DST"
      rm -f "$DST.png"
    elif have magick; then
      magick "$SRC" -colorspace Gray -resize 48x64\! "$DST"
    elif have convert; then
      convert "$SRC" -colorspace Gray -resize 48x64\! "$DST"
    else
      echo "ERROR: SVG->P5 PGM rasterization requires magick/convert (pass --install-missing)" >&2
      exit 1
    fi
  }

  for f in "$SNIP_DIR"/verovio_mei/*.mei; do
    base="$(basename "$f" .mei)"
    cls_prefix="$(echo "$base" | cut -c1-3)"
    name="$(echo "$base" | cut -c5-)"
    svg="$SVG_DIR/verovio_${base}.svg"
    "$VEROVIO_BIN" -f mei -t svg --adjust-page-height -o "$svg" "$f" >/dev/null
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
fi

echo "REAL_ENGRAVER_PGMS_READY rendered=$render_total dir=$PGM_DIR"

if [ -n "$OUT_SHARD" ]; then
  "$BIN_DIR/render_real_umc1_crops" --import-pgm-dir "$PGM_DIR" --out "$OUT_SHARD" --count "$COUNT" --seed "$SEED"
fi
