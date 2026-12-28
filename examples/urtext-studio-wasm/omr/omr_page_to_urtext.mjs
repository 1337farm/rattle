// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Single-page end-to-end OMR pipeline (browser + Node):
//   grayscale page -> detectStavesFromGray -> extractStaffSymbolWindows (64x48x2)
//   -> runner.classifyCrop64x48x2 (omr_engine.wasm MPBD v5) -> symbolsToUrtextDsl

export const L2_H = 64;
export const L2_W = 48;

const TREBLE_SCALE = [
  ['c', 2], ['d', 2], ['e', 2], ['f', 2], ['g', 2], ['a', 2], ['b', 2],
  ['c', 3], ['d', 3], ['e', 3], ['f', 3], ['g', 3], ['a', 3], ['b', 3],
  ['c', 4], ['d', 4], ['e', 4], ['f', 4], ['g', 4], ['a', 4], ['b', 4],
  ['c', 5], ['d', 5], ['e', 5], ['f', 5], ['g', 5], ['a', 5], ['b', 5],
  ['c', 6], ['d', 6], ['e', 6], ['f', 6], ['g', 6], ['a', 6], ['b', 6],
];
// Bottom staff line indices into TREBLE_SCALE:
// treble E4 = 16, bass G2 = 4, alto/C F3 = 10
const CLEF_BOTTOM_IDX = { treble: 16, bass: 4, alto: 10 };

export function detectStavesFromGray(gray, w, h, opts = {}) {
  const minSp = opts.minSp || Math.max(4, Math.floor(h / 180));
  const maxSp = opts.maxSp || Math.min(48, Math.floor(h / 10));
  const maxStaves = opts.maxStaves || 12;

  const rowInk = new Float32Array(h);
  for (let y = 0; y < h; y++) {
    let sum = 0;
    const off = y * w;
    for (let x = 0; x < w; x++) sum += (255 - gray[off + x]);
    rowInk[y] = sum / (w * 255);
  }

  let meanInk = 0;
  for (let y = 0; y < h; y++) meanInk += rowInk[y];
  meanInk /= Math.max(1, h);

  const candidates = [];
  for (let sp = minSp; sp <= maxSp; sp++) {
    const staffH = 4 * sp;
    for (let y0 = 0; y0 + staffH < h; y0++) {
      let lineSum = 0;
      let gapSum = 0;
      let minLine = 1;
      for (let l = 0; l < 5; l++) {
        const y = y0 + l * sp;
        const v = Math.max(rowInk[y], y > 0 ? rowInk[y - 1] : 0, y + 1 < h ? rowInk[y + 1] : 0);
        lineSum += v;
        if (v < minLine) minLine = v;
        if (l < 4) {
          const gy = y + (sp >> 1);
          gapSum += rowInk[gy];
        }
      }
      const lineAvg = lineSum / 5;
      const gapAvg = gapSum / 4;
      const score = lineAvg - 1.1 * gapAvg;
      if (minLine > Math.max(0.10, meanInk * 1.1) && score > 0.08) {
        candidates.push({ y0, sp, score, yLines: [0, 1, 2, 3, 4].map((l) => y0 + l * sp) });
      }
    }
  }

  candidates.sort((a, b) => b.score - a.score);
  const staves = [];
  for (const c of candidates) {
    const cy = c.y0 + 2 * c.sp;
    const overlaps = staves.some((s) => {
      const scy = s.y0 + 2 * s.sp;
      return Math.abs(cy - scy) < Math.max(c.sp, s.sp) * 4.5;
    });
    if (!overlaps) {
      staves.push(c);
      if (staves.length >= maxStaves) break;
    }
  }
  staves.sort((a, b) => a.y0 - b.y0);
  return staves;
}

export function extractCrop64x48x2(gray, w, h, cx, cy, staffYLines, sp) {
  const halfH = 4.0 * sp;
  const halfW = 3.0 * sp;
  const y0 = cy - halfH;
  const x0 = cx - halfW;
  const scaleY = (2.0 * halfH) / L2_H;
  const scaleX = (2.0 * halfW) / L2_W;
  const crop = new Uint8Array(L2_H * L2_W * 2);

  // Channel 0: inverted grayscale bilinearly sampled
  for (let ry = 0; ry < L2_H; ry++) {
    const sy = y0 + (ry + 0.5) * scaleY;
    const yInt = Math.floor(sy);
    const fy = sy - yInt;
    for (let rx = 0; rx < L2_W; rx++) {
      const sx = x0 + (rx + 0.5) * scaleX;
      const xInt = Math.floor(sx);
      const fx = sx - xInt;
      let val = 255;
      if (xInt >= 0 && xInt < w && yInt >= 0 && yInt < h) {
        const x1 = xInt + 1 < w ? xInt + 1 : xInt;
        const y1 = yInt + 1 < h ? yInt + 1 : yInt;
        const p00 = gray[yInt * w + xInt];
        const p10 = gray[yInt * w + x1];
        const p01 = gray[y1 * w + xInt];
        const p11 = gray[y1 * w + x1];
        val = (p00 * (1 - fx) + p10 * fx) * (1 - fy) + (p01 * (1 - fx) + p11 * fx) * fy;
      }
      crop[(ry * L2_W + rx) * 2] = Math.max(0, Math.min(255, Math.round(255 - val)));
    }
  }

  // Channel 1: exact staff-line proximity map (255 on line, 128 on adjacent row)
  for (const ly of staffYLines) {
    const ry = Math.round(((ly - y0) / Math.max(1e-6, 2.0 * halfH)) * L2_H);
    if (ry >= 0 && ry < L2_H) {
      for (let rx = 0; rx < L2_W; rx++) {
        crop[(ry * L2_W + rx) * 2 + 1] = 255;
        if (ry + 1 < L2_H) crop[((ry + 1) * L2_W + rx) * 2 + 1] = 128;
      }
    }
  }
  return crop;
}

export function extractStaffSymbolWindows(gray, w, h, staff, opts = {}) {
  const sp = staff.sp;
  const maxSyms = opts.maxSymbolsPerStaff || 48;
  const yTop = Math.max(0, Math.floor(staff.yLines[0] - 2.2 * sp));
  const yBot = Math.min(h - 1, Math.ceil(staff.yLines[4] + 2.2 * sp));
  const lineMask = new Uint8Array(yBot - yTop + 1);
  for (const ly of staff.yLines) {
    for (let dy = -1; dy <= 1; dy++) {
      const idx = Math.round(ly + dy) - yTop;
      if (idx >= 0 && idx < lineMask.length) lineMask[idx] = 1;
    }
  }

  // Vertical projection ignoring horizontal staff-line rows
  const colInk = new Float32Array(w);
  for (let x = 0; x < w; x++) {
    let s = 0;
    for (let y = yTop; y <= yBot; y++) {
      if (lineMask[y - yTop]) continue;
      const ink = 255 - gray[y * w + x];
      if (ink > 45) s += ink / 255;
    }
    colInk[x] = s;
  }

  const thr = Math.max(1.2, sp * 0.16);
  const windows = [];
  let x = Math.floor(w * 0.02);
  const xEnd = Math.ceil(w * 0.98);
  while (x < xEnd && windows.length < maxSyms) {
    if (colInk[x] < thr) { x++; continue; }
    const sx0 = x;
    while (x < xEnd && colInk[x] >= thr * 0.6) x++;
    const sx1 = x;
    const width = sx1 - sx0;
    if (width < Math.max(2, Math.floor(sp * 0.25)) || width > sp * 8) continue;

    // Weighted vertical centroid (ignoring staff lines) inside the symbol window
    let mass = 0;
    let ySum = 0;
    for (let xx = sx0; xx < sx1; xx++) {
      for (let y = yTop; y <= yBot; y++) {
        if (lineMask[y - yTop]) continue;
        const ink = 255 - gray[y * w + xx];
        if (ink > 60) {
          mass += ink;
          ySum += y * ink;
        }
      }
    }
    if (mass < 1) continue;
    const cx = 0.5 * (sx0 + sx1);
    const cy = ySum / mass;
    const crop = extractCrop64x48x2(gray, w, h, cx, cy, staff.yLines, sp);
    windows.push({ cx, cy, x0: sx0, x1: sx1, crop });
  }
  return windows;
}

function pitchFromStaffY(cy, staff, clef) {
  const bottomY = staff.yLines[4];
  const stepsFromBottom = Math.round((bottomY - cy) / (staff.sp * 0.5));
  const baseIdx = CLEF_BOTTOM_IDX[clef] != null ? CLEF_BOTTOM_IDX[clef] : CLEF_BOTTOM_IDX.treble;
  const idx = Math.max(0, Math.min(TREBLE_SCALE.length - 1, baseIdx + stepsFromBottom));
  const [letter, oct] = TREBLE_SCALE[idx];
  return { letter, oct };
}

export function symbolsToUrtextDsl(stavesWithDetections, opts = {}) {
  const beatsPerBar = opts.beatsPerBar || 4;
  const title = opts.title || 'OMR Imported Score';
  const lines = [`title "${title.replace(/"/g, "'")}"`, `time ${beatsPerBar}/4`, ''];
  let totalNotes = 0;
  let totalRests = 0;

  for (let si = 0; si < stavesWithDetections.length; si++) {
    const { staff, detections } = stavesWithDetections[si];
    let clef = 'treble';
    let pendingAcc = '';
    const tokens = [];

    for (const d of detections) {
      if (d.confidence < (opts.minConf || 0.20)) continue;
      const cls = d.className;
      if (cls === 'clef_bass') { clef = 'bass'; continue; }
      if (cls === 'clef_c') { clef = 'alto'; continue; }
      if (cls === 'clef_treble') { clef = 'treble'; continue; }
      if (cls === 'acc_#') { pendingAcc = '#'; continue; }
      if (cls === 'acc_b') { pendingAcc = 'b'; continue; }
      if (cls === 'acc_n') { pendingAcc = 'n'; continue; }
      if (cls === 'acc_##') { pendingAcc = '##'; continue; }
      if (cls === 'acc_bb') { pendingAcc = 'bb'; continue; }

      if (cls === 'nh_solid' || cls === 'nh_half' || cls === 'nh_whole' || cls === 'nh_breve') {
        const dur = cls === 'nh_whole' ? '1' : cls === 'nh_half' ? '2' : '4';
        const beats = cls === 'nh_whole' ? 4 : cls === 'nh_half' ? 2 : 1;
        const { letter, oct } = pitchFromStaffY(d.cy, staff, clef);
        const acc = pendingAcc === 'n' ? '' : pendingAcc;
        pendingAcc = '';
        tokens.push({ text: `${letter.toUpperCase()}${acc}${oct}:${dur}`, beats });
        totalNotes++;
      } else if (cls === 'rest_1_2' || cls === 'rest_4' || cls === 'rest_8' || cls === 'rest_16_plus') {
        const dur = cls === 'rest_1_2' ? '2' : cls === 'rest_8' ? '8' : cls === 'rest_16_plus' ? '16' : '4';
        const beats = cls === 'rest_1_2' ? 2 : cls === 'rest_8' ? 0.5 : cls === 'rest_16_plus' ? 0.25 : 1;
        tokens.push({ text: `R:${dur}`, beats });
        totalRests++;
      }
    }

    if (tokens.length === 0) continue;
    lines.push(`part "Staff ${si + 1}" clef=${clef}`);
    let barNum = 1;
    let barBeats = 0;
    let barToks = [];
    for (const tok of tokens) {
      if (barBeats > 0 && barBeats + tok.beats > beatsPerBar + 1e-6) {
        lines.push(`  m${barNum}: ${barToks.join(' ')}`);
        barNum++;
        barBeats = 0;
        barToks = [];
      }
      barToks.push(tok.text);
      barBeats += tok.beats;
      if (Math.abs(barBeats - beatsPerBar) < 1e-6) {
        lines.push(`  m${barNum}: ${barToks.join(' ')}`);
        barNum++;
        barBeats = 0;
        barToks = [];
      }
    }
    if (barToks.length > 0) {
      lines.push(`  m${barNum}: ${barToks.join(' ')}`);
    }
    lines.push('');
  }

  if (totalNotes === 0 && totalRests === 0) {
    return { ok: false, dsl: '', totalNotes: 0, totalRests: 0, reason: 'No notes or rests detected on this page above confidence threshold.' };
  }
  return { ok: true, dsl: lines.join('\n').trim() + '\n', totalNotes, totalRests };
}

export async function decodeSinglePageToUrtext(gray, w, h, runner, opts = {}) {
  const staves = detectStavesFromGray(gray, w, h, opts);
  if (staves.length === 0) {
    return { ok: false, dsl: '', staves: 0, totalSymbols: 0, totalNotes: 0, totalRests: 0, reason: 'No 5-line staves detected in image.' };
  }
  const onProgress = typeof opts.onProgress === 'function' ? opts.onProgress : null;
  const stavesWithDetections = [];
  let totalSymbols = 0;
  const classCounts = {};

  for (let si = 0; si < staves.length; si++) {
    const staff = staves[si];
    const windows = extractStaffSymbolWindows(gray, w, h, staff, opts);
    const detections = [];
    for (let wi = 0; wi < windows.length; wi++) {
      const win = windows[wi];
      if (onProgress && (wi === 0 || wi % 4 === 0 || wi + 1 === windows.length)) {
        onProgress(`Decoding staff ${si + 1}/${staves.length} · symbol ${wi + 1}/${windows.length}...`);
      }
      const res = runner.classifyCrop64x48x2(win.crop);
      totalSymbols++;
      classCounts[res.className] = (classCounts[res.className] || 0) + 1;
      detections.push({ ...win, ...res });
    }
    stavesWithDetections.push({ staff, detections });
  }

  const out = symbolsToUrtextDsl(stavesWithDetections, opts);
  return {
    ...out,
    staves: staves.length,
    totalSymbols,
    classCounts,
  };
}
