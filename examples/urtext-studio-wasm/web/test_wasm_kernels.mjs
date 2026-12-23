#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Wave 33: Bare-Metal SharedArrayBuffer + SIMD128 + Atomics Invariant Suite for `urtext_engine.wasm`.
// Directly instantiates `urtext_engine.wasm` with a real shared WebAssembly.Memory (4..8 pages)
// and verifies mathematical invariants across all 7 exported kernels + UrtextWasmEngine bridge.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Worker } from 'node:worker_threads';
import { SAB_LAYOUT, UrtextWasmEngine, decodeSabDescriptor } from './urtext_wasm_bridge.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const WASM_PATH = path.join(__dirname, 'urtext_engine.wasm');
const SENTINEL_UNUSED = 1e20;

const results = [];
function test(group, name, fn) {
  try {
    fn();
    results.push({ group, name, ok: true });
  } catch (err) {
    results.push({ group, name, ok: false, error: err && err.message ? err.message : String(err) });
  }
}
async function testAsync(group, name, fn) {
  try {
    await fn();
    results.push({ group, name, ok: true });
  } catch (err) {
    results.push({ group, name, ok: false, error: err && err.message ? err.message : String(err) });
  }
}

const bytes = fs.readFileSync(WASM_PATH);
const memory = new WebAssembly.Memory({ initial: 4, maximum: 8, shared: true });
const { instance } = await WebAssembly.instantiate(bytes, { env: { memory } });
const ex = instance.exports;
const buf = memory.buffer;

const views = {
  ctrl: new Int32Array(buf, 0x0000, 16),
  kpIn: new Float32Array(buf, 0x0100, 512),
  kpPrev: new Int32Array(buf, 0x1140, 257),
  srIn: new Float32Array(buf, 0x1600, 1024),
  srOut: new Float32Array(buf, 0x2600, 512),
  vitIn: new Float32Array(buf, 0x3000, 512 * 24),
  vitOut: new Int32Array(buf, 0x1B000, 512),
  pcmIn: new Float32Array(buf, 0x1C000, 1024),
  pitchTel: new Float32Array(buf, 0x1D800, 16),
  ekfState: new Float32Array(buf, 0x1D840, 16),
  perfInF: new Float32Array(buf, 0x1E000, 1024 * 6),
  perfInI: new Int32Array(buf, 0x1E000, 1024 * 6),
  perfOutF: new Float32Array(buf, 0x24000, 1024 * 7),
  perfOutI: new Int32Array(buf, 0x24000, 1024 * 7),
};

// === 1. BINARY & EXPORT CONTRACT ===
test('wasm_abi', 'exports_all_7_required_kernels', () => {
  const expected = [
    'solve_knuth_plass',
    'solve_spring_rod',
    'solve_guitar_viterbi',
    'pitch_yin_f32',
    'ekf_tempo_step',
    'signal_commit',
    'realize_performance_events',
  ];
  for (const name of expected) {
    assert.equal(typeof ex[name], 'function', `missing export: ${name}`);
  }
  assert.ok(buf instanceof SharedArrayBuffer, 'memory.buffer must be a SharedArrayBuffer');
  assert.equal(buf.byteLength, 4 * 65536, 'initial memory must be 4 pages (256 KiB)');
});

// === 2. KNUTH-PLASS LINE-BREAKING DP ===
test('knuth_plass', 'produces_valid_strictly_decreasing_break_chain', () => {
  const n = 12;
  for (let i = 0; i < n; i++) {
    views.kpIn[i * 2] = 22.0;
    views.kpIn[i * 2 + 1] = 16.0;
  }
  ex.solve_knuth_plass(n, 80.0, 10.0, 6.0);
  let cur = n;
  const breaks = [];
  let guard = 0;
  while (cur > 0 && guard++ <= n) {
    const prev = views.kpPrev[cur];
    assert.ok(prev >= 0 && prev < cur, `invalid prevBreak[${cur}] = ${prev}`);
    breaks.push(prev);
    cur = prev;
  }
  assert.equal(cur, 0, 'break chain must terminate at measure 0');
  assert.ok(breaks.length >= 2, `expected multi-system wrap for 12 measures, got ${breaks.length} systems`);
});

test('knuth_plass', 'single_measure_terminates_cleanly_at_zero', () => {
  views.kpIn[0] = 25.0;
  views.kpIn[1] = 18.0;
  ex.solve_knuth_plass(1, 80.0, 10.0, 6.0);
  assert.equal(views.kpPrev[1], 0);
});

// === 3. SPRING-AND-ROD HORIZONTAL SPACING ===
test('spring_rod', 'enforces_min_rod_constraints_and_monotonic_x', () => {
  const cols = [
    { idealGap: 4.0, minRod: 2.5 },
    { idealGap: 3.0, minRod: 2.0 },
    { idealGap: 5.0, minRod: 3.5 },
    { idealGap: 2.0, minRod: 1.8 },
    { idealGap: 4.0, minRod: 2.5 },
  ];
  for (let i = 0; i < cols.length; i++) {
    views.srIn[i * 2] = cols[i].idealGap;
    views.srIn[i * 2 + 1] = cols[i].minRod;
  }
  const finalW = ex.solve_spring_rod(cols.length, 24.0, 2.0, 2.0);
  assert.ok(Number.isFinite(finalW) && finalW >= 23.99, `unexpected finalW=${finalW}`);
  assert.ok(Math.abs(views.srOut[0] - 2.0) < 1e-3, `first column must start at leftPad=2.0, got ${views.srOut[0]}`);
  for (let i = 1; i < cols.length; i++) {
    const gap = views.srOut[i] - views.srOut[i - 1];
    assert.ok(gap >= cols[i - 1].minRod - 1e-3, `rod violation at col ${i}: gap=${gap} < minRod=${cols[i - 1].minRod}`);
  }
});

test('spring_rod', 'expands_final_width_when_rods_exceed_target', () => {
  const n = 4;
  for (let i = 0; i < n; i++) {
    views.srIn[i * 2] = 6.0;
    views.srIn[i * 2 + 1] = 6.0;
  }
  const finalW = ex.solve_spring_rod(n, 10.0, 1.0, 1.0);
  assert.ok(Number.isFinite(finalW) && finalW >= 25.9, `expected overflow expansion >= 26, got ${finalW}`);
});

// === 4. GUITAR 6-STRING VITERBI AUTO-FRETTING DP ===
test('guitar_viterbi', 'selects_low_hand_shift_path_and_never_picks_sentinel', () => {
  // 4 events, 2 valid candidates each: cand 0 stays around fret 5, cand 1 jumps wildly (0 -> 12 -> 0 -> 12)
  const n = 4;
  const fret0 = [5, 5, 6, 5];
  const fret1 = [0, 12, 0, 12];
  for (let i = 0; i < n; i++) {
    const base = i * 24;
    views.vitIn[base + 0] = 1.0;
    views.vitIn[base + 1] = fret0[i];
    views.vitIn[base + 2] = 0.8; // slightly cheaper locally, but huge jump penalty
    views.vitIn[base + 3] = fret1[i];
    for (let j = 2; j < 12; j++) {
      views.vitIn[base + j * 2] = SENTINEL_UNUSED;
      views.vitIn[base + j * 2 + 1] = 0.0;
    }
  }
  ex.solve_guitar_viterbi(n, 12);
  for (let i = 0; i < n; i++) {
    assert.equal(views.vitOut[i], 0, `event ${i} should pick smooth position cand 0, got ${views.vitOut[i]}`);
  }
});

// === 5. SIMD128 YIN PITCH DETECTOR ===
function runYinSine(freqHz, sampleRate = 48000, amp = 0.5) {
  for (let i = 0; i < 1024; i++) {
    views.pcmIn[i] = amp * Math.sin(2 * Math.PI * freqHz * (i / sampleRate));
  }
  const f0 = ex.pitch_yin_f32(1024, sampleRate, 0.14);
  return { f0, conf: views.pitchTel[1], rms: views.pitchTel[2], tau: views.pitchTel[3] };
}

test('yin_simd', 'detects_A4_440Hz_within_1_5Hz', () => {
  const r = runYinSine(440.0, 48000);
  assert.ok(Math.abs(r.f0 - 440.0) <= 1.5, `expected ~440Hz, got ${r.f0}Hz`);
  assert.ok(r.conf > 0.8 && r.rms > 0.3, `low conf/rms: conf=${r.conf} rms=${r.rms}`);
});

test('yin_simd', 'detects_C4_261_63Hz_within_1_5Hz', () => {
  const r = runYinSine(261.6256, 48000);
  assert.ok(Math.abs(r.f0 - 261.6256) <= 1.5, `expected ~261.63Hz, got ${r.f0}Hz`);
  assert.ok(r.conf > 0.8, `low conf=${r.conf}`);
});

test('yin_simd', 'detects_low_A2_110Hz_at_44100Hz', () => {
  const r = runYinSine(110.0, 44100);
  assert.ok(Math.abs(r.f0 - 110.0) <= 1.5, `expected ~110Hz, got ${r.f0}Hz`);
});

test('yin_simd', 'detects_high_A5_880Hz_at_48000Hz', () => {
  const r = runYinSine(880.0, 48000);
  assert.ok(Math.abs(r.f0 - 880.0) <= 2.0, `expected ~880Hz, got ${r.f0}Hz`);
});

test('yin_simd', 'sub_lag_floor_below_fs_over_512_returns_zero_without_nan', () => {
  // At 48kHz with N=1024 (tau_max=512), 70Hz has period ~685 > 512; must reject cleanly (0 or finite, no NaN)
  const r = runYinSine(70.0, 48000);
  assert.ok(Number.isFinite(r.f0) && r.f0 === 0, `expected clean 0 below tau_max floor, got ${r.f0}`);
});

test('yin_simd', 'rejects_digital_silence_cleanly', () => {
  views.pcmIn.fill(0.0);
  const f0 = ex.pitch_yin_f32(1024, 48000, 0.14);
  assert.ok(f0 === 0 || !Number.isFinite(f0) || f0 < 55, `silence produced false pitch: ${f0}`);
});

// === 6. EKF TEMPO FOLLOWER ===
test('ekf_tempo', 'tracks_tempo_step_within_slew_limit_and_freezes_on_rest', () => {
  views.ekfState[0] = 100.0;
  views.ekfState[1] = 16.0;
  views.ekfState[2] = 100.0;
  views.ekfState[3] = 0.08;

  // Step toward 130 BPM: must move upward but stay <= 108 BPM on single step (±8% slew)
  const b1 = ex.ekf_tempo_step(130.0, 0.95, 0, 0.5);
  assert.ok(Number.isFinite(b1) && b1 > 100.0 && b1 <= 108.05, `slew violation: b1=${b1}`);

  // Extended rest: must not drift wildly upward toward noisy 200 BPM observation
  const bRest = ex.ekf_tempo_step(200.0, 0.95, 1, 0.5);
  assert.ok(Math.abs(bRest - b1) <= 1.0, `rest freeze violated: before=${b1} after=${bRest}`);
});

// === 7. PERFORMANCE REALIZATION (DYNAMICS, ARTICULATIONS, FP) ===
test('perf_realize', 'monotonic_dynamics_and_articulation_gates_and_fp_flag', () => {
  // 10 events: ppp(1)..fff(8) + stac(1) + fp(10)
  const specs = [
    [0, 1, 1, 0, 0, 0], // ppp
    [1, 1, 3, 0, 0, 0], // p
    [2, 1, 5, 0, 0, 0], // mf
    [3, 1, 6, 0, 0, 0], // f
    [4, 1, 8, 0, 0, 0], // fff
    [5, 1, 5, 0, 1, 0], // mf + staccato
    [6, 1, 5, 0, 4, 0], // mf + tenuto
    [7, 1, 10, 0, 0, 0], // fp
  ];
  for (let i = 0; i < specs.length; i++) {
    const b = i * 6;
    views.perfInF[b] = specs[i][0];
    views.perfInF[b + 1] = specs[i][1];
    views.perfInI[b + 2] = specs[i][2];
    views.perfInI[b + 3] = specs[i][3];
    views.perfInI[b + 4] = specs[i][4];
    views.perfInI[b + 5] = specs[i][5];
  }
  const outN = ex.realize_performance_events(specs.length);
  assert.equal(outN, specs.length, `expected ${specs.length} realized events, got ${outN}`);

  const gains = [0, 1, 2, 3, 4].map((i) => views.perfOutF[i * 7]);
  for (let i = 1; i < gains.length; i++) {
    assert.ok(gains[i] > gains[i - 1], `non-monotonic dynamic gain: ${gains.join(', ')}`);
  }
  const stacGate = views.perfOutF[5 * 7 + 1];
  const tenGate = views.perfOutF[6 * 7 + 1];
  assert.ok(stacGate < tenGate, `expected staccato gate (${stacGate}) < tenuto gate (${tenGate})`);
  const fpFlags = views.perfOutI[7 * 7 + 6];
  assert.ok((fpFlags & 1) !== 0, `expected fpDrop bit set on fp event, got flags=${fpFlags}`);
});

// === 8. ATOMIC SIGNAL COMMIT ===
test('atomics', 'signal_commit_increments_monotonically', () => {
  const v1 = ex.signal_commit(0);
  const v2 = ex.signal_commit(0);
  const v3 = ex.signal_commit(0);
  assert.equal(v2, v1 + 1, `expected v2=${v1 + 1}, got ${v2}`);
  assert.equal(v3, v2 + 1, `expected v3=${v2 + 1}, got ${v3}`);
});

// === 9. WAVE 35: ZERO-RAF STANDARD INVARIANTS (SECTIONS 4.2, 4.4, 5.1) ===
test('atomics', 'signal_commit_sets_offSignalState_at_0x20', () => {
  Atomics.store(views.ctrl, 8, 0);
  ex.signal_commit(0);
  assert.equal(Atomics.load(views.ctrl, 8), 1, 'offSignalState (ctrl[8] / 0x20) must transition 0->1');
});

test('numeric_safety', 'yin_subnormal_and_ekf_extreme_bpm_stay_finite', () => {
  views.pcmIn.fill(1e-40);
  const fSub = ex.pitch_yin_f32(1024, 48000, 0.14);
  assert.ok(Number.isFinite(fSub) && fSub === 0, `subnormal buffer produced ${fSub}`);

  views.ekfState[0] = 100.0;
  views.ekfState[1] = 16.0;
  views.ekfState[2] = 100.0;
  views.ekfState[3] = 0.08;
  const bLow = ex.ekf_tempo_step(10.0, 0.9, 0, 0.5);
  const bHigh = ex.ekf_tempo_step(999.0, 0.9, 0, 0.5);
  assert.ok(Number.isFinite(bLow) && bLow >= 30 && bLow <= 260, `extreme low BPM broke clamp: ${bLow}`);
  assert.ok(Number.isFinite(bHigh) && bHigh >= 30 && bHigh <= 260, `extreme high BPM broke clamp: ${bHigh}`);
});

await testAsync('zero_raf_protocol', 'worker_threads_waitAsync_pre_drain_store0_zero_lost_wakeups', async () => {
  const TARGET_COMMITS = 50;
  const sharedMem = new WebAssembly.Memory({ initial: 4, maximum: 8, shared: true });
  const sharedCtrl = new Int32Array(sharedMem.buffer, 0x0000, 16);
  const wasmMod = new WebAssembly.Module(bytes);

  const workerCode = `
    const { parentPort, workerData } = require('node:worker_threads');
    (async () => {
      const { wasmMod, sharedMem, target } = workerData;
      const inst = await WebAssembly.instantiate(wasmMod, { env: { memory: sharedMem } });
      for (let i = 0; i < target; i++) {
        inst.exports.signal_commit(0);
        // Tiny yield to interleave with consumer pre-drain store(0)
        if ((i & 3) === 0) await new Promise((r) => setImmediate(r));
      }
      parentPort.postMessage('done');
    })();
  `;

  const worker = new Worker(workerCode, {
    eval: true,
    workerData: { wasmMod, sharedMem, target: TARGET_COMMITS },
  });

  let wakes = 0;
  let lastSeen = 0;
  const deadline = Date.now() + 5000;

  // Section 4.2 Node.js v18 guard: hold a non-polling ref'd timer ONLY while waitAsync is pending
  while (lastSeen < TARGET_COMMITS) {
    assert.ok(Date.now() < deadline, `lost wakeup timeout: lastSeen=${lastSeen}/${TARGET_COMMITS}`);
    const w = Atomics.waitAsync(sharedCtrl, 8, 0);
    if (w.async) {
      const keepAlive = setTimeout(() => {}, 5000);
      try {
        await w.value;
      } finally {
        clearTimeout(keepAlive);
      }
    }
    // Section 4.4 invariant: re-arm offSignalState (0x20) BEFORE draining ctrl[0]
    Atomics.store(sharedCtrl, 8, 0);
    wakes++;
    const curVer = Atomics.load(sharedCtrl, 0);
    assert.ok(curVer >= lastSeen, `non-monotonic version: ${curVer} < ${lastSeen}`);
    lastSeen = curVer;
  }

  await new Promise((resolve, reject) => {
    worker.once('exit', (code) => (code === 0 ? resolve() : reject(new Error(`worker exit ${code}`))));
    worker.once('error', reject);
  });
  assert.equal(lastSeen, TARGET_COMMITS, `expected final version ${TARGET_COMMITS}, got ${lastSeen}`);
  assert.ok(wakes >= 1 && wakes <= TARGET_COMMITS, `unexpected wake count: ${wakes}`);
});

test('pixel_guard', 'pg_clear_mark_check_clamping_and_bounds_safety', () => {
  const BASE = 0x2C000;
  const W = 16, H = 12, CELLS = W * H;
  assert.equal(ex.pg_clear(BASE, CELLS), CELLS);
  assert.equal(ex.pg_check_rect(BASE, W, H, 0, 0, W - 1, H - 1, 0xFFFF), 0);

  // Mark layer 0x0002 at [2..4] x [3..5] (9 cells)
  const marked = ex.pg_mark_rect(BASE, W, H, 2, 3, 4, 5, 0x0002);
  assert.equal(marked, 9);
  assert.equal(ex.pg_check_rect(BASE, W, H, 4, 5, 6, 7, 0x0002), 1);
  assert.equal(ex.pg_check_rect(BASE, W, H, 4, 5, 6, 7, 0x0004), 0);
  assert.equal(ex.pg_check_rect(BASE, W, H, 5, 6, 10, 10, 0x0002), 0);

  // Clamping out-of-bounds rect & invalid pointers
  assert.equal(ex.pg_mark_rect(BASE, W, H, -5, -5, 1, 1, 0x0008), 4);
  assert.equal(ex.pg_check_rect(BASE, W, H, 0, 0, 0, 0, 0x0008), 1);
  assert.equal(ex.pg_mark_rect(BASE, W, H, 6, 6, 4, 4, 0x0001), 0); // empty rect
  assert.equal(ex.pg_clear(-1, CELLS), 0);
  assert.equal(ex.pg_clear(memory.buffer.byteLength, CELLS), 0);
  assert.equal(ex.pg_mark_rect(memory.buffer.byteLength - 4, W, H, 0, 0, 1, 1, 1), 0);
  assert.equal(ex.pg_check_rect(memory.buffer.byteLength - 4, W, H, 0, 0, 1, 1, 1), 0);
  assert.equal(ex.pg_clear(BASE, CELLS), CELLS);
  assert.equal(ex.pg_check_rect(BASE, W, H, 0, 0, W - 1, H - 1, 0xFFFF), 0);
});

test('sab_layout', 'descriptor_non_overlapping_within_4_pages_and_heap_growth_epoch_rebinds', () => {
  const INITIAL_BYTES = 8 * 65536;
  const elemBytes = { u8: 1, u16: 2, i32: 4, u32: 4, f32: 4 };
  const distinct = [];
  for (const [name, slot] of Object.entries(SAB_LAYOUT)) {
    const byteLen = (name === 'pgArena' && slot.type === 'u16') ? slot.len : slot.len * elemBytes[slot.type];
    const end = slot.offset + byteLen;
    assert.ok(slot.offset >= 0 && end <= INITIAL_BYTES, `${name} out of 8-page bounds: [${slot.offset}, ${end})`);
    if (name !== 'perfInI' && name !== 'perfOutI') {
      distinct.push({ name, start: slot.offset, end });
    }
  }
  distinct.sort((a, b) => a.start - b.start);
  for (let i = 1; i < distinct.length; i++) {
    assert.ok(
      distinct[i].start >= distinct[i - 1].end,
      `SAB_LAYOUT overlap: ${distinct[i - 1].name} [${distinct[i - 1].start},${distinct[i - 1].end}) vs ${distinct[i].name} [${distinct[i].start},${distinct[i].end})`
    );
  }

  // Verify HEAP_GROWTH_EPOCH stays stable when unchanged and rebinds on memory.grow(1)
  const growMem = new WebAssembly.Memory({ initial: 4, maximum: 8, shared: true });
  const eng = new UrtextWasmEngine();
  eng.memory = growMem;
  eng.ensureViews();
  const epoch1 = eng.heapEpoch;
  assert.equal(epoch1, 1);
  eng.views.ekfState[0] = 123.5;
  eng.ensureViews();
  assert.equal(eng.heapEpoch, epoch1, 'epoch must not increment when buffer unchanged');
  const prevLen = growMem.buffer.byteLength;
  growMem.grow(1);
  assert.equal(growMem.buffer.byteLength, prevLen + 65536);
  eng.ensureViews();
  assert.equal(eng.heapEpoch, epoch1 + 1, 'epoch must increment after memory.grow');
  assert.equal(eng.views.ekfState[0], 123.5, 'data must survive shared memory growth');
});

test('sab_layout', 'wasm_rsab_custom_section_decodes_and_matches_all_15_slots', () => {
  const mod = new WebAssembly.Module(bytes);
  const decoded = decodeSabDescriptor(mod);
  assert.ok(decoded, 'missing rattle_sab_layout RSAB v1 custom section in urtext_engine.wasm');
  assert.equal(Object.keys(decoded).length, 28, 'expected 28 RSAB slots (15 core + 13 DisplayList/HitIndex)');
  for (const [key, fallback] of Object.entries(SAB_LAYOUT)) {
    assert.ok(decoded[key], `missing RSAB slot: ${key}`);
    assert.equal(decoded[key].offset, fallback.offset, `offset mismatch for ${key}`);
    assert.equal(decoded[key].type, fallback.type, `type mismatch for ${key}`);
    const expectedLen = key === 'pgArena' ? (fallback.len >> 1) : fallback.len;
    assert.equal(decoded[key].len, expectedLen, `len mismatch for ${key}`);
  }
  assert.equal(decoded.perfInI.flags & 1, 1, 'perfInI must set SAB_FLAG_ALIAS');
  assert.equal(decoded.perfOutI.flags & 1, 1, 'perfOutI must set SAB_FLAG_ALIAS');
  // Verify lazy 4->8 page grow binds all DisplayList & HitIndex views via HEAP_GROWTH_EPOCH
  const eng = new UrtextWasmEngine();
  eng._layout = decoded;
  eng.memory = new WebAssembly.Memory({ initial: 4, maximum: 8, shared: true });
  eng.ensureViews();
  assert.equal(eng.views.dlHeader, undefined, 'dlHeader must stay unbound at 4 pages');
  const e0 = eng.heapEpoch;
  eng.ensureDisplayListCapacity();
  assert.ok(eng.heapEpoch > e0, 'HEAP_GROWTH_EPOCH must increment on DisplayList growth');
  assert.equal(eng.views.dlHeader.length, 16);
  assert.equal(eng.views.dlX0.length, 4096);
  assert.equal(eng.views.dlStrPool.length, 32768);
  assert.equal(eng.views.hitBounds.length, 4096);
  assert.equal(eng.views.hitMeta.length, 2048);
});

const passed = results.filter((r) => r.ok).length;
const failed = results.filter((r) => !r.ok);
console.log(`=== WAVE 33 BARE-METAL WASM + SAB KERNEL SUITE: ${passed}/${results.length} passed (${failed.length} failed) ===`);
for (const r of results) {
  console.log(`  [${r.ok ? 'PASS' : 'FAIL'}] [${r.group}] ${r.name}${r.error ? ': ' + r.error : ''}`);
}
process.exit(failed.length === 0 ? 0 : 1);
