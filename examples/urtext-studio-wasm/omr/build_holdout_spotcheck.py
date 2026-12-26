#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Build a standalone Canvas spot-check web app for the unseen holdout split.

Reads the `--holdout-json` written by `train_tier2a_torch.py` (detected model
label vs asserted dataset label, confidence, and 64x48 ink crops) and emits a
single offline HTML file. Each crop is painted on a canvas at 4x zoom with
pixelated scaling, so label mistakes are visible at a glance.

Usage:
  python3 examples/urtext-studio-wasm/omr/build_holdout_spotcheck.py \
      --holdout-json examples/urtext-studio-wasm/omr/weights/tier2a_holdout_predictions.json \
      --out examples/urtext-studio-wasm/omr/weights/holdout_spotcheck.html
"""

from __future__ import annotations

import argparse
import json
import os


def render_html(data: dict, out_path: str) -> None:
    payload = json.dumps(data, separators=(",", ":"))
    html = r"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Tier-2a Holdout Spot-Check</title>
<style>
  body{margin:0;background:#14171c;color:#e8edf2;font:14px/1.45 system-ui,-apple-system,sans-serif;padding:18px;}
  .wrap{max-width:1080px;margin:0 auto;}
  .top{display:flex;flex-wrap:wrap;gap:10px;justify-content:space-between;align-items:center;margin-bottom:12px;}
  .stats{color:#b8c2d0;font-size:12px;}
  .bar{display:flex;gap:8px;flex-wrap:wrap;align-items:center;margin-bottom:12px;}
  button,select{background:#28303d;color:#e8edf2;border:1px solid #3e4a5d;border-radius:6px;padding:6px 10px;font-size:12px;cursor:pointer;}
  button:hover{background:#344054;}
  button.primary{background:#2b6cb0;border-color:#3b82f6;color:#fff;}
  .card{background:#1d222a;border:1px solid #2f3744;border-radius:10px;padding:16px;}
  .row{display:flex;gap:18px;flex-wrap:wrap;align-items:flex-start;}
  canvas.crop{width:256px;height:192px;image-rendering:pixelated;border:1px solid #3c4657;border-radius:6px;background:#000;}
  .meta{flex:1;min-width:240px;font-size:13px;color:#b8c2d0;}
  .meta b{color:#fff;}
  .ok{color:#34d399;}
  .bad{color:#f87171;}
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(168px,1fr));gap:10px;margin-top:16px;}
  .tile{background:#181d24;border:1px solid #2f3744;border-radius:8px;padding:8px;cursor:pointer;}
  .tile.active{outline:2px solid #3b82f6;}
  .tile canvas{width:128px;height:96px;image-rendering:pixelated;display:block;margin-bottom:6px;border-radius:4px;}
  .tile .l{font-size:11px;color:#b8c2d0;}
  .tile .l b{color:#fff;}
</style>
</head>
<body>
<div class="wrap">
  <div class="top">
    <strong>Tier-2a Holdout Spot-Check (unseen holdout split)</strong>
    <span class="stats" id="stats"></span>
  </div>
  <div class="bar">
    <select id="filter">
      <option value="all">All items</option>
      <option value="mismatch">Mismatches only</option>
      <option value="match">Matches only</option>
      <option value="hard">Hard classes only</option>
      <option value="hard_mismatch">Hard-class mismatches</option>
    </select>
    <button id="prev" type="button">Prev (&larr;)</button>
    <button id="next" type="button">Next (&rarr;)</button>
    <span class="stats" id="pos"></span>
  </div>
  <div class="card">
    <div class="row">
      <canvas id="zoom" class="crop" width="256" height="192"></canvas>
      <div class="meta">
        <div>Asserted label: <b id="m-assert"></b></div>
        <div>Detected label: <b id="m-detect"></b></div>
        <div>Confidence: <b id="m-conf"></b></div>
        <div>Verdict: <b id="m-verdict"></b></div>
        <div>Split: <b id="m-split"></b></div>
        <div style="margin-top:8px;color:#8692a4;">Canvas renders the 64x48 ink crop at 4x nearest-neighbor zoom.</div>
      </div>
    </div>
    <div class="grid" id="grid"></div>
  </div>
</div>
<script>
const DATA = __PAYLOAD__;
const items = DATA.items || [];
const HARD = new Set(DATA.hard_classes || []);
const imgCache = {};
let idx = 0;
let view = [];

function el(id){ return document.getElementById(id); }
function loadImg(it){
  if (imgCache[it.png_b64]) return Promise.resolve(imgCache[it.png_b64]);
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => { imgCache[it.png_b64] = img; resolve(img); };
    img.src = 'data:image/png;base64,' + it.png_b64;
  });
}
function drawCrop(canvas, img){
  const ctx = canvas.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  const off = document.createElement('canvas');
  off.width = img.width; off.height = img.height;
  const octx = off.getContext('2d');
  // Stored crops are ink-bright on dark. Flip to dark ink on light paper for review.
  octx.drawImage(img, 0, 0);
  const src = octx.getImageData(0, 0, img.width, img.height);
  const d = src.data;
  for (let i = 0; i < d.length; i += 4){
    const v = 255 - d[i];
    d[i] = v; d[i+1] = v; d[i+2] = v; d[i+3] = 255;
  }
  octx.putImageData(src, 0, 0);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(off, 0, 0, canvas.width, canvas.height);
}
function applyFilter(){
  const f = el('filter').value;
  view = items.filter(it => {
    if (f === 'mismatch') return !it.correct;
    if (f === 'match') return it.correct;
    if (f === 'hard') return HARD.has(it.asserted);
    if (f === 'hard_mismatch') return HARD.has(it.asserted) && !it.correct;
    return true;
  });
  idx = 0;
  renderGrid();
  renderCurrent();
}
function renderStats(){
  const total = items.length;
  const correct = items.filter(it => it.correct).length;
  el('stats').textContent = total + ' sampled holdout crops | ' + correct + ' match (' +
    (total ? (100 * correct / total).toFixed(1) : '0.0') + '%) | holdout total ' + DATA.holdout_crops;
}
async function renderCurrent(){
  if (!view.length){
    el('pos').textContent = '0 / 0';
    el('zoom').getContext('2d').clearRect(0, 0, 256, 192);
    return;
  }
  const it = view[idx];
  el('pos').textContent = (idx + 1) + ' / ' + view.length;
  const img = await loadImg(it);
  drawCrop(el('zoom'), img);
  el('m-assert').textContent = it.asserted;
  el('m-detect').textContent = it.detected;
  el('m-conf').textContent = (it.confidence * 100).toFixed(1) + '%';
  const v = el('m-verdict');
  v.textContent = it.correct ? 'MATCH' : 'MISMATCH';
  v.className = it.correct ? 'ok' : 'bad';
  el('m-split').textContent = it.split;
  document.querySelectorAll('#grid .tile').forEach((t, i) => {
    t.classList.toggle('active', i === idx);
  });
}
async function renderGrid(){
  const grid = el('grid');
  grid.innerHTML = '';
  for (let i = 0; i < view.length; i++){
    const it = view[i];
    const tile = document.createElement('div');
    tile.className = 'tile';
    const c = document.createElement('canvas');
    c.width = 128; c.height = 96;
    const l1 = document.createElement('div');
    l1.className = 'l';
    l1.innerHTML = 'asserted: <b>' + it.asserted + '</b>';
    const l2 = document.createElement('div');
    l2.className = 'l';
    l2.innerHTML = 'detected: <b class="' + (it.correct ? 'ok' : 'bad') + '">' + it.detected + '</b>';
    tile.appendChild(c); tile.appendChild(l1); tile.appendChild(l2);
    tile.addEventListener('click', () => { idx = i; renderCurrent(); });
    grid.appendChild(tile);
    loadImg(it).then(img => drawCrop(c, img));
  }
}
el('filter').addEventListener('change', applyFilter);
el('prev').addEventListener('click', () => { if (view.length){ idx = (idx - 1 + view.length) % view.length; renderCurrent(); } });
el('next').addEventListener('click', () => { if (view.length){ idx = (idx + 1) % view.length; renderCurrent(); } });
document.addEventListener('keydown', e => {
  if (e.key === 'ArrowLeft'){ if (view.length){ idx = (idx - 1 + view.length) % view.length; renderCurrent(); } }
  else if (e.key === 'ArrowRight'){ if (view.length){ idx = (idx + 1) % view.length; renderCurrent(); } }
});
renderStats();
applyFilter();
</script>
</body>
</html>
""".replace("__PAYLOAD__", payload)
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(html)


def main() -> int:
    ap = argparse.ArgumentParser(description="Build Canvas spot-check HTML from holdout predictions JSON")
    ap.add_argument("--holdout-json", required=True, help="JSON written by train_tier2a_torch.py --holdout-json")
    ap.add_argument("--out", required=True, help="Output HTML path")
    args = ap.parse_args()
    with open(args.holdout_json, "r", encoding="utf-8") as f:
        data = json.load(f)
    render_html(data, args.out)
    print(f"HOLDOUT SPOTCHECK OK: {len(data.get('items', []))} items -> {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
