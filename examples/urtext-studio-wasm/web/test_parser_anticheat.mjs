// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Anti-cheat & fuzz verification suite for `web/src/js/03_parser.js` (`parseScoreDSL`)
// and `web/src/js/02_presets.js` (`PRESET_SCORES`).
// Verifies:
//   1. All repertoire presets parse with 0 errors and finite positive totalBeats.
//   2. `holly_and_ivy` defaults Staff 4 to Viola + Alto clef, preserves pitches when
//      switching Staff 4 to Bassoon + Bass clef, and has a 1-beat anacrusis pickup
//      at measure 0 leading into full 3/4 measure 1.
//   3. 200 seeded randomized valid & adversarial/malformed DSL strings never throw
//      uncaught exceptions, never produce NaN/Infinity totalBeats, and parse
//      deterministically across repeated invocations.
//   4. Pure relational output invariant: parser AST never fabricates pixel coordinates.

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const JS_DIR = path.join(HERE, "src", "js");

async function loadParserBundle() {
  const preamble = (await fsp
    .readFile(path.join(JS_DIR, "00_preamble.js"), "utf8"))
    .replace(/^import\s+.*?;\s*\n/, "")
    .replace(/\(\(\)\s*=>\s*\{/, "");
  const constants = await fsp.readFile(path.join(JS_DIR, "01_constants.js"), "utf8");
  const presets = await fsp.readFile(path.join(JS_DIR, "02_presets.js"), "utf8");
  const parser = await fsp.readFile(path.join(JS_DIR, "03_parser.js"), "utf8");

  const code = `
    'use strict';
    const urtextWasm = null;
    ${preamble}
    ${constants}
    ${presets}
    ${parser}
    globalThis.__URTEXT_EXPORTS__ = { PRESET_SCORES, parseScoreDSL, parseNotePitch };
  `;
  const sandbox = {
    console,
    Math,
    Number,
    String,
    Array,
    Object,
    Map,
    Set,
    RegExp,
    JSON,
    Boolean,
    parseInt,
    parseFloat,
    isNaN,
    isFinite,
    document: { createElementNS: () => ({ setAttribute() {}, appendChild() {} }) },
  };
  sandbox.globalThis = sandbox;
  vm.runInNewContext(code, sandbox, { filename: "urtext_parser_bundle.js" });
  return sandbox.__URTEXT_EXPORTS__;
}

const { PRESET_SCORES, parseScoreDSL, parseNotePitch } = await loadParserBundle();

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log(`PASS: ${name}`);
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

test("1. All repertoire presets parse cleanly with 0 errors and deterministic ASTs", () => {
  const keys = Object.keys(PRESET_SCORES);
  assert.ok(keys.length >= 5, `Expected >= 5 presets, got ${keys.length}`);
  for (const key of keys) {
    const dsl = PRESET_SCORES[key].dsl;
    const a = parseScoreDSL(dsl);
    const b = parseScoreDSL(dsl);
    assert.equal(a.errors.length, 0, `Preset ${key} had parse errors: ${JSON.stringify(a.errors)}`);
    assert.ok(Number.isFinite(a.totalBeats) && a.totalBeats > 0, `Preset ${key} invalid totalBeats=${a.totalBeats}`);
    assert.ok(a.measureCount >= 1, `Preset ${key} has 0 measures`);
    assert.equal(JSON.stringify(a), JSON.stringify(b), `Non-deterministic parse on preset ${key}`);
  }
});

test("2. holly_and_ivy: 4-staff Viola/Alto default, Bassoon/Bass pitch-preserving switch, and pickup m0 -> full m1", () => {
  const dsl = PRESET_SCORES.holly_and_ivy.dsl;
  const score = parseScoreDSL(dsl);
  assert.equal(score.errors.length, 0);
  assert.deepEqual(Array.from(score.meta.parts), ["Violin I", "Violin II", "Violin III", "Viola"]);
  assert.deepEqual(Array.from(score.meta.clefs), ["treble", "treble", "treble", "alto"]);
  assert.equal(score.meta.timeNum, 3);
  assert.equal(score.meta.timeDen, 4);
  assert.ok(score.v1 && score.v2 && score.v3 && score.v4, "holly_and_ivy must populate all 4 voices");

  // Pickup (anacrusis) check: measure 0 has 1 beat (< 3 beats), measure 1 is first full 3-beat measure
  const sumBeats = (evs) => evs.reduce((acc, e) => acc + (Number.isFinite(e.beats) ? e.beats : 0), 0);
  const m0Beats = sumBeats(score.v1.measures[0]);
  const m1Beats = sumBeats(score.v1.measures[1]);
  assert.equal(m0Beats, 1, `Expected 1-beat pickup at m0, got ${m0Beats}`);
  assert.equal(m1Beats, 3, `Expected full 3-beat measure 1, got ${m1Beats}`);

  // Switching Staff 4 to Bassoon + Bass clef preserves exact MIDI pitches in V4
  const switchedDsl = dsl
    .replace("parts: Violin I, Violin II, Violin III, Viola", "parts: Violin I, Violin II, Violin III, Bassoon")
    .replace("instruments: violin, violin, violin, viola", "instruments: violin, violin, violin, bassoon")
    .replace("clefs: treble, treble, treble, alto", "clefs: treble, treble, treble, bass");
  const switched = parseScoreDSL(switchedDsl);
  assert.equal(switched.errors.length, 0);
  assert.deepEqual(Array.from(switched.meta.clefs), ["treble", "treble", "treble", "bass"]);
  const getMidis = (m) => m.flat().flatMap((e) => (Array.isArray(e.pitches) ? e.pitches.map((n) => n.midi) : (Number.isFinite(e.midi) ? [e.midi] : [])));
  const v4MidisOrig = getMidis(score.v4.measures);
  const v4MidisSwitched = getMidis(switched.v4.measures);
  assert.ok(v4MidisOrig.length > 10, "Expected V4 notes in holly_and_ivy");
  assert.deepEqual(v4MidisSwitched, v4MidisOrig, "Clef switch corrupted V4 MIDI pitches");
});

test("3. Double-sharp canonicalization (`x` === `##`) and double-flat (`bb`) pitch math", () => {
  const fx = parseNotePitch("Fx4", { dStep: 0, semitones: 0 });
  const fss = parseNotePitch("F##4", { dStep: 0, semitones: 0 });
  assert.ok(fx && fss);
  assert.equal(fx.midi, fss.midi, "Fx4 and F##4 must produce identical MIDI");
  assert.equal(fx.diatonic, fss.diatonic, "Fx4 and F##4 must share diatonic step");

  const bbb = parseNotePitch("Bbb4", { dStep: 0, semitones: 0 });
  const a4 = parseNotePitch("A4", { dStep: 0, semitones: 0 });
  assert.ok(bbb && a4);
  assert.equal(bbb.midi, a4.midi, "Bbb4 must be enharmonic to A4");
  assert.notEqual(bbb.diatonic, a4.diatonic, "Bbb4 must keep B diatonic spelling");
});

test("4. 200-trial adversarial & malformed DSL fuzzer: zero crashes, finite totalBeats, deterministic", () => {
  const rng = mulberry32(0x1337CAFE);
  const letters = ["C", "D", "E", "F", "G", "A", "B"];
  const accs = ["", "#", "b", "n", "##", "x", "bb"];
  const durs = ["1", "2", "4", "8", "16", "32", "4.", "8.", "4t", "8t", "16t"];
  const marks = ["", "@mf ", "@p ", "@ff ", "@mmr:4 ", "@mrep ", "@ntup:5:4 ", "@stac ", "@ten "];
  const meters = ["4/4", "3/4", "6/8", "5/4", "7/8", "2/2", "12/8"];
  const keys = ["C", "G", "D", "F", "Bb", "Eb", "F#", "Cb", "C#"];

  for (let t = 0; t < 200; t++) {
    const meter = meters[Math.floor(rng() * meters.length)];
    const key = keys[Math.floor(rng() * keys.length)];
    const nBars = 1 + Math.floor(rng() * 5);
    const bars = [];
    for (let b = 0; b < nBars; b++) {
      const toks = [];
      const nToks = Math.floor(rng() * 8);
      for (let k = 0; k < nToks; k++) {
        const roll = rng();
        const mk = marks[Math.floor(rng() * marks.length)];
        if (roll < 0.15) {
          toks.push(`${mk}r:${durs[Math.floor(rng() * durs.length)]}`);
        } else if (roll < 0.85) {
          const L = letters[Math.floor(rng() * letters.length)];
          const A = accs[Math.floor(rng() * accs.length)];
          const oct = 2 + Math.floor(rng() * 5);
          const D = durs[Math.floor(rng() * durs.length)];
          toks.push(`${mk}${L}${A}${oct}:${D}`);
        } else {
          // Deliberately malformed / adversarial tokens (unclosed parens, bad octaves, weird symbols)
          const junk = ["(", ")", "[C4 E4", "Z9:99", "@unknown:foo", "||", ":|", "|:", ""];
          toks.push(junk[Math.floor(rng() * junk.length)]);
        }
      }
      bars.push(toks.join(" "));
    }
    const dsl = `title: Fuzz ${t}\ntime: ${meter}\nkey: ${key}\nclef: treble\n\nV1:\n${bars.join(" | ")}\n`;
    const r1 = parseScoreDSL(dsl);
    const r2 = parseScoreDSL(dsl);
    assert.ok(Number.isFinite(r1.totalBeats) && r1.totalBeats >= 0, `Trial ${t} produced non-finite totalBeats`);
    assert.equal(JSON.stringify(r1), JSON.stringify(r2), `Trial ${t} non-deterministic parse`);
    // Ensure AST never injects pixel coordinate fields
    const s = JSON.stringify(r1);
    assert.equal(s.includes('"pixel_x"'), false, `Trial ${t} leaked pixel_x`);
    assert.equal(s.includes('"pixel_y"'), false, `Trial ${t} leaked pixel_y`);
  }
});

console.log(`ALL ${passed} PARSER & PRESET ANTI-CHEAT TESTS PASSED`);
