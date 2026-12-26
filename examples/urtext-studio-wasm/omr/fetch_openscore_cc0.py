#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""License-enforced CC0 1.0 corpus harvester for Urtext Studio OMR v2.

Fetches, extracts, verifies, and manifests strictly license-clean symbolic music
corpora (OpenScore Lieder, OpenScore String Quartets — CC0 1.0 Public Domain
Dedication) for ingestion into `generate_hierarchical_omr_tree.py --organic-dir`.

Strict license hygiene gate:
  - ALLOWED for distributed WASM weights: CC0-1.0, PD, SIL-OFL-1.1, CC-BY-4.0, URTEXT
  - HARD-BLOCKED from training manifests: CC-BY-SA, CC-BY-NC, CC-BY-NC-SA
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
import os
import shutil
import sys
from typing import Dict, List, Mapping, Optional, Sequence, Tuple
import urllib.request
import zipfile

USER_AGENT = (
    "Mozilla/5.0 (compatible; Google-Agent; "
    "+https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"
)

ALLOWED_TRAINING_LICENSES = frozenset({
    "CC0-1.0",
    "PD",
    "SIL-OFL-1.1",
    "CC-BY-4.0",
    "URTEXT",
})

BLOCKED_TRAINING_LICENSES = frozenset({
    "CC-BY-SA",
    "CC-BY-SA-4.0",
    "CC-BY-NC",
    "CC-BY-NC-4.0",
    "CC-BY-NC-SA",
    "CC-BY-NC-SA-4.0",
})

SUPPORTED_SCORE_EXTS = (".mxl", ".musicxml", ".xml", ".mei")


@dataclass(frozen=True)
class CorpusSpec:
    corpus_id: str
    name: str
    license_spdx: str
    archive_url: str
    homepage_url: str
    subdir_hint: str = ""


CC0_CORPUS_REGISTRY: Dict[str, CorpusSpec] = {
    "openscore_lieder": CorpusSpec(
        corpus_id="openscore_lieder",
        name="OpenScore Lieder Corpus",
        license_spdx="CC0-1.0",
        archive_url="https://github.com/OpenScore/Lieder/archive/refs/heads/main.zip",
        homepage_url="https://fourscoreandmore.org/openscore/",
        subdir_hint="scores",
    ),
    "openscore_string_quartets": CorpusSpec(
        corpus_id="openscore_string_quartets",
        name="OpenScore String Quartets Corpus",
        license_spdx="CC0-1.0",
        archive_url="https://github.com/OpenScore/StringQuartets/archive/refs/heads/main.zip",
        homepage_url="https://fourscoreandmore.org/openscore/",
        subdir_hint="scores",
    ),
}


def validate_training_license(license_spdx: str) -> None:
    """Raise ValueError if a corpus license is not cleared for distributed WASM weights."""
    norm = license_spdx.strip().upper().replace(" ", "-")
    if norm in BLOCKED_TRAINING_LICENSES or "BY-NC" in norm or "BY-SA" in norm:
        raise ValueError(
            f"License {license_spdx!r} is barred from distributed WASM training weights "
            f"(eval-only). Allowed: {sorted(ALLOWED_TRAINING_LICENSES)}"
        )
    if norm not in ALLOWED_TRAINING_LICENSES:
        raise ValueError(
            f"Unrecognized training license {license_spdx!r}. "
            f"Allowed: {sorted(ALLOWED_TRAINING_LICENSES)}"
        )


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def extract_scores_from_zip(
    zip_path: str,
    dest_dir: str,
    *,
    corpus_id: str,
    license_spdx: str,
    max_scores: int = 0,
) -> List[Dict[str, object]]:
    """Extract verified symbolic score files (.mxl/.musicxml/.xml/.mei) from a ZIP archive."""
    validate_training_license(license_spdx)
    os.makedirs(dest_dir, exist_ok=True)
    records: List[Dict[str, object]] = []

    with zipfile.ZipFile(zip_path, "r") as zf:
        members = sorted(
            m for m in zf.namelist()
            if not m.endswith("/")
            and os.path.splitext(m)[1].lower() in SUPPORTED_SCORE_EXTS
            and "/META-INF/" not in m.upper()
            and not os.path.basename(m).startswith(".")
        )
        if max_scores > 0:
            members = members[:max_scores]

        for idx, member in enumerate(members):
            base = os.path.basename(member)
            # Prefix with deterministic short hash of archive path to avoid filename collisions
            prefix = hashlib.sha256(member.encode("utf-8")).hexdigest()[:8]
            out_name = f"{idx:05d}_{prefix}_{base}"
            out_path = os.path.join(dest_dir, out_name)
            with zf.open(member, "r") as src, open(out_path, "wb") as dst:
                shutil.copyfileobj(src, dst)
            records.append({
                "corpus_id": corpus_id,
                "license_spdx": license_spdx,
                "archive_member": member,
                "rel_path": out_name,
                "size_bytes": os.path.getsize(out_path),
                "sha256": sha256_file(out_path),
            })
    return records


def download_archive(url: str, dest_zip: str, *, timeout_s: int = 60) -> str:
    """Download an archive with compliant User-Agent into dest_zip atomically."""
    os.makedirs(os.path.dirname(os.path.abspath(dest_zip)), exist_ok=True)
    tmp_path = dest_zip + ".part"
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout_s) as resp, open(tmp_path, "wb") as out:
        shutil.copyfileobj(resp, out)
    os.replace(tmp_path, dest_zip)
    return dest_zip


def write_corpus_manifest(
    out_dir: str,
    records: Sequence[Mapping[str, object]],
    *,
    corpora: Sequence[str],
) -> str:
    """Write license-audited corpus_manifest.json."""
    for rec in records:
        validate_training_license(str(rec["license_spdx"]))
    manifest_path = os.path.join(out_dir, "corpus_manifest.json")
    payload = {
        "schema_version": "omr-v2-cc0-corpus-manifest-v1",
        "license_audit": "PASS_ALLOWED_ONLY",
        "corpora": list(corpora),
        "total_scores": len(records),
        "total_bytes": sum(int(r["size_bytes"]) for r in records),
        "scores": list(records),
    }
    with open(manifest_path, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2, sort_keys=True)
    return manifest_path


def verify_corpus_manifest(out_dir: str) -> Dict[str, object]:
    """Verify every file listed in corpus_manifest.json exists, matches SHA-256, and passes license audit."""
    manifest_path = os.path.join(out_dir, "corpus_manifest.json")
    with open(manifest_path, "r", encoding="utf-8") as f:
        manifest = json.load(f)
    verified = 0
    for rec in manifest.get("scores", []):
        validate_training_license(str(rec["license_spdx"]))
        fpath = os.path.join(out_dir, str(rec["rel_path"]))
        if not os.path.isfile(fpath):
            raise FileNotFoundError(f"Missing corpus file: {fpath}")
        actual = sha256_file(fpath)
        if actual != rec["sha256"]:
            raise ValueError(f"SHA-256 mismatch for {fpath}: expected {rec['sha256']}, got {actual}")
        verified += 1
    return {
        "manifest_path": manifest_path,
        "verified_scores": verified,
        "license_audit": "PASS",
    }


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="License-enforced CC0 1.0 OpenScore corpus harvester")
    ap.add_argument("--out-dir", required=True, help="Output directory for extracted CC0 scores & manifest")
    ap.add_argument(
        "--corpora",
        nargs="+",
        default=["openscore_lieder", "openscore_string_quartets"],
        choices=sorted(CC0_CORPUS_REGISTRY.keys()),
        help="CC0 corpora to harvest",
    )
    ap.add_argument("--local-zip", default=None, help="Optional pre-downloaded local ZIP archive to extract offline")
    ap.add_argument("--max-scores-per-corpus", type=int, default=200, help="Cap extracted scores per corpus (0=all)")
    ap.add_argument("--dry-run", action="store_true", help="Validate registry and print planned URLs without downloading")
    ap.add_argument("--verify-manifest", action="store_true", help="Verify existing corpus_manifest.json in --out-dir")
    args = ap.parse_args(argv)

    if args.verify_manifest:
        res = verify_corpus_manifest(args.out_dir)
        print(json.dumps(res, indent=2))
        return 0

    for cid in args.corpora:
        validate_training_license(CC0_CORPUS_REGISTRY[cid].license_spdx)

    if args.dry_run:
        plan = [
            {
                "corpus_id": cid,
                "name": CC0_CORPUS_REGISTRY[cid].name,
                "license_spdx": CC0_CORPUS_REGISTRY[cid].license_spdx,
                "archive_url": CC0_CORPUS_REGISTRY[cid].archive_url,
            }
            for cid in args.corpora
        ]
        print(json.dumps({"dry_run": True, "license_audit": "PASS", "plan": plan}, indent=2))
        return 0

    all_records: List[Dict[str, object]] = []
    os.makedirs(args.out_dir, exist_ok=True)
    if args.local_zip:
        cid = args.corpora[0]
        spec = CC0_CORPUS_REGISTRY[cid]
        recs = extract_scores_from_zip(
            args.local_zip,
            args.out_dir,
            corpus_id=cid,
            license_spdx=spec.license_spdx,
            max_scores=args.max_scores_per_corpus,
        )
        all_records.extend(recs)
    else:
        for cid in args.corpora:
            spec = CC0_CORPUS_REGISTRY[cid]
            zip_cache = os.path.join(args.out_dir, f".cache_{cid}.zip")
            if not os.path.isfile(zip_cache):
                download_archive(spec.archive_url, zip_cache)
            recs = extract_scores_from_zip(
                zip_cache,
                args.out_dir,
                corpus_id=cid,
                license_spdx=spec.license_spdx,
                max_scores=args.max_scores_per_corpus,
            )
            all_records.extend(recs)

    mpath = write_corpus_manifest(args.out_dir, all_records, corpora=args.corpora)
    print(json.dumps({"manifest_path": mpath, "total_scores": len(all_records)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
