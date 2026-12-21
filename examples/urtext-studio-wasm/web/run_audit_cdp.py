#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""Pure Chrome DevTools Protocol (CDP) headless audit runner for Urtext Studio.

Zero Selenium, zero chromedriver, zero Node dependencies — talks directly to
Chrome/Chromium over the DevTools WebSocket using Python's `websockets`.

Usage:
  python3 examples/urtext-studio-wasm/web/run_audit_cdp.py
  python3 examples/urtext-studio-wasm/web/run_audit_cdp.py --shots /tmp/urtext_shots
"""

import argparse
import asyncio
import base64
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import websockets

DEFAULT_SHOTS = [
    ("mozart_p1", "preset=mozart_k545&page=1"),
    ("moonlight_p1", "preset=beethoven_moonlight&page=1"),
    ("moonlight_p2_m7", "preset=beethoven_moonlight&page=2"),
    ("moonlight_p1_slate", "preset=beethoven_moonlight&page=1&theme=slate"),
    ("lab_triplet_slur", "scenario=slanted_triplet_slur&hitboxes=1"),
    ("lab_poly_ledger_artic", "scenario=poly_ledger_artic&hitboxes=1"),
    ("lab_guitar_tab_hairpin", "scenario=guitar_tab_hairpin&hitboxes=1"),
    ("ext_ledger_leaps", "scenario=extreme_ledger_leaps&hitboxes=1"),
    ("ext_chord_clusters", "scenario=chord_cluster_accidentals&hitboxes=1"),
    ("ext_7flats_wrap", "scenario=extreme_keysig_7flats&hitboxes=1"),
    ("ext_rapid_16ths", "scenario=rapid_16th_slur_artic&hitboxes=1"),
    ("ext_cross_sys_slur", "scenario=long_cross_system_slur&hitboxes=1"),
    ("ext_corridor_squeeze", "scenario=extreme_poly_corridor_squeeze&hitboxes=1"),
    ("gould_ties_chords", "scenario=gould_ties_chords_barline&hitboxes=1"),
    ("gould_poly_rests", "scenario=gould_poly_rest_dodge&hitboxes=1"),
    ("gould_courtesy_acc", "scenario=gould_courtesy_barline_acc&hitboxes=1"),
    ("gould_dotted_chords", "scenario=gould_dotted_chord_stack&hitboxes=1"),
    ("gould_arpeggio", "scenario=gould_arpeggio_acc_collision&hitboxes=1"),
    ("gould_grace_notes", "scenario=gould_grace_notes_slur&hitboxes=1"),
    ("gould_volta_repeats", "scenario=gould_volta_repeats&hitboxes=1"),
    ("gould_clef_change", "scenario=gould_midbar_clef_change&hitboxes=1"),
    ("gould_ornaments", "scenario=gould_ornaments_trill_mord&hitboxes=1"),
    ("gould_ottava", "scenario=gould_ottava_8va_8vb&hitboxes=1"),
    ("gould_pedal", "scenario=gould_pedal_markings&hitboxes=1"),
    ("gould_rehearsal", "scenario=gould_rehearsal_marks&hitboxes=1"),
    ("gould_double_acc", "scenario=gould_double_accidentals&hitboxes=1"),
    ("gould_breath", "scenario=gould_breath_caesura&hitboxes=1"),
    ("gould_segno_coda", "scenario=gould_segno_coda_nav&hitboxes=1"),
    ("gould_tremolo", "scenario=gould_tremolo_slashes&hitboxes=1"),
    ("gould_fingering", "scenario=gould_fingering_digits&hitboxes=1"),
    ("gould_full_parity", "scenario=gould_full_parity_etude&hitboxes=1"),
    ("gould_glissando", "scenario=gould_glissando_lines&hitboxes=1"),
    ("gould_timesig", "scenario=gould_midbar_timesig&hitboxes=1"),
    ("gould_cautionary", "scenario=gould_cautionary_parens&hitboxes=1"),
    ("gould_harmonics", "scenario=gould_harmonics_diamond&hitboxes=1"),
    ("gould_lyrics", "scenario=gould_lyrics_vocal&hitboxes=1"),
    ("gould_grand_master", "scenario=gould_grand_master_parity&hitboxes=1"),
    ("gould_mmr_fermata", "scenario=gould_mmr_fermata_rest&hitboxes=1"),
    ("gould_keychange", "scenario=gould_midscore_keychange&hitboxes=1"),
    ("gould_dashed_bars", "scenario=gould_dashed_barlines&hitboxes=1"),
    ("gould_cross_bar_ties", "scenario=gould_cross_bar_slur_ties&hitboxes=1"),
    ("gould_ultimate_reg", "scenario=gould_ultimate_regression&hitboxes=1"),
    ("lp_octave_acc", "scenario=lp_accidental_octave_cancellation&hitboxes=1"),
    ("lp_key_cancel", "scenario=lp_key_change_cancellation&hitboxes=1"),
    ("lp_dotted_poly", "scenario=lp_multivoice_dotted_collision&hitboxes=1"),
    ("lp_common_cut", "scenario=lp_time_sig_common_cut&hitboxes=1"),
    ("lp_tuplet_grace", "scenario=lp_extreme_tuplet_grace_mix&hitboxes=1"),
    ("lp_ottava_pedal", "scenario=lp_poly_pedal_ottava_wrap&hitboxes=1"),
    ("lp_beam_leaps", "scenario=lp_beam_steep_leaps&hitboxes=1"),
    ("lp_beam_rests", "scenario=lp_beam_rest_breaks&hitboxes=1"),
    ("lp_clef_triple", "scenario=lp_clef_triple_switch&hitboxes=1"),
    ("lp_guitar_tab_ext", "scenario=lp_guitar_tab_capo_extreme&hitboxes=1"),
    ("lp_7sharp_double", "scenario=lp_all_keys_enharmonic_stress&hitboxes=1"),
    ("ext_figured_bass", "scenario=ext_figured_bass_baroque&hitboxes=1"),
    ("ext_microtonal", "scenario=ext_microtonal_quartertones&hitboxes=1"),
    ("ext_cue_notes", "scenario=ext_orchestral_cue_notes&hitboxes=1"),
    ("ext_chord_syms", "scenario=ext_chord_symbols_leadsheet&hitboxes=1"),
    ("ext_full_showcase", "scenario=ext_extended_scope_showcase&hitboxes=1"),
    ("ext_rest_clef_key", "scenario=ext_rest_clef_key_change&hitboxes=1"),
    ("ext_slash_chords", "scenario=ext_leadsheet_transpose_check&hitboxes=1"),
    ("beyond_bowing", "scenario=beyond_bowing_strings&hitboxes=1"),
    ("beyond_xhead", "scenario=beyond_cross_noteheads&hitboxes=1"),
    ("beyond_barre", "scenario=beyond_guitar_barre&hitboxes=1"),
    ("beyond_contemp", "scenario=beyond_contemporary_etude&hitboxes=1"),
    ("beyond_80_milestone", "scenario=beyond_full_80_milestone&hitboxes=1"),
    ("w12_pedline", "scenario=w12_pedal_line_bracket&hitboxes=1"),
    ("w12_trill_span", "scenario=w12_trill_spanner&hitboxes=1"),
    ("w12_cresc_dim", "scenario=w12_cresc_dim_spanner&hitboxes=1"),
    ("w12_brk_chord", "scenario=w12_nonrolled_bracket&hitboxes=1"),
    ("w12_96_finale", "scenario=w12_96score_milestone&hitboxes=1"),
    ("w13_xstaff_beam", "scenario=w13_cross_staff_beam&hitboxes=1"),
    ("w13_feathered", "scenario=w13_feathered_beams&hitboxes=1"),
    ("w13_ped_notch", "scenario=w13_pedal_change_notch&hitboxes=1"),
    ("w13_100_finale", "scenario=w13_100score_milestone&hitboxes=1"),
    ("w14_xstaff_up", "scenario=w14_lp_beam_cross_staff_up&hitboxes=1"),
    ("w14_concave_beam", "scenario=w14_lp_beam_concave_flat&hitboxes=1"),
    ("w14_acc_chord_2nd", "scenario=w14_lp_accidental_chord_2nd&hitboxes=1"),
    ("w14_tuplet_streak", "scenario=w14_lp_tuplet_streak_courtesy&hitboxes=1"),
    ("w14_poly_unison", "scenario=w14_lp_poly_unison_seconds&hitboxes=1"),
    ("w14_112_stress", "scenario=w14_lp_grand_stress_112&hitboxes=1"),
    ("w15_meter_odd", "scenario=w15_lp_meter_irregular_54_78&hitboxes=1"),
    ("w15_tab_barre", "scenario=w15_lp_guitar_tab_capo_barre&hitboxes=1"),
    ("w15_cue_ob_fl", "scenario=w15_lp_cue_note_transpose&hitboxes=1"),
    ("w15_multipage_16", "scenario=w15_lp_multipage_wrap_stress&hitboxes=1"),
    ("w15_mmr_chain", "scenario=w15_lp_mmr_multi_bar_rests&hitboxes=1"),
    ("w15_nav_roadmap", "scenario=w15_lp_repeat_volta_ds_coda&hitboxes=1"),
    ("w15_jazz_lyrics", "scenario=w15_lp_leadsheet_slash_minor&hitboxes=1"),
    ("w15_dyn_spanners", "scenario=w15_lp_dynamics_hairpin_textspan&hitboxes=1"),
    ("w15_dashed_caesura", "scenario=w15_lp_barlines_dashed_fermata&hitboxes=1"),
    ("w15_128_capstone", "scenario=w15_lp_128score_grand_parity&hitboxes=1"),
    ("w16_metric_beams", "scenario=w16_lp_compound_vs_simple_beams&hitboxes=1"),
    ("w16_xstaff_16th", "scenario=w16_lp_xstaff_16th_arpeggio&hitboxes=1"),
    ("w17_alto_viola", "scenario=w17_alto_clef_viola&hitboxes=1"),
    ("w17_32nd_subdiv", "scenario=w17_32nd_beamed_subdiv&hitboxes=1"),
    ("w17_64th_beams", "scenario=w17_64th_flagged_beamed&hitboxes=1"),
    ("w17_double_dot", "scenario=w17_double_dotted_rhythm&hitboxes=1"),
    ("w17_breve", "scenario=w17_breve_alla_breve&hitboxes=1"),
    ("w17_quintuplet", "scenario=w17_quintuplet_bracket&hitboxes=1"),
    ("w18_perc_5line", "scenario=w18_perc_5line_kit&hitboxes=1"),
    ("w18_perc_1line", "scenario=w18_perc_1line_snare&hitboxes=1"),
    ("w18_rslash_jazz", "scenario=w18_rhythm_slashes_comp&hitboxes=1"),
    ("w18_multipass_volta", "scenario=w18_multipass_volta&hitboxes=1"),
    ("w19_chord_grids", "scenario=w19_guitar_chord_grids&hitboxes=1"),
    ("w19_harp_pedals", "scenario=w19_harp_pedal_diagrams&hitboxes=1"),
    ("w19_piano_pedals", "scenario=w19_piano_uc_tc_sost&hitboxes=1"),
    ("w19_158_capstone", "scenario=w19_158score_capstone&hitboxes=1"),
    ("w20_string_quartet", "scenario=w20_string_quartet_haydn&hitboxes=1"),
    ("w20_satb_choral", "scenario=w20_satb_choral_open&hitboxes=1"),
    ("w20_string_trio", "scenario=w20_piano_trio_3staff&hitboxes=1"),
    ("w20_orch_perc", "scenario=w20_orch_perc_trio&hitboxes=1"),
    ("w20_quartet_rep", "scenario=w20_quartet_repeats_volta&hitboxes=1"),
    ("w20_166_capstone", "scenario=w20_166score_orch_capstone&hitboxes=1"),
    ("w23_piano_trio", "scenario=w23_piano_trio_groups&hitboxes=1"),
    ("w23_quartet_sub", "scenario=w23_quartet_subbracket&hitboxes=1"),
    ("w23_4voice_fugue", "scenario=w23_bach_4voice_fugue_v2b&hitboxes=1"),
    ("w23_piccolo_8va", "scenario=w23_piccolo_treble8va&hitboxes=1"),
    ("w23_contrabass_8vb", "scenario=w23_contrabass_8vb&hitboxes=1"),
    ("w23_soprano_clef", "scenario=w23_soprano_c_clef&hitboxes=1"),
    ("w23_15ma_15mb", "scenario=w23_ottava_15ma_15mb&hitboxes=1"),
    ("w23_wavy_gliss", "scenario=w23_wavy_glissando&hitboxes=1"),
    ("w23_mrep_percent", "scenario=w23_percent_measure_repeat&hitboxes=1"),
    ("w23_176_capstone", "scenario=w23_176score_master_capstone&hitboxes=1"),
    ("w25_mezzo_c_clef", "scenario=w25_mezzo_c_clef&hitboxes=1"),
    ("w25_baritone_clef", "scenario=w25_baritone_clef&hitboxes=1"),
    ("w25_two_bar_mrep2", "scenario=w25_two_bar_mrep2&hitboxes=1"),
    ("w25_diamond_harmonics", "scenario=w25_diamond_harmonics&hitboxes=1"),
    ("w25_square_noteheads", "scenario=w25_square_noteheads&hitboxes=1"),
    ("w25_sostenuto_una_corda", "scenario=w25_sostenuto_una_corda&hitboxes=1"),
    ("w25_full_c_clef_family", "scenario=w25_full_c_clef_family&hitboxes=1"),
    ("w25_184_capstone", "scenario=w25_184_master_capstone&hitboxes=1"),
]

STRUCTURAL_CHECKS = {
    "gould_glissando": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'gliss.')",
    "gould_harmonics": "document.querySelectorAll('#score-viewport svg polygon').length >= 4",
    "gould_lyrics": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'Glo-')",
    "gould_segno_coda": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent.includes('D.S. al Coda'))",
    "gould_grand_master": "['Ped.', 'Fine', 'rit.', 'B'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl)) && document.querySelectorAll('#score-viewport svg polygon').length >= 1",
    "gould_mmr_fermata": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === '4')",
    "gould_dashed_bars": "document.querySelectorAll('#score-viewport svg line[stroke-dasharray=\"0.45,0.40\"]').length >= 2",
    "lp_common_cut": "['C', '5', '4', '7', '8'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "lp_ottava_pedal": "['8va', '8vb', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "lp_guitar_tab_ext": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'TAB' || /^\d+$/.test(t.textContent))",
    "lp_7sharp_double": "document.querySelectorAll('#score-viewport svg').length >= 1",
    "ext_figured_bass": "['6', '4', '7', '#3'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "ext_cue_notes": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'Fl.')",
    "ext_chord_syms": "['Cmaj7', 'Dm9', 'G13', 'Am7'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "ext_slash_chords": "['C/E', 'G7/B', 'Dm7/A', 'Cmaj7'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "ext_full_showcase": "['Cmaj7', 'Ob.', '7', 'Ped.', 'Fine'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl)) && document.querySelector('#score-viewport svg').getBoundingClientRect().width <= window.innerWidth + 2",
    "beyond_barre": "['CV', 'CII'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "beyond_contemp": "['Em9', 'Vln.', 'G13', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "beyond_80_milestone": "['Z', 'Gmaj7', 'rit.', 'Fine', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w12_pedline": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'Ped.')",
    "w12_trill_span": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'tr')",
    "w12_cresc_dim": "['cresc.', 'dim.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w12_96_finale": "['Gmaj7', 'tr', 'cresc.', 'Fine', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w13_xstaff_beam": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff\"]').length >= 2 && document.querySelectorAll('#score-viewport svg [data-xstaff=\"1\"]').length >= 2",
    "w13_feathered": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"feather-accel\"]').length >= 3 && document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"feather-rit\"]').length >= 3",
    "w13_ped_notch": "document.querySelectorAll('#score-viewport svg path[data-ped-notches]').length >= 1",
    "w13_100_finale": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff\"]').length >= 1 && document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"feather-accel\"]').length >= 3 && ['Cmaj7', 'G7', 'tr', 'cresc.', 'Fine', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w14_xstaff_up": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff\"]').length >= 2 && document.querySelectorAll('#score-viewport svg [data-xstaff=\"1\"]').length >= 2",
    "w14_concave_beam": "document.querySelectorAll('#score-viewport svg polygon').length >= 4",
    "w14_acc_chord_2nd": "document.querySelectorAll('#score-viewport svg [data-names]').length === 4",
    "w14_tuplet_streak": "Array.from(document.querySelectorAll('#score-viewport svg text')).filter(t => t.textContent === '3').length === 5",
    "w14_poly_unison": "document.querySelectorAll('#score-viewport svg [data-names]').length >= 10",
    "w14_112_stress": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff\"]').length >= 2 && document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"feather-accel\"]').length >= 3 && document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"feather-rit\"]').length >= 3 && document.querySelectorAll('#score-viewport svg path[data-ped-notches]').length >= 1 && ['A', 'B', 'Gmaj7', 'D7', 'Em7', 'tr', 'cresc.', 'Fine', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w15_meter_odd": "['5', '7', '8', '3'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w15_tab_barre": "Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === 'CV')",
    "w15_cue_ob_fl": "['Ob.', 'Fl.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w15_multipage_16": "['A', 'B', 'C', 'D'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl)) && document.querySelectorAll('#score-viewport svg [data-names]').length >= 60",
    "w15_mmr_chain": "['4', '8', '16', 'A', 'B', 'C'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w15_nav_roadmap": "['To Coda', 'D.S.', 'Fine'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent.includes(lbl)))",
    "w15_jazz_lyrics": "['Fmaj7', 'Dm7/C', 'Gm7', 'C7/E', 'Blue', 'home'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w15_dyn_spanners": "['ppp', 'mf', 'ff', 'pp', 'cresc.', 'dim.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w15_dashed_caesura": "document.querySelectorAll('#score-viewport svg line[stroke-dasharray=\"0.45,0.40\"]').length >= 1",
    "w15_128_capstone": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff\"]').length >= 1 && document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"feather-accel\"]').length >= 3 && document.querySelectorAll('#score-viewport svg path[data-ped-notches]').length >= 1 && ['A', 'B', 'Dmaj7', 'A7', 'Fl.', 'tr', 'cresc.', 'Fine', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w16_metric_beams": "document.querySelectorAll('#score-viewport svg polygon').length === 10",
    "w16_xstaff_16th": "document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff\"]').length >= 3 && document.querySelectorAll('#score-viewport svg polygon[data-beam-style=\"cross-staff-16\"]').length >= 3",
    "w17_alto_viola": "document.querySelectorAll('#score-viewport svg [data-clef=\"alto\"]').length >= 1",
    "w17_32nd_subdiv": "document.querySelectorAll('#score-viewport svg polygon[data-beam-level=\"32\"]').length >= 4",
    "w17_64th_beams": "document.querySelectorAll('#score-viewport svg polygon[data-beam-level=\"64\"]').length >= 2",
    "w17_double_dot": "document.querySelectorAll('#score-viewport svg circle[data-dot=\"2\"]').length >= 4",
    "w17_breve": "document.querySelectorAll('#score-viewport svg [data-notehead=\"breve\"]').length >= 2 && document.querySelectorAll('#score-viewport svg [data-rest=\"breve\"]').length >= 1",
    "w17_quintuplet": "document.querySelectorAll('#score-viewport svg [data-tuplet-bracket=\"5:4\"]').length >= 2",
    "w18_perc_5line": "document.querySelectorAll('#score-viewport svg [data-clef=\"perc\"]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-notehead=\"tri\"]').length >= 2 && document.querySelectorAll('#score-viewport svg [data-sticking]').length >= 6",
    "w18_perc_1line": "document.querySelectorAll('#score-viewport svg [data-staff=\"perc1\"]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-sticking]').length >= 8",
    "w18_rslash_jazz": "document.querySelectorAll('#score-viewport svg [data-notehead=\"rslash\"]').length >= 9",
    "w18_multipass_volta": "['1.,2.', '3.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w19_chord_grids": "document.querySelectorAll('#score-viewport svg [data-chord-grid]').length === 4",
    "w19_harp_pedals": "document.querySelectorAll('#score-viewport svg [data-harp-diagram]').length === 2 && document.querySelectorAll('#score-viewport svg [data-articulation=\"lv\"]').length >= 1",
    "w19_piano_pedals": "['una corda', 'tre corde', 'Sost. Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w19_158_capstone": "document.querySelectorAll('#score-viewport svg [data-chord-grid]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-harp-diagram]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-tuplet-bracket=\"5:4\"]').length >= 1 && document.querySelectorAll('#score-viewport svg circle[data-dot=\"2\"]').length >= 1 && document.querySelectorAll('#score-viewport svg polygon[data-beam-level=\"32\"]').length >= 1",
    "w20_string_quartet": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-part-name]').length === 4 && document.querySelectorAll('#score-viewport svg [data-clef=\"alto\"]').length >= 1",
    "w20_satb_choral": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && ['Sop.', 'Alto', 'Ten.', 'Bass', 'Lux'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w20_string_trio": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-part-name]').length === 3",
    "w20_orch_perc": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-staff=\"perc1\"]').length >= 1",
    "w20_quartet_rep": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && ['1.', '2.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl))",
    "w20_166_capstone": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-part-name]').length === 4 && document.querySelectorAll('#score-viewport svg [data-tuplet-bracket=\"5:4\"]').length >= 1 && document.querySelectorAll('#score-viewport svg polygon[data-beam-level=\"32\"]').length >= 1",
    "w23_piano_trio": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-part-name]').length === 3",
    "w23_quartet_sub": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-sub-bracket]').length >= 1",
    "w23_4voice_fugue": "document.querySelectorAll('#score-viewport svg [data-names]').length >= 22",
    "w23_piccolo_8va": "document.querySelectorAll('#score-viewport svg [data-clef=\"treble8va\"]').length >= 1",
    "w23_contrabass_8vb": "document.querySelectorAll('#score-viewport svg [data-clef=\"bass8vb\"]').length >= 1",
    "w23_soprano_clef": "document.querySelectorAll('#score-viewport svg [data-clef=\"soprano\"]').length >= 1",
    "w23_15ma_15mb": "document.querySelectorAll('#score-viewport svg [data-ottava=\"15ma\"]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-ottava=\"15mb\"]').length >= 1",
    "w23_wavy_gliss": "document.querySelectorAll('#score-viewport svg path[data-gliss-style=\"wavy\"]').length >= 2",
    "w23_mrep_percent": "document.querySelectorAll('#score-viewport svg [data-measure-repeat=\"1\"]').length === 2",
    "w23_176_capstone": "document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-ottava=\"15ma\"]').length >= 1 && document.querySelectorAll('#score-viewport svg path[data-gliss-style=\"wavy\"]').length >= 1 && document.querySelectorAll('#score-viewport svg [data-measure-repeat=\"1\"]').length >= 1",
    "gould_ultimate_reg": "['2', 'C', 'rit.', 'Ped.'].every(lbl => Array.from(document.querySelectorAll('#score-viewport svg text')).some(t => t.textContent === lbl)) && document.querySelectorAll('#score-viewport svg polygon').length >= 1",
}


def find_chrome() -> str:
    env_bin = os.environ.get("CHROME_BIN")
    if env_bin and shutil.which(env_bin):
        return env_bin
    for candidate in (
        "google-chrome",
        "chromium",
        "chromium-browser",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
    ):
        found = shutil.which(candidate)
        if found:
            return found
    raise FileNotFoundError("No Chrome/Chromium binary found (set CHROME_BIN)")


class CDPClient:
    def __init__(self, ws):
        self.ws = ws
        self._next_id = 1
        self._pending: dict[int, asyncio.Future] = {}
        self.errors: list[str] = []
        self._reader_task = asyncio.create_task(self._reader())

    async def _reader(self):
        try:
            async for raw in self.ws:
                msg = json.loads(raw)
                msg_id = msg.get("id")
                if msg_id is not None and msg_id in self._pending:
                    fut = self._pending.pop(msg_id)
                    if not fut.done():
                        if "error" in msg:
                            fut.set_exception(RuntimeError(f"CDP error: {msg['error']}"))
                        else:
                            fut.set_result(msg.get("result", {}))
                    continue

                method = msg.get("method")
                params = msg.get("params", {})
                if method == "Runtime.exceptionThrown":
                    details = params.get("exceptionDetails", {})
                    text = details.get("text") or ""
                    exc = details.get("exception", {}).get("description") or ""
                    self.errors.append(f"JS exception: {text} {exc}".strip())
                elif method == "Log.entryAdded":
                    entry = params.get("entry", {})
                    if entry.get("level") == "error":
                        self.errors.append(f"Console error: {entry.get('text', '')}")
        except websockets.ConnectionClosed:
            for fut in self._pending.values():
                if not fut.done():
                    fut.set_exception(RuntimeError("CDP WebSocket closed"))
            self._pending.clear()

    async def send(self, method: str, params: dict | None = None, session_id: str | None = None) -> dict:
        msg_id = self._next_id
        self._next_id += 1
        payload: dict = {"id": msg_id, "method": method}
        if params:
            payload["params"] = params
        if session_id:
            payload["sessionId"] = session_id
        fut = asyncio.get_running_loop().create_future()
        self._pending[msg_id] = fut
        await self.ws.send(json.dumps(payload))
        return await fut

    async def close(self):
        self._reader_task.cancel()
        try:
            await self._reader_task
        except asyncio.CancelledError:
            pass


async def wait_for_ready(cdp: CDPClient, sid: str, timeout_s: float = 15.0) -> None:
    loop = asyncio.get_running_loop()
    deadline = loop.time() + timeout_s
    while loop.time() < deadline:
        res = await cdp.send(
            "Runtime.evaluate",
            {
                "expression": "Boolean(window.__urtextAudit && document.querySelectorAll('#score-viewport svg').length > 0)",
                "returnByValue": True,
            },
            session_id=sid,
        )
        if res.get("result", {}).get("value") is True:
            return
        await asyncio.sleep(0.05)
    raise TimeoutError("Timed out waiting for Urtext Studio SVG + __urtextAudit")


async def run_audit(index_path: Path, shots_dir: Path | None, width: int, height: int) -> int:
    chrome_bin = find_chrome()
    user_data_dir = tempfile.mkdtemp(prefix="urtext_cdp_")
    cmd = [
        chrome_bin,
        "--headless=new",
        "--remote-debugging-port=0",
        "--no-sandbox",
        "--disable-dev-shm-usage",
        "--disable-gpu",
        "--allow-file-access-from-files",
        "--disable-web-security",
        "--no-first-run",
        "--no-default-browser-check",
        f"--user-data-dir={user_data_dir}",
        "about:blank",
    ]

    proc = subprocess.Popen(
        cmd,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )

    ws_url = None
    assert proc.stderr is not None
    for line in proc.stderr:
        m = re.search(r"DevTools listening on (ws://\S+)", line)
        if m:
            ws_url = m.group(1)
            break

    if not ws_url:
        proc.terminate()
        shutil.rmtree(user_data_dir, ignore_errors=True)
        raise RuntimeError("Failed to read DevTools WebSocket URL from Chrome stderr")

    try:
        async with websockets.connect(ws_url, max_size=32 * 1024 * 1024, proxy=None) as ws:
            cdp = CDPClient(ws)
            try:
                target = await cdp.send("Target.createTarget", {"url": "about:blank"})
                target_id = target["targetId"]
                attached = await cdp.send(
                    "Target.attachToTarget",
                    {"targetId": target_id, "flatten": True},
                )
                sid = attached["sessionId"]

                await cdp.send("Page.enable", session_id=sid)
                await cdp.send("Runtime.enable", session_id=sid)
                await cdp.send("Log.enable", session_id=sid)
                await cdp.send(
                    "Emulation.setDeviceMetricsOverride",
                    {
                        "width": width,
                        "height": height,
                        "deviceScaleFactor": 1,
                        "mobile": False,
                    },
                    session_id=sid,
                )

                base_url = index_path.resolve().as_uri()
                await cdp.send("Page.navigate", {"url": base_url}, session_id=sid)
                await wait_for_ready(cdp, sid)

                eval_res = await cdp.send(
                    "Runtime.evaluate",
                    {
                        "expression": "window.__urtextAudit.runEngraverAudit()",
                        "returnByValue": True,
                    },
                    session_id=sid,
                )
                report = eval_res.get("result", {}).get("value")
                if not isinstance(report, dict):
                    raise RuntimeError(f"Unexpected audit result: {eval_res}")

                total = report["totalRuns"]
                passed = report["passedRuns"]
                failed = report["failedRuns"]
                print(f"=== PURE CDP CHROME AUDIT: {passed}/{total} passed ({failed} failed) ===")
                for r in report.get("results", []):
                    if not r.get("ok"):
                        diag_str = "; ".join(
                            f"p.{d['page']} [{d['code']}] {d['label']}"
                            for d in r.get("issues", [])
                        )
                        print(f"  FAIL {r['id']} @{r['width']}px tr={r['transpose']} (ov={r['residualOverlaps']}): {diag_str}")

                if shots_dir is not None:
                    shots_dir.mkdir(parents=True, exist_ok=True)
                    for name, query in DEFAULT_SHOTS:
                        target_url = f"{base_url}?{query}"
                        await cdp.send("Page.navigate", {"url": target_url}, session_id=sid)
                        loop = asyncio.get_running_loop()
                        deadline = loop.time() + 15.0
                        while loop.time() < deadline:
                            chk = await cdp.send(
                                "Runtime.evaluate",
                                {
                                    "expression": f"location.search === {json.dumps('?' + query)} && Boolean(window.__urtextAudit && document.querySelectorAll('#score-viewport svg').length > 0)",
                                    "returnByValue": True,
                                },
                                session_id=sid,
                            )
                            if chk.get("result", {}).get("value") is True:
                                break
                            await asyncio.sleep(0.05)
                        await asyncio.sleep(0.15)
                        shot = await cdp.send(
                            "Page.captureScreenshot",
                            {"format": "png"},
                            session_id=sid,
                        )
                        out_path = shots_dir / f"{name}.png"
                        out_path.write_bytes(base64.b64decode(shot["data"]))
                        print(f"Saved {out_path}")
                        if name in STRUCTURAL_CHECKS:
                            s_chk = await cdp.send(
                                "Runtime.evaluate",
                                {"expression": STRUCTURAL_CHECKS[name], "returnByValue": True},
                                session_id=sid,
                            )
                            if s_chk.get("result", {}).get("value") is not True:
                                print(f"  STRUCTURAL FAIL {name}: {s_chk}")
                                failed += 1
                            else:
                                print(f"  STRUCTURAL OK   {name}")

                tr_url = f"{base_url}?scenario=ext_leadsheet_transpose_check&hitboxes=1"
                await cdp.send("Page.navigate", {"url": tr_url}, session_id=sid)
                loop = asyncio.get_running_loop()
                deadline = loop.time() + 10.0
                while loop.time() < deadline:
                    chk = await cdp.send(
                        "Runtime.evaluate",
                        {"expression": "location.search.includes('ext_leadsheet_transpose_check') && document.querySelectorAll('#score-viewport svg text').length > 0", "returnByValue": True},
                        session_id=sid,
                    )
                    if chk.get("result", {}).get("value") is True:
                        break
                    await asyncio.sleep(0.05)
                await cdp.send("Runtime.evaluate", {"expression": "document.getElementById('btn-tr-up').click(); document.getElementById('btn-tr-up').click();", "returnByValue": True}, session_id=sid)
                await asyncio.sleep(0.25)
                tr_chk = await cdp.send(
                    "Runtime.evaluate",
                    {
                        "expression": """(() => {
                          const texts = Array.from(document.querySelectorAll('#score-viewport svg text')).map(t => t.textContent);
                          const want = ['D/F#', 'A7/C#', 'Em7/B', 'Dmaj7'];
                          return { found: want.filter(w => texts.includes(w)), ok: want.every(w => texts.includes(w)) };
                        })()""",
                        "returnByValue": True,
                    },
                    session_id=sid,
                )
                if shots_dir is not None:
                    shot_tr = await cdp.send("Page.captureScreenshot", {"format": "png"}, session_id=sid)
                    (shots_dir / "ext_slash_chords_tr2.png").write_bytes(base64.b64decode(shot_tr["data"]))
                tr_val = tr_chk.get("result", {}).get("value", {})
                if tr_val.get("ok") is True:
                    print(f"  TRANSPOSE OK    ext_slash_chords (+2): {tr_val.get('syms')}")
                else:
                    print(f"  TRANSPOSE FAIL  ext_slash_chords (+2): {tr_val}")
                    failed += 1
                print(f"=== BROWSER ERRORS: {len(cdp.errors)} ===")
                for err in cdp.errors:
                    print(f"  ERR {err}")

                return 0 if (failed == 0 and len(cdp.errors) == 0) else 1
            finally:
                await cdp.close()
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        shutil.rmtree(user_data_dir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Pure CDP headless Chrome audit for Urtext Studio")
    parser.add_argument(
        "--index",
        type=Path,
        default=Path(__file__).resolve().parent / "index.html",
        help="Path to index.html",
    )
    parser.add_argument("--shots", type=Path, default=None, help="Optional directory to save PNG screenshots")
    parser.add_argument("--width", type=int, default=1100, help="Viewport width in px")
    parser.add_argument("--height", type=int, default=1000, help="Viewport height in px")
    args = parser.parse_args()
    return asyncio.run(run_audit(args.index, args.shots, args.width, args.height))


if __name__ == "__main__":
    sys.exit(main())
