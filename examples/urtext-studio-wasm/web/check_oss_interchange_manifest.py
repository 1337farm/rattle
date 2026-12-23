#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 94-95: Strict zero-wildcard validator for `oss_interchange_manifest.json`
(pinned MuseScore 4c62bbc + OSMD 3bfed9f MusicXML & MEI interchange corpus).
"""

import json
import sys
from pathlib import Path

MANIFEST_PATH = Path(__file__).with_name("oss_interchange_manifest.json")


def validate() -> tuple[list[str], dict]:
    data = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    errors: list[str] = []
    if data.get("schema") != "urtext.oss_interchange_manifest.v1":
        errors.append(f"unexpected schema {data.get('schema')}")

    sources = data.get("sources", {})
    grand_total = 0
    for name, src in sources.items():
        if not src.get("commit") or not src.get("repo"):
            errors.append(f"{name}: missing repo or pinned commit")
        for kind in ("musicxml", "mei"):
            paths = src.get(kind, [])
            seen = set()
            for p in paths:
                if not p or any(ch in p for ch in "*?[]"):
                    errors.append(f"{name}.{kind}: invalid/wildcard path {p!r}")
                if p in seen:
                    errors.append(f"{name}.{kind}: duplicate path {p!r}")
                seen.add(p)
            grand_total += len(paths)

    expected_total = data.get("totals", {}).get("grand_total")
    if grand_total != expected_total:
        errors.append(f"totals.grand_total mismatch: declared={expected_total} actual={grand_total}")

    summary = {
        "schema": data.get("schema"),
        "totals": data.get("totals", {}),
        "commits": {k: v.get("commit") for k, v in sources.items()},
    }
    return errors, summary


def main() -> int:
    errors, summary = validate()
    if errors:
        for e in errors[:20]:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1
    t = summary["totals"]
    print(
        f"OSS INTERCHANGE MANIFEST OK: {t['grand_total']} exact paths "
        f"(musescore musicxml={t['musescore_musicxml']} mei={t['musescore_mei']} | "
        f"osmd musicxml={t['osmd_musicxml']} | 0 wildcards, 0 duplicates)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
