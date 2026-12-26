#!/usr/bin/env python3
"""Resumable streaming 1 GB+ real IMSLP PDF harvester + Urtext Studio (`05_glyphs.js`) merger.

Streams real historical PDFs from Hugging Face `k-l-lambda/imslp-crawling` in a
round-robin composer order, renders pages via PDFium (`pypdfium2`), extracts
compact 64x48 uint8 crops via `train_tier2a_mutopia_gpu.extract_crops_from_page`,
and deletes every raw PDF and rendered PNG immediately so peak disk usage stays
tiny.

Checkpointing (`--resume`):
- Saves a compact shard `.npz` every `--shard-every` files and on `--max-seconds`
  exit into `<out-dir>/shards/shard_XXXX.npz`.
- Updates `<out-dir>/stream_state.json` atomically after every shard so zero
  progress is ever lost on timeout or restart.
- When `raw_bytes_processed >= target_raw_mb * 1 MiB` (or when `--merge-only` is
  passed), merges all shard `.npz` files (plus optional `--urtext-npz`) into
  `--out-npz`.

Skips borderline composers and `(1947)Pierre Gouin` typesets for clean PD hygiene.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Dict, List, Set

import numpy as np

THIS_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(THIS_DIR))
import train_tier2a_mutopia_gpu as tmut  # noqa: E402

HF_REPO = "k-l-lambda/imslp-crawling"
HF_API_TREE = f"https://huggingface.co/api/datasets/{HF_REPO}/tree/main/files"
HF_RESOLVE = f"https://huggingface.co/datasets/{HF_REPO}/resolve/main/"
UA = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"

SKIP_SUBSTRINGS = (
    "medtner", "stravinsky", "ravel", "prokofiev", "shostakovich",
    "bartok", "bartók", "schoenberg", "pierre gouin", "gouin",
)


def _http_get_json_with_link(url: str, timeout: int = 30):
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        link = resp.headers.get("Link") or ""
        return json.loads(resp.read().decode("utf-8")), link


def _download_file(url: str, dest: Path, timeout: int = 60, expected_bytes: int = 0) -> int:
    """Download with curl + retries + resume so HF CDN drops never leave truncated PDFs."""
    dest.unlink(missing_ok=True)
    cmd = [
        "curl", "-fsSL",
        "--retry", "4",
        "--retry-delay", "1",
        "--connect-timeout", "15",
        "--max-time", str(timeout),
        "-A", UA,
        "-o", str(dest),
        url,
    ]
    r = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    if r.returncode != 0 or not dest.exists():
        dest.unlink(missing_ok=True)
        raise RuntimeError(f"curl rc={r.returncode}: {r.stderr.strip()[:120]}")
    total = dest.stat().st_size
    if expected_bytes > 0 and total < int(expected_bytes * 0.98):
        dest.unlink(missing_ok=True)
        raise RuntimeError(f"truncated download {total}/{expected_bytes} B")
    return total


def _render_pdf_pdftoppm(pdf_path: Path, tmp_dir: Path, max_pages: int, dpi: int) -> List[Path]:
    """Fallback PDF rasterizer via poppler `pdftoppm` when PDFium hits Data format error."""
    prefix = tmp_dir / "ppm_pg"
    for old in tmp_dir.glob("ppm_pg-*.png"):
        old.unlink(missing_ok=True)
    cmd = [
        "pdftoppm", "-png", "-gray",
        "-r", str(dpi),
        "-f", "1", "-l", str(max_pages),
        "-scale-to", "2200",
        str(pdf_path), str(prefix),
    ]
    subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=45, check=True)
    return sorted(tmp_dir.glob("ppm_pg-*.png"))


def list_clean_imslp_pdfs(max_file_mb: float = 12.0, seed: int = 2026) -> List[Dict]:
    """Return a composer-round-robin list of clean PD candidate PDFs via recursive HF tree API."""
    per_composer: Dict[str, List[Dict]] = {}
    max_bytes = int(max_file_mb * 1024 * 1024)
    url = f"{HF_API_TREE}?recursive=true&expand=false&limit=1000"
    next_re = re.compile(r'<([^>]+)>;\s*rel="next"')
    pages = 0
    while url:
        entries, link = _http_get_json_with_link(url)
        pages += 1
        for fi in entries:
            if fi.get("type") != "file":
                continue
            path = fi.get("path", "")
            if not path.lower().endswith(".pdf"):
                continue
            parts = path.split("/")
            if len(parts) < 3 or parts[0] != "files":
                continue
            cname = parts[1]
            low = path.lower()
            if any(s in low for s in SKIP_SUBSTRINGS):
                continue
            sz = int(fi.get("size") or 0)
            if sz <= 20_000 or sz > max_bytes:
                continue
            per_composer.setdefault(cname, []).append({"composer": cname, "rfilename": path, "bytes": sz})
        m = next_re.search(link)
        url = m.group(1) if m else ""
    for cname, pdfs in per_composer.items():
        rng = np.random.default_rng(int(hashlib.md5(cname.encode()).hexdigest()[:8], 16) ^ seed)
        rng.shuffle(pdfs)
    print(f"  [catalog] walked {pages} recursive pages -> {len(per_composer)} clean composers", flush=True)

    out: List[Dict] = []
    cnames = sorted(per_composer.keys())
    idx = 0
    while True:
        added = False
        for cname in cnames:
            lst = per_composer[cname]
            if idx < len(lst):
                out.append(lst[idx])
                added = True
        if not added:
            break
        idx += 1
    return out


def is_holdout_composer(composer: str, val_frac: float = 0.15) -> bool:
    h = int(hashlib.md5(composer.encode("utf-8")).hexdigest()[:8], 16)
    return (h % 1000) < int(val_frac * 1000)


def _atomic_write_json(path: Path, obj: Dict) -> None:
    tmp = path.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(obj, indent=2), encoding="utf-8")
    tmp.replace(path)


def _flush_shard(
    shards_dir: Path,
    shard_idx: int,
    X_tr: List[np.ndarray],
    y_tr: List[int],
    X_va: List[np.ndarray],
    y_va: List[int],
    src_va: List[str] | None = None,
) -> Path:
    shards_dir.mkdir(parents=True, exist_ok=True)
    sp = shards_dir / f"shard_{shard_idx:04d}.npz"
    Xt = np.stack(X_tr, axis=0).astype(np.uint8) if X_tr else np.zeros((0, 64, 48), dtype=np.uint8)
    yt = np.array(y_tr, dtype=np.int64)
    Xv = np.stack(X_va, axis=0).astype(np.uint8) if X_va else np.zeros((0, 64, 48), dtype=np.uint8)
    yv = np.array(y_va, dtype=np.int64)
    sv = np.array(src_va if src_va is not None else ["imslp"] * len(y_va), dtype=object)
    np.savez_compressed(sp, X_tr=Xt, y_tr=yt, X_va=Xv, y_va=yv, src_va=sv)
    return sp


def merge_shards(shards_dir: Path, out_npz: Path, urtext_npz: Path | None = None, extra_npz: List[Path] | None = None) -> Dict:
    shard_files = sorted(shards_dir.glob("shard_*.npz"))
    sources = list(shard_files)
    if urtext_npz and urtext_npz.exists():
        sources.append(urtext_npz)
    if extra_npz:
        for ep in extra_npz:
            if ep.exists():
                sources.append(ep)
    if not sources:
        raise RuntimeError(f"No shard files found in {shards_dir}")

    xtrs, ytrs, xvas, yvas, svas = [], [], [], [], []
    for sf in sources:
        d = np.load(sf, allow_pickle=True)
        if len(d["y_tr"]) > 0:
            xtrs.append(d["X_tr"])
            ytrs.append(d["y_tr"])
        if len(d["y_va"]) > 0:
            xvas.append(d["X_va"])
            yvas.append(d["y_va"])
            if "src_va" in d.files:
                svas.append(d["src_va"].astype(str))
            else:
                tag = "urtext_05_glyphs" if (urtext_npz and sf == urtext_npz) else sf.stem
                svas.append(np.array([tag] * len(d["y_va"]), dtype=str))
    X_tr = np.concatenate(xtrs, axis=0) if xtrs else np.zeros((0, 64, 48), dtype=np.uint8)
    y_tr = np.concatenate(ytrs, axis=0) if ytrs else np.zeros((0,), dtype=np.int64)
    X_va = np.concatenate(xvas, axis=0) if xvas else np.zeros((0, 64, 48), dtype=np.uint8)
    y_va = np.concatenate(yvas, axis=0) if yvas else np.zeros((0,), dtype=np.int64)
    src_va = np.concatenate(svas, axis=0) if svas else np.zeros((0,), dtype=str)

    out_npz.parent.mkdir(parents=True, exist_ok=True)
    np.savez_compressed(out_npz, X_tr=X_tr, y_tr=y_tr, X_va=X_va, y_va=y_va, src_va=src_va)
    return {
        "sources": len(sources),
        "train_crops": int(len(y_tr)),
        "val_crops": int(len(y_va)),
        "npz_bytes": int(out_npz.stat().st_size),
    }


def harvest_resumable(
    candidates: List[Dict],
    out_dir: Path,
    out_npz: Path,
    target_raw_mb: float,
    max_pages: int,
    dpi: int,
    shard_every: int,
    max_seconds: float,
    resume: bool,
    urtext_npz: Path | None,
    seed: int = 2026,
) -> Dict:
    import pypdfium2 as pdfium

    out_dir.mkdir(parents=True, exist_ok=True)
    shards_dir = out_dir / "shards"
    state_path = out_dir / "stream_state.json"

    if resume and state_path.exists():
        state = json.loads(state_path.read_text(encoding="utf-8"))
        done_files: Set[str] = set(state.get("done_rfilenames", []))
        raw_bytes = int(state.get("raw_bytes_processed", 0))
        files_ok = int(state.get("files_ok", 0))
        pages_ok = int(state.get("pages_ok", 0))
        shard_idx = int(state.get("next_shard_idx", 0))
        total_crops = int(state.get("total_crops", 0))
        composers_seen: Set[str] = set(state.get("composers_seen", []))
        holdout_composers: Set[str] = set(state.get("holdout_composers", []))
        print(
            f"[resume] loaded state: raw={raw_bytes/(1024*1024):.1f}/{target_raw_mb:.0f} MB, "
            f"files_ok={files_ok}, pages={pages_ok}, crops={total_crops:,}, next_shard={shard_idx}",
            flush=True,
        )
    else:
        state = {}
        done_files = set()
        raw_bytes = 0
        files_ok = 0
        pages_ok = 0
        shard_idx = 0
        total_crops = 0
        composers_seen = set()
        holdout_composers = set()

    target_bytes = int(target_raw_mb * 1024 * 1024)
    rng = np.random.default_rng(seed + shard_idx * 97)
    X_tr: List[np.ndarray] = []
    y_tr: List[int] = []
    X_va: List[np.ndarray] = []
    y_va: List[int] = []
    src_va: List[str] = []
    pdftoppm_fallbacks = int(state.get("pdftoppm_fallbacks", 0))
    buf_files = 0
    t0 = time.time()

    def save_checkpoint(force: bool = False):
        nonlocal shard_idx, total_crops, buf_files
        if force or (buf_files >= shard_every and (X_tr or X_va)):
            if X_tr or X_va:
                sp = _flush_shard(shards_dir, shard_idx, X_tr, y_tr, X_va, y_va, src_va)
                added = len(y_tr) + len(y_va)
                total_crops += added
                print(
                    f"  [checkpoint] {sp.name} (+{added:,} crops, {sp.stat().st_size:,} B) | "
                    f"raw={raw_bytes/(1024*1024):.1f}/{target_raw_mb:.0f} MB | total_crops={total_crops:,} | pdftoppm_fb={pdftoppm_fallbacks}",
                    flush=True,
                )
                shard_idx += 1
                X_tr.clear(); y_tr.clear(); X_va.clear(); y_va.clear(); src_va.clear()
            buf_files = 0
            _atomic_write_json(state_path, {
                "target_raw_mb": target_raw_mb,
                "raw_bytes_processed": raw_bytes,
                "files_ok": files_ok,
                "pages_ok": pages_ok,
                "pdftoppm_fallbacks": pdftoppm_fallbacks,
                "next_shard_idx": shard_idx,
                "total_crops": total_crops,
                "composers_seen": sorted(composers_seen),
                "holdout_composers": sorted(holdout_composers),
                "done_rfilenames": sorted(done_files),
            })

    stop_reason = "completed"
    with tempfile.TemporaryDirectory(prefix="imslp_stream_") as tmp:
        tmp_dir = Path(tmp)
        for item in candidates:
            if raw_bytes >= target_bytes:
                break
            if max_seconds > 0 and (time.time() - t0) >= max_seconds:
                stop_reason = "max_seconds_reached"
                break
            rf = item["rfilename"]
            if rf in done_files:
                continue

            pdf_path = tmp_dir / "cur.pdf"
            url = HF_RESOLVE + urllib.parse.quote(rf, safe="/")
            try:
                got = _download_file(url, pdf_path, expected_bytes=int(item.get("bytes") or 0))
            except Exception as exc:
                print(f"  [skip dl] {item['composer']}: {exc}", flush=True)
                done_files.add(rf)
                continue

            rendered_pages: List[Path] = []
            try:
                doc = pdfium.PdfDocument(str(pdf_path))
                n_pg = min(len(doc), max_pages)
                for p_i in range(n_pg):
                    page = doc[p_i]
                    pw, ph = page.get_size()
                    scale = dpi / 72.0
                    if max(pw, ph) * scale > 2200.0:
                        scale = 2200.0 / max(pw, ph)
                    img = page.render(scale=scale).to_pil().convert("L")
                    pg_png = tmp_dir / f"pg_{p_i}.png"
                    img.save(pg_png)
                    rendered_pages.append(pg_png)
                doc.close()
            except Exception as exc:
                for pg_png in rendered_pages:
                    pg_png.unlink(missing_ok=True)
                rendered_pages = []
                try:
                    rendered_pages = _render_pdf_pdftoppm(pdf_path, tmp_dir, max_pages=max_pages, dpi=dpi)
                    if rendered_pages:
                        pdftoppm_fallbacks += 1
                        print(f"  [pdftoppm fallback ok] {item['composer']} ({len(rendered_pages)} pg) after PDFium: {exc}", flush=True)
                    else:
                        print(f"  [skip pdf] {item['composer']}: PDFium={exc}; pdftoppm=0 pages", flush=True)
                        done_files.add(rf)
                        continue
                except Exception as fb_exc:
                    print(f"  [skip pdf] {item['composer']}: PDFium={exc}; pdftoppm={fb_exc}", flush=True)
                    for pg_png in rendered_pages:
                        pg_png.unlink(missing_ok=True)
                    done_files.add(rf)
                    continue
            finally:
                pdf_path.unlink(missing_ok=True)

            if not rendered_pages:
                done_files.add(rf)
                continue

            raw_bytes += got
            done_files.add(rf)
            is_val = is_holdout_composer(item["composer"])
            composers_seen.add(item["composer"])
            if is_val:
                holdout_composers.add(item["composer"])

            for pg_png in rendered_pages:
                try:
                    crops = tmut.extract_crops_from_page(str(pg_png), rng)
                except Exception:
                    crops = []
                finally:
                    pg_png.unlink(missing_ok=True)
                pages_ok += 1
                for cid, arr in crops:
                    if is_val:
                        X_va.append(arr)
                        y_va.append(cid)
                        src_va.append(f"imslp:{item['composer']}")
                    else:
                        X_tr.append(arr)
                        y_tr.append(cid)

            files_ok += 1
            buf_files += 1
            if buf_files >= shard_every:
                save_checkpoint(force=False)

    save_checkpoint(force=True)
    result = {
        "status": "done" if raw_bytes >= target_bytes else stop_reason,
        "raw_mb": round(raw_bytes / (1024 * 1024), 2),
        "target_raw_mb": target_raw_mb,
        "files_ok": files_ok,
        "pages_ok": pages_ok,
        "pdftoppm_fallbacks": pdftoppm_fallbacks,
        "composers": len(composers_seen),
        "total_crops": total_crops,
        "shards": shard_idx,
    }
    if raw_bytes >= target_bytes:
        merged = merge_shards(shards_dir, out_npz, urtext_npz=urtext_npz)
        result["merged"] = merged
        print(f"[merged] {out_npz} -> {merged}", flush=True)
    else:
        print(f"[paused] {result} — re-run with --resume to continue!", flush=True)
    return result


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--target-raw-mb", type=float, default=1024.0)
    ap.add_argument("--max-file-mb", type=float, default=10.0)
    ap.add_argument("--max-pages", type=int, default=3)
    ap.add_argument("--dpi", type=int, default=150)
    ap.add_argument("--shard-every", type=int, default=10, help="Checkpoint shard every N processed PDFs")
    ap.add_argument("--max-seconds", type=float, default=0.0, help="Cleanly stop and checkpoint after N seconds (0 = unlimited)")
    ap.add_argument("--resume", action="store_true", help="Resume from saved stream_state.json")
    ap.add_argument("--merge-only", action="store_true", help="Skip downloading and merge existing shards into --out-npz")
    ap.add_argument("--out-dir", type=Path, default=Path("/tmp/imslp_stream_1gb"))
    ap.add_argument("--out-npz", type=Path, default=Path("/tmp/imslp_stream_1gb/merged_imslp_urtext.npz"))
    ap.add_argument("--urtext-npz", type=Path, default=Path("/tmp/urtext_glyphs.npz"))
    ap.add_argument("--catalog-cache", type=Path, default=Path("/tmp/imslp_clean_catalog.json"))
    ap.add_argument("--seed", type=int, default=2026)
    args = ap.parse_args()

    if args.merge_only:
        merged = merge_shards(args.out_dir / "shards", args.out_npz, urtext_npz=args.urtext_npz)
        print(json.dumps(merged, indent=2))
        return 0

    if args.catalog_cache.exists():
        candidates = json.loads(args.catalog_cache.read_text(encoding="utf-8"))
        print(f"Loaded cached clean PD catalog: {len(candidates)} PDFs from {args.catalog_cache}", flush=True)
    else:
        print("Querying Hugging Face k-l-lambda/imslp-crawling for clean PD PDF catalog...", flush=True)
        candidates = list_clean_imslp_pdfs(max_file_mb=args.max_file_mb, seed=args.seed)
        args.catalog_cache.write_text(json.dumps(candidates), encoding="utf-8")

    res = harvest_resumable(
        candidates=candidates,
        out_dir=args.out_dir,
        out_npz=args.out_npz,
        target_raw_mb=args.target_raw_mb,
        max_pages=args.max_pages,
        dpi=args.dpi,
        shard_every=args.shard_every,
        max_seconds=args.max_seconds,
        resume=args.resume,
        urtext_npz=args.urtext_npz,
        seed=args.seed,
    )
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
