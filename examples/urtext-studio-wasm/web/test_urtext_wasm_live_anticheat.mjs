// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-mock live execution, canary-guard isolation, and differential anti-cheat suite
// for compiled `web/urtext_engine.wasm` (5,549 B, 10 exports) & `web/urtext_wasm_bridge.mjs`.

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  SAB_LAYOUT,
  UrtextWasmEngine,
  bindSabViews,
  decodeSabDescriptor,
} from "./urtext_wasm_bridge.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WASM_PATH = path.join(HERE, "urtext_engine.wasm");
const wasmBytes = await fsp.readFile(WASM_PATH);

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

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log(`PASS: ${name}`);
}

const mod = new WebAssembly.Module(wasmBytes);
const binLayout = decodeSabDescriptor(mod);
assert.ok(binLayout !== null, "decodeSabDescriptor(mod) returned null");

// Inter-region gaps inside pages 0..4 (must NEVER be modified by any kernel)
const CANARY_GAPS = [
  [0x0040, 0x0100],
  [0x1108, 0x1140],
  [0x1544, 0x1600],
  [0x2e00, 0x3000],
  [0x1b800, 0x1c000],
  [0x1d880, 0x1e000],
  [0x2b000, 0x2c000],
];

function instantiateEngine(initialPages = 4) {
  const memory = new WebAssembly.Memory({ initial: initialPages, maximum: 8, shared: true });
  const instance = new WebAssembly.Instance(mod, { env: { memory } });
  const engine = new UrtextWasmEngine();
  engine.memory = memory;
  engine.exports = instance.exports;
  engine._layout = binLayout;
  engine.ready = true;
  engine.shared = true;
  engine.ensureViews();
  return { memory, instance, exports: instance.exports, engine };
}

function paintCanaries(buf) {
  const u8 = new Uint8Array(buf);
  for (const [lo, hi] of CANARY_GAPS) u8.fill(0xa5, lo, hi);
}

function assertCanariesIntact(buf, label) {
  const u8 = new Uint8Array(buf);
  for (const [lo, hi] of CANARY_GAPS) {
    for (let i = lo; i < hi; i++) {
      assert.equal(u8[i], 0xa5, `${label}: canary corrupted at 0x${i.toString(16)} (got 0x${u8[i].toString(16)})`);
    }
  }
}

test("1. Live instantiation, 4->8 page memory.grow epoch rebind, and canary-guarded max-capacity sweep across all 10 exports", () => {
  const { memory, exports, engine } = instantiateEngine(4);
  assert.equal(memory.buffer.byteLength, 4 * 65536);
  paintCanaries(memory.buffer);

  // Max-capacity Knuth-Plass (n=256)
  const views = engine.ensureViews();
  for (let i = 0; i < 256; i++) {
    views.kpIn[i * 2] = 18 + (i % 7);
    views.kpIn[i * 2 + 1] = 12 + (i % 5);
  }
  const kpRet = exports.solve_knuth_plass(256, 120, 12, 8);
  assert.ok(Number.isFinite(kpRet) && kpRet >= 0);

  // Max-capacity Spring-and-Rod (n=512)
  for (let i = 0; i < 512; i++) {
    views.srIn[i * 2] = 3.0;
    views.srIn[i * 2 + 1] = 1.5;
  }
  const srW = exports.solve_spring_rod(512, 1600, 2.0, 2.0);
  assert.ok(Number.isFinite(srW) && srW >= 1599);

  // Max-capacity Guitar Viterbi (n=512, numCands=12)
  for (let i = 0; i < 512; i++) {
    for (let c = 0; c < 12; c++) {
      views.vitIn[(i * 12 + c) * 2] = (i + c) % 5;
      views.vitIn[(i * 12 + c) * 2 + 1] = c;
    }
  }
  exports.solve_guitar_viterbi(512, 12);
  for (let i = 0; i < 512; i++) {
    assert.ok(views.vitOut[i] >= 0 && views.vitOut[i] < 12, `vitOut[${i}] OOB: ${views.vitOut[i]}`);
  }

  // Max-capacity YIN + EKF + Performance Realization (n=1024) + PagePixelGuard (40,960 u16 cells)
  views.pcmIn.fill(0);
  exports.pitch_yin_f32(1024, 48000, 0.14);
  views.ekfState[0] = 120;
  views.ekfState[1] = 16;
  views.ekfState[2] = 120;
  views.ekfState[3] = 0.08;
  exports.ekf_tempo_step(122, 0.85, 0, 0.25);

  for (let i = 0; i < 1024; i++) {
    views.perfInF[i * 6] = i * 0.5;
    views.perfInF[i * 6 + 1] = 0.5;
    views.perfInF[i * 6 + 2] = 0.8;
    views.perfInF[i * 6 + 3] = 0;
    views.perfInI[i * 6 + 4] = 0;
    views.perfInI[i * 6 + 5] = 0;
  }
  exports.realize_performance_events(1024);
  exports.pg_clear(SAB_LAYOUT.pgArena.offset, SAB_LAYOUT.pgArena.len);
  exports.pg_mark_rect(SAB_LAYOUT.pgArena.offset, 200, 200, 0, 0, 199, 199, 0x0001);
  assert.equal(exports.pg_check_rect(SAB_LAYOUT.pgArena.offset, 200, 200, 10, 10, 20, 20, 0x0001) > 0, true);

  // signal_commit atomic increment on ctrl[0]
  const c0Before = Atomics.load(views.ctrl, 0);
  exports.signal_commit(0);
  assert.equal(Atomics.load(views.ctrl, 0), c0Before + 1);

  assertCanariesIntact(memory.buffer, "max-capacity sweep");

  // Grow 4 -> 8 pages and verify DisplayList + HitIndex views bind cleanly
  memory.grow(4);
  const v8 = bindSabViews(memory.buffer, binLayout);
  assert.equal(v8.dlHeader.length, 16);
  assert.equal(v8.dlX0.length, 4096);
  assert.equal(v8.dlStrPool.length, 32768);
  assert.equal(v8.hitBounds.length, 4096);
  assert.equal(v8.hitMeta.length, 2048);
  assertCanariesIntact(memory.buffer, "post-grow(4->8)");
});

test("2. Differential fuzz: solve_spring_rod (50 random measures) enforces monotonicity, minRod, and exact padding", () => {
  const { exports, engine } = instantiateEngine(4);
  const views = engine.ensureViews();
  const rng = mulberry32(0x13370001);

  for (let t = 0; t < 50; t++) {
    const n = 2 + Math.floor(rng() * 64);
    const leftPad = 1.0 + rng() * 3.0;
    const rightPad = 1.0 + rng() * 3.0;
    let sumMin = leftPad + rightPad;
    const minRods = [];
    for (let i = 0; i < n; i++) {
      const minRod = 0.8 + rng() * 2.5;
      const idealGap = minRod + rng() * 4.0;
      views.srIn[i * 2] = idealGap;
      views.srIn[i * 2 + 1] = minRod;
      minRods.push(minRod);
      sumMin += minRod;
    }
    const targetW = sumMin * (0.7 + rng() * 1.1);
    const finalW = exports.solve_spring_rod(n, targetW, leftPad, rightPad);
    assert.ok(Number.isFinite(finalW) && finalW >= sumMin - 1e-2, `trial ${t}: finalW=${finalW} < sumMin=${sumMin}`);
    assert.ok(Math.abs(views.srOut[0] - leftPad) < 1e-3, `trial ${t}: srOut[0] != leftPad`);
    for (let i = 1; i < n; i++) {
      const gap = views.srOut[i] - views.srOut[i - 1];
      assert.ok(gap >= minRods[i - 1] - 1e-3, `trial ${t}: gap ${gap} < minRod ${minRods[i - 1]}`);
    }
  }
});

test("3. Differential fuzz: pg_clear / pg_mark_rect / pg_check_rect bit-exact vs JS 2D bitmask grid (100 rects)", () => {
  const { exports, engine } = instantiateEngine(4);
  const W = 160;
  const H = 160;
  const base = SAB_LAYOUT.pgArena.offset;
  const jsGrid = new Uint16Array(W * H);
  exports.pg_clear(base, W * H);
  const rng = mulberry32(0x13370002);

  for (let t = 0; t < 100; t++) {
    const x0 = Math.floor(rng() * W);
    const y0 = Math.floor(rng() * H);
    const x1 = Math.min(W - 1, x0 + Math.floor(rng() * 20));
    const y1 = Math.min(H - 1, y0 + Math.floor(rng() * 20));
    const mask = 1 << Math.floor(rng() * 8);

    if (t % 2 === 0) {
      const marked = exports.pg_mark_rect(base, W, H, x0, y0, x1, y1, mask);
      assert.equal(marked, (x1 - x0 + 1) * (y1 - y0 + 1), `trial ${t}: pg_mark_rect count mismatch`);
      for (let y = y0; y <= y1; y++) {
        for (let x = x0; x <= x1; x++) jsGrid[y * W + x] |= mask;
      }
    } else {
      const wasmHits = exports.pg_check_rect(base, W, H, x0, y0, x1, y1, mask);
      let jsHits = 0;
      for (let y = y0; y <= y1; y++) {
        for (let x = x0; x <= x1; x++) {
          if ((jsGrid[y * W + x] & mask) !== 0) jsHits++;
        }
      }
      const expectedHit = jsHits > 0 ? 1 : 0;
      assert.equal(wasmHits, expectedHit, `trial ${t}: pg_check_rect mismatch wasm=${wasmHits} vs expected=${expectedHit}`);
    }
  }
});

test("4. Live YIN pitch accuracy (110/220/440/880 Hz + silence) and EKF bridge dt<=0/NaN & rest-freeze invariants", () => {
  const { exports, engine } = instantiateEngine(4);
  const views = engine.ensureViews();
  const sr = 48000;

  for (const freq of [110, 220, 440, 880]) {
    for (let i = 0; i < 1024; i++) {
      views.pcmIn[i] = 0.6 * Math.sin((2 * Math.PI * freq * i) / sr);
    }
    const f0 = exports.pitch_yin_f32(1024, sr, 0.14);
    assert.ok(Math.abs(f0 - freq) < 2.0, `YIN ${freq} Hz drifted: got ${f0}`);
    assert.ok(views.pitchTel[1] > 0.85, `YIN ${freq} Hz low conf: ${views.pitchTel[1]}`);
    assert.ok(Number.isFinite(views.pitchTel[2]) && views.pitchTel[2] > 0.3, "YIN RMS invalid");
  }

  // Silence must return 0 Hz
  views.pcmIn.fill(0);
  assert.equal(exports.pitch_yin_f32(1024, sr, 0.14), 0);

  // EKF bridge invariants: dt <= 0 and NaN must be strict no-ops; rest-freeze preserves BPM
  views.ekfState[0] = 100;
  views.ekfState[1] = 16;
  views.ekfState[2] = 100;
  views.ekfState[3] = 0.08;
  assert.equal(engine.stepEkfTempo(140, 0.9, false, -1.0), 100, "Negative dt mutated EKF state");
  assert.equal(engine.stepEkfTempo(140, 0.9, false, 0.0), 100, "Zero dt mutated EKF state");
  assert.equal(engine.stepEkfTempo(NaN, 0.9, false, 0.5), 100, "NaN obsBpm mutated EKF state");
  assert.equal(views.ekfState[1], 16, "Invalid dt/NaN mutated EKF variance");

  // Rest freeze: isRest=true keeps estimate stable
  const restBpm = engine.stepEkfTempo(180, 0.95, true, 0.5);
  assert.ok(Math.abs(restBpm - 100) < 1e-4, `EKF rest-freeze failed: got ${restBpm}`);
});

test("5. Hardened decodeSabDescriptor rejects overlapping non-alias, unaligned, bad flags, non-zero reserved, len=0, and OOB RSAB payloads", () => {
  const valid = new Uint8Array(WebAssembly.Module.customSections(mod, "rattle_sab_layout")[0]);
  const makeCorrupted = (mutateFn) => {
    const copy = new Uint8Array(valid);
    mutateFn(new DataView(copy.buffer, copy.byteOffset, copy.byteLength));
    return copy;
  };

  // Unaligned f32 offset (slot 1 @ byte 8 + 16 + 4 -> set offset to 0x0101)
  assert.equal(decodeSabDescriptor(makeCorrupted((dv) => dv.setUint32(8 + 16 + 4, 0x0101, true))), null, "Accepted unaligned offset");
  // Invalid flags = 4 (> 3)
  assert.equal(decodeSabDescriptor(makeCorrupted((dv) => dv.setUint8(8 + 13, 4))), null, "Accepted flags > 3");
  // Non-zero reserved field
  assert.equal(decodeSabDescriptor(makeCorrupted((dv) => dv.setUint16(8 + 14, 1, true))), null, "Accepted non-zero reserved");
  // Zero length slot
  assert.equal(decodeSabDescriptor(makeCorrupted((dv) => dv.setUint32(8 + 8, 0, true))), null, "Accepted len === 0");
  // OOB slot exceeding 8 pages (0x80000)
  assert.equal(decodeSabDescriptor(makeCorrupted((dv) => dv.setUint32(8 + 4, 0x7fff0, true))), null, "Accepted OOB slot");
  // Overlapping non-alias slots: move slot 1 (kpIn, non-alias) to offset 0 (same as ctrl)
  assert.equal(decodeSabDescriptor(makeCorrupted((dv) => dv.setUint32(8 + 16 + 4, 0, true))), null, "Accepted overlapping non-alias slots");
});


test("6. Bridge solveSpringRod and _runYinOnSab sanitize NaN inputs without propagating NaN telemetry", () => {
  const { engine } = instantiateEngine(4);
  const views = engine.ensureViews();
  // NaN in srIn / targetW must produce finite finalW and finite xs
  const srRes = engine.solveSpringRod([{ idealGap: NaN, minRod: 1.5 }, { idealGap: 3, minRod: NaN }], NaN, NaN, NaN);
  assert.ok(Number.isFinite(srRes.finalW), `solveSpringRod leaked NaN finalW=${srRes.finalW}`);
  for (let i = 0; i < srRes.xs.length; i++) {
    assert.ok(Number.isFinite(srRes.xs[i]), `solveSpringRod leaked NaN xs[${i}]`);
  }
  // NaN sample in pcmIn must never leak NaN rms or conf out of _runYinOnSab
  views.pcmIn.fill(0);
  views.pcmIn[10] = NaN;
  const yinRes = engine._runYinOnSab(48000, 0.14);
  if (yinRes !== null) {
    assert.ok(Number.isFinite(yinRes.rms), `_runYinOnSab leaked NaN rms=${yinRes.rms}`);
    assert.ok(Number.isFinite(yinRes.conf), `_runYinOnSab leaked NaN conf=${yinRes.conf}`);
    assert.ok(Number.isFinite(yinRes.hz), `_runYinOnSab leaked NaN hz=${yinRes.hz}`);
  }
});

console.log(`ALL ${passed} LIVE URTEXT WASM KERNEL & CANARY ANTI-CHEAT TESTS PASSED`);
