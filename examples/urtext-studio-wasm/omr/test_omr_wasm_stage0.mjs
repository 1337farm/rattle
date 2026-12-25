/**
 * test_omr_wasm_stage0.mjs — Wave 27 Node parity test for Stage 0 `#![no_std]` WASM exports
 * via `omr_wasm_bridge.mjs` (zero `readFileSync`, BuildOp-clean).
 */

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createOmrWasmSession } from "./omr_wasm_bridge.mjs";

const wasmBytes = await readFile("/tmp/omr_engine.wasm");
const session = await createOmrWasmSession(wasmBytes);

// 1. Clamped Lanczos-3 single-pass resample: zero overshoot on hard [0, 200] step edge
{
  const w = 16;
  const h = 8;
  const src = new Uint8Array(w * h);
  for (let y = 0; y < h; y += 1) {
    for (let x = 8; x < w; x += 1) src[y * w + x] = 200;
  }
  const mapX = new Float32Array(w * h);
  const mapY = new Float32Array(w * h);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      mapX[y * w + x] = x * 0.5 + 4.25;
      mapY[y * w + x] = y;
    }
  }
  const dst = session.stage0ResampleLanczos3Clamped(src, w, h, mapX, mapY, w, h);
  assert.equal(dst.length, w * h);
  let maxVal = 0;
  let minVal = 255;
  for (let i = 0; i < dst.length; i += 1) {
    if (dst[i] > maxVal) maxVal = dst[i];
    if (dst[i] < minVal) minVal = dst[i];
  }
  assert.ok(minVal >= 0 && maxVal <= 200, `overshoot clamp violated: [${minVal}, ${maxVal}]`);
  assert.ok(dst[0] === 0 && dst[w - 1] === 200, "step edge endpoints preserved");
}

// 2. Lossless dihedral permutations: rot180 (1), flip_h (2), flip_v (3) are exact involutions
{
  const w = 12;
  const h = 6;
  const src = new Uint8Array(w * h);
  for (let i = 0; i < src.length; i += 1) src[i] = (i * 7 + 3) & 0xff;
  for (const mode of [0, 1, 2, 3]) {
    const once = session.stage0PermuteDihedral(src, w, h, mode);
    const twice = session.stage0PermuteDihedral(once, w, h, mode);
    assert.deepEqual(twice, src, `dihedral mode=${mode} round-trip mismatch`);
  }
  const flippedH = session.stage0PermuteDihedral(src, w, h, 2);
  assert.equal(flippedH[0], src[w - 1]);
}

// 3. Soft-knee cubic Hermite verso bleed lift (exact match with Rust host test: [0, 1, 6, 80, 220])
{
  const ink = new Uint8Array([0, 10, 18, 80, 220]);
  const lifted = session.stage0BleedLiftHermite(ink, 2.0, 45.0);
  assert.deepEqual(Array.from(lifted), [0, 1, 6, 80, 220]);
}

// 4. Zero-mean 5-line periodic comb peaks strongly at true sp=10
{
  const proj = new Float32Array(80);
  for (let k = 0; k < 5; k += 1) proj[15 + k * 10] = 100.0;
  const scTrue = session.stage0Score5LineComb(proj, 10);
  const scWrong = session.stage0Score5LineComb(proj, 7);
  assert.ok(scTrue > 90.0 && scTrue > scWrong * 3.0, `comb scores: true=${scTrue}, wrong=${scWrong}`);
}

console.log("OMR WASM STAGE 0 BRIDGE PARITY TEST: 4/4 passed");
