#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# https://github.com/1337farm/licensing
"""Strict 1-to-1 validator for lp226_manifest.json <-> lp226_ledger.json.

Guarantees:
1. Every key in lp226_ledger.json exists verbatim in lp226_manifest.json (zero typos/invented names).
2. Zero wildcard characters (* or ?) in manifest or ledger keys.
3. Every manifest path is present in the ledger (mapped + partial + missing + out_of_scope == total_ly).
4. Status is strictly one of: mapped, partial, missing, out_of_scope.
5. Every test ID referenced by mapped/partial entries exists verbatim in index.html.
6. ledger.counts matches actual computed tallies exactly.
7. verified_svg cannot be true unless a real LilyPond SVG diff exists in svg_parity_diff.json.
"""
import argparse
import json
import re
import sys
from collections import Counter
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
MANIFEST_PATH = WEB_DIR / "lp226_manifest.json"
LEDGER_PATH = WEB_DIR / "lp226_ledger.json"
INDEX_HTML = WEB_DIR / "index.html"
SVG_DIFF_PATH = WEB_DIR / "svg_parity_diff.json"
VERBATIM_REPORT_PATH = WEB_DIR / "lp226_verbatim_svg_report.json"

ALLOWED_STATUSES = {"mapped", "partial", "missing", "out_of_scope"}


def validate() -> tuple[list[str], dict]:
    errors: list[str] = []

    if not MANIFEST_PATH.exists():
        return [f"Missing manifest: {MANIFEST_PATH.name}"], {}
    if not LEDGER_PATH.exists():
        return [f"Missing ledger: {LEDGER_PATH.name}"], {}

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    ledger = json.loads(LEDGER_PATH.read_text(encoding="utf-8"))

    files = manifest.get("files", [])
    if not isinstance(files, list) or not files:
        errors.append("manifest.files must be a non-empty list")
        return errors, {}

    if len(files) != len(set(files)):
        errors.append("manifest.files contains duplicate entries")
    if manifest.get("total_ly") != len(files):
        errors.append(f"manifest.total_ly ({manifest.get('total_ly')}) != len(files) ({len(files)})")

    manifest_set = set(files)
    entries = ledger.get("entries", {})
    if not isinstance(entries, dict):
        errors.append("ledger.entries must be a dict")
        return errors, {}

    # 1. Upstream commit alignment
    if ledger.get("upstream_commit") != manifest.get("upstream_commit"):
        errors.append(
            f"upstream_commit mismatch: ledger={ledger.get('upstream_commit')} manifest={manifest.get('upstream_commit')}"
        )

    # 2. Wildcard checks
    for f in files:
        if "*" in f or "?" in f:
            errors.append(f"Wildcard not allowed in manifest: {f}")
    for k in entries:
        if "*" in k or "?" in k:
            errors.append(f"Wildcard not allowed in ledger: {k}")

    # 3. Exact 1-to-1 key equality
    ledger_set = set(entries.keys())
    extra_in_ledger = sorted(ledger_set - manifest_set)
    missing_from_ledger = sorted(manifest_set - ledger_set)
    if extra_in_ledger:
        errors.append(f"{len(extra_in_ledger)} ledger keys not in manifest (e.g. {extra_in_ledger[:5]})")
    if missing_from_ledger:
        errors.append(f"{len(missing_from_ledger)} manifest files missing from ledger (e.g. {missing_from_ledger[:5]})")

    # 4. Extract valid Urtext scenario/preset IDs from index.html
    idx_html = INDEX_HTML.read_text(encoding="utf-8")
    valid_test_ids = set(re.findall(r"\bid:\s*'([a-z0-9_]+)'", idx_html))

    # 5. Check real LilyPond SVG diff count
    lp_svg_compared = 0
    if SVG_DIFF_PATH.exists():
        try:
            diff_data = json.loads(SVG_DIFF_PATH.read_text(encoding="utf-8"))
            lp_svg_compared = int(diff_data.get("lilypond_compared", 0))
        except Exception:
            lp_svg_compared = 0

    # 6. Validate each entry
    computed = Counter()
    verified_svg_count = 0
    for key, val in entries.items():
        if not isinstance(val, dict):
            errors.append(f"{key}: entry must be a dict")
            continue
        status = val.get("status")
        if status not in ALLOWED_STATUSES:
            errors.append(f"{key}: invalid status '{status}'")
            continue
        computed[status] += 1

        tests = val.get("tests", [])
        if not isinstance(tests, list):
            errors.append(f"{key}: tests must be a list")
            continue
        if status in ("mapped", "partial") and len(tests) == 0:
            errors.append(f"{key}: status '{status}' requires at least 1 linked test ID")
        for tid in tests:
            if tid not in valid_test_ids:
                errors.append(f"{key}: dangling test ID '{tid}' not found in index.html")

        if status == "out_of_scope" and not str(val.get("reason", "")).strip():
            errors.append(f"{key}: status 'out_of_scope' requires a non-empty reason")

        if val.get("verified_svg"):
            verified_svg_count += 1

    # 6b. Cross-check verified_svg entries directly against verbatim LilyPond SVG report when present
    if VERBATIM_REPORT_PATH.exists():
        vrep = json.loads(VERBATIM_REPORT_PATH.read_text(encoding="utf-8"))
        ok_verbatim = {
            r["file"] for r in vrep.get("entries", [])
            if r.get("compile_ok") and r.get("svg_sha256")
        }
        flagged = {k for k, v in entries.items() if v.get("verified_svg")}
        unbacked = sorted(flagged - ok_verbatim)
        if unbacked:
            errors.append(
                f"{len(unbacked)} verified_svg entries not backed by compile_ok+sha256 in {VERBATIM_REPORT_PATH.name} (e.g. {unbacked[:5]})"
            )
    elif verified_svg_count > lp_svg_compared:
        errors.append(
            f"verified_svg count ({verified_svg_count}) exceeds actual svg_parity_diff.json lilypond_compared ({lp_svg_compared})"
        )

    # 7. Tally equality
    expected_counts = {
        "total_ly": len(files),
        "mapped": computed["mapped"],
        "partial": computed["partial"],
        "missing": computed["missing"],
        "out_of_scope": computed["out_of_scope"],
        "verified_svg": verified_svg_count,
    }
    if sum(computed.values()) != len(files):
        errors.append(f"Status tally sum ({sum(computed.values())}) != total_ly ({len(files)})")
    if ledger.get("counts") != expected_counts:
        errors.append(f"ledger.counts mismatch: stored={ledger.get('counts')} computed={expected_counts}")

    summary = {
        "upstream_commit": manifest.get("upstream_commit_short", ""),
        "upstream_branch": manifest.get("upstream_branch", ""),
        "counts": expected_counts,
        "legacy_non_verbatim_count": len(ledger.get("legacy_non_verbatim_parity_matrix_refs", [])),
    }
    return errors, summary


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--json", help="Optional path to emit JSON summary")
    args = parser.parse_args()

    errors, summary = validate()
    c = summary.get("counts", {})
    if c:
        in_scope = c["total_ly"] - c["out_of_scope"]
        pct = (100.0 * c["mapped"] / in_scope) if in_scope else 0.0
        print(
            f"=== LILYPOND {summary.get('upstream_branch')} ({summary.get('upstream_commit')}) EXACT LEDGER ==="
        )
        print(
            f"Total .ly: {c['total_ly']} | Mapped: {c['mapped']} | Partial: {c['partial']} | "
            f"Missing: {c['missing']} | Out of scope: {c['out_of_scope']} | Verified SVG: {c['verified_svg']}"
        )
        print(
            f"In-scope mapped: {c['mapped']}/{in_scope} ({pct:.2f}%) | "
            f"Legacy non-verbatim refs tracked: {summary.get('legacy_non_verbatim_count', 0)}"
        )

    if errors:
        print(f"LP226 LEDGER VALIDATION FAILED ({len(errors)} error(s)):")
        for e in errors[:25]:
            print(f"  - {e}")
        return 1

    print("LP226 LEDGER VALIDATION: PASS (0 wildcards, 0 dangling, exact 1-to-1 tally)")
    if args.json:
        Path(args.json).write_text(json.dumps({"ok": True, **summary}, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
