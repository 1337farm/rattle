// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Wave 52: Automated Acoustic Metrology & Performance Regression Gate for urtext_synth_plugin.js

import { createRequire } from 'module';
import assert from 'assert';
const require = createRequire(import.meta.url);
globalThis.window = {};
require('./urtext_synth_plugin.js');
const S = globalThis.window.UrtextSynth;
const sr = 44100;

function measure(pluginId, midi, durSec = 1.0, vel = 0.78) {
  const f0 = 440 * Math.pow(2, (midi - 69) / 12);
  const plugin = S.get(pluginId);
  const t0 = performance.now();
  const buf = plugin.renderVoice({ freq: f0, midi, velocity: vel, durSec, sampleRate: sr });
  const ms = performance.now() - t0;

  let sumSq = 0, peak = 0, dc = 0;
  for (let i = 0; i < buf.length; i++) {
    const v = buf[i];
    assert(Number.isFinite(v), `${pluginId} MIDI ${midi}: non-finite sample at ${i}`);
    sumSq += v * v;
    dc += v;
    const a = Math.abs(v);
    if (a > peak) peak = a;
  }
  dc /= buf.length;
  const rms = Math.sqrt(sumSq / buf.length);
  const endAbs = Math.abs(buf[buf.length - 1] || 0);

  const s0 = Math.floor(sr * 0.25), s1 = Math.min(buf.length, Math.floor(sr * 0.75));
  const M = Math.max(1, s1 - s0);
  const hMags = [];
  let num = 0, den = 0;
  for (let h = 1; h <= 16; h++) {
    const f = f0 * h;
    if (f >= sr * 0.45) break;
    let re = 0, im = 0;
    const w = (2 * Math.PI * f) / sr;
    for (let i = 0; i < M; i++) {
      const win = 0.5 * (1 - Math.cos((2 * Math.PI * i) / (M - 1)));
      const x = buf[s0 + i] * win;
      re += x * Math.cos(w * i);
      im -= x * Math.sin(w * i);
    }
    const mag = Math.hypot(re, im);
    hMags.push(mag);
    num += f * mag;
    den += mag;
  }
  const maxH = Math.max(...hMags, 1e-12);
  const relArr = hMags.map((m) => m / maxH);
  const rel = relArr.slice(0, 8).map((r, i) => `H${i + 1}:${r.toFixed(2)}`).join(' ');
  const centroid = den > 0 ? num / den : 0;

  return { pluginId, midi, f0, ms, rms, peak, dc, endAbs, centroid, relArr, rel };
}

const tests = [
  ['violin', 55], ['violin', 62], ['violin', 67], ['violin', 74], ['violin', 81],
  ['bassoon', 34], ['bassoon', 43], ['bassoon', 50], ['bassoon', 58], ['bassoon', 67],
  ['modal-piano', 36], ['modal-piano', 60], ['modal-piano', 84],
  ['karplus-guitar', 40], ['karplus-guitar', 52], ['karplus-guitar', 64],
  ['bowed-strings', 55], ['bowed-strings', 67],
  ['baroque-organ', 48], ['baroque-organ', 60],
];

// Warm V8 JIT once per plugin so timing checks measure execution rather than first-call compilation
const warmed = new Set();
for (const [id, midi] of tests) {
  if (!warmed.has(id)) {
    warmed.add(id);
    S.get(id).renderVoice({ freq: 440, midi, velocity: 0.7, durSec: 0.05, sampleRate: sr });
  }
}

let failures = 0;
for (const [id, midi] of tests) {
  const m = measure(id, midi);
  console.log(
    `${id.padEnd(14)} MIDI ${String(midi).padStart(2)} (${m.f0.toFixed(1).padStart(6)}Hz) | ${m.ms.toFixed(1).padStart(5)}ms | rms=${m.rms.toFixed(3)} pk=${m.peak.toFixed(3)} sc=${m.centroid.toFixed(0).padStart(4)}Hz dc=${m.dc.toFixed(4)} end=${m.endAbs.toFixed(4)} | ${m.rel}`
  );
  const checks = [
    [Math.abs(m.dc) < 0.002, `DC too high: ${m.dc}`],
    [m.endAbs < 0.005, `Tail click too high: ${m.endAbs}`],
    [m.peak <= 0.70, `Peak too high: ${m.peak}`],
    [m.rms >= 0.045, `RMS too low: ${m.rms}`],
    [m.ms < 120, `Render too slow: ${m.ms}ms`],
  ];
  if (id === 'bassoon' && midi <= 50) {
    // Authentic Heckel bassoon weak fundamental in low register
    checks.push([m.relArr[0] < 0.55, `Low bassoon fundamental too dominant: H1=${m.relArr[0].toFixed(2)}`]);
  }
  if (id === 'violin' && midi === 81) {
    checks.push([m.relArr[1] >= 0.14, `Violin A5 H2 too muted: ${m.relArr[1].toFixed(2)}`]);
  }
  if (id === 'karplus-guitar') {
    checks.push([m.relArr[0] >= 0.35, `Guitar fundamental dropout: H1=${m.relArr[0].toFixed(2)}`]);
  }
  for (const [ok, msg] of checks) {
    if (!ok) {
      console.error(`  FAIL [${id} MIDI ${midi}]: ${msg}`);
      failures++;
    }
  }
}

// Wave 58: playNote cache-key isolation, fpDrop envelope continuity, durBucket ceiling, and LRU eviction
{
  const gainEvents = [];
  const createdBufs = [];
  const mockCtx = {
    sampleRate: sr,
    createBuffer(ch, len, sRate) {
      const data = new Float32Array(len);
      const buf = { length: len, sampleRate: sRate, getChannelData: () => data };
      createdBufs.push(buf);
      return buf;
    },
    createBufferSource() {
      return {
        buffer: null,
        connect(n) { return n; },
        disconnect() {},
        start() {},
        stop() {},
        onended: null,
      };
    },
    createGain() {
      const ev = [];
      gainEvents.push(ev);
      return {
        gain: {
          setValueAtTime(v, t) { ev.push(['set', v, t]); },
          exponentialRampToValueAtTime(v, t) { ev.push(['exp', v, t]); },
          linearRampToValueAtTime(v, t) { ev.push(['lin', v, t]); },
        },
        connect(n) { return n; },
        disconnect() {},
      };
    },
  };
  S._bufferCache.clear();
  S.playNote(mockCtx, {}, new Set(), { midi: 60, durSec: 0.6, instrument: 'violin', time: 1.0, volume: 0.8, opts: { fpDrop: false, brightness: 1.0, sustainScale: 1.0 } });
  const afterNormal = createdBufs.length;
  S.playNote(mockCtx, {}, new Set(), { midi: 60, durSec: 0.6, instrument: 'violin', time: 2.0, volume: 0.8, opts: { fpDrop: true, brightness: 1.0, sustainScale: 1.0 } });
  assert.strictEqual(createdBufs.length, afterNormal + 1, 'fpDrop must not collide with non-fpDrop cache entry');
  const fpEv = gainEvents[1];
  const initGain = fpEv[0][1];
  const holdGain = fpEv[2][1];
  assert(holdGain < initGain * 0.4, `fpDrop holdGain jumped back up: init=${initGain} hold=${holdGain}`);

  S.playNote(mockCtx, {}, new Set(), { midi: 60, durSec: 0.6, instrument: 'violin', time: 3.0, volume: 0.8, opts: { fpDrop: false, brightness: 1.4, sustainScale: 1.0 } });
  assert.strictEqual(createdBufs.length, afterNormal + 2, 'brightness must not collide in cache');

  // Verify durBucket ceiling prevents truncation on longer note in same bucket
  S._bufferCache.clear();
  S.playNote(mockCtx, {}, new Set(), { midi: 64, durSec: 0.30, instrument: 'modal-piano', time: 0, volume: 0.7, opts: { gate: 1.0 } });
  const lenAt030 = createdBufs[createdBufs.length - 1].length;
  assert(lenAt030 >= Math.floor(0.50 * sr), `durBucket ceiling too short for 0.30s (ceil 0.50s): len=${lenAt030}`);

  // Verify LRU keeps hot key alive
  const keys = Array.from(S._bufferCache.keys());
  S._bufferCache.set('cold_dummy', { length: 1 });
  S.playNote(mockCtx, {}, new Set(), { midi: 64, durSec: 0.30, instrument: 'modal-piano', time: 0, volume: 0.7, opts: { gate: 1.0 } });
  const newestKey = Array.from(S._bufferCache.keys()).pop();
  assert.strictEqual(newestKey, keys[0], 'Cache hit must refresh LRU recency');
  // Verify Wave 73 finite/positive/envelope-ordering guards & getPartOverride check
  assert.strictEqual(S.playNote(mockCtx, {}, new Set(), { midi: NaN, durSec: 0.4, instrument: 'violin', time: 0 }), false);
  assert.strictEqual(S.playNote(mockCtx, {}, new Set(), { midi: 60, durSec: 0, instrument: 'violin', time: 0 }), false);
  assert.strictEqual(S.playNote(mockCtx, {}, new Set(), { midi: 60, durSec: 0.4, instrument: 'violin', time: Infinity }), false);
  const gBefore = gainEvents.length;
  assert.strictEqual(S.playNote(mockCtx, {}, new Set(), { midi: 60, durSec: 0.01, instrument: 'modal-piano', time: 1.0, opts: { gate: 0.1, releaseSec: 0 } }), true);
  const ordEv = gainEvents[gBefore];
  for (let i = 1; i < ordEv.length; i++) {
    assert(ordEv[i][2] >= ordEv[i - 1][2], `Envelope time went backward: ${ordEv[i - 1][2]} -> ${ordEv[i][2]}`);
  }
  assert.strictEqual(S.getPartOverride(-1), 'auto');
  assert.strictEqual(S.getPartOverride('bad'), 'auto');
  S._bufferCache.clear();
  console.log('playNote       cache/fpDrop/LRU/ceiling | PASS (isolated keys, fpDrop hold, O(1) LRU, durBucket ceil, guards)');
}

console.log(`\n=== SYNTH ACOUSTIC GATE: ${tests.length - failures}/${tests.length} passed (${failures} failures) ===`);
if (failures > 0) process.exit(1);
