#!/usr/bin/env node
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Headless Node.js VexFlow SVG Generator for Urtext Studio OMR v2.
// Renders procedural CWMN stress buckets via VexFlow (MIT) + JSDOM when
// installed (including via NODE_PATH or /opt/omr-node/node_modules), emitting
// semantic vf-* SVG classes for exact zero-Stage-0 bounding boxes.

import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const require = createRequire(import.meta.url);

function findPackageEntry(name, searchPaths) {
  try {
    return require.resolve(name, { paths: searchPaths });
  } catch {
    // Fallback for pure-ESM packages (e.g. VexFlow v5 on Node 18) where require.resolve rejects "import" exports
    for (const base of searchPaths) {
      const pkgDir = base.endsWith('node_modules') ? path.join(base, name) : path.join(base, 'node_modules', name);
      const pkgJsonPath = path.join(pkgDir, 'package.json');
      if (!fs.existsSync(pkgJsonPath)) continue;
      try {
        const pkg = JSON.parse(fs.readFileSync(pkgJsonPath, 'utf8'));
        let rel = null;
        if (typeof pkg.exports === 'string') rel = pkg.exports;
        else if (pkg.exports && typeof pkg.exports['.'] === 'string') rel = pkg.exports['.'];
        else if (pkg.exports && pkg.exports['.']) {
          const dot = pkg.exports['.'];
          rel = dot.import?.default || dot.import || dot.default || dot.require;
        }
        rel = rel || pkg.module || pkg.main || 'index.js';
        const cand = path.resolve(pkgDir, rel);
        if (fs.existsSync(cand)) return cand;
      } catch {
        // continue searching
      }
    }
    return null;
  }
}

async function resolveModule(name) {
  const searchPaths = [
    process.cwd(),
    path.dirname(new URL(import.meta.url).pathname),
    '/opt/omr-node/node_modules',
  ];
  if (process.env.NODE_PATH) {
    for (const p of process.env.NODE_PATH.split(path.delimiter)) {
      if (p) searchPaths.push(p);
    }
  }
  const entry = findPackageEntry(name, searchPaths);
  if (!entry) return null;
  try {
    return require(entry);
  } catch {
    try {
      const mod = await import(pathToFileURL(entry).href);
      return mod?.default && Object.keys(mod).length === 1 ? mod.default : mod;
    } catch {
      return null;
    }
  }
}

async function loadDeps() {
  const Vex = await resolveModule('vexflow');
  const jsdomPkg = await resolveModule('jsdom');
  const JSDOM = jsdomPkg?.JSDOM || jsdomPkg?.default?.JSDOM;
  if (!Vex || !JSDOM) {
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

async function renderVexFlowSvg(bucket, seed) {
  const deps = await loadDeps();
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
  const rng = mulberry32(seed);
  // Vary page dimensions & staff density per page for layout variance
  const pageW = Math.round(900 + rng() * 320);
  const pageH = Math.round(1250 + rng() * 350);
  const renderer = new VF.Renderer(div, VF.Renderer.Backends.SVG);
  renderer.resize(pageW, pageH);
  const ctx = renderer.getContext();

  const clefs = ['treble', 'bass', 'alto', 'tenor', 'soprano', 'mezzo-soprano', 'baritone-c'];
  const keys = ['c/4', 'd/4', 'e/4', 'f/4', 'g/4', 'a/4', 'b/4', 'c/5', 'd/5', 'e/5', 'g/3', 'a/3', 'b/3'];
  const accs = [null, '#', 'b', 'n', '##', 'bb'];
  const durs = ['w', 'h', 'q', '8', '16', 'qr', '8r', '16r'];
  const timeSigs = ['4/4', '3/4', '6/8', '2/4', '5/4', '7/8', 'C', 'C|'];
  const keySigs = ['C', 'G', 'D', 'A', 'F', 'Bb', 'Eb', 'Ab'];

  const clefChoice = bucket === 'clefs_keys_accidentals' ? pick(rng, clefs) : pick(rng, ['treble', 'bass', 'alto', 'tenor']);
  const tsChoice = pick(rng, timeSigs);
  const ksChoice = pick(rng, keySigs);
  const cols = rng() < 0.5 ? 2 : 3;
  const rows = 5;
  const marginX = 36;
  const staveW = Math.floor((pageW - marginX * 2) / cols);
  const rowStep = Math.floor((pageH - 120) / rows);

  for (let row = 0; row < rows; row++) {
    const y = 50 + row * rowStep;
    for (let col = 0; col < cols; col++) {
      const x = marginX + col * staveW;
      const stave = new VF.Stave(x, y, staveW - 6);
      if (col === 0) {
        stave.addClef(clefChoice);
        if (row === 0 || bucket === 'clefs_keys_accidentals') {
          try { stave.addKeySignature(ksChoice); } catch {}
        }
        if (row === 0 || bucket === 'extreme_meter_changes') {
          stave.addTimeSignature(bucket === 'extreme_meter_changes' ? pick(rng, timeSigs) : tsChoice);
        }
      }
      stave.setContext(ctx).draw();

      const notes = [];
      const nNotes = 4;
      for (let i = 0; i < nNotes; i++) {
        const dur = pick(rng, durs);
        const sn = new VF.StaveNote({
          clef: clefChoice === 'baritone-c' ? 'bass' : clefChoice,
          keys: [pick(rng, keys)],
          duration: dur,
        });
        const acc = pick(rng, accs);
        if (acc && !dur.endsWith('r') && typeof sn.addModifier === 'function') {
          try { sn.addModifier(new VF.Accidental(acc)); } catch {}
        }
        notes.push(sn);
      }
      const voice = new VF.Voice({ num_beats: 4, beat_value: 4 }).setStrict(false);
      voice.addTickables(notes);
      new VF.Formatter().joinVoices([voice]).format([voice], Math.max(120, staveW - 110));
      voice.draw(ctx, stave);
      // Tag rendered SVG elements with exact semantic Urtext classes (zero label poisoning)
      const svgEl = div.querySelector('svg');
      if (svgEl) {
        const clefCls = clefChoice === 'treble' ? 'clef_treble' : (clefChoice === 'bass' ? 'clef_bass' : 'clef_c');
        svgEl.querySelectorAll('.vf-clef:not([data-urtext-cls])').forEach(el => el.setAttribute('data-urtext-cls', clefCls));
        const tsCls = (tsChoice === 'C' || tsChoice === 'C|') ? 'time_C' : (`digit_${tsChoice[0]}`);
        svgEl.querySelectorAll('.vf-timesig:not([data-urtext-cls])').forEach(el => el.setAttribute('data-urtext-cls', tsCls));
        const noteEls = Array.from(svgEl.querySelectorAll('.vf-stavenote:not([data-urtext-cls])'));
        noteEls.forEach((el, ni) => {
          const d = notes[ni]?.getDuration?.() || 'q';
          const isRest = notes[ni]?.isRest?.() || false;
          let cls = 'nh_solid';
          if (isRest) cls = d === 'w' || d === 'h' ? 'rest_1_2' : (d === 'q' ? 'rest_4' : (d === '8' ? 'rest_8' : 'rest_16_plus'));
          else cls = d === 'w' ? 'nh_whole' : (d === 'h' ? 'nh_half' : 'nh_solid');
          el.setAttribute('data-urtext-cls', cls);
        });
      }
    }
  }

  return div.innerHTML;
}

const args = process.argv.slice(2);
if (args.includes('--check')) {
  process.exit((await loadDeps()) ? 0 : 1);
}
const bucketIdx = args.indexOf('--bucket');
const seedIdx = args.indexOf('--seed');
const outIdx = args.indexOf('--out');
const bucket = bucketIdx >= 0 ? args[bucketIdx + 1] : 'rhythm_dots_tuplets';
const seed = seedIdx >= 0 ? Number(args[seedIdx + 1]) : 42;
const svg = await renderVexFlowSvg(bucket, seed);
if (outIdx >= 0) {
  fs.writeFileSync(args[outIdx + 1], svg, 'utf8');
} else {
  process.stdout.write(svg);
}
