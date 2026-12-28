// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Executable anti-cheat conformance suite for OMR_PREPROCESS_CONFORMANCE.json.
// Fails closed if any item marked 'implemented' lacks a real code_ref or fails its test.

import assert from 'assert';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import {
  prepareScorePageGray,
  detectStavesFromGray,
  extractStaffSymbolWindows,
  decodeSinglePageToUrtext,
} from './omr_page_to_urtext.mjs';

const THIS_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(THIS_DIR, '../../..');
const SPEC_PATH = path.join(THIS_DIR, 'OMR_PREPROCESS_CONFORMANCE.json');

function makeBasePage(w, h, bg = 255) {
  return new Uint8Array(w * h).fill(bg);
}

function drawStaff(gray, w, h, y0, sp, x0 = 40, x1 = w - 40, ink = 20) {
  const yLines = [0, 1, 2, 3, 4].map((l) => y0 + l * sp);
  for (const ly of yLines) {
    if (ly < 0 || ly >= h) continue;
    for (let x = Math.max(0, x0); x < Math.min(w, x1); x++) gray[ly * w + x] = ink;
  }
  return yLines;
}

function drawNoteheads(gray, w, h, yLines, xs, ink = 15) {
  for (let i = 0; i < xs.length; i++) {
    const cx = xs[i];
    const cy = yLines[4 - (i % 4)];
    for (let y = cy - 5; y <= cy + 5; y++) {
      if (y < 0 || y >= h) continue;
      for (let x = cx - 7; x <= cx + 7; x++) {
        if (x < 0 || x >= w) continue;
        if ((x - cx) ** 2 / 49 + (y - cy) ** 2 / 25 <= 1.0) gray[y * w + x] = ink;
      }
    }
  }
}

function rotateSimple(gray, w, h, deg) {
  const out = new Uint8Array(w * h).fill(gray[0]);
  const rad = (deg * Math.PI) / 180;
  const c = Math.cos(-rad);
  const s = Math.sin(-rad);
  const cx = w * 0.5;
  const cy = h * 0.5;
  for (let y = 0; y < h; y++) {
    const dy = y - cy;
    for (let x = 0; x < w; x++) {
      const dx = x - cx;
      const sx = Math.round(dx * c - dy * s + cx);
      const sy = Math.round(dx * s + dy * c + cy);
      if (sx >= 0 && sx < w && sy >= 0 && sy < h) out[y * w + x] = gray[sy * w + sx];
    }
  }
  return out;
}

const TESTS = {
  test_illum_001_global_gray_exposure: async () => {
    const w = 640, h = 240;
    const gray = makeBasePage(w, h, 175);
    const yl = drawStaff(gray, w, h, 80, 12, 30, w - 30, 22);
    drawNoteheads(gray, w, h, yl, [150, 250, 350, 450], 18);
    const prep = prepareScorePageGray(gray, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 1);
    assert.strictEqual(extractStaffSymbolWindows(prep.gray, w, h, staves[0]).length, 4);
  },

  test_illum_002_diagonal_cast_shadow: async () => {
    const w = 640, h = 360;
    const gray = makeBasePage(w, h, 220);
    drawStaff(gray, w, h, 70, 11, 30, w - 30, 25);
    drawStaff(gray, w, h, 210, 11, 30, w - 30, 25);
    // Apply hard diagonal cast shadow across lower half (-95 gray drop)
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (y + 0.35 * x > 240) {
          gray[y * w + x] = Math.max(0, gray[y * w + x] - 95);
        }
      }
    }
    const prep = prepareScorePageGray(gray, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 2, `Expected 2 staves across diagonal shadow, got ${staves.length}`);
  },

  test_illum_004_faded_low_contrast_ink: async () => {
    const w = 640, h = 240;
    const gray = makeBasePage(w, h, 190);
    const yl = drawStaff(gray, w, h, 80, 12, 30, w - 30, 105);
    drawNoteheads(gray, w, h, yl, [160, 260, 360, 460], 95);
    const prep = prepareScorePageGray(gray, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 1);
    assert.strictEqual(extractStaffSymbolWindows(prep.gray, w, h, staves[0]).length, 4);
  },

  test_illum_005_vignetting_dark_corners: async () => {
    const w = 640, h = 360;
    const gray = makeBasePage(w, h, 235);
    drawStaff(gray, w, h, 80, 11, 30, w - 30, 25);
    drawStaff(gray, w, h, 220, 11, 30, w - 30, 25);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const dx = (x - w * 0.5) / (w * 0.5);
        const dy = (y - h * 0.5) / (h * 0.5);
        const r2 = Math.min(1.5, dx * dx + dy * dy);
        gray[y * w + x] = Math.max(0, Math.round(gray[y * w + x] - 55 * r2));
      }
    }
    const prep = prepareScorePageGray(gray, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 2, `Expected 2 staves under vignetting, got ${staves.length}`);
  },

  test_geom_002_small_tilt_deskew: async () => {
    const w = 700, h = 300;
    const gray = makeBasePage(w, h, 240);
    drawStaff(gray, w, h, 115, 12, 40, w - 40, 20);
    const tilted = rotateSimple(gray, w, h, 2.2);
    const prep = prepareScorePageGray(tilted, w, h);
    assert.ok(Math.abs(prep.deskewDeg - (-2.2)) < 0.45, `Deskew off: got ${prep.deskewDeg.toFixed(2)} deg`);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 1);
  },

  test_seg_001_combined_shadow_gray_tilt: async () => {
    const w = 720, h = 300;
    const gray = makeBasePage(w, h, 185);
    const yl = drawStaff(gray, w, h, 110, 12, 50, w - 50, 22);
    drawNoteheads(gray, w, h, yl, [170, 270, 370, 470], 18);
    // Add diagonal shadow + 1.8 deg tilt
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (x + y * 0.6 > 420) gray[y * w + x] = Math.max(0, gray[y * w + x] - 65);
      }
    }
    const tilted = rotateSimple(gray, w, h, 1.8);
    const fakeRunner = {
      classifyCrop64x48x2() { return { classId: 9, className: 'nh_solid', confidence: 0.9, margin: 0.8 }; },
    };
    const res = await decodeSinglePageToUrtext(tilted, w, h, fakeRunner, { title: 'Combined' });
    assert.strictEqual(res.ok, true, `Combined defect failed: ${res.reason}`);
    assert.strictEqual(res.staves, 1);
    assert.strictEqual(res.totalNotes, 4, `Expected 4 notes, got ${res.totalNotes}`);
  },

  test_seg_002_multi_system_detection: async () => {
    const w = 640, h = 760;
    const gray = makeBasePage(w, h, 220);
    const ys = [120, 195, 270, 345, 480, 555, 630, 705];
    for (const y of ys) drawStaff(gray, w, h, y, 8, 30, w - 30, 25);
    const prep = prepareScorePageGray(gray, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 8, `Expected 8 staves, got ${staves.length}`);
  },
};

const spec = JSON.parse(fs.readFileSync(SPEC_PATH, 'utf8'));
let passed = 0;
let checked = 0;
const counts = { implemented: 0, partial: 0, gap: 0 };

for (const item of spec.items) {
  counts[item.status] = (counts[item.status] || 0) + 1;
  if (item.status !== 'implemented') continue;
  checked++;
  assert.ok(item.code_ref, `${item.id}: missing code_ref`);
  const [relPath, sym] = item.code_ref.split(':');
  const fullPath = path.join(REPO_ROOT, relPath);
  assert.ok(fs.existsSync(fullPath), `${item.id}: code_ref file missing: ${relPath}`);
  const src = fs.readFileSync(fullPath, 'utf8');
  assert.ok(src.includes(sym), `${item.id}: symbol '${sym}' missing from ${relPath}`);

  if (item.test_ref && item.test_ref.startsWith('omr-wasm:')) {
    const rsTest = item.test_ref.slice('omr-wasm:'.length);
    const libRs = fs.readFileSync(path.join(REPO_ROOT, 'examples/urtext-studio-wasm/omr-wasm/src/lib.rs'), 'utf8');
    assert.ok(libRs.includes(rsTest), `${item.id}: Rust test '${rsTest}' missing`);
    passed++;
  } else {
    assert.ok(TESTS[item.test_ref], `${item.id}: JS test '${item.test_ref}' not registered`);
    await TESTS[item.test_ref]();
    passed++;
  }
}

console.log(`PREPROCESS_CONFORMANCE_OK: ${passed}/${checked} implemented checks passed | status=${JSON.stringify(counts)}`);
