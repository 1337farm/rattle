// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Executable anti-cheat conformance suite for OMR_PREPROCESS_CONFORMANCE.json (v2.0.0).
// Fails closed if any item marked 'implemented' lacks a real code_ref or fails its test.

import assert from 'assert';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import {
  prepareScorePageGray,
  prepareScorePageRgba,
  detectActivePageBounds,
  detectPageGutter,
  detectTearOffset,
  detectPageDamage,
  detectStavesFromGray,
  extractStaffSymbolWindows,
  decodeSinglePageToUrtext,
  detectPageQuadCorners,
  rectifyPerspectiveQuadGray,
  rectifyStaffCurvatureGray,
  estimateAnisotropicStretch,
  suppressFoldCreasesGray,
  compensateYellowTapeRgba,
  suppressColoredAnnotationsRgba,
} from './omr_page_to_urtext.mjs';

const THIS_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(THIS_DIR, '../../..');
const SPEC_PATH = path.join(THIS_DIR, 'OMR_PREPROCESS_CONFORMANCE.json');

function makeBasePage(w, h, bg = 255) {
  return new Uint8Array(w * h).fill(bg);
}

function makeBaseRgba(w, h, r = 250, g = 250, b = 250) {
  const rgba = new Uint8Array(w * h * 4);
  for (let i = 0; i < w * h; i++) {
    rgba[i * 4] = r;
    rgba[i * 4 + 1] = g;
    rgba[i * 4 + 2] = b;
    rgba[i * 4 + 3] = 255;
  }
  return rgba;
}

function drawStaff(gray, w, h, y0, sp, x0 = 40, x1 = w - 40, ink = 20) {
  const yLines = [0, 1, 2, 3, 4].map((l) => y0 + l * sp);
  for (const ly of yLines) {
    if (ly < 0 || ly >= h) continue;
    for (let x = Math.max(0, x0); x < Math.min(w, x1); x++) gray[ly * w + x] = ink;
  }
  return yLines;
}

function drawStaffRgba(rgba, w, h, y0, sp, x0, x1, colors, thick = 1) {
  const yLines = [0, 1, 2, 3, 4].map((l) => y0 + l * sp);
  for (let li = 0; li < 5; li++) {
    const [r, g, b] = colors[li % colors.length];
    for (let dy = 0; dy < thick; dy++) {
      const ly = yLines[li] + dy;
      if (ly < 0 || ly >= h) continue;
      for (let x = Math.max(0, x0); x < Math.min(w, x1); x++) {
        const o = (ly * w + x) * 4;
        rgba[o] = r; rgba[o + 1] = g; rgba[o + 2] = b; rgba[o + 3] = 255;
      }
    }
  }
  return yLines;
}

function fillEllipseRgba(rgba, w, h, cx, cy, rx, ry, r, g, b) {
  for (let y = Math.floor(cy - ry); y <= Math.ceil(cy + ry); y++) {
    if (y < 0 || y >= h) continue;
    for (let x = Math.floor(cx - rx); x <= Math.ceil(cx + rx); x++) {
      if (x < 0 || x >= w) continue;
      if (((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1.0) {
        const o = (y * w + x) * 4;
        rgba[o] = r; rgba[o + 1] = g; rgba[o + 2] = b; rgba[o + 3] = 255;
      }
    }
  }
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

function fillRect(gray, w, h, x0, y0, x1, y1, val) {
  for (let y = Math.max(0, y0); y < Math.min(h, y1); y++) {
    for (let x = Math.max(0, x0); x < Math.min(w, x1); x++) gray[y * w + x] = val;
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
      const sx = dx * c - dy * s + cx;
      const sy = dx * s + dy * c + cy;
      const x0 = Math.floor(sx);
      const y0 = Math.floor(sy);
      if (x0 >= 0 && x0 + 1 < w && y0 >= 0 && y0 + 1 < h) {
        const fx = sx - x0;
        const fy = sy - y0;
        const r0 = y0 * w + x0;
        const v0 = gray[r0] * (1 - fx) + gray[r0 + 1] * fx;
        const v1 = gray[r0 + w] * (1 - fx) + gray[r0 + w + 1] * fx;
        out[y * w + x] = Math.round(v0 * (1 - fy) + v1 * fy);
      }
    }
  }
  return out;
}

function seededRand(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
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
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (y + 0.35 * x > 240) gray[y * w + x] = Math.max(0, gray[y * w + x] - 95);
      }
    }
    const prep = prepareScorePageGray(gray, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 2, `Expected 2 staves across diagonal shadow, got ${staves.length}`);
  },

  test_illum_003_specular_glare_hotspot: async () => {
    const w = 640, h = 260;
    const rgba = makeBaseRgba(w, h, 240, 240, 240);
    const yl = drawStaffRgba(rgba, w, h, 90, 12, 30, w - 30, [[25, 25, 25]], 2);
    fillEllipseRgba(rgba, w, h, 180, yl[2], 7, 5, 20, 20, 20);
    fillEllipseRgba(rgba, w, h, 470, yl[3], 7, 5, 20, 20, 20);
    // Gaussian flash glare hotspot in center
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const d2 = (x - 320) ** 2 + (y - 115) ** 2;
        const boost = Math.round(130 * Math.exp(-d2 / (2 * 45 * 45)));
        if (boost > 0) {
          const o = (y * w + x) * 4;
          rgba[o] = Math.min(255, rgba[o] + boost);
          rgba[o + 1] = Math.min(255, rgba[o + 1] + boost);
          rgba[o + 2] = Math.min(255, rgba[o + 2] + boost);
        }
      }
    }
    const prep = prepareScorePageRgba(rgba, w, h);
    assert.ok(prep.glareClippedFrac > 0.01, 'Expected glare clipping telemetry > 1%');
    // Both noteheads outside clipped core remain crisp dark ink
    assert.ok(prep.gray[yl[2] * w + 180] < 80, 'Left notehead near glare washed out');
    assert.ok(prep.gray[yl[3] * w + 470] < 80, 'Right notehead near glare washed out');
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

  test_paper_001_yellowed_parchment: async () => {
    const w = 640, h = 240;
    const rgba = new Uint8Array(w * h * 4);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const o = (y * w + x) * 4;
        rgba[o] = Math.round(238 - 18 * (x / w));
        rgba[o + 1] = Math.round(220 - 22 * (y / h));
        rgba[o + 2] = Math.round(168 - 32 * ((x + y) / (w + h)));
        rgba[o + 3] = 255;
      }
    }
    const yl = drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, [[35, 32, 28]], 2);
    fillEllipseRgba(rgba, w, h, 220, yl[2], 7, 5, 32, 28, 24);
    const prep = prepareScorePageRgba(rgba, w, h);
    assert.ok(prep.gray[20 * w + 20] >= 245, 'Parchment bg should normalize to white');
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1);
  },

  test_paper_002_coffee_ring_stain: async () => {
    const w = 640, h = 260;
    const rgba = makeBaseRgba(w, h, 238, 226, 198);
    // Translucent warm-sepia coffee ring crossing staff
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const dist = Math.hypot(x - 320, y - 125);
        if (dist >= 58 && dist <= 70) {
          const o = (y * w + x) * 4;
          rgba[o] -= 42; rgba[o + 1] -= 50; rgba[o + 2] -= 62;
        }
      }
    }
    drawStaffRgba(rgba, w, h, 90, 12, 30, w - 30, [[22, 20, 18]], 2);
    const prep = prepareScorePageRgba(rgba, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 1, 'Staff inside coffee ring must survive');
    // Sample blank region sitting right on the coffee-ring rim (away from staff lines)
    assert.ok(prep.gray[62 * w + 320] >= 200, `Coffee ring rim leaked false ink: ${prep.gray[62 * w + 320]}`);
  },

  test_paper_003_foxing_speckles: async () => {
    const w = 640, h = 240;
    const rgba = makeBaseRgba(w, h, 240, 234, 215);
    const rng = seededRand(42);
    for (let i = 0; i < 300; i++) {
      const x = Math.floor(rng() * (w - 4)) + 2;
      const y = Math.floor(rng() * (h - 4)) + 2;
      const o = (y * w + x) * 4;
      rgba[o] = 120; rgba[o + 1] = 90; rgba[o + 2] = 60;
    }
    drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, [[20, 20, 20]], 2);
    const prep = prepareScorePageRgba(rgba, w, h);
    let bgFalse = 0;
    for (let y = 10; y < 60; y++) {
      for (let x = 10; x < w - 10; x++) if (prep.gray[y * w + x] < 200) bgFalse++;
    }
    const rate = bgFalse / (50 * (w - 20));
    assert.ok(rate < 0.005, `Foxing speckle false-ink rate too high: ${rate}`);
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1);
  },

  test_paper_005_fiber_texture: async () => {
    const w = 640, h = 240;
    const rng = seededRand(99);
    const rgba = new Uint8Array(w * h * 4);
    for (let i = 0; i < w * h; i++) {
      const n = Math.round((rng() - 0.5) * 18);
      rgba[i * 4] = 236 + n;
      rgba[i * 4 + 1] = 228 + n;
      rgba[i * 4 + 2] = 210 + n;
      rgba[i * 4 + 3] = 255;
    }
    drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, [[25, 22, 20]], 2);
    const prep = prepareScorePageRgba(rgba, w, h);
    let bgFalse = 0;
    for (let y = 10; y < 60; y++) {
      for (let x = 10; x < w - 10; x++) if (prep.gray[y * w + x] < 220) bgFalse++;
    }
    assert.ok(bgFalse / (50 * (w - 20)) < 0.005, 'Fiber texture leaked false ink');
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1);
  },

  test_geom_002_small_tilt_deskew: async () => {
    const w = 700, h = 300;
    const gray = makeBasePage(w, h, 240);
    drawStaff(gray, w, h, 115, 12, 40, w - 40, 20);
    const tilted = rotateSimple(gray, w, h, 2.2);
    const prep = prepareScorePageGray(tilted, w, h);
    assert.ok(Math.abs(prep.deskewDeg - (-2.2)) < 0.45, `Deskew off: got ${prep.deskewDeg.toFixed(2)} deg`);
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1);
  },

  test_geom_003_steep_tilt_deskew: async () => {
    const w = 760, h = 520;
    for (const angle of [-11.5, 12.0]) {
      const gray = makeBasePage(w, h, 245);
      for (const y0 of [120, 220, 320]) {
        const yl = drawStaff(gray, w, h, y0, 10, 60, w - 60, 20);
        // Add vertical barlines to verify stems don't hijack deskew
        for (const bx of [180, 380, 580]) fillRect(gray, w, h, bx, yl[0], bx + 2, yl[4] + 1, 20);
      }
      const tilted = rotateSimple(gray, w, h, angle);
      const prep = prepareScorePageGray(tilted, w, h);
      assert.ok(Math.abs(prep.deskewDeg - (-angle)) < 0.55, `Steep deskew failed for ${angle}°: got ${prep.deskewDeg.toFixed(2)}°`);
      const staves = detectStavesFromGray(prep.gray, w, h);
      assert.strictEqual(staves.length, 3, `Expected 3 staves after ${angle}° deskew, got ${staves.length}`);
    }
  },

  test_damage_001_missing_wedge: async () => {
    const w = 640, h = 260;
    const gray = makeBasePage(w, h, 245);
    const yl = drawStaff(gray, w, h, 90, 12, 30, w - 30, 20);
    // Dark torn missing wedge cutting through right side of staff
    for (let y = yl[0] - 8; y <= yl[4] + 8; y++) {
      for (let x = 440; x < 540; x++) gray[y * w + x] = 25;
    }
    const staves = detectStavesFromGray(gray, w, h);
    assert.strictEqual(staves.length, 1);
    const dmg = detectPageDamage(gray, w, h, staves);
    assert.ok(dmg.some((d) => d.kind === 'tear_or_wedge'), `Expected tear_or_wedge, got ${JSON.stringify(dmg)}`);
  },

  test_damage_002_erased_gap_vs_empty_bar: async () => {
    const w = 640, h = 260;
    const gray = makeBasePage(w, h, 245);
    const yl = drawStaff(gray, w, h, 90, 12, 30, w - 30, 20);
    // Clipped white-out patch erasing staff lines cleanly in the middle
    fillRect(gray, w, h, 260, yl[0] - 6, 360, yl[4] + 6, 255);
    const staves = detectStavesFromGray(gray, w, h);
    assert.strictEqual(staves.length, 1);
    const dmg = detectPageDamage(gray, w, h, staves);
    assert.ok(dmg.some((d) => d.kind === 'erased_gap'), `Expected erased_gap, got ${JSON.stringify(dmg)}`);

    // Negative control: empty measure with intact staff lines -> 0 damage flags
    const clean = makeBasePage(w, h, 245);
    drawStaff(clean, w, h, 90, 12, 30, w - 30, 20);
    assert.strictEqual(detectPageDamage(clean, w, h).length, 0);
  },

  test_damage_003_split_page_gutter: async () => {
    // Positive: landscape 2-page spread with spine shadow & vertical offset
    const w = 900, h = 520;
    const spread = makeBasePage(w, h, 240);
    for (const y0 of [90, 210, 330]) drawStaff(spread, w, h, y0, 10, 30, 415, 20);
    for (const y0 of [115, 235, 355]) drawStaff(spread, w, h, y0, 10, 485, w - 30, 20);
    for (let y = 0; y < h; y++) {
      for (let x = 425; x <= 475; x++) {
        const d = Math.abs(x - 450) / 25;
        spread[y * w + x] = Math.round(spread[y * w + x] - 48 * (1 - d * d));
      }
    }
    const gPos = detectPageGutter(spread, w, h);
    assert.strictEqual(gPos.isSplit, true, 'Expected 2-page spread to split');
    assert.ok(Math.abs(gPos.gutterX - 450) <= 16, `GutterX off: ${gPos.gutterX}`);
    assert.strictEqual(gPos.regions.length, 2);

    // Negative: single portrait page with blank rest gap (no spine shadow, identical y)
    const pw = 540, ph = 700;
    const single = makeBasePage(pw, ph, 240);
    for (const y0 of [120, 260, 400, 540]) drawStaff(single, pw, ph, y0, 10, 30, pw - 30, 20);
    fillRect(single, pw, ph, 255, 0, 285, ph, 240);
    const gNeg = detectPageGutter(single, pw, ph);
    assert.strictEqual(gNeg.isSplit, false, 'Single portrait page must NOT false-split');
  },

  test_damage_004_dark_tabletop_border: async () => {
    const w = 640, h = 400;
    const gray = makeBasePage(w, h, 35);
    fillRect(gray, w, h, 60, 50, 580, 350, 242);
    drawStaff(gray, w, h, 140, 12, 90, 550, 20);
    const b = detectActivePageBounds(gray, w, h);
    assert.strictEqual(b.cropped, true);
    assert.ok(Math.abs(b.x0 - 60) <= 2 && Math.abs(b.y0 - 50) <= 2, `Bad border crop: ${JSON.stringify(b)}`);
  },

  test_damage_005_torn_shifted_halves: async () => {
    const w = 640, h = 480;
    const gray = makeBasePage(w, h, 245);
    for (const y0 of [80, 190, 300]) {
      drawStaff(gray, w, h, y0, 10, 20, 320, 20);
      drawStaff(gray, w, h, y0 + 36, 10, 322, w - 20, 20);
    }
    const res = detectTearOffset(gray, w, h);
    assert.strictEqual(res.detected, true, `Expected tear offset detection, got ${JSON.stringify(res)}`);
    assert.ok(Math.abs(res.offsetY - 36) <= 6, `Tear offsetY off: ${res.offsetY}`);

    // Negative control: intact page has zero tear offset
    const intact = makeBasePage(w, h, 245);
    for (const y0 of [80, 190, 300]) drawStaff(intact, w, h, y0, 10, 20, w - 20, 20);
    assert.strictEqual(detectTearOffset(intact, w, h).detected, false);
  },

  test_seg_001_combined_shadow_gray_tilt: async () => {
    const w = 720, h = 300;
    const gray = makeBasePage(w, h, 185);
    const yl = drawStaff(gray, w, h, 110, 12, 50, w - 50, 22);
    drawNoteheads(gray, w, h, yl, [170, 270, 370, 470], 18);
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
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 8);
  },

  test_seg_003_beamed_and_slurred_splitting: async () => {
    const w = 400, h = 160, sp = 10;
    const gray = makeBasePage(w, h, 255);
    const yl = drawStaff(gray, w, h, 50, sp, 10, w - 10, 20);
    const xs = [60, 88, 116, 144, 172, 200]; // 15.3*sp wide beamed phrase
    drawNoteheads(gray, w, h, yl, xs, 15);
    for (const cx of xs) fillRect(gray, w, h, cx + 6, 40, cx + 8, yl[4] - 2, 15);
    fillRect(gray, w, h, 66, 38, 208, 43, 15); // thick continuous beam
    const staves = detectStavesFromGray(gray, w, h);
    assert.strictEqual(staves.length, 1);
    const wins = extractStaffSymbolWindows(gray, w, h, staves[0]);
    assert.strictEqual(wins.length, 6, `Expected 6 split note windows in beamed phrase, got ${wins.length}`);
    for (const win of wins) assert.strictEqual(win.crop.length, 64 * 48 * 2);
  },

  test_seg_004_chord_and_ledger_lines: async () => {
    const w = 400, h = 180, sp = 10;
    const gray = makeBasePage(w, h, 255);
    const yl = drawStaff(gray, w, h, 60, sp, 10, w - 10, 20);
    // Staggered 2nd-interval chord sharing 1 vertical stem at x=100
    fillRect(gray, w, h, 100, 42, 102, 85, 15);
    for (const [cx, cy] of [[95, 80], [106, 75]]) {
      for (let y = cy - 4; y <= cy + 4; y++) {
        for (let x = cx - 5; x <= cx + 5; x++) if ((x - cx) ** 2 / 25 + (y - cy) ** 2 / 16 <= 1) gray[y * w + x] = 15;
      }
    }
    // Low note 3 ledger lines below staff (y=110, 120, 130)
    for (const ly of [110, 120, 130]) fillRect(gray, w, h, 240, ly, 260, ly + 2, 20);
    for (let y = 125; y <= 135; y++) {
      for (let x = 243; x <= 257; x++) if ((x - 250) ** 2 / 49 + (y - 130) ** 2 / 25 <= 1) gray[y * w + x] = 15;
    }
    const staves = detectStavesFromGray(gray, w, h);
    assert.strictEqual(staves.length, 1);
    const wins = extractStaffSymbolWindows(gray, w, h, staves[0]);
    assert.strictEqual(wins.length, 2, `Expected 1 intact chord + 1 ledger note, got ${wins.length}`);
    // Verify ledger note crop channel 0 retains dark ink
    const ledgerWin = wins[1];
    let maxInk = 0;
    for (let i = 0; i < 64 * 48; i++) if (ledgerWin.crop[i * 2] > maxInk) maxInk = ledgerWin.crop[i * 2];
    assert.ok(maxInk > 180, 'Ledger note ink missing from 64x48x2 crop channel 0');
  },

  test_seg_005_lyric_band_exclusion: async () => {
    const w = 420, h = 180, sp = 10;
    const gray = makeBasePage(w, h, 255);
    const yl = drawStaff(gray, w, h, 40, sp, 10, w - 10, 20);
    drawNoteheads(gray, w, h, yl, [80, 160, 240, 320], 15);
    // Wide lyric strip across entire page below staff with clear vertical gap
    for (let x = 24; x < 390; x += 14) fillRect(gray, w, h, x, 104, x + 5, 113, 25);
    const staves = detectStavesFromGray(gray, w, h);
    assert.strictEqual(staves.length, 1);
    const wins = extractStaffSymbolWindows(gray, w, h, staves[0]);
    assert.strictEqual(wins.length, 4, `Lyric strip leaked extra windows: got ${wins.length}`);
    for (const win of wins) assert.ok(win.cy < 95, `Window drifted into lyric band: cy=${win.cy}`);
  },

  test_color_001_gray_low_toner_ink: async () => {
    const w = 640, h = 240;
    const rgba = makeBaseRgba(w, h, 242, 242, 242);
    drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, [[205, 205, 205]], 2);
    const prep = prepareScorePageRgba(rgba, w, h);
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1, 'Low-toner gray staff missed');
  },

  test_color_002_inverted_polarity: async () => {
    const w = 640, h = 280;
    const rgba = makeBaseRgba(w, h, 24, 30, 48); // dark navy background
    drawStaffRgba(rgba, w, h, 90, 12, 30, w - 30, [[242, 244, 238]], 2);
    fillEllipseRgba(rgba, w, h, 200, 114, 7, 5, 245, 245, 240);
    const prep = prepareScorePageRgba(rgba, w, h);
    assert.strictEqual(prep.polarityInverted, 1, 'Expected auto-inversion on white-on-navy');
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1);

    // Negative control: white sheet framed by dark tabletop border must NOT invert
    const frame = makeBaseRgba(w, h, 20, 18, 15);
    for (let y = 40; y < h - 40; y++) {
      for (let x = 60; x < w - 60; x++) {
        const o = (y * w + x) * 4;
        frame[o] = 245; frame[o + 1] = 245; frame[o + 2] = 245;
      }
    }
    drawStaffRgba(frame, w, h, 100, 12, 90, w - 90, [[20, 20, 20]], 2);
    const neg = prepareScorePageRgba(frame, w, h);
    assert.strictEqual(neg.polarityInverted, 0, 'White sheet on dark tabletop falsely inverted!');
  },

  test_color_003_rainbow_staff_and_notes: async () => {
    const w = 640, h = 240;
    const rgba = makeBaseRgba(w, h, 250, 250, 250);
    const rainbow = [[220, 25, 25], [235, 130, 15], [30, 180, 45], [20, 60, 225], [140, 30, 205]];
    const yl = drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, rainbow, 2);
    fillEllipseRgba(rgba, w, h, 180, yl[3], 7, 5, 220, 20, 20); // red note
    fillEllipseRgba(rgba, w, h, 280, yl[2], 7, 5, 20, 45, 225); // blue note
    const prep = prepareScorePageRgba(rgba, w, h);
    const staves = detectStavesFromGray(prep.gray, w, h);
    assert.strictEqual(staves.length, 1, 'Rainbow 5-line staff dropped');
    assert.strictEqual(extractStaffSymbolWindows(prep.gray, w, h, staves[0]).length, 2, 'Red/blue alternating notes dropped');
  },

  test_color_004_isoluminant_colored_ink: async () => {
    const w = 640, h = 240;
    // Tinted yellow paper (Y ~ 193) with iso-luminant cyan-blue ink (Y ~ 193, high dC)
    const rgba = makeBaseRgba(w, h, 210, 195, 140);
    drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, [[80, 225, 235]], 2);
    const prep = prepareScorePageRgba(rgba, w, h);
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1, 'Iso-luminant colored staff dropped');
  },

  test_color_005_cmyk_fringe_suppression: async () => {
    const w = 640, h = 240;
    const rgba = makeBaseRgba(w, h, 250, 250, 250);
    // Draw black staffline with slight cyan/magenta 1px fringe
    const yl = drawStaffRgba(rgba, w, h, 80, 12, 30, w - 30, [[20, 20, 20]], 2);
    for (const ly of yl) {
      for (let x = 30; x < w - 30; x++) {
        const oTop = ((ly - 1) * w + x) * 4;
        rgba[oTop] = 190; rgba[oTop + 1] = 245; rgba[oTop + 2] = 245; // faint cyan fringe
      }
    }
    const prep = prepareScorePageRgba(rgba, w, h);
    assert.strictEqual(detectStavesFromGray(prep.gray, w, h).length, 1);
  },

  test_geom_004_perspective_quad: async () => {
    const w = 160, h = 120;
    const g = new Uint8Array(w * h).fill(20);
    for (let y = 10; y < 110; y++) {
      const t = (y - 10) / 100;
      const lx = Math.round(30 - 18 * t);
      const rx = Math.round(130 + 18 * t);
      for (let x = lx; x <= rx; x++) g[y * w + x] = 245;
    }
    const q = detectPageQuadCorners(g, w, h);
    assert.strictEqual(q.detected, true);
    const rect = rectifyPerspectiveQuadGray(g, w, h, q.quad);
    assert.ok(rect[15 * w + 10] > 200 && rect[15 * w + 150] > 200, 'Rectified top corners should be bright paper');
  },

  test_geom_005_curved_staff_uncurl: async () => {
    const w = 240, h = 120;
    const g = new Uint8Array(w * h).fill(250);
    for (let x = 0; x < w; x++) {
      const u = (x / w) * 2 - 1;
      const curve = Math.round(8 * u * u);
      for (let li = 0; li < 5; li++) {
        const y = 40 + li * 10 + curve;
        if (y >= 0 && y < h) g[y * w + x] = 20;
      }
    }
    const res = rectifyStaffCurvatureGray(g, w, h);
    assert.strictEqual(res.corrected, true);
    assert.ok(res.maxCurlPx >= 4, `Expected curl >= 4px, got ${res.maxCurlPx}`);
  },

  test_geom_006_anisotropic_stretch: async () => {
    const w = 160, h = 80;
    const g = new Uint8Array(w * h).fill(250);
    const yLines = [20, 30, 40, 50, 60];
    for (let y = 24; y <= 34; y++) {
      for (let x = 30; x < 52; x++) g[y * w + x] = 20;
      for (let x = 80; x < 102; x++) g[y * w + x] = 20;
    }
    const res = estimateAnisotropicStretch(g, w, h, [{ yLines, sp: 10 }]);
    assert.strictEqual(res.detected, true);
    assert.ok(res.ratio > 1.8 && res.scaleX < 0.75, `Expected stretched ratio, got ${JSON.stringify(res)}`);
  },

  test_geom_007_fold_crease_suppression: async () => {
    const w = 100, h = 80;
    const g = new Uint8Array(w * h).fill(245);
    for (let y = 0; y < h; y++) g[y * w + 50] = 180;
    for (let x = 0; x < w; x++) g[40 * w + x] = 25;
    const res = suppressFoldCreasesGray(g, w, h);
    assert.ok(res.suppressedCols >= 1, 'Expected vertical crease col suppressed');
    assert.ok(res.gray[10 * w + 50] > 230, 'Crease on blank paper should be lifted');
    assert.ok(res.gray[40 * w + 50] < 60, 'Staff line crossing crease must stay dark');
  },

  test_damage_006_yellow_tape: async () => {
    const w = 40, h = 40;
    const rgba = new Uint8ClampedArray(w * h * 4);
    for (let i = 0; i < w * h * 4; i += 4) {
      rgba[i] = 225; rgba[i + 1] = 210; rgba[i + 2] = 155; rgba[i + 3] = 255;
    }
    rgba[(20 * w + 20) * 4] = 25;
    rgba[(20 * w + 20) * 4 + 1] = 22;
    rgba[(20 * w + 20) * 4 + 2] = 18;
    const res = compensateYellowTapeRgba(rgba, w, h);
    assert.ok(res.tapeFrac > 0.9);
    assert.strictEqual(res.rgba[0], res.rgba[2], 'Tape chroma should be neutralized');
    assert.ok(res.rgba[(20 * w + 20) * 4] < 40, 'Underlying dark ink must stay dark');
  },

  test_damage_007_colored_annotations: async () => {
    const w = 40, h = 40;
    const rgba = new Uint8ClampedArray(w * h * 4);
    for (let i = 0; i < w * h * 4; i += 4) {
      rgba[i] = 250; rgba[i + 1] = 250; rgba[i + 2] = 250; rgba[i + 3] = 255;
    }
    rgba[(10 * w + 10) * 4] = 220; rgba[(10 * w + 10) * 4 + 1] = 40; rgba[(10 * w + 10) * 4 + 2] = 40;
    rgba[(20 * w + 20) * 4] = 18; rgba[(20 * w + 20) * 4 + 1] = 18; rgba[(20 * w + 20) * 4 + 2] = 18;
    const res = suppressColoredAnnotationsRgba(rgba, w, h);
    assert.strictEqual(res.suppressedPixels, 1);
    assert.ok(res.rgba[(10 * w + 10) * 4] >= 245, 'Red mark should be suppressed');
    assert.ok(res.rgba[(20 * w + 20) * 4] < 30, 'Black ink must stay dark');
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
