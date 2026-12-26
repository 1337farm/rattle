// SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { C_CLEF_LINE_NAMES, resolveCClefLine } from "./omr_wasm_bridge.mjs";

const WASM_PATH = "/tmp/omr_engine.wasm";

test("live omr_engine.wasm (+simd128): 5-line C-clef, SIMD128 FiLM, and Cycle-2 requery parity", async () => {
  const bytes = fs.readFileSync(WASM_PATH);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const exp = instance.exports;
  const mem = exp.memory;
  assert.ok(exp.omr_resolve_c_clef_line_f32, "missing omr_resolve_c_clef_line_f32 export");
  assert.ok(exp.omr_film_modulate_f32, "missing omr_film_modulate_f32 export");
  assert.ok(exp.omr_select_requery_leaves_f32, "missing omr_select_requery_leaves_f32 export");

  // Ensure enough linear memory for scratch buffers at offset 65536
  if (mem.buffer.byteLength < 256 * 1024) {
    mem.grow(4);
  }
  const base = 65536;

  // 1. 5-position C-clef bit-exact parity: WASM vs JS resolveCClefLine
  const linesTopDown = [100.0, 116.0, 132.0, 148.0, 164.0];
  const linesPtr = base;
  new Float32Array(mem.buffer, linesPtr, 5).set(linesTopDown);

  for (const yNotch of [164.0, 148.0, 132.0, 116.0, 100.0, 124.0]) {
    const jsRes = resolveCClefLine(yNotch, linesTopDown, 0.35);
    const packed = exp.omr_resolve_c_clef_line_f32(yNotch, linesPtr, 0.35) >>> 0;
    assert.notEqual(packed, 0);
    const lineIdx = packed & 0xff;
    const isAmbig = ((packed >>> 8) & 0xff) !== 0;
    const resSp = (packed >>> 16) / 10000.0;
    assert.equal(lineIdx, jsRes.lineIndex);
    assert.equal(C_CLEF_LINE_NAMES[lineIdx], jsRes.clefName);
    assert.equal(isAmbig, jsRes.isAmbiguous);
    assert.ok(Math.abs(resSp - jsRes.residualSp) < 1e-3);
  }
  // NaN guard returns 0
  assert.equal(exp.omr_resolve_c_clef_line_f32(Number.NaN, linesPtr, 0.35), 0);

  // 2. SIMD128 Cycle-2 FiLM modulator parity (4 leaves x 128 dims)
  const batch = 4;
  const dim = 128;
  const featPtr = base + 256;
  const gammaPtr = featPtr + batch * dim * 4;
  const betaPtr = gammaPtr + dim * 4;
  const outPtr = betaPtr + dim * 4;

  const featView = new Float32Array(mem.buffer, featPtr, batch * dim);
  const gammaView = new Float32Array(mem.buffer, gammaPtr, dim);
  const betaView = new Float32Array(mem.buffer, betaPtr, dim);
  for (let i = 0; i < featView.length; i++) featView[i] = Math.fround((i % 37) * 0.125 - 2.0);
  for (let d = 0; d < dim; d++) {
    gammaView[d] = Math.fround(0.75 + d * 0.005);
    betaView[d] = Math.fround(-0.3 + d * 0.002);
  }
  const rcFilm = exp.omr_film_modulate_f32(batch, dim, featPtr, gammaPtr, betaPtr, outPtr);
  assert.equal(rcFilm, 0);
  const outView = new Float32Array(mem.buffer, outPtr, batch * dim);
  for (let b = 0; b < batch; b++) {
    for (let d = 0; d < dim; d++) {
      const expected = Math.fround(featView[b * dim + d] * gammaView[d] + betaView[d]);
      assert.ok(Math.abs(outView[b * dim + d] - expected) <= 1e-6);
    }
  }

  // 3. Cycle-2 selective re-query margin selector (both 32-class and 48-class heads)
  for (const numClasses of [32, 48]) {
    const nLeaves = 10;
    const logitsPtr = outPtr + batch * dim * 4 + 256;
    const idxOutPtr = logitsPtr + nLeaves * numClasses * 4 + 64;
    const logits = new Float32Array(mem.buffer, logitsPtr, nLeaves * numClasses);
    logits.fill(0);
    for (let i = 0; i < nLeaves; i++) logits[i * numClasses] = 9.0; // confident default
    // Make leaf 7 an exact tie (rank 1), leaf 2 near tie (rank 2), leaf 5 moderate (rank 3)
    logits[7 * numClasses] = 2.0;
    logits[7 * numClasses + 1] = 2.0;
    logits[2 * numClasses] = 2.15;
    logits[2 * numClasses + 1] = 2.0;
    logits[5 * numClasses] = 2.8;
    logits[5 * numClasses + 1] = 2.0;

    const kSel = exp.omr_select_requery_leaves_f32(nLeaves, numClasses, logitsPtr, 0.6, 2, idxOutPtr);
    assert.equal(kSel, 2);
    const selected = Array.from(new Uint32Array(mem.buffer, idxOutPtr, kSel));
    assert.deepEqual(selected, [7, 2]);
  }
});
