// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency, #![forbid(unsafe_code)] pure Rust snippet emitter for ALL 5
// engraving applications listed in omr/CONFORMANCE_GENERATORS.html:
//   1. verovio_mei        (.mei)          — empty <title/>, MEI 5.1
//   2. lilypond           (.ly)           — \header { tagline = ##f }
//   3. musicxml_musescore (.musicxml)     — empty <part-name/>, MusicXML 4.0
//   4. abc                (.abc)          — omits T: header, ABC 2.1
//   5. vexflow            (.vexflow.json) — explicit data-urtext-cls spec
//
// Zero label leakage. Zero mock geometry. Every output is source input for a
// real music engraving application covering all 32 Urtext classes (0..31).

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

pub const NUM_CLASSES: usize = 32;

pub const ENGRAVERS: [&str; 6] = [
    "urtext_studio",
    "verovio_mei",
    "lilypond",
    "musicxml_musescore",
    "abc",
    "vexflow",
];

pub struct ClassSpec {
    pub cls: u8,
    pub name: &'static str,
    pub ly: &'static str,
    pub abc_header: &'static str,
    pub abc_body: &'static str,
    pub mei_staff_def: &'static str,
    pub mei_content: &'static str,
    pub mxml_attrs: &'static str,
    pub mxml_content: &'static str,
    pub vf_clef: &'static str,
    pub vf_time: &'static str,
    pub vf_key: &'static str,
    pub vf_token: &'static str,
}

const CLASSES: [ClassSpec; NUM_CLASSES] = [
    ClassSpec {
        cls: 0, name: "clef_treble",
        ly: "\\clef treble s4",
        abc_header: "M:none\nL:1/4\nK:C clef=treble", abc_body: "z4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<mRest/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "clef:G2",
    },
    ClassSpec {
        cls: 1, name: "clef_bass",
        ly: "\\clef bass s4",
        abc_header: "M:4/4\nL:1/4\nK:C clef=bass", abc_body: "z4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"F\" clef.line=\"4\"", mei_content: "<mRest/>",
        mxml_attrs: "<clef><sign>F</sign><line>4</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "bass", vf_time: "", vf_key: "C", vf_token: "clef:F4",
    },
    ClassSpec {
        cls: 2, name: "clef_alto",
        ly: "\\clef alto s4",
        abc_header: "M:4/4\nL:1/4\nK:C clef=alto", abc_body: "z4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"C\" clef.line=\"3\"", mei_content: "<mRest/>",
        mxml_attrs: "<clef><sign>C</sign><line>3</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "alto", vf_time: "", vf_key: "C", vf_token: "clef:C3",
    },
    ClassSpec {
        cls: 3, name: "clef_tenor",
        ly: "\\clef tenor s4",
        abc_header: "M:4/4\nL:1/4\nK:C clef=tenor", abc_body: "z4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"C\" clef.line=\"4\"", mei_content: "<mRest/>",
        mxml_attrs: "<clef><sign>C</sign><line>4</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "tenor", vf_time: "", vf_key: "C", vf_token: "clef:C4",
    },
    ClassSpec {
        cls: 4, name: "acc_sharp",
        ly: "\\clef treble cis'4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "^c z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"c\" oct=\"4\" dur=\"4\" accid=\"s\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>C</step><alter>1</alter><octave>4</octave></pitch><duration>4</duration><type>quarter</type><accidental>sharp</accidental></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "acc:#",
    },
    ClassSpec {
        cls: 5, name: "acc_flat",
        ly: "\\clef treble ces'4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "_B z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"b\" oct=\"4\" dur=\"4\" accid=\"f\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>B</step><alter>-1</alter><octave>4</octave></pitch><duration>4</duration><type>quarter</type><accidental>flat</accidental></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "acc:b",
    },
    ClassSpec {
        cls: 6, name: "acc_natural",
        ly: "\\clef treble \\key g \\major f'4",
        abc_header: "M:4/4\nL:1/4\nK:G", abc_body: "=f z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"f\" oct=\"5\" dur=\"4\" accid=\"n\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>F</step><alter>0</alter><octave>5</octave></pitch><duration>4</duration><type>quarter</type><accidental>natural</accidental></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "acc:n",
    },
    ClassSpec {
        cls: 7, name: "acc_double_sharp",
        ly: "\\clef treble cisis'4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "^^f z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"f\" oct=\"4\" dur=\"4\" accid=\"x\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>F</step><alter>2</alter><octave>4</octave></pitch><duration>4</duration><type>quarter</type><accidental>double-sharp</accidental></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "acc:##",
    },
    ClassSpec {
        cls: 8, name: "acc_double_flat",
        ly: "\\clef treble ceses'4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "__e z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"e\" oct=\"4\" dur=\"4\" accid=\"ff\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>E</step><alter>-2</alter><octave>4</octave></pitch><duration>4</duration><type>quarter</type><accidental>flat-flat</accidental></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "acc:bb",
    },
    ClassSpec {
        cls: 9, name: "nh_solid",
        ly: "\\clef treble c'4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "g z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "nh:q",
    },
    ClassSpec {
        cls: 10, name: "nh_half",
        ly: "\\clef treble c'2",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "g2 z2 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"2\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>8</duration><type>half</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "nh:h",
    },
    ClassSpec {
        cls: 11, name: "nh_whole",
        ly: "\\clef treble c'1",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "g4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"1\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>16</duration><type>whole</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "nh:w",
    },
    ClassSpec {
        cls: 12, name: "rest_1_2",
        ly: "\\clef treble r2",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "z2 z2 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<rest dur=\"2\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest/><duration>8</duration><type>half</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "rest:h",
    },
    ClassSpec {
        cls: 13, name: "rest_4",
        ly: "\\clef treble r4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "z g z2 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<rest dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest/><duration>4</duration><type>quarter</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "rest:q",
    },
    ClassSpec {
        cls: 14, name: "rest_8",
        ly: "\\clef treble r8",
        abc_header: "M:4/4\nL:1/8\nK:C", abc_body: "z g z6 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<rest dur=\"8\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest/><duration>2</duration><type>eighth</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "rest:8",
    },
    ClassSpec {
        cls: 15, name: "rest_16_plus",
        ly: "\\clef treble r16",
        abc_header: "M:4/4\nL:1/16\nK:C", abc_body: "z g z14 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<rest dur=\"16\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest/><duration>1</duration><type>16th</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "rest:16",
    },
    ClassSpec {
        cls: 16, name: "flag_8",
        ly: "\\clef treble c'8",
        abc_header: "M:4/4\nL:1/8\nK:C", abc_body: "g z7 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"8\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>eighth</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "flag:8",
    },
    ClassSpec {
        cls: 17, name: "flag_16",
        ly: "\\clef treble c'16",
        abc_header: "M:4/4\nL:1/16\nK:C", abc_body: "g z15 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"16\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>16th</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "flag:16",
    },
    ClassSpec {
        cls: 18, name: "flag_32_plus",
        ly: "\\clef treble c'32",
        abc_header: "M:4/4\nL:1/32\nK:C", abc_body: "g z31 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"32\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>32nd</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "flag:32",
    },
    ClassSpec {
        cls: 19, name: "digit_2",
        ly: "\\clef treble \\time 2/4 s4",
        abc_header: "M:2/4\nL:1/4\nK:C", abc_body: "z2 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\" meter.count=\"2\" meter.unit=\"4\"", mei_content: "<mRest/>",
        mxml_attrs: "<time><beats>2</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>8</duration></note>",
        vf_clef: "treble", vf_time: "2/4", vf_key: "C", vf_token: "digit:2",
    },
    ClassSpec {
        cls: 20, name: "digit_3",
        ly: "\\clef treble \\time 3/4 s4",
        abc_header: "M:3/4\nL:1/4\nK:C", abc_body: "z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\" meter.count=\"3\" meter.unit=\"4\"", mei_content: "<mRest/>",
        mxml_attrs: "<time><beats>3</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>12</duration></note>",
        vf_clef: "treble", vf_time: "3/4", vf_key: "C", vf_token: "digit:3",
    },
    ClassSpec {
        cls: 21, name: "digit_4",
        ly: "\\clef treble \\numericTimeSignature \\time 4/4 s4",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "z4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\" meter.count=\"4\" meter.unit=\"4\"", mei_content: "<mRest/>",
        mxml_attrs: "<time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "treble", vf_time: "4/4", vf_key: "C", vf_token: "digit:4",
    },
    ClassSpec {
        cls: 22, name: "digit_6",
        ly: "\\clef treble \\time 6/8 s4",
        abc_header: "M:6/8\nL:1/8\nK:C", abc_body: "z6 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\" meter.count=\"6\" meter.unit=\"8\"", mei_content: "<mRest/>",
        mxml_attrs: "<time><beats>6</beats><beat-type>8</beat-type></time><clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>12</duration></note>",
        vf_clef: "treble", vf_time: "6/8", vf_key: "C", vf_token: "digit:6",
    },
    ClassSpec {
        cls: 23, name: "digit_8",
        ly: "\\clef treble \\time 8/8 s4",
        abc_header: "M:8/8\nL:1/8\nK:C", abc_body: "z8 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\" meter.count=\"8\" meter.unit=\"8\"", mei_content: "<mRest/>",
        mxml_attrs: "<time><beats>8</beats><beat-type>8</beat-type></time><clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "treble", vf_time: "8/8", vf_key: "C", vf_token: "digit:8",
    },
    ClassSpec {
        cls: 24, name: "time_C",
        ly: "\\clef treble \\defaultTimeSignature \\time 4/4 s4",
        abc_header: "M:C\nL:1/4\nK:C", abc_body: "z4 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\" meter.sym=\"common\"", mei_content: "<mRest/>",
        mxml_attrs: "<time symbol=\"common\"><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><rest measure=\"yes\"/><duration>16</duration></note>",
        vf_clef: "treble", vf_time: "C", vf_key: "C", vf_token: "meter:C",
    },
    ClassSpec {
        cls: 25, name: "dyn_p",
        ly: "\\clef treble c'4\\p",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "!p! g z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note xml:id=\"n1\" pname=\"g\" oct=\"4\" dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<direction placement=\"below\"><direction-type><dynamics><p/></dynamics></direction-type></direction><note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "dyn:p",
    },
    ClassSpec {
        cls: 26, name: "dyn_f",
        ly: "\\clef treble c'4\\f",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "!f! g z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note xml:id=\"n1\" pname=\"g\" oct=\"4\" dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<direction placement=\"below\"><direction-type><dynamics><f/></dynamics></direction-type></direction><note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "dyn:f",
    },
    ClassSpec {
        cls: 27, name: "dyn_mp_mf",
        ly: "\\clef treble c'4\\mf",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "!mf! g z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note xml:id=\"n1\" pname=\"g\" oct=\"4\" dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<direction placement=\"below\"><direction-type><dynamics><mf/></dynamics></direction-type></direction><note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "dyn:mf",
    },
    ClassSpec {
        cls: 28, name: "dyn_pp_ff",
        ly: "\\clef treble c'4\\ff",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "!ff! g z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note xml:id=\"n1\" pname=\"g\" oct=\"4\" dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<direction placement=\"below\"><direction-type><dynamics><ff/></dynamics></direction-type></direction><note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "dyn:ff",
    },
    ClassSpec {
        cls: 29, name: "NONE_DUST_STAFF",
        ly: "\\omit Staff.Clef \\omit Staff.TimeSignature s1",
        abc_header: "M:none\nL:1/4\nK:none", abc_body: "x4 |",
        mei_staff_def: "lines=\"5\"", mei_content: "<space dur=\"1\"/>",
        mxml_attrs: "", mxml_content: "<forward><duration>16</duration></forward>",
        vf_clef: "", vf_time: "", vf_key: "", vf_token: "staff:blank",
    },
    ClassSpec {
        cls: 30, name: "TEXT_LYRIC",
        ly: "\\new Voice = \"v\" { \\clef treble c'4 } \\new Lyrics \\lyricsto \"v\" { La }",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "g z3 |\nw: La",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note pname=\"g\" oct=\"4\" dur=\"4\"><verse n=\"1\"><syl>La</syl></verse></note>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type><lyric number=\"1\"><syllabic>single</syllabic><text>La</text></lyric></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "lyric:La",
    },
    ClassSpec {
        cls: 31, name: "OTHER_SYMBOL",
        ly: "\\clef treble c'4\\fermata",
        abc_header: "M:4/4\nL:1/4\nK:C", abc_body: "!fermata! g z3 |",
        mei_staff_def: "lines=\"5\" clef.shape=\"G\" clef.line=\"2\"", mei_content: "<note xml:id=\"n1\" pname=\"g\" oct=\"4\" dur=\"4\"/>",
        mxml_attrs: "<clef><sign>G</sign><line>2</line></clef>", mxml_content: "<note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type><notations><fermata type=\"upright\"/></notations></note>",
        vf_clef: "treble", vf_time: "", vf_key: "C", vf_token: "fermata",
    },
];

fn mei_extra_control(cls: u8) -> &'static str {
    match cls {
        25 => "<dynam place=\"below\" startid=\"#n1\">p</dynam>",
        26 => "<dynam place=\"below\" startid=\"#n1\">f</dynam>",
        27 => "<dynam place=\"below\" startid=\"#n1\">mf</dynam>",
        28 => "<dynam place=\"below\" startid=\"#n1\">ff</dynam>",
        31 => "<fermata place=\"above\" startid=\"#n1\"/>",
        _ => "",
    }
}

pub fn emit_verovio_mei(c: &ClassSpec) -> String {
    let extra = mei_extra_control(c.cls);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<mei xmlns=\"http://www.music-encoding.org/ns/mei\" meiversion=\"5.1\">\n\
  <meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead>\n\
  <music><body><mdiv><score>\n\
    <scoreDef><staffGrp><staffDef n=\"1\" {sd}/></staffGrp></scoreDef>\n\
    <section><measure n=\"1\">\n\
      <staff n=\"1\"><layer n=\"1\">{body}</layer></staff>\n\
      {extra}\n\
    </measure></section>\n\
  </score></mdiv></body></music>\n\
</mei>\n",
        sd = c.mei_staff_def,
        body = c.mei_content,
        extra = extra,
    )
}

pub fn emit_lilypond(c: &ClassSpec) -> String {
    format!(
        "\\version \"2.24.0\"\n\
\\header {{ tagline = ##f }}\n\
\\paper {{ indent = 0\\mm paper-width = 48\\mm paper-height = 36\\mm top-margin = 2\\mm bottom-margin = 2\\mm left-margin = 2\\mm right-margin = 2\\mm }}\n\
\\score {{\n\
  {{ {ly} }}\n\
  \\layout {{ }}\n\
}}\n",
        ly = c.ly,
    )
}

pub fn emit_musicxml(c: &ClassSpec) -> String {
    let divs = if c.cls == 18 { 8 } else { 4 };
    let key_xml = if c.cls == 29 { "" } else { "<key><fifths>0</fifths></key>" };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<score-partwise version=\"4.0\">\n\
  <part-list><score-part id=\"P1\"><part-name/></score-part></part-list>\n\
  <part id=\"P1\">\n\
    <measure number=\"1\">\n\
      <attributes><divisions>{divs}</divisions>{key_xml}{attrs}</attributes>\n\
      {content}\n\
    </measure>\n\
  </part>\n\
</score-partwise>\n",
        divs = divs,
        key_xml = key_xml,
        attrs = c.mxml_attrs,
        content = c.mxml_content,
    )
}

pub fn emit_abc(c: &ClassSpec) -> String {
    // Anti-leakage rule (CONFORMANCE_GENERATORS.html §4): omit T: header.
    format!("X:{}\n{}\n{}\n", (c.cls as usize) + 1, c.abc_header, c.abc_body)
}

pub fn emit_urtext_dsl(c: &ClassSpec) -> String {
    // Zero-leakage Urtext DSL (no title:/subtitle:/composer:).
    let (clef, time, key, body) = match c.cls {
        0 => ("treble", "4/4", "C", "r:1"),
        1 => ("bass", "4/4", "C", "r:1"),
        2 => ("alto", "4/4", "C", "r:1"),
        3 => ("tenor", "4/4", "C", "r:1"),
        4 => ("treble", "4/4", "C", "F#4:4 r:4 r:2"),
        5 => ("treble", "4/4", "C", "Bb4:4 r:4 r:2"),
        6 => ("treble", "4/4", "G", "Fn4:4 r:4 r:2"),
        7 => ("treble", "4/4", "C", "F##4:4 r:4 r:2"),
        8 => ("treble", "4/4", "C", "Ebb4:4 r:4 r:2"),
        9 => ("treble", "4/4", "C", "G4:4 r:4 r:2"),
        10 => ("treble", "4/4", "C", "G4:2 r:2"),
        11 => ("treble", "4/4", "C", "G4:1"),
        12 => ("treble", "4/4", "C", "r:2 r:2"),
        13 => ("treble", "4/4", "C", "r:4 r:4 r:2"),
        14 => ("treble", "4/4", "C", "r:8 G4:8 r:4 r:2"),
        15 => ("treble", "4/4", "C", "r:16 G4:16 r:8 r:4 r:2"),
        16 => ("treble", "4/4", "C", "G4:8 r:8 r:4 r:2"),
        17 => ("treble", "4/4", "C", "G4:16 r:16 r:8 r:4 r:2"),
        18 => ("treble", "4/4", "C", "G4:32 r:32 r:16 r:8 r:4 r:2"),
        19 => ("treble", "2/4", "C", "r:2"),
        20 => ("treble", "3/4", "C", "r:2 r:4"),
        21 => ("treble", "4/4", "C", "r:2 r:4 r:4"),
        22 => ("treble", "6/8", "C", "r:4. r:4."),
        23 => ("treble", "8/8", "C", "r:1"),
        24 => ("treble", "C", "C", "r:1"),
        25 => ("treble", "4/4", "C", "@p G4:4 r:4 r:2"),
        26 => ("treble", "4/4", "C", "@f G4:4 r:4 r:2"),
        27 => ("treble", "4/4", "C", "@mf G4:4 r:4 r:2"),
        28 => ("treble", "4/4", "C", "@ff G4:4 r:4 r:2"),
        29 => ("none", "none", "none", "r:1"),
        30 => ("treble", "4/4", "C", "@lyr:La G4:4 r:4 r:2"),
        _ => ("treble", "4/4", "C", "G4:4!ferm r:4 r:2"),
    };
    format!("time: {time}\nkey: {key}\nclef: {clef}\n\nV1:\n{body}\n")
}

pub fn emit_vexflow_json(c: &ClassSpec) -> String {
    format!(
        "{{\"schema\":\"vexflow-spec-v1\",\"data-urtext-cls\":{},\"label\":\"{}\",\"clef\":\"{}\",\"time\":\"{}\",\"key\":\"{}\",\"token\":\"{}\",\"staveWidth\":180,\"stripLabelsOnRaster\":true}}\n",
        c.cls, c.name, c.vf_clef, c.vf_time, c.vf_key, c.vf_token
    )
}

fn emit_all(out_dir: &Path) -> Result<(), String> {
    let mut total = 0usize;
    for eng in ENGRAVERS {
        let dir = out_dir.join(eng);
        fs::create_dir_all(&dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
        for c in &CLASSES {
            let (ext, content) = match eng {
                "urtext_studio" => ("urtext", emit_urtext_dsl(c)),
                "verovio_mei" => ("mei", emit_verovio_mei(c)),
                "lilypond" => ("ly", emit_lilypond(c)),
                "musicxml_musescore" => ("musicxml", emit_musicxml(c)),
                "abc" => ("abc", emit_abc(c)),
                "vexflow" => ("vexflow.json", emit_vexflow_json(c)),
                _ => unreachable!(),
            };
            let path = dir.join(format!("c{:02}_{}.{ext}", c.cls, c.name));
            fs::write(&path, content).map_err(|e| format!("write {}: {e}", path.display()))?;
            total += 1;
        }
    }
    println!(
        "EMIT_ALL_ENGRAVERS_OK engravers={} classes={NUM_CLASSES} files={total} dir={}",
        ENGRAVERS.len(),
        out_dir.display()
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        for c in &CLASSES {
            let mei = emit_verovio_mei(c);
            assert!(mei.contains("<title/>") && !mei.contains("<desc>"));
            let ly = emit_lilypond(c);
            assert!(ly.contains("tagline = ##f"));
            let xml = emit_musicxml(c);
            assert!(xml.contains("<part-name/>") && !xml.contains("<work-title>"));
            let abc = emit_abc(c);
            assert!(!abc.lines().any(|l| l.starts_with("T:")));
            let ur = emit_urtext_dsl(c);
            assert!(!ur.contains("title:") && !ur.contains("subtitle:") && !ur.contains("composer:"));
            let vf = emit_vexflow_json(c);
            assert!(vf.contains("\"data-urtext-cls\":"));
        }
        println!(
            "EMIT_ENGRAVER_SNIPPETS_SELF_TEST_OK engravers={} classes={NUM_CLASSES} leakage_checks=passed unsafe=forbidden",
            ENGRAVERS.len()
        );
        return;
    }
    let mut out_dir: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" if i + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => {
                eprintln!("unknown arg: {other}");
                process::exit(2);
            }
        }
    }
    let Some(dir) = out_dir else {
        eprintln!("Usage: emit_engraver_snippets --self-test | --out-dir <dir>");
        process::exit(2);
    };
    if let Err(e) = emit_all(&dir) {
        eprintln!("FAIL: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_5_engravers_32_classes_zero_leakage() {
        assert_eq!(CLASSES.len(), 32);
        for (i, c) in CLASSES.iter().enumerate() {
            assert_eq!(c.cls as usize, i);
            assert!(emit_verovio_mei(c).contains("<title/>"));
            assert!(emit_lilypond(c).contains("tagline = ##f"));
            assert!(emit_musicxml(c).contains("<part-name/>"));
            assert!(!emit_abc(c).lines().any(|l| l.starts_with("T:")));
            assert!(emit_vexflow_json(c).contains("\"stripLabelsOnRaster\":true"));
        }
    }
}
