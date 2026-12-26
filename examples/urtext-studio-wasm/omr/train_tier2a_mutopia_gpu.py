#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Bulk GPU trainer for Tier-2a `ConvNeXt-Tiny-T2a` using real PD/CC0 scores.

Designed for Google Colab (free T4) or any desktop/server with `lilypond`,
`pdftoppm`, and PyTorch:
  1. Shallow-clones `MutopiaProject/MutopiaProject` (~40 MB, zero scraping).
  2. Parses `.ly` `\\header {}` blocks and keeps strictly `Public Domain` / `CC0`
     (skips CC BY-SA and everything else from distributed WASM weights).
  3. Enforces a deterministic composer-level train/val/test split (zero leakage).
  4. Compiles `.ly` -> PDF -> 180 DPI grayscale PNG (plus optional `--extra-pdf-dir`
     for OpenScore CC0 renders or verified PD scans).
  5. Extracts aspect-preserving 64x48 (`1 sp = 8 px`) real crops via `omr_v2_preprocess.py`.
  6. Trains `ConvNeXt-Tiny-T2a` end-to-end with all 9 `OMR_TRAINING_DIRECTIVE.md`
     degradation tags + stroke-weight/contrast & shift jitter.
  7. Exports & verifies the 16-byte SIMD128-aligned ~1.71 MB INT8 `.safetensors`.

Example (Colab / local GPU):
  python3 examples/urtext-studio-wasm/omr/train_tier2a_mutopia_gpu.py \
      --work-dir /tmp/mutopia_bulk \
      --max-scores 400 \
      --samples-per-epoch 32768 \
      --epochs 16 \
      --out tier2a_mutopia_pd.safetensors
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import time
from typing import Dict, List, Optional, Tuple

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import omr_v2_preprocess as op  # noqa: E402
import tier2a_model as tm  # noqa: E402
import train_tier2a as tbase  # noqa: E402

MUTOPIA_REPO_URL = "https://github.com/MutopiaProject/MutopiaProject.git"
_PD_RE = re.compile(
    r'(?:license\s*=\s*"[^"]*(?:CC0-1\.0|CC0\s*1\.0|Public\s+Domain)[^"]*"|'
    r'copyright\s*=\s*["\\][^\n]*(?:Public\s+Domain|publicdomain|CC0))',
    re.IGNORECASE,
)
_COMP_RE = re.compile(r'composer\s*=\s*"([^"]+)"', re.IGNORECASE)


def clone_mutopia_repo(dest_dir: str) -> str:
    repo_dir = os.path.join(dest_dir, "MutopiaProject")
    if os.path.isdir(os.path.join(repo_dir, "ftp")):
        print(f"Using existing clone: {repo_dir}")
        return repo_dir
    os.makedirs(dest_dir, exist_ok=True)
    print(f"Cloning {MUTOPIA_REPO_URL} (depth=1, ~40 MB)...")
    subprocess.run(
        ["git", "clone", "--depth", "1", MUTOPIA_REPO_URL, repo_dir],
        check=True,
    )
    return repo_dir


def discover_pd_ly_files(repo_dir: str, max_scores: int) -> Tuple[List[Tuple[str, str, str]], Dict[str, int]]:
    """Return list of (ly_path, composer, edition_id) strictly filtered to PD/CC0."""
    ftp_dir = os.path.join(repo_dir, "ftp")
    ly_paths = sorted(glob.glob(os.path.join(ftp_dir, "**", "*.ly"), recursive=True))
    kept: List[Tuple[str, str, str]] = []
    stats = {"scanned": len(ly_paths), "kept_pd_cc0": 0, "skipped_license": 0}
    for path in ly_paths:
        try:
            with open(path, "r", encoding="utf-8", errors="ignore") as f:
                head = f.read(8192)
        except OSError:
            continue
        if not _PD_RE.search(head):
            stats["skipped_license"] += 1
            continue
        m_comp = _COMP_RE.search(head)
        composer = m_comp.group(1).strip() if m_comp else os.path.basename(os.path.dirname(os.path.dirname(path)))
        edition_id = os.path.relpath(path, ftp_dir)
        kept.append((path, composer, edition_id))
        stats["kept_pd_cc0"] += 1
        if max_scores > 0 and len(kept) >= max_scores:
            break
    return kept, stats


def compile_and_rasterize_one(
    ly_path: str,
    out_dir: str,
    dpi: int,
    timeout_s: int = 30,
) -> List[str]:
    """Compile one `.ly` file with LilyPond and rasterize to grayscale PNGs."""
    stem = os.path.splitext(os.path.basename(ly_path))[0]
    safe = re.sub(r"[^a-zA-Z0-9_-]+", "_", stem)[:64]
    piece_dir = os.path.join(out_dir, safe)
    os.makedirs(piece_dir, exist_ok=True)
    pdf_path = os.path.join(piece_dir, "score.pdf")
    existing = sorted(glob.glob(os.path.join(piece_dir, "page-*.png")))
    if existing:
        return existing
    cmd = ["lilypond", "-dno-point-and-click", "-o", os.path.join(piece_dir, "score"), ly_path]
    try:
        r = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=timeout_s)
    except (subprocess.TimeoutExpired, FileNotFoundError):
        return []
    if (r.returncode != 0 or not os.path.exists(pdf_path)) and shutil.which("convert-ly"):
        tmp_ly = os.path.join(piece_dir, "converted.ly")
        try:
            shutil.copy2(ly_path, tmp_ly)
            subprocess.run(["convert-ly", "-e", tmp_ly], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15)
            r = subprocess.run(
                ["lilypond", "-dno-point-and-click", "-o", os.path.join(piece_dir, "score"), tmp_ly],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=timeout_s,
            )
        except (OSError, subprocess.TimeoutExpired):
            return []
    if r.returncode != 0 or not os.path.exists(pdf_path):
        return []
    try:
        subprocess.run(
            ["pdftoppm", "-png", "-gray", "-r", str(dpi), pdf_path, os.path.join(piece_dir, "page")],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=timeout_s,
            check=True,
        )
    except (subprocess.TimeoutExpired, subprocess.CalledProcessError, FileNotFoundError):
        return []
    return sorted(glob.glob(os.path.join(piece_dir, "page-*.png")))


def crop_norm(gray: np.ndarray, cx: float, cy: float, sp: float, out_h: int = 64, out_w: int = 48, target_sp: float = 8.0) -> np.ndarray:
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
    return (255 - resized).astype(np.uint8)


def extract_crops_from_page(png_path: str, rng: np.random.Generator) -> List[Tuple[int, np.ndarray]]:
    gray = cv2.imread(png_path, cv2.IMREAD_GRAYSCALE)
    if gray is None:
        return []
    proc, bin_inv, _ = op.preprocess(gray, "clean")
    staves, lh = op.detect_staves(bin_inv, "clean")
    if not staves:
        return []
    ns = op.remove_staves(bin_inv, staves, lh, "clean")
    op.detect_barlines(no_staff=ns, staves=staves)
    out: List[Tuple[int, np.ndarray]] = []

    def push(cls_name: str, ink: np.ndarray) -> None:
        if cls_name in tm.TIER2A_CLASSES and float(np.max(ink)) >= 25.0:
            out.append((tm.TIER2A_CLASSES.index(cls_name), ink))

    for st in staves:
        sp = st.staff_space
        clef = op.detect_clef_auto(ns, st)
        if clef in ("treble", "bass", "alto", "tenor"):
            ox = op._find_staff_opening_x(ns, st)
            push(f"clef_{clef}", crop_norm(proc, ox + 1.35 * sp, 0.5 * (st.y_lines[0] + st.y_lines[4]), sp))

    notes = op.detect_notes(ns, staves, "treble", "clean")
    for n in notes:
        st = staves[n.staff_index]
        sp = st.staff_space
        cname = "nh_solid" if n.filled else ("nh_half" if n.has_stem else "nh_whole")
        push(cname, crop_norm(proc, n.x, n.y, sp))
        acc = op.detect_note_accidental(ns, st, n, None, "engraved")
        if acc in ("#", "b", "n"):
            push(f"acc_{acc}", crop_norm(proc, n.x - 1.25 * sp, n.y, sp))

    qrests = op.detect_quarter_rests(ns, staves, notes, "clean")
    for r in qrests:
        push("rest_4", crop_norm(proc, r.x, r.y, staves[r.staff_index].staff_space))
    brests = op.detect_bar_rests(ns, staves, notes, "clean")
    for r in brests:
        push("rest_1_2", crop_norm(proc, r.x, r.y, staves[r.staff_index].staff_space))

    note_xs: Dict[int, List[float]] = {}
    for n in notes:
        note_xs.setdefault(n.staff_index, []).append(n.x)
    for r in qrests + brests:
        note_xs.setdefault(r.staff_index, []).append(r.x)
    for st in staves:
        sp = st.staff_space
        yc = 0.5 * (st.y_lines[0] + st.y_lines[4])
        busy = note_xs.get(st.index, [])
        for _ in range(6):
            rx = float(rng.uniform(st.x_start + 3.0 * sp, max(st.x_start + 3.5 * sp, st.x_end - sp)))
            if any(abs(rx - nx) < 1.8 * sp for nx in busy):
                continue
            ink = crop_norm(proc, rx, yc, sp)
            if float(np.mean(ink)) < 38.0:
                push("NONE_DUST_STAFF", ink)

    h, w = proc.shape
    sp0 = staves[0].staff_space
    top_max = max(10, int(staves[0].y_lines[0] - 2.5 * sp0))
    if top_max > 25:
        for _ in range(5):
            rx = float(rng.uniform(w * 0.15, w * 0.85))
            ry = float(rng.uniform(16, top_max))
            ink = crop_norm(proc, rx, ry, sp0)
            if 5.0 < float(np.mean(ink)) < 95.0:
                push("TEXT_LYRIC", ink)
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description="Bulk GPU trainer for Tier-2a on Mutopia PD/CC0 + optional extra PDFs")
    ap.add_argument("--work-dir", default="/tmp/mutopia_bulk")
    ap.add_argument("--extra-pdf-dir", default=None, help="Optional folder of additional verified PD/CC0 PDFs")
    ap.add_argument("--max-scores", type=int, default=400)
    ap.add_argument("--dpi", type=int, default=180)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--samples-per-epoch", type=int, default=32768)
    ap.add_argument("--epochs", type=int, default=16)
    ap.add_argument("--batch-size", type=int, default=128)
    ap.add_argument("--lr", type=float, default=2.5e-3)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--out", default="tier2a_mutopia_pd.safetensors")
    args = ap.parse_args()

    if not shutil.which("lilypond") or not shutil.which("pdftoppm"):
        print("ERROR: Requires `lilypond` and `pdftoppm` on PATH (install on Colab/desktop: `apt-get install -y lilypond poppler-utils`).", file=sys.stderr)
        return 2

    import torch
    import torch.nn.functional as F
    import train_tier2a_torch as tt

    t0 = time.perf_counter()
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    print(f"Device: {device}")

    repo_dir = clone_mutopia_repo(args.work_dir)
    pd_items, lic_stats = discover_pd_ly_files(repo_dir, args.max_scores)
    print(f"License gate: {lic_stats}")

    groups = [(comp, ed) for _, comp, ed in pd_items]
    split_map = tbase.split_by_composer_edition(groups)

    pages_dir = os.path.join(args.work_dir, "rendered")
    page_records: List[Tuple[str, str]] = []  # (png_path, split)
    with ThreadPoolExecutor(max_workers=max(1, args.workers)) as ex:
        fut_map = {ex.submit(compile_and_rasterize_one, ly, pages_dir, args.dpi): (comp, ed) for ly, comp, ed in pd_items}
        for fut in as_completed(fut_map):
            key = fut_map[fut]
            sp_name = split_map.get(key, "train")
            for png in fut.result():
                page_records.append((png, sp_name))

    if args.extra_pdf_dir and os.path.isdir(args.extra_pdf_dir):
        extra_pdfs = sorted(glob.glob(os.path.join(args.extra_pdf_dir, "*.pdf")))
        print(f"Rasterizing {len(extra_pdfs)} extra verified PD/CC0 PDFs...")
        for i, pdf in enumerate(extra_pdfs):
            ed_dir = os.path.join(pages_dir, f"extra_{i}")
            os.makedirs(ed_dir, exist_ok=True)
            subprocess.run(
                ["pdftoppm", "-png", "-gray", "-r", str(args.dpi), pdf, os.path.join(ed_dir, "page")],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
            )
            for png in sorted(glob.glob(os.path.join(ed_dir, "page-*.png"))):
                page_records.append((png, "train" if (i % 5 != 0) else "val"))

    print(f"Rendered {len(page_records)} total pages. Extracting real 64x48 crops...")
    rng = np.random.default_rng(args.seed)
    train_by_cls: Dict[int, List[np.ndarray]] = {}
    val_x: List[np.ndarray] = []
    val_y: List[int] = []
    for png, sp_name in page_records:
        for cid, ink in extract_crops_from_page(png, rng):
            if sp_name == "train":
                train_by_cls.setdefault(cid, []).append(ink)
            elif sp_name == "val":
                val_x.append(ink)
                val_y.append(cid)

    real_by_cls = {k: np.stack(v, axis=0) for k, v in train_by_cls.items() if len(v) >= 5}
    cls_ids = sorted(real_by_cls.keys())
    if not cls_ids or not val_x:
        print("ERROR: Insufficient extracted crops; check LilyPond/PDF logs.", file=sys.stderr)
        return 3
    print(f"Extracted {len(cls_ids)} real train classes ({sum(len(v) for v in real_by_cls.values()):,} crops) | val={len(val_y):,} crops")

    ch1 = tbase._draw_staff_pos_channel(tm.INPUT_H, tm.INPUT_W, tm.CROP_SCALE_PX_PER_SP)
    tags = [t for t, _ in tbase.DEGRADATION_WEIGHTS]
    probs = [p for _, p in tbase.DEGRADATION_WEIGHTS]

    def to_2ch(ink_u8: np.ndarray) -> np.ndarray:
        ch0 = (ink_u8.astype(np.int16) - 128).astype(np.int8)
        return np.stack([ch0, ch1], axis=0).astype(np.float32) / 128.0

    def aug_img(ink_u8: np.ndarray, tag: str, erng: np.random.Generator) -> np.ndarray:
        out = tbase._apply_degradation(ink_u8, tag, erng)
        if erng.random() < 0.75:
            out = np.clip(out.astype(np.float32) * float(erng.uniform(0.62, 1.35)) + float(erng.uniform(-10.0, 12.0)), 0, 255).astype(np.uint8)
        if erng.random() < 0.65:
            dx, dy = int(erng.integers(-2, 3)), int(erng.integers(-2, 3))
            if dx != 0 or dy != 0:
                out = cv2.warpAffine(out, np.float32([[1, 0, dx], [0, 1, dy]]), (out.shape[1], out.shape[0]), borderValue=0)
        return out

    per_cls_ep = max(1, args.samples_per_epoch // len(cls_ids))
    x_va = torch.from_numpy(np.stack([to_2ch(x) for x in val_x], axis=0)).to(device)
    y_va = np.array(val_y, dtype=np.int64)
    va_present = sorted(set(int(v) for v in y_va))

    torch.manual_seed(args.seed)
    model = tt.ConvNeXtTinyT2a(num_classes=len(tm.TIER2A_CLASSES)).to(device)
    opt = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=2e-4)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, args.epochs))

    best_score = -1.0
    best_state = None
    best_metrics: Dict[str, object] = {}

    for ep in range(1, args.epochs + 1):
        et0 = time.perf_counter()
        erng = np.random.default_rng(args.seed + ep * 1000)
        total = len(cls_ids) * per_cls_ep
        xs = np.empty((total, 2, 64, 48), dtype=np.float32)
        ys = np.empty((total,), dtype=np.int64)
        idx = 0
        for cid in cls_ids:
            pool = real_by_cls[cid]
            for _ in range(per_cls_ep):
                base = pool[int(erng.integers(0, len(pool)))]
                xs[idx] = to_2ch(aug_img(base, str(erng.choice(tags, p=probs)), erng))
                ys[idx] = cid
                idx += 1
        perm = erng.permutation(total)
        x_ep = torch.from_numpy(xs[perm])
        y_ep = torch.from_numpy(ys[perm])

        model.train()
        tr_loss, nb = 0.0, 0
        for i in range(0, total, args.batch_size):
            xb = x_ep[i : i + args.batch_size].to(device)
            yb = y_ep[i : i + args.batch_size].to(device)
            opt.zero_grad(set_to_none=True)
            loss = F.cross_entropy(model(xb), yb, label_smoothing=0.03)
            loss.backward()
            opt.step()
            tr_loss += float(loss.item())
            nb += 1
        sched.step()

        model.eval()
        with torch.no_grad():
            pr = model(x_va).argmax(1).cpu().numpy()
        micro = float((pr == y_va).mean())
        per_c = {tm.TIER2A_CLASSES[c]: float((pr[y_va == c] == y_va[y_va == c]).mean()) for c in va_present}
        macro_n5 = float(np.mean([per_c[tm.TIER2A_CLASSES[c]] for c in va_present if int((y_va == c).sum()) >= 5]))
        print(f"Ep {ep:02d}/{args.epochs:02d} | loss={tr_loss/max(1,nb):.4f} | micro={micro*100:.2f}% | macro(n>=5)={macro_n5*100:.2f}% | {time.perf_counter()-et0:.1f}s", flush=True)
        if macro_n5 >= best_score:
            best_score = macro_n5
            best_metrics = {"micro": micro, "macro_n5": macro_n5, "per_class": per_c}
            best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}

    if best_state is not None:
        model.load_state_dict(best_state)
    model = model.cpu()
    fp32_dict = tt.export_torch_to_tier2a_dict(model)
    tm.export_safetensors_int8(
        fp32_dict,
        args.out,
        extra_meta={
            "trainer": "train_tier2a_mutopia_gpu.py",
            "license_gate": "PD+CC0+URTEXT",
            "scores_compiled": str(len(page_records)),
            "val_macro_n5": f"{best_score:.4f}",
            "epochs": str(args.epochs),
        },
    )
    chk = tm.verify_safetensors_alignment(args.out)
    rep_path = os.path.splitext(args.out)[0] + ".report.json"
    with open(rep_path, "w", encoding="utf-8") as f:
        json.dump({"license_stats": lic_stats, "alignment": chk, "metrics": best_metrics, "elapsed_s": round(time.perf_counter() - t0, 2)}, f, indent=2)
    print(f"EXPORTED: {args.out} ({chk['total_bytes']} B) | report={rep_path} | total={time.perf_counter()-t0:.1f}s")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
