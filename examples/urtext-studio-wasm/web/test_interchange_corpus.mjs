#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Zero-dependency Node.js port of test_interchange_corpus.py.
// Wave 44 (Layer 12): 40-Case Third-Party MusicXML 3.1/4.0 & MEI 4.0/5.0 Conformance Corpus.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(HERE, "index.html");

function mxml(title, partsXml, partList = null, version = "3.1") {
  const pl = partList || '<score-part id="P1"><part-name>Part 1</part-name></score-part>';
  return `<?xml version="1.0" encoding="UTF-8"?>\n<score-partwise version="${version}"><work><work-title>${title}</work-title></work><part-list>${pl}</part-list>${partsXml}</score-partwise>`;
}
function mei(title, scoreDef, measuresXml, ver = "5.0") {
  return `<?xml version="1.0" encoding="UTF-8"?>\n<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="${ver}"><meiHead><fileDesc><titleStmt><title>${title}</title></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score>${scoreDef}<section>${measuresXml}</section></score></mdiv></body></music></mei>`;
}

function buildCorpus() {
  const sdef1 = '<scoreDef meter.count="4" meter.unit="4" key.sig="0"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>';
  const sdef2 = '<scoreDef meter.count="4" meter.unit="4" key.sig="1s"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/><staffDef n="2" lines="5" clef.shape="F" clef.line="4"/></staffGrp></scoreDef>';
  const qNotes = (steps, oct = 4, dur = 1, type = "quarter") => steps.map((s) => `<note><pitch><step>${s}</step><octave>${oct}</octave></pitch><duration>${dur}</duration><type>${type}</type></note>`).join("");
  return [
    { id: "mxml_01a_pitches_diatonic", fmt: "musicxml", min_notes: 4, xml: mxml("01a", `<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>${qNotes(["C","D","E","F"])}</measure></part>`) },
    { id: "mxml_01b_accidentals_double", fmt: "musicxml", min_notes: 4, xml: mxml("01b", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>F</step><alter>2</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>B</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>B</step><alter>-2</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>') },
    { id: "mxml_01c_microtone_float_alter", fmt: "musicxml", min_notes: 2, xml: mxml("01c", '<part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><alter>0.5</alter><octave>4</octave></pitch><duration>4</duration><type>half</type></note><note><pitch><step>G</step><alter>-0.5</alter><octave>4</octave></pitch><duration>4</duration><type>half</type></note></measure></part>') },
    { id: "mxml_01d_missing_type_infer_dur", fmt: "musicxml", min_notes: 4, xml: mxml("01d", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration></note><note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration></note></measure></part>') },
    { id: "mxml_02a_rests_mixed", fmt: "musicxml", min_notes: 2, xml: mxml("02a", '<part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><rest/><duration>2</duration><type>quarter</type></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note><note><rest/><duration>2</duration><type>quarter</type></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note></measure></part>') },
    { id: "mxml_02b_whole_measure_rest", fmt: "musicxml", min_notes: 1, xml: mxml("02b", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><rest measure="yes"/><duration>4</duration></note></measure><measure number="2"><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note></measure></part>') },
    { id: "mxml_03a_dotted_rhythms", fmt: "musicxml", min_notes: 4, xml: mxml("03a", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>6</duration><type>quarter</type><dot/></note><note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>6</duration><type>quarter</type><dot/></note><note><pitch><step>F</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note></measure></part>') },
    { id: "mxml_03b_double_dotted", fmt: "musicxml", min_notes: 2, xml: mxml("03b", '<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>G</step><octave>4</octave></pitch><duration>14</duration><type>half</type><dot/><dot/></note><note><pitch><step>A</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note></measure></part>') },
    { id: "mxml_03c_16th_beams", fmt: "musicxml", min_notes: 8, xml: mxml("03c", `<part id="P1"><measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>${qNotes([..."CDEFGABC"], 4, 1, "16th")}<note><rest/><duration>8</duration><type>half</type></note></measure></part>`) },
    { id: "mxml_11a_time_3_4", fmt: "musicxml", min_notes: 3, xml: mxml("11a", `<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>3</beats><beat-type>4</beat-type></time></attributes>${qNotes(["C","E","G"])}</measure></part>`) },
    { id: "mxml_11b_time_6_8", fmt: "musicxml", min_notes: 6, xml: mxml("11b", `<part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>6</beats><beat-type>8</beat-type></time></attributes>${qNotes([..."GABCBA"], 4, 1, "eighth")}</measure></part>`) },
    { id: "mxml_11c_time_5_4", fmt: "musicxml", min_notes: 5, xml: mxml("11c", `<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>5</beats><beat-type>4</beat-type></time></attributes>${qNotes([..."CDEGF"])}</measure></part>`) },
    { id: "mxml_13a_key_5_sharps", fmt: "musicxml", min_notes: 4, xml: mxml("13a", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>5</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>C</step><alter>1</alter><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>D</step><alter>1</alter><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>') },
    { id: "mxml_13b_key_5_flats", fmt: "musicxml", min_notes: 4, xml: mxml("13b", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>-5</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>D</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>E</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>G</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part>') },
    { id: "mxml_21a_chords_triads", fmt: "musicxml", min_notes: 6, xml: mxml("21a", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><chord/><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><pitch><step>F</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><chord/><pitch><step>A</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><chord/><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type></note></measure></part>') },
    { id: "mxml_24a_ties_crossbar", fmt: "musicxml", min_notes: 4, xml: mxml("24a", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type><tie type="start"/></note></measure><measure number="2"><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type><tie type="stop"/></note><note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type></note></measure></part>') },
    { id: "mxml_24b_grace_notes_skipped_clean", fmt: "musicxml", min_notes: 2, xml: mxml("24b", '<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><grace slash="yes"/><pitch><step>B</step><octave>4</octave></pitch><type>eighth</type></note><note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type>half</type></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note></measure></part>') },
    { id: "mxml_41a_multi_part_duet", fmt: "musicxml", min_notes: 6, xml: mxml("41a", `<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>${qNotes(["C","D","E","G"], 5)}</measure></part><part id="P2"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><type>half</type></note><note><pitch><step>G</step><octave>2</octave></pitch><duration>2</duration><type>half</type></note></measure></part>`, '<score-part id="P1"><part-name>Violin</part-name></score-part><score-part id="P2"><part-name>Cello</part-name></score-part>') },
    { id: "mxml_42a_grand_staff_backup_forward", fmt: "musicxml", min_notes: 6, xml: mxml("42a", `<part id="P1"><measure number="1"><attributes><divisions>1</divisions><staves>2</staves><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note><note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note><note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type><staff>1</staff></note><backup><duration>4</duration></backup><note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><voice>5</voice><type>half</type><staff>2</staff></note><note><pitch><step>G</step><octave>2</octave></pitch><duration>2</duration><voice>5</voice><type>half</type><staff>2</staff></note></measure></part>`) },
    { id: "mxml_43a_multi_voice_same_staff", fmt: "musicxml", min_notes: 4, xml: mxml("43a", `<part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note><note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note><note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note><note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note><backup><duration>4</duration></backup><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>whole</type></note></measure></part>`) },
    { id: "mxml_45a_4part_quartet", fmt: "musicxml", min_notes: 4, xml: mxml("45a", [["G",5],["B",4],["D",4],["G",2]].map(([st,oc], i) => `<part id="P${i+1}"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>${st}</step><octave>${oc}</octave></pitch><duration>4</duration><type>whole</type></note></measure></part>`).join(""), [0,1,2,3].map((i) => `<score-part id="P${i+1}"><part-name>P${i+1}</part-name></score-part>`).join("")) },
    { id: "mxml_51a_movement_title_composer", fmt: "musicxml", min_notes: 2, xml: '<?xml version="1.0" encoding="UTF-8"?><score-partwise version="4.0"><movement-title>51a Movement Only</movement-title><identification><creator type="composer">J. S. Bach</creator></identification><part-list><score-part id="P1"><part-name>P1</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note></measure></part></score-partwise>' },
    { id: "mxml_52a_anacrusis_implicit", fmt: "musicxml", min_notes: 5, xml: mxml("52a", `<part id="P1"><measure number="0" implicit="yes"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure><measure number="1">${qNotes(["C","B","A","G"], 4)}</measure></part>`) },
    { id: "mxml_52b_4bar_phrase", fmt: "musicxml", min_notes: 16, xml: mxml("52b", '<part id="P1">' + [0,1,2,3].map((m) => `<measure number="${m+1}">${m===0?'<attributes><divisions>1</divisions><key><fifths>2</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>':''}<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note><note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note></measure>`).join("") + '</part>') },
    { id: "mei_01_basic_notes", fmt: "mei", min_notes: 4, xml: mei("MEI 01", sdef1, '<measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="4" dur="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/><note pname="f" oct="4" dur="4"/></layer></staff></measure>') },
    { id: "mei_02_nested_beams", fmt: "mei", min_notes: 8, xml: mei("MEI 02", sdef1, '<measure n="1"><staff n="1"><layer n="1"><beam><note pname="c" oct="4" dur="8"/><note pname="d" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/><note pname="f" oct="4" dur="8"/></beam><beam><note pname="g" oct="4" dur="8"/><note pname="a" oct="4" dur="8"/><note pname="b" oct="4" dur="8"/><note pname="c" oct="5" dur="8"/></beam></layer></staff></measure>') },
    { id: "mei_03_tuplet_container", fmt: "mei", min_notes: 4, xml: mei("MEI 03", sdef1, '<measure n="1"><staff n="1"><layer n="1"><tuplet num="3" numbase="2"><note pname="c" oct="4" dur="8"/><note pname="d" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/></tuplet><note pname="g" oct="4" dur="2"/></layer></staff></measure>') },
    { id: "mei_04_chords_and_dots", fmt: "mei", min_notes: 6, xml: mei("MEI 04", sdef1, '<measure n="1"><staff n="1"><layer n="1"><chord dur="2" dots="1"><note pname="c" oct="4"/><note pname="e" oct="4"/><note pname="g" oct="4"/></chord><chord dur="4"><note pname="d" oct="4"/><note pname="f" oct="4"/><note pname="a" oct="4"/></chord></layer></staff></measure>') },
    { id: "mei_05_accid_and_accid_ges", fmt: "mei", min_notes: 4, xml: mei("MEI 05", sdef1, '<measure n="1"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="4" accid="s"/><note pname="b" oct="4" dur="4" accid.ges="f"/><note pname="c" oct="5" dur="4" accid="ss"/><note pname="e" oct="4" dur="4" accid="ff"/></layer></staff></measure>') },
    { id: "mei_06_mrest_and_rests", fmt: "mei", min_notes: 2, xml: mei("MEI 06", sdef1, '<measure n="1"><staff n="1"><layer n="1"><mRest/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><rest dur="2"/><note pname="g" oct="4" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure>') },
    { id: "mei_07_grace_grp_ignored_clean", fmt: "mei", min_notes: 2, xml: mei("MEI 07", sdef1, '<measure n="1"><staff n="1"><layer n="1"><graceGrp><note pname="b" oct="4" dur="8"/></graceGrp><note pname="c" oct="5" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff></measure>') },
    { id: "mei_08_grand_staff_2staves", fmt: "mei", min_notes: 6, xml: mei("MEI 08", sdef2, '<measure n="1"><staff n="1"><layer n="1"><note pname="g" oct="4" dur="4"/><note pname="a" oct="4" dur="4"/><note pname="b" oct="4" dur="4"/><note pname="d" oct="5" dur="4"/></layer></staff><staff n="2"><layer n="1"><note pname="g" oct="2" dur="2"/><note pname="d" oct="3" dur="2"/></layer></staff></measure>') },
    { id: "mei_09_key_flats_3f", fmt: "mei", min_notes: 4, xml: mei("MEI 09", '<scoreDef meter.count="4" meter.unit="4" key.sig="3f"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>', '<measure n="1"><staff n="1"><layer n="1"><note pname="e" oct="4" dur="4" accid.ges="f"/><note pname="g" oct="4" dur="4"/><note pname="b" oct="4" dur="4" accid.ges="f"/><note pname="e" oct="5" dur="4" accid.ges="f"/></layer></staff></measure>') },
    { id: "mei_10_compound_6_8", fmt: "mei", min_notes: 6, xml: mei("MEI 10", '<scoreDef meter.count="6" meter.unit="8" key.sig="0"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>', '<measure n="1"><staff n="1"><layer n="1"><beam><note pname="c" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/><note pname="g" oct="4" dur="8"/></beam><beam><note pname="c" oct="5" dur="8"/><note pname="g" oct="4" dur="8"/><note pname="e" oct="4" dur="8"/></beam></layer></staff></measure>') },
    { id: "mei_11_waltz_3_4", fmt: "mei", min_notes: 6, xml: mei("MEI 11", '<scoreDef meter.count="3" meter.unit="4" key.sig="2s"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp></scoreDef>', '<measure n="1"><staff n="1"><layer n="1"><note pname="d" oct="4" dur="4"/><note pname="f" oct="4" dur="4" accid.ges="s"/><note pname="a" oct="4" dur="4"/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="4"/><note pname="a" oct="4" dur="4"/><note pname="f" oct="4" dur="4" accid.ges="s"/></layer></staff></measure>') },
    { id: "mei_12_4staff_quartet", fmt: "mei", min_notes: 4, xml: mei("MEI 12", '<scoreDef meter.count="4" meter.unit="4" key.sig="0"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/><staffDef n="2" lines="5" clef.shape="G" clef.line="2"/><staffDef n="3" lines="5" clef.shape="C" clef.line="3"/><staffDef n="4" lines="5" clef.shape="F" clef.line="4"/></staffGrp></scoreDef>', '<measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="g" oct="4" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="e" oct="4" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure>') },
    { id: "mei_13_ver4_compat", fmt: "mei", min_notes: 4, xml: mei("MEI 13", sdef1, '<measure n="1"><staff n="1"><layer n="1"><note pname="a" oct="4" dur="4"/><note pname="b" oct="4" dur="4"/><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/></layer></staff></measure>', "4.0.1") },
    { id: "mei_14_double_dots", fmt: "mei", min_notes: 2, xml: mei("MEI 14", sdef1, '<measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="4" dur="2" dots="2"/><note pname="d" oct="4" dur="8"/></layer></staff></measure>') },
    { id: "mei_15_btrem_container", fmt: "mei", min_notes: 4, xml: mei("MEI 15", sdef1, '<measure n="1"><staff n="1"><layer n="1"><bTrem><note pname="c" oct="4" dur="2"/></bTrem><beam><note pname="e" oct="4" dur="8"/><note pname="g" oct="4" dur="8"/><note pname="c" oct="5" dur="4"/></beam></layer></staff></measure>') },
    { id: "mei_16_4bar_melody", fmt: "mei", min_notes: 16, xml: mei("MEI 16", sdef1, [0,1,2,3].map((m) => `<measure n="${m+1}"><staff n="1"><layer n="1"><note pname="c" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/><note pname="g" oct="4" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure>`).join("")) },
  ];
}

async function main() {
  const corpus = buildCorpus();
  const chrome = findChrome();
  if (!chrome) { console.error("ERROR: Chromium/Chrome not found"); process.exit(1); }
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_interchange_"));
  const proc = spawn(chrome, ["--headless=new", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage", "--allow-file-access-from-files", "--remote-debugging-port=0", `--user-data-dir=${profile}`, `file://${INDEX_HTML}`], { stdio: ["ignore", "pipe", "pipe"] });
  let cdp = null;
  let res = [];
  let browserErrors = [];
  try {
    const port = await new Promise((resolve, reject) => {
      let buf = "";
      const timer = setTimeout(() => reject(new Error("CDP port not found")), 10000);
      proc.stderr.on("data", (c) => {
        buf += c.toString("utf8");
        const m = buf.match(/ws:\/\/127\.0\.0\.1:(\d+)\//);
        if (m) { clearTimeout(timer); resolve(Number(m[1])); }
      });
      proc.on("exit", (code) => { clearTimeout(timer); reject(new Error(`Chrome exited (${code})`)); });
    });
    cdp = new SimpleCDP(await getWsUrl(port));
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");
    for (let i = 0; i < 50; i++) {
      if (await cdp.eval("Boolean(window.UrtextIO && window.__urtextAudit && document.querySelector('#score-viewport svg'))")) break;
      await new Promise((r) => setTimeout(r, 100));
    }
    const corpusJson = JSON.stringify(corpus);
    res = (await cdp.eval(`(() => {
      const corpus = ${corpusJson};
      const IO = window.UrtextIO;
      const A = window.__urtextAudit;
      const ed = document.getElementById('dsl-editor');
      const btn = document.getElementById('btn-dsl-apply');
      const out = [];
      for (const item of corpus) {
        try {
          const dsl = item.fmt === 'musicxml' ? IO.importMusicXML(item.xml) : IO.importMEI(item.xml);
          ed.value = dsl; btn.click();
          const svg = document.querySelector('#score-viewport svg');
          const status = (document.getElementById('dsl-status')?.textContent || '').trim();
          const noteHits = Array.from(document.querySelectorAll('#score-viewport svg .note-group')).reduce((a, g) => a + ((g.getAttribute('data-midi') || '').split(',').filter(Boolean).length || 1), 0);
          const nonFinite = !svg || /\\bNaN\\b|\\bInfinity\\b|undefined/.test(svg.outerHTML);
          const parsed = A.parseScoreDSL(dsl, 0);
          const reExport = item.fmt === 'musicxml' ? IO.exportMusicXML(parsed) : IO.exportMEI(parsed);
          const reExportOk = item.fmt === 'musicxml' ? reExport.includes('<score-partwise') : reExport.includes('<mei ');
          const ok = Boolean(svg) && !status.includes('⚠') && !nonFinite && noteHits >= item.min_notes && reExportOk && parsed.errors.length === 0;
          out.push({ id: item.id, fmt: item.fmt, ok, noteHits, minNotes: item.min_notes, reExportOk, status });
        } catch (err) { out.push({ id: item.id, fmt: item.fmt, ok: false, error: String(err) }); }
      }
      return out;
    })()`)) || [];
    browserErrors = [...cdp.errors];
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }
  const passed = res.filter((r) => r.ok).length;
  const failed = res.filter((r) => !r.ok);
  const mxmlOk = res.filter((r) => r.fmt === "musicxml" && r.ok).length;
  const meiOk = res.filter((r) => r.fmt === "mei" && r.ok).length;
  console.log(`=== WAVE 44 THIRD-PARTY INTERCHANGE CORPUS: ${passed}/${res.length} passed (MusicXML ${mxmlOk}/24, MEI ${meiOk}/16, ${failed.length} failed) ===`);
  for (const f of failed.slice(0, 15)) console.log(`  [FAIL] ${f.id}: ${JSON.stringify(f)}`);
  if (browserErrors.length > 0) { console.log(`  BROWSER ERRORS: ${browserErrors.length}`); process.exit(1); }
  process.exit(res.length === corpus.length && failed.length === 0 ? 0 : 1);
}

main().catch((err) => { console.error(err); process.exit(1); });
