#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Ground-truth scorer comparing OMR output on omr/examples/*.pdf against web/dual_suite/*.urtext."""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
OMR_DIR = os.path.dirname(HERE)
DUAL_DIR = os.path.join(os.path.dirname(OMR_DIR), "web", "dual_suite")
sys.path.insert(0, OMR_DIR)
from omr_pipeline import run_omr  # noqa: E402

EXAMPLES = [
    ("01_c_major_scale", "d01_c_major_scale.urtext"),
    ("02_g_major_bass_clef", "d02_g_major_bass_clef.urtext"),
    ("03_alto_c_clef", "d03_alto_c_clef.urtext"),
    ("04_dynamics_levels", "d13_dynamics_levels.urtext"),
    ("05_compound_6_8_beamed", "d17_compound_6_8_beamed.urtext"),
    ("06_eb_major_accent_study", "d19_eb_major_accent_study.urtext"),
    ("07_grand_staff_piano_duo", "d22_grand_staff_piano_duo.urtext"),
    ("08_dotted_rhythms_syncopation", "d25_dotted_rhythms_syncopation.urtext"),
    ("09_ties_cross_bar", "d26_ties_cross_bar.urtext"),
    ("10_accidentals_chromatic", "d27_accidentals_chromatic.urtext"),
    ("11_rests_mixed_durations", "d28_rests_mixed_durations.urtext"),
    ("12_odd_meter_5_4", "d30_odd_meter_5_4.urtext"),
    ("13_sixteenth_beamed_runs", "d31_sixteenth_beamed_runs.urtext"),
    ("14_string_quartet_4staff", "d34_string_quartet_4staff.urtext"),
    ("15_cut_time_2_2_alla_breve", "d39_cut_time_2_2_alla_breve.urtext"),
    ("16_whole_half_chorale_d_major", "d55_whole_half_chorale_d_major.urtext"),
    ("17_asymmetric_7_8_dance", "d61_asymmetric_7_8_dance.urtext"),
    ("18_quartet_a_major_capstone", "d66_quartet_a_major_capstone.urtext"),
]


def _parse_gt(path: str) -> dict:
    with open(path, "r", encoding="utf-8") as f:
        txt = f.read()

    def g(key: str) -> str:
        m = re.search(rf"^{key}:\s*(.+)$", txt, re.M)
        return m.group(1).strip() if m else ""

    voices = re.findall(r"^V(\d+):", txt, re.M)
    note_toks = re.findall(r"\b([A-G][#bn]?\d:\d+\.?~?|r:\d+\.?)\b", txt)
    dyns = re.findall(r"@(ppp|pp|p|mp|mf|f|ff|fff|sfz|fp)\b", txt)
    return {
        "clef": g("clef"),
        "key": g("key"),
        "time": g("time"),
        "staves": len(set(voices)),
        "notes": len(note_toks),
        "dyns": len(dyns),
        "ties": txt.count("~"),
    }


def main() -> int:
    staff_ok = clef_ok = key_ok = time_ok = note_exact = 0
    total = len(EXAMPLES)
    def _score_one(item: tuple[str, str], tmp: str) -> tuple[str, dict, dict]:
        stem_i, src_i = item
        pdf_i = os.path.join(HERE, f"{stem_i}.pdf")
        gt_i = _parse_gt(os.path.join(DUAL_DIR, src_i))
        pref_i = os.path.join(tmp, stem_i)
        subprocess.run(["pdftoppm", "-png", "-r", "200", "-f", "1", "-l", "1", pdf_i, pref_i], check=True)
        return stem_i, gt_i, run_omr(f"{pref_i}-1.png", mode="engraved")

    with tempfile.TemporaryDirectory() as tmp:
        results = [_score_one(it, tmp) for it in EXAMPLES]
        for stem, gt, res in results:
            s_ok = len(res["staves"]) == gt["staves"]
            c_ok = (not gt["clef"]) or (res.get("clef") == gt["clef"])
            k_ok = res.get("key_sig") == gt["key"]
            t_ok = res.get("time_sig") == gt["time"]
            n_ok = len(res["notes"]) == gt["notes"]
            staff_ok += int(s_ok)
            clef_ok += int(c_ok)
            key_ok += int(k_ok)
            time_ok += int(t_ok)
            note_exact += int(n_ok)
            flags = f"S{'+' if s_ok else '-'} C{'+' if c_ok else '-'} K{'+' if k_ok else '-'} T{'+' if t_ok else '-'} N{'+' if n_ok else '-'}"
            print(
                f"{stem:32s} [{flags}] "
                f"st={len(res['staves'])}/{gt['staves']} "
                f"key={res.get('key_sig','?')}/{gt['key']} "
                f"time={res.get('time_sig','?')}/{gt['time']} "
                f"n={len(res['notes'])}/{gt['notes']}"
            )
    print(f"=== SCORE ({total} examples): staves={staff_ok}/{total} clef={clef_ok}/{total} key={key_ok}/{total} time={time_ok}/{total} notes_exact={note_exact}/{total} ===")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
