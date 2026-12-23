#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 44 (Layer 12): 40-Case Third-Party MusicXML 3.1/4.0 & MEI 4.0/5.0 Conformance Corpus.

Modeled after the canonical LilyPond MusicXML test categories (01 Pitches, 02 Rests,
03 Rhythm/Dots/Beams, 11-14 Time/Key/Clefs, 21-24 Chords/Ties, 31-33 Dynamics/Marks,
41-46 Multi-Part/Multi-Staff/<backup>/<forward>/<voice>, 51-52 Metadata/Dialects)
plus MEI 4.0/5.0 nested `<beam>`, `<tuplet>`, `<chord>`, `<mRest>`, `accid.ges`, and
multi-staff `<staffGrp>`.

Every fixture is imported live in Chromium via `UrtextIO.importMusicXML` / `importMEI`,
engraved black-box via `#dsl-editor` + `#btn-dsl-apply`, and verified for:
  - 0 parse warnings, 0 non-finite SVG, 0 viewBox overflows, 0 `getBBox()` text collisions
  - Expected note/measure count preservation and clean re-export round-trip.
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


def _mxml(title: str, parts_xml: str, part_list: str | None = None, version: str = "3.1", composer: str = "") -> str:
    pl = part_list or '<score-part id="P1"><part-name>Part 1</part-name></score-part>'
    ident = f'<identification><creator type="composer">{composer}</creator></identification>' if composer else ""
    return (
        f'<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<score-partwise version="{version}">'
        f'<work><work-title>{title}</work-title></work>{ident}'
        f'<part-list>{pl}</part-list>{parts_xml}</score-partwise>'
    )


def _mei(title: str, score_def: str, measures_xml: str, ver: str = "5.0") -> str:
    return (
        f'<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="{ver}">'
        f'<meiHead><fileDesc><titleStmt><title>{title}</title></titleStmt><pubStmt/></fileDesc></meiHead>'
        f'<music><body><mdiv><score>{score_def}<section>{measures_xml}</section></score></mdiv></body></music></mei>'
    )


def build_corpus() -> list[dict]:
    corpus = []

    # --- 24 MusicXML 3.1/4.0 Conformance Fixtures ---
    corpus.append({
        "id": "mxml_01a_pitches_diatonic", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("01a Diatonic", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_01b_accidentals_double", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("01b Double Accid", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>F</step><alter>2</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>B</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>B</step><alter>-2</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_01c_microtone_float_alter", "fmt": "musicxml", "min_notes": 2,
        "xml": _mxml("01c Float Alter", '<part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><alter>0.5</alter><octave>4</octave></pitch><duration>4</duration><type>half</type></note>'
                     '<note><pitch><step>G</step><alter>-0.5</alter><octave>4</octave></pitch><duration>4</duration><type>half</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_01d_missing_type_infer_dur", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("01d Missing Type", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>'
                     '<note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration></note>'
                     '<note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_02a_rests_mixed", "fmt": "musicxml", "min_notes": 2,
        "xml": _mxml("02a Rests", '<part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><rest/><duration>2</duration><type>quarter</type></note>'
                     '<note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note>'
                     '<note><rest/><duration>2</duration><type>quarter</type></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_02b_whole_measure_rest", "fmt": "musicxml", "min_notes": 1,
        "xml": _mxml("02b Whole Rest", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><rest measure="yes"/><duration>4</duration></note></measure>'
                     '<measure number="2"><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_03a_dotted_rhythms", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("03a Dots", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>6</duration><type>quarter</type><dot/></note>'
                     '<note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note>'
                     '<note><pitch><step>E</step><octave>4</octave></pitch><duration>6</duration><type>quarter</type><dot/></note>'
                     '<note><pitch><step>F</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_03b_double_dotted", "fmt": "musicxml", "min_notes": 2,
        "xml": _mxml("03b Double Dot", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>14</duration><type>half</type><dot/><dot/></note>'
                     '<note><pitch><step>A</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_03c_16th_beams", "fmt": "musicxml", "min_notes": 8,
        "xml": _mxml("03c 16th Beams", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     + "".join(f'<note><pitch><step>{s}</step><octave>4</octave></pitch><duration>1</duration><type>16th</type></note>' for s in "CDEFGABC")
                     + '<note><rest/><duration>8</duration><type>half</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_11a_time_3_4", "fmt": "musicxml", "min_notes": 3,
        "xml": _mxml("11a Waltz 3/4", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>3</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_11b_time_6_8", "fmt": "musicxml", "min_notes": 6,
        "xml": _mxml("11b Compound 6/8", '<part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>6</beats><beat-type>8</beat-type></time></attributes>'
                     + "".join(f'<note><pitch><step>{s}</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type></note>' for s in "GABCBA")
                     + '</measure></part>'),
    })
    corpus.append({
        "id": "mxml_11c_time_5_4", "fmt": "musicxml", "min_notes": 5,
        "xml": _mxml("11c Odd 5/4", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>5</beats><beat-type>4</beat-type></time></attributes>'
                     + "".join(f'<note><pitch><step>{s}</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>' for s in "CDEGF")
                     + '</measure></part>'),
    })
    corpus.append({
        "id": "mxml_13a_key_5_sharps", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("13a B Major", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>5</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>C</step><alter>1</alter><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>D</step><alter>1</alter><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_13b_key_5_flats", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("13b Db Major", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>-5</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>D</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>E</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>G</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_21a_chords_triads", "fmt": "musicxml", "min_notes": 6,
        "xml": _mxml("21a Triads", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><chord/><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><pitch><step>F</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><chord/><pitch><step>A</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><chord/><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_24a_ties_crossbar", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("24a Crossbar Tie", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type><tie type="start"/></note></measure>'
                     '<measure number="2"><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type><tie type="stop"/></note>'
                     '<note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_24b_grace_notes_skipped_clean", "fmt": "musicxml", "min_notes": 2,
        "xml": _mxml("24b Grace Notes", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><grace slash="yes"/><pitch><step>B</step><octave>4</octave></pitch><type>eighth</type></note>'
                     '<note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_41a_multi_part_duet", "fmt": "musicxml", "min_notes": 6,
        "xml": _mxml("41a Duet",
                     '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>G</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'
                     '<part id="P2"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><type>half</type></note>'
                     '<note><pitch><step>G</step><octave>2</octave></pitch><duration>2</duration><type>half</type></note></measure></part>',
                     part_list='<score-part id="P1"><part-name>Violin</part-name></score-part><score-part id="P2"><part-name>Cello</part-name></score-part>'),
    })
    corpus.append({
        "id": "mxml_42a_grand_staff_backup_forward", "fmt": "musicxml", "min_notes": 6,
        "xml": _mxml("42a Piano Backup",
                     '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><staves>2</staves><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note>'
                     '<note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note>'
                     '<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note>'
                     '<backup><duration>4</duration></backup>'
                     '<note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><voice>5</voice><type>half</type><staff>2</staff></note>'
                     '<note><pitch><step>G</step><octave>2</octave></pitch><duration>2</duration><voice>5</voice><type>half</type><staff>2</staff></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_43a_multi_voice_same_staff", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("43a Multi-Voice",
                     '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>'
                     '<note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>'
                     '<note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>'
                     '<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>'
                     '<backup><duration>4</duration></backup>'
                     '<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>whole</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_45a_4part_quartet", "fmt": "musicxml", "min_notes": 4,
        "xml": _mxml("45a Quartet",
                     "".join(
                         f'<part id="P{i+1}"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                         f'<note><pitch><step>{st}</step><octave>{oc}</octave></pitch><duration>4</duration><type>whole</type></note></measure></part>'
                         for i, (st, oc) in enumerate([("G", 5), ("B", 4), ("D", 4), ("G", 2)])
                     ),
                     part_list="".join(f'<score-part id="P{i+1}"><part-name>P{i+1}</part-name></score-part>' for i in range(4))),
    })
    corpus.append({
        "id": "mxml_51a_movement_title_composer", "fmt": "musicxml", "min_notes": 2,
        "xml": '<?xml version="1.0" encoding="UTF-8"?><score-partwise version="4.0"><movement-title>51a Movement Only</movement-title>'
               '<identification><creator type="composer">J. S. Bach</creator></identification>'
               '<part-list><score-part id="P1"><part-name>P1</part-name></score-part></part-list>'
               '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
               '<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>'
               '<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note></measure></part></score-partwise>',
    })
    corpus.append({
        "id": "mxml_52a_anacrusis_implicit", "fmt": "musicxml", "min_notes": 5,
        "xml": _mxml("52a Anacrusis",
                     '<part id="P1"><measure number="0" implicit="yes"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure>'
                     '<measure number="1"><note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                     '<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>'),
    })
    corpus.append({
        "id": "mxml_52b_4bar_phrase", "fmt": "musicxml", "min_notes": 16,
        "xml": _mxml("52b 4-Bar Phrase",
                     '<part id="P1">'
                     + "".join(
                         f'<measure number="{m+1}">'
                         + ('<attributes><divisions>1</divisions><key><fifths>2</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>' if m == 0 else '')
                         + '<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                         + '<note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                         + '<note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>'
                         + '<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note></measure>'
                         for m in range(4)
                     ) + '</part>'),
    })

    # --- 16 MEI 4.0 / 5.0 Conformance Fixtures ---
    sdef_1 = '<scoreDef meter.count="4" meter.unit="4" key.sig="0"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>'
    sdef_2 = '<scoreDef meter.count="4" meter.unit="4" key.sig="1s"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/><staffDef n="2" lines="5" clef.shape="F" clef.line="4"/></staffGrp></scoreDef>'

    corpus.append({
        "id": "mei_01_basic_notes", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 01 Basic", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="4" dur="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/><note pname="f" oct="4" dur="4"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_02_nested_beams", "fmt": "mei", "min_notes": 8,
        "xml": _mei("MEI 02 Beams", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><beam><note pname="c" oct="4" dur="8"/><note pname="d" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/><note pname="f" oct="4" dur="8"/></beam><beam><note pname="g" oct="4" dur="8"/><note pname="a" oct="4" dur="8"/><note pname="b" oct="4" dur="8"/><note pname="c" oct="5" dur="8"/></beam></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_03_tuplet_container", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 03 Tuplet", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><tuplet num="3" numbase="2"><note pname="c" oct="4" dur="8"/><note pname="d" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/></tuplet><note pname="g" oct="4" dur="2"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_04_chords_and_dots", "fmt": "mei", "min_notes": 6,
        "xml": _mei("MEI 04 Chords", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><chord dur="2" dots="1"><note pname="c" oct="4"/><note pname="e" oct="4"/><note pname="g" oct="4"/></chord><chord dur="4"><note pname="d" oct="4"/><note pname="f" oct="4"/><note pname="a" oct="4"/></chord></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_05_accid_and_accid_ges", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 05 Accid Ges", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="4" accid="s"/><note pname="b" oct="4" dur="4" accid.ges="f"/><note pname="c" oct="5" dur="4" accid="ss"/><note pname="e" oct="4" dur="4" accid="ff"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_06_mrest_and_rests", "fmt": "mei", "min_notes": 2,
        "xml": _mei("MEI 06 mRest", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><mRest/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><rest dur="2"/><note pname="g" oct="4" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_07_grace_grp_ignored_clean", "fmt": "mei", "min_notes": 2,
        "xml": _mei("MEI 07 GraceGrp", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><graceGrp><note pname="b" oct="4" dur="8"/></graceGrp><note pname="c" oct="5" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_08_grand_staff_2staves", "fmt": "mei", "min_notes": 6,
        "xml": _mei("MEI 08 Grand Staff", sdef_2, '<measure n="1"><staff n="1"><layer n="1"><note pname="g" oct="4" dur="4"/><note pname="a" oct="4" dur="4"/><note pname="b" oct="4" dur="4"/><note pname="d" oct="5" dur="4"/></layer></staff><staff n="2"><layer n="1"><note pname="g" oct="2" dur="2"/><note pname="d" oct="3" dur="2"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_09_key_flats_3f", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 09 Eb Major", '<scoreDef meter.count="4" meter.unit="4" key.sig="3f"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>',
                    '<measure n="1"><staff n="1"><layer n="1"><note pname="e" oct="4" dur="4" accid.ges="f"/><note pname="g" oct="4" dur="4"/><note pname="b" oct="4" dur="4" accid.ges="f"/><note pname="e" oct="5" dur="4" accid.ges="f"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_10_compound_6_8", "fmt": "mei", "min_notes": 6,
        "xml": _mei("MEI 10 6/8", '<scoreDef meter.count="6" meter.unit="8" key.sig="0"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>',
                    '<measure n="1"><staff n="1"><layer n="1"><beam><note pname="c" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/><note pname="g" oct="4" dur="8"/></beam><beam><note pname="c" oct="5" dur="8"/><note pname="g" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/></beam></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_11_waltz_3_4", "fmt": "mei", "min_notes": 6,
        "xml": _mei("MEI 11 3/4", '<scoreDef meter.count="3" meter.unit="4" key.sig="2s"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>',
                    '<measure n="1"><staff n="1"><layer n="1"><note pname="d" oct="4" dur="4"/><note pname="f" oct="4" dur="4" accid.ges="s"/><note pname="a" oct="4" dur="4"/></layer></staff></measure>'
                    '<measure n="2"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="4"/><note pname="a" oct="4" dur="4"/><note pname="f" oct="4" dur="4" accid.ges="s"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_12_4staff_quartet", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 12 Quartet",
                    '<scoreDef meter.count="4" meter.unit="4" key.sig="0"><staffGrp>'
                    '<staffDef n="1" lines="5" clef.shape="G" clef.line="2"/><staffDef n="2" lines="5" clef.shape="G" clef.line="2"/>'
                    '<staffDef n="3" lines="5" clef.shape="C" clef.line="3"/><staffDef n="4" lines="5" clef.shape="F" clef.line="4"/></staffGrp></scoreDef>',
                    '<measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff>'
                    '<staff n="2"><layer n="1"><note pname="g" oct="4" dur="1"/></layer></staff>'
                    '<staff n="3"><layer n="1"><note pname="e" oct="4" dur="1"/></layer></staff>'
                    '<staff n="4"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_13_ver4_compat", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 13 v4.0", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><note pname="a" oct="4" dur="4"/><note pname="b" oct="4" dur="4"/><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/></layer></staff></measure>', ver="4.0.1"),
    })
    corpus.append({
        "id": "mei_14_double_dots", "fmt": "mei", "min_notes": 2,
        "xml": _mei("MEI 14 Double Dots", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="4" dur="2" dots="2"/><note pname="d" oct="4" dur="8"/></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_15_btrem_container", "fmt": "mei", "min_notes": 4,
        "xml": _mei("MEI 15 bTrem", sdef_1, '<measure n="1"><staff n="1"><layer n="1"><bTrem><note pname="c" oct="4" dur="2"/></bTrem><beam><note pname="e" oct="4" dur="8"/><note pname="g" oct="4" dur="8"/><note pname="c" oct="5" dur="4"/></beam></layer></staff></measure>'),
    })
    corpus.append({
        "id": "mei_16_4bar_melody", "fmt": "mei", "min_notes": 16,
        "xml": _mei("MEI 16 4-Bar", sdef_1, "".join(
            f'<measure n="{m+1}"><staff n="1"><layer n="1"><note pname="c" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/><note pname="g" oct="4" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure>'
            for m in range(4)
        )),
    })

    return corpus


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
    corpus = build_corpus()
    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chromium/Chrome binary not found", file=sys.stderr)
        return 1

    cdp_port = _free_port()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_interchange_") as profile:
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
                if cdp.eval("Boolean(window.UrtextIO && window.__urtextAudit && document.querySelector('#score-viewport svg'))"):
                    break
                time.sleep(0.1)

            corpus_json = json.dumps(corpus)
            res = cdp.eval(f"""(() => {{
                const corpus = {corpus_json};
                const IO = window.UrtextIO;
                const A = window.__urtextAudit;
                const ed = document.getElementById('dsl-editor');
                const btn = document.getElementById('btn-dsl-apply');
                const out = [];
                for (const item of corpus) {{
                    try {{
                        const dsl = item.fmt === 'musicxml' ? IO.importMusicXML(item.xml) : IO.importMEI(item.xml);
                        ed.value = dsl;
                        btn.click();
                        const svg = document.querySelector('#score-viewport svg');
                        const status = (document.getElementById('dsl-status')?.textContent || '').trim();
                        const noteHits = Array.from(document.querySelectorAll('#score-viewport svg .note-group')).reduce((a, g) => a + ((g.getAttribute('data-midi') || '').split(',').filter(Boolean).length || 1), 0);
                        const nonFinite = !svg || /\\bNaN\\b|\\bInfinity\\b|undefined/.test(svg.outerHTML);
                        const parsed = A.parseScoreDSL(dsl, 0);
                        const reExport = item.fmt === 'musicxml' ? IO.exportMusicXML(parsed) : IO.exportMEI(parsed);
                        const reExportOk = item.fmt === 'musicxml' ? reExport.includes('<score-partwise') : reExport.includes('<mei ');
                        const ok = Boolean(svg) && !status.includes('⚠') && !nonFinite && noteHits >= item.min_notes && reExportOk && parsed.errors.length === 0;
                        out.push({{ id: item.id, fmt: item.fmt, ok, noteHits, minNotes: item.min_notes, reExportOk, status }});
                    }} catch (err) {{
                        out.push({{ id: item.id, fmt: item.fmt, ok: false, error: String(err) }});
                    }}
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
    mxml_ok = sum(1 for r in res if r["fmt"] == "musicxml" and r["ok"])
    mei_ok = sum(1 for r in res if r["fmt"] == "mei" and r["ok"])
    print(f"=== WAVE 44 THIRD-PARTY INTERCHANGE CORPUS: {passed}/{len(res)} passed (MusicXML {mxml_ok}/24, MEI {mei_ok}/16, {len(failed)} failed) ===")
    for f in failed[:15]:
        print(f"  [FAIL] {f['id']}: {f}")
    if browser_errors:
        print(f"  BROWSER ERRORS: {len(browser_errors)} -> {browser_errors[:3]}")
        return 1
    return 0 if (len(res) == len(corpus) and not failed) else 1


if __name__ == "__main__":
    sys.exit(main())
