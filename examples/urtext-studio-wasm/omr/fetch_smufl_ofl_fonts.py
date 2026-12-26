#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""License-enforced SIL OFL 1.1 SMuFL Music Font Fetcher for Urtext Studio OMR v2.

Downloads verified SIL Open Font License 1.1 SMuFL music fonts (.otf + SMuFL
metadata .json) so Verovio 6.5+ can register them at runtime via
``tk.registerMusicFontFile(font_path, metadata_path, alias)`` without modifying
the Verovio installation.

Adds 8 diverse engraving & handwritten styles on top of Verovio's bundled
Bravura & Leipzig (10 total SIL OFL 1.1 SMuFL music fonts):
  - Leland         (MuseScore 4 modern clean classical)
  - Gootville      (Vintage 19th-century plate engraving)
  - Petaluma       (Steinberg handwritten jazz / Real Book)
  - MuseJazz       (MuseScore handwritten jazz)
  - FinaleMaestro  (MakeMusic Finale classic commercial engraving)
  - FinaleBroadway (MakeMusic Broadway / musical theater handwritten)
  - Sebastian      (Modern high-contrast classical engraving)
  - GoldenAge      (1930s-1950s swing / handwritten lead-sheet)
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
import os
import shutil
import subprocess
import time
from typing import Dict, List, Optional, Sequence, Tuple
import urllib.error
import urllib.request

USER_AGENT = (
    "Mozilla/5.0 (compatible; Google-Agent; "
    "+https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"
)

ALLOWED_FONT_LICENSES = frozenset({"SIL-OFL-1.1"})


@dataclass(frozen=True)
class SmuflFontSpec:
    name: str
    style: str
    license: str
    font_filename: str
    font_url: str
    metadata_filename: str
    metadata_url: str
    license_url: str


SMUFL_OFL_FONT_CATALOG: Tuple[SmuflFontSpec, ...] = (
    SmuflFontSpec(
        name="Leland",
        style="modern_classical",
        license="SIL-OFL-1.1",
        font_filename="Leland.otf",
        font_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/leland/Leland.otf",
        metadata_filename="leland_metadata.json",
        metadata_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/leland/leland_metadata.json",
        license_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/leland/LICENSE.txt",
    ),
    SmuflFontSpec(
        name="Gootville",
        style="vintage_plate",
        license="SIL-OFL-1.1",
        font_filename="Gootville.otf",
        font_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/gootville/Gootville.otf",
        metadata_filename="gootville_metadata.json",
        metadata_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/gootville/metadata.json",
        license_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/gootville/readme.txt",
    ),
    SmuflFontSpec(
        name="Petaluma",
        style="handwritten_jazz",
        license="SIL-OFL-1.1",
        font_filename="Petaluma.otf",
        font_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/petaluma/Petaluma.otf",
        metadata_filename="petaluma_metadata.json",
        metadata_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/petaluma/petaluma_metadata.json",
        license_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/petaluma/OFL.txt",
    ),
    SmuflFontSpec(
        name="MuseJazz",
        style="handwritten_jazz",
        license="SIL-OFL-1.1",
        font_filename="MuseJazz.otf",
        font_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/musejazz/MuseJazz.otf",
        metadata_filename="musejazz_metadata.json",
        metadata_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/musejazz/metadata.json",
        license_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/musejazz/OFL.txt",
    ),
    SmuflFontSpec(
        name="FinaleMaestro",
        style="commercial_classical",
        license="SIL-OFL-1.1",
        font_filename="FinaleMaestro.otf",
        font_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/finalemaestro/FinaleMaestro.otf",
        metadata_filename="FinaleMaestro.json",
        metadata_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/finalemaestro/FinaleMaestro.json",
        license_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/finalemaestro/OFL.txt",
    ),
    SmuflFontSpec(
        name="FinaleBroadway",
        style="handwritten_broadway",
        license="SIL-OFL-1.1",
        font_filename="FinaleBroadway.otf",
        font_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/finalebroadway/FinaleBroadway.otf",
        metadata_filename="FinaleBroadway.json",
        metadata_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/finalebroadway/FinaleBroadway.json",
        license_url="https://raw.githubusercontent.com/musescore/MuseScore/HEAD/fonts/finalebroadway/OFL.txt",
    ),
    SmuflFontSpec(
        name="Sebastian",
        style="high_contrast_classical",
        license="SIL-OFL-1.1",
        font_filename="Sebastian.otf",
        font_url="https://raw.githubusercontent.com/fkretlow/sebastian/HEAD/fonts/Sebastian.otf",
        metadata_filename="Sebastian.json",
        metadata_url="https://raw.githubusercontent.com/fkretlow/sebastian/HEAD/fonts/Sebastian.json",
        license_url="https://raw.githubusercontent.com/fkretlow/sebastian/HEAD/fonts/OFL.txt",
    ),
    SmuflFontSpec(
        name="GoldenAge",
        style="handwritten_swing",
        license="SIL-OFL-1.1",
        font_filename="GoldenAge.otf",
        font_url="https://raw.githubusercontent.com/benwiggy/GoldenAge/HEAD/fonts/Golden%20Age.otf",
        metadata_filename="GoldenAge.json",
        metadata_url="https://raw.githubusercontent.com/benwiggy/GoldenAge/HEAD/fonts/Golden%20Age.json",
        license_url="https://raw.githubusercontent.com/benwiggy/GoldenAge/HEAD/OFL.txt",
    ),
)

SMUFL_CATALOG_BY_NAME: Dict[str, SmuflFontSpec] = {
    spec.name.lower(): spec for spec in SMUFL_OFL_FONT_CATALOG
}


def validate_font_license(spec: SmuflFontSpec) -> None:
    if spec.license not in ALLOWED_FONT_LICENSES:
        raise ValueError(
            f"Disallowed font license {spec.license!r} for {spec.name!r}; "
            f"allowed={sorted(ALLOWED_FONT_LICENSES)}"
        )


def _sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def _download_with_retries(url: str, dest: str, *, retries: int = 4, timeout: int = 30) -> int:
    tmp = dest + ".part"
    curl = shutil.which("curl")
    if curl:
        proc = subprocess.run(
            [
                curl,
                "-fsSL",
                "--retry",
                str(retries),
                "--retry-delay",
                "1",
                "--max-time",
                str(timeout),
                "-A",
                USER_AGENT,
                "-o",
                tmp,
                url,
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode == 0 and os.path.isfile(tmp) and os.path.getsize(tmp) > 0:
            os.replace(tmp, dest)
            return os.path.getsize(dest)
        if os.path.isfile(tmp):
            os.remove(tmp)

    last_err: Optional[Exception] = None
    for attempt in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                data = resp.read()
            with open(tmp, "wb") as f:
                f.write(data)
            os.replace(tmp, dest)
            return len(data)
        except Exception as exc:
            last_err = exc
            if attempt < retries:
                time.sleep(0.6 * attempt)
    raise RuntimeError(f"Failed to download {url} after {retries} attempts: {last_err}")


def discover_smufl_fonts(fonts_dir: str) -> Dict[str, Tuple[str, str]]:
    """Discover installed (font_path, metadata_json_path) pairs inside ``fonts_dir``.

    Checks ``smufl_fonts_manifest.json`` first, then falls back to scanning
    known catalog filenames in ``fonts_dir``.
    """
    found: Dict[str, Tuple[str, str]] = {}
    if not fonts_dir or not os.path.isdir(fonts_dir):
        return found

    manifest_path = os.path.join(fonts_dir, "smufl_fonts_manifest.json")
    if os.path.isfile(manifest_path):
        try:
            with open(manifest_path, "r", encoding="utf-8") as f:
                manifest = json.load(f)
            for entry in manifest.get("fonts", []):
                if entry.get("license") not in ALLOWED_FONT_LICENSES:
                    continue
                fp = os.path.join(fonts_dir, entry["font_filename"])
                mp = os.path.join(fonts_dir, entry["metadata_filename"])
                if os.path.isfile(fp) and os.path.isfile(mp):
                    found[str(entry["name"])] = (fp, mp)
        except Exception:
            pass

    for spec in SMUFL_OFL_FONT_CATALOG:
        if spec.name in found:
            continue
        fp = os.path.join(fonts_dir, spec.font_filename)
        mp = os.path.join(fonts_dir, spec.metadata_filename)
        if os.path.isfile(fp) and os.path.isfile(mp):
            found[spec.name] = (fp, mp)

    return found


def fetch_smufl_ofl_fonts(
    out_dir: str,
    *,
    font_names: Optional[Sequence[str]] = None,
    dry_run: bool = False,
) -> Dict[str, object]:
    """Download SIL OFL 1.1 SMuFL fonts and emit ``smufl_fonts_manifest.json``."""
    selected: List[SmuflFontSpec] = []
    if not font_names or (len(font_names) == 1 and font_names[0].lower() == "all"):
        selected = list(SMUFL_OFL_FONT_CATALOG)
    else:
        for raw in font_names:
            key = raw.strip().lower()
            if not key:
                continue
            if key not in SMUFL_CATALOG_BY_NAME:
                raise ValueError(
                    f"Unknown SMuFL font {raw!r}; available={[s.name for s in SMUFL_OFL_FONT_CATALOG]}"
                )
            selected.append(SMUFL_CATALOG_BY_NAME[key])

    for spec in selected:
        validate_font_license(spec)

    if dry_run:
        return {
            "dry_run": True,
            "out_dir": out_dir,
            "license_policy": sorted(ALLOWED_FONT_LICENSES),
            "fonts": [
                {
                    "name": s.name,
                    "style": s.style,
                    "license": s.license,
                    "font_filename": s.font_filename,
                    "font_url": s.font_url,
                    "metadata_filename": s.metadata_filename,
                    "metadata_url": s.metadata_url,
                }
                for s in selected
            ],
        }

    os.makedirs(out_dir, exist_ok=True)
    entries: List[Dict[str, object]] = []
    for spec in selected:
        font_path = os.path.join(out_dir, spec.font_filename)
        meta_path = os.path.join(out_dir, spec.metadata_filename)
        lic_path = os.path.join(out_dir, f"{spec.name}_OFL.txt")

        if not os.path.isfile(font_path):
            _download_with_retries(spec.font_url, font_path)
        if not os.path.isfile(meta_path):
            _download_with_retries(spec.metadata_url, meta_path)
        if not os.path.isfile(lic_path):
            try:
                _download_with_retries(spec.license_url, lic_path, retries=2)
            except Exception:
                pass

        # Sanity-check SMuFL metadata JSON is valid JSON
        with open(meta_path, "r", encoding="utf-8") as mf:
            meta_obj = json.load(mf)
        if not isinstance(meta_obj, dict):
            raise ValueError(f"Invalid SMuFL metadata JSON for {spec.name}")

        entries.append(
            {
                "name": spec.name,
                "style": spec.style,
                "license": spec.license,
                "font_filename": spec.font_filename,
                "font_bytes": os.path.getsize(font_path),
                "font_sha256": _sha256_file(font_path),
                "metadata_filename": spec.metadata_filename,
                "metadata_bytes": os.path.getsize(meta_path),
                "metadata_sha256": _sha256_file(meta_path),
            }
        )

    manifest = {
        "schema_version": "smufl-ofl-fonts-v1",
        "license_policy": sorted(ALLOWED_FONT_LICENSES),
        "font_count": len(entries),
        "fonts": entries,
    }
    manifest_path = os.path.join(out_dir, "smufl_fonts_manifest.json")
    with open(manifest_path, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2, sort_keys=True)
    return manifest


def verify_smufl_manifest(fonts_dir: str) -> Dict[str, object]:
    manifest_path = os.path.join(fonts_dir, "smufl_fonts_manifest.json")
    with open(manifest_path, "r", encoding="utf-8") as f:
        manifest = json.load(f)
    verified = 0
    for entry in manifest.get("fonts", []):
        if entry.get("license") not in ALLOWED_FONT_LICENSES:
            raise ValueError(f"Disallowed license in manifest: {entry}")
        fp = os.path.join(fonts_dir, entry["font_filename"])
        mp = os.path.join(fonts_dir, entry["metadata_filename"])
        if _sha256_file(fp) != entry["font_sha256"]:
            raise ValueError(f"SHA-256 mismatch for {fp}")
        if _sha256_file(mp) != entry["metadata_sha256"]:
            raise ValueError(f"SHA-256 mismatch for {mp}")
        verified += 1
    return {"verified_fonts": verified, "manifest_path": manifest_path}


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="Fetch SIL OFL 1.1 SMuFL fonts for Verovio OMR v2 generation")
    ap.add_argument("--out-dir", required=True, help="Target directory for SMuFL .otf + metadata .json files")
    ap.add_argument("--fonts", nargs="*", default=["all"], help="Font names or 'all'")
    ap.add_argument("--dry-run", action="store_true", help="Print verified font catalog without downloading")
    ap.add_argument("--verify-manifest", action="store_true", help="Verify SHA-256 checksums in smufl_fonts_manifest.json")
    args = ap.parse_args(argv)
    if args.verify_manifest:
        res = verify_smufl_manifest(args.out_dir)
    else:
        res = fetch_smufl_ofl_fonts(args.out_dir, font_names=args.fonts, dry_run=args.dry_run)
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
