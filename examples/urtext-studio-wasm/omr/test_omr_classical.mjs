// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// End-to-end synthetic & static anti-cheat test for pure-JS classical OMR pipeline
// (examples/urtext-studio-wasm/web/src/js/14a_omr_classical.js).

import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const classicalPath = path.resolve(__dirname, '../web/src/js/14a_omr_classical.js');
const omr = require(classicalPath);

// 1. Static anti-cheat checks (comment-stripped)
const rawSrc = fs.readFileSync(classicalPath, 'utf8');
const stripped = rawSrc
  .replace(/\/\*[\s\S]*?\*\//g, '')
  .replace(/\/\/[^\n]*/g, '');
assert.ok(!new RegExp('requestAnimation' + 'Frame').test(stripped), 'zero rAF');
assert.ok(!/setInterval\s*\(/.test(stripped), 'zero setInterval');
assert.ok(!/Math\.random/.test(stripped), 'zero Math.random');
assert.ok(!/innerHTML/.test(stripped), 'zero innerHTML');
assert.ok(!/\/api\//.test(stripped), 'zero /api/ calls');
console.log('PASS 1: static anti-cheat (zero rAF / setInterval / Math.random / innerHTML / /api/)');

// 2. Diatonic step mapping
assert.equal(omr.stepToPitch(omr.CLEF_BOTTOM_STEP.treble), 'E4');
assert.equal(omr.stepToPitch(omr.CLEF_BOTTOM_STEP.bass), 'G2');
console.log('PASS 2: diatonic stepToPitch (treble E4, bass G2)');

// 3. Synthetic 5-line treble score (4 quarters + 1 half + 1 whole across barlines)
const w = 600;
const h = 200;
const gray = new Uint8Array(w * h).fill(250);
const setPx = (x, y, v = 15) => {
  const ix = Math.round(x);
  const iy = Math.round(y);
  if (ix >= 0 && ix < w && iy >= 0 && iy < h) gray[iy * w + ix] = v;
};
for (const yl of [60, 74, 88, 102, 116]) {
  for (let x = 25; x <= 575; x++) {
    setPx(x, yl);
    setPx(x, yl + 1);
  }
}
for (const bx of [260, 520]) {
  for (let y = 60; y <= 117; y++) {
    setPx(bx, y);
    setPx(bx + 1, y);
  }
}
function drawFilledHead(cx, cy, stemDir) {
  for (let dy = -6; dy <= 6; dy++) {
    for (let dx = -7; dx <= 7; dx++) {
      if ((dx * dx) / 49 + (dy * dy) / 36 <= 1.0) setPx(cx + dx, cy + dy);
    }
  }
  if (stemDir) {
    const sx = stemDir < 0 ? cx + 6 : cx - 6;
    for (let k = 0; k < 42; k++) {
      setPx(sx, cy + stemDir * k);
      setPx(sx + 1, cy + stemDir * k);
    }
  }
}
function drawOpenHead(cx, cy, stemDir) {
  for (let dy = -6; dy <= 6; dy++) {
    for (let dx = -8; dx <= 8; dx++) {
      const r = (dx * dx) / 64 + (dy * dy) / 36;
      if (r <= 1.0 && r >= 0.42) setPx(cx + dx, cy + dy);
    }
  }
  if (stemDir) {
    const sx = stemDir < 0 ? cx + 7 : cx - 7;
    for (let k = 0; k < 42; k++) {
      setPx(sx, cy + stemDir * k);
      setPx(sx + 1, cy + stemDir * k);
    }
  }
}
drawFilledHead(100, 116, -1); // E4 quarter
drawFilledHead(145, 102, -1); // G4 quarter
drawFilledHead(190, 88, 1);   // B4 quarter
drawFilledHead(230, 74, 1);   // D5 quarter
drawOpenHead(330, 109, -1);   // F4 half
drawOpenHead(430, 95, 0);     // A4 whole

const res = omr.runClassicalOmr(gray, w, h, { title: 'Synthetic Treble Test', clef: 'treble', mode: 'clean' });
assert.equal(res.staves.length, 1, '1 staff');
assert.equal(res.totalBarlines, 2, '2 barlines');
assert.equal(res.notes.length, 6, '6 notes');
assert.equal(res.notes.map((n) => `${n.pitch}:${n.duration}`).join(' '), 'E4:4 G4:4 B4:4 D5:4 F4:2 A4:1');
assert.ok(res.dsl.includes('title: Synthetic Treble Test'));
assert.ok(res.dsl.includes('clef: treble'));
assert.ok(res.dsl.includes('V1:'));
assert.ok(res.dsl.includes('E4:4 G4:4 B4:4 D5:4 | F4:2 A4:1 |'));
console.log('PASS 3: exact 6/6 pitch + duration + barline DSL extraction');

// 4. Blank page returns 0 staves / 0 notes honestly (no fake notes)
const blank = new Uint8Array(240 * 160).fill(255);
const blankRes = omr.runClassicalOmr(blank, 240, 160, { title: 'Blank' });
assert.equal(blankRes.staves.length, 0);
assert.equal(blankRes.notes.length, 0);
console.log('PASS 4: blank page returns 0 staves and 0 notes honestly');
console.log('ALL 4/4 CLASSICAL OMR TESTS PASSED.');
