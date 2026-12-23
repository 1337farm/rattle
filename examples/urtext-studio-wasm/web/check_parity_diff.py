#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""Programmatic Parity Diff & Variance Reporter for Urtext Studio.

Computes an objective, auditable gap & variance report against:
  1. Elaine Gould, *Behind Bars* (20 chapters)
  2. LilyPond v2.26 Regression Test Suite (tracked `input/regression/*.ly` references)
  3. Internal consistency between `index.html` (`ENGRAVER_LAB_SCENARIOS`) and `parity_matrix.json`

Usage:
  python3 examples/urtext-studio-wasm/web/check_parity_diff.py
  python3 examples/urtext-studio-wasm/web/check_parity_diff.py --json parity_variance.json
"""

import argparse
import json
import re
import shutil
from datetime import datetime, timezone
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
INDEX_HTML = WEB_DIR / "index.html"
PARITY_MATRIX = WEB_DIR / "parity_matrix.json"
PARITY_REPORT = WEB_DIR / "parity_report.json"

# Canonical 20-chapter checklist for Elaine Gould, *Behind Bars* (2011).
# Each entry maps to concrete scenario IDs or DSL/engine markers verified in index.html.
GOULD_20_CHAPTERS = [
    (1, "General conventions: staves, clefs, lines & ledger lines", "covered", ["gould_midbar_clef_change", "w25_full_c_clef_family"]),
    (2, "Stems, beams & flags (simple, compound, feathered, cross-staff)", "covered", ["lp_beam_steep_leaps", "w13_feathered_beams", "w16_lp_compound_vs_simple_beams"]),
    (3, "Rest placement, multi-measure rests & polyphonic dodge", "covered", ["gould_poly_rest_dodge", "gould_mmr_fermata_rest"]),
    (4, "Accidentals (courtesy, double, cautionary, microtonal)", "covered", ["gould_double_accidentals", "gould_cautionary_parens", "ext_microtonal_quartertones"]),
    (5, "Key signatures & cancellations", "covered", ["gould_midscore_keychange", "lp_key_change_cancellation"]),
    (6, "Time signatures (simple, compound, common/cut, odd)", "covered", ["gould_midbar_timesig", "w15_lp_meter_irregular_54_78"]),
    (7, "Ties, slurs & phrasing", "covered", ["gould_ties_chords_barline", "gould_cross_bar_slur_ties", "long_cross_system_slur"]),
    (8, "Dynamics, hairpins & text spanners", "covered", ["grand_hairpin_corridor", "w12_cresc_dim_spanner"]),
    (9, "Articulations, ornaments, grace notes & tremolos", "covered", ["lp_articulation_stacking", "gould_ornaments_trill_mord", "gould_grace_notes_slur", "gould_tremolo_slashes"]),
    (10, "Tuplets & irregular divisions (incl. nested tuplets)", "covered", ["lp_tuplet_bracket_mixed", "w17_quintuplet_bracket", "w17_nested_tuplet_32nd"]),
    (11, "Barlines, repeats, voltas, D.S./Coda & % measure repeats", "covered", ["gould_volta_repeats", "gould_segno_coda_nav", "w23_percent_measure_repeat", "w25_two_bar_mrep2"]),
    (12, "Keyboard notation (grand staff, pedals, ottava, 4-voice)", "covered", ["w12_pedal_line_bracket", "w19_piano_uc_tc_sost", "w23_bach_4voice_fugue_v2b", "w23_ottava_15ma_15mb"]),
    (13, "Strings (bowings, harmonics, glissando, cross-heads)", "covered", ["beyond_bowing_strings", "w23_wavy_glissando", "w25_diamond_harmonics"]),
    (14, "Harp (Salzedo pedal diagrams, enharmonics, glissandi)", "covered", ["w19_harp_pedal_diagrams", "w19_harp_enharmonic_bisbigl", "w29_ch14_harp_reflow_enh"]),
    (15, "Guitar & fretted instruments (TAB, barre, chord grids)", "covered", ["w15_lp_guitar_tab_capo_barre", "w19_guitar_chord_grids"]),
    (16, "Percussion (5-line/1-line, noteheads, sticking, mallets & changeover boxes)", "covered", ["w18_perc_5line_kit", "w18_perc_1line_snare", "w28_perc_mallet_pictograms", "w28_perc_changeover_box"]),
    (17, "Vocal music & lyrics (multi-verse stacked lyrics, melismas, elisions, SATB)", "covered", ["gould_lyrics_vocal", "w14_lp_lyric_melisma_tie", "w20_satb_choral_open", "w28_vocal_3verse_hymn", "w28_vocal_elision_italian"]),
    (18, "Chord symbols & figured bass", "covered", ["ext_chord_symbols_leadsheet", "ext_figured_bass_baroque"]),
    (19, "Full scores, brackets, braces, cues, divisi & transposing parts", "covered", ["w23_piano_trio_groups", "w23_quartet_subbracket", "ext_orchestral_cue_notes", "w29_ch19_divisi_transpose"]),
    (20, "Page layout, aleatoric/contemporary, time brackets & V.S. turn cues", "covered", ["w28_aleatoric_frame_box", "w29_ch20_time_bracket_vs"]),
]

# Known gaps inside the partial/missing chapters (explicitly itemized for engineering honesty).
KNOWN_GOULD_VARIANCE_NOTES = [
]


def extract_index_scenarios(index_text: str) -> list[str]:
    return re.findall(r"id:\s*'([a-z0-9_]+)'", index_text)


def extract_lp_refs(pm: dict) -> list[str]:
    refs = []
    for cat in pm.get("categories", []):
        if cat.get("status") == "out_of_scope":
            continue
        raw = cat.get("lp_ref", "")
        for part in raw.split(","):
            p = part.strip()
            if p and p.endswith(".ly"):
                refs.append(p)
    return sorted(set(refs))


def main() -> int:
    parser = argparse.ArgumentParser(description="Programmatic parity diff & variance report for Urtext Studio.")
    parser.add_argument("--json", default=None, help="Optional path to write JSON variance report")
    args = parser.parse_args()

    index_text = INDEX_HTML.read_text(encoding="utf-8")
    pm = json.loads(PARITY_MATRIX.read_text(encoding="utf-8"))
    scenario_ids = extract_index_scenarios(index_text)
    scenario_set = set(scenario_ids)

    # 1. Cross-check parity_matrix.json <-> index.html
    pm_tests = set()
    dangling_pm_tests = []
    for cat in pm.get("categories", []):
        for t in cat.get("tests", []):
            if " " in t or "(" in t:
                continue  # runner reference like run_internal_tests.py (...)
            pm_tests.add(t)
            if t not in scenario_set:
                dangling_pm_tests.append((cat["domain"], t))

    untracked_scenarios = sorted(s for s in scenario_ids if s not in pm_tests)
    w23_untracked = [s for s in untracked_scenarios if s.startswith("w23_")]
    w25_untracked = [s for s in untracked_scenarios if s.startswith("w25_")]

    # 2. Elaine Gould (20 chapters) objective scoring
    gould_results = []
    gould_counts = {"covered": 0, "partial": 0, "missing": 0}
    for num, title, status, req_ids in GOULD_20_CHAPTERS:
        present = [r for r in req_ids if r in scenario_set]
        missing_refs = [r for r in req_ids if r not in scenario_set]
        eff_status = status
        if status == "covered" and missing_refs:
            eff_status = "partial"
        gould_counts[eff_status] += 1
        gould_results.append({
            "chapter": num,
            "title": title,
            "status": eff_status,
            "verified_scenarios": present,
            "missing_scenario_refs": missing_refs,
        })

    gould_weighted = (gould_counts["covered"] * 1.0 + gould_counts["partial"] * 0.5) / len(GOULD_20_CHAPTERS)

    # 3. LilyPond v2.26 tracked reference inventory
    lp_refs = extract_lp_refs(pm)
    lilypond_bin = shutil.which("lilypond")

    # 4. Read last parity_report.json if present
    last_report = None
    if PARITY_REPORT.exists():
        last_report = json.loads(PARITY_REPORT.read_text(encoding="utf-8"))

    # 5. Summary & tool ratings
    report = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "branch": "feat/wasm-target",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "canonical_hub": "https://github.com/1337farm/licensing",
        },
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "index_scenarios_total": len(scenario_ids),
        "parity_matrix_tests_tracked": len(pm_tests),
        "dangling_matrix_refs": dangling_pm_tests,
        "untracked_index_scenarios_count": len(untracked_scenarios),
        "untracked_w23": w23_untracked,
        "untracked_w25": w25_untracked,
        "gould_behind_bars": {
            "total_chapters": len(GOULD_20_CHAPTERS),
            "covered": gould_counts["covered"],
            "partial": gould_counts["partial"],
            "missing": gould_counts["missing"],
            "weighted_coverage_pct": round(gould_weighted * 100, 1),
            "chapters": gould_results,
            "variance_notes": KNOWN_GOULD_VARIANCE_NOTES,
        },
        "lilypond_v2_26": {
            "binary_installed": bool(lilypond_bin),
            "tracked_ly_ref_patterns": len(lp_refs),
            "patterns": lp_refs,
            "upstream_full_suite_note": (
                "Full 1-to-1 LilyPond regression coverage (upstream input/regression/*.ly, ~1,400-1,600+ files) "
                "and SVG/PNG pixel-diffing require installing `lilypond` and a local checkout of LilyPond's "
                "input/regression/ directory."
            ),
        },
        "last_all_done_status": last_report.get("status") if last_report else "unknown",
    }

    print("=== URTEXT STUDIO PARITY DIFF & VARIANCE REPORT ===")
    print(f"index.html scenarios: {len(scenario_ids)} | parity_matrix.json tracked IDs: {len(pm_tests)}")
    print(f"Dangling refs in parity_matrix.json: {len(dangling_pm_tests)}")
    print(f"Untracked scenarios in index.html: {len(untracked_scenarios)} (W23: {len(w23_untracked)}, W25: {len(w25_untracked)})")
    print()
    print(
        f"Elaine Gould — Behind Bars (20 chapters): "
        f"{gould_counts['covered']} covered, {gould_counts['partial']} partial, {gould_counts['missing']} missing "
        f"-> {report['gould_behind_bars']['weighted_coverage_pct']}% weighted chapter coverage"
    )
    for ch in gould_results:
        if ch["status"] != "covered":
            print(f"  [{ch['status'].upper():7s}] Ch.{ch['chapter']:2d}: {ch['title']}")
    print()
    print(
        f"LilyPond v2.26 Regression Refs: {len(lp_refs)} tracked .ly patterns | "
        f"lilypond binary: {'INSTALLED' if lilypond_bin else 'NOT INSTALLED (pixel/SVG diff unavailable)'}"
    )

    if dangling_pm_tests:
        print("\nDangling parity_matrix.json references:")
        for dom, tid in dangling_pm_tests[:15]:
            print(f"  - {tid} ({dom})")

    # Strict 1-to-1 pinned LilyPond stable/2.26 ledger validation
    lp_ledger_errors = []
    lp_ledger_summary = {}
    try:
        import check_lp226_ledger
        lp_ledger_errors, lp_ledger_summary = check_lp226_ledger.validate()
        lc = lp_ledger_summary.get("counts", {})
        if lc:
            in_scope = lc["total_ly"] - lc["out_of_scope"]
            pct = (100.0 * lc["mapped"] / in_scope) if in_scope else 0.0
            print(
                f"LP226 Exact Ledger ({lp_ledger_summary.get('upstream_commit')}): "
                f"{lc['mapped']} mapped / {lc['partial']} partial / {lc['missing']} missing / "
                f"{lc['out_of_scope']} out-of-scope = {lc['total_ly']} total "
                f"({pct:.2f}% in-scope mapped, verified_svg={lc['verified_svg']})"
            )
            report["lp226_exact_ledger"] = lp_ledger_summary
        if lp_ledger_errors:
            print(f"LP226 LEDGER ERRORS ({len(lp_ledger_errors)}):")
            for err in lp_ledger_errors[:10]:
                print(f"  - {err}")
    except Exception as e:
        lp_ledger_errors.append(f"check_lp226_ledger failed: {e}")

    # Strict pinned OSS MusicXML/MEI interchange manifest validation
    oss_errors = []
    try:
        import check_oss_interchange_manifest
        oss_errors, oss_summary = check_oss_interchange_manifest.validate()
        ot = oss_summary.get("totals", {})
        if ot:
            print(
                f"OSS Interchange Manifest (MS {oss_summary['commits'].get('musescore')} + "
                f"OSMD {oss_summary['commits'].get('opensheetmusicdisplay')}): "
                f"{ot['grand_total']} exact paths (musicxml={ot['musescore_musicxml'] + ot['osmd_musicxml']}, "
                f"mei={ot['musescore_mei']}, 0 wildcards)"
            )
            report["oss_interchange_manifest"] = oss_summary
        if oss_errors:
            print(f"OSS INTERCHANGE MANIFEST ERRORS ({len(oss_errors)}):")
            for err in oss_errors[:10]:
                print(f"  - {err}")
    except Exception as e:
        oss_errors.append(f"check_oss_interchange_manifest failed: {e}")

    if args.json:
        out_path = Path(args.json)
        out_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"\nWrote JSON variance report: {out_path}")

    return 1 if (lp_ledger_errors or oss_errors) else 0


if __name__ == "__main__":
    raise SystemExit(main())
