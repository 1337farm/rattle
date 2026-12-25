#!/usr/bin/env node
/**
 * Real WebAssembly SIMD128 parity & GMAC/s benchmark harness for `omr-wasm`.
 *
 * Strictly isolated from `web/urtext_engine.wasm` (5,549 B, max=8 shared pages)
 * and contains zero `requestAnimationFrame` loops.
 *
 * Usage:
 *   node omr-wasm/bench_omr_wasm.mjs [/tmp/omr_engine.wasm]
 */

import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const wasmPath = process.argv[2] || "/tmp/omr_engine.wasm";
const goldenPath = path.resolve(__dirname, "../omr/fixtures/omr64m_wfst_golden.json");

const BASE_DUR_MAP = { "0": 0, "1": 1, "2": 2, "4": 3, "8": 4, "16": 5, "32": 6, "64": 7, "128": 8 };
const ACC_MAP = { "": 0, "#": 1, "b": 2, "n": 3, "##": 4, "bb": 5, "x": 6 };
const LETTER_MAP = { C: 0, D: 1, E: 2, F: 3, G: 4, A: 5, B: 6 };
const NOTEHEAD_MAP = { normal: 0, diamond: 1, xhead: 2, slash: 3, tri: 4, sq: 5 };

const CAND_SIZE = 32; // sizeof(CandidateEvent) with #[repr(C)]
const RES_SIZE = 40;  // sizeof(DecodeMeasureResult) with #[repr(C)]
const RES_FLAG_METER_CLOSED = 1 << 0;
const RES_FLAG_CADENZA_FALLBACK = 1 << 1;
const RES_FLAG_ANACRUSIS_USED = 1 << 2;

function alignUp(v, align = 16) {
  return (v + (align - 1)) & ~(align - 1);
}

function writeCandidate(view, offset, c) {
  view.setUint16(offset + 0, c.staff_index, true);
  view.setUint16(offset + 2, c.voice_index, true);
  view.setUint32(offset + 4, c.col, true);
  view.setUint8(offset + 8, BASE_DUR_MAP[c.base_dur] ?? 3);
  view.setUint8(offset + 9, c.dot_count ?? 0);
  view.setUint8(offset + 10, LETTER_MAP[(c.pitch_letter || "C").toUpperCase()] ?? 0);
  view.setInt8(offset + 11, c.octave ?? 4);
  view.setUint8(offset + 12, ACC_MAP[c.accidental ?? ""] ?? 0);
  view.setUint8(offset + 13, NOTEHEAD_MAP[c.notehead ?? "normal"] ?? 0);
  const flags = (c.is_rest ? 1 : 0) | (c.in_slur ? 2 : 0);
  view.setUint8(offset + 14, flags);
  view.setUint8(offset + 15, 0);
  const tupN = c.tuplet_ratio ? c.tuplet_ratio[0] : 0;
  const tupD = c.tuplet_ratio ? c.tuplet_ratio[1] : 0;
  view.setUint16(offset + 16, tupN, true);
  view.setUint16(offset + 18, tupD, true);
  view.setUint32(offset + 20, 0, true);
  view.setFloat64(offset + 24, c.log_prob ?? 0.0, true);
}

function median(values) {
  const s = [...values].sort((a, b) => a - b);
  return s[Math.floor(s.length / 2)];
}

async function main() {
  const wasmBytes = fs.readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  const ex = instance.exports;
  const mem = ex.memory;

  // Grow memory strictly past Rust's static data/stack so JS scratch never overlaps.
  const scratchBase = mem.buffer.byteLength;
  mem.grow(64); // +4 MiB private scratch arena

  assert.equal(ex.omr_ticks_per_whole(), 26880, "omr_ticks_per_whole mismatch");
  assert.equal(ex.omr_recommend_strip_cols(2), 128, "S=2 strip mismatch");
  assert.equal(ex.omr_recommend_strip_cols(4), 96, "S=4 strip mismatch");
  assert.equal(ex.omr_convnext_strip_arena_bytes(2, 128, 3, 1), 9584640);
  assert.equal(ex.omr_convnext_strip_arena_bytes(4, 96, 3, 1), 14450688);

  // 1. Golden fixture WFST parity directly inside compiled omr_engine.wasm
  const golden = JSON.parse(fs.readFileSync(goldenPath, "utf-8"));
  let passedMeasures = 0;

  for (const mc of golden.measure_cases) {
    const inp = mc.input;
    const exp = mc.expected;
    const flatCands = [];
    const slotOffsets = [0];
    for (const sl of inp.slots) {
      for (const c of sl.candidates) flatCands.push(c);
      slotOffsets.push(flatCands.length);
    }

    const view = new DataView(mem.buffer);
    let ptr = alignUp(scratchBase, 16);

    const offPtr = ptr;
    slotOffsets.forEach((v, i) => view.setUint32(offPtr + i * 4, v, true));
    ptr = alignUp(ptr + slotOffsets.length * 4, 16);

    const candPtr = ptr;
    flatCands.forEach((c, i) => writeCandidate(view, candPtr + i * CAND_SIZE, c));
    ptr = alignUp(ptr + flatCands.length * CAND_SIZE, 16);

    const keyPtr = ptr;
    const ksBytes = new Uint8Array(mem.buffer, keyPtr, 7);
    ksBytes.fill(0);
    for (const [letter, acc] of Object.entries(inp.key_sig_accidentals || {})) {
      const li = LETTER_MAP[letter.toUpperCase()];
      if (li !== undefined) ksBytes[li] = ACC_MAP[acc] ?? 0;
    }
    ptr = alignUp(ptr + 7, 16);

    const resPtr = ptr;
    ptr = alignUp(ptr + RES_SIZE, 16);
    const outCap = 64;
    const outIdxPtr = ptr;
    ptr = alignUp(ptr + outCap * 4, 16);
    const outEffPtr = ptr;
    ptr = alignUp(ptr + outCap, 16);
    const outCrtPtr = ptr;

    const rc = ex.omr_wfst_decode_measure(
      offPtr,
      inp.slots.length,
      candPtr,
      flatCands.length,
      inp.staff_index,
      inp.measure_index,
      inp.voice_index,
      inp.meter[0],
      inp.meter[1],
      keyPtr,
      0, // NULL => default WfstConfig
      resPtr,
      outIdxPtr,
      outEffPtr,
      outCrtPtr,
      outCap,
    );
    assert.equal(rc, 0, `WASM decode failed on ${mc.id}: rc=${rc}`);

    const totalTicks = view.getUint32(resPtr + 12, true);
    const expectedTicks = view.getUint32(resPtr + 16, true);
    const eventCount = view.getUint32(resPtr + 20, true);
    const flags = view.getUint32(resPtr + 24, true);
    const marginNats = view.getFloat64(resPtr + 32, true);

    assert.equal(totalTicks, exp.total_ticks, `${mc.id}: total_ticks`);
    assert.equal(expectedTicks, exp.expected_ticks, `${mc.id}: expected_ticks`);
    assert.equal(eventCount, exp.events.length, `${mc.id}: event_count`);
    assert.equal(Boolean(flags & RES_FLAG_METER_CLOSED), exp.meter_closed, `${mc.id}: meter_closed`);
    assert.equal(Boolean(flags & RES_FLAG_CADENZA_FALLBACK), exp.cadenza_fallback, `${mc.id}: cadenza_fallback`);
    assert.equal(Boolean(flags & RES_FLAG_ANACRUSIS_USED), exp.anacrusis_used, `${mc.id}: anacrusis_used`);
    assert.ok(Math.abs(marginNats - exp.margin_nats) < 1e-9, `${mc.id}: margin_nats=${marginNats} vs ${exp.margin_nats}`);

    const effBytes = new Uint8Array(mem.buffer, outEffPtr, eventCount);
    const crtBytes = new Uint8Array(mem.buffer, outCrtPtr, eventCount);
    for (let i = 0; i < eventCount; i++) {
      const expAcc = ACC_MAP[exp.effective_accidentals[i] ?? ""] ?? 0;
      assert.equal(effBytes[i], expAcc, `${mc.id}[${i}]: eff_acc`);
      assert.equal(Boolean(crtBytes[i]), Boolean(exp.courtesy_naturals[i]), `${mc.id}[${i}]: courtesy_natural`);
    }
    passedMeasures++;
  }

  // 2. Real SIMD128 INT8 GEMM microbenchmark (M=64, N=128, K=256)
  const M = 64, N = 128, K = 256, gemmIters = 10;
  let bPtr = alignUp(scratchBase, 16);
  const aPtr = bPtr;
  const aArr = new Int8Array(mem.buffer, aPtr, M * K);
  for (let i = 0; i < aArr.length; i++) aArr[i] = ((i * 7 + 3) % 15) - 7;
  bPtr = alignUp(bPtr + M * K, 16);
  const matBPtr = bPtr;
  const bArr = new Int8Array(mem.buffer, matBPtr, N * K);
  for (let i = 0; i < bArr.length; i++) bArr[i] = ((i * 5 + 1) % 15) - 7;
  bPtr = alignUp(bPtr + N * K, 16);
  const cPtr = bPtr;

  for (let w = 0; w < 3; w++) ex.omr_bench_gemm_i8(M, N, K, aPtr, matBPtr, cPtr, 1);
  const gemmSamplesMs = [];
  let gemmChecksum = 0n;
  for (let r = 0; r < 5; r++) {
    const t0 = performance.now();
    gemmChecksum = ex.omr_bench_gemm_i8(M, N, K, aPtr, matBPtr, cPtr, gemmIters);
    gemmSamplesMs.push(performance.now() - t0);
  }
  const gemmMedMs = median(gemmSamplesMs);
  const gemmMacs = M * N * K * gemmIters;
  const gemmGmacS = (gemmMacs / 1e9) / (gemmMedMs / 1e3);

  // 3. Real SIMD128 DWConv7x7 INT8 microbenchmark (H=32, strip=128, C=64, halo=3)
  const H = 32, W = 128, C = 64, HALO = 3, dwIters = 4;
  const effW = W + 2 * HALO;
  let dPtr = alignUp(scratchBase, 16);
  const inPtr = dPtr;
  const inArr = new Int8Array(mem.buffer, inPtr, H * effW * C);
  for (let i = 0; i < inArr.length; i++) inArr[i] = ((i * 3) % 11) - 5;
  dPtr = alignUp(dPtr + H * effW * C, 16);
  const wPtr = dPtr;
  const wArr = new Int8Array(mem.buffer, wPtr, 49 * C);
  for (let i = 0; i < wArr.length; i++) wArr[i] = ((i * 11) % 9) - 4;
  dPtr = alignUp(dPtr + 49 * C, 16);
  const outPtr = dPtr;

  for (let w = 0; w < 2; w++) ex.omr_bench_dwconv7x7_i8(H, W, C, HALO, inPtr, wPtr, outPtr, 1);
  const dwSamplesMs = [];
  let dwChecksum = 0n;
  for (let r = 0; r < 5; r++) {
    const t0 = performance.now();
    dwChecksum = ex.omr_bench_dwconv7x7_i8(H, W, C, HALO, inPtr, wPtr, outPtr, dwIters);
    dwSamplesMs.push(performance.now() - t0);
  }
  const dwMedMs = median(dwSamplesMs);
  const dwMacs = H * W * C * 49 * dwIters;
  const dwGmacS = (dwMacs / 1e9) / (dwMedMs / 1e3);

  const projS2Sec = 535.21 / gemmGmacS;
  const projS4Sec = 1109.18 / gemmGmacS;

  console.log(`OMR-WASM PARITY: ${passedMeasures}/${golden.measure_cases.length} golden measures BIT-EXACT (${wasmBytes.length} B wasm)`);
  console.log(`BENCH GEMM_I8 (${M}x${N}x${K} x${gemmIters}): ${gemmMedMs.toFixed(2)} ms median -> ${gemmGmacS.toFixed(2)} GMAC/s (checksum=${gemmChecksum})`);
  console.log(`BENCH DWCONV7x7_I8 (${H}x${W}x${C} halo=${HALO} x${dwIters}): ${dwMedMs.toFixed(2)} ms median -> ${dwGmacS.toFixed(2)} GMAC/s (checksum=${dwChecksum})`);
  // 4. Wave 20 SIMD128 Residual Add & LayerNorm+GELU fused microbenchmarks
  const resLen = 262144, resIters = 20;
  let rPtr = alignUp(scratchBase, 16);
  const raPtr = rPtr; rPtr = alignUp(rPtr + resLen, 16);
  const rbPtr = rPtr; rPtr = alignUp(rPtr + resLen, 16);
  const roPtr = rPtr;
  if (roPtr + resLen > mem.buffer.byteLength) {
    mem.grow(Math.ceil((roPtr + resLen - mem.buffer.byteLength) / 65536));
  }
  const ra = new Int8Array(mem.buffer, raPtr, resLen);
  const rb = new Int8Array(mem.buffer, rbPtr, resLen);
  for (let i = 0; i < resLen; i++) { ra[i] = (i % 120) - 60; rb[i] = ((i * 7) % 120) - 60; }
  for (let w = 0; w < 2; w++) ex.omr_bench_residual_add_i8(resLen, raPtr, rbPtr, roPtr, 1);
  const resSamples = [];
  let resCsum = 0n;
  for (let r = 0; r < 5; r++) {
    const t0 = performance.now();
    resCsum = ex.omr_bench_residual_add_i8(resLen, raPtr, rbPtr, roPtr, resIters);
    resSamples.push(performance.now() - t0);
  }
  const resMedMs = median(resSamples);
  const resGbs = ((resLen * 3 * resIters) / 1e9) / (resMedMs / 1e3);

  const lnTok = 256, lnC = 96, lnIters = 8;
  const lnLen = lnTok * lnC;
  for (let w = 0; w < 2; w++) ex.omr_bench_layernorm_gelu_i8(lnTok, lnC, raPtr, roPtr, 1, 1);
  const lnSamples = [];
  let lnCsum = 0n;
  for (let r = 0; r < 5; r++) {
    const t0 = performance.now();
    lnCsum = ex.omr_bench_layernorm_gelu_i8(lnTok, lnC, raPtr, roPtr, 1, lnIters);
    lnSamples.push(performance.now() - t0);
  }
  const lnMedMs = median(lnSamples);
  const lnMelemS = ((lnLen * lnIters) / 1e6) / (lnMedMs / 1e3);

  console.log(`BENCH RESIDUAL_ADD_I8 (${resLen} x${resIters}): ${resMedMs.toFixed(2)} ms median -> ${resGbs.toFixed(2)} GB/s (checksum=${resCsum})`);
  console.log(`BENCH LAYERNORM_GELU_I8 (${lnTok}x${lnC} x${lnIters}): ${lnMedMs.toFixed(2)} ms median -> ${lnMelemS.toFixed(2)} Melem/s (checksum=${lnCsum})`);
  console.log(`PROJECTED OMR-64M (naive baseline +simd128): S=2 ~${projS2Sec.toFixed(1)}s/sys, S=4 ~${projS4Sec.toFixed(1)}s/sys`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
