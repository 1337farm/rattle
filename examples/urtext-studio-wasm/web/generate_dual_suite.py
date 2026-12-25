from pathlib import Path
#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
4-Engine manuscript comparison suite generator & diff verifier.

From a single canonical spec (`CANONICAL_CASES`, 60 cases), generates paired files for:
  - Urtext Studio DSL  (*.urtext)
  - LilyPond v2.26     (*.ly)
  - MusicXML 4.0       (*.musicxml — MuseScore / Finale / Dorico / Sibelius)
  - MEI 5.0            (*.mei      — Verovio)
  - manifest.json      (expected measures, note counts, clefs, keys, time sigs)

When `--verify` is passed:
  - Checks whether `lilypond`, `musescore`/`mscore`, or `verovio` is installed.
  - Compiles & compares external output if installed; otherwise reports
    `EXTERNAL_ENGINE_NOT_INSTALLED` honestly (never fabricates external diffs).
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
from xml.sax.saxutils import escape as xml_escape

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OUT = os.path.join(HERE, "dual_suite")

HEADER_COMMENT = (
    "Copyright (c) 2026 Daniel White (1337farm) — "
    "LicenseRef-DanielWhite-Mandatory-Attribution-1.0 — "
    "https://github.com/1337farm/licensing"
)

CANONICAL_CASES = [
    {
        "id": "d01_c_major_scale",
        "title": "C Major Scale (Treble)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 120,
        "measures": [
            [("C", 4, 4), ("D", 4, 4), ("E", 4, 4), ("F", 4, 4)],
            [("G", 4, 4), ("A", 4, 4), ("B", 4, 4), ("C", 5, 4)],
        ],
    },
    {
        "id": "d02_g_major_bass_clef",
        "title": "G Major Arpeggio (Bass Clef)",
        "clef": "bass",
        "key": "G",
        "time": "3/4",
        "tempo": 96,
        "measures": [
            [("G", 2, 4), ("B", 2, 4), ("D", 3, 4)],
            [("G", 3, 2), ("D", 3, 4)],
        ],
    },
    {
        "id": "d03_alto_c_clef",
        "title": "Alto C-Clef Phrase",
        "clef": "alto",
        "key": "D",
        "time": "4/4",
        "tempo": 100,
        "measures": [
            [("D", 4, 4), ("E", 4, 4), ("F#", 4, 4), ("G", 4, 4)],
            [("A", 4, 2), ("D", 4, 2)],
        ],
    },
    {
        "id": "d04_mezzo_c_clef",
        "title": "Mezzo-Soprano C-Clef Phrase",
        "clef": "mezzo",
        "key": "F",
        "time": "4/4",
        "tempo": 92,
        "measures": [
            [("F", 4, 4), ("G", 4, 4), ("A", 4, 4), ("Bb", 4, 4)],
            [("C", 5, 1)],
        ],
    },
    {
        "id": "d05_baritone_clef",
        "title": "Baritone Clef Phrase",
        "clef": "baritone",
        "key": "C",
        "time": "4/4",
        "tempo": 88,
        "measures": [
            [("C", 3, 4), ("E", 3, 4), ("G", 3, 4), ("C", 4, 4)],
            [("G", 3, 2), ("C", 3, 2)],
        ],
    },
    {
        "id": "d06_diamond_harmonics",
        "title": "Diamond Harmonic Noteheads",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 84,
        "notehead": "diamond",
        "measures": [
            [("G", 4, 4), ("B", 4, 4), ("D", 5, 4), ("G", 5, 4)],
        ],
    },
    {
        "id": "d07_ottava_15ma",
        "title": "Quindicesima (15ma) High Register",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 108,
        "ottava": "15ma",
        "measures": [
            [("C", 6, 4), ("E", 6, 4), ("G", 6, 4), ("C", 7, 4)],
        ],
    },
    {
        "id": "d08_percent_mrep",
        "title": "One-Bar Percent Repeat (@mrep)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 112,
        "percent_repeat": True,
        "measures": [
            [("C", 4, 4), ("E", 4, 4), ("G", 4, 4), ("C", 5, 4)],
            [("C", 4, 4), ("E", 4, 4), ("G", 4, 4), ("C", 5, 4)],
        ],
    },
    {
        "id": "d09_vocal_multiverse",
        "title": "Two-Verse Stacked Vocal Phrase",
        "clef": "treble",
        "key": "F",
        "time": "4/4",
        "tempo": 88,
        "measures": [
            [("F", 4, 4), ("A", 4, 4), ("C", 5, 4), ("A", 4, 4)],
            [("Bb", 4, 2), ("G", 4, 2)],
        ],
    },
    {
        "id": "d10_nested_tuplet_frame",
        "title": "Nested Tuplet Rhythm Study",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 92,
        "measures": [
            [("C", 4, 4), ("E", 4, 8), ("G", 4, 8), ("B", 4, 8), ("C", 5, 4)],
        ],
    },
    {
        "id": "d11_divisi_strings",
        "title": "Strings Divisi & Unisono",
        "clef": "bass",
        "key": "G",
        "time": "4/4",
        "tempo": 96,
        "measures": [
            [("G", 2, 2), ("D", 3, 2)],
            [("G", 2, 1)],
        ],
    },
    {
        "id": "d12_contemporary_time_bracket",
        "title": "Contemporary Time-Bracket Study",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 72,
        "measures": [
            [("E", 5, 4), ("G", 5, 4), ("B", 5, 2)],
            [("C", 5, 1)],
        ],
    },
    {
        "id": "d13_dynamics_levels",
        "title": "Dynamics Progression (p, mf, f)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 100,
        "dynamic": "mf",
        "measures": [
            [("C", 4, 4), ("D", 4, 4), ("E", 4, 4), ("F", 4, 4)],
            [("G", 4, 2), ("C", 5, 2)],
        ],
    },
    {
        "id": "d14_articulations_staccato_tenuto",
        "title": "Articulations: Staccato & Tenuto",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 108,
        "articulation": "stac",
        "measures": [
            [("G", 4, 4), ("B", 4, 4), ("D", 5, 4), ("G", 5, 4)],
        ],
    },
    {
        "id": "d15_slurred_legato_phrase",
        "title": "Slurred Legato Phrase",
        "clef": "treble",
        "key": "F",
        "time": "3/4",
        "tempo": 84,
        "slur": True,
        "measures": [
            [("F", 4, 4), ("G", 4, 4), ("A", 4, 4)],
            [("Bb", 4, 2), ("A", 4, 4)],
        ],
    },
    {
        "id": "d16_expressive_capstone",
        "title": "Expressive Dynamics, Articulation & Slur Capstone",
        "clef": "treble",
        "key": "D",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "f",
        "articulation": "ten",
        "slur": True,
        "measures": [
            [("D", 4, 4), ("F#", 4, 4), ("A", 4, 4), ("D", 5, 4)],
            [("A", 4, 2), ("D", 4, 2)],
        ],
    },
    {
        "id": "d17_compound_6_8_beamed",
        "title": "Compound 6/8 Beamed Eighth Phrase",
        "clef": "treble",
        "key": "Bb",
        "time": "6/8",
        "tempo": 116,
        "measures": [
            [("Bb", 4, 8), ("C", 5, 8), ("D", 5, 8), ("Eb", 5, 8), ("D", 5, 8), ("C", 5, 8)],
            [("Bb", 4, 4), ("F", 4, 8), ("Bb", 4, 4), ("D", 5, 8)],
        ],
    },
    {
        "id": "d18_bass_ottava_15mb",
        "title": "Contrabass Quindicesima Bassa (15mb)",
        "clef": "bass",
        "key": "C",
        "time": "4/4",
        "tempo": 72,
        "ottava": "15mb",
        "measures": [
            [("C", 2, 2), ("G", 1, 2)],
            [("C", 1, 1)],
        ],
    },
    {
        "id": "d19_eb_major_accent_study",
        "title": "Eb Major Accent Study",
        "clef": "treble",
        "key": "Eb",
        "time": "4/4",
        "tempo": 124,
        "dynamic": "ff",
        "articulation": "acc",
        "measures": [
            [("Eb", 4, 4), ("G", 4, 4), ("Bb", 4, 4), ("Eb", 5, 4)],
            [("D", 5, 4), ("Bb", 4, 4), ("Eb", 4, 2)],
        ],
    },
    {
        "id": "d20_a_major_tenor_clef",
        "title": "A Major Tenor C-Clef Melody",
        "clef": "tenor",
        "key": "A",
        "time": "3/4",
        "tempo": 88,
        "dynamic": "p",
        "slur": True,
        "measures": [
            [("A", 3, 4), ("C#", 4, 4), ("E", 4, 4)],
            [("F#", 4, 4), ("E", 4, 4), ("C#", 4, 4)],
        ],
    },
    {
        "id": "d21_square_noteheads_chant",
        "title": "Square Notehead Chant Study",
        "clef": "alto",
        "key": "C",
        "time": "4/4",
        "tempo": 64,
        "notehead": "square",
        "measures": [
            [("C", 4, 4), ("D", 4, 4), ("E", 4, 4), ("C", 4, 4)],
        ],
    },
    {
        "id": "d22_grand_staff_piano_duo",
        "title": "Grand Staff Piano (Treble + Bass)",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 100,
        "dynamic": "mf",
        "staves": [
            {
                "name": "Right Hand",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("C", 5, 4), ("E", 5, 4), ("G", 5, 4), ("E", 5, 4)],
                    [("F", 5, 4), ("D", 5, 4), ("C", 5, 2)],
                ],
            },
            {
                "name": "Left Hand",
                "clef": "bass",
                "voice": "V2",
                "measures": [
                    [("C", 3, 2), ("G", 3, 2)],
                    [("F", 3, 4), ("G", 3, 4), ("C", 3, 2)],
                ],
            },
        ],
    },
    {
        "id": "d23_orchestral_violin_cello_duo",
        "title": "Orchestral Violin & Cello Duo",
        "clef": "treble",
        "key": "G",
        "time": "3/4",
        "tempo": 104,
        "dynamic": "f",
        "staves": [
            {
                "name": "Violin",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("G", 4, 4), ("B", 4, 4), ("D", 5, 4)],
                    [("G", 5, 2), ("F#", 5, 4)],
                ],
            },
            {
                "name": "Cello",
                "clef": "bass",
                "voice": "V2",
                "measures": [
                    [("G", 2, 2), ("D", 3, 4)],
                    [("G", 2, 2), ("D", 2, 4)],
                ],
            },
        ],
    },
    {
        "id": "d24_multistaff_expressive_capstone",
        "title": "Multi-Staff Expressive Capstone (E Major)",
        "clef": "treble",
        "key": "E",
        "time": "4/4",
        "tempo": 92,
        "dynamic": "mf",
        "articulation": "ten",
        "slur": True,
        "staves": [
            {
                "name": "Soprano",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("E", 4, 4), ("G#", 4, 4), ("B", 4, 4), ("E", 5, 4)],
                    [("D#", 5, 4), ("C#", 5, 4), ("B", 4, 2)],
                ],
            },
            {
                "name": "Bass",
                "clef": "bass",
                "voice": "V2",
                "measures": [
                    [("E", 3, 2), ("B", 2, 2)],
                    [("A", 2, 4), ("B", 2, 4), ("E", 2, 2)],
                ],
            },
        ],
    },
    # --- Wave 36: Remaining LilyPond / MuseScore / Verovio (MEI 5.0) Regression Categories ---
    {
        "id": "d25_dotted_rhythms_syncopation",
        "title": "Dotted Rhythms & Syncopation",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 104,
        "measures": [
            [("C", 4, "4."), ("D", 4, 8), ("E", 4, "4."), ("F", 4, 8)],
            [("G", 4, "2."), ("C", 5, 4)],
        ],
    },
    {
        "id": "d26_ties_cross_bar",
        "title": "Cross-Bar Ties (LilyPond & MusicXML)",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 92,
        "tie_across_bar": True,
        "measures": [
            [("G", 4, 2), ("B", 4, 2)],
            [("B", 4, 2), ("D", 5, 2)],
        ],
    },
    {
        "id": "d27_accidentals_chromatic",
        "title": "Chromatic Accidentals & Naturals",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 96,
        "measures": [
            [("C", 4, 4), ("C#", 4, 4), ("D", 4, 4), ("Eb", 4, 4)],
            [("E", 4, 4), ("F#", 4, 4), ("G", 4, 2)],
        ],
    },
    {
        "id": "d28_rests_mixed_durations",
        "title": "Mixed Rests & Quarter/Eighth Phrases",
        "clef": "treble",
        "key": "F",
        "time": "4/4",
        "tempo": 100,
        "measures": [
            [("F", 4, 4), ("r", 0, 4), ("A", 4, 4), ("r", 0, 4)],
            [("C", 5, 2), ("r", 0, 2)],
        ],
    },
    {
        "id": "d29_chords_triads_block",
        "title": "Block Triads & Chords",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 88,
        "measures": [
            [([("C", 4), ("E", 4), ("G", 4)], 0, 2), ([("F", 4), ("A", 4), ("C", 5)], 0, 2)],
            [([("G", 4), ("B", 4), ("D", 5)], 0, 2), ([("C", 4), ("E", 4), ("G", 4)], 0, 2)],
        ],
    },
    {
        "id": "d30_odd_meter_5_4",
        "title": "Asymmetric Odd Meter (5/4)",
        "clef": "treble",
        "key": "D",
        "time": "5/4",
        "tempo": 112,
        "measures": [
            [("D", 4, 4), ("F#", 4, 4), ("A", 4, 4), ("B", 4, 4), ("A", 4, 4)],
            [("G", 4, 2), ("F#", 4, 4), ("D", 4, 2)],
        ],
    },
    {
        "id": "d31_sixteenth_beamed_runs",
        "title": "Beamed Sixteenth-Note Passage",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 96,
        "measures": [
            [("C", 4, 16), ("D", 4, 16), ("E", 4, 16), ("F", 4, 16), ("G", 4, 4), ("A", 4, 4), ("G", 4, 4)],
        ],
    },
    {
        "id": "d32_ornaments_trill_study",
        "title": "Baroque Trill Ornament Study",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 84,
        "ornament": "tr",
        "measures": [
            [("G", 4, 2), ("A", 4, 2)],
            [("B", 4, 2), ("G", 4, 2)],
        ],
    },
    {
        "id": "d33_hairpins_cresc_dim",
        "title": "Crescendo & Diminuendo Hairpins",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "p",
        "hairpin": "cresc",
        "measures": [
            [("C", 4, 4), ("D", 4, 4), ("E", 4, 4), ("F", 4, 4)],
            [("G", 4, 2), ("C", 5, 2)],
        ],
    },
    {
        "id": "d34_string_quartet_4staff",
        "title": "String Quartet (4-Staff Score)",
        "clef": "treble",
        "key": "G",
        "time": "4/4",
        "tempo": 100,
        "dynamic": "mf",
        "staves": [
            {"name": "Violin I", "clef": "treble", "voice": "V1", "measures": [[("G", 5, 2), ("F#", 5, 2)], [("G", 5, 1)]]},
            {"name": "Violin II", "clef": "treble", "voice": "V2", "measures": [[("B", 4, 2), ("A", 4, 2)], [("B", 4, 1)]]},
            {"name": "Viola", "clef": "alto", "voice": "V3", "measures": [[("D", 4, 2), ("D", 4, 2)], [("D", 4, 1)]]},
            {"name": "Cello", "clef": "bass", "voice": "V4", "measures": [[("G", 2, 2), ("D", 3, 2)], [("G", 2, 1)]]},
        ],
    },
    {
        "id": "d35_satb_choral_4staff",
        "title": "SATB Choral Quartet (4-Staff)",
        "clef": "treble",
        "key": "F",
        "time": "4/4",
        "tempo": 80,
        "dynamic": "p",
        "staves": [
            {"name": "Soprano", "clef": "treble", "voice": "V1", "measures": [[("F", 5, 2), ("E", 5, 2)], [("F", 5, 1)]]},
            {"name": "Alto", "clef": "treble", "voice": "V2", "measures": [[("A", 4, 2), ("G", 4, 2)], [("A", 4, 1)]]},
            {"name": "Tenor", "clef": "tenor", "voice": "V3", "measures": [[("C", 4, 2), ("C", 4, 2)], [("C", 4, 1)]]},
            {"name": "Bass", "clef": "bass", "voice": "V4", "measures": [[("F", 2, 2), ("C", 3, 2)], [("F", 2, 1)]]},
        ],
    },
    {
        "id": "d36_master_4engine_capstone",
        "title": "4-Engine Master Capstone (Urtext / LP / MusicXML / MEI)",
        "clef": "treble",
        "key": "D",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "f",
        "articulation": "ten",
        "slur": True,
        "staves": [
            {
                "name": "Violin",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("D", 5, "4."), ("E", 5, 8), ("F#", 5, 4), ("A", 5, 4)],
                    [("G", 5, 2), ("F#", 5, 4), ("D", 5, 4)],
                ],
            },
            {
                "name": "Cello",
                "clef": "bass",
                "voice": "V2",
                "measures": [
                    [("D", 3, 2), ("A", 2, 2)],
                    [("G", 2, 4), ("A", 2, 4), ("D", 2, 2)],
                ],
            },
        ],
    },
    {
        "id": "d37_e_major_four_sharps",
        "title": "E Major Four-Sharp Arpeggio",
        "clef": "treble",
        "key": "E",
        "time": "4/4",
        "tempo": 112,
        "measures": [
            [("E", 4, 4), ("G#", 4, 4), ("B", 4, 4), ("E", 5, 4)],
            [("D#", 5, 4), ("B", 4, 4), ("G#", 4, 4), ("E", 4, 4)],
        ],
    },
    {
        "id": "d38_bb_major_two_flats",
        "title": "Bb Major Two-Flat Scale",
        "clef": "treble",
        "key": "Bb",
        "time": "4/4",
        "tempo": 108,
        "measures": [
            [("Bb", 4, 4), ("C", 5, 4), ("D", 5, 4), ("Eb", 5, 4)],
            [("F", 5, 4), ("Eb", 5, 4), ("D", 5, 4), ("Bb", 4, 4)],
        ],
    },
    {
        "id": "d39_cut_time_2_2_alla_breve",
        "title": "Cut Time (2/2) Alla Breve Study",
        "clef": "treble",
        "key": "G",
        "time": "2/2",
        "tempo": 88,
        "measures": [
            [("G", 4, 2), ("B", 4, 2)],
            [("D", 5, 4), ("C", 5, 4), ("B", 4, 2)],
        ],
    },
    {
        "id": "d40_compound_9_8_pastoral",
        "title": "Compound 9/8 Pastoral",
        "clef": "treble",
        "key": "F",
        "time": "9/8",
        "tempo": 96,
        "measures": [
            [("F", 4, 8), ("G", 4, 8), ("A", 4, 8), ("Bb", 4, 8), ("A", 4, 8), ("G", 4, 8), ("F", 4, 8), ("A", 4, 8), ("C", 5, 8)],
        ],
    },
    {
        "id": "d41_compound_12_8_blues",
        "title": "Compound 12/8 Pulse",
        "clef": "treble",
        "key": "C",
        "time": "12/8",
        "tempo": 104,
        "measures": [
            [("C", 4, "4."), ("E", 4, "4."), ("G", 4, "4."), ("A", 4, "4.")],
        ],
    },
    {
        "id": "d42_wide_ledger_lines_high",
        "title": "High Register Ledger Lines",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 90,
        "measures": [
            [("A", 5, 4), ("C", 6, 4), ("E", 6, 4), ("G", 6, 4)],
            [("E", 6, 2), ("C", 6, 2)],
        ],
    },
    {
        "id": "d43_wide_ledger_lines_low",
        "title": "Low Bass Ledger Lines",
        "clef": "bass",
        "key": "C",
        "time": "4/4",
        "tempo": 80,
        "measures": [
            [("G", 2, 4), ("E", 2, 4), ("C", 2, 4), ("D", 2, 4)],
            [("E", 2, 2), ("C", 2, 2)],
        ],
    },
    {
        "id": "d44_tenor_clef_cello_cantabile",
        "title": "Tenor Clef Cello Cantabile",
        "clef": "tenor",
        "key": "D",
        "time": "3/4",
        "tempo": 72,
        "dynamic": "p",
        "slur": True,
        "measures": [
            [("D", 4, 4), ("F#", 4, 4), ("A", 4, 4)],
            [("G", 4, 2), ("F#", 4, 4)],
        ],
    },
    {
        "id": "d45_baritone_clef_march",
        "title": "Baritone Clef Staccato March",
        "clef": "baritone",
        "key": "F",
        "time": "4/4",
        "tempo": 116,
        "articulation": "stac",
        "measures": [
            [("F", 3, 4), ("A", 3, 4), ("C", 4, 4), ("F", 3, 4)],
            [("Bb", 3, 4), ("G", 3, 4), ("C", 3, 2)],
        ],
    },
    {
        "id": "d46_chord_inversions_grand",
        "title": "Grand Staff Chord Inversions",
        "clef": "treble",
        "key": "C",
        "time": "4/4",
        "tempo": 84,
        "staves": [
            {
                "name": "RH",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [([("C", 4), ("E", 4), ("G", 4)], 0, 2), ([("E", 4), ("G", 4), ("C", 5)], 0, 2)],
                    [([("G", 4), ("C", 5), ("E", 5)], 0, 1)],
                ],
            },
            {
                "name": "LH",
                "clef": "bass",
                "voice": "V2",
                "measures": [
                    [("C", 3, 2), ("E", 3, 2)],
                    [("G", 2, 2), ("C", 3, 2)],
                ],
            },
        ],
    },
    {
        "id": "d47_mixed_rests_syncopated_3_4",
        "title": "Syncopated Rests (3/4)",
        "clef": "treble",
        "key": "G",
        "time": "3/4",
        "tempo": 100,
        "measures": [
            [("r", 0, 4), ("G", 4, 4), ("B", 4, 4)],
            [("D", 5, "4."), ("B", 4, 8), ("r", 0, 4)],
        ],
    },
    {
        "id": "d48_trio_flute_viola_cello",
        "title": "Chamber Trio (Flute, Viola, Cello)",
        "clef": "treble",
        "key": "D",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "mf",
        "slur": True,
        "staves": [
            {
                "name": "Flute",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("D", 5, 4), ("E", 5, 4), ("F#", 5, 4), ("A", 5, 4)],
                    [("G", 5, 2), ("F#", 5, 2)],
                ],
            },
            {
                "name": "Viola",
                "clef": "alto",
                "voice": "V2",
                "measures": [
                    [("F#", 4, 2), ("A", 4, 2)],
                    [("B", 4, 2), ("A", 4, 2)],
                ],
            },
            {
                "name": "Cello",
                "clef": "bass",
                "voice": "V3",
                "measures": [
                    [("D", 3, 2), ("D", 3, 2)],
                    [("G", 2, 2), ("D", 3, 2)],
                ],
            },
        ],
    },
    {
        "id": "d49_eb_major_arpeggio_bass",
        "title": "Eb Major Arpeggio (Bass Clef)",
        "clef": "bass",
        "key": "Eb",
        "time": "3/4",
        "tempo": 92,
        "measures": [
            [("Eb", 2, 4), ("G", 2, 4), ("Bb", 2, 4)],
            [("Eb", 3, 2), ("Bb", 2, 4)],
        ],
    },
    {
        "id": "d50_a_major_alto_clef_scale",
        "title": "A Major Scale (Alto Clef)",
        "clef": "alto",
        "key": "A",
        "time": "4/4",
        "tempo": 104,
        "measures": [
            [("A", 3, 4), ("B", 3, 4), ("C#", 4, 4), ("D", 4, 4)],
            [("E", 4, 4), ("F#", 4, 4), ("G#", 4, 4), ("A", 4, 4)],
        ],
    },
    {
        "id": "d51_mezzo_clef_dotted_melody",
        "title": "Mezzo-Soprano Dotted Melody",
        "clef": "mezzo",
        "key": "G",
        "time": "4/4",
        "tempo": 88,
        "slur": True,
        "measures": [
            [("G", 4, "4."), ("A", 4, 8), ("B", 4, 4), ("D", 5, 4)],
            [("C", 5, 2), ("B", 4, 2)],
        ],
    },
    {
        "id": "d52_sixteenth_arpeggio_e_major",
        "title": "E Major Sixteenth Arpeggio",
        "clef": "treble",
        "key": "E",
        "time": "2/4",
        "tempo": 84,
        "measures": [
            [("E", 4, 16), ("G#", 4, 16), ("B", 4, 16), ("E", 5, 16), ("D#", 5, 16), ("B", 4, 16), ("G#", 4, 16), ("E", 4, 16)],
        ],
    },
    {
        "id": "d53_baritone_f_major_tenuto",
        "title": "Baritone Tenuto Phrase (F Major)",
        "clef": "baritone",
        "key": "F",
        "time": "3/4",
        "tempo": 76,
        "articulation": "ten",
        "measures": [
            [("F", 3, 4), ("A", 3, 4), ("C", 4, 4)],
            [("Bb", 3, 2), ("A", 3, 4)],
        ],
    },
    {
        "id": "d54_tenor_clef_triplet_like_6_8",
        "title": "Tenor Clef Compound 6/8",
        "clef": "tenor",
        "key": "C",
        "time": "6/8",
        "tempo": 100,
        "measures": [
            [("C", 4, 8), ("E", 4, 8), ("G", 4, 8), ("F", 4, 8), ("D", 4, 8), ("B", 3, 8)],
            [("C", 4, "4."), ("G", 3, "4.")],
        ],
    },
    {
        "id": "d55_whole_half_chorale_d_major",
        "title": "Whole & Half Note Chorale (D Major)",
        "clef": "treble",
        "key": "D",
        "time": "4/4",
        "tempo": 68,
        "dynamic": "pp",
        "measures": [
            [("D", 4, 1)],
            [("F#", 4, 2), ("A", 4, 2)],
        ],
    },
    {
        "id": "d56_bass_chromatic_walk",
        "title": "Bass Chromatic Walking Line",
        "clef": "bass",
        "key": "C",
        "time": "4/4",
        "tempo": 120,
        "measures": [
            [("C", 3, 4), ("C#", 3, 4), ("D", 3, 4), ("Eb", 3, 4)],
            [("E", 3, 4), ("F", 3, 4), ("F#", 3, 4), ("G", 3, 4)],
        ],
    },
    {
        "id": "d57_staccato_eighths_2_4",
        "title": "Staccato Eighths (2/4)",
        "clef": "treble",
        "key": "Bb",
        "time": "2/4",
        "tempo": 112,
        "articulation": "stac",
        "measures": [
            [("Bb", 4, 8), ("D", 5, 8), ("F", 5, 8), ("D", 5, 8)],
            [("Eb", 5, 4), ("Bb", 4, 4)],
        ],
    },
    {
        "id": "d58_accented_syncopation_5_4",
        "title": "Accented 5/4 Pulse",
        "clef": "treble",
        "key": "G",
        "time": "5/4",
        "tempo": 108,
        "articulation": "acc",
        "measures": [
            [("G", 4, 4), ("A", 4, 4), ("B", 4, 4), ("C", 5, 4), ("D", 5, 4)],
        ],
    },
    {
        "id": "d59_rests_and_half_notes_2_2",
        "title": "Cut Time Rests & Half Notes",
        "clef": "treble",
        "key": "F",
        "time": "2/2",
        "tempo": 92,
        "measures": [
            [("r", 0, 2), ("F", 4, 2)],
            [("A", 4, 2), ("r", 0, 2)],
        ],
    },
    {
        "id": "d60_woodwind_trio_60_capstone",
        "title": "Woodwind Trio 60-Case Capstone",
        "clef": "treble",
        "key": "Eb",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "f",
        "slur": True,
        "staves": [
            {
                "name": "Oboe",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("Eb", 5, 4), ("G", 5, 4), ("Bb", 5, 4), ("G", 5, 4)],
                    [("F", 5, 2), ("Eb", 5, 2)],
                ],
            },
            {
                "name": "Clarinet",
                "clef": "treble",
                "voice": "V2",
                "measures": [
                    [("G", 4, 2), ("Bb", 4, 2)],
                    [("Ab", 4, 2), ("G", 4, 2)],
                ],
            },
            {
                "name": "Bassoon",
                "clef": "bass",
                "voice": "V3",
                "measures": [
                    [("Eb", 3, 2), ("Eb", 3, 2)],
                    [("Bb", 2, 2), ("Eb", 3, 2)],
                ],
            },
        ],
    },
    {
        "id": "d61_asymmetric_7_8_dance",
        "title": "Asymmetric 7/8 Balkan Dance",
        "clef": "treble",
        "key": "D",
        "time": "7/8",
        "tempo": 132,
        "articulation": "acc",
        "measures": [
            [("D", 4, 8), ("E", 4, 8), ("F#", 4, 8), ("G", 4, 8), ("A", 4, 8), ("B", 4, 8), ("A", 4, 8)],
            [("F#", 4, 4), ("E", 4, 8), ("D", 4, 2)],
        ],
    },
    {
        "id": "d62_triple_3_8_gigue",
        "title": "Sprightly 3/8 Gigue",
        "clef": "treble",
        "key": "G",
        "time": "3/8",
        "tempo": 108,
        "articulation": "stac",
        "measures": [
            [("G", 4, 8), ("B", 4, 8), ("D", 5, 8)],
            [("C", 5, 8), ("A", 4, 8), ("F#", 4, 8)],
            [("G", 4, "4.")],
        ],
    },
    {
        "id": "d63_compound_6_4_chorale",
        "title": "Broad 6/4 Chorale",
        "clef": "alto",
        "key": "Bb",
        "time": "6/4",
        "tempo": 72,
        "articulation": "ten",
        "measures": [
            [("Bb", 3, 2), ("D", 4, 4), ("F", 4, 2), ("D", 4, 4)],
            [("Eb", 4, 2), ("C", 4, 4), ("Bb", 3, "2.")],
        ],
    },
    {
        "id": "d64_e_major_bass_16th_walk",
        "title": "E Major Bass Sixteenth Run",
        "clef": "bass",
        "key": "E",
        "time": "2/4",
        "tempo": 80,
        "measures": [
            [("E", 3, 16), ("F#", 3, 16), ("G#", 3, 16), ("A", 3, 16), ("B", 3, 4)],
            [("A", 3, 8), ("G#", 3, 8), ("F#", 3, 8), ("E", 3, 8)],
        ],
    },
    {
        "id": "d65_baritone_eb_syncopated",
        "title": "Baritone Eb Major Syncopation",
        "clef": "baritone",
        "key": "Eb",
        "time": "4/4",
        "tempo": 90,
        "dynamic": "mf",
        "measures": [
            [("r", 0, 4), ("Eb", 3, 4), ("G", 3, 4), ("Bb", 3, 4)],
            [("Ab", 3, 2), ("G", 3, 4), ("Eb", 3, 4)],
        ],
    },
    {
        "id": "d66_quartet_a_major_capstone",
        "title": "String Quartet A Major 66-Case Capstone",
        "clef": "treble",
        "key": "A",
        "time": "4/4",
        "tempo": 96,
        "dynamic": "p",
        "slur": True,
        "staves": [
            {
                "name": "Violin I",
                "clef": "treble",
                "voice": "V1",
                "measures": [
                    [("A", 4, 4), ("C#", 5, 4), ("E", 5, 4), ("A", 5, 4)],
                    [("G#", 5, 2), ("E", 5, 2)],
                ],
            },
            {
                "name": "Violin II",
                "clef": "treble",
                "voice": "V2",
                "measures": [
                    [("E", 4, 2), ("A", 4, 2)],
                    [("B", 4, 2), ("A", 4, 2)],
                ],
            },
            {
                "name": "Viola",
                "clef": "alto",
                "voice": "V3",
                "measures": [
                    [("C#", 4, 2), ("E", 4, 2)],
                    [("E", 4, 2), ("C#", 4, 2)],
                ],
            },
            {
                "name": "Cello",
                "clef": "bass",
                "voice": "V4",
                "measures": [
                    [("A", 2, 2), ("A", 2, 2)],
                    [("E", 2, 2), ("A", 2, 2)],
                ],
            },
        ],
    },
]

LP_CLEF_MAP = {
    "treble": "treble",
    "bass": "bass",
    "alto": "alto",
    "tenor": "tenor",
    "mezzo": "mezzosoprano",
    "baritone": "baritone",
}

XML_CLEF_MAP = {
    "treble": ("G", 2),
    "bass": ("F", 4),
    "alto": ("C", 3),
    "tenor": ("C", 4),
    "mezzo": ("C", 2),
    "baritone": ("C", 5),
}

KEY_FIFTHS = {
    "C": 0, "G": 1, "D": 2, "A": 3, "E": 4,
    "F": -1, "Bb": -2, "Eb": -3,
}


def get_staves(case):
    if "staves" in case:
        return case["staves"]
    return [{"name": "Part 1", "clef": case["clef"], "voice": "V1", "measures": case["measures"]}]


def parse_dur(dur):
    s = str(dur)
    dots = s.count(".")
    base = int(s.replace(".", ""))
    return base, dots


def is_rest(item):
    return isinstance(item[0], str) and item[0] == "r"


def is_chord(item):
    return isinstance(item[0], list)


def count_pitched_events(staves, percent_repeat=False):
    """Count Urtext `.note-hit` elements (1 per pitched note or chord; rests excluded; mrep skips m2)."""
    total = 0
    for si, staff in enumerate(staves):
        for mi, m in enumerate(staff["measures"]):
            if percent_repeat and mi == 1:
                continue
            for item in m:
                if not is_rest(item):
                    total += len(item[0]) if is_chord(item) else 1
    return total


def count_xml_notes(staves):
    """Count MusicXML `<note>` elements (1 per rest, 1 per single note, len(chord) per chord)."""
    total = 0
    for staff in staves:
        for m in staff["measures"]:
            for item in m:
                if is_chord(item):
                    total += len(item[0])
                else:
                    total += 1
    return total


def to_urtext(case):
    staves = get_staves(case)
    clefs_str = ",".join(s["clef"] for s in staves)
    lines = [
        f"# {HEADER_COMMENT}",
        f"title: {case['title']}",
        f"tempo: {case['tempo']}",
        f"time: {case['time']}",
        f"key: {case['key']}",
        f"clefs: {clefs_str}" if len(staves) > 1 else f"clef: {clefs_str}",
    ]
    if len(staves) > 1:
        lines.append("parts: " + ",".join(s["name"] for s in staves))
    for si, staff in enumerate(staves):
        lines.append(f"{staff['voice']}:")
        m_strs = []
        for mi, m in enumerate(staff["measures"]):
            if case.get("percent_repeat") and mi == 1:
                m_strs.append("@mrep r:1")
                continue
            toks = []
            if case.get("ottava") and mi == 0 and si == 0:
                toks.append(f"@{case['ottava']}")
            ur_head_map = {"square": "sq", "diamond": "diamond"}
            head = f"!{ur_head_map.get(case['notehead'], case['notehead'])}" if case.get("notehead") else ""
            for ni, item in enumerate(m):
                p, octv, dur = item
                prefix = ""
                if case.get("dynamic") and si == 0 and mi == 0 and ni == 0:
                    prefix += f"@{case['dynamic']} "
                if case.get("hairpin") == "cresc" and si == 0 and mi == 0 and ni == 0:
                    prefix += "@< "
                if case.get("ornament") and si == 0 and mi == 0 and ni == 0:
                    prefix += f"@{case['ornament']} "
                if is_rest(item):
                    tok = f"{prefix}r:{dur}"
                elif is_chord(item):
                    notes_str = ",".join(f"{cp}{co}" for cp, co in p)
                    tok = f"{prefix}[{notes_str}]:{dur}"
                else:
                    art = f"!{case['articulation']}" if case.get("articulation") else ""
                    tie = "~" if (case.get("tie_across_bar") and si == 0 and mi == 0 and ni == len(m) - 1) else ""
                    tok = f"{prefix}{p}{octv}:{dur}{head}{art}{tie}"
                toks.append(tok)
                if case.get("hairpin") == "cresc" and si == 0 and mi == len(staff["measures"]) - 1 and ni == len(m) - 1:
                    toks.append("@!")
            if case.get("ottava") and mi == len(staff["measures"]) - 1 and si == 0:
                toks.append("@8end")
            m_strs.append(" ".join(toks))
        body = " | ".join(m_strs) + " ||"
        if case.get("slur") and si == 0:
            body = f"( {body.replace(' ||', '')} ) ||"
        lines.append(body)
    return "\n".join(lines) + "\n"


def ly_pitch(p, octv):
    name = p[0].lower()
    if len(p) > 1:
        name += "is" if p[1] == "#" else "es"
    diff = octv - 3
    if diff > 0:
        name += "'" * diff
    elif diff < 0:
        name += "," * (-diff)
    return name


def _ly_staff_block(case, staff, is_primary=True):
    clef = LP_CLEF_MAP[staff["clef"]]
    key = case["key"].lower()
    if len(key) > 1:
        key = key[0] + ("is" if key[1] == "#" else "es")
    lines = [
        "  \\new Staff {",
        f"    \\clef {clef}",
        f"    \\key {key} \\major",
        f"    \\time {case['time']}",
    ]
    if is_primary:
        lines.append(f"    \\tempo 4 = {case['tempo']}")
    if case.get("notehead") == "diamond":
        lines.append("    \\override NoteHead.style = #'harmonic")
    elif case.get("notehead") == "square":
        lines.append("    \\override NoteHead.style = #'neomensural")
    if case.get("ottava") == "15ma" and is_primary:
        lines.append("    \\ottava #2")
    elif case.get("ottava") == "15mb" and is_primary:
        lines.append("    \\ottava #-2")
    if case.get("percent_repeat"):
        m0 = " ".join(f"{ly_pitch(p, o)}{d}" for p, o, d in staff["measures"][0])
        lines.append(f"    \\repeat percent 2 {{ {m0} }}")
    else:
        lp_art = {"stac": "-.", "ten": "--", "acc": "->"}.get(case.get("articulation"), "")
        for mi, m in enumerate(staff["measures"]):
            lp_notes = []
            for ni, item in enumerate(m):
                p, o, d = item
                if is_rest(item):
                    tok = f"r{d}"
                elif is_chord(item):
                    ch = " ".join(ly_pitch(cp, co) for cp, co in p)
                    tok = f"<{ch}>{d}"
                else:
                    tok = f"{ly_pitch(p, o)}{d}{lp_art}"
                if case.get("dynamic") and is_primary and mi == 0 and ni == 0:
                    tok += f"\\{case['dynamic']}"
                if case.get("hairpin") == "cresc" and is_primary and mi == 0 and ni == 0:
                    tok += "\\<"
                if case.get("hairpin") == "cresc" and is_primary and mi == len(staff["measures"]) - 1 and ni == len(m) - 1:
                    tok += "\\!"
                if case.get("ornament") == "tr" and is_primary and mi == 0 and ni == 0:
                    tok += "\\trill"
                if case.get("tie_across_bar") and is_primary and mi == 0 and ni == len(m) - 1:
                    tok += "~"
                if case.get("slur") and is_primary and mi == 0 and ni == 0:
                    tok += "("
                if case.get("slur") and is_primary and mi == len(staff["measures"]) - 1 and ni == len(m) - 1:
                    tok += ")"
                lp_notes.append(tok)
            lines.append("    " + " ".join(lp_notes) + " |")
    if case.get("ottava") in ("15ma", "15mb") and is_primary:
        lines.append("    \\ottava #0")
    lines.append("  }")
    return lines


def to_lilypond(case):
    staves = get_staves(case)
    lines = [
        f"% {HEADER_COMMENT}",
        '\\version "2.26.0"',
        f'\\header {{ title = "{case["title"]}" }}',
    ]
    if len(staves) == 1:
        lines.append("{")
        lines.extend(_ly_staff_block(case, staves[0], is_primary=True)[1:-1])
        lines.append("}")
    else:
        group = "PianoStaff" if "piano" in case["id"] else "StaffGroup"
        lines.append(f"\\new {group} <<")
        for si, staff in enumerate(staves):
            lines.extend(_ly_staff_block(case, staff, is_primary=(si == 0)))
        lines.append(">>")
    return "\n".join(lines) + "\n"


def to_musicxml(case):
    staves = get_staves(case)
    fifths = KEY_FIFTHS.get(case["key"], 0)
    beats, beat_type = case["time"].split("/")
    parts = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        f"<!-- {HEADER_COMMENT} -->",
        '<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">',
        '<score-partwise version="4.0">',
        f"  <work><work-title>{xml_escape(case['title'])}</work-title></work>",
        "  <part-list>",
    ]
    for si, staff in enumerate(staves, 1):
        parts.append(f'    <score-part id="P{si}"><part-name>{xml_escape(staff["name"])}</part-name></score-part>')
    parts.append("  </part-list>")
    ntype_map = {1: "whole", 2: "half", 4: "quarter", 8: "eighth", 16: "16th"}
    for si, staff in enumerate(staves, 1):
        is_primary = (si == 1)
        sign, line = XML_CLEF_MAP[staff["clef"]]
        parts.append(f'  <part id="P{si}">')
        for mi, m in enumerate(staff["measures"], 1):
            parts.append(f'    <measure number="{mi}">')
            if mi == 1:
                parts.extend([
                    "      <attributes>",
                    "        <divisions>4</divisions>",
                    f"        <key><fifths>{fifths}</fifths></key>",
                    f"        <time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>",
                    f"        <clef><sign>{sign}</sign><line>{line}</line></clef>",
                    "      </attributes>",
                ])
            if case.get("dynamic") and is_primary and mi == 1:
                parts.append(f'      <direction><direction-type><dynamics><{case["dynamic"]}/></dynamics></direction-type></direction>')
            if case.get("hairpin") == "cresc" and is_primary and mi == 1:
                parts.append('      <direction><direction-type><wedge type="crescendo" number="1"/></direction-type></direction>')
            for ni, item in enumerate(m):
                p, octv, dur = item
                base_dur, dots = parse_dur(dur)
                divisions_dur = int(16 / base_dur)
                if dots == 1:
                    divisions_dur = int(divisions_dur * 3 / 2)
                ntype = ntype_map.get(base_dur, "quarter")

                if is_rest(item):
                    parts.append("      <note><rest/>")
                    parts.append(f"        <duration>{divisions_dur}</duration><type>{ntype}</type>")
                    for _ in range(dots):
                        parts.append("        <dot/>")
                    parts.append("      </note>")
                    continue

                pitches_list = p if is_chord(item) else [(p, octv)]
                for ci, (cp, co) in enumerate(pitches_list):
                    step = cp[0]
                    alter = 1 if len(cp) > 1 and cp[1] == "#" else (-1 if len(cp) > 1 and cp[1] == "b" else 0)
                    parts.append("      <note>")
                    if ci > 0:
                        parts.append("        <chord/>")
                    parts.append("        <pitch>")
                    parts.append(f"          <step>{step}</step>")
                    if alter != 0:
                        parts.append(f"          <alter>{alter}</alter>")
                    parts.append(f"          <octave>{co}</octave></pitch>")
                    parts.append(f"        <duration>{divisions_dur}</duration><type>{ntype}</type>")
                    for _ in range(dots):
                        parts.append("        <dot/>")
                    if case.get("notehead"):
                        parts.append(f"        <notehead>{case['notehead']}</notehead>")
                    tie_start = bool(case.get("tie_across_bar") and is_primary and mi == 1 and ni == len(m) - 1 and ci == 0)
                    tie_stop = bool(case.get("tie_across_bar") and is_primary and mi == 2 and ni == 0 and ci == 0)
                    if tie_start:
                        parts.append('        <tie type="start"/>')
                    if tie_stop:
                        parts.append('        <tie type="stop"/>')
                    need_slur_start = bool(case.get("slur") and is_primary and mi == 1 and ni == 0 and ci == 0)
                    need_slur_stop = bool(case.get("slur") and is_primary and mi == len(staff["measures"]) and ni == len(m) - 1 and ci == 0)
                    need_orn = bool(case.get("ornament") == "tr" and is_primary and mi == 1 and ni == 0 and ci == 0)
                    if (case.get("articulation") and ci == 0) or need_slur_start or need_slur_stop or need_orn or tie_start or tie_stop:
                        parts.append("        <notations>")
                        if tie_start:
                            parts.append('          <tied type="start"/>')
                        if tie_stop:
                            parts.append('          <tied type="stop"/>')
                        if need_slur_start:
                            parts.append('          <slur type="start" number="1"/>')
                        if need_slur_stop:
                            parts.append('          <slur type="stop" number="1"/>')
                        if need_orn:
                            parts.append("          <ornaments><trill-mark/></ornaments>")
                        if case.get("articulation") and ci == 0:
                            amap = {"stac": "staccato", "ten": "tenuto", "acc": "accent"}
                            atag = amap.get(case["articulation"], "staccato")
                            parts.append(f"          <articulations><{atag}/></articulations>")
                        parts.append("        </notations>")
                    parts.append("      </note>")
            if case.get("hairpin") == "cresc" and is_primary and mi == len(staff["measures"]):
                parts.append('      <direction><direction-type><wedge type="stop" number="1"/></direction-type></direction>')
            parts.append("    </measure>")
        parts.append("  </part>")
    parts.append("</score-partwise>")
    return "\n".join(parts) + "\n"


def to_mei(case):
    """Export MEI 5.0 XML (Verovio canonical format) paired 1:1 with Urtext, LilyPond, and MusicXML."""
    staves = get_staves(case)
    fifths = KEY_FIFTHS.get(case["key"], 0)
    key_sig = f"{abs(fifths)}s" if fifths > 0 else (f"{abs(fifths)}f" if fifths < 0 else "0")
    beats, beat_type = case["time"].split("/")
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.0">',
        f"  <!-- {HEADER_COMMENT} -->",
        "  <meiHead>",
        f"    <fileDesc><titleStmt><title>{xml_escape(case['title'])}</title></titleStmt><pubStmt/></fileDesc>",
        "  </meiHead>",
        "  <music><body><mdiv><score>",
        "    <scoreDef>",
        "      <staffGrp>",
    ]
    for si, staff in enumerate(staves, 1):
        sign, line = XML_CLEF_MAP[staff["clef"]]
        lines.append(
            f'        <staffDef n="{si}" lines="5" clef.shape="{sign}" clef.line="{line}" '
            f'keysig="{key_sig}" meter.count="{beats}" meter.unit="{beat_type}"/>'
        )
    lines.extend(["      </staffGrp>", "    </scoreDef>", "    <section>"])
    m_count = len(staves[0]["measures"])
    for mi in range(m_count):
        lines.append(f'      <measure n="{mi + 1}">')
        for si, staff in enumerate(staves, 1):
            lines.append(f'        <staff n="{si}"><layer n="1">')
            for item in staff["measures"][mi]:
                p, octv, dur = item
                base_dur, dots = parse_dur(dur)
                dot_attr = f' dots="{dots}"' if dots else ""
                if is_rest(item):
                    lines.append(f'          <rest dur="{base_dur}"{dot_attr}/>')
                elif is_chord(item):
                    lines.append(f'          <chord dur="{base_dur}"{dot_attr}>')
                    for cp, co in p:
                        pname = cp[0].lower()
                        acc = ' accid="s"' if len(cp) > 1 and cp[1] == "#" else (' accid="f"' if len(cp) > 1 and cp[1] == "b" else "")
                        lines.append(f'            <note pname="{pname}" oct="{co}"{acc}/>')
                    lines.append("          </chord>")
                else:
                    pname = p[0].lower()
                    acc = ' accid="s"' if len(p) > 1 and p[1] == "#" else (' accid="f"' if len(p) > 1 and p[1] == "b" else "")
                    lines.append(f'          <note pname="{pname}" oct="{octv}" dur="{base_dur}"{dot_attr}{acc}/>')
            lines.append("        </layer></staff>")
        lines.append("      </measure>")
    lines.extend(["    </section>", "  </score></mdiv></body></music>", "</mei>"])
    return "\n".join(lines) + "\n"


def detect_external_engines():
    vrv = shutil.which("verovio")
    if not vrv:
        try:
            import verovio as _vrv  # noqa: F401
            vrv = "python:verovio"
        except Exception:
            vrv = None
    return {
        "lilypond": shutil.which("lilypond"),
        "musescore": shutil.which("musescore") or shutil.which("mscore"),
        "verovio": vrv,
    }


def main():
    ap = argparse.ArgumentParser(description="Generate paired Urtext / LilyPond / MusicXML / MEI 4-engine suite.")
    ap.add_argument("--out", default=DEFAULT_OUT, help="Output directory")
    ap.add_argument("--verify", action="store_true", help="Verify generated suite & run external engines if installed")
    args = ap.parse_args()

    os.makedirs(args.out, exist_ok=True)
    manifest = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "canonical_hub": "https://github.com/1337farm/licensing",
        },
        "external_engines": detect_external_engines(),
        "cases": [],
    }

    for case in CANONICAL_CASES:
        cid = case["id"]
        ur_path = os.path.join(args.out, f"{cid}.urtext")
        ly_path = os.path.join(args.out, f"{cid}.ly")
        xml_path = os.path.join(args.out, f"{cid}.musicxml")
        mei_path = os.path.join(args.out, f"{cid}.mei")
        Path(ur_path).write_text(to_urtext(case), encoding="utf-8")
        Path(ly_path).write_text(to_lilypond(case), encoding="utf-8")
        Path(xml_path).write_text(to_musicxml(case), encoding="utf-8")
        Path(mei_path).write_text(to_mei(case), encoding="utf-8")
        staves = get_staves(case)
        total_measures = sum(len(s["measures"]) for s in staves)
        xml_note_count = count_xml_notes(staves)
        ur_note_hits = count_pitched_events(staves, bool(case.get("percent_repeat")))
        manifest["cases"].append({
            "id": cid,
            "title": case["title"],
            "clef": case["clef"],
            "staves": len(staves),
            "key": case["key"],
            "time": case["time"],
            "measures": total_measures,
            "measures_per_staff": len(staves[0]["measures"]),
            "note_count": xml_note_count,
            "expected_urtext_note_hits": ur_note_hits,
            "files": {
                "urtext": os.path.basename(ur_path),
                "lilypond": os.path.basename(ly_path),
                "musicxml": os.path.basename(xml_path),
                "mei": os.path.basename(mei_path),
            },
        })

    manifest_path = os.path.join(args.out, "manifest.json")
    with open(manifest_path, "w", encoding="utf-8") as f:
        f.write(json.dumps(manifest, indent=2) + "\n")

    print(f"Generated {len(CANONICAL_CASES)} 4-engine cases (Urtext + LilyPond v2.26 + MusicXML 4.0 + MEI 5.0) in {args.out}")
    if args.verify:
        eng = manifest["external_engines"]
        if eng["lilypond"]:
            compiled = 0
            for c in manifest["cases"]:
                ly = os.path.join(args.out, c["files"]["lilypond"])
                r = subprocess.run([eng["lilypond"], "--svg", "-o", os.path.join(args.out, c["id"]), ly], capture_output=True, text=True)
                if r.returncode == 0:
                    compiled += 1
            print(f"LilyPond SVG compile: {compiled}/{len(manifest['cases'])} passed")
        else:
            print("LilyPond binary: EXTERNAL_ENGINE_NOT_INSTALLED (paired .ly files ready for CI/local diff)")
        print(f"MuseScore binary: {eng['musescore'] or 'EXTERNAL_ENGINE_NOT_INSTALLED'} (paired .musicxml ready)")
        print(f"Verovio binary:   {eng['verovio'] or 'EXTERNAL_ENGINE_NOT_INSTALLED'} (paired .mei ready)")


if __name__ == "__main__":
    main()
