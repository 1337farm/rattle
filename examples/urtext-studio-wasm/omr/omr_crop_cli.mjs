#!/usr/bin/env node
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Thin batch CLI bridge exposing compiled `omr_engine.wasm`
// `omr_extract_crop_64x48x2_u8` to Python training generators (`generate_hierarchical_omr_tree.py`)
// so training slice extraction executes the exact same `#![no_std]` WASM binary as the browser.
//
// Protocol (stdin JSON -> stdout JSON or binary):
//   Input JSON: { wasm_path, w, h, gray_b64, crops: [{ cx, cy, sp, staff_y: [...], paper_white?, span? }] }
//   Output JSON: { ok: true, count: N, crops_b64: "..." }  (N * 64 * 48 * 2 raw uint8 HWC bytes)

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const THIS_DIR = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_WASM = path.resolve(THIS_DIR, '../omr-wasm/.build/omr_engine.wasm');

const raw = fs.readFileSync(0, 'utf8');
const req = JSON.parse(raw);
const wasmPath = req.wasm_path || DEFAULT_WASM;
if (!fs.existsSync(wasmPath)) {
  console.error(JSON.stringify({ ok: false, error: `Missing WASM binary: ${wasmPath}` }));
  process.exit(1);
}

const wasmBytes = fs.readFileSync(wasmPath);
const { instance } = await WebAssembly.instantiate(wasmBytes, {});
const ex = instance.exports;
if (typeof ex.omr_extract_crop_64x48x2_u8 !== 'function') {
  console.error(JSON.stringify({ ok: false, error: 'omr_extract_crop_64x48x2_u8 export missing' }));
  process.exit(1);
}

const gray = Buffer.from(req.gray_b64, 'base64');
const w = req.w | 0;
const h = req.h | 0;
if (gray.length !== w * h) {
  console.error(JSON.stringify({ ok: false, error: `gray size mismatch: ${gray.length} != ${w * h}` }));
  process.exit(1);
}

const CROP_BYTES = 64 * 48 * 2;
const crops = req.crops || [];
const grayPtr = ex.__heap_base ? ((ex.__heap_base.value >>> 0) + 15) & ~15 : 65536;
const staffPtr = (grayPtr + gray.length + 15) & ~15;
const maxStaffLen = crops.reduce((m, c) => Math.max(m, (c.staff_y || []).length), 0);
const outPtr = (staffPtr + Math.max(16, maxStaffLen * 4) + 15) & ~15;
const needed = outPtr + CROP_BYTES;
if (needed > ex.memory.buffer.byteLength) {
  ex.memory.grow(Math.ceil((needed - ex.memory.buffer.byteLength) / 65536));
}

new Uint8Array(ex.memory.buffer).set(gray, grayPtr);
const packed = Buffer.allocUnsafe(crops.length * CROP_BYTES);

for (let i = 0; i < crops.length; i++) {
  const c = crops[i];
  const syl = c.staff_y || [];
  const f32 = new Float32Array(ex.memory.buffer, staffPtr, syl.length);
  for (let k = 0; k < syl.length; k++) f32[k] = syl[k];
  const pw = typeof c.paper_white === 'number' ? c.paper_white : 255.0;
  const spn = typeof c.span === 'number' ? c.span : 0.0;
  const rc = ex.omr_extract_crop_64x48x2_u8(h, w, grayPtr, c.cx, c.cy, staffPtr, syl.length, c.sp, pw, spn, outPtr);
  if (rc !== 0) {
    console.error(JSON.stringify({ ok: false, error: `omr_extract_crop_64x48x2_u8 failed rc=${rc} at crop ${i}` }));
    process.exit(1);
  }
  packed.set(new Uint8Array(ex.memory.buffer, outPtr, CROP_BYTES), i * CROP_BYTES);
}

process.stdout.write(JSON.stringify({ ok: true, count: crops.length, crops_b64: packed.toString('base64') }));
