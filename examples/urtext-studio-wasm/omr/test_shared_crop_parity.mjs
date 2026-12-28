// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Cross-runtime bit-exact parity test proving JS `extractCrop64x48x2` matches
// compiled `#![no_std]` WASM `omr_extract_crop_64x48x2_u8` byte-for-byte.

import assert from 'assert';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { extractCrop64x48x2 } from './omr_page_to_urtext.mjs';

const THIS_DIR = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_WASM = path.resolve(THIS_DIR, '../omr-wasm/.build/omr_engine.wasm');
const wasmPath = process.env.OMR_WASM_PATH || DEFAULT_WASM;
assert.ok(fs.existsSync(wasmPath), `Missing omr_engine.wasm at ${wasmPath}`);

const wasmBytes = fs.readFileSync(wasmPath);
const { instance } = await WebAssembly.instantiate(wasmBytes, {});
const ex = instance.exports;
assert.strictEqual(typeof ex.omr_extract_crop_64x48x2_u8, 'function', 'Missing omr_extract_crop_64x48x2_u8 export');

const memBytes = ex.memory.buffer;
const basePtr = 16384; // well above any static data segment

function runWasmCrop(gray, w, h, cx, cy, staffYLines, sp, levels = null) {
  const grayPtr = basePtr;
  const staffPtr = (grayPtr + gray.length + 15) & ~15;
  const outPtr = (staffPtr + staffYLines.length * 4 + 15) & ~15;
  const needed = outPtr + 64 * 48 * 2;
  if (needed > ex.memory.buffer.byteLength) {
    const pages = Math.ceil((needed - ex.memory.buffer.byteLength) / 65536);
    ex.memory.grow(pages);
  }
  const u8 = new Uint8Array(ex.memory.buffer);
  u8.set(gray, grayPtr);
  const f32 = new Float32Array(ex.memory.buffer, staffPtr, staffYLines.length);
  for (let i = 0; i < staffYLines.length; i++) f32[i] = staffYLines[i];

  const pw = levels ? levels.paperWhite : 255.0;
  const spn = levels ? levels.span : 0.0;
  const rc = ex.omr_extract_crop_64x48x2_u8(h, w, grayPtr, cx, cy, staffPtr, staffYLines.length, sp, pw, spn, outPtr);
  assert.strictEqual(rc, 0, `omr_extract_crop_64x48x2_u8 failed rc=${rc}`);
  return new Uint8Array(ex.memory.buffer.slice(outPtr, outPtr + 64 * 48 * 2));
}

function compareExact(label, jsBuf, wasmBuf) {
  assert.strictEqual(jsBuf.length, wasmBuf.length, `${label}: length mismatch`);
  let maxDiff = 0;
  let diffs = 0;
  for (let i = 0; i < jsBuf.length; i++) {
    const d = Math.abs(jsBuf[i] - wasmBuf[i]);
    if (d > 0) {
      diffs++;
      if (d > maxDiff) maxDiff = d;
    }
  }
  assert.ok(diffs === 0, `${label}: expected bit-exact parity, got ${diffs} differing bytes (maxDiff=${maxDiff})`);
}

// Case 1: Raw polarity + 5-line staff + diagonal ink stroke
{
  const w = 128, h = 128;
  const gray = new Uint8Array(w * h).fill(248);
  const staffY = [40, 52, 64, 76, 88];
  for (const ly of staffY) {
    for (let x = 8; x < w - 8; x++) {
      gray[ly * w + x] = 22;
      gray[(ly + 1) * w + x] = 35;
    }
  }
  for (let i = 0; i < 40; i++) {
    const x = 44 + i;
    const y = 44 + i;
    gray[y * w + x] = 10;
  }
  const js = extractCrop64x48x2(gray, w, h, 64, 64, staffY, 12, null);
  const ws = runWasmCrop(gray, w, h, 64, 64, staffY, 12, null);
  compareExact('raw_5line_staff', js, ws);
}

// Case 2: Levels-normalized + out-of-bounds top-left corner
{
  const w = 64, h = 64;
  const gray = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) gray[y * w + x] = (x * 3 + y * 2) % 256;
  }
  const staffY = [8, 18, 28, 38, 48];
  const levels = { paperWhite: 210, span: 120 };
  const js = extractCrop64x48x2(gray, w, h, 4.25, 6.5, staffY, 10, levels);
  const ws = runWasmCrop(gray, w, h, 4.25, 6.5, staffY, 10, levels);
  compareExact('levels_oob_corner', js, ws);
}

// Case 3: Invalid sp rejected
{
  const rc = ex.omr_extract_crop_64x48x2_u8(16, 16, basePtr, 8, 8, basePtr + 256, 0, 0.0, 255.0, 0.0, basePtr + 512);
  assert.strictEqual(rc, -1, 'Expected -1 for sp=0');
}

console.log('SHARED_CROP_PARITY_OK: 2/2 bit-exact (0 differing bytes) | wasm=' + path.basename(wasmPath));
void memBytes;
