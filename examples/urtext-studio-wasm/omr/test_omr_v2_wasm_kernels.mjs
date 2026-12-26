// SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { C_CLEF_LINE_NAMES, SCORE_TEXT_VOCAB_192, createOmrV2Bridge, createOmrWasmSession, resolveCClefLine } from "./omr_wasm_bridge.mjs";
import { consumeOmrSignal, validateOmrCanaries } from "./omr_worker_rsab.mjs";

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


test("createOmrV2Bridge end-to-end over two-zone bump arena + L1 CTC text/cut-time decode", async () => {
  const bytes = fs.readFileSync(WASM_PATH);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const bridge = createOmrV2Bridge(instance);

  // Verify exact 192-token vocab includes <blank> at 0 and <cut>
  assert.equal(SCORE_TEXT_VOCAB_192.length, 192);
  assert.equal(SCORE_TEXT_VOCAB_192[0], "<blank>");
  const cutIdx = SCORE_TEXT_VOCAB_192.indexOf("<cut>");
  assert.ok(cutIdx > 0, "SCORE_TEXT_VOCAB_192 must include <cut>");

  // 1. C-clef through two-zone arena bridge (Tenor L4)
  const clef = bridge.resolveCClefWasm(116.0, [100.0, 116.0, 132.0, 148.0, 164.0]);
  assert.deepEqual(clef, { clefName: "tenor", lineIndex: 4, residualSp: 0, isAmbiguous: false });

  // 2. L1 CTC greedy text decode of "Allegro" with repeated frames & blanks + "<cut>"
  const tokOf = (ch) => {
    const idx = SCORE_TEXT_VOCAB_192.indexOf(ch);
    assert.ok(idx > 0, `missing token ${ch}`);
    return idx;
  };
  const seq = [
    0, tokOf("A"), tokOf("A"), tokOf("l"), 0, tokOf("l"),
    tokOf("e"), tokOf("g"), tokOf("r"), tokOf("o"), 0, cutIdx, cutIdx, 0,
  ];
  const V = SCORE_TEXT_VOCAB_192.length;
  const logits = new Float32Array(seq.length * V);
  for (let t = 0; t < seq.length; t += 1) {
    logits[t * V + seq[t]] = 7.0;
  }
  const decoded = bridge.decodeL1TextCtcWasm(logits, seq.length, V);
  assert.equal(decoded.text, "Allegro<cut>");
  assert.equal(decoded.tokenIds.length, 8);

  // 3. Cycle-2 selectRequeryLeavesWasm + filmModulateWasm through two-zone arena
  const leafLogits = new Float32Array(4 * 32);
  leafLogits[0 * 32] = 9.0;
  leafLogits[1 * 32] = 2.0; leafLogits[1 * 32 + 1] = 2.0; // exact tie -> selected
  leafLogits[2 * 32] = 9.0;
  leafLogits[3 * 32] = 9.0;
  const sel = bridge.selectRequeryLeavesWasm(leafLogits, 4, 32, 0.25, 2);
  assert.deepEqual(Array.from(sel), [1]);

  const feat = new Float32Array(128).fill(2.0);
  const gamma = new Float32Array(128).fill(1.5);
  const beta = new Float32Array(128).fill(-0.5);
  const mod = bridge.filmModulateWasm(feat, gamma, beta, 1, 128);
  assert.equal(mod.length, 128);
  assert.ok(mod.every((v) => Math.abs(v - 2.5) < 1e-6));

  // Verify two-zone arena canary & disjointness after 4 transient frames
  const stats = bridge.arena.getStats();
  assert.equal(stats.canaryArmed, true);
  assert.equal(stats.canaryBytes, 64);
  assert.equal(stats.disjoint, true);
  assert.equal(stats.transientFrames, 4);
  assert.equal(stats.frameActive, false);
});

test("WASM OMR v2 L0 8x8 blank pruning + L1 64x64 tile extraction over two-zone bump arena", async () => {
  const { instance } = await WebAssembly.instantiate(fs.readFileSync(WASM_PATH), {});
  const bridge = createOmrV2Bridge(instance);

  // 1. 352x256 canonical L0 page (44x32 = 1,408 cells) with 2 staff bands (40 rows of ink)
  const h = 352;
  const w = 256;
  const page = new Uint8Array(h * w).fill(255);
  for (const bandY of [64, 192]) {
    for (let k = 0; k < 5; k += 1) {
      const y = bandY + k * 8;
      for (let x = 16; x < w - 16; x += 1) {
        page[y * w + x] = 15;
      }
    }
  }
  const l0 = bridge.l0BlankPruneWasm(page, h, w, 200, 2);
  assert.equal(l0.gridH, 44);
  assert.equal(l0.gridW, 32);
  assert.equal(l0.totalCells, 1408);
  // 2 bands x 5 cell-rows x 28 active cols = 280 active cells (~80.1% blank pruned)
  assert.equal(l0.activeCells, 280);
  assert.ok(l0.prunedRatio > 0.79 && l0.prunedRatio < 0.81);
  assert.equal(l0.mask[0], 0);
  assert.equal(l0.mask[8 * 32 + 2], 1);

  // 2. Blank page yields 0 active cells (100% pruned)
  const blank = new Uint8Array(h * w).fill(255);
  const l0Blank = bridge.l0BlankPruneWasm(blank, h, w, 200, 2);
  assert.equal(l0Blank.activeCells, 0);
  assert.equal(l0Blank.prunedRatio, 1.0);

  // 3. L1 64x64 tile extraction (1 in-bounds staff tile + 1 edge-padded tile)
  const origins = new Int32Array([16, 64, -8, 192]);
  const tiles = bridge.l1TileExtractWasm(page, h, w, origins, 64, 255);
  assert.equal(tiles.length, 2 * 64 * 64);
  // Tile 0 row 0 col 0 maps to (16, 64) which is on the first staff line (15)
  assert.equal(tiles[0], 15);
  assert.equal(tiles[1 * 64 + 0], 255);
  // Tile 1 starts at x=-8, y=192: dx=0..7 out-of-bounds (255), dx=24 maps to x=16 (15)
  const t1Off = 64 * 64;
  assert.equal(tiles[t1Off + 0], 255);
  assert.equal(tiles[t1Off + 7], 255);
  assert.equal(tiles[t1Off + 24], 15);

  const stats = bridge.arena.getStats();
  assert.equal(stats.canaryArmed, true);
  assert.equal(stats.disjoint, true);
  assert.equal(stats.transientFrames, 3);
  assert.equal(stats.frameActive, false);
});

test("RSAB v1 Zero-rAF session.runOmrV2PageTreeOnRsab end-to-end (L0 prune + L1 tiles + C-clef + CTC + Cycle-2 FiLM + canary)", async () => {
  const session = await createOmrWasmSession(fs.readFileSync(WASM_PATH));
  const w = 256;
  const h = 352;
  const page = new Uint8Array(w * h).fill(255);
  // Draw 1 staff band at y = 80..112 (sp = 8)
  for (let k = 0; k < 5; k += 1) {
    const y = 80 + k * 8;
    for (let x = 24; x < w - 24; x += 1) page[y * w + x] = 12;
  }
  session.rsabViews.imgTileIn.set(page, 0);

  // Build CTC logits spelling "Adagio"
  const vocab = SCORE_TEXT_VOCAB_192;
  const seq = ["<blank>", "A", "d", "a", "g", "i", "o", "<blank>"];
  const ctcLogits = new Float32Array(seq.length * vocab.length);
  for (let t = 0; t < seq.length; t += 1) ctcLogits[t * vocab.length + vocab.indexOf(seq[t])] = 7.0;

  // Build Cycle-2 query: 3 leaves x 32 classes (leaf 1 uncertain) + 16-dim features
  const leafLogits = new Float32Array(3 * 32);
  leafLogits[0] = 9.0;
  leafLogits[32] = 2.0; leafLogits[33] = 1.98;
  leafLogits[64] = 8.5;
  const feat = new Float32Array(3 * 16).fill(2.0);
  const gamma = new Float32Array(16).fill(1.5);
  const beta = new Float32Array(16).fill(0.25);

  const res = session.runOmrV2PageTreeOnRsab({
    imgW: w,
    imgH: h,
    isPickup: true,
    cClefQuery: { yNotch: 96.0, staffYLines: [80, 88, 96, 104, 112] }, // Alto L3
    l1TextCtc: { logitsFlatF32: ctcLogits, timesteps: seq.length },
    cycle2Query: { logitsFlatF32: leafLogits, nLeaves: 3, numClasses: 32, tauMargin: 0.3, maxK: 4, featF32: feat, gammaF32: gamma, betaF32: beta, dim: 16 },
  });

  assert.equal(res.status, "COMMITTED");
  assert.equal(res.displayMeasureNumber, 0);
  assert.ok(res.l0.prunedRatio > 0.85, `expected >85% blank pruning, got ${res.l0.prunedRatio}`);
  assert.ok(res.l1TileCount >= 3 && res.l1TileCount <= 8);
  assert.equal(res.cClef.clefName, "alto");
  assert.equal(res.l1Text, "Adagio");
  assert.deepEqual(Array.from(res.cycle2Selected), [1]);
  assert.equal(res.cycle2Modulated.length, 16);
  assert.ok(res.cycle2Modulated.every((v) => Math.abs(v - 3.25) < 1e-6));
  assert.ok(res.urtext.includes("clef: alto") && res.urtext.includes("% text: Adagio"));
  assert.ok(validateOmrCanaries(session.rsabViews));

  const consumed = consumeOmrSignal(session.rsabBinder, () => {});
  assert.equal(consumed.ok, true);
  assert.equal(consumed.text, res.urtext);

  // Blank page early-exit test
  session.rsabViews.imgTileIn.fill(255, 0, w * h);
  const blankRes = session.runOmrV2PageTreeOnRsab({ imgW: w, imgH: h, measureIdx: 0, isPickup: false });
  assert.equal(blankRes.status, "SKIPPED_BLANK_PAGE");
  assert.equal(blankRes.displayMeasureNumber, 1);
  assert.equal(blankRes.l1TileCount, 0);
  assert.ok(validateOmrCanaries(session.rsabViews));
});


test("live omr_engine.wasm (+simd128): MPBD v5.0 arena bridge, 4-arg ABI, guards & Python parity", async () => {
  const bytes = fs.readFileSync("/tmp/omr_engine.wasm");
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const bridge = createOmrV2Bridge(instance);
  const exp = instance.exports;
  assert.equal(typeof exp.omr_fwht64_f32, "function");
  assert.equal(typeof exp.omr_mpbd_dot_u64_popcnt, "function");

  // 1. Two-zone arena-backed FWHT64 + outlier dispersion + exact self-inverse
  const orig = new Float32Array(64);
  for (let i = 0; i < 64; i++) {
    orig[i] = (i - 31) * 0.25 * (i === 5 ? 20.0 : 1.0);
  }
  const transformed = bridge.fwht64F32Wasm(orig);
  const maxAfter = Math.max(...Array.from(transformed).map(Math.abs));
  assert.ok(maxAfter < Math.abs(orig[5]) * 0.5, `outlier not dispersed: ${maxAfter}`);
  const restored = bridge.fwht64F32Wasm(transformed);
  for (let i = 0; i < 64; i++) {
    assert.ok(Math.abs(restored[i] - orig[i]) < 1e-4, `fwht64 roundtrip mismatch at ${i}`);
  }

  // 2. Two-zone arena-backed SIMD128 v128.and + i8x16.popcnt (u64 BigInt result)
  const wu = new BigUint64Array([
    0xFFFFFFFFFFFFFFFFn,
    0xAAAAAAAAAAAAAAAAn,
    0x0F0F0F0F0F0F0F0Fn,
  ]);
  const au = new BigUint64Array([
    0x5555555555555555n,
    0xAAAAAAAAAAAAAAAAn,
    0xFFFF0000FFFF0000n,
  ]);
  const pop = bridge.mpbdDotU64PopcntWasm(wu, au);
  assert.equal(pop, 80n);

  // Verify two-zone arena canary & disjointness intact
  const st = bridge.arena.getStats();
  assert.equal(st.canaryArmed, true);
  assert.equal(st.disjoint, true);
  assert.equal(st.frameActive, false);

  // 3. FFI bounds, alignment, NaN/Inf (-2), and overlap (-2) hardening
  const mem = exp.memory;
  const base = 65536;
  const f32 = new Float32Array(mem.buffer, base, 64);
  f32.fill(1.0);
  f32[11] = Number.NaN;
  assert.equal(exp.omr_fwht64_f32(base, 64), -2);
  assert.equal(f32[0], 1.0); // untouched on -2
  f32[11] = Number.POSITIVE_INFINITY;
  assert.equal(exp.omr_fwht64_f32(base, 64), -2);
  assert.equal(exp.omr_fwht64_f32(base, 32), -1); // non-multiple of 64
  assert.equal(exp.omr_fwht64_f32(base + 2, 64), -1); // misaligned f32 ptr
  assert.equal(exp.omr_fwht64_f32(0, 64), -1); // null ptr

  const wOff = base + 512;
  const aOff = base + 576;
  const outOff = base + 640;
  assert.equal(exp.omr_mpbd_dot_u64_popcnt(0, aOff, 3, outOff), -1);
  assert.equal(exp.omr_mpbd_dot_u64_popcnt(wOff + 4, aOff, 3, outOff), -1); // misaligned u64
  assert.equal(exp.omr_mpbd_dot_u64_popcnt(wOff, aOff, 0, outOff), -1);
  assert.equal(exp.omr_mpbd_dot_u64_popcnt(wOff, aOff, 3, wOff), -2); // overlap w_ptr & out_ptr
  assert.equal(exp.omr_mpbd_dot_u64_popcnt(wOff, aOff, 3, aOff), -2); // overlap a_ptr & out_ptr

  // 4. Cross-language Python (omr_mpbd.fwht64) <-> live WASM SIMD128 (omr_fwht64_f32) exact parity
  const { execFileSync } = await import("node:child_process");
  const pyOut = execFileSync(
    "python3",
    [
      "-c",
      "import json, sys, numpy as np; sys.path.insert(0, 'examples/urtext-studio-wasm/omr'); import omr_mpbd as m; "
      + "x = np.array([(i - 31) * 0.25 * (20.0 if i == 5 else 1.0) for i in range(64)], dtype=np.float32); "
      + "print(json.dumps(m.fwht64(x).tolist()))",
    ],
    { encoding: "utf8" },
  );
  const pyFwht = JSON.parse(pyOut);
  assert.equal(pyFwht.length, 64);
  for (let i = 0; i < 64; i++) {
    assert.ok(
      Math.abs(transformed[i] - pyFwht[i]) < 1e-4,
      `Python vs WASM fwht64 mismatch at ${i}: wasm=${transformed[i]} py=${pyFwht[i]}`,
    );
  }
});
