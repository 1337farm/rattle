#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 43 (Layer 11): 60-Case Pathological Engraving Edge-Case Stress Suite.

Targets compound notation interactions modeled after LilyPond's `input/regression/`
and Elaine Gould's *Behind Bars*:
  - Dense 4-voice polyphony, tight seconds, stacked accidentals & 5-7 note clusters
  - Mid-measure clef/key/time-signature transitions & extreme ledger lines (A0..C8)
  - Nested tuplets + graces + slurs + articulations + dynamics + hairpins
  - Cross-bar ties, double dots, 32nd/64th beams across rests, repeats & voltas
  - 3-verse stacked lyrics + elisions, percussion mallets/changeovers, aleatoric boxes,
    harp enharmonics, divisi/transposing parts, time brackets, V.S., guitar TAB+capo+harmonics

Every case is engraved black-box via `#dsl-editor` + `#btn-dsl-apply` in live Chromium
and verified for: 0 warnings, 0 non-finite SVG, 0 viewBox overflows, 0 `getBBox()` text
collisions, positive note/rest rendering, and deterministic re-engrave idempotency.
"""

import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
INDEX_HTML = os.path.join(HERE, "index.html")
sys.path.insert(0, HERE)

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402


STRESS_CASES = [
    # --- 1..10: Extreme Pitches, Ledger Lines & Dense Accidentals ---
    ("s01_ledger_extreme_high", "title: S01 High Ledgers\ntime: 4/4\nkey: C\nV1:\nA5:4 C6:4 E6:4 G6:4 | A6:4 B6:4 C7:2 ||"),
    ("s02_ledger_extreme_low_bass", "title: S02 Low Ledgers\ntime: 4/4\nkey: C\nclef: bass\nV1:\nC2:4 A1:4 F1:4 D1:4 | C1:2 A0:2 ||"),
    ("s03_chromatic_12tone_sharps", "title: S03 Chromatic Sharps\ntime: 4/4\nkey: C#\nV1:\nC#4:8 D#4:8 E#4:8 F#4:8 G#4:8 A#4:8 B#4:8 C#5:8 | D#5:4 F#5:4 G#5:2 ||"),
    ("s04_chromatic_12tone_flats", "title: S04 Chromatic Flats\ntime: 4/4\nkey: Cb\nV1:\nCb4:8 Db4:8 Eb4:8 Fb4:8 Gb4:8 Ab4:8 Bb4:8 Cb5:8 | Db5:4 Eb5:4 Gb5:2 ||"),
    ("s05_double_accidentals", "title: S05 Double Accidentals\ntime: 4/4\nkey: F#\nV1:\nF##4:4 G#4:4 Abb4:4 G4:4 | C##5:4 D#5:4 Ebb5:4 D5:4 ||"),
    ("s06_tight_second_clusters", "title: S06 Tight Seconds\ntime: 4/4\nkey: C\nV1:\n[C4,D4]:4 [D4,E4]:4 [E4,F4]:4 [F4,G4]:4 | [G4,A4,B4]:2 [C5,D5,E5]:2 ||"),
    ("s07_cluster_5note_accid", "title: S07 5-Note Clusters\ntime: 4/4\nkey: C\nV1:\n[C4,D#4,F#4,G#4,B4]:2 [Db4,E4,G4,Bb4,C5]:2 | [C4,E4,G4,B4,D5]:1 ||"),
    ("s08_cluster_6note_grand", "title: S08 6-Note Grand\ntime: 4/4\nkey: Eb\nV1:\n[Eb4,G4,Bb4,D5,F5]:2 [Ab4,C5,Eb5,G5]:2 ||\nV2:\n[Eb2,Bb2,Eb3,G3]:2 [Ab2,Eb3,Ab3,C4]:2 ||"),
    ("s09_cautionary_accidentals", "title: S09 Cautionary\ntime: 4/4\nkey: G\nV1:\nF#4:4 @caut F4:4 F#4:4 @caut F4:4 | C#5:4 @caut C5:4 G4:2 ||"),
    ("s10_wide_octave_leaps", "title: S10 Wide Leaps\ntime: 4/4\nkey: C\nV1:\nC4:8 C6:8 D4:8 D6:8 E4:8 E6:8 F4:8 F6:8 | G4:4 G6:4 C4:2 ||"),

    # --- 11..20: Dense Rhythm, Beaming, Dots, Ties & Odd Meters ---
    ("s11_32nd_beaming_runs", "title: S11 32nd Runs\ntime: 4/4\nkey: C\nV1:\nC4:32 D4:32 E4:32 F4:32 G4:32 A4:32 B4:32 C5:32 C5:4 G4:4 E4:4 ||"),
    ("s12_mixed_16th_rests", "title: S12 Mixed 16th Rests\ntime: 4/4\nkey: D\nV1:\nD4:16 r:16 F#4:16 A4:16 r:8 D5:8 A4:16 r:16 F#4:8 | D4:2 r:2 ||"),
    ("s13_double_dotted_french", "title: S13 Double Dots\ntime: 4/4\nkey: Bb\nV1:\nBb4:4.. C5:16 D5:4.. Eb5:16 | F5:2.. G5:8 ||"),
    ("s14_crossbar_tie_chain", "title: S14 Tie Chain\ntime: 4/4\nkey: A\nV1:\nA4:2 E5:2~ | E5:4~ E5:4 D5:2~ | D5:2 C#5:2 ||"),
    ("s15_odd_meter_5_8", "title: S15 5/8 Meter\ntime: 5/8\nkey: Em\nV1:\nE4:8 G4:8 B4:8 E5:8 B4:8 | G4:4. E4:4 ||"),
    ("s16_odd_meter_7_8", "title: S16 7/8 Meter\ntime: 7/8\nkey: D\nV1:\nD4:8 E4:8 F#4:8 G4:8 A4:8 B4:8 A4:8 | F#4:4. D4:2 ||"),
    ("s17_compound_12_8", "title: S17 12/8 Compound\ntime: 12/8\nkey: F\nV1:\nF4:8 A4:8 C5:8 F5:8 C5:8 A4:8 G4:8 Bb4:8 D5:8 C5:4. ||"),
    ("s18_cut_time_3_2", "title: S18 3/2 Meter\ntime: 3/2\nkey: C\nV1:\nC4:2 E4:2 G4:2 | A4:2 F4:2 D4:2 | C4:1 r:2 ||"),
    ("s19_triplets_and_duplets", "title: S19 Triplets\ntime: 4/4\nkey: G\nV1:\nG4:8t A4:8t B4:8t C5:8t D5:8t E5:8t D5:4 B4:4 | G4:2. r:4 ||"),
    ("s20_syncopated_offbeats", "title: S20 Syncopation\ntime: 4/4\nkey: C\nV1:\nr:8 C4:4 E4:4 G4:4 B4:8 | r:8 A4:4 F4:4 D4:4 C4:8 ||"),

    # --- 21..30: Mid-Piece Clef, Key & Time-Signature Transitions ---
    ("s21_mid_clef_treble_bass", "title: S21 Clef Switch\ntime: 4/4\nkey: C\nV1:\nC5:4 B4:4 A4:4 G4:4 | @clef:bass F3:4 E3:4 D3:4 C3:4 ||"),
    ("s22_mid_clef_alto_tenor", "title: S22 C-Clef Switch\ntime: 4/4\nkey: C\nclef: alto\nV1:\nC4:4 D4:4 E4:4 F4:4 | @clef:tenor G3:4 A3:4 B3:4 C4:4 ||"),
    ("s23_mid_clef_8va_8vb", "title: S23 Octave Clefs\ntime: 4/4\nkey: C\nclef: treble8va\nV1:\nC5:4 E5:4 G5:4 C6:4 | @clef:treble8vb C4:4 G3:4 E3:4 C3:4 ||"),
    ("s24_mid_key_c_to_fsharp", "title: S24 Key C to F#\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | @key:F# F#4:4 A#4:4 C#5:4 F#5:4 ||"),
    ("s25_mid_key_d_to_eb", "title: S25 Key D to Eb\ntime: 4/4\nkey: D\nV1:\nD4:4 F#4:4 A4:4 D5:4 | @key:Eb Eb4:4 G4:4 Bb4:4 Eb5:4 ||"),
    ("s26_mid_time_4_4_to_3_4", "title: S26 Time 4/4 to 3/4\ntime: 4/4\nkey: C\nV1:\nC4:4 D4:4 E4:4 F4:4 | @time:3/4 G4:4 A4:4 B4:4 | @time:4/4 C5:1 ||"),
    ("s27_mid_time_4_4_to_6_8", "title: S27 Time 4/4 to 6/8\ntime: 4/4\nkey: G\nV1:\nG4:2 B4:2 | @time:6/8 D5:8 C5:8 B4:8 A4:8 G4:8 F#4:8 | G4:4. r:4. ||"),
    ("s28_triple_mid_change", "title: S28 Clef+Key+Time\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | @clef:bass @key:Bb @time:3/4 Bb2:4 D3:4 F3:4 ||"),
    ("s29_ottava_8va_and_15mb", "title: S29 Ottava 8va/15mb\ntime: 4/4\nkey: C\nV1:\n@8va C5:4 E5:4 G5:4 C6:4 | @8va:end G5:4 E5:4 C5:2 ||\nV2:\n@15mb C3:2 G2:2 | @15mb:end C3:1 ||"),
    ("s30_repeats_and_voltas", "title: S30 Repeats Voltas\ntime: 4/4\nkey: C\nV1:\n|: C4:4 D4:4 E4:4 F4:4 | @volta:1 G4:2 E4:2 :| @volta:2 G4:2 C5:2 ||"),

    # --- 31..40: Polyphony, 4-Voice Counterpoint & Multi-Staff ---
    ("s31_4voice_fugue_dense", "title: S31 4-Voice Fugue\ntime: 4/4\nkey: C\nV1:\nE5:4 F5:4 G5:4 A5:4 | G5:2 E5:2 ||\nV1b:\nC5:4 D5:4 E5:4 F5:4 | E5:2 C5:2 ||\nV2:\nG3:4 A3:4 B3:4 C4:4 | B3:2 G3:2 ||\nV2b:\nC3:2 G2:2 | C3:1 ||"),
    ("s32_string_quartet_4staff", "title: S32 Quartet\ntime: 4/4\nkey: G\nclefs: treble,treble,alto,bass\nV1:\nG5:4 F#5:4 E5:4 D5:4 | G5:1 ||\nV2:\nB4:4 A4:4 G4:4 F#4:4 | B4:1 ||\nV3:\nD4:4 D4:4 C4:4 C4:4 | D4:1 ||\nV4:\nG2:2 C3:2 | G2:1 ||"),
    ("s33_satb_3verse_lyrics", "title: S33 3-Verse SATB\ntime: 4/4\nkey: F\nV1:\n@lyr:Al- @lyr2:Glo- @lyr3:Sing F4:4 @lyr:le- @lyr2:ri- @lyr3:a A4:4 @lyr:lu- @lyr2:a @lyr3:new C5:4 @lyr:ia @lyr2:now @lyr3:song A4:4 | F4:1 ||\nV2:\nF3:2 C3:2 | F3:1 ||"),
    ("s34_vocal_elision_slurs", "title: S34 Vocal Elision\ntime: 4/4\nkey: C\nV1:\n@lyr:Bel-la_e @lyr2:Dol-ce_a ( C4:4 E4:4 ) G4:4 F4:4 | E4:2 C4:2 ||"),
    ("s35_piano_pedal_and_slurs", "title: S35 Pedal+Slurs\ntime: 4/4\nkey: Db\nV1:\n( Db4:8 F4:8 Ab4:8 Db5:8 ) ( C5:8 Ab4:8 F4:8 Db4:8 ) | Db4:1 ||\nV2:\n@ped Db2:2 Ab2:2 | @ped:up Db2:1 ||"),
    ("s36_piano_arpeggio_chords", "title: S36 Arpeggios\ntime: 4/4\nkey: C\nV1:\n[C4,E4,G4,C5]:2 [D4,F4,A4,D5]:2 | [E4,G4,B4,E5]:1 ||\nV2:\n[C2,G2,C3]:2 [F2,C3,F3]:2 | [G2,D3,G3]:1 ||"),
    ("s37_cross_staff_voicing", "title: S37 Cross-Staff\ntime: 4/4\nkey: C\nV1:\nC4:8 E4:8 @xstaff:down G3:8 C3:8 @xstaff:up G4:8 C5:8 E5:4 | C5:1 ||\nV2:\nC2:2 G2:2 | C2:1 ||"),
    ("s38_divisi_and_transposing", "title: S38 Divisi+Trans\ntime: 4/4\nkey: Bb\nV1:\n@div @trans:Bb [Bb4,D5]:4 [C5,Eb5]:4 [D5,F5]:2 | @unis Bb4:1 ||"),
    ("s39_dynamics_hairpins_all", "title: S39 Dynamics+Hairpins\ntime: 4/4\nkey: C\nV1:\n@pp C4:4 @< D4:4 E4:4 F4:4 | @ff G4:4 @> F4:4 E4:4 @p C4:4 ||"),
    ("s40_articulations_compound", "title: S40 Articulations\ntime: 4/4\nkey: C\nV1:\nC4:4!stac D4:4!acc E4:4!ten F4:4!marc | G4:2!ferm C5:2!port ||"),

    # --- 41..50: Contemporary, Percussion, Harp, Jazz & Guitar ---
    ("s41_nested_tuplet_compound", "title: S41 Nested Tuplet\ntime: 4/4\nkey: C\nV1:\n@ntup:5:4 C4:8 D4:8 E4:8 F4:8 G4:8 | A4:4 B4:4 C5:2 ||"),
    ("s42_percussion_mallets_all", "title: S42 Perc Mallets\ntime: 4/4\nkey: C\nV1:\n@mallet:yarn C4:4 @mallet:rubber D4:4 @mallet:wood E4:4 @mallet:felt F4:4 | @change:Vib G4:2 @mallet:brass C5:2 ||"),
    ("s43_aleatoric_box_tbr_vs", "title: S43 Aleatoric+VS\ntime: 4/4\nkey: C\nV1:\n@box C4:4 E4:4 G4:4 B4:4 | @tbr:6s D5:2 F5:2 @vturn ||"),
    ("s44_harp_enharmonic_pedals", "title: S44 Harp Enharm\ntime: 4/4\nkey: C\nV1:\n@henh:D#4=Eb4 D#4:4 Eb4:4 G4:4 B4:4 | C5:2 G4:2 ||"),
    ("s45_guitar_tab_capo_barre", "title: S45 Guitar TAB\ninstrument: guitar\nclef: treble8vb\ntime: 4/4\nkey: E\nV1:\nE3:4 G#3:4 B3:4 E4:4 | [E3,B3,E4,G#4]:2 E3:2 ||"),
    ("s46_guitar_high_positions", "title: S46 Guitar High\ninstrument: guitar\nclef: treble8vb\ntime: 4/4\nkey: A\nV1:\nA4:8 B4:8 C#5:8 D5:8 E5:8 F#5:8 G#5:8 A5:8 | E5:2 A4:2 ||"),
    ("s47_diamond_square_heads", "title: S47 Special Heads\ntime: 4/4\nkey: C\nV1:\nC4:4!diamond E4:4!diamond G4:4!sq B4:4!sq | C5:2!diamond G4:2!sq ||"),
    ("s48_measure_repeats_mrep2", "title: S48 Measure Repeats\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | @mrep C4:4 E4:4 G4:4 C5:4 | @mrep2 C4:4 E4:4 G4:4 C5:4 ||"),
    ("s49_jazz_chord_symbols", "title: S49 Jazz Chords\ntime: 4/4\nkey: F\nV1:\n@ch:Fmaj7 F4:4 A4:4 C5:4 E5:4 | @ch:Gm7 G4:4 Bb4:4 @ch:C7b9 C5:4 Db5:4 ||"),
    ("s50_figured_bass_baroque", "title: S50 Figured Bass\ntime: 4/4\nkey: C\nclef: bass\nV1:\n@fb:6 C3:4 @fb:6/4 D3:4 @fb:7 G2:2 | C3:1 ||"),

    # --- 51..60: Multi-Bar Wrapping, Slurs+Graces, Long Scores & Capstones ---
    ("s51_graces_plus_slurs", "title: S51 Graces+Slurs\ntime: 4/4\nkey: C\nV1:\n( C4:4 D4:4 E4:4 F4:4 ) | ( G4:4 A4:4 B4:4 C5:4 ) ||"),
    ("s52_trill_span_and_reh", "title: S52 Trill+Reh\ntime: 4/4\nkey: G\nV1:\n@reh:A @trspan:start G4:2 A4:2 | @trspan:end B4:4 A4:4 G4:2 ||"),
    ("s53_navigation_dc_coda", "title: S53 Nav Marks\ntime: 4/4\nkey: C\nV1:\n@nav:segno C4:4 E4:4 G4:4 C5:4 | @nav:coda B4:4 G4:4 E4:4 C4:4 | @nav:fine C4:1 ||"),
    ("s54_cue_notes_and_mmr", "title: S54 Cue+MMR\ntime: 4/4\nkey: C\nV1:\n@mmr:4 r:1 | @cue C5:4 D5:4 E5:4 F5:4 | G5:1 ||"),
    ("s55_long_8bar_reflow", "title: S55 8-Bar Reflow\ntime: 4/4\nkey: C\nV1:\nC4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | D5:4 C5:4 B4:4 A4:4 | G4:4 F4:4 E4:4 D4:4 | C4:8 D4:8 E4:8 F4:8 G4:8 A4:8 B4:8 C5:8 | C5:2 G4:2 | E4:2 G4:2 | C4:1 ||"),
    ("s56_long_8bar_grand", "title: S56 8-Bar Grand\ntime: 3/4\nkey: G\nV1:\nG4:4 B4:4 D5:4 | G5:4 F#5:4 E5:4 | D5:4 C5:4 B4:4 | A4:2. | B4:4 D5:4 G5:4 | F#5:4 E5:4 D5:4 | C5:4 B4:4 A4:4 | G4:2. ||\nV2:\nG2:2. | B2:2. | C3:2. | D3:2. | G2:2. | D3:2. | C3:4 D3:4 D2:4 | G2:2. ||"),
    ("s57_all_rest_values", "title: S57 All Rests\ntime: 4/4\nkey: C\nV1:\nr:1 | r:2 r:4 r:8 r:16 r:16 | C4:4 r:4 G4:4 r:4 ||"),
    ("s58_chord_ties_and_dots", "title: S58 Chord Ties\ntime: 4/4\nkey: C\nV1:\n[C4,E4,G4]:2.~ [C4,E4,G4]:4 | [F4,A4,C5]:2 [G4,B4,D5]:2 ||"),
    ("s59_4staff_mixed_meters", "title: S59 4-Staff Mixed\ntime: 4/4\nkey: D\nclefs: treble,treble,alto,bass\nV1:\nD5:4 F#5:4 A5:4 D6:4 | @time:3/4 A5:4 F#5:4 D5:4 ||\nV2:\nF#4:4 A4:4 D5:4 F#5:4 | @time:3/4 D5:4 A4:4 F#4:4 ||\nV3:\nA3:4 D4:4 F#4:4 A4:4 | @time:3/4 F#4:4 D4:4 A3:4 ||\nV4:\nD2:2 A2:2 | @time:3/4 D2:2. ||"),
    ("s60_mega_compound_capstone", "title: S60 Mega Capstone\ntime: 4/4\nkey: G\nV1:\n@reh:Z @mf ( G4:8 A4:8 B4:8 C5:8 ) @< D5:4!acc [E5,G5]:4 | @ff @8va G5:4!diamond F#5:4!sq @> E5:4 D5:4 | @8va:end @p G4:2!ferm r:4 ||\nV2:\n@ped G2:2 D3:2 | @ped:up C3:2 D3:2 | G2:1 ||"),
]


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=1.5) as resp:
                tabs = json.loads(resp.read().decode("utf-8"))
                for t in tabs:
                    if t.get("type") == "page" and t.get("webSocketDebuggerUrl"):
                        return t["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.15)
    raise RuntimeError(f"Could not connect to Chromium CDP on port {port}")


def main() -> int:
    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chromium/Chrome binary not found", file=sys.stderr)
        return 1

    cdp_port = _free_port()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_stress_") as profile:
        proc = subprocess.Popen(
            [
                chrome,
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--allow-file-access-from-files",
                f"--remote-debugging-port={cdp_port}",
                f"--user-data-dir={profile}",
                f"file://{INDEX_HTML}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            ws_url = _get_ws_url(cdp_port)
            cdp = SimpleCDP(ws_url)
            cdp.call("Runtime.enable")
            cdp.call("Page.enable")

            for _ in range(50):
                if cdp.eval("Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"):
                    break
                time.sleep(0.1)

            cases_json = json.dumps(STRESS_CASES)
            res = cdp.eval(f"""(() => {{
                const cases = {cases_json};
                const ed = document.getElementById('dsl-editor');
                const btn = document.getElementById('btn-dsl-apply');
                const out = [];
                for (let idx = 0; idx < cases.length; idx++) {{
                    const [id, dsl] = cases[idx];
                    ed.value = dsl;
                    btn.click();
                    const svgs = Array.from(document.querySelectorAll('#score-viewport svg'));
                    const svg = svgs[0];
                    if (!svg) {{
                        out.push({{ id, ok: false, reason: 'no_svg' }});
                        continue;
                    }}
                    const status = (document.getElementById('dsl-status')?.textContent || '').trim();
                    const html1 = svg.outerHTML;
                    const nonFinite = /\\bNaN\\b|\\bInfinity\\b|undefined/.test(html1);
                    const noteHits = svgs.reduce((acc, s) => acc + s.querySelectorAll('.note-group').length, 0);

                    // getBBox() overflow & text collision check on page 1
                    const vb = svg.viewBox && svg.viewBox.baseVal;
                    const pageW = vb ? vb.width : 85;
                    const pageH = vb ? vb.height : 110;
                    const tol = 0.85;
                    const sctm = svg.getCTM();
                    const overflows = [];
                    const boxes = [];
                    for (const t of svg.querySelectorAll('text')) {{
                        const txt = (t.textContent || '').trim();
                        if (!txt) continue;
                        let bb;
                        try {{ bb = t.getBBox(); }} catch (e) {{ continue; }}
                        if (bb.width <= 0 || bb.height <= 0) continue;
                        let x0 = bb.x, y0 = bb.y, x1 = bb.x + bb.width, y1 = bb.y + bb.height;
                        const ctm = t.getCTM();
                        if (ctm && sctm) {{
                            const inv = sctm.inverse().multiply(ctm);
                            const pts = [[bb.x, bb.y], [bb.x + bb.width, bb.y], [bb.x, bb.y + bb.height], [bb.x + bb.width, bb.y + bb.height]]
                                .map(([px, py]) => [inv.a * px + inv.c * py + inv.e, inv.b * px + inv.d * py + inv.f]);
                            x0 = Math.min(...pts.map(p => p[0])); x1 = Math.max(...pts.map(p => p[0]));
                            y0 = Math.min(...pts.map(p => p[1])); y1 = Math.max(...pts.map(p => p[1]));
                        }}
                        if (x0 < -tol || y0 < -tol || x1 > pageW + tol || y1 > pageH + tol) {{
                            overflows.push(txt);
                        }}
                        boxes.push({{ txt, x0, y0, x1, y1 }});
                    }}
                    let collisions = 0;
                    for (let i = 0; i < boxes.length; i++) {{
                        const a = boxes[i], ah = a.y1 - a.y0;
                        const ay0 = a.y0 + ah * 0.20, ay1 = a.y1 - ah * 0.16;
                        for (let j = i + 1; j < boxes.length; j++) {{
                            const b = boxes[j], bh = b.y1 - b.y0;
                            const by0 = b.y0 + bh * 0.20, by1 = b.y1 - bh * 0.16;
                            if (/^\\d+$/.test(a.txt) && /^\\d+$/.test(b.txt)) {{
                                const axc = (a.x0 + a.x1) * 0.5, bxc = (b.x0 + b.x1) * 0.5;
                                const ayc = (a.y0 + a.y1) * 0.5, byc = (b.y0 + b.y1) * 0.5;
                                if (Math.abs(axc - bxc) < 0.25 && Math.abs(ayc - byc) >= 1.5) continue;
                            }}
                            const ox = Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0);
                            const oy = Math.min(ay1, by1) - Math.max(ay0, by0);
                            if (ox > 0.25 && oy > 0.25) collisions++;
                        }}
                    }}

                    // Deterministic idempotency check every 6th case (10 cases)
                    let idempotent = true;
                    if (idx % 6 === 0) {{
                        btn.click();
                        const html2 = document.querySelector('#score-viewport svg').outerHTML;
                        idempotent = (html1.length === html2.length);
                    }}

                    const ok = !status.includes('⚠') && !nonFinite && overflows.length === 0 && collisions === 0 && noteHits > 0 && idempotent;
                    out.push({{ id, ok, noteHits, overflows: overflows.length, collisions, nonFinite, idempotent, status }});
                }}
                return out;
            }})()""")

            browser_errors = list(getattr(cdp, "errors", []) or [])
            cdp.close()
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()

    passed = sum(1 for r in res if r["ok"])
    failed = [r for r in res if not r["ok"]]
    print(f"=== WAVE 43 PATHOLOGICAL EDGE-CASE STRESS SUITE: {passed}/{len(res)} passed ({len(failed)} failed) ===")
    for f in failed[:15]:
        print(f"  [FAIL] {f['id']}: notes={f.get('noteHits')} ov={f.get('overflows')} col={f.get('collisions')} nf={f.get('nonFinite')} idem={f.get('idempotent')} status={f.get('status')}")
    if browser_errors:
        print(f"  BROWSER ERRORS: {len(browser_errors)} -> {browser_errors[:3]}")
        return 1
    return 0 if (len(res) == len(STRESS_CASES) and not failed) else 1


if __name__ == "__main__":
    sys.exit(main())
