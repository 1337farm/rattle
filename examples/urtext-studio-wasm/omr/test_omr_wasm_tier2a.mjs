#!/usr/bin/env node
/**
 * Wave 23A live end-to-end Tier-2a (`ConvNeXt-Tiny-T2a`) WASM SIMD128 inference
 * verification & ms/crop latency benchmark against `/tmp/tier2a_convnext_i8.safetensors`.
 */

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { performance } from "node:perf_hooks";

const WASM_PATH = process.env.OMR_WASM_PATH || "/tmp/omr_engine.wasm";
const MODEL_PATH = process.env.TIER2A_MODEL_PATH || "/tmp/tier2a_convnext_i8.safetensors";

const align16 = (x) => (x + 15) & ~15;

async function main() {
  const [wasmBytes, modelBytes] = await Promise.all([
    readFile(WASM_PATH),
    readFile(MODEL_PATH),
  ]);
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  const ex = instance.exports;

  assert.equal(typeof ex.omr_tier2a_infer_arena_bytes, "function");
  assert.equal(typeof ex.omr_tier2a_infer_crop, "function");

  const arenaBytes = ex.omr_tier2a_infer_arena_bytes();
  assert.equal(arenaBytes, 104448, `Expected 104448 B arena, got ${arenaBytes}`);

  const cropBytes = 64 * 48 * 2;
  const logitsBytes = 32 * 4;
  const heapBase = align16(ex.__heap_base ? ex.__heap_base.value : ex.memory.buffer.byteLength);
  const cropPtr = heapBase;
  const stPtr = align16(cropPtr + cropBytes);
  const arenaPtr = align16(stPtr + modelBytes.byteLength);
  const logitsPtr = align16(arenaPtr + arenaBytes);
  const totalNeeded = logitsPtr + logitsBytes + 4096;

  const curBytes = ex.memory.buffer.byteLength;
  if (totalNeeded > curBytes) {
    const pages = Math.ceil((totalNeeded - curBytes) / 65536);
    ex.memory.grow(pages);
  }

  const u8 = new Uint8Array(ex.memory.buffer);
  const i8 = new Int8Array(ex.memory.buffer);
  const f32 = new Float32Array(ex.memory.buffer);

  // Copy 16-byte-aligned .safetensors model into WASM linear memory
  u8.set(modelBytes, stPtr);

  // Fill deterministic 64x48x2 INT8 crop (ch0=ink, ch1=staff_pos)
  for (let i = 0; i < cropBytes; i++) {
    i8[cropPtr + i] = (((i * 13 + 7) % 200) - 100);
  }

  // 1. Functional & determinism check
  const cls1 = ex.omr_tier2a_infer_crop(
    cropPtr, stPtr, modelBytes.byteLength, arenaPtr, arenaBytes, logitsPtr,
  );
  assert.ok(cls1 >= 0 && cls1 < 32, `Expected class in 0..31, got ${cls1}`);
  const logits1 = Array.from(f32.subarray(logitsPtr / 4, logitsPtr / 4 + 32));
  assert.ok(logits1.every(Number.isFinite), "All 32 logits must be finite");

  const cls2 = ex.omr_tier2a_infer_crop(
    cropPtr, stPtr, modelBytes.byteLength, arenaPtr, arenaBytes, logitsPtr,
  );
  assert.equal(cls2, cls1, "Deterministic repeat inference mismatch");
  const logits2 = Array.from(f32.subarray(logitsPtr / 4, logitsPtr / 4 + 32));
  assert.deepEqual(logits2, logits1, "Repeat logits must be bit-exact");

  // Verify argmax matches returned class
  let maxIdx = 0;
  for (let c = 1; c < 32; c++) {
    if (logits1[c] > logits1[maxIdx]) maxIdx = c;
  }
  assert.equal(cls1, maxIdx, "Returned class must match argmax(logits)");

  // 2. Reject under-sized arena cleanly
  const badRc = ex.omr_tier2a_infer_crop(
    cropPtr, stPtr, modelBytes.byteLength, arenaPtr, arenaBytes - 1, logitsPtr,
  );
  assert.equal(badRc, -1, "Under-sized arena must return -1");

  // 3. Warmup + benchmark live ms/crop latency
  for (let w = 0; w < 5; w++) {
    ex.omr_tier2a_infer_crop(
      cropPtr, stPtr, modelBytes.byteLength, arenaPtr, arenaBytes, logitsPtr,
    );
  }
  const ITERS = 50;
  const t0 = performance.now();
  let sink = 0;
  for (let it = 0; it < ITERS; it++) {
    sink += ex.omr_tier2a_infer_crop(
      cropPtr, stPtr, modelBytes.byteLength, arenaPtr, arenaBytes, logitsPtr,
    );
  }
  const elapsedMs = performance.now() - t0;
  const msPerCrop = elapsedMs / ITERS;
  const cropsPerSec = 1000 / msPerCrop;

  console.log(
    `TIER2A WASM E2E OK: cls=${cls1} max_logit=${logits1[cls1].toFixed(4)} ` +
    `arena=${arenaBytes} B model=${modelBytes.byteLength} B | ` +
    `${msPerCrop.toFixed(3)} ms/crop (${cropsPerSec.toFixed(1)} crops/s, iters=${ITERS}, sink=${sink})`,
  );
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
