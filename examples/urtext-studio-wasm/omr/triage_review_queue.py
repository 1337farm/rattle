#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Small-batch active-learning triage queue generator (zero scraping).

Takes 1 to a few local PDF scores (e.g., curated PD IMSLP or Mutopia PDFs),
runs classical CV (`omr_v2_preprocess.py`), scores uncertain crops, and emits a
single self-contained offline HTML review page where a human confirms or
corrects labels with keyboard hotkeys and exports verified `labels.json`.

Usage:
  python3 examples/urtext-studio-wasm/omr/triage_review_queue.py \
      --pdfs /tmp/mutopia_pd/mutopia_685.pdf \
      --max-items 60 \
      --out /tmp/review_queue.html
"""

from __future__ import annotations

import argparse
import base64
import glob
import json
import os
import subprocess
import sys
import tempfile
from typing import Dict, List, Optional, Tuple

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import omr_v2_preprocess as op  # noqa: E402
import tier2a_model as tm  # noqa: E402


def _crop_png_b64(gray: np.ndarray, cx: float, cy: float, sp: float, out_h: int = 64, out_w: int = 48, target_sp: float = 8.0) -> Tuple[str, np.ndarray]:
    scale = target_sp / max(1.0, float(sp))
    src_h = max(1, int(round(out_h / scale)))
    src_w = max(1, int(round(out_w / scale)))
    x0 = int(round(cx - src_w * 0.5))
    y0 = int(round(cy - src_h * 0.5))
    pad = np.full((src_h, src_w), 255, dtype=np.uint8)
    h, w = gray.shape
    sx0, sy0 = max(0, x0), max(0, y0)
    sx1, sy1 = min(w, x0 + src_w), min(h, y0 + src_h)
    if sx1 > sx0 and sy1 > sy0:
        pad[sy0 - y0 : sy1 - y0, sx0 - x0 : sx1 - x0] = gray[sy0:sy1, sx0:sx1]
    resized = cv2.resize(pad, (out_w, out_h), interpolation=cv2.INTER_AREA if scale < 1 else cv2.INTER_LINEAR)
    # Display zoomed-ready clean grayscale PNG (dark ink on light paper)
    ok, enc = cv2.imencode(".png", resized)
    if not ok:
        raise RuntimeError("Failed to encode crop PNG")
    return base64.b64encode(enc.tobytes()).decode("ascii"), (255 - resized).astype(np.uint8)


def _rasterize_pdf(pdf_path: str, out_dir: str, dpi: int, max_pages: int) -> List[str]:
    base = os.path.splitext(os.path.basename(pdf_path))[0]
    prefix = os.path.join(out_dir, base)
    cmd = ["pdftoppm", "-png", "-gray", "-r", str(dpi)]
    if max_pages > 0:
        cmd.extend(["-l", str(max_pages)])
    cmd.extend([pdf_path, prefix])
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return sorted(glob.glob(f"{prefix}-*.png"))


def collect_uncertain_items(pdf_paths: List[str], dpi: int, max_pages: int, max_items: int) -> List[Dict[str, object]]:
    candidates: List[Dict[str, object]] = []
    with tempfile.TemporaryDirectory(prefix="omr_triage_") as tmp:
        for pdf in pdf_paths:
            if not os.path.isfile(pdf):
                continue
            src_name = os.path.basename(pdf)
            pages = _rasterize_pdf(pdf, tmp, dpi=dpi, max_pages=max_pages)
            for p_idx, png in enumerate(pages, 1):
                gray = cv2.imread(png, cv2.IMREAD_GRAYSCALE)
                if gray is None:
                    continue
                proc, bin_inv, _ = op.preprocess(gray, "clean")
                staves, lh = op.detect_staves(bin_inv, "clean")
                if not staves:
                    continue
                ns = op.remove_staves(bin_inv, staves, lh, "clean")
                op.detect_barlines(no_staff=ns, staves=staves)

                for st in staves:
                    clef = op.detect_clef_auto(ns, st)
                    if clef in ("treble", "bass", "alto", "tenor"):
                        ox = op._find_staff_opening_x(ns, st)
                        b64, _ = _crop_png_b64(proc, ox + 1.35 * st.staff_space, 0.5 * (st.y_lines[0] + st.y_lines[4]), st.staff_space)
                        candidates.append({
                            "source": src_name,
                            "page": p_idx,
                            "anchor": {"staff_index": st.index, "measure_index": 0},
                            "cv_label": f"clef_{clef}",
                            "cv_conf": 0.62,
                            "reason": "clef_verify",
                            "png_b64": b64,
                        })

                notes = op.detect_notes(ns, staves, "treble", "clean")
                for n in notes:
                    st = staves[n.staff_index]
                    cv_lbl = "nh_solid" if n.filled else ("nh_half" if n.has_stem else "nh_whole")
                    acc = op.detect_note_accidental(ns, st, n, None, "engraved")
                    # Prioritize uncertain notes, open noteheads, and detected accidentals
                    if n.confidence < 0.85 or not n.filled or acc in ("#", "b", "n"):
                        b64, _ = _crop_png_b64(proc, n.x, n.y, st.staff_space)
                        candidates.append({
                            "source": src_name,
                            "page": p_idx,
                            "anchor": {"staff_index": n.staff_index, "measure_index": n.measure_index},
                            "cv_label": cv_lbl,
                            "cv_conf": round(float(n.confidence), 3),
                            "reason": "open_notehead" if not n.filled else "low_note_conf",
                            "png_b64": b64,
                        })
                    if acc in ("#", "b", "n"):
                        b64, _ = _crop_png_b64(proc, n.x - 1.25 * st.staff_space, n.y, st.staff_space)
                        candidates.append({
                            "source": src_name,
                            "page": p_idx,
                            "anchor": {"staff_index": n.staff_index, "measure_index": n.measure_index},
                            "cv_label": f"acc_{acc}",
                            "cv_conf": round(min(0.75, float(n.confidence)), 3),
                            "reason": "accidental_verify",
                            "png_b64": b64,
                        })

                for r in op.detect_quarter_rests(ns, staves, notes, "clean"):
                    st = staves[r.staff_index]
                    b64, _ = _crop_png_b64(proc, r.x, r.y, st.staff_space)
                    candidates.append({
                        "source": src_name,
                        "page": p_idx,
                        "anchor": {"staff_index": r.staff_index, "measure_index": r.measure_index},
                        "cv_label": "rest_4",
                        "cv_conf": round(float(r.confidence), 3),
                        "reason": "rest_verify",
                        "png_b64": b64,
                    })

    # Lowest confidence first, keeping diversity across CV labels
    candidates.sort(key=lambda c: (float(c["cv_conf"]), str(c["source"]), int(c["page"])))
    picked: List[Dict[str, object]] = []
    per_label: Dict[str, int] = {}
    cap_per_lbl = max(6, max_items // 5)
    for item in candidates:
        lbl = str(item["cv_label"])
        if per_label.get(lbl, 0) >= cap_per_lbl:
            continue
        picked.append(item)
        per_label[lbl] = per_label.get(lbl, 0) + 1
        if len(picked) >= max_items:
            break
    if len(picked) < max_items:
        seen = {id(x) for x in picked}
        for item in candidates:
            if id(item) not in seen:
                picked.append(item)
                if len(picked) >= max_items:
                    break
    return picked


def render_html(items: List[Dict[str, object]], out_path: str) -> None:
    classes = list(tm.TIER2A_CLASSES)
    payload_json = json.dumps({"classes": classes, "items": items}, separators=(",", ":"))
    html = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>OMR Active-Learning Triage Queue</title>
<style>
  body{margin:0;background:#14171c;color:#e8edf2;font:14px/1.45 system-ui,-apple-system,sans-serif;padding:18px;}
  .wrap{max-width:780px;margin:0 auto;}
  .top{display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:14px;}
  .card{background:#1d222a;border:1px solid #2f3744;border-radius:10px;padding:18px;}
  .row{display:flex;gap:18px;flex-wrap:wrap;align-items:flex-start;}
  .zoom{width:192px;height:256px;image-rendering:pixelated;border:1px solid #3c4657;border-radius:6px;background:#fff;}
  .meta{flex:1;min-width:220px;font-size:13px;color:#b8c2d0;}
  .meta b{color:#fff;}
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(122px,1fr));gap:6px;margin-top:16px;}
  button{background:#28303d;color:#e8edf2;border:1px solid #3e4a5d;border-radius:6px;padding:7px 8px;font-size:12px;cursor:pointer;}
  button:hover{background:#344054;}
  button.primary{background:#2b6cb0;border-color:#3b82f6;color:#fff;}
  button.active{background:#1f7a4c;border-color:#34d399;color:#fff;}
  .bar{display:flex;gap:8px;margin-top:14px;flex-wrap:wrap;align-items:center;}
</style>
</head>
<body>
<div class="wrap">
  <div class="top">
    <strong>OMR Triage Review Queue</strong>
    <span id="progress">0 / 0</span>
  </div>
  <div class="card">
    <div class="row">
      <img id="crop-img" class="zoom" alt="Crop preview">
      <div class="meta">
        <div>Source: <b id="m-src"></b> (p.<span id="m-page"></span>)</div>
        <div>Anchor: staff <b id="m-staff"></b>, measure <b id="m-meas"></b></div>
        <div>CV guess: <b id="m-cv"></b> (<span id="m-conf"></span>)</div>
        <div>Reason: <b id="m-reason"></b></div>
        <div style="margin-top:10px;">Your label: <b id="m-label">—</b></div>
        <div class="bar">
          <button id="btn-accept" class="primary" type="button">Accept CV (Enter)</button>
          <button id="btn-skip" type="button">Skip (S)</button>
          <button id="btn-prev" type="button">Prev (&larr;)</button>
          <button id="btn-next" type="button">Next (&rarr;)</button>
          <button id="btn-export" class="primary" type="button">Export labels.json (J)</button>
        </div>
      </div>
    </div>
    <div id="cls-grid" class="grid"></div>
  </div>
</div>
<script>
const DATA = __PAYLOAD__;
const items = DATA.items || [];
const classes = DATA.classes || [];
const labels = {};
let idx = 0;

function el(id){ return document.getElementById(id); }
function render(){
  if (!items.length){ el('progress').textContent = '0 / 0'; return; }
  const it = items[idx];
  el('progress').textContent = (idx + 1) + ' / ' + items.length + ' (' + Object.keys(labels).length + ' labeled)';
  el('crop-img').src = 'data:image/png;base64,' + it.png_b64;
  el('m-src').textContent = it.source;
  el('m-page').textContent = it.page;
  el('m-staff').textContent = it.anchor.staff_index;
  el('m-meas').textContent = it.anchor.measure_index;
  el('m-cv').textContent = it.cv_label;
  el('m-conf').textContent = it.cv_conf;
  el('m-reason').textContent = it.reason;
  el('m-label').textContent = labels[idx] || '—';
  document.querySelectorAll('#cls-grid button').forEach(b => {
    b.className = (b.dataset.cls === labels[idx]) ? 'active' : '';
  });
}
function setLabel(cls){
  labels[idx] = cls;
  if (idx + 1 < items.length) idx++;
  render();
}
function exportJson(){
  const out = items.map((it, i) => ({
    source: it.source,
    page: it.page,
    anchor: it.anchor,
    cv_label: it.cv_label,
    cv_conf: it.cv_conf,
    human_label: labels[i] || null,
    status: labels[i] ? 'human_verified' : 'unlabeled_triage',
  }));
  const blob = new Blob([JSON.stringify(out, null, 2)], {type:'application/json'});
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = 'tier2a_human_labels.json';
  a.click();
}
const grid = el('cls-grid');
classes.forEach(c => {
  const b = document.createElement('button');
  b.type = 'button';
  b.dataset.cls = c;
  b.textContent = c;
  b.addEventListener('click', () => setLabel(c));
  grid.appendChild(b);
});
el('btn-accept').addEventListener('click', () => items[idx] && setLabel(items[idx].cv_label));
el('btn-skip').addEventListener('click', () => { if (idx + 1 < items.length) { idx++; render(); } });
el('btn-prev').addEventListener('click', () => { if (idx > 0) { idx--; render(); } });
el('btn-next').addEventListener('click', () => { if (idx + 1 < items.length) { idx++; render(); } });
el('btn-export').addEventListener('click', exportJson);
document.addEventListener('keydown', e => {
  if (e.key === 'Enter' && items[idx]) setLabel(items[idx].cv_label);
  else if (e.key === 's' || e.key === 'S') { if (idx + 1 < items.length) { idx++; render(); } }
  else if (e.key === 'ArrowLeft') { if (idx > 0) { idx--; render(); } }
  else if (e.key === 'ArrowRight') { if (idx + 1 < items.length) { idx++; render(); } }
  else if (e.key === 'j' || e.key === 'J') exportJson();
});
render();
</script>
</body>
</html>
""".replace("__PAYLOAD__", payload_json)
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(html)


def main() -> int:
    ap = argparse.ArgumentParser(description="Build offline HTML active-learning triage queue from a few PDFs")
    ap.add_argument("--pdfs", nargs="+", required=True, help="1 or more local PDF files")
    ap.add_argument("--dpi", type=int, default=180)
    ap.add_argument("--max-pages", type=int, default=3, help="Max pages per PDF (0 = all)")
    ap.add_argument("--max-items", type=int, default=60)
    ap.add_argument("--out", default="/tmp/review_queue.html")
    args = ap.parse_args()

    items = collect_uncertain_items(args.pdfs, dpi=args.dpi, max_pages=args.max_pages, max_items=args.max_items)
    render_html(items, args.out)
    print(f"TRIAGE QUEUE OK: {len(items)} uncertain crops from {len(args.pdfs)} PDF(s) -> {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
