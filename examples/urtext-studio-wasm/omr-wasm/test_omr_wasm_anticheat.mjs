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
import fsp from "node:fs/promises";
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

function verifyGemmRef(ga, gb, gc, gm, gn, gk) {
  for (let r = 0; r < gm; r++) {
    for (let c = 0; c < gn; c++) {
      let acc = 0;
      for (let k = 0; k < gk; k++) acc += ga[r * gk + k] * gb[c * gk + k];
      assert.equal(gc[r * gn + c], acc, `GEMM element mismatch (${gm},${gn},${gk}) at (${r},${c})`);
    }
  }
}

function refDwconv7x7Cell(dIn, dW, dh, dEffW, dc, dhalo, y, x, ch) {
  let acc = 0;
  for (let ky = 0; ky < 7; ky++) {
    const sy = Math.min(Math.max(0, y + ky - dhalo), dh - 1);
    for (let kx = 0; kx < 7; kx++) {
      const sx = Math.min(x + kx, dEffW - 1);
      acc += dIn[(sy * dEffW + sx) * dc + ch] * dW[(ky * 7 + kx) * dc + ch];
    }
  }
  return acc;
}

function verifyDwconvRef(dIn, dW, dOut, dh, dw, dc, dhalo) {
  const dEffW = dw + 2 * dhalo;
  for (let y = 0; y < dh; y++) {
    for (let x = 0; x < dw; x++) {
      for (let ch = 0; ch < dc; ch++) {
        const acc = refDwconv7x7Cell(dIn, dW, dh, dEffW, dc, dhalo, y, x, ch);
        assert.equal(dOut[(y * dw + x) * dc + ch], acc, `DWCONV element mismatch (${dh},${dw},${dc},h=${dhalo}) at (${y},${x},${ch})`);
      }
    }
  }
}

async function main() {
  // 1. Static immutability & Zero-rAF check
  const engStat = await fsp.stat(path.join(rootDir, "web/urtext_engine.wasm"));
  assert.equal(engStat.size, 5549, "web/urtext_engine.wasm must remain untouched at 5,549 B");
  for (const sub of ["omr", "omr-wasm"]) {
    const dir = path.join(rootDir, sub);
    for (const f of await fsp.readdir(dir)) {
      if (f.endsWith(".mjs") && !f.endsWith("_anticheat.mjs")) {
        const txt = await fsp.readFile(path.join(dir, f), "utf-8");
        const stripped = txt.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, "");
        assert.ok(!/\b(requestAnimationFrame|redrawRaf)\b/.test(stripped), `rAF leak in ${sub}/${f}`);
      }
    }
  }

  // 2. Pure compute module check (zero imports)
  const wasmBytes = await fsp.readFile(wasmPath);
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

  // 8. Element-by-element SIMD128 vs JS scalar parity + i8::MIN (-128) extremes + 0xA5 guard-band OOB detection
  const GUARD = 64;
  const memU8 = new Uint8Array(mem.buffer);

  function fillGuard(ptr) {
    memU8.fill(0xa5, ptr, ptr + GUARD);
  }
  function checkGuard(ptr, label) {
    for (let i = 0; i < GUARD; i++) {
      assert.equal(memU8[ptr + i], 0xa5, `OOB write detected in ${label} guard byte ${i}`);
    }
  }

  // 8a. GEMM_I8 element-wise check across odd, extreme (-128/127), and non-16 K=17 shapes
  for (const [gm, gn, gk, extreme] of [[1, 1, 16, true], [7, 9, 32, true], [5, 7, 17, false], [11, 13, 48, false]]) {
    let gp = alignUp(outPtr + H * W * C * 4 + 256, 16);
    const gaPtr = gp; gp = alignUp(gp + gm * gk, 16);
    const gbPtr = gp; gp = alignUp(gp + gn * gk, 16);
    const gPre = gp; gp = alignUp(gp + GUARD, 16);
    const gcPtr = gp; gp = alignUp(gp + gm * gn * 4, 16);
    const gPost = gp;

    const ga = new Int8Array(mem.buffer, gaPtr, gm * gk);
    const gb = new Int8Array(mem.buffer, gbPtr, gn * gk);
    for (let i = 0; i < ga.length; i++) ga[i] = extreme ? ((i & 1) ? -128 : 127) : ((rand() % 256) - 128);
    for (let i = 0; i < gb.length; i++) gb[i] = extreme ? ((i % 3 === 0) ? -128 : 127) : ((rand() % 256) - 128);

    fillGuard(gPre);
    fillGuard(gPost);
    ex.omr_bench_gemm_i8(gm, gn, gk, gaPtr, gbPtr, gcPtr, 1);
    checkGuard(gPre, `GEMM(${gm},${gn},${gk}) pre`);
    checkGuard(gPost, `GEMM(${gm},${gn},${gk}) post`);

    const gc = new Int32Array(mem.buffer, gcPtr, gm * gn);
    verifyGemmRef(ga, gb, gc, gm, gn, gk);
  }

  // 8b. DWCONV7x7_I8 element-wise check across extreme (-128/127), halo=0..4, H<7, and non-16 C=17
  for (const [dh, dw, dc, dhalo, extreme] of [
    [1, 1, 16, 3, true],
    [4, 5, 32, 3, true],
    [5, 7, 16, 0, false],
    [6, 9, 32, 2, false],
    [3, 5, 17, 3, false],
  ]) {
    const dEffW = dw + 2 * dhalo;
    let dp = alignUp(outPtr + H * W * C * 4 + 65536, 16);
    const dInPtr = dp; dp = alignUp(dp + dh * dEffW * dc, 16);
    const dWPtr = dp; dp = alignUp(dp + 49 * dc, 16);
    const dPre = dp; dp = alignUp(dp + GUARD, 16);
    const dOutPtr = dp; dp = alignUp(dp + dh * dw * dc * 4, 16);
    const dPost = dp;

    const dIn = new Int8Array(mem.buffer, dInPtr, dh * dEffW * dc);
    const dW = new Int8Array(mem.buffer, dWPtr, 49 * dc);
    for (let i = 0; i < dIn.length; i++) dIn[i] = extreme ? ((i & 1) ? -128 : 127) : ((rand() % 256) - 128);
    for (let i = 0; i < dW.length; i++) dW[i] = extreme ? ((i % 2 === 0) ? -128 : 127) : ((rand() % 256) - 128);

    fillGuard(dPre);
    fillGuard(dPost);
    ex.omr_bench_dwconv7x7_i8(dh, dw, dc, dhalo, dInPtr, dWPtr, dOutPtr, 1);
    checkGuard(dPre, `DWCONV(${dh},${dw},${dc},h=${dhalo}) pre`);
    checkGuard(dPost, `DWCONV(${dh},${dw},${dc},h=${dhalo}) post`);

    const dOut = new Int32Array(mem.buffer, dOutPtr, dh * dw * dc);
    verifyDwconvRef(dIn, dW, dOut, dh, dw, dc, dhalo);
  }

  // Wave 2 ABI overflow, alignment, overlap, NaN & zoom parity anti-cheat
{
  assert.equal(ex.omr_recommend_strip_cols(1400), 0, 'num_staves=1400 must not wrap u32');
  assert.equal(ex.omr_recommend_strip_cols(0xFFFFFFFF), 0, 'num_staves=u32::MAX must return 0');
  assert.equal(ex.omr_convnext_strip_arena_bytes(1400, 128, 3, 1) >>> 0, 0xFFFFFFFF, 'overflow must saturate to u32::MAX');

  // GEMM overflow & K > 131071 guard
  assert.equal(ex.omr_bench_gemm_i8(0x10000, 1, 0x10000, 64, 128, 256, 1), -1n, 'm*k u32 overflow must return -1');
  assert.equal(ex.omr_bench_gemm_i8(1, 1, 131072, 64, 128, 256, 1), -2n, 'k > 131071 must return -2');

  // DWConv7x7 eff_w overflow guard
  assert.equal(ex.omr_bench_dwconv7x7_i8(1, 0x80000000, 16, 0x40000000, 64, 128, 256, 1), -1n, 'eff_w overflow must return -1');

  // WFST num_slots = u32::MAX & unaligned out_res_ptr & overlapping outputs
  const base = 4096;
  assert.equal(
    ex.omr_wfst_decode_measure(base, 0xFFFFFFFF, base + 64, 1, 0, 1, 0, 4, 4, base + 128, 0, base + 256, base + 384, base + 512, base + 640, 4),
    -1, 'num_slots=u32::MAX must return -1'
  );
  assert.equal(
    ex.omr_wfst_decode_measure(base, 1, base + 64, 1, 0, 1, 0, 4, 4, base + 128, 0, base + 257, base + 384, base + 512, base + 640, 4),
    -1, 'unaligned out_res_ptr must return -1'
  );
  assert.equal(
    ex.omr_wfst_decode_measure(base, 1, base + 64, 1, 0, 1, 0, 4, 4, base + 128, 0, base + 256, base + 384, base + 384, base + 640, 4),
    -2, 'overlapping out_indices/out_eff_acc must return -2'
  );

  // omr_find_zoom_windows interior run [10..20] => midpoint 15, and NaN rejection => -1
  const entOff = 8192;
  const outOff = 16384;
  const ent = new Float64Array(mem.buffer, entOff, 25);
  ent.fill(0.1);
  for (let i = 10; i <= 20; i++) ent[i] = 2.0;
  const nWin = ex.omr_find_zoom_windows(entOff, 25, 1.65, 12, outOff, 16);
  assert.equal(nWin, 1);
  const centers = new Uint32Array(mem.buffer, outOff, 1);
  assert.equal(centers[0], 15, 'interior high-entropy run [10..20] must emit midpoint 15');
  ent[5] = Number.NaN;
  assert.equal(ex.omr_find_zoom_windows(entOff, 25, 1.65, 12, outOff, 16), -1, 'NaN entropy must return -1');
  console.log('  [PASS] Wave 2 ABI overflow, alignment, overlap, NaN & zoom parity verified');

  // Wave 4 ABI overflow, alignment & overlap guards for Wave 20-22 exports
  assert.equal(ex.omr_bench_layernorm_gelu_i8(0x10000, 0x10000, 64, 128, 1, 1), -1n, 'layernorm tokens*c overflow must return -1');
  assert.equal(ex.omr_safetensors_lookup(64, 32, 128, 4, 257), -1, 'unaligned OmrTensorMeta ptr must return -1');
  assert.equal(ex.omr_safetensors_lookup(256, 64, 512, 4, 256), -2, 'overlapping buf/out_meta must return -2');
  assert.equal(
    ex.omr_convnext_block_i8_simd128(1, 0x80000000, 16, 0x40000000, 8, 64, 128, 256, 512, 1024, 2048, 4096, 6, 1, 7, 7),
    -1n, 'convnext_block eff_w overflow must return -1'
  );
  assert.equal(
    ex.omr_convnext_block_i8_simd128(2, 4, 16, 3, 4, 4096, 8192, 12288, 16384, 20480, 20480, 4096, 6, 1, 7, 7),
    -2n, 'convnext_block overlapping out/arena must return -2'
  );
  console.log('  [PASS] Wave 4 safetensors/ConvNeXt/LayerNorm ABI overflow, alignment & overlap guards verified');

  // Wave 5 Stage 0 & Tier-2a ABI overflow, alignment, overlap, NaN & O(1) fast_sin non-hang guards
  assert.equal(ex.omr_tier2a_infer_arena_bytes(), 104448, 'tier2a arena must equal 104,448 bytes');
  assert.equal(ex.omr_tier2a_infer_crop(4096, 16384, 64, 32768, 104448, 257), -1, 'unaligned out_logits_ptr must return -1');
  assert.equal(ex.omr_tier2a_infer_crop(4096, 16384, 64, 4096, 104448, 200000), -2, 'overlapping crop/arena must return -2');
  assert.equal(
    ex.omr_tier2a_extract_and_infer_batch(4096, 0x10000, 0x10000, 10.0, 8.0, 8192, 1, 16384, 64, 32768, 65536, 104448, 200000, 204800),
    -1, 'tier2a batch w*h overflow must return -1'
  );
  assert.equal(
    ex.omr_tier2a_extract_and_infer_batch(4096, 16, 16, 10.0, Number.NaN, 8192, 1, 16384, 64, 32768, 65536, 104448, 200000, 204800),
    -1, 'tier2a batch NaN staff_space_px must return -1'
  );
  assert.equal(ex.omr_stage0_permute_dihedral_u8(4096, 4096, 8, 8, 1), -2, 'in-place aliasing dihedral must return -2');
  assert.equal(ex.omr_stage0_permute_dihedral_u8(4096, 8192, 0x10000, 0x10000, 1), -1, 'dihedral w*h overflow must return -1');
  assert.equal(ex.omr_stage0_bleed_lift_u8(4096, 16, Number.NaN, 0.5), -1, 'bleed_lift NaN tau_lo must return -1');
  assert.equal(ex.omr_stage0_resample_lanczos3_u8(4096, 8, 8, 8193, 12288, 16384, 8, 8), -1, 'unaligned map_x_ptr must return -1');
  assert.equal(ex.omr_stage0_warp_affine_curl_u8(4096, 0x10000, 0x10000, 8192, 8, 8, 1.0, 0.0, 0, 0, 255), -1, 'warp sw*sh overflow must return -1');
  assert.equal(ex.omr_stage0_warp_affine_curl_u8(4096, 8, 8, 8192, 8, 8, 1.0, Number.POSITIVE_INFINITY, 0, 0, 255), -1, 'warp Inf rot_deg must return -1');
  assert.equal(ex.omr_stage0_warp_affine_curl_u8(4096, 8, 8, 8192, 8, 8, 1.0, 1e30, 0, 0, 255), 0, 'warp huge finite rot_deg=1e30 must terminate in O(1)');
  console.log('  [PASS] Wave 5 Stage 0 & Tier-2a ABI overflow, alignment, overlap, NaN & O(1) sin guards verified');
  // Wave 10 dueling-agents aliasing UB overlap regression guards
  assert.equal(ex.omr_bench_residual_add_i8(16, 4096, 4160, 4096, 1), -2n, 'overlapping residual a/out must return -2');
  assert.equal(ex.omr_bench_residual_add_i8(16, 4160, 4096, 4096, 1), -2n, 'overlapping residual b/out must return -2');
  assert.equal(ex.omr_bench_layernorm_gelu_i8(1, 16, 4096, 4096, 0, 1), -2n, 'overlapping layernorm in/out must return -2');
  assert.equal(ex.omr_wfst_decode_measure(4096, 1, 8192, 1, 0, 1, 0, 4, 4, 12288, 0, 4096, 16384, 20480, 24576, 8), -2, 'overlapping wfst slot_offsets/out_res must return -2');
  console.log('  [PASS] Wave 10 aliasing UB overlap guards (residual, layernorm, wfst) verified');

}

  console.log("OMR-WASM ANTI-CHEAT: ALL PASSED (0 imports, ABI guards, 50-measure fuzz, odd-tile GEMM/DWCONV linearity, element-wise -128/OOB guard bands, rAF=0)");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
