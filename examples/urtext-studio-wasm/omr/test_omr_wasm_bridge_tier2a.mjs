#!/usr/bin/env node
/**
 * Wave 24A integration test: verifies `createOmrWasmSession` loads the live
 * `1.71 MB` Tier-2a `.safetensors` model, classifies crops via both
 * `inferTier2aCrop` and `inferTier2aFromRsabTile`, and runs concurrently with
 * `decodeMeasure` + RSAB v1 publishing with zero memory overlap.
 */

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  TIER2A_CLASSES,
  TIER2A_IN_BYTES,
  createOmrWasmSession,
} from "./omr_wasm_bridge.mjs";
import { consumeOmrSignal } from "./omr_worker_rsab.mjs";

const WASM_PATH = process.env.OMR_WASM_PATH || "/tmp/omr_engine.wasm";
const MODEL_PATH = process.env.TIER2A_MODEL_PATH || "/tmp/tier2a_convnext_i8.safetensors";

async function main() {
  const [wasmBytes, modelBytes] = await Promise.all([
    readFile(WASM_PATH),
    readFile(MODEL_PATH),
  ]);

  const session = await createOmrWasmSession(wasmBytes);
  const loaded = session.loadTier2aModel(modelBytes);
  assert.equal(loaded.modelBytes, modelBytes.byteLength);
  assert.equal(loaded.arenaBytes, 104448);

  // Build deterministic 64x48x2 INT8 crop
  const crop = new Int8Array(TIER2A_IN_BYTES);
  for (let i = 0; i < TIER2A_IN_BYTES; i += 1) {
    crop[i] = ((i * 13 + 7) % 200) - 100;
  }

  // 1. Direct bridge inference
  const r1 = session.inferTier2aCrop(crop);
  assert.ok(r1.classIndex >= 0 && r1.classIndex < 32);
  assert.equal(r1.className, TIER2A_CLASSES[r1.classIndex]);
  assert.ok(Number.isFinite(r1.maxLogit));
  assert.equal(r1.logits.length, 32);

  // 2. Write same crop into RSAB v1 `imgTileIn` at offset 6144 and infer directly
  const tileOff = TIER2A_IN_BYTES;
  const tileI8 = new Int8Array(
    session.rsabViews.imgTileIn.buffer,
    session.rsabViews.imgTileIn.byteOffset + tileOff,
    TIER2A_IN_BYTES,
  );
  tileI8.set(crop);
  const r2 = session.inferTier2aFromRsabTile(tileOff);
  assert.equal(r2.classIndex, r1.classIndex);
  assert.deepEqual(Array.from(r2.logits), Array.from(r1.logits));

  // 3. Interleave `decodeMeasure` + RSAB publish, then re-run Tier-2a to prove zero slab overlap
  const dec = session.decodeMeasure({
    slotOffsets: [0, 1, 2],
    candidates: [
      { col: 0, baseDur: 2, pitchLetter: 1, octave: 3, accidental: 0, logProb: -0.05 },
      { col: 10, baseDur: 4, pitchLetter: 3, octave: 3, accidental: 1, logProb: -0.05 },
    ],
    staffIdx: 3,
    measureIdx: 2,
    voiceIdx: 0,
    meterNum: 3,
    meterDen: 4,
    keySig: [1, 0, 0, 1, 0, 0, 0], // D major: F#, C#
    publishToRsab: true,
    utf8Payload: new TextEncoder().encode("D3:2 F#3:4"),
  });
  assert.equal(dec.meterClosed, true);
  assert.equal(dec.eventCount, 2);

  const drained = [];
  const sig = consumeOmrSignal(session.rsabBinder, (rec) => drained.push(Array.from(rec)));
  assert.equal(sig.ok, true);
  assert.equal(sig.drained, 2);
  assert.equal(sig.text, "D3:2 F#3:4");

  const r3 = session.inferTier2aCrop(crop);
  assert.equal(r3.classIndex, r1.classIndex, "Tier-2a slab must stay uncorrupted after decodeMeasure");
  assert.deepEqual(Array.from(r3.logits), Array.from(r1.logits));


  // 4. Wave 25A: RSAB grayscale tile -> single-call WASM bilinear crop extraction + batch inference
  const imgW = 128;
  const imgH = 96;
  const imgTileOff = 16384;
  session.rsabViews.imgTileIn.fill(0, imgTileOff, imgTileOff + imgW * imgH);
  for (let dy = 44; dy < 52; dy += 1) {
    for (let dx = 60; dx < 68; dx += 1) {
      session.rsabViews.imgTileIn[imgTileOff + dy * imgW + dx] = 240;
    }
  }
  const batch = session.extractAndInferTier2aBatch({
    imgW,
    imgH,
    staffY0: 24.0,
    staffSpacePx: 12.0,
    centersXy: new Float32Array([64.0, 48.0, 32.0, 48.0, 96.0, 48.0]),
    tileByteOffset: imgTileOff,
  });
  assert.equal(batch.length, 3);
  for (const item of batch) {
    assert.ok(item.classIndex >= 0 && item.classIndex < 32);
    assert.equal(item.className, TIER2A_CLASSES[item.classIndex]);
    assert.ok(Number.isFinite(item.maxLogit));
  }

  console.log(
    `OMR BRIDGE TIER2A + RSAB INTEGRATION OK: cls=${r1.classIndex} (${r1.className}) ` +
    `max_logit=${r1.maxLogit.toFixed(4)} | interleaved decode+RSAB bit-exact`,
  );
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
