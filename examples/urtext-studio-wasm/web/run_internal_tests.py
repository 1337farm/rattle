#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""Wave 21: Adapted Internal-Logic, Parser, Transposition, Skyline, WASM/MIDI & SVG-Backend Test Suite.

Adapts LilyPond's internal/Scheme, MIDI, converter/parser, and SVG-backend regression domains
to Urtext Studio's real live JS + Rattle WASM runtime inside headless Chrome over pure CDP.
"""

import asyncio
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
import xml.etree.ElementTree as ET

import websockets

INDEX_HTML = Path(__file__).resolve().parent / "index.html"


def find_chrome() -> str:
    env_bin = os.environ.get("CHROME_BIN")
    if env_bin and shutil.which(env_bin):
        return env_bin
    for candidate in ("google-chrome", "chromium", "chromium-browser", "/usr/bin/google-chrome", "/usr/bin/chromium"):
        found = shutil.which(candidate)
        if found:
            return found
    raise FileNotFoundError("No Chrome/Chromium binary found")


class CDP:
    def __init__(self, ws):
        self.ws = ws
        self._id = 1
        self._pending = {}
        self.errors = []
        self._task = asyncio.create_task(self._read())

    async def _read(self):
        try:
            async for raw in self.ws:
                msg = json.loads(raw)
                if "id" in msg and msg["id"] in self._pending:
                    fut = self._pending.pop(msg["id"])
                    if not fut.done():
                        if "error" in msg:
                            fut.set_exception(RuntimeError(str(msg["error"])))
                        else:
                            fut.set_result(msg.get("result", {}))
                elif msg.get("method") == "Runtime.exceptionThrown":
                    self.errors.append(str(msg.get("params", {})))
        except websockets.ConnectionClosed:
            pass

    async def send(self, method, params=None, sid=None):
        mid = self._id
        self._id += 1
        payload = {"id": mid, "method": method}
        if params:
            payload["params"] = params
        if sid:
            payload["sessionId"] = sid
        fut = asyncio.get_running_loop().create_future()
        self._pending[mid] = fut
        await self.ws.send(json.dumps(payload))
        return await fut

    async def eval(self, expr, sid):
        res = await self.send("Runtime.evaluate", {"expression": expr, "returnByValue": True, "awaitPromise": True}, sid=sid)
        if "exceptionDetails" in res:
            raise RuntimeError(f"JS eval exception: {res['exceptionDetails']}")
        return res.get("result", {}).get("value")

    async def close(self):
        self._task.cancel()


JS_TEST_RUNNER = r"""
(() => {
  const A = window.__urtextAudit;
  const results = [];
  const test = (group, name, fn) => {
    try {
      const ok = fn();
      if (!ok) throw new Error('assertion returned falsy');
      results.push({ group, name, ok: true });
    } catch (err) {
      results.push({ group, name, ok: false, error: String(err && err.message ? err.message : err) });
    }
  };

  // === GROUP 1: PARSER & ERROR-RECOVERY (LP parser / abc2ly / lexer domain) ===
  test('parser', 'parses_basic_4_4_score', () => {
    const s = A.parseScoreDSL('title: T\ntime: 4/4\nkey: C\nV1:\nC4:4 D4:4 E4:4 F4:4 ||');
    return s.errors.length === 0 && s.measureCount === 1 && s.v1.measures[0].length === 4 && Math.abs(s.totalBeats - 4) < 1e-6;
  });
  test('parser', 'recovers_gracefully_from_invalid_token', () => {
    const s = A.parseScoreDSL('title: Bad\ntime: 4/4\nkey: C\nV1:\nC4:4 INVALID_TOK G4:2 ||');
    return s.errors.length >= 1 && s.v1.measures[0].length === 2;
  });
  test('parser', 'recovers_from_invalid_time_sig', () => {
    const s = A.parseScoreDSL('title: BadTS\ntime: notatime\nkey: C\nV1:\nC4:1 ||');
    return s.errors.length >= 1 && s.meta.timeNum === 4 && s.meta.timeDen === 4;
  });
  test('parser', 'parses_all_durations_breve_to_64th_and_double_dots', () => {
    const durs = ['0', '0.', '1', '1.', '1..', '2', '2.', '2..', '4', '4.', '4..', '8', '8.', '8..', '16', '16.', '16..', '32', '32.', '64', '64.', '4t', '8t', '16t', '32t'];
    return durs.every(d => typeof A.DUR_MAP[d] === 'number' && A.DUR_MAP[d] > 0);
  });
  test('parser', 'double_dot_exact_ratio_1_75x', () => {
    return Math.abs(A.DUR_MAP['4..'] - 1.75) < 1e-9 && Math.abs(A.DUR_MAP['2..'] - 3.5) < 1e-9 && Math.abs(A.DUR_MAP['8..'] - 0.875) < 1e-9;
  });
  test('parser', 'arbitrary_tuplet_5_4_beats_exact_sum', () => {
    const s = A.parseScoreDSL('time: 4/4\nV1:\n@tup:5:4 C4:16 D4:16 E4:16 F4:16 G4:16 @tup:end A4:2. ||');
    return s.errors.length === 0 && Math.abs(s.totalBeats - 4.0) < 1e-6;
  });
  test('parser', 'arbitrary_tuplet_7_4_beats_exact_sum', () => {
    const s = A.parseScoreDSL('time: 4/4\nV1:\n@tup:7:4 C4:16 D4:16 E4:16 F4:16 G4:16 A4:16 B4:16 @tup:end C5:2. ||');
    return s.errors.length === 0 && Math.abs(s.totalBeats - 4.0) < 1e-6;
  });
  test('parser', 'parses_4_staff_orchestral_v1_to_v4', () => {
    const s = A.parseScoreDSL('clefs: treble,treble,alto,bass\nparts: Vln. I,Vln. II,Vla.,Vc.\nV1:\nC5:1 ||\nV2:\nG4:1 ||\nV3:\nE4:1 ||\nV4:\nC3:1 ||');
    return s.errors.length === 0 && s.v1 && s.v2 && s.v3 && s.v4 && s.meta.clefs.length === 4 && s.meta.parts.length === 4;
  });
  test('parser', 'parses_double_sharps_and_double_flats', () => {
    const ti = A.computeTransposition('C', 0);
    const fxx = A.parseNotePitch('F##4', ti);
    const bbb = A.parseNotePitch('Bbb4', ti);
    return fxx && fxx.midi === 67 && fxx.acc === 2 && bbb && bbb.midi === 69 && bbb.acc === -2;
  });
  test('parser', 'parses_chords_sorted_ascending_by_midi', () => {
    const s = A.parseScoreDSL('V1:\n[G4,C4,E4]:4 ||');
    const ps = s.v1.measures[0][0].pitches;
    return ps.length === 3 && ps[0].midi < ps[1].midi && ps[1].midi < ps[2].midi;
  });
  test('parser', 'parses_slurs_and_ties_independently', () => {
    const s = A.parseScoreDSL('V1:\n( C4:4 D4:4~ | D4:4 E4:4 ) ||');
    return s.v1.slurs.length === 1 && s.v1.slurs[0].noteIds.length === 4 && s.v1.measures[0][1].tieOut === true;
  });
  test('parser', 'parses_all_wave17_19_directives_cleanly', () => {
    const s = A.parseScoreDSL('clef: perc1\nV1:\n@volta:1.,2. @stk:R @grid:C:x32010 @harp:000/0000 @uc C5:4!tri C5:4!rslash C5:2!lv ||');
    const ev0 = s.v1.measures[0][0];
    return s.errors.length === 0 && s.measureMeta[0].volta === '1.,2.' && ev0.sticking === 'R' && ev0.chordGrid === 'C:x32010' && ev0.harpDiagram === '000/0000' && ev0.pedal === 'una corda';
  });

  // === GROUP 2: PITCH, CLEF & CIRCLE-OF-FIFTHS TRANSPOSITION ALGEBRA ===
  test('pitch', 'middle_c_staff_pos_across_all_clefs', () => {
    const c4 = 28; // C4 diatonic
    return A.diatonicToStaffPos(c4, 'treble') === -2 &&
           A.diatonicToStaffPos(c4, 'bass') === 10 &&
           A.diatonicToStaffPos(c4, 'alto') === 4 &&
           A.diatonicToStaffPos(c4, 'tenor') === 6 &&
           A.diatonicToStaffPos(c4, 'treble8vb') === 5 &&
           A.diatonicToStaffPos(c4, 'perc1') === 4;
  });
  test('pitch', 'transposition_exact_semitone_shift_all_12_keys', () => {
    for (let st = -6; st <= 6; st++) {
      const s0 = A.parseScoreDSL('key: C\nV1:\nC4:4 E4:4 G4:4 B4:4 ||', 0);
      const s1 = A.parseScoreDSL('key: C\nV1:\nC4:4 E4:4 G4:4 B4:4 ||', st);
      for (let i = 0; i < 4; i++) {
        if (s1.v1.measures[0][i].pitches[0].midi !== s0.v1.measures[0][i].pitches[0].midi + st) return false;
      }
    }
    return true;
  });
  test('pitch', 'transposition_roundtrip_all_15_keys', () => {
    const keys = Object.keys(A.KEY_SIGS);
    for (const k of keys) {
      for (const st of [-5, -2, 2, 5, 7]) {
        const tiFwd = A.computeTransposition(k, st);
        const tiBack = A.computeTransposition(tiFwd.targetKey.name, -st);
        const p0 = A.parseNotePitch('C4', A.computeTransposition(k, 0));
        const p1 = A.parseNotePitch('C4', tiFwd);
        if (p1.midi !== p0.midi + st) return false;
        const asciiName = p1.spelledName.replace(/𝄪/g, '##').replace(/𝄫/g, 'bb').replace(/♯/g, '#').replace(/♭/g, 'b');
        const pBack = A.parseNotePitch(asciiName, tiBack);
        if (pBack.midi !== p0.midi) return false;
      }
    }
    return true;
  });
  test('pitch', 'chord_symbol_transposition_preserves_slash_bass', () => {
    const s = A.parseScoreDSL('key: C\nV1:\n@ch:Cmaj7/E C4:2 @ch:G7/B D4:2 ||', 2);
    return s.v1.measures[0][0].chordSym === 'Dmaj7/F#' && s.v1.measures[0][1].chordSym === 'A7/C#';
  });
  test('pitch', 'midi_to_freq_a4_440_and_octave_doubling', () => {
    return Math.abs(A.midiToFreq(69) - 440.0) < 1e-9 &&
           Math.abs(A.midiToFreq(81) - 880.0) < 1e-9 &&
           Math.abs(A.midiToFreq(57) - 220.0) < 1e-9 &&
           Math.abs(A.midiToFreq(60) - 261.6255653) < 1e-4;
  });

  // === GROUP 3: PAGE PIXEL GUARD, SKYLINE & COLLISION GEOMETRY ===
  test('geometry', 'page_pixel_guard_detects_overlapping_rects', () => {
    const pg = new A.PagePixelGuard(80, 100);
    pg.addRect(10, 10, 20, 20, 'note');
    return pg.countPixelOverlap(15, 15, 25, 25, 0) > 0 && pg.countPixelOverlap(30, 30, 40, 40, 0) === 0;
  });
  test('geometry', 'page_pixel_guard_resolveTextY_dodges_obstacle', () => {
    const pg = new A.PagePixelGuard(80, 100);
    pg.addRect(20, 20, 35, 26, 'note');
    const res = pg.resolveTextY('mf', 27, 23, 1.4, 'middle', true, { dir: -1, minY: 4, maxY: 30, padSp: 0.25, haloPx: 1 });
    return res.y < 20.0;
  });
  test('geometry', 'page_pixel_guard_ellipse_and_segment_rasterization', () => {
    const pg = new A.PagePixelGuard(80, 100);
    pg.addEllipse(40, 40, 1.0, 0.5, 'note');
    pg.addSegment(10, 50, 30, 50, 0.25, 'beam');
    return pg.countPixelOverlap(39.5, 39.8, 40.5, 40.2, 0) > 0 && pg.countPixelOverlap(18, 49.5, 22, 50.5, 0) > 0;
  });
  test('geometry', 'viterbi_guitar_fretting_valid_frets_and_capo', () => {
    const s = A.parseScoreDSL('instrument: guitar\nclef: treble8vb\nV1:\nE3:4 G3:4 B3:4 E4:4 ||');
    A.solveGuitarFretting(s.v1.measures, 0);
    const ok0 = s.v1.measures[0].every(ev => ev.tabFrets && ev.tabFrets.length === 1 && ev.tabFrets[0].fret >= 0 && ev.tabFrets[0].fret <= 20);
    A.solveGuitarFretting(s.v1.measures, 2);
    const ok2 = s.v1.measures[0].every(ev => ev.tabFrets && ev.tabFrets.length === 1 && ev.tabFrets[0].fret >= 0);
    return ok0 && ok2;
  });

  // === GROUP 4: RATTLE WASM REALIZATION & MIDI / PLAYBACK TIMELINE (LP midi/ domain) ===
  test('midi_wasm', 'realize_voice_returns_valid_perf_envelope', () => {
    const s = A.parseScoreDSL('V1:\n@ppp C4:4 @pp D4:4 @p E4:4 @mp F4:4 | @mf G4:4 @f A4:4 @ff B4:4 @fff C5:4 ||');
    const { realized, marks } = A.realizeVoiceWithRattleWasm(s.v1, 0, null);
    return realized.length === 8 && marks.length === 8 &&
      realized.every(n => n.perf && Number.isFinite(n.perf.dynGain) && n.perf.dynGain > 0 && n.perf.gate > 0);
  });
  test('midi_wasm', 'staccato_tenuto_legato_articulation_metadata_preserved', () => {
    const s = A.parseScoreDSL('V1:\nC4:4!stac D4:4 E4:4!ten ( F4:4 G4:4 ) ||');
    const { realized } = A.realizeVoiceWithRattleWasm(s.v1, 0, null);
    return realized.length === 5 && realized[0].articulation === 'stac' && realized[2].articulation === 'ten' &&
      realized[3].slurId !== null && realized[3].slurId === realized[4].slurId;
  });
  test('midi_wasm', 'accent_and_marcato_metadata_and_perf_valid', () => {
    const s = A.parseScoreDSL('V1:\n@mf C4:4 D4:4!acc E4:4!marc ||');
    const { realized } = A.realizeVoiceWithRattleWasm(s.v1, 0, null);
    return realized.length === 3 && realized[1].articulation === 'acc' && realized[2].articulation === 'marc' &&
      realized.every(n => n.perf && n.perf.attackScale > 0 && n.perf.brightness > 0);
  });
  test('midi_wasm', 'hairpin_crescendo_and_diminuendo_marks_captured', () => {
    const s = A.parseScoreDSL('V1:\n@p @< C4:4 D4:4 E4:4 @f F4:4 | @> G4:4 A4:4 B4:4 @p C5:4 ||');
    const { realized, marks } = A.realizeVoiceWithRattleWasm(s.v1, 0, null);
    return realized.length === 8 && marks.length >= 3 && realized.every(n => n.perf && Number.isFinite(n.perf.dynGain));
  });
  test('midi_wasm', 'tie_chains_preserve_total_beats_and_tieOut', () => {
    const s = A.parseScoreDSL('V1:\nC4:2~ C4:2 ||');
    const { realized } = A.realizeVoiceWithRattleWasm(s.v1, 0, null);
    const totalDur = realized.reduce((acc, n) => acc + n.beats, 0);
    return realized.length >= 1 && Math.abs(totalDur - 4.0) < 1e-6;
  });
  test('midi_wasm', 'orchestral_4voice_realization_all_voices_nonempty', () => {
    const s = A.parseScoreDSL('clefs: treble,treble,alto,bass\nV1:\nC5:2 E5:2 ||\nV2:\nG4:2 C5:2 ||\nV3:\nE4:2 G4:2 ||\nV4:\nC3:1 ||');
    const r1 = A.realizeVoiceWithRattleWasm(s.v1, 0, null).realized;
    const r2 = A.realizeVoiceWithRattleWasm(s.v2, 1, null).realized;
    const r3 = A.realizeVoiceWithRattleWasm(s.v3, 3, null).realized;
    const r4 = A.realizeVoiceWithRattleWasm(s.v4, 4, null).realized;
    return r1.length === 2 && r2.length === 2 && r3.length === 2 && r4.length === 1;
  });
  test('midi_wasm', 'beat_timeline_monotonic_on_engraved_score', () => {
    const s = A.parseScoreDSL('title: TL\ntime: 4/4\nkey: C\nV1:\nC4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 ||');
    A.engraver.engrave(s, { viewportWidth: 920 });
    const tl = A.engraver.beatTimeline;
    if (!tl || tl.length !== 2) return false;
    for (let i = 1; i < tl.length; i++) {
      if (!(tl[i].startBeat >= tl[i - 1].endBeat - 1e-6)) return false;
    }
    return tl[0].stops.every((st, idx, arr) => idx === 0 || (st.beat > arr[idx - 1].beat && st.x >= arr[idx - 1].x));
  });
  test('midi_wasm', 'grace_notes_and_arpeggio_realize_cleanly', () => {
    const s = A.parseScoreDSL('V1:\ngD4:8 C4:4 [C4,E4,G4]:2!arp ||');
    const { realized } = A.realizeVoiceWithRattleWasm(s.v1, 0, null);
    return realized.length === 2 && realized[0].graces && realized[0].graces.length === 1 && realized[1].pitches.length === 3 && realized[1].articulation === 'arp';
  });

  // === GROUP 5: SVG BACKEND, DETERMINISM & MULTI-THEME SERIALIZATION (LP other/ backend domain) ===
  test('svg_backend', 'all_3_paper_themes_render_zero_diagnostics', () => {
    const s = A.parseScoreDSL('title: Theme\nkey: G\nclef: grand\nV1:\n@mf G4:4 B4:4 D5:2 ||\nV2:\nG2:2 D3:2 ||');
    for (const th of ['cream', 'ivory', 'slate']) {
      A.engraver.engrave(s, { viewportWidth: 920, paperTheme: th });
      if ((A.engraver.diagnostics || []).length !== 0) return false;
    }
    return true;
  });
  test('svg_backend', 'engrave_output_is_byte_deterministic', () => {
    const s = A.parseScoreDSL('title: Det\nkey: D\nclefs: treble,treble,alto,bass\nparts: V1,V2,Vla,Vc\nV1:\nD5:8 E5:8 F#5:4 A5:2 ||\nV2:\nA4:2 D5:2 ||\nV3:\nF#4:2 A4:2 ||\nV4:\nD3:1 ||');
    A.engraver.engrave(s, { viewportWidth: 920 });
    const h1 = document.getElementById('pages-container').innerHTML;
    A.engraver.engrave(s, { viewportWidth: 920 });
    const h2 = document.getElementById('pages-container').innerHTML;
    return h1.length > 2000 && h1 === h2;
  });
  test('svg_backend', 'all_svg_numbers_finite_no_nan_or_infinity', () => {
    const s = A.parseScoreDSL('title: Finite\nkey: Eb\nclef: grand\nV1:\n@tup:5:4 Eb4:16 F4:16 G4:16 Ab4:16 Bb4:16 @tup:end C5:4.. D5:16 Eb5:4!lv ||\nV2:\n@harp:0-0/-000 @pedline Eb2:2 Bb2:2 @pedline* ||');
    A.engraver.engrave(s, { viewportWidth: 920 });
    const html = document.getElementById('pages-container').innerHTML;
    return !/\bNaN\b|\bInfinity\b|undefined/.test(html);
  });
  test('svg_backend', 'responsive_zoom_preserves_zero_diagnostics', () => {
    const s = A.parseScoreDSL('title: Zoom\nkey: F\nV1:\n@f F4:8 G4:8 A4:8 Bb4:8 C5:2 ||');
    for (const z of [0.75, 1.0, 1.35]) {
      A.engraver.engrave(s, { viewportWidth: 768, zoom: z });
      if ((A.engraver.diagnostics || []).length !== 0) return false;
    }
    return true;
  });
  test('svg_backend', 'guitar_views_both_std_tab_zero_diagnostics', () => {
    const s = A.parseScoreDSL('instrument: guitar\nclef: treble8vb\nV1:\n@grid:Am:x02210 A2:4 E3:4 A3:4 C4:4 ||');
    for (const gv of ['both', 'std', 'tab']) {
      A.engraver.engrave(s, { viewportWidth: 920, guitarView: gv });
      if ((A.engraver.diagnostics || []).length !== 0) return false;
    }
    return true;
  });

  // === WAVE 32: GOULD CH.10/14/16/17/19/20 & DUAL-SUITE UNIT COVERAGE ===
  test('parser', 'parses_percussion_mallet_and_changeover', () => {
    const s = A.parseScoreDSL('title: Perc\ntime: 4/4\nkey: C\nclef: perc\nV1:\n@mallet:yarn C5:4 @change:To_Vib. E5:4 G5:2 ||');
    return s.errors.length === 0 && s.v1.measures[0].length === 3;
  });
  test('parser', 'parses_3verse_lyrics_and_vocal_elision', () => {
    const s = A.parseScoreDSL('title: Hymn\ntime: 4/4\nkey: F\nclef: treble\nV1:\n@lyr:a^ve @lyr2:pa^ce @lyr3:lu^ce F4:4 A4:4 C5:2 ||');
    return s.errors.length === 0 && s.v1.measures[0].length === 3;
  });
  test('parser', 'parses_nested_tuplet_and_time_bracket', () => {
    const s = A.parseScoreDSL('title: Contemp\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@tbr:5s @tup:3:2 C4:4 @ntup:5:4 E4:8 G4:8 B4:8 @ntup:end C5:4 @tup:end @tbr:end @vturn ||');
    return s.errors.length === 0 && s.v1.measures[0].length === 5;
  });
  test('parser', 'parses_harp_enharmonic_and_divisi_trans', () => {
    const s = A.parseScoreDSL('title: Orch\ntime: 4/4\nkey: G\nclef: treble\nV1:\n@trans:Bb @henh:Db=C# @div G4:2 @unis B4:2 ||');
    return s.errors.length === 0 && s.v1.measures[0].length === 2;
  });
  test('parser', 'parses_stacked_articulations_and_aliases', () => {
    const s = A.parseScoreDSL('title: Stack\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4!stac!acc!ferm D4:4!stacc!accent!trill E4:2~ E4:2 ||');
    const m0 = s.v1.measures[0];
    const ok1 = m0[0].articulation === 'stac' && Array.isArray(m0[0].articulations) && m0[0].articulations.join(',') === 'stac,acc,ferm';
    const ok2 = m0[1].articulation === 'stac' && Array.isArray(m0[1].articulations) && m0[1].articulations.join(',') === 'stac,acc,tr';
    return s.errors.length === 0 && ok1 && ok2;
  });
  test('midi_wasm', 'multi_staff_grand_piano_realizes_both_staves_cleanly', () => {
    const s = A.parseScoreDSL('title: Piano\ntime: 4/4\nkey: C\nclefs: treble,bass\nV1:\nC5:4 E5:4 G5:4 E5:4 | F5:4 D5:4 C5:2 ||\nV2:\nC3:2 G3:2 | F3:4 G3:4 C3:2 ||');
    const r1 = A.realizeVoiceWithRattleWasm(s.v1, 0, null).realized;
    const r2 = A.realizeVoiceWithRattleWasm(s.v2, 1, null).realized;
    return s.errors.length === 0 && r1.length === 7 && r2.length === 5;
  });
  test('svg_backend', 'stacked_articulations_render_distinct_y_coordinates', () => {
    const s = A.parseScoreDSL('title: StackSVG\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4!stac!acc!ten!ferm E4:4 G4:2 ||');
    A.engraver.engrave(s, { viewportWidth: 920 });
    const root = document.getElementById('pages-container');
    const nodes = Array.from(root.querySelectorAll('[data-articulation][data-art-y]'));
    const byType = Object.fromEntries(nodes.map(n => [n.getAttribute('data-articulation'), parseFloat(n.getAttribute('data-art-y'))]));
    const need = ['stac', 'acc', 'ten', 'ferm'];
    if (!need.every(k => Number.isFinite(byType[k]))) return false;
    const ys = need.map(k => byType[k]).sort((a, b) => a - b);
    for (let i = 1; i < ys.length; i++) {
      if (ys[i] - ys[i - 1] < 0.45) return false;
    }
    return s.errors.length === 0 && (A.engraver.diagnostics || []).length === 0;
  });
  test('svg_backend', 'wave28_29_directives_emit_zero_diagnostics_and_finite_svg', () => {
    const s = A.parseScoreDSL('title: W2829\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@box:free @tbr:5s @div @trans:F @henh:Db=C# C4:4 E4:4 @boxend @tbr:end @unis @vturn G4:2 ||');
    A.engraver.engrave(s, { viewportWidth: 920 });
    const html = document.getElementById('pages-container').innerHTML;
    return (A.engraver.diagnostics || []).length === 0 && !/\bNaN\b|\bInfinity\b|undefined/.test(html);
  });
  test('svg_backend', 'square_and_diamond_noteheads_render_distinct_data_attrs', () => {
    const s = A.parseScoreDSL('title: Heads\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4!sq D4:4!diamond E4:2 ||');
    A.engraver.engrave(s, { viewportWidth: 920 });
    const root = document.getElementById('pages-container');
    return root.querySelectorAll('[data-notehead="square"]').length >= 1 && root.querySelectorAll('[data-notehead="diamond"]').length >= 1;
  });

  // Also return raw SVG markup of a complex 4-staff orchestral score for Python XML validity check
  const xmlScore = A.parseScoreDSL('title: XMLCheck\nkey: G\nclefs: treble,treble,alto,bass\nparts: Vln. I,Vln. II,Vla.,Vc.\nV1:\n@reh:A G4:4.. A4:16 B4:32 C5:32 D5:32 E5:32 D5:8 ||\nV2:\nD4:2 G4:2 ||\nV3:\nB3:2 D4:2 ||\nV4:\nG2:1 ||');
  A.engraver.engrave(xmlScore, { viewportWidth: 920 });
  const svgEl = document.querySelector('#pages-container svg');
  const svgXml = svgEl ? new XMLSerializer().serializeToString(svgEl) : '';

  return { results, svgXml };
})()
"""


async def main() -> int:
    chrome = find_chrome()
    tmpdir = tempfile.mkdtemp(prefix="urtext_internal_")
    cmd = [
        chrome, "--headless=new", "--remote-debugging-port=0",
        "--no-sandbox", "--disable-dev-shm-usage", "--disable-gpu",
        "--allow-file-access-from-files", "--disable-web-security",
        "--no-first-run", "--no-default-browser-check",
        f"--user-data-dir={tmpdir}", "about:blank",
    ]
    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, bufsize=1)
    ws_url = None
    assert proc.stderr is not None
    for line in proc.stderr:
        m = re.search(r"DevTools listening on (ws://\S+)", line)
        if m:
            ws_url = m.group(1)
            break
    if not ws_url:
        proc.terminate()
        shutil.rmtree(tmpdir, ignore_errors=True)
        raise RuntimeError("Failed to get CDP URL")

    try:
        async with websockets.connect(ws_url, max_size=32 * 1024 * 1024, proxy=None) as ws:
            cdp = CDP(ws)
            try:
                t = await cdp.send("Target.createTarget", {"url": "about:blank"})
                sid = (await cdp.send("Target.attachToTarget", {"targetId": t["targetId"], "flatten": True}))["sessionId"]
                await cdp.send("Page.enable", sid=sid)
                await cdp.send("Runtime.enable", sid=sid)
                await cdp.send("Page.navigate", {"url": INDEX_HTML.resolve().as_uri()}, sid=sid)

                for _ in range(200):
                    ready = await cdp.eval("Boolean(window.__urtextAudit && window.__urtextAudit.parseScoreDSL && document.querySelectorAll('#score-viewport svg').length > 0)", sid)
                    if ready:
                        break
                    await asyncio.sleep(0.05)

                payload = await cdp.eval(JS_TEST_RUNNER, sid)
                results = payload["results"]
                svg_xml = payload["svgXml"]

                # Python-side strict XML well-formedness check on exported SVG
                try:
                    root = ET.fromstring(svg_xml)
                    xml_ok = root.tag.endswith("svg") and len(list(root.iter())) > 40
                    results.append({"group": "svg_backend", "name": "strict_xml_etree_parse_valid_svg", "ok": xml_ok})
                except Exception as exc:
                    results.append({"group": "svg_backend", "name": "strict_xml_etree_parse_valid_svg", "ok": False, "error": str(exc)})

                # Static zero-rAF check across all JS/HTML files in web/
                web_dir = INDEX_HTML.parent
                raf_hits = []
                for f in list(web_dir.glob("*.html")) + list(web_dir.glob("*.js")) + list(web_dir.glob("*.mjs")):
                    txt = f.read_text(encoding="utf-8", errors="ignore")
                    if re.search(r"\brequestAnimationFrame\b|\bredrawRaf\b", txt):
                        raf_hits.append(f.name)
                results.append({"group": "architecture", "name": "zero_requestAnimationFrame_across_web_dir", "ok": len(raf_hits) == 0, "error": str(raf_hits) if raf_hits else None})
                missing_attr = [p.name for p in sorted(web_dir.glob("*.py")) if "LicenseRef-DanielWhite-Mandatory-Attribution-1.0" not in p.read_text(encoding="utf-8")]
                results.append({"group": "architecture", "name": "all_python_scripts_carry_mandatory_attribution_header", "ok": len(missing_attr) == 0, "error": str(missing_attr) if missing_attr else None})
                body_html = (web_dir / "src" / "02_body.html").read_text(encoding="utf-8")
                raw_glyph_hits = [ch for ch in ("\U0001d11e", "\u2669") if ch in body_html]
                results.append({"group": "architecture", "name": "no_raw_unicode_clef_or_quarter_in_ui_html", "ok": len(raw_glyph_hits) == 0, "error": str(raw_glyph_hits) if raw_glyph_hits else None})

                passed = sum(1 for r in results if r["ok"])
                failed = [r for r in results if not r["ok"]]
                print(f"=== WAVE 21 INTERNAL LOGIC & WASM/MIDI SUITE: {passed}/{len(results)} passed ({len(failed)} failed) ===")
                by_group = {}
                for r in results:
                    by_group.setdefault(r["group"], [0, 0])
                    by_group[r["group"]][1] += 1
                    if r["ok"]:
                        by_group[r["group"]][0] += 1
                for g, (p, tot) in by_group.items():
                    print(f"  [{g}] {p}/{tot} PASS")
                for f in failed:
                    print(f"  FAIL [{f['group']}] {f['name']}: {f.get('error')}")
                if cdp.errors:
                    print(f"  BROWSER ERRORS: {len(cdp.errors)}")
                    return 1
                return 0 if not failed else 1
            finally:
                await cdp.close()
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
