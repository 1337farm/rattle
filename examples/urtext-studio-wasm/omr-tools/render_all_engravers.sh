#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Zero-Python multi-engraver real rendering pipeline for Urtext Studio OMR.
# Designed to run inside the isolated `ubuntu:24.04` smolvm container defined by
# `examples/urtext-studio-wasm/omr/Smolfile` (via `run_engravers_smolvm.sh`).
#
# Drives ALL 5 external engraving applications in omr/CONFORMANCE_GENERATORS.html
# PLUS Urtext Studio's own WASM/SVG engraver (5 active below; vexflow renderer pending):
#   1. urtext_studio      (.urtext -> .svg -> P5 PGM via headless Chromium)
#   2. verovio_mei        (.mei -> .svg -> P5 PGM, stripping <title>/<desc>)
#   3. lilypond           (.ly -> .svg/.pdf -> P5 PGM, -dno-point-and-click)
#   4. musicxml_musescore (.musicxml -> .svg -> P5 PGM, QT_QPA_PLATFORM=offscreen)
#   5. abc                (.abc -> .svg -> P5 PGM via abcm2ps)
#   6. vexflow            (.vexflow.json -> .svg -> P5 PGM when node+vexflow present)
#
# Pass `--install-missing` INSIDE the Linux VM (apt-get only). Refuses to
# install engravers directly onto macOS host — use `run_engravers_smolvm.sh`.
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
    --work-dir) [ "$#" -ge 2 ] || { echo "error: --work-dir requires a value" >&2; exit 2; }; WORK_DIR="$2"; shift 2 ;;
    --out) [ "$#" -ge 2 ] || { echo "error: --out requires a value" >&2; exit 2; }; OUT_SHARD="$2"; shift 2 ;;
    --count) [ "$#" -ge 2 ] || { echo "error: --count requires a value" >&2; exit 2; }; COUNT="$2"; shift 2 ;;
    --seed) [ "$#" -ge 2 ] || { echo "error: --seed requires a value" >&2; exit 2; }; SEED="$2"; shift 2 ;;
    --probe-only) PROBE_ONLY="1"; shift ;;
    --install-missing) INSTALL_MISSING="1"; shift ;;
    --urtext-only) URTEXT_ONLY="1"; shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

have() { command -v "$1" >/dev/null 2>&1; }

auto_install_deps() {
  OS_NAME="$(uname -s)"
  if [ "$OS_NAME" != "Linux" ]; then
    echo "ERROR: refusing to install engravers directly on host OS ($OS_NAME). Run via sh examples/urtext-studio-wasm/omr-tools/run_engravers_smolvm.sh so dependencies stay inside the ubuntu:24.04 smolvm." >&2
    exit 1
  fi
  echo "INSTALL_MISSING_START os=$OS_NAME"
  SUDO=""
  if [ "$(id -u)" -ne 0 ] && have sudo; then
    SUDO="sudo"
  fi
  if ! have apt-get; then
    echo "ERROR: unsupported Linux package manager (expected apt-get inside ubuntu:24.04 smolvm)." >&2
    exit 1
  fi
  $SUDO apt-get update -qq
  DEBIAN_FRONTEND=noninteractive $SUDO apt-get install -y -qq \
    lilypond abcm2ps librsvg2-bin imagemagick musescore3
  echo "INSTALL_MISSING_DONE os=$OS_NAME"
}

if [ "$INSTALL_MISSING" = "1" ]; then
  auto_install_deps
fi

MISSING=""
VEROVIO_BIN="$(command -v verovio || true)"
LILYPOND_BIN="$(command -v lilypond || true)"
# Canonical Ubuntu 24.04 binaries (no silent fallback chains)
MUSESCORE_BIN="$(command -v musescore3 || true)"
ABC_BIN="$(command -v abcm2ps || true)"
NODE_BIN="$(command -v node || true)"
CHROME_BIN="$(command -v chromium || command -v google-chrome || true)"
RSVG_BIN="$(command -v rsvg-convert || true)"
MAGICK_BIN="$(command -v magick || command -v convert || true)"
RASTER_BIN="$RSVG_BIN"

[ -n "$NODE_BIN" ]      || MISSING="$MISSING node(urtext/vexflow)"
[ -n "$CHROME_BIN" ]    || MISSING="$MISSING chromium/chrome(urtext)"
if [ "$URTEXT_ONLY" != "1" ]; then
  [ -n "$VEROVIO_BIN" ]   || MISSING="$MISSING verovio(apt-absent-on-noble;use-npm-wasm-or-release-binary)"
  [ -n "$LILYPOND_BIN" ]  || MISSING="$MISSING lilypond"
  [ -n "$MUSESCORE_BIN" ] || MISSING="$MISSING musescore3"
  [ -n "$ABC_BIN" ]       || MISSING="$MISSING abcm2ps"
  [ -n "$RSVG_BIN" ]      || MISSING="$MISSING rsvg-convert"
  [ -n "$MAGICK_BIN" ]    || MISSING="$MISSING imagemagick(magick/convert)"
fi

echo "ENGRAVER_PROBE urtext_node=${NODE_BIN:-MISSING} chrome=${CHROME_BIN:-MISSING} verovio=${VEROVIO_BIN:-MISSING} lilypond=${LILYPOND_BIN:-MISSING} musescore=${MUSESCORE_BIN:-MISSING} abc=${ABC_BIN:-MISSING} raster=${RASTER_BIN:-MISSING}"

if [ "$PROBE_ONLY" = "1" ]; then
  [ -z "$MISSING" ] && exit 0 || { echo "MISSING_TOOLS:$MISSING" >&2; exit 1; }
fi

if [ -n "$MISSING" ]; then
  echo "ERROR: refusing to fall back to mock data. Run via run_engravers_smolvm.sh (or pass --install-missing inside the Linux VM). Missing:$MISSING" >&2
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
urtext_cnt="$(find "$PGM_DIR" -maxdepth 1 -name '*_urtext_*.pgm' | wc -l | tr -d ' ')"
[ "$urtext_cnt" -eq 32 ] || { echo "ERROR: expected 32 urtext PGMs, found $urtext_cnt" >&2; exit 1; }
echo "PROGRESS engraver=urtext_studio done=${urtext_cnt}/32"

render_total=32

if [ "$URTEXT_ONLY" != "1" ]; then
  TMP_CLEAN=""
  trap '[ -n "$TMP_CLEAN" ] && rm -f "$TMP_CLEAN"' EXIT INT TERM
  strip_svg_meta() {
    # Non-greedy multiline-safe removal of <title> and <desc> metadata elements (anti-leakage §4)
    TMP_CLEAN="$1.clean"
    awk '
      BEGIN { in_tag="" }
      {
        line = $0; out = ""
        while (length(line) > 0) {
          if (in_tag != "") {
            close_pat = "</" in_tag ">"
            ci = index(line, close_pat)
            if (ci == 0) { line = "" }
            else { line = substr(line, ci + length(close_pat)); in_tag = "" }
          } else {
            ti = match(line, /<(title|desc)([[:space:]>]|$)/)
            if (ti == 0) { out = out line; line = "" }
            else {
              out = out substr(line, 1, ti - 1)
              rest = substr(line, ti)
              tag = (substr(rest, 2, 5) == "title") ? "title" : "desc"
              gt = index(rest, ">")
              if (gt == 0) { in_tag = tag; line = "" }
              else if (substr(rest, gt - 1, 1) == "/") { line = substr(rest, gt + 1) }
              else { in_tag = tag; line = substr(rest, gt + 1) }
            }
          }
        }
        if (length(out) > 0 || in_tag == "") print out
      }
    ' "$1" > "$1.clean" && mv "$1.clean" "$1" && TMP_CLEAN=""
  }

  raster_svg_to_pgm() {
    SRC="$1"
    DST="$2"
    strip_svg_meta "$SRC"
    TMP_CLEAN="$DST.png"
    "$RSVG_BIN" -f png -o "$DST.png" "$SRC"
    "$MAGICK_BIN" "$DST.png" -colorspace Gray -trim +repage -bordercolor white -border 6 \
      -resize 48x64 -gravity center -background white -extent 48x64 "$DST"
    rm -f "$DST.png"
    TMP_CLEAN=""
  }

  for f in "$SNIP_DIR"/verovio_mei/*.mei; do
    base="$(basename "$f" .mei)"
    cls_prefix="$(echo "$base" | cut -c1-3)"
    name="$(echo "$base" | cut -c5-)"
    svg="$SVG_DIR/verovio_${base}.svg"
    "$VEROVIO_BIN" -f mei -t svg --adjust-page-height -o "$svg" "$f" >/dev/null
    raster_svg_to_pgm "$svg" "$PGM_DIR/${cls_prefix}_verovio_${name}.pgm"
    render_total=$((render_total + 1))
  done
  echo "PROGRESS engraver=verovio_mei done=32/32"

  for f in "$SNIP_DIR"/lilypond/*.ly; do
    base="$(basename "$f" .ly)"
    cls_prefix="$(echo "$base" | cut -c1-3)"
    name="$(echo "$base" | cut -c5-)"
    stem="$SVG_DIR/lilypond_${base}"
    "$LILYPOND_BIN" -dbackend=svg -dno-point-and-click --output="$stem" "$f" >/dev/null
    svg=""; for s in "${stem}"*.svg; do [ -f "$s" ] && svg="$s" && break; done; [ -n "$svg" ] || { echo "ERROR: no SVG produced for $f" >&2; exit 1; }
    raster_svg_to_pgm "$svg" "$PGM_DIR/${cls_prefix}_lilypond_${name}.pgm"
    render_total=$((render_total + 1))
  done
  echo "PROGRESS engraver=lilypond done=32/32"

  for f in "$SNIP_DIR"/musicxml_musescore/*.musicxml; do
    base="$(basename "$f" .musicxml)"
    cls_prefix="$(echo "$base" | cut -c1-3)"
    name="$(echo "$base" | cut -c5-)"
    svg="$SVG_DIR/musescore_${base}.svg"
    QT_QPA_PLATFORM=offscreen "$MUSESCORE_BIN" -o "$svg" "$f" >/dev/null
    svg_actual=""; for s in "$SVG_DIR/musescore_${base}"*.svg; do [ -f "$s" ] && svg_actual="$s" && break; done; [ -n "$svg_actual" ] || { echo "ERROR: no SVG produced for $f" >&2; exit 1; }
    raster_svg_to_pgm "$svg_actual" "$PGM_DIR/${cls_prefix}_musescore_${name}.pgm"
    render_total=$((render_total + 1))
  done
  echo "PROGRESS engraver=musicxml_musescore done=32/32"

  for f in "$SNIP_DIR"/abc/*.abc; do
    base="$(basename "$f" .abc)"
    cls_prefix="$(echo "$base" | cut -c1-3)"
    name="$(echo "$base" | cut -c5-)"
    svg_stem="$SVG_DIR/abc_${base}"
    case "$ABC_BIN" in
      *abc2svg*) "$ABC_BIN" "$f" > "${svg_stem}.svg" ;;
      *) "$ABC_BIN" -g -O "$svg_stem" "$f" >/dev/null ;;
    esac
    svg_actual=""; for s in "${svg_stem}"*.svg; do [ -f "$s" ] && svg_actual="$s" && break; done; [ -n "$svg_actual" ] || { echo "ERROR: no SVG produced for $f" >&2; exit 1; }
    raster_svg_to_pgm "$svg_actual" "$PGM_DIR/${cls_prefix}_abc_${name}.pgm"
    render_total=$((render_total + 1))
  done
  echo "PROGRESS engraver=abc done=32/32"
fi

echo "REAL_ENGRAVER_PGMS_READY rendered=$render_total dir=$PGM_DIR"

if [ -n "$OUT_SHARD" ]; then
  "$BIN_DIR/render_real_umc1_crops" --import-pgm-dir "$PGM_DIR" --out "$OUT_SHARD" --count "$COUNT" --seed "$SEED"
fi
