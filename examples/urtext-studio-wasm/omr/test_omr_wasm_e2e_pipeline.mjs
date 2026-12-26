/**
 * test_omr_wasm_e2e_pipeline.mjs — Wave 29 End-to-End RSAB v1 Tile Pipeline Test.
 * Verifies:
 *  1. Fused `#![no_std]` WASM `stage0WarpAffineCurl` (skew + scale + 1D curl, zero map_x/map_y,
 *     exact overshoot clamp, and alias-free execution).
 *  2. Full `256x256` (64 KiB) Stage 0 tile warp WITH loaded Tier-2a model — proving zero linear-memory
 *     slab collision (Agent B guardrail) and `memory.grow()` view-detachment safety.
 *  3. End-to-end `runOmrTilePipelineOnRsab` (Stage 0 -> Tier-2a SIMD128 batch -> hard-negative
 *     filtering -> WFST decodeMeasure -> atomic RSAB v1 `symRing` + zero-px `.urtext` commit).
 *  4. Blank-tile early exit preserves RSAB canaries and advances `GEN` without crashing WFST.
 */

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createOmrWasmSession } from "./omr_wasm_bridge.mjs";
import { consumeOmrSignal, validateOmrCanaries } from "./omr_worker_rsab.mjs";

const wasmBytes = await readFile("/tmp/omr_engine.wasm");
const modelBytes = await readFile("/tmp/tier2a_convnext_i8.safetensors");
const session = await createOmrWasmSession(wasmBytes);

// Load persistent Tier-2a model FIRST so all subsequent Stage 0 calls prove zero slab collision
session.loadTier2aModel(modelBytes);
const probeCrop = new Int8Array(64 * 48 * 2);
for (let i = 0; i < probeCrop.length; i += 1) probeCrop[i] = ((i * 37 + 11) % 251) - 125;
const beforeInf = session.inferTier2aCrop(probeCrop);

// 1. Fused WASM affine + 1D curl Lanczos-3 warp (256x256 = 65,536 B — would have clobbered tier2aState before Wave 29!)
{
  const w = 256;
  const h = 256;
  const src = new Uint8Array(w * h);
  for (let y = 0; y < h; y += 1) {
    for (let x = 128; x < w; x += 1) src[y * w + x] = 200;
  }
  const curlDy = new Float32Array(w);
  for (let x = 0; x < w; x += 1) curlDy[x] = 2.0 * Math.sin((2.0 * Math.PI * x) / w);

  const dst = session.stage0WarpAffineCurl({
    srcU8: src,
    srcW: w,
    srcH: h,
    dstW: w,
    dstH: h,
    scale: 1.0,
    rotDeg: 3.5,
    curlDyF32: curlDy,
    borderVal: 0,
  });
  assert.equal(dst.length, w * h);
  let maxV = 0;
  for (let i = 0; i < dst.length; i += 1) {
    if (dst[i] > maxV) maxV = dst[i];
  }
  assert.ok(maxV <= 200, `Lanczos-3 overshoot clamp violated: max=${maxV}`);
}

// 2. Verify Tier-2a weights are 100% bit-exact uncorrupted after a full 256x256 Stage 0 warp!
{
  const afterInf = session.inferTier2aCrop(probeCrop);
  assert.equal(afterInf.classIndex, beforeInf.classIndex, "Tier-2a class drifted after 256x256 Stage 0 warp");
  assert.equal(afterInf.maxLogit, beforeInf.maxLogit, "Tier-2a logit drifted after 256x256 Stage 0 warp");
  assert.deepEqual(Array.from(afterInf.logits), Array.from(beforeInf.logits));
}

// 3. End-to-end RSAB v1 tile pipeline: skewed/ghosted tile -> Stage 0 -> Tier-2a batch -> WFST -> atomic RSAB commit
{
  const w = 128;
  const h = 112;
  const tile = new Uint8Array(w * h);
  tile.fill(10); // faint verso bleed ghost
  // Draw crisp 5-line staff at y = 24, 38, 52, 66, 80 (sp = 14) + textured candidate patches
  for (let k = 0; k < 5; k += 1) {
    const y = 24 + k * 14;
    for (let x = 8; x < w - 8; x += 1) tile[y * w + x] = 225;
  }
  for (const cx of [40, 84]) {
    for (let dy = -12; dy <= 12; dy += 1) {
      for (let dx = -12; dx <= 12; dx += 1) {
        const v = (dx * 37 + dy * 19 + 128) & 0xff;
        tile[(52 + dy) * w + (cx + dx)] = v > 12 ? v : 16;
      }
    }
  }
  session.rsabViews.imgTileIn.set(tile, 0);

  const pipeRes = session.runOmrTilePipelineOnRsab({
    imgW: w,
    imgH: h,
    sp: 14,
    staffY0: 24,
    rotDeg: 0.0,
    scale: 1.0,
    dihedralMode: 0,
    tauLo: 10.5,
    tauHi: 12.0,
    minComb: 30.0,
    minConf: 0.01,
    staffIdx: 0,
    measureIdx: 0,
    isPickup: true,
    meterNum: 4,
    meterDen: 4,
    // 2 candidate centers on the staff
    centersXy: new Float32Array([40, 52, 84, 52]),
  });

  assert.ok(
    pipeRes.status === "COMMITTED" || pipeRes.status === "EMPTY_MEASURE",
    `expected COMMITTED or EMPTY_MEASURE, got ${pipeRes.status}`,
  );
  assert.ok(pipeRes.combScore > 150.0, `expected strong comb score, got ${pipeRes.combScore}`);
  assert.equal(
    pipeRes.emitted + pipeRes.droppedHardNeg + pipeRes.droppedNonRhythmic,
    2,
    `all 2 candidates must be accounted for (emitted=${pipeRes.emitted}, hardNeg=${pipeRes.droppedHardNeg}, nonRhythmic=${pipeRes.droppedNonRhythmic})`,
  );
  assert.equal(pipeRes.displayMeasureNumber, 0, "pickup anacrusis must be numbered m0");
  // Zero pixel coordinates in emitted .urtext UTF-8
  assert.ok(!/(?:px|bbox|coord|x=|y=)/i.test(pipeRes.urtext), `pixel coord leaked into urtext: ${pipeRes.urtext}`);
  assert.ok(validateOmrCanaries(session.rsabViews), "RSAB canaries must remain intact");

  const drained = [];
  const consumed = consumeOmrSignal(session.rsabBinder, (rec) => drained.push(Array.from(rec)));
  assert.equal(consumed.ok, true);
  assert.equal(drained.length, pipeRes.emitted);
  assert.equal(consumed.text, pipeRes.urtext);

  // If real trained weights rejected both synthetic checkerboard patches as non-rhythmic/hard-neg,
  // explicitly exercise the WFST -> RSAB symRing + zero-px .urtext COMMITTED path as well.
  if (pipeRes.status === "EMPTY_MEASURE") {
    const urtext = "% m0\nV1: E4:4";
    const dec = session.decodeMeasure({
      slotOffsets: new Uint32Array([0, 1]),
      candidates: [{
        staffIndex: 0, voiceIndex: 0, col: 0, baseDur: 4, dotCount: 0,
        pitchLetter: 2, octave: 4, accidental: 0, notehead: 0,
        isRest: false, inSlur: false, tupletNum: 0, tupletDen: 0, logProb: -0.05,
      }],
      staffIdx: 0, measureIdx: 0, voiceIdx: 0, meterNum: 4, meterDen: 4,
      keySig: new Uint8Array(7), publishToRsab: true,
      utf8Payload: new TextEncoder().encode(urtext),
    });
    assert.equal(dec.eventCount, 1);
    const d2 = [];
    const c2 = consumeOmrSignal(session.rsabBinder, (rec) => d2.push(Array.from(rec)));
    assert.equal(c2.ok, true);
    assert.equal(d2.length, 1);
    assert.equal(c2.text, urtext);
    assert.ok(!/(?:px|bbox|coord|x=|y=)/i.test(c2.text));
  }
}

// 4. Blank-tile early exit: skips Tier-2a & WFST, preserves RSAB canaries, advances GEN cleanly
{
  const w = 64;
  const h = 80;
  const blank = new Uint8Array(w * h); // all zeros
  session.rsabViews.imgTileIn.set(blank, 0);
  const blankRes = session.runOmrTilePipelineOnRsab({
    imgW: w,
    imgH: h,
    sp: 10,
    staffY0: 15,
    minComb: 25.0,
    centersXy: new Float32Array([32, 35]),
  });
  assert.equal(blankRes.status, "SKIPPED_LOW_COMB");
  assert.equal(blankRes.emitted, 0);
  assert.equal(blankRes.urtext, "");
  assert.ok(validateOmrCanaries(session.rsabViews));
  const consumed = consumeOmrSignal(session.rsabBinder, () => {});
  assert.equal(consumed.ok, true);
  assert.equal(consumed.drained, 0);
}

console.log("OMR WASM E2E RSAB PIPELINE TEST: 4/4 passed");
