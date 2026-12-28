// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// End-to-end live WASM verification of all 16 Stage-0 / header exports via
// createWasmStage0Bridge plus omr_extract_crop_64x48x2_u8 via
// createWasmCropExtractor, with a 64-byte 0xDEADBEEF canary redzone guarding
// PersistentZone against TransientFrameZone overwrites.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  createWasmCropExtractor,
  createWasmStage0Bridge,
  L2_H,
  L2_W,
} from './omr_page_to_urtext.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const wasmPath = process.env.OMR_WASM_PATH || path.resolve(__dirname, '../omr-wasm/.build/omr_engine.wasm');
const wasmBytes = fs.readFileSync(wasmPath);
const { instance } = await WebAssembly.instantiate(wasmBytes, {});
const exp = instance.exports;

// Simulate PersistentZone + 64-byte 0xDEADBEEF canary redzone + TransientFrameZone
const mem = exp.memory;
const heapBase = exp.__heap_base ? ((exp.__heap_base.value >>> 0) + 15) & ~15 : 65536;
const canaryPtr = heapBase + 4096;
const transientBasePtr = canaryPtr + 64;
if (transientBasePtr + 4096 > mem.buffer.byteLength) {
  mem.grow(Math.ceil((transientBasePtr + 4096 - mem.buffer.byteLength) / 65536));
}
new Uint32Array(mem.buffer, canaryPtr, 16).fill(0xDEADBEEF);

function assertCanaryIntact(label) {
  const view = new Uint32Array(mem.buffer, canaryPtr, 16);
  for (let i = 0; i < 16; i++) {
    assert.equal(
      view[i] >>> 0,
      0xDEADBEEF,
      `Canary corrupted at word ${i} after ${label}`,
    );
  }
}

const bridge = createWasmStage0Bridge(exp, transientBasePtr);
const extractCrop = createWasmCropExtractor(exp, transientBasePtr);
assert.ok(bridge, 'createWasmStage0Bridge returned null');
assert.ok(extractCrop, 'createWasmCropExtractor returned null');

const W = 128;
const H = 96;

// Helper: draw white paper with optional dark tabletop border and 5-line staff
function makeStaffGray(w = W, h = H, y0 = 28, sp = 8, invert = false) {
  const bg = invert ? 24 : 245;
  const fg = invert ? 232 : 20;
  const gray = new Uint8Array(w * h).fill(bg);
  for (let li = 0; li < 5; li++) {
    const y = y0 + li * sp;
    for (let x = 10; x < w - 10; x++) {
      gray[y * w + x] = fg;
    }
  }
  return gray;
}

// 1. detectPolarityInverted
const normalStaff = makeStaffGray(W, H, 28, 8, false);
const invertedStaff = makeStaffGray(W, H, 28, 8, true);
assert.equal(bridge.detectPolarityInverted(normalStaff, W, H), 0, 'normal page must not be inverted');
assert.equal(bridge.detectPolarityInverted(invertedStaff, W, H), 1, 'inverted page must be detected');
assertCanaryIntact('detectPolarityInverted');

// 2. detectActivePageBounds
const bordered = new Uint8Array(W * H).fill(25);
for (let y = 12; y < 84; y++) {
  for (let x = 18; x < 110; x++) bordered[y * W + x] = 240;
}
const bounds = bridge.detectActivePageBounds(bordered, W, H, 140);
assert.ok(bounds.x <= 20 && bounds.x >= 16, `unexpected bounds.x=${bounds.x}`);
assert.ok(bounds.y <= 14 && bounds.y >= 10, `unexpected bounds.y=${bounds.y}`);
assert.ok(bounds.w >= 88 && bounds.w <= 96, `unexpected bounds.w=${bounds.w}`);
assert.ok(bounds.h >= 68 && bounds.h <= 76, `unexpected bounds.h=${bounds.h}`);
assertCanaryIntact('detectActivePageBounds');

// 3. suppressFoldCreases
const creased = makeStaffGray(W, H, 28, 8, false);
for (let y = 0; y < H; y++) {
  creased[y * W + 64] = 175;
  creased[y * W + 65] = 170;
}
const creaseRes = bridge.suppressFoldCreases(creased, W, H);
assert.equal(creaseRes.gray.length, W * H);
assert.ok(creaseRes.suppressedCols >= 0);
assertCanaryIntact('suppressFoldCreases');

// 4. flattenIllumination
const flat = bridge.flattenIllumination(normalStaff, W, H, 16);
assert.equal(flat.length, W * H);
assert.ok(flat[0] >= 220, `expected bright paper corner, got ${flat[0]}`);
assertCanaryIntact('flattenIllumination');

// 5. flattenOpponentColorRgba
const rgba = new Uint8ClampedArray(W * H * 4);
for (let i = 0; i < W * H; i++) {
  const v = normalStaff[i];
  rgba[i * 4] = v;
  rgba[i * 4 + 1] = Math.max(0, v - 8);
  rgba[i * 4 + 2] = Math.max(0, v - 30);
  rgba[i * 4 + 3] = 255;
}
const opp = bridge.flattenOpponentColorRgba(rgba, W, H);
assert.equal(opp.gray.length, W * H);
assert.equal(opp.inverted, 0);
assertCanaryIntact('flattenOpponentColorRgba');

// 6. compensateYellowTapeRgba (draw a yellow tape patch: high R, high G, low B)
const tapeRgba = new Uint8ClampedArray(rgba);
for (let y = 20; y < 50; y++) {
  for (let x = 30; x < 60; x++) {
    const o = (y * W + x) * 4;
    tapeRgba[o] = 220;
    tapeRgba[o + 1] = 200;
    tapeRgba[o + 2] = 110;
    tapeRgba[o + 3] = 255;
  }
}
const tapeRes = bridge.compensateYellowTapeRgba(tapeRgba, W, H);
assert.equal(tapeRes.rgba.length, W * H * 4);
assert.ok(tapeRes.tapePixels > 0, `expected yellow tape pixels > 0, got ${tapeRes.tapePixels}`);
assertCanaryIntact('compensateYellowTapeRgba');

// 7. suppressColoredAnnotationsRgba (draw a bright red pen stroke)
const annRgba = new Uint8ClampedArray(rgba);
for (let x = 40; x < 80; x++) {
  const o = (50 * W + x) * 4;
  annRgba[o] = 230;
  annRgba[o + 1] = 45;
  annRgba[o + 2] = 45;
  annRgba[o + 3] = 255;
}
const annRes = bridge.suppressColoredAnnotationsRgba(annRgba, W, H, 42, 75);
assert.equal(annRes.rgba.length, W * H * 4);
assert.ok(annRes.suppressedPixels > 0, `expected suppressed annotation pixels > 0, got ${annRes.suppressedPixels}`);
assertCanaryIntact('suppressColoredAnnotationsRgba');

// 8. rotateGray
const rot = bridge.rotateGray(normalStaff, W, H, 0.0);
assert.equal(rot.length, W * H);
assert.equal(rot[28 * W + 40], normalStaff[28 * W + 40], '0 rad rotation should preserve staff line pixel');
assertCanaryIntact('rotateGray');

// 9. detectPageQuadCorners
const quadRes = bridge.detectPageQuadCorners(bordered, W, H, 140);
assert.equal(quadRes.quad.length, 8);
assert.ok(typeof quadRes.detected === 'boolean');
assertCanaryIntact('detectPageQuadCorners');

// 10. rectifyPerspectiveQuad (identity quad)
const idQuad = new Float32Array([0, 0, W - 1, 0, W - 1, H - 1, 0, H - 1]);
const rect = bridge.rectifyPerspectiveQuad(normalStaff, W, H, idQuad);
assert.equal(rect.length, W * H);
assert.equal(rect[28 * W + 40], normalStaff[28 * W + 40], 'identity quad should preserve staff line pixel');
assertCanaryIntact('rectifyPerspectiveQuad');

// 11. detectPageGutter
const gutterX = bridge.detectPageGutter(normalStaff, W, H);
assert.ok(Number.isInteger(gutterX));
assertCanaryIntact('detectPageGutter');

// 12. detectTearOffset
const tearShift = bridge.detectTearOffset(normalStaff, W, H, 16);
assert.ok(Number.isInteger(tearShift));
assertCanaryIntact('detectTearOffset');

// 13. detectPageDamageStrips
const dmg = bridge.detectPageDamageStrips(normalStaff, W, H, 20, 70);
assert.ok(Number.isInteger(dmg));
assertCanaryIntact('detectPageDamageStrips');

// 14. estimateAnisotropicStretch
const stretch = bridge.estimateAnisotropicStretch(normalStaff, W, H, 28, 60, 8.0);
assert.ok(typeof stretch.detected === 'boolean');
assert.ok(Number.isFinite(stretch.scaleX) && Number.isFinite(stretch.ratio));
assertCanaryIntact('estimateAnisotropicStretch');

// 15. detectStaves
const staves = bridge.detectStaves(normalStaff, W, H, 8);
assert.equal(staves.length, 1, `expected 1 staff, got ${staves.length}`);
assert.equal(staves[0].yLines.length, 5);
assert.ok(Math.abs(staves[0].sp - 8) < 1.0, `unexpected sp=${staves[0].sp}`);
assertCanaryIntact('detectStaves');

// 16. inferHeaderSig (classIds: 4=acc_#, 21=digit_4; two sharps + two 4s -> 4/4, +2)
const sig = bridge.inferHeaderSig(
  new Uint8Array([4, 4, 21, 21]),
  new Float32Array([0.95, 0.92, 0.98, 0.97]),
);
assert.equal(sig.timeNum, 4, `expected timeNum=4, got ${sig.timeNum}`);
assert.equal(sig.timeDen, 4, `expected timeDen=4, got ${sig.timeDen}`);
assert.equal(sig.keyFifths, 2, `expected keyFifths=2, got ${sig.keyFifths}`);
assertCanaryIntact('inferHeaderSig');

// 17. extractCrop (omr_extract_crop_64x48x2_u8)
const crop = extractCrop(normalStaff, W, H, 64, 44, staves[0].yLines, staves[0].sp, null);
assert.equal(crop.length, L2_H * L2_W * 2);
let maxCh0 = 0;
let maxCh1 = 0;
for (let i = 0; i < L2_H * L2_W; i++) {
  if (crop[i * 2] > maxCh0) maxCh0 = crop[i * 2];
  if (crop[i * 2 + 1] > maxCh1) maxCh1 = crop[i * 2 + 1];
}
assert.ok(maxCh0 > 100, `expected ink on crop ch0, got max=${maxCh0}`);
assert.equal(maxCh1, 255, `expected staff line on crop ch1=255, got max=${maxCh1}`);
assertCanaryIntact('extractCrop');

// 18. computePageLevels
const lvls = bridge.computePageLevels(normalStaff);
assert.ok(lvls.paperWhite >= 240, `unexpected paperWhite=${lvls.paperWhite}`);
assert.ok(lvls.span >= 32, `unexpected span=${lvls.span}`);
assertCanaryIntact('computePageLevels');

// 19. buildL0GridMask (text label 1 overwrites music label 0)
const l0Mask = bridge.buildL0GridMask(
  44, 32, 100.0, 100.0,
  new Float32Array([0, 0, 50, 50, 10, 10, 20, 20]),
  new Uint8Array([0, 1]),
);
assert.equal(l0Mask.length, 44 * 32);
assert.equal(l0Mask[0], 0);
assert.equal(l0Mask[5 * 32 + 5], 1);
assert.equal(l0Mask[43 * 32 + 31], 2);
assertCanaryIntact('buildL0GridMask');

// 20. letterboxResize
const lbSrc = new Uint8Array(40 * 20).fill(250);
for (let x = 10; x < 30; x++) lbSrc[10 * 40 + x] = 0;
const lbOut = bridge.letterboxResize(lbSrc, 40, 20, 64, 255, 4);
assert.equal(lbOut.length, 64 * 64);
assert.equal(lbOut[0], 255);
assert.ok(lbOut.some((v) => v < 80), 'expected dark stroke in letterboxed tile');
assertCanaryIntact('letterboxResize');

// 21. rectifyStaffCurvature
const curved = new Uint8Array(90 * 60).fill(250);
for (let x = 0; x < 90; x++) {
  const y = x < 30 ? 26 : x < 60 ? 34 : 26;
  curved[y * 90 + x] = 10;
  curved[(y + 1) * 90 + x] = 10;
}
const curvRes = bridge.rectifyStaffCurvature(curved, 90, 60, 30.0, 12.0);
assert.equal(curvRes.rectified, true);
assert.equal(curvRes.gray.length, 90 * 60);
assertCanaryIntact('rectifyStaffCurvature');

// 22. encodeScoreTextTokens
const tokRes = bridge.encodeScoreTextTokens('mf dolce', 16);
assert.ok(tokRes.length >= 3, `expected >= 3 tokens, got ${tokRes.length}`);
assert.equal(tokRes.ids[1], 2, 'expected space token ID=2');
for (let k = 0; k < tokRes.length; k++) {
  assert.ok(tokRes.ids[k] > 0, `unexpected blank=0 token at ${k}`);
}
assertCanaryIntact('encodeScoreTextTokens');

// 23. estimateSkewDeg
const skewDeg = bridge.estimateSkewDeg(normalStaff, W, H, 10.0, 0.5);
assert.ok(Math.abs(skewDeg) <= 1.5, `expected near-zero skew on straight staff, got ${skewDeg}`);
assertCanaryIntact('estimateSkewDeg');

// 24. extractL1TileFromBox
const boxTile = bridge.extractL1TileFromBox(normalStaff, W, H, 16, 24, 96, 68, 64, 255, 4);
assert.equal(boxTile.length, 64 * 64);
assert.equal(boxTile[0], 255);
assert.ok(boxTile.some((v) => v < 80), 'expected ink inside L1 box tile');
assertCanaryIntact('extractL1TileFromBox');

console.log('STAGE0_WASM_E2E_OK: 24/24 shared exports verified | 0xDEADBEEF canary intact');
