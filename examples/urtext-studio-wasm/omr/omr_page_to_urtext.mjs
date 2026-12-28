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


/**
 * Illumination flattening + small-angle deskew for real phone-photo scores.
 * Uses an O(W*H) integral image so shaded corners and diagonal shadows
 * become uniform white paper (245-255) with crisp dark ink (0-60).
 */
export function flattenIlluminationGray(gray, w, h, opts = {}) {
  const r = opts.radius || Math.max(20, Math.round(Math.min(w, h) / 28));
  const stride = w + 1;
  const sat = new Float64Array((w + 1) * (h + 1));
  for (let y = 0; y < h; y++) {
    let rowSum = 0;
    const gOff = y * w;
    const sOff = (y + 1) * stride;
    const pOff = y * stride;
    for (let x = 0; x < w; x++) {
      rowSum += gray[gOff + x];
      sat[sOff + x + 1] = sat[pOff + x + 1] + rowSum;
    }
  }
  const out = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) {
    const y0 = Math.max(0, y - r);
    const y1 = Math.min(h - 1, y + r);
    const s0 = y0 * stride;
    const s1 = (y1 + 1) * stride;
    const gOff = y * w;
    for (let x = 0; x < w; x++) {
      const x0 = Math.max(0, x - r);
      const x1 = Math.min(w - 1, x + r);
      const area = (x1 - x0 + 1) * (y1 - y0 + 1);
      const mean = (sat[s1 + x1 + 1] - sat[s1 + x0] - sat[s0 + x1 + 1] + sat[s0 + x0]) / area;
      // Slightly lift denominator above local mean so pure white stays crisp 255
      const ratio = gray[gOff + x] / Math.max(28, mean);
      let v;
      if (ratio >= 0.92) v = 255;
      else if (ratio <= 0.45) v = 0;
      else v = ((ratio - 0.45) / (0.92 - 0.45)) * 255;
      out[gOff + x] = Math.max(0, Math.min(255, Math.round(v)));
    }
  }
  return out;
}

export function estimateDeskewAngleRad(gray, w, h) {
  // Downsample stride to keep deskew fast (~8-15 ms on 1083x1400)
  const step = Math.max(2, Math.floor(Math.max(w, h) / 360));
  const cx = w * 0.5;
  const cy = h * 0.5;
  const pts = [];
  for (let y = Math.floor(h * 0.12); y < Math.floor(h * 0.88); y += step) {
    const off = y * w;
    for (let x = Math.floor(w * 0.05); x < Math.floor(w * 0.95); x += step) {
      if (gray[off + x] < 140) pts.push(x - cx, y - cy);
    }
  }
  if (pts.length < 200) return 0;
  const bins = new Int32Array(h);
  function scoreAngle(deg) {
    const rad = (deg * Math.PI) / 180;
    const s = Math.sin(rad);
    const c = Math.cos(rad);
    bins.fill(0);
    for (let i = 0; i < pts.length; i += 2) {
      const ry = Math.round(pts[i] * s + pts[i + 1] * c + cy);
      if (ry >= 0 && ry < h) bins[ry]++;
    }
    let varSum = 0;
    for (let y = 0; y < h; y++) varSum += bins[y] * bins[y];
    return varSum;
  }
  let bestDeg = 0;
  let bestScore = -1;
  for (let deg = -3.5; deg <= 3.5; deg += 0.25) {
    const sc = scoreAngle(deg);
    if (sc > bestScore) { bestScore = sc; bestDeg = deg; }
  }
  const c0 = bestDeg;
  for (let deg = c0 - 0.25; deg <= c0 + 0.25; deg += 0.05) {
    const sc = scoreAngle(deg);
    if (sc > bestScore) { bestScore = sc; bestDeg = deg; }
  }
  return (bestDeg * Math.PI) / 180;
}

export function rotateGray(gray, w, h, angleRad) {
  if (Math.abs(angleRad) < 0.001) return gray;
  const out = new Uint8Array(w * h).fill(255);
  const cx = w * 0.5;
  const cy = h * 0.5;
  const c = Math.cos(-angleRad);
  const s = Math.sin(-angleRad);
  for (let y = 0; y < h; y++) {
    const dy = y - cy;
    const off = y * w;
    for (let x = 0; x < w; x++) {
      const dx = x - cx;
      const sx = Math.round(dx * c - dy * s + cx);
      const sy = Math.round(dx * s + dy * c + cy);
      if (sx >= 0 && sx < w && sy >= 0 && sy < h) {
        out[off + x] = gray[sy * w + sx];
      }
    }
  }
  return out;
}

export function prepareScorePageGray(gray, w, h) {
  const flat = flattenIlluminationGray(gray, w, h);
  const angleRad = estimateDeskewAngleRad(flat, w, h);
  const clean = rotateGray(flat, w, h, angleRad);
  return { gray: clean, deskewDeg: (angleRad * 180) / Math.PI };
}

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
      if (minLine > Math.max(0.08, meanInk * 1.05) && score > 0.07) {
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

function estimateBandLevels(gray, w, h, yTop, yBot) {
  const hist = new Uint32Array(256);
  let count = 0;
  const xStep = Math.max(1, Math.floor(w / 256));
  for (let y = yTop; y <= yBot; y++) {
    const off = y * w;
    for (let x = 0; x < w; x += xStep) {
      hist[gray[off + x]]++;
      count++;
    }
  }
  const p01Target = count * 0.01;
  const p75Target = count * 0.75;
  let acc = 0;
  let p01 = -1;
  let p75 = 240;
  for (let v = 0; v < 256; v++) {
    acc += hist[v];
    if (p01 < 0 && acc >= p01Target) p01 = v;
    if (acc >= p75Target) { p75 = v; break; }
  }
  if (p01 < 0) p01 = 20;
  const span = Math.max(48, p75 - p01);
  return { paperWhite: p75, inkBlack: p01, span };
}

export function extractCrop64x48x2(gray, w, h, cx, cy, staffYLines, sp, levels = null) {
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
      const inkVal = levels
        ? ((levels.paperWhite - val) / levels.span) * 255
        : (255 - val);
      crop[(ry * L2_W + rx) * 2] = Math.max(0, Math.min(255, Math.round(inkVal)));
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

  // Adaptive background normalization so shaded/gray phone-photo paper maps to 0 ink
  const levels = estimateBandLevels(gray, w, h, yTop, yBot);
  const invSpan = 1.0 / levels.span;

  // Vertical projection ignoring horizontal staff-line rows
  const colInk = new Float32Array(w);
  for (let x = 0; x < w; x++) {
    let s = 0;
    for (let y = yTop; y <= yBot; y++) {
      if (lineMask[y - yTop]) continue;
      const ink = (levels.paperWhite - gray[y * w + x]) * invSpan;
      if (ink > 0.50) s += ink;
    }
    colInk[x] = s;
  }

  const thr = Math.max(0.9, sp * 0.14);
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
        const ink = (levels.paperWhite - gray[y * w + xx]) * invSpan;
        if (ink > 0.50) {
          mass += ink;
          ySum += y * ink;
        }
      }
    }
    if (mass < 1) continue;
    const cx = 0.5 * (sx0 + sx1);
    const cy = ySum / mass;
    const crop = extractCrop64x48x2(gray, w, h, cx, cy, staff.yLines, sp, levels);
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
  const onProgress = typeof opts.onProgress === 'function' ? opts.onProgress : null;
  let workGray = gray;
  let deskewDeg = 0;
  if (opts.skipPreprocess !== true) {
    if (onProgress) onProgress('Flattening lighting & deskewing page...');
    const prep = prepareScorePageGray(gray, w, h);
    workGray = prep.gray;
    deskewDeg = prep.deskewDeg;
  }
  const staves = detectStavesFromGray(workGray, w, h, opts);
  if (staves.length === 0) {
    return { ok: false, dsl: '', staves: 0, totalSymbols: 0, totalNotes: 0, totalRests: 0, reason: 'No 5-line staves detected in image.' };
  }
  const stavesWithDetections = [];
  let totalSymbols = 0;
  const classCounts = {};

  for (let si = 0; si < staves.length; si++) {
    const staff = staves[si];
    const windows = extractStaffSymbolWindows(workGray, w, h, staff, opts);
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
    deskewDeg: Number(deskewDeg.toFixed(2)),
    totalSymbols,
    classCounts,
  };
}
