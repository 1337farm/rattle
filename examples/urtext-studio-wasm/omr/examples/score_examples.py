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
    gt_arts: dict[str, int] = {}
    for ak in re.findall(r"!(stac|ten|acc|marc|ferm)\b", txt):
        gt_arts[ak] = gt_arts.get(ak, 0) + 1

    # Voice-aligned event sequence: (staff_idx, pitch, dur)
    seq: list[tuple[int, str, str]] = []
    cur_v = -1
    for line in txt.splitlines():
        s = line.strip()
        vm = re.match(r"^V(\d+):$", s)
        if vm:
            cur_v = int(vm.group(1)) - 1
            continue
        if cur_v < 0 or not s:
            continue
        for m in re.finditer(r"\b([A-G][#bn]?\d|r):(\d+\.?)", s):
            seq.append((cur_v, m.group(1), m.group(2)))

    return {
        "clef": g("clef"),
        "key": g("key"),
        "time": g("time"),
        "staves": len(set(voices)),
        "notes": len(note_toks),
        "dyns": len(dyns),
        "ties": txt.count("~"),
        "seq": seq,
        "arts": gt_arts,
    }


def main() -> int:
    staff_ok = clef_ok = key_ok = time_ok = note_exact = 0
    pitch_exact = dur_exact = seq_exact = 0
    tok_p = tok_d = tok_s = tok_total = 0
    t1_total = t2_total = 0
    art_fp_files = 0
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

            det_seq = [(int(n["staff_index"]), str(n["pitch"]), str(n["duration"])) for n in res["notes"]]
            gt_seq = gt["seq"]
            # Group by voice index for clean position-wise scoring
            det_by_v: dict[int, list[tuple[str, str]]] = {}
            gt_by_v: dict[int, list[tuple[str, str]]] = {}
            for vi, p, d in det_seq:
                det_by_v.setdefault(vi, []).append((p, d))
            for vi, p, d in gt_seq:
                gt_by_v.setdefault(vi, []).append((p, d))
            f_p = f_d = f_s = 0
            f_tot = len(gt_seq)
            for vi, gv in gt_by_v.items():
                dv = det_by_v.get(vi, [])
                for idx_e, (gp, gd) in enumerate(gv):
                    if idx_e < len(dv):
                        dp, dd = dv[idx_e]
                        p_hit = dp == gp
                        d_hit = dd == gd
                        f_p += int(p_hit)
                        f_d += int(d_hit)
                        f_s += int(p_hit and d_hit)
            tok_p += f_p
            tok_d += f_d
            tok_s += f_s
            tok_total += f_tot
            if f_p == f_tot and n_ok:
                pitch_exact += 1
            if f_d == f_tot and n_ok:
                dur_exact += 1
            if f_s == f_tot and n_ok:
                seq_exact += 1

            t1 = int(res.get("triage", {}).get("tier1_accepted_measures", 0))
            t2m = len(res.get("triage", {}).get("tier2_measure_candidates", []))
            t1_total += t1
            t2_total += t2m

            det_arts: dict[str, int] = {}
            for a in res.get("articulations", []):
                ak = str(a.get("kind", ""))
                det_arts[ak] = det_arts.get(ak, 0) + 1
            art_fp = sum(max(0, cnt - gt["arts"].get(k, 0)) for k, cnt in det_arts.items())
            if art_fp > 0:
                art_fp_files += 1

            flags = (
                f"S{'+' if s_ok else '-'} C{'+' if c_ok else '-'} K{'+' if k_ok else '-'} "
                f"T{'+' if t_ok else '-'} N{'+' if n_ok else '-'} "
                f"R{'+' if t2m == 0 else '-'}"
            )
            print(
                f"{stem:32s} [{flags}] "
                f"st={len(res['staves'])}/{gt['staves']} "
                f"k={res.get('key_sig','?')}/{gt['key']} "
                f"t={res.get('time_sig','?')}/{gt['time']} "
                f"n={len(res['notes'])}/{gt['notes']} "
                f"P={f_p}/{f_tot} D={f_d}/{f_tot} Seq={f_s}/{f_tot} "
                f"t1={t1} t2m={t2m} artFP={art_fp}"
            )
    print(
        f"=== SCORE ({total} examples): staves={staff_ok}/{total} clef={clef_ok}/{total} "
        f"key={key_ok}/{total} time={time_ok}/{total} notes_exact={note_exact}/{total} | "
        f"pitch_exact={pitch_exact}/{total} dur_exact={dur_exact}/{total} seq_exact={seq_exact}/{total} "
        f"tok_P={tok_p}/{tok_total} tok_D={tok_d}/{tok_total} tok_Seq={tok_s}/{tok_total} | "
        f"tier1_m={t1_total}/{t1_total + t2_total} art_fp_files={art_fp_files}/{total} ==="
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
