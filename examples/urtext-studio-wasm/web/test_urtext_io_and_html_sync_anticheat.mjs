#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
/**
 * Wave 2 Anti-Cheat Suite: web/index.html build sync, urtext_io.js pickup/MIDI/LilyPond,
 * mic_worklet.js seqlock try/finally, and NaN guards in glyphs/synth.
 */
import assert from 'node:assert/strict';
import fsp from 'node:fs/promises';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));

// ---------------------------------------------------------------------------
// 1. web/index.html MUST match web/src/manifest.txt byte-for-byte
// ---------------------------------------------------------------------------
{
  const srcDir = path.join(__dirname, 'src');
  const manifestLines = (await fsp.readFile(path.join(srcDir, 'manifest.txt'), 'utf8')).split(/\r?\n/);
  const parts = [];
  for (const raw of manifestLines) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    if (line.startsWith('file ')) {
      parts.push(await fsp.readFile(path.join(srcDir, line.slice(5).trim()), 'utf8'));
    } else if (line.startsWith('literal ')) {
      parts.push(line.slice(8).replace(/\\n/g, '\n'));
    } else {
      throw new Error(`Unknown manifest directive: ${line}`);
    }
  }
  const expected = parts.join('');
  const actual = await fsp.readFile(path.join(__dirname, 'index.html'), 'utf8');
  assert.equal(actual.length, expected.length, `index.html length drift (${actual.length} vs ${expected.length})`);
  assert.equal(actual, expected, 'web/index.html is out of sync with web/src/manifest.txt');
  console.log('  [PASS] 1. web/index.html matches web/src/manifest.txt byte-for-byte');
}

// Load urtext_io.js in isolated vm context
async function loadUrtextIO() {
  const ctx = { console, Math, Number, Array, Object, Map, Set, RegExp, String, Uint8Array, Int32Array, DataView, Date, Error };
  ctx.window = ctx;
  ctx.globalThis = ctx;
  vm.createContext(ctx);
  vm.runInContext(await fsp.readFile(path.join(__dirname, 'urtext_io.js'), 'utf8'), ctx, { filename: 'urtext_io.js' });
  return ctx.UrtextIO;
}
const UrtextIO = await loadUrtextIO();

// ---------------------------------------------------------------------------
// 2. Pickup measure 0 (anacrusis) in MusicXML & MEI + full-bar / whole-rest guard
// ---------------------------------------------------------------------------
{
  const pickupScore = {
    meta: { title: 'Pickup Test', composer: 'Test', timeNum: 4, timeDen: 4, key: 'C', tempo: 100 },
    v1: {
      measures: [
        [{ isRest: false, beats: 1, baseDur: 4, dotCount: 0, pitches: [{ midi: 67, letter: 'G', oct: 4, acc: '' }] }],
        [{ isRest: false, beats: 4, baseDur: 1, dotCount: 0, pitches: [{ midi: 60, letter: 'C', oct: 4, acc: '' }] }],
      ],
    },
  };
  const mxml = UrtextIO.exportMusicXML(pickupScore);
  assert.ok(mxml.includes('<measure number="0" implicit="yes">'), 'MusicXML pickup must be number="0" implicit="yes"');
  assert.ok(mxml.includes('<measure number="1">'), 'MusicXML first full measure must be number="1"');
  assert.ok(!mxml.includes('<measure number="2">'), 'MusicXML pickup score with 2 bars must not emit number="2"');

  const mei = UrtextIO.exportMEI(pickupScore);
  assert.ok(mei.includes('<measure n="0">'), 'MEI pickup must be n="0"');
  assert.ok(mei.includes('<measure n="1">'), 'MEI first full measure must be n="1"');
  assert.ok(!mei.includes('<measure n="2">'), 'MEI pickup score with 2 bars must not emit n="2"');

  // Whole-bar rest in 5/4 measure 0 must NOT be misclassified as a pickup
  const wholeRestScore = {
    meta: { title: '5/4 Rest', timeNum: 5, timeDen: 4, key: 'C', tempo: 100 },
    v1: {
      measures: [
        [{ isRest: true, beats: 4, baseDur: 1, dotCount: 0, pitches: [] }],
        [{ isRest: false, beats: 5, baseDur: 1, dotCount: 0, pitches: [{ midi: 60, letter: 'C', oct: 4, acc: '' }] }],
      ],
    },
  };
  const mxmlRest = UrtextIO.exportMusicXML(wholeRestScore);
  assert.ok(mxmlRest.includes('<measure number="1">') && mxmlRest.includes('<measure number="2">'),
    'Whole-bar rest in 5/4 m0 must stay numbered 1, 2');
  console.log('  [PASS] 2. Pickup measure 0 (anacrusis) & whole-rest guard verified in MusicXML & MEI');
}

// ---------------------------------------------------------------------------
// 3. LilyPond importer: \! -> @!, raw \urtextMrep / \__urtextInternalMrep__ blocked, \breve -> :0
// ---------------------------------------------------------------------------
{
  const ly = '\\version "2.24.0" \\relative c\' { c4\\< d e\\! \\urtextMrep \\__urtextInternalMrep__ f\\breve }';
  const res = UrtextIO.importLilyPondDetailed(ly);
  const dsl = res.dsl || '';
  assert.ok(dsl.includes('@!'), `Expected @! hairpin terminator in LilyPond import, got:\n${dsl}`);
  assert.ok(!dsl.includes('@mrep'), `Raw \\urtextMrep injection must not emit @mrep, got:\n${dsl}`);
  assert.ok(dsl.includes('F4:0'), `Expected breve duration :0 in LilyPond import, got:\n${dsl}`);
  console.log('  [PASS] 3. LilyPond \\! hairpin end, \\urtextMrep injection block & \\breve :0 verified');
}

// ---------------------------------------------------------------------------
// 4. exportMIDI skips GM percussion channel 9 & exportMEI advances mBeatPos on isSpacer
// ---------------------------------------------------------------------------
{
  const voices10 = {};
  for (let v = 0; v < 10; v++) {
    voices10[`V${v + 1}`] = {
      clef: 'treble',
      measures: [[{ isRest: false, beats: 1, baseDur: 4, dotCount: 0, pitches: [{ midi: 60 + v, letter: 'C', oct: 4, acc: '' }] }]],
    };
  }
  const midiBytes = UrtextIO.exportMIDI({ meta: { title: '10v', timeNum: 4, timeDen: 4, tempo: 120 }, voices: voices10 });
  // Scan for Note-On (0x99 = channel 9 percussion) in track data
  let foundCh9NoteOn = false;
  for (let i = 0; i < midiBytes.length - 2; i++) {
    if (midiBytes[i] === 0x99 && midiBytes[i + 1] === 69) {
      foundCh9NoteOn = true;
    }
  }
  assert.equal(foundCh9NoteOn, false, 'exportMIDI must skip GM percussion channel 9 for pitched voice 10');

  const spacerScore = {
    meta: { title: 'Spacer MEI', timeNum: 4, timeDen: 4, key: 'C', tempo: 100 },
    v1: {
      measures: [[
        { isSpacer: true, beats: 2, baseDur: 2, dotCount: 0, pitches: [] },
        { isRest: false, beats: 2, baseDur: 2, dotCount: 0, dynamic: 'f', pitches: [{ midi: 64, letter: 'E', oct: 4, acc: '' }] },
      ]],
    },
  };
  const meiSp = UrtextIO.exportMEI(spacerScore);
  assert.ok(meiSp.includes('tstamp="3"'), `Expected dynamic tstamp="3" after 2-beat spacer, got:\n${meiSp}`);
  console.log('  [PASS] 4. exportMIDI GM ch-9 skip & exportMEI spacer tstamp advancement verified');
}

// ---------------------------------------------------------------------------
// 5. mic_worklet.js try/finally seqlock & ?? offset handling
// ---------------------------------------------------------------------------
{
  let RegisteredCtor = null;
  class AudioWorkletProcessor {}
  const ctx = {
    AudioWorkletProcessor,
    Float32Array,
    Int32Array,
    Atomics,
    registerProcessor: (_name, ctor) => { RegisteredCtor = ctor; },
  };
  vm.createContext(ctx);
  vm.runInContext(await fsp.readFile(path.join(__dirname, 'mic_worklet.js'), 'utf8'), ctx, { filename: 'mic_worklet.js' });
  assert.ok(RegisteredCtor, 'mic_worklet.js must register UrtextMicSabProcessor');

  const sab = new SharedArrayBuffer(0x20000);
  const proc = new RegisteredCtor({ processorOptions: { sab, pcmOffset: 0, pcmLen: 16, ctrlOffset: 0x1000 } });
  assert.equal(proc.pcm.byteOffset, 0, 'pcmOffset: 0 must not fall back to 0x1C000');
  // Force an exception during copyWithin and verify seqlock ctrl[4] stays EVEN
  proc.pcm.copyWithin = () => { throw new Error('injected fault'); };
  assert.throws(() => proc.process([[new Float32Array(4)]]), /injected fault/);
  assert.equal(Atomics.load(proc.ctrl, 4) % 2, 0, 'ctrl[4] seqlock must return to even after throw');
  console.log('  [PASS] 5. mic_worklet.js try/finally seqlock & ?? pcmOffset=0 verified');
}

// ---------------------------------------------------------------------------
// 6. NaN guards in urtext_synth_plugin.js (midiToFreq) & 05_glyphs.js (pianoBrace/taperedSlur)
// ---------------------------------------------------------------------------
{
  const synthSrc = await fsp.readFile(path.join(__dirname, 'urtext_synth_plugin.js'), 'utf8');
  assert.ok(synthSrc.includes('Number.isFinite(midi)'), 'urtext_synth_plugin.js midiToFreq must guard Number.isFinite(midi)');
  const glyphsSrc = await fsp.readFile(path.join(__dirname, 'src/js/05_glyphs.js'), 'utf8');
  assert.ok(glyphsSrc.includes('if (!Number.isFinite(x) || !Number.isFinite(yTop) || !Number.isFinite(yBot)) return;'),
    'pianoBrace must guard non-finite coordinates');
  assert.ok(glyphsSrc.includes('!Number.isFinite(p0.x)'), 'taperedSlur must guard non-finite coordinates');
  console.log('  [PASS] 6. NaN guards in synth midiToFreq & SVG glyphs verified');
}

// ---------------------------------------------------------------------------
// 7. importMIDI: 0xFF 0x58 time sig (3/4), 0xFF 0x59 key sig (D), & FIFO overlapping Note-On
// ---------------------------------------------------------------------------
{
  // Build minimal SMF (PPQ=480) with 3/4 time sig, D major (sf=+2, mi=0), and overlapping D4 (62) + 4 quarter notes
  const vlq = (n) => {
    const out = [n & 0x7F];
    n >>>= 7;
    while (n > 0) { out.unshift((n & 0x7F) | 0x80); n >>>= 7; }
    return out;
  };
  const trk = [
    0x00, 0xFF, 0x58, 0x04, 0x03, 0x02, 0x18, 0x08, // 3/4 (den = 2^2 = 4)
    0x00, 0xFF, 0x59, 0x02, 0x02, 0x00,             // D major (2 sharps, major)
    0x00, 0x90, 62, 0x64,                           // Note-On #1 D4 @ tick 0
    ...vlq(240), 0x90, 62, 0x64,                    // Overlapping Note-On #2 D4 @ tick 240
    ...vlq(240), 0x80, 62, 0x00,                    // Note-Off #1 @ tick 480 (dur=480=1 beat)
    ...vlq(240), 0x80, 62, 0x00,                    // Note-Off #2 @ tick 720 (dur=480=1 beat)
    0x00, 0x90, 64, 0x64, ...vlq(480), 0x80, 64, 0x00, // E4 quarter (bar 1 beat 3)
    0x00, 0x90, 66, 0x64, ...vlq(480), 0x80, 66, 0x00, // F#4 quarter (wraps to bar 2!)
    0x00, 0xFF, 0x2F, 0x00,
  ];
  const mthd = [0x4D, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0];
  const mtrkHdr = [
    0x4D, 0x54, 0x72, 0x6B,
    (trk.length >>> 24) & 0xFF, (trk.length >>> 16) & 0xFF, (trk.length >>> 8) & 0xFF, trk.length & 0xFF,
  ];
  const smf = new Uint8Array([...mthd, ...mtrkHdr, ...trk]);
  const dsl = UrtextIO.importMIDI(smf);
  assert.ok(dsl.includes('time: 3/4'), `expected time: 3/4 in imported MIDI DSL, got:\n${dsl}`);
  assert.ok(dsl.includes('key: D'), `expected key: D in imported MIDI DSL, got:\n${dsl}`);
  const d4Matches = dsl.match(/D4:4/g) || [];
  assert.equal(d4Matches.length, 2, `overlapping Note-On FIFO must preserve both D4:4 notes, got:\n${dsl}`);
  assert.ok(dsl.includes(' | '), `4 quarter notes in 3/4 must wrap into 2 bars with ' | ', got:\n${dsl}`);
  console.log('  [PASS] 7. importMIDI 3/4 time sig, D major key sig & overlapping Note-On FIFO verified');
}

console.log('PASS: all 7 web I/O, HTML sync & worklet anti-cheat checks green.');
