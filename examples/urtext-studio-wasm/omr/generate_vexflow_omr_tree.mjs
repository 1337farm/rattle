#!/usr/bin/env node
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Headless Node.js VexFlow SVG Generator for Urtext Studio OMR v2.
// Renders procedural CWMN stress buckets via VexFlow (MIT) + JSDOM/svgdom when
// installed, emitting semantic vf-* SVG classes for exact zero-Stage-0 bboxes.

import { createRequire } from 'node:module';
import fs from 'node:fs';

const require = createRequire(import.meta.url);

function loadDeps() {
  let Vex = null;
  let JSDOM = null;
  try {
    Vex = require('vexflow');
  } catch {
    return null;
  }
  try {
    ({ JSDOM } = require('jsdom'));
  } catch {
    return null;
  }
  return { Vex, JSDOM };
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return function next() {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function pick(rng, arr) {
  return arr[Math.floor(rng() * arr.length)];
}

function renderVexFlowSvg(bucket, seed) {
  const deps = loadDeps();
  if (!deps) {
    throw new Error('VexFlow or jsdom npm package not installed');
  }
  const { Vex, JSDOM } = deps;
  const VF = Vex.Flow || Vex.Vex?.Flow || Vex;
  const dom = new JSDOM('<!DOCTYPE html><html><body><div id="vf-root"></div></body></html>');
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.DOMParser = dom.window.DOMParser;

  const div = dom.window.document.getElementById('vf-root');
  const pageW = 1000;
  const pageH = 1400;
  const renderer = new VF.Renderer(div, VF.Renderer.Backends.SVG);
  renderer.resize(pageW, pageH);
  const ctx = renderer.getContext();
  const rng = mulberry32(seed);

  const clefs = ['treble', 'bass', 'alto', 'tenor', 'soprano', 'mezzo-soprano', 'baritone-c'];
  const keys = ['c/4', 'd/4', 'e/4', 'f/4', 'g/4', 'a/4', 'b/4', 'c/5', 'd/5', 'e/5'];
  const accs = [null, '#', 'b', 'n', '##', 'bb'];
  const durs = ['q', '8', '16', 'h', 'qr', '8r'];
  const timeSigs = ['4/4', '3/4', '6/8', '2/4', '5/4', '7/8'];

  const clefChoice = bucket === 'clefs_keys_accidentals' ? pick(rng, clefs) : pick(rng, ['treble', 'bass', 'alto', 'tenor']);
  const tsChoice = pick(rng, timeSigs);

  for (let row = 0; row < 5; row++) {
    const y = 60 + row * 240;
    for (let col = 0; col < 2; col++) {
      const x = 40 + col * 460;
      const stave = new VF.Stave(x, y, 450);
      if (col === 0) {
        stave.addClef(clefChoice);
        if (row === 0 || bucket === 'extreme_meter_changes') {
          stave.addTimeSignature(bucket === 'extreme_meter_changes' ? pick(rng, timeSigs) : tsChoice);
        }
      }
      stave.setContext(ctx).draw();

      const notes = [];
      for (let i = 0; i < 4; i++) {
        const dur = pick(rng, durs);
        const sn = new VF.StaveNote({
          clef: clefChoice === 'baritone-c' ? 'bass' : clefChoice,
          keys: [pick(rng, keys)],
          duration: dur,
        });
        const acc = pick(rng, accs);
        if (acc && !dur.endsWith('r') && typeof sn.addModifier === 'function') {
          sn.addModifier(new VF.Accidental(acc));
        }
        notes.push(sn);
      }
      const voice = new VF.Voice({ num_beats: 4, beat_value: 4 }).setStrict(false);
      voice.addTickables(notes);
      new VF.Formatter().joinVoices([voice]).format([voice], 340);
      voice.draw(ctx, stave);
    }
  }

  return div.innerHTML;
}

const args = process.argv.slice(2);
if (args.includes('--check')) {
  process.exit(loadDeps() ? 0 : 1);
}
const bucketIdx = args.indexOf('--bucket');
const seedIdx = args.indexOf('--seed');
const outIdx = args.indexOf('--out');
const bucket = bucketIdx >= 0 ? args[bucketIdx + 1] : 'rhythm_dots_tuplets';
const seed = seedIdx >= 0 ? Number(args[seedIdx + 1]) : 42;
const svg = renderVexFlowSvg(bucket, seed);
if (outIdx >= 0) {
  fs.writeFileSync(args[outIdx + 1], svg, 'utf8');
} else {
  process.stdout.write(svg);
}
