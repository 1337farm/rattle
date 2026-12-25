#!/usr/bin/env python3
"""
Lightweight batch benchmark harness for Urtext Studio OMR (Mutopia / IMSLP / camera photos).
Runs run_omr on one or more PNG/JPG/PDF inputs (page 1 rendered via pdftoppm for PDFs)
and prints a compact summary table with Tier-1 / Tier-2 escalation metrics.
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import tempfile
from typing import List, Optional

from omr_pipeline import run_omr


def _render_pdf_page1(pdf_path: str, tmpdir: str, dpi: int = 200) -> str:
    prefix = os.path.join(tmpdir, os.path.splitext(os.path.basename(pdf_path))[0])
    subprocess.run(
        ["pdftoppm", "-png", "-r", str(dpi), "-f", "1", "-l", "1", pdf_path, prefix],
        check=True,
    )
    cand = f"{prefix}-1.png"
    if os.path.exists(cand):
        return cand
    for fn in sorted(os.listdir(tmpdir)):
        if fn.startswith(os.path.basename(prefix)) and fn.endswith(".png"):
            return os.path.join(tmpdir, fn)
    raise FileNotFoundError(f"Could not render page 1 of {pdf_path}")


def benchmark_files(paths: List[str], mode: str = "auto", clef: str = "auto", dpi: int = 200) -> List[dict]:
    rows: List[dict] = []
    with tempfile.TemporaryDirectory() as tmpdir:
        for p in paths:
            if not os.path.exists(p):
                rows.append({"file": os.path.basename(p), "error": "missing"})
                continue
            ext = os.path.splitext(p)[1].lower()
            img_path = _render_pdf_page1(p, tmpdir, dpi=dpi) if ext == ".pdf" else p
            eff_mode = ("engraved" if ext == ".pdf" else "camera") if mode == "auto" else mode
            res = run_omr(img_path, mode=eff_mode, clef=clef)
            tr = res.get("triage", {})
            rows.append({
                "file": os.path.basename(p),
                "version": res.get("omr_version", ""),
                "mode": eff_mode,
                "staves": res.get("stave_count", 0),
                "barlines": res.get("barline_count", 0),
                "notes": res.get("note_count", 0),
                "key": res.get("key_sig", ""),
                "time": res.get("time_sig", ""),
                "mean_conf": res.get("mean_confidence", 0.0),
                "slurs_masked": res.get("slurs_masked", 0),
                "local_acc": res.get("local_accidentals", 0),
                "acc_applied": res.get("accidentals_applied", 0),
                "tier1_notes": tr.get("tier1_confident_notes", 0),
                "tier2_measures": len(tr.get("tier2_measure_candidates", [])),
                "escalation_rate": tr.get("escalation_rate", 0.0),
            })
    return rows


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Benchmark Urtext Studio OMR across score files")
    ap.add_argument("files", nargs="+", help="PNG, JPG, or PDF score paths")
    ap.add_argument("--mode", choices=["auto", "engraved", "camera", "handwritten"], default="auto")
    ap.add_argument("--clef", default="auto")
    ap.add_argument("--dpi", type=int, default=200)
    ap.add_argument("--json", dest="json_out", help="Optional JSON report path")
    args = ap.parse_args(argv)

    rows = benchmark_files(args.files, mode=args.mode, clef=args.clef, dpi=args.dpi)
    print(f"{'FILE':36s} {'MODE':8s} {'KEY':3s} {'TIME':4s} {'BARS':>4s} {'NOTES':>5s} {'CONF':>5s} {'SLUR':>4s} {'ACC':>3s} {'ESC%':>6s}")
    for r in rows:
        if "error" in r:
            print(f"{r['file']:36s} ERROR: {r['error']}")
            continue
        print(
            f"{r['file'][:36]:36s} {r['mode']:8s} {r['key']:3s} {r['time']:4s} "
            f"{r['barlines']:4d} {r['notes']:5d} {r['mean_conf']:5.3f} "
            f"{r['slurs_masked']:4d} {r['local_acc']:3d} {r['escalation_rate'] * 100:5.1f}%"
        )
    if args.json_out:
        with open(args.json_out, "w", encoding="utf-8") as f:
            json.dump(rows, f, indent=2)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
