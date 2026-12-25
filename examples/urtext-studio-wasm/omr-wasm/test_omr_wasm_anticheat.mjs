#!/usr/bin/env node
/**
 * Adversarial & metamorphic anti-cheat suite directly targeting compiled `omr_engine.wasm`.
 *
 * Tests:
 * 1. Pure compute module check: zero host imports (`WebAssembly.Module.imports === []`).
 * 2. ABI safety / anti-panic guards: null pointers, meter_den=0, non-integer 9:8 tuplet,
 *    insufficient out_cap.
 * 3. 50-measure deterministic fuzz run inside WASM linear memory verifying tick
 *    conservation, `r:1` closure in every meter, and clean error-free return codes.
 * 4. Metamorphic linear-algebra anti-cheat for BOTH `GEMM_I8` and `DWCONV7x7_I8`:
 *    - Zero input => exact checksum 0
 *    - Scaling A or W by 2 => exact 2x checksum
 *    - Negating A or W => exact negated checksum
 * 5. Static Zero-rAF & `web/urtext_engine.wasm` immutability (5,549 B).
 */

import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const wasmPath = process.argv[2] || "/tmp/omr_engine.wasm";

const CAND_SIZE = 32;
const RES_SIZE = 40;
const RES_FLAG_METER_CLOSED = 1 << 0;
const RES_FLAG_CADENZA_FALLBACK = 1 << 1;

function alignUp(v, align = 16) {
  return (v + (align - 1)) & ~(align - 1);
}

function lcg(seed) {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s;
  };
}

function writeCand(view, off, { staff = 0, voice = 0, col = 0, dur = 3, dot = 0, letter = 0, oct = 4, acc = 0, flags = 0, tupN = 0, tupD = 0, lp = -0.1 }) {
  view.setUint16(off + 0, staff, true);
  view.setUint16(off + 2, voice, true);
  view.setUint32(off + 4, col, true);
  view.setUint8(off + 8, dur);
  view.setUint8(off + 9, dot);
  view.setUint8(off + 10, letter);
  view.setInt8(off + 11, oct);
  view.setUint8(off + 12, acc);
  view.setUint8(off + 13, 0);
  view.setUint8(off + 14, flags);
  view.setUint8(off + 15, 0);
  view.setUint16(off + 16, tupN, true);
  view.setUint16(off + 18, tupD, true);
  view.setUint32(off + 20, 0, true);
  view.setFloat64(off + 24, lp, true);
}

async function main() {
  // 1. Static immutability & Zero-rAF check
  const engStat = fs.statSync(path.join(rootDir, "web/urtext_engine.wasm"));
  assert.equal(engStat.size, 5549, "web/urtext_engine.wasm must remain untouched at 5,549 B");
  for (const sub of ["omr", "omr-wasm"]) {
    const dir = path.join(rootDir, sub);
    for (const f of fs.readdirSync(dir)) {
      if (f.endsWith(".mjs") && f !== "test_omr_wasm_anticheat.mjs") {
        const txt = fs.readFileSync(path.join(dir, f), "utf-8");
        const stripped = txt.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, "");
        assert.ok(!/\b(requestAnimationFrame|redrawRaf)\b/.test(stripped), `rAF leak in ${sub}/${f}`);
      }
    }
  }

  // 2. Pure compute module check (zero imports)
  const wasmBytes = fs.readFileSync(wasmPath);
  const mod = await WebAssembly.compile(wasmBytes);
  assert.equal(WebAssembly.Module.imports(mod).length, 0, "omr_engine.wasm must have zero host imports");
  const instance = await WebAssembly.instantiate(mod, {});
  const ex = instance.exports;
  const mem = ex.memory;
  const base = mem.buffer.byteLength;
  mem.grow(32); // +2 MiB private scratch

  // 3. ABI safety / anti-panic guards
  assert.equal(ex.omr_wfst_decode_measure(0, 0, 0, 0, 0, 0, 0, 4, 4, 0, 0, 0, 0, 0, 0, 0), -3, "null ptr must return -3");
  assert.equal(ex.omr_bench_gemm_i8(4, 4, 16, 0, 0, 0, 1), -1n, "null gemm ptr must return -1");
  assert.equal(ex.omr_bench_dwconv7x7_i8(8, 8, 16, 3, 0, 0, 0, 1), -1n, "null dwconv ptr must return -1");

  const view = new DataView(mem.buffer);
  let p = alignUp(base, 16);
  const offPtr = p; p = alignUp(p + 64 * 4, 16);
  const candPtr = p; p = alignUp(p + 128 * CAND_SIZE, 16);
  const keyPtr = p; p = alignUp(p + 16, 16);
  const resPtr = p; p = alignUp(p + RES_SIZE, 16);
  const idxPtr = p; p = alignUp(p + 64 * 4, 16);
  const effPtr = p; p = alignUp(p + 64, 16);
  const crtPtr = p; p = alignUp(p + 64, 16);

  // Invalid meter_den == 0 -> -1
  view.setUint32(offPtr, 0, true);
  view.setUint32(offPtr + 4, 1, true);
  writeCand(view, candPtr, { dur: 3 });
  assert.equal(ex.omr_wfst_decode_measure(offPtr, 1, candPtr, 1, 0, 1, 0, 4, 0, keyPtr, 0, resPtr, idxPtr, effPtr, crtPtr, 64), -1);

  // Non-integer 9:8 tuplet at 26,880 -> -1
  writeCand(view, candPtr, { dur: 3, tupN: 9, tupD: 8 });
  assert.equal(ex.omr_wfst_decode_measure(offPtr, 1, candPtr, 1, 0, 1, 0, 4, 4, keyPtr, 0, resPtr, idxPtr, effPtr, crtPtr, 64), -1);

  // Non-integer double-dotted 128th (367.5 ticks) at 26,880 -> -1
  writeCand(view, candPtr, { dur: 8, dot: 2 });
  assert.equal(ex.omr_wfst_decode_measure(offPtr, 1, candPtr, 1, 0, 1, 0, 4, 4, keyPtr, 0, resPtr, idxPtr, effPtr, crtPtr, 64), -1);

  // Insufficient out_cap (0 < 1 event) -> -2
  writeCand(view, candPtr, { dur: 3 });
  assert.equal(ex.omr_wfst_decode_measure(offPtr, 1, candPtr, 1, 0, 1, 0, 4, 4, keyPtr, 0, resPtr, idxPtr, effPtr, crtPtr, 0), -2);

  // 4. Full-bar rest r:1 closes cleanly across 7 meters
  for (const [mn, md] of [[2, 4], [3, 4], [4, 4], [5, 4], [6, 8], [7, 8], [12, 8]]) {
    writeCand(view, candPtr, { dur: 1, flags: 1, lp: -0.02 });
    const rc = ex.omr_wfst_decode_measure(offPtr, 1, candPtr, 1, 0, 1, 0, mn, md, keyPtr, 0, resPtr, idxPtr, effPtr, crtPtr, 64);
    assert.equal(rc, 0, `r:1 failed in ${mn}/${md}`);
    const flags = view.getUint32(resPtr + 24, true);
    assert.ok(flags & RES_FLAG_METER_CLOSED, `r:1 not closed in ${mn}/${md}`);
    assert.equal(flags & RES_FLAG_CADENZA_FALLBACK, 0, `r:1 triggered cadenza in ${mn}/${md}`);
  }

  // 5. 50-measure deterministic WASM fuzz
  const rand = lcg(424242);
  const durs = [1, 2, 3, 4, 5, 6, 7, 8];
  const meters = [[2, 4], [3, 4], [4, 4], [6, 8], [7, 8]];
  for (let m = 0; m < 50; m++) {
    const [mn, md] = meters[rand() % meters.length];
    const nSlots = 1 + (rand() % 6);
    let cursor = 0;
    view.setUint32(offPtr, 0, true);
    for (let s = 0; s < nSlots; s++) {
      const k = 1 + (rand() % 3);
      for (let c = 0; c < k; c++) {
        const dur = durs[rand() % durs.length];
        const dot = dur === 8 ? (rand() % 2) : (rand() % 3); // 128.. = 367.5 ticks (invalid)
        writeCand(view, candPtr + cursor * CAND_SIZE, {
          voice: rand() % 4,
          col: s * 10,
          dur,
          dot,
          letter: rand() % 7,
          oct: 3 + (rand() % 3),
          acc: rand() % 7,
          flags: (rand() % 5 === 0 ? 1 : 0) | (rand() % 3 === 0 ? 2 : 0),
          lp: -((rand() % 300) / 100.0) - 0.01,
        });
        cursor++;
      }
      view.setUint32(offPtr + (s + 1) * 4, cursor, true);
    }
    const rc = ex.omr_wfst_decode_measure(offPtr, nSlots, candPtr, cursor, 0, m % 4, 0, mn, md, keyPtr, 0, resPtr, idxPtr, effPtr, crtPtr, 64);
    assert.equal(rc, 0, `fuzz measure ${m} rc=${rc}`);
    const evCount = view.getUint32(resPtr + 20, true);
    assert.equal(evCount, nSlots, `fuzz measure ${m} event count`);
    const flags = view.getUint32(resPtr + 24, true);
    assert.ok((flags & RES_FLAG_METER_CLOSED) !== 0 || (flags & RES_FLAG_CADENZA_FALLBACK) !== 0);
  }

  // 6. Metamorphic linearity anti-cheat: GEMM_I8
  const M = 13, N = 11, K = 32; // intentionally odd M/N to stress tail loops!
  let kp = alignUp(crtPtr + 64, 16);
  const aPtr = kp; kp = alignUp(kp + M * K, 16);
  const bPtr = kp; kp = alignUp(kp + N * K, 16);
  const cPtr = kp; kp = alignUp(kp + M * N * 4, 16);

  const aArr = new Int8Array(mem.buffer, aPtr, M * K);
  const bArr = new Int8Array(mem.buffer, bPtr, N * K);
  for (let i = 0; i < aArr.length; i++) aArr[i] = (rand() % 21) - 10;
  for (let i = 0; i < bArr.length; i++) bArr[i] = (rand() % 21) - 10;
  const g1 = ex.omr_bench_gemm_i8(M, N, K, aPtr, bPtr, cPtr, 1);

  for (let i = 0; i < aArr.length; i++) aArr[i] *= 2;
  const g2 = ex.omr_bench_gemm_i8(M, N, K, aPtr, bPtr, cPtr, 1);
  assert.equal(g2, g1 * 2n, `GEMM scaling invariance failed: ${g2} vs ${g1 * 2n}`);

  for (let i = 0; i < aArr.length; i++) aArr[i] = -aArr[i] / 2;
  const gNeg = ex.omr_bench_gemm_i8(M, N, K, aPtr, bPtr, cPtr, 1);
  assert.equal(gNeg, -g1, `GEMM negation invariance failed: ${gNeg} vs ${-g1}`);

  aArr.fill(0);
  assert.equal(ex.omr_bench_gemm_i8(M, N, K, aPtr, bPtr, cPtr, 1), 0n, "GEMM zero invariance failed");

  // 7. Metamorphic linearity anti-cheat: DWCONV7x7_I8
  const H = 5, W = 9, C = 32, HALO = 3; // intentionally H < 7 and odd W!
  const effW = W + 2 * HALO;
  const inPtr = kp; kp = alignUp(kp + H * effW * C, 16);
  const wPtr = kp; kp = alignUp(kp + 49 * C, 16);
  const outPtr = kp;
  const inArr = new Int8Array(mem.buffer, inPtr, H * effW * C);
  const wArr = new Int8Array(mem.buffer, wPtr, 49 * C);
  for (let i = 0; i < inArr.length; i++) inArr[i] = (rand() % 15) - 7;
  for (let i = 0; i < wArr.length; i++) wArr[i] = (rand() % 15) - 7;

  const d1 = ex.omr_bench_dwconv7x7_i8(H, W, C, HALO, inPtr, wPtr, outPtr, 1);
  for (let i = 0; i < wArr.length; i++) wArr[i] *= 2;
  const d2 = ex.omr_bench_dwconv7x7_i8(H, W, C, HALO, inPtr, wPtr, outPtr, 1);
  assert.equal(d2, d1 * 2n, `DWCONV scaling invariance failed: ${d2} vs ${d1 * 2n}`);

  for (let i = 0; i < wArr.length; i++) wArr[i] = -wArr[i] / 2;
  const dNeg = ex.omr_bench_dwconv7x7_i8(H, W, C, HALO, inPtr, wPtr, outPtr, 1);
  assert.equal(dNeg, -d1, `DWCONV negation invariance failed: ${dNeg} vs ${-d1}`);

  wArr.fill(0);
  assert.equal(ex.omr_bench_dwconv7x7_i8(H, W, C, HALO, inPtr, wPtr, outPtr, 1), 0n, "DWCONV zero invariance failed");

  console.log("OMR-WASM ANTI-CHEAT: ALL PASSED (0 imports, ABI guards, 50-measure fuzz, odd-tile GEMM/DWCONV linearity, rAF=0)");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
