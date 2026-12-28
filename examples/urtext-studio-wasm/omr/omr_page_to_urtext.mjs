// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Single-page end-to-end OMR pipeline (browser + Node):
//   RGBA/gray page -> prepareScorePageRgba / prepareScorePageGray
//   (opponent-color bg, polarity, stain guard, border crop, +/-15° deskew,
//    gutter split, tear-offset & damage detection)
//   -> detectStavesFromGray -> extractStaffSymbolWindows (64x48x2, SEG-003/004/005)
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

function clampByte(v) {
  return v <= 0 ? 0 : v >= 255 ? 255 : Math.round(v);
}

/**
 * Illumination flattening for grayscale uint8 pages.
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
      const ratio = gray[gOff + x] / Math.max(28, mean);
      let v;
      if (ratio >= 0.92) v = 255;
      else if (ratio <= 0.45) v = 0;
      else v = ((ratio - 0.45) / (0.92 - 0.45)) * 255;
      out[gOff + x] = clampByte(v);
    }
  }
  return out;
}

/**
 * 1/4-scale robust trimmed-quantile opponent-color background normalizer.
 * Handles COLOR-001..005, PAPER-001..003/005, and ILLUM-003 (outside clipped cores).
 * Input: Uint8Array / Uint8ClampedArray RGBA (w*h*4).
 * Output: { gray, isInverted, glareClippedFrac } with continuous 0=ink..255=paper.
 */
function boxBlurInt16Grid(src, gw, gh, radius, channels) {
  const tmp = new Int16Array(gw * gh * channels);
  const dst = new Int16Array(gw * gh * channels);
  // Horizontal pass
  for (let y = 0; y < gh; y++) {
    for (let c = 0; c < channels; c++) {
      let sum = 0;
      let cnt = 0;
      for (let x = 0; x <= Math.min(gw - 1, radius); x++) {
        sum += src[(y * gw + x) * channels + c];
        cnt++;
      }
      for (let x = 0; x < gw; x++) {
        tmp[(y * gw + x) * channels + c] = Math.round(sum / cnt);
        const addX = x + radius + 1;
        const remX = x - radius;
        if (addX < gw) { sum += src[(y * gw + addX) * channels + c]; cnt++; }
        if (remX >= 0) { sum -= src[(y * gw + remX) * channels + c]; cnt--; }
      }
    }
  }
  // Vertical pass
  for (let x = 0; x < gw; x++) {
    for (let c = 0; c < channels; c++) {
      let sum = 0;
      let cnt = 0;
      for (let y = 0; y <= Math.min(gh - 1, radius); y++) {
        sum += tmp[(y * gw + x) * channels + c];
        cnt++;
      }
      for (let y = 0; y < gh; y++) {
        dst[(y * gw + x) * channels + c] = Math.round(sum / cnt);
        const addY = y + radius + 1;
        const remY = y - radius;
        if (addY < gh) { sum += tmp[(addY * gw + x) * channels + c]; cnt++; }
        if (remY >= 0) { sum -= tmp[(remY * gw + x) * channels + c]; cnt--; }
      }
    }
  }
  return dst;
}

function boxBlurUint8Grid(src, gw, gh, radius, channels) {
  const tmp = new Uint8Array(gw * gh * channels);
  const dst = new Uint8Array(gw * gh * channels);
  for (let y = 0; y < gh; y++) {
    for (let c = 0; c < channels; c++) {
      let sum = 0;
      let cnt = 0;
      for (let x = 0; x <= Math.min(gw - 1, radius); x++) {
        sum += src[(y * gw + x) * channels + c];
        cnt++;
      }
      for (let x = 0; x < gw; x++) {
        tmp[(y * gw + x) * channels + c] = Math.round(sum / cnt);
        const addX = x + radius + 1;
        const remX = x - radius;
        if (addX < gw) { sum += src[(y * gw + addX) * channels + c]; cnt++; }
        if (remX >= 0) { sum -= src[(y * gw + remX) * channels + c]; cnt--; }
      }
    }
  }
  for (let x = 0; x < gw; x++) {
    for (let c = 0; c < channels; c++) {
      let sum = 0;
      let cnt = 0;
      for (let y = 0; y <= Math.min(gh - 1, radius); y++) {
        sum += tmp[(y * gw + x) * channels + c];
        cnt++;
      }
      for (let y = 0; y < gh; y++) {
        dst[(y * gw + x) * channels + c] = Math.round(sum / cnt);
        const addY = y + radius + 1;
        const remY = y - radius;
        if (addY < gh) { sum += tmp[(addY * gw + x) * channels + c]; cnt++; }
        if (remY >= 0) { sum -= tmp[(remY * gw + x) * channels + c]; cnt--; }
      }
    }
  }
  return dst;
}

function detectPolarityInverted(Y, w, h) {
  // Interior-only 3-gate polarity detector (ignores dark tabletop borders).
  const x0 = Math.floor(w * 0.15);
  const x1 = Math.ceil(w * 0.85);
  const y0 = Math.floor(h * 0.15);
  const y1 = Math.ceil(h * 0.85);
  const step = Math.max(1, Math.floor(Math.min(w, h) / 240));
  const hist16 = new Uint32Array(16);
  let total = 0;
  for (let y = y0; y < y1; y += step) {
    const off = y * w;
    for (let x = x0; x < x1; x += step) {
      hist16[Y[off + x] >> 4]++;
      total++;
    }
  }
  if (total < 100) return false;
  // Gate 1: 3-bin smoothed interior mode < 110
  let bestBin = 0;
  let bestSum = -1;
  for (let b = 0; b < 16; b++) {
    const s = (b > 0 ? hist16[b - 1] : 0) + hist16[b] + (b < 15 ? hist16[b + 1] : 0);
    if (s > bestSum) { bestSum = s; bestBin = b; }
  }
  const mBg = bestBin * 16 + 8;
  if (mBg >= 110) return false;

  // Gate 2: minority bright foreground mass > 2x dark minority and >= 1.5%
  let nDark = 0;
  let nLight = 0;
  for (let y = y0; y < y1; y += step) {
    const off = y * w;
    for (let x = x0; x < x1; x += step) {
      const v = Y[off + x];
      if (v < mBg - 28) nDark++;
      else if (v > mBg + 28) nLight++;
    }
  }
  const fDark = nDark / total;
  const fLight = nLight / total;
  if (!(fLight > 2.0 * fDark && fLight >= 0.015)) return false;

  // Gate 3: high-gradient stroke centers are brighter than 4px surround
  const samples = [];
  const gStep = Math.max(2, step * 2);
  for (let y = y0 + 4; y < y1 - 4; y += gStep) {
    const off = y * w;
    for (let x = x0 + 4; x < x1 - 4; x += gStep) {
      const gx = Math.abs(Y[off + x + 1] - Y[off + x - 1]);
      const gy = Math.abs(Y[(y + 1) * w + x] - Y[(y - 1) * w + x]);
      const grad = gx + gy;
      if (grad > 36) {
        const ring = [
          Y[(y - 4) * w + x], Y[(y + 4) * w + x],
          Y[off + x - 4], Y[off + x + 4],
        ].sort((a, b) => a - b);
        const med = 0.5 * (ring[1] + ring[2]);
        samples.push(Y[off + x] - med);
      }
    }
  }
  if (samples.length < 16) {
    // Fallback for crisp uniform inverted synthetic lines where 1-step edges straddle ring
    return fLight >= 0.02 && mBg < 90;
  }
  samples.sort((a, b) => a - b);
  const medDelta = samples[samples.length >> 1];
  return medDelta > 10;
}

export function flattenOpponentColorRgba(rgba, w, h, opts = {}) {
  const n = w * h;
  const Y = new Uint8Array(n);
  const C1 = new Int16Array(n);
  const C2 = new Int16Array(n);
  let glareClipped = 0;

  for (let i = 0; i < n; i++) {
    const o = i * 4;
    const r = rgba[o];
    const g = rgba[o + 1];
    const b = rgba[o + 2];
    if (r >= 253 && g >= 253 && b >= 253) glareClipped++;
    Y[i] = Math.round(0.299 * r + 0.587 * g + 0.114 * b);
    C1[i] = r - g;
    C2[i] = Math.round(0.5 * (r + g) - b);
  }

  // COLOR-005: 3x3 binomial blur on chroma (C1, C2) ONLY; keep raw Y crisp
  const C1s = new Int16Array(n);
  const C2s = new Int16Array(n);
  for (let y = 0; y < h; y++) {
    const ym = y > 0 ? y - 1 : 0;
    const yp = y + 1 < h ? y + 1 : h - 1;
    for (let x = 0; x < w; x++) {
      const xm = x > 0 ? x - 1 : 0;
      const xp = x + 1 < w ? x + 1 : w - 1;
      const i00 = ym * w + xm, i01 = ym * w + x, i02 = ym * w + xp;
      const i10 = y * w + xm,  i11 = y * w + x,  i12 = y * w + xp;
      const i20 = yp * w + xm, i21 = yp * w + x, i22 = yp * w + xp;
      C1s[i11] = (C1[i00] + 2 * C1[i01] + C1[i02] + 2 * C1[i10] + 4 * C1[i11] + 2 * C1[i12] + C1[i20] + 2 * C1[i21] + C1[i22]) >> 4;
      C2s[i11] = (C2[i00] + 2 * C2[i01] + C2[i02] + 2 * C2[i10] + 4 * C2[i11] + 2 * C2[i12] + C2[i20] + 2 * C2[i21] + C2[i22]) >> 4;
    }
  }

  const isInverted = opts.forceInvert === true ? true : (opts.disablePolarity === true ? false : detectPolarityInverted(Y, w, h));

  // Coarse tile background grid (s = 4)
  const s = 4;
  const gw = Math.max(1, Math.ceil(w / s));
  const gh = Math.max(1, Math.ceil(h / s));
  const bgGrid = new Int16Array(gw * gh * 3);
  const madGrid = new Uint8Array(gw * gh * 2);
  const idxBuf = new Int32Array(16);
  const yBuf = new Int32Array(16);
  const dyArr = new Int32Array(16);
  const dcArr = new Int32Array(16);

  for (let gy = 0; gy < gh; gy++) {
    const py0 = gy * s;
    const py1 = Math.min(h, py0 + s);
    for (let gx = 0; gx < gw; gx++) {
      const px0 = gx * s;
      const px1 = Math.min(w, px0 + s);
      let k = 0;
      for (let py = py0; py < py1; py++) {
        const off = py * w;
        for (let px = px0; px < px1; px++) {
          idxBuf[k] = off + px;
          yBuf[k] = Y[off + px];
          k++;
        }
      }
      // Small insertion sort on k <= 16 pixels by Y
      for (let a = 1; a < k; a++) {
        const ky = yBuf[a];
        const ki = idxBuf[a];
        let b = a - 1;
        while (b >= 0 && yBuf[b] > ky) {
          yBuf[b + 1] = yBuf[b];
          idxBuf[b + 1] = idxBuf[b];
          b--;
        }
        yBuf[b + 1] = ky;
        idxBuf[b + 1] = ki;
      }
      const lo = isInverted ? Math.min(k - 1, Math.floor(k * 0.12)) : Math.min(k - 1, Math.floor(k * 0.56));
      const hi = isInverted ? Math.min(k - 1, Math.floor(k * 0.37)) : Math.min(k - 1, Math.floor(k * 0.81));
      let sY = 0, sC1 = 0, sC2 = 0, cnt = 0;
      for (let a = lo; a <= hi; a++) {
        const p = idxBuf[a];
        sY += Y[p]; sC1 += C1s[p]; sC2 += C2s[p]; cnt++;
      }
      const mY = Math.round(sY / cnt);
      const mC1 = Math.round(sC1 / cnt);
      const mC2 = Math.round(sC2 / cnt);
      const gi = (gy * gw + gx) * 3;
      bgGrid[gi] = mY;
      bgGrid[gi + 1] = mC1;
      bgGrid[gi + 2] = mC2;

      // Robust MAD on trimmed neighborhood
      for (let a = 0; a < k; a++) {
        const p = idxBuf[a];
        dyArr[a] = Math.abs(Y[p] - mY);
        dcArr[a] = Math.max(Math.abs(C1s[p] - mC1), Math.abs(C2s[p] - mC2));
      }
      dyArr.subarray(0, k).sort();
      dcArr.subarray(0, k).sort();
      const mi = (gy * gw + gx) * 2;
      // Cap MAD at paper-noise ceiling (10) so 50%-fill tiles on thin staff lines
      // never inflate tauY/tauC and swallow low-toner gray ink (COLOR-001).
      madGrid[mi] = Math.min(10, dyArr[Math.floor(k * 0.25)]);
      madGrid[mi + 1] = Math.min(10, dcArr[Math.floor(k * 0.25)]);
    }
  }

  // Separable 2-pass box filter approximates Gaussian smoothing of local background
  const blurR = opts.bgRadiusTiles || Math.max(4, Math.min(10, Math.round(Math.min(gw, gh) / 22)));
  const bgSmooth1 = boxBlurInt16Grid(bgGrid, gw, gh, blurR, 3);
  const bgSmooth = boxBlurInt16Grid(bgSmooth1, gw, gh, blurR, 3);
  const madSmooth = boxBlurUint8Grid(madGrid, gw, gh, blurR, 2);

  // Full-resolution ink energy pass (bilinearly upsample coarse grid on the fly)
  const out = new Uint8Array(n);
  const w1 = 1.0;
  const w2 = 0.85; // slightly down-weights parchment yellow/blue drift (PAPER-001)
  const alpha = 1.15;

  for (let y = 0; y < h; y++) {
    const gyf = (y + 0.5) / s - 0.5;
    const gy0 = Math.max(0, Math.min(gh - 1, Math.floor(gyf)));
    const gy1 = Math.min(gh - 1, gy0 + 1);
    const fy = Math.max(0, Math.min(1, gyf - gy0));
    const off = y * w;
    for (let x = 0; x < w; x++) {
      const gxf = (x + 0.5) / s - 0.5;
      const gx0 = Math.max(0, Math.min(gw - 1, Math.floor(gxf)));
      const gx1 = Math.min(gw - 1, gx0 + 1);
      const fx = Math.max(0, Math.min(1, gxf - gx0));

      const i00 = (gy0 * gw + gx0) * 3;
      const i10 = (gy0 * gw + gx1) * 3;
      const i01 = (gy1 * gw + gx0) * 3;
      const i11 = (gy1 * gw + gx1) * 3;
      const a00 = (1 - fx) * (1 - fy);
      const a10 = fx * (1 - fy);
      const a01 = (1 - fx) * fy;
      const a11 = fx * fy;

      const yBg = bgSmooth[i00] * a00 + bgSmooth[i10] * a10 + bgSmooth[i01] * a01 + bgSmooth[i11] * a11;
      const c1Bg = bgSmooth[i00 + 1] * a00 + bgSmooth[i10 + 1] * a10 + bgSmooth[i01 + 1] * a01 + bgSmooth[i11 + 1] * a11;
      const c2Bg = bgSmooth[i00 + 2] * a00 + bgSmooth[i10 + 2] * a10 + bgSmooth[i01 + 2] * a01 + bgSmooth[i11 + 2] * a11;

      const m00 = (gy0 * gw + gx0) * 2;
      const m10 = (gy0 * gw + gx1) * 2;
      const m01 = (gy1 * gw + gx0) * 2;
      const m11 = (gy1 * gw + gx1) * 2;
      const madY = madSmooth[m00] * a00 + madSmooth[m10] * a10 + madSmooth[m01] * a01 + madSmooth[m11] * a11;
      const madC = madSmooth[m00 + 1] * a00 + madSmooth[m10 + 1] * a10 + madSmooth[m01 + 1] * a01 + madSmooth[m11 + 1] * a11;

      const p = off + x;
      const denom = isInverted ? Math.max(24, 255 - yBg + 16) : Math.max(24, yBg + 16);
      const dY = isInverted ? (Y[p] - yBg) / denom : (yBg - Y[p]) / denom;
      const dc1 = C1s[p] - c1Bg;
      const dc2 = C2s[p] - c2Bg;
      const dC = Math.hypot(w1 * dc1, w2 * dc2) / Math.max(24, yBg + 16);

      const tauY = 0.04 + 1.6 * (madY / denom);
      const tauC = 0.035 + 1.6 * (madC / Math.max(24, yBg + 16));
      let D = Math.hypot(Math.max(0, dY - tauY), alpha * Math.max(0, dC - tauC));

      // PAPER-002: warm-sepia coffee-ring guard (preserve dark sepia ink where dY >= 0.30)
      if (!isInverted && dY > 0.01 && dY < 0.30 && dC > 0.02) {
        const rBg = yBg + 0.5 * c1Bg + 0.33 * c2Bg;
        const gBg = yBg - 0.5 * c1Bg + 0.33 * c2Bg;
        const bBg = yBg - 0.67 * c2Bg;
        const o4 = p * 4;
        const rRes = rBg - rgba[o4];
        const gRes = gBg - rgba[o4 + 1];
        const bRes = bBg - rgba[o4 + 2];
        // Removing light through a brown/sepia stain absorbs B > G > R (so bRes > gRes > rRes)
        if (bRes > gRes && gRes > rRes && (bRes - rRes) > 8) {
          const sepiaRatio = (gRes - rRes) / (bRes - rRes + 1);
          if (sepiaRatio >= 0.25 && sepiaRatio <= 0.75) {
            D *= 0.20;
          }
        }
      }

      const t = Math.max(0, Math.min(1, (D - 0.02) / 0.24));
      out[p] = clampByte(255 * (1 - t * t * (3 - 2 * t)));
    }
  }

  // PAPER-003: 3x3 isolated speckle / foxing dust removal
  if (opts.despeckle !== false) {
    const clean = new Uint8Array(out);
    for (let y = 1; y < h - 1; y++) {
      const off = y * w;
      for (let x = 1; x < w - 1; x++) {
        const p = off + x;
        if (out[p] >= 165) continue;
        let nb = 0;
        if (out[p - w - 1] < 185) nb++;
        if (out[p - w] < 185) nb++;
        if (out[p - w + 1] < 185) nb++;
        if (out[p - 1] < 185) nb++;
        if (out[p + 1] < 185) nb++;
        if (out[p + w - 1] < 185) nb++;
        if (out[p + w] < 185) nb++;
        if (out[p + w + 1] < 185) nb++;
        if (nb <= 1) clean[p] = 255;
      }
    }
    return { gray: clean, isInverted, glareClippedFrac: glareClipped / Math.max(1, n) };
  }

  return { gray: out, isInverted, glareClippedFrac: glareClipped / Math.max(1, n) };
}

/**
 * DAMAGE-004: detect dark tabletop border frame around a white score page.
 */
export function detectActivePageBounds(gray, w, h) {
  const rowDarkFrac = new Float32Array(h);
  const colDarkFrac = new Float32Array(w);
  for (let y = 0; y < h; y++) {
    let d = 0;
    const off = y * w;
    for (let x = 0; x < w; x++) if (gray[off + x] < 95) d++;
    rowDarkFrac[y] = d / w;
  }
  for (let x = 0; x < w; x++) {
    let d = 0;
    for (let y = 0; y < h; y++) if (gray[y * w + x] < 95) d++;
    colDarkFrac[x] = d / h;
  }
  let y0 = 0;
  let y1 = h - 1;
  let x0 = 0;
  let x1 = w - 1;
  while (y0 < Math.floor(h * 0.35) && rowDarkFrac[y0] > 0.65) y0++;
  while (y1 > Math.floor(h * 0.65) && rowDarkFrac[y1] > 0.65) y1--;
  while (x0 < Math.floor(w * 0.35) && colDarkFrac[x0] > 0.65) x0++;
  while (x1 > Math.floor(w * 0.65) && colDarkFrac[x1] > 0.65) x1--;
  const cropped = (x0 > 0 || y0 > 0 || x1 < w - 1 || y1 < h - 1);
  return { x0, y0, x1, y1, width: x1 - x0 + 1, height: y1 - y0 + 1, cropped };
}

function downsampleGrayBox(gray, w, h, factor, bounds = null) {
  const bx0 = bounds ? bounds.x0 : 0;
  const by0 = bounds ? bounds.y0 : 0;
  const bw = bounds ? bounds.width : w;
  const bh = bounds ? bounds.height : h;
  const dw = Math.max(16, Math.floor(bw / factor));
  const dh = Math.max(16, Math.floor(bh / factor));
  const out = new Uint8Array(dw * dh);
  for (let y = 0; y < dh; y++) {
    const sy0 = by0 + y * factor;
    const sy1 = Math.min(by0 + bh, sy0 + factor);
    for (let x = 0; x < dw; x++) {
      const sx0 = bx0 + x * factor;
      const sx1 = Math.min(bx0 + bw, sx0 + factor);
      let sum = 0, cnt = 0;
      for (let sy = sy0; sy < sy1; sy++) {
        const off = sy * w;
        for (let sx = sx0; sx < sx1; sx++) { sum += gray[off + sx]; cnt++; }
      }
      out[y * dw + x] = Math.round(sum / Math.max(1, cnt));
    }
  }
  return { gray: out, w: dw, h: dh };
}

/**
 * GEOM-003: 3-stage coarse-to-fine deskew (+/-15°) using vertical-gradient
 * gating (gy > 1.8*gx) across 4 vertical strips so stems, barlines, 45° shadows,
 * and dark borders never hijack the projection peak.
 */
export function estimateDeskewAngleRad(gray, w, h, opts = {}) {
  const maxDeg = opts.maxDeg || 15.0;
  const bounds = opts.bounds || detectActivePageBounds(gray, w, h);
  const bx0 = bounds.x0;
  const by0 = bounds.y0;
  const bw = bounds.width;
  const bh = bounds.height;

  // Baseline +/-3.5 deg horizontal projection variance (y step=1 avoids aliasing 1px staff lines)
  const stepX = Math.max(2, Math.floor(bw / 160));
  const stepY = bh > 900 ? 2 : 1;
  const cx = bx0 + bw * 0.5;
  const cy = by0 + bh * 0.5;
  const basePts = [];
  for (let y = by0 + Math.floor(bh * 0.06); y < by0 + Math.floor(bh * 0.94); y += stepY) {
    const off = y * w;
    for (let x = bx0 + Math.floor(bw * 0.05); x < bx0 + Math.floor(bw * 0.95); x += stepX) {
      if (gray[off + x] < 140) basePts.push(x - cx, y - cy);
    }
  }

  // Vertical-gradient gated feature points for wide +/-15 deg search (edge straddles 1px lines)
  const gradPts = [];
  const stepGX = Math.max(2, Math.floor(bw / 150));
  const stepGY = bh > 900 ? 2 : 1;
  for (let y = by0 + Math.max(2, Math.floor(bh * 0.05)); y < by0 + Math.floor(bh * 0.95) - 2; y += stepGY) {
    for (let x = bx0 + Math.max(2, Math.floor(bw * 0.05)); x < bx0 + Math.floor(bw * 0.95) - 2; x += stepGX) {
      const p = y * w + x;
      const gy = Math.abs(gray[p + w] - gray[p - w]);
      const gx = Math.abs(gray[p + 1] - gray[p - 1]);
      if (gy >= 20 && gy > 1.8 * gx) {
        // Require local dark pixel within +/-1 row (prevents latching onto background noise)
        if (gray[p] > 175 && gray[p - w] > 175 && gray[p + w] > 175) continue;
        const strip = Math.min(3, Math.floor(((x - bx0) / Math.max(1, bw)) * 4));
        gradPts.push(x - cx, y - cy, strip);
      }
    }
  }

  if (basePts.length < 200 && gradPts.length < 300) return 0;

  const binsBase = new Int32Array(h);
  function scoreBase(deg) {
    const rad = (deg * Math.PI) / 180;
    const s = Math.sin(rad);
    const c = Math.cos(rad);
    binsBase.fill(0);
    for (let i = 0; i < basePts.length; i += 2) {
      const ry = Math.round(basePts[i] * s + basePts[i + 1] * c + cy);
      if (ry >= 0 && ry < h) binsBase[ry]++;
    }
    let varSum = 0;
    for (let y = 0; y < h; y++) varSum += binsBase[y] * binsBase[y];
    return varSum;
  }

  let bestBaseDeg = 0;
  let bestBaseScore = -1;
  if (basePts.length >= 200) {
    for (let deg = -3.5; deg <= 3.5; deg += 0.25) {
      const sc = scoreBase(deg);
      if (sc > bestBaseScore) { bestBaseScore = sc; bestBaseDeg = deg; }
    }
    const c0 = bestBaseDeg;
    for (let deg = c0 - 0.25; deg <= c0 + 0.25; deg += 0.05) {
      const sc = scoreBase(deg);
      if (sc > bestBaseScore) { bestBaseScore = sc; bestBaseDeg = deg; }
    }
  }

  if (gradPts.length < 300 || maxDeg <= 3.5) {
    return (bestBaseDeg * Math.PI) / 180;
  }

  // Strip-wise vertical-derivative energy for wide search (immune to tears & stems)
  const strips = 4;
  const sBins = new Int32Array(strips * h);
  function scoreGrad(deg) {
    const rad = (deg * Math.PI) / 180;
    const s = Math.sin(rad);
    const c = Math.cos(rad);
    sBins.fill(0);
    for (let i = 0; i < gradPts.length; i += 3) {
      const ry = Math.round(gradPts[i] * s + gradPts[i + 1] * c + cy);
      if (ry >= 0 && ry < h) sBins[gradPts[i + 2] * h + ry]++;
    }
    let energy = 0;
    for (let st = 0; st < strips; st++) {
      const base = st * h;
      for (let y = 1; y < h; y++) {
        const d = sBins[base + y] - sBins[base + y - 1];
        energy += d * d;
      }
    }
    return energy;
  }

  // Stage 1: wide coarse (+/-maxDeg, 1.0 deg step)
  const coarse = [];
  for (let deg = -maxDeg; deg <= maxDeg + 1e-6; deg += 1.0) {
    coarse.push({ deg, sc: scoreGrad(deg) });
  }
  coarse.sort((a, b) => b.sc - a.sc);
  const peaks = [coarse[0]];
  for (let i = 1; i < coarse.length; i++) {
    if (Math.abs(coarse[i].deg - peaks[0].deg) >= 2.0) {
      peaks.push(coarse[i]);
      break;
    }
  }

  // Stage 2: medium refinement (0.25 deg) around top-2 peaks
  let bestWideDeg = peaks[0].deg;
  let bestWideScore = -1;
  for (const pk of peaks) {
    for (let deg = pk.deg - 1.25; deg <= pk.deg + 1.25; deg += 0.25) {
      if (deg < -maxDeg || deg > maxDeg) continue;
      const sc = scoreGrad(deg);
      if (sc > bestWideScore) { bestWideScore = sc; bestWideDeg = deg; }
    }
  }

  // Stage 3: fine refinement (0.05 deg)
  const w0 = bestWideDeg;
  for (let deg = w0 - 0.30; deg <= w0 + 0.30; deg += 0.05) {
    if (deg < -maxDeg || deg > maxDeg) continue;
    const sc = scoreGrad(deg);
    if (sc > bestWideScore) { bestWideScore = sc; bestWideDeg = deg; }
  }

  // GEOM-002 non-regression guard
  if (Math.abs(bestWideDeg) <= 3.5 && basePts.length >= 200) {
    return (bestBaseDeg * Math.PI) / 180;
  }
  const baseGradScore = scoreGrad(bestBaseDeg);
  if (basePts.length >= 200 && bestWideScore <= baseGradScore * 1.15) {
    return (bestBaseDeg * Math.PI) / 180;
  }
  return (bestWideDeg * Math.PI) / 180;
}

/**
 * Bilinear rotation (replaces nearest-neighbor so 1-2 px stems & staff lines stay intact).
 */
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
      const sx = dx * c - dy * s + cx;
      const sy = dx * s + dy * c + cy;
      const x0 = Math.floor(sx);
      const y0 = Math.floor(sy);
      if (x0 >= 0 && x0 + 1 < w && y0 >= 0 && y0 + 1 < h) {
        const fx = sx - x0;
        const fy = sy - y0;
        const r0 = y0 * w + x0;
        const r1 = r0 + w;
        const v0 = gray[r0] * (1 - fx) + gray[r0 + 1] * fx;
        const v1 = gray[r1] * (1 - fx) + gray[r1 + 1] * fx;
        out[off + x] = clampByte(v0 * (1 - fy) + v1 * fy);
      } else if (x0 >= 0 && x0 < w && y0 >= 0 && y0 < h) {
        out[off + x] = gray[y0 * w + x0];
      }
    }
  }
  return out;
}

function ncc1D(a, b, lag) {
  const n = a.length;
  let sa = 0, sb = 0, saa = 0, sbb = 0, sab = 0, cnt = 0;
  for (let i = 0; i < n; i++) {
    const j = i + lag;
    if (j < 0 || j >= n) continue;
    const va = a[i];
    const vb = b[j];
    sa += va; sb += vb;
    saa += va * va; sbb += vb * vb;
    sab += va * vb;
    cnt++;
  }
  if (cnt < 8) return 0;
  const ma = sa / cnt;
  const mb = sb / cnt;
  const va = saa - cnt * ma * ma;
  const vb = sbb - cnt * mb * mb;
  if (va < 1e-6 || vb < 1e-6) return 0;
  return (sab - cnt * ma * mb) / Math.sqrt(va * vb);
}

/**
 * DAMAGE-003: split-page / two-page book spread center-gutter detector.
 * Guards against false splits on single portrait pages with empty center measures.
 */
export function detectPageGutter(gray, w, h, opts = {}) {
  const bounds = opts.bounds || detectActivePageBounds(gray, w, h);
  const bx0 = bounds.x0;
  const by0 = bounds.y0;
  const bw = bounds.width;
  const bh = bounds.height;
  const yStart = by0 + Math.floor(bh * 0.08);
  const yEnd = by0 + Math.floor(bh * 0.92);
  const yLen = Math.max(1, yEnd - yStart);

  const inkD = new Float32Array(bw);
  const hCross = new Float32Array(bw);
  const lumaM = new Float32Array(bw);
  let totalInk = 0;

  for (let x = 0; x < bw; x++) {
    const gx = bx0 + x;
    let inkCnt = 0;
    let crossCnt = 0;
    let lSum = 0;
    for (let y = yStart; y < yEnd; y++) {
      const p = y * w + gx;
      const v = gray[p];
      lSum += v;
      if (v < 150) {
        inkCnt++;
        if (y > 0 && y + 1 < h) {
          const gy = Math.abs(gray[p + w] - gray[p - w]);
          const gxAbs = gx > 0 && gx + 1 < w ? Math.abs(gray[p + 1] - gray[p - 1]) : 0;
          if (gy > 1.5 * gxAbs && gy > 18) crossCnt++;
        }
      }
    }
    inkD[x] = inkCnt / yLen;
    hCross[x] = crossCnt / yLen;
    lumaM[x] = lSum / yLen;
    totalInk += inkD[x];
  }

  const activeCross = [];
  const activeInk = [];
  for (let x = 0; x < bw; x++) {
    if (hCross[x] > 0.005) activeCross.push(hCross[x]);
    if (inkD[x] > 0.005) activeInk.push(inkD[x]);
  }
  activeCross.sort((a, b) => a - b);
  activeInk.sort((a, b) => a - b);
  const medCross = activeCross.length ? activeCross[activeCross.length >> 1] : 0.01;
  const medInk = activeInk.length ? activeInk[activeInk.length >> 1] : 0.01;

  const s0 = Math.floor(bw * 0.35);
  const s1 = Math.ceil(bw * 0.65);
  const gScore = new Float32Array(bw);
  const gapArr = new Float32Array(bw);
  const shArr = new Float32Array(bw);
  let bestX = -1;
  let bestG = -1;

  for (let x = s0; x < s1; x++) {
    const gap = 1 - Math.min(1, hCross[x] / Math.max(0.005, medCross));
    const inkLow = 1 - Math.min(1, inkD[x] / Math.max(0.005, medInk));
    const lRef = lumaM[Math.max(0, x - Math.floor(bw * 0.06))];
    const rRef = lumaM[Math.min(bw - 1, x + Math.floor(bw * 0.06))];
    const localBg = 0.5 * (lRef + rRef);
    const shadow = Math.max(0, Math.min(1, (localBg - lumaM[x]) / 30));
    gapArr[x] = gap;
    shArr[x] = shadow;
    const sc = 0.55 * gap + 0.25 * inkLow + 0.20 * shadow;
    gScore[x] = sc;
    if (sc > bestG) { bestG = sc; bestX = x; }
  }

  if (bestX < 0 || totalInk < 1e-4) return { isSplit: false, gutterX: -1, gutterWidthPx: 0, confidence: 0, regions: [{ id: 'FULL', x0: bx0, y0: by0, x1: bounds.x1, y1: bounds.y1 }] };

  // Expand contiguous gutter run with gap >= 0.80
  let gl = bestX;
  let gr = bestX;
  while (gl > s0 && gapArr[gl - 1] >= 0.80) gl--;
  while (gr < s1 - 1 && gapArr[gr + 1] >= 0.80) gr++;
  const gutterW = gr - gl + 1;
  const gutterCenter = bx0 + Math.round(0.5 * (gl + gr));

  // Bilateral balance check
  let leftInk = 0;
  let rightInk = 0;
  for (let x = 0; x < gl; x++) leftInk += inkD[x];
  for (let x = gr + 1; x < bw; x++) rightInk += inkD[x];
  const leftFrac = leftInk / totalInk;
  const rightFrac = rightInk / totalInk;

  // Mean spine shadow trough bonus
  let shSum = 0;
  for (let x = gl; x <= gr; x++) shSum += shArr[x];
  const meanShadow = shSum / Math.max(1, gutterW);

  // Horizontal projection NCC immediately left vs right of gutter
  const profW = Math.max(16, Math.floor(bw * 0.14));
  const pL = new Float32Array(yLen);
  const pR = new Float32Array(yLen);
  const lx0 = bx0 + Math.max(0, gl - profW);
  const lx1 = bx0 + gl;
  const rx0 = bx0 + gr + 1;
  const rx1 = bx0 + Math.min(bw, gr + 1 + profW);
  for (let y = 0; y < yLen; y++) {
    const off = (yStart + y) * w;
    let sl = 0, sr = 0;
    for (let x = lx0; x < lx1; x++) if (gray[off + x] < 160) sl++;
    for (let x = rx0; x < rx1; x++) if (gray[off + x] < 160) sr++;
    pL[y] = sl;
    pR[y] = sr;
  }
  const nccZero = ncc1D(pL, pR, 0);

  const wideEnough = gutterW >= Math.max(12, Math.floor(bw * 0.02));
  const balanced = leftFrac >= 0.20 && rightFrac >= 0.20 && gl >= Math.floor(bw * 0.25) && (bw - gr) >= Math.floor(bw * 0.25);
  const corroborated = (bw / Math.max(1, bh) >= 1.15) || meanShadow >= 0.22 || nccZero < 0.55;
  const isSplit = wideEnough && balanced && corroborated && bestG >= 0.65;

  if (!isSplit) {
    return { isSplit: false, gutterX: gutterCenter, gutterWidthPx: gutterW, confidence: Number(bestG.toFixed(3)), regions: [{ id: 'FULL', x0: bx0, y0: by0, x1: bounds.x1, y1: bounds.y1 }] };
  }

  const half = Math.ceil(gutterW * 0.5);
  return {
    isSplit: true,
    gutterX: gutterCenter,
    gutterWidthPx: gutterW,
    confidence: Number(bestG.toFixed(3)),
    regions: [
      { id: 'L', x0: bx0, y0: by0, x1: gutterCenter - half, y1: bounds.y1, cropOffsetX: bx0, cropOffsetY: by0 },
      { id: 'R', x0: gutterCenter + half, y0: by0, x1: bounds.x1, y1: bounds.y1, cropOffsetX: gutterCenter + half, cropOffsetY: by0 },
    ],
  };
}

/**
 * DAMAGE-005: 8-strip NCC vertical tear-offset detector.
 * Distinguishes a real torn/shifted half from normal multi-system whitespace or tilt.
 */
export function detectTearOffset(gray, w, h, opts = {}) {
  const ds = Math.max(1, Math.round(Math.max(w, h) / 360));
  const d = downsampleGrayBox(gray, w, h, ds, opts.bounds || null);
  const strips = 8;
  const stripW = Math.floor(d.w / strips);
  if (stripW < 8 || d.h < 32) return { detected: false, seamX: -1, offsetY: 0, confidence: 0 };

  const profs = Array.from({ length: strips }, () => new Float32Array(d.h));
  for (let s = 0; s < strips; s++) {
    const x0 = s * stripW;
    const x1 = s === strips - 1 ? d.w : x0 + stripW;
    for (let y = 1; y < d.h - 1; y++) {
      let sum = 0;
      const off = y * d.w;
      for (let x = x0 + 1; x < x1 - 1; x++) {
        const p = off + x;
        const gy = Math.abs(d.gray[p + d.w] - d.gray[p - d.w]);
        const gx = Math.abs(d.gray[p + 1] - d.gray[p - 1]);
        if (gy > 1.5 * gx && gy > 12) sum += 1;
      }
      profs[s][y] = sum;
    }
  }

  const maxLag = Math.max(8, Math.floor(d.h * 0.12));
  const lags = [];
  const peaks = [];
  const zeros = [];
  for (let s = 0; s < strips - 1; s++) {
    let bestLag = 0;
    let bestNcc = -1;
    const n0 = ncc1D(profs[s], profs[s + 1], 0);
    for (let lag = -maxLag; lag <= maxLag; lag++) {
      const c = ncc1D(profs[s], profs[s + 1], lag);
      if (c > bestNcc) { bestNcc = c; bestLag = lag; }
    }
    lags.push(bestLag);
    peaks.push(bestNcc);
    zeros.push(n0);
  }

  // Find dominant isolated step jump
  let bestS = -1;
  let bestJump = 0;
  for (let s = 0; s < lags.length; s++) {
    const absL = Math.abs(lags[s]);
    if (absL > bestJump && peaks[s] >= 0.55 && (peaks[s] - zeros[s]) >= 0.22) {
      bestJump = absL;
      bestS = s;
    }
  }
  if (bestS < 0 || bestJump < 4) return { detected: false, seamX: -1, offsetY: 0, confidence: 0 };

  const others = lags.filter((_, i) => i !== bestS).map((v) => Math.abs(v)).sort((a, b) => a - b);
  const medOther = others.length ? others[others.length >> 1] : 0;
  if (bestJump < Math.max(4, 3.0 * medOther)) {
    return { detected: false, seamX: -1, offsetY: 0, confidence: 0 };
  }

  const ox = opts.bounds ? opts.bounds.x0 : 0;
  return {
    detected: true,
    seamX: ox + (bestS + 1) * stripW * ds,
    offsetY: lags[bestS] * ds,
    confidence: Number(peaks[bestS].toFixed(3)),
  };
}

/**
 * DAMAGE-001 (rips/missing dark wedges) & DAMAGE-002 (clipped-white erased gaps).
 * Distinguishes real damage inside active staff bands from normal empty measures.
 */
export function detectPageDamage(gray, w, h, staves = null) {
  const activeStaves = staves || detectStavesFromGray(gray, w, h);
  if (activeStaves.length === 0) return [];

  // Estimate page paper white (p75)
  const hist = new Uint32Array(256);
  const step = Math.max(1, Math.floor(Math.min(w, h) / 200));
  let total = 0;
  for (let y = 0; y < h; y += step) {
    const off = y * w;
    for (let x = 0; x < w; x += step) { hist[gray[off + x]]++; total++; }
  }
  let acc = 0, bgLuma = 240;
  for (let v = 0; v < 256; v++) { acc += hist[v]; if (acc >= total * 0.75) { bgLuma = v; break; } }

  const regions = [];
  for (let si = 0; si < activeStaves.length; si++) {
    const st = activeStaves[si];
    const sp = st.sp;
    const y0 = Math.max(0, Math.floor(st.yLines[0]));
    const y1 = Math.min(h - 1, Math.ceil(st.yLines[4]));
    const bandH = Math.max(1, y1 - y0 + 1);
    const blkW = Math.max(8, Math.round(sp * 1.5));
    const nCols = Math.floor(w / blkW);

    const hasStaff = new Uint8Array(nCols);
    const meanL = new Float32Array(nCols);
    const darkFrac = new Float32Array(nCols);
    const tol = Math.max(2, Math.min(4, Math.floor(sp * 0.4)));
    for (let c = 0; c < nCols; c++) {
      const x0 = c * blkW;
      const x1 = Math.min(w, x0 + blkW);
      let lSum = 0, darkCnt = 0, cnt = 0;
      let lineHits = 0;
      for (let l = 0; l < 5; l++) {
        const ly = st.yLines[l];
        let hit = 0;
        for (let x = x0; x < x1; x++) {
          let found = false;
          for (let dy = -tol; dy <= tol; dy++) {
            const yy = ly + dy;
            if (yy >= 0 && yy < h && gray[yy * w + x] < 175) { found = true; break; }
          }
          if (found) hit++;
        }
        if (hit >= (x1 - x0) * 0.35) lineHits++;
      }
      hasStaff[c] = lineHits >= 3 ? 1 : 0;
      for (let y = y0; y <= y1; y++) {
        const off = y * w;
        for (let x = x0; x < x1; x++) {
          const v = gray[off + x];
          lSum += v;
          if (v < 110) darkCnt++;
          cnt++;
        }
      }
      meanL[c] = lSum / Math.max(1, cnt);
      darkFrac[c] = darkCnt / Math.max(1, cnt);
    }

    // Find interior runs where staff lines genuinely vanish (dark void wedge vs white-out gap)
    let c = 0;
    while (c < nCols) {
      const isDarkVoid = darkFrac[c] >= 0.55;
      const isMissing = !hasStaff[c];
      if (!isMissing && !isDarkVoid) { c++; continue; }
      const c0 = c;
      let lSum = 0, dSum = 0;
      while (c < nCols && ((!hasStaff[c]) || darkFrac[c] >= 0.55)) {
        lSum += meanL[c];
        dSum += darkFrac[c];
        c++;
      }
      const c1 = c;
      const runLen = Math.max(1, c1 - c0);
      const runW = runLen * blkW;
      const avgL = lSum / runLen;
      const avgD = dSum / runLen;
      const boundedLeft = c0 > 0 && hasStaff[c0 - 1] === 1;
      const boundedRight = c1 < nCols && hasStaff[c1] === 1;
      if (runW >= sp * 3 && (boundedLeft || boundedRight)) {
        if (avgD >= 0.55 && avgL < bgLuma - 100) {
          regions.push({ kind: 'tear_or_wedge', staffIdx: si, bbox: { x0: c0 * blkW, y0, x1: c1 * blkW, y1 }, confidence: 0.90 });
        } else if (boundedLeft && boundedRight && avgD < 0.015 && avgL >= bgLuma - 5 && bandH >= 4) {
          regions.push({ kind: 'erased_gap', staffIdx: si, bbox: { x0: c0 * blkW, y0, x1: c1 * blkW, y1 }, confidence: 0.85 });
        }
      }
    }
  }
  return regions;
}

// --- GEOM-004: Perspective trapezoid quad detection & bilinear rectification ---
export function detectPageQuadCorners(gray, w, h, opts = {}) {
  const thr = opts.paperThr || 140;
  const rows = [];
  const stepY = Math.max(2, Math.floor(h / 48));
  for (let y = stepY; y < h - stepY; y += stepY) {
    let lx = -1;
    let rx = -1;
    for (let x = 0; x < w; x++) {
      if (gray[y * w + x] >= thr) { lx = x; break; }
    }
    for (let x = w - 1; x >= 0; x--) {
      if (gray[y * w + x] >= thr) { rx = x; break; }
    }
    if (lx >= 0 && rx > lx + w * 0.35) rows.push({ y, lx, rx });
  }
  if (rows.length < 4) return { detected: false, quad: null };
  const top = rows[0];
  const bot = rows[rows.length - 1];
  const widthTop = top.rx - top.lx;
  const widthBot = bot.rx - bot.lx;
  const skew = Math.abs(widthTop - widthBot) / Math.max(1, Math.max(widthTop, widthBot));
  const tl = [top.lx, top.y];
  const tr = [top.rx, top.y];
  const br = [bot.rx, bot.y];
  const bl = [bot.lx, bot.y];
  return { detected: skew >= 0.04, skew: Number(skew.toFixed(4)), quad: { tl, tr, br, bl } };
}

export function rectifyPerspectiveQuadGray(gray, w, h, quad) {
  if (!quad) return gray;
  const { tl, tr, br, bl } = quad;
  const out = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) {
    const v = h > 1 ? y / (h - 1) : 0;
    const xL = tl[0] + (bl[0] - tl[0]) * v;
    const yL = tl[1] + (bl[1] - tl[1]) * v;
    const xR = tr[0] + (br[0] - tr[0]) * v;
    const yR = tr[1] + (br[1] - tr[1]) * v;
    for (let x = 0; x < w; x++) {
      const u = w > 1 ? x / (w - 1) : 0;
      const sx = xL + (xR - xL) * u;
      const sy = yL + (yR - yL) * u;
      const x0 = Math.max(0, Math.min(w - 2, Math.floor(sx)));
      const y0 = Math.max(0, Math.min(h - 2, Math.floor(sy)));
      const fx = Math.max(0, Math.min(1, sx - x0));
      const fy = Math.max(0, Math.min(1, sy - y0));
      const p00 = gray[y0 * w + x0];
      const p10 = gray[y0 * w + x0 + 1];
      const p01 = gray[(y0 + 1) * w + x0];
      const p11 = gray[(y0 + 1) * w + x0 + 1];
      out[y * w + x] = Math.round((p00 * (1 - fx) + p10 * fx) * (1 - fy) + (p01 * (1 - fx) + p11 * fx) * fy);
    }
  }
  return out;
}

// --- GEOM-005: Automatic curved-staff polyline tracker & vertical uncurl ---
export function rectifyStaffCurvatureGray(gray, w, h, opts = {}) {
  const numStrips = 8;
  const stripW = Math.floor(w / numStrips);
  const maxShift = Math.max(4, Math.min(opts.maxShift || 24, Math.floor(h * 0.08)));
  if (stripW < 16 || h < 64) return { gray, maxCurlPx: 0, corrected: false };

  const profs = [];
  for (let s = 0; s < numStrips; s++) {
    const x0 = s * stripW;
    const x1 = s === numStrips - 1 ? w : x0 + stripW;
    const prof = new Float32Array(h);
    for (let y = 0; y < h; y++) {
      let dark = 0;
      const rowOff = y * w;
      for (let x = x0; x < x1; x++) dark += 255 - gray[rowOff + x];
      prof[y] = dark / Math.max(1, x1 - x0);
    }
    profs.push(prof);
  }

  // Reference = average of middle 2 strips
  const ref = new Float32Array(h);
  const mA = profs[Math.floor(numStrips / 2) - 1];
  const mB = profs[Math.floor(numStrips / 2)];
  for (let y = 0; y < h; y++) ref[y] = 0.5 * (mA[y] + mB[y]);

  const shifts = new Float32Array(numStrips);
  const xs = new Float32Array(numStrips);
  let maxAbs = 0;
  for (let s = 0; s < numStrips; s++) {
    xs[s] = (s + 0.5) / numStrips;
    let bestDy = 0;
    let bestScore = -Infinity;
    for (let dy = -maxShift; dy <= maxShift; dy++) {
      let sc = 0;
      const y0 = Math.max(0, -dy);
      const y1 = Math.min(h, h - dy);
      for (let y = y0; y < y1; y++) sc += ref[y] * profs[s][y + dy];
      if (sc > bestScore) { bestScore = sc; bestDy = dy; }
    }
    shifts[s] = bestDy;
    if (Math.abs(bestDy) > maxAbs) maxAbs = Math.abs(bestDy);
  }

  if (maxAbs < 1.5) return { gray, maxCurlPx: maxAbs, corrected: false };

  const out = new Uint8Array(w * h);
  for (let x = 0; x < w; x++) {
    const u = w > 1 ? x / (w - 1) : 0;
    const pos = Math.max(0, Math.min(numStrips - 1, u * numStrips - 0.5));
    const s0 = Math.floor(pos);
    const s1 = Math.min(numStrips - 1, s0 + 1);
    const f = pos - s0;
    const dy = shifts[s0] * (1 - f) + shifts[s1] * f;
    for (let y = 0; y < h; y++) {
      const sy = y + dy;
      if (sy < 0 || sy >= h - 1) { out[y * w + x] = 255; continue; }
      const y0 = Math.floor(sy);
      const fy = sy - y0;
      out[y * w + x] = Math.round(gray[y0 * w + x] * (1 - fy) + gray[(y0 + 1) * w + x] * fy);
    }
  }
  return { gray: out, maxCurlPx: maxAbs, corrected: true, shifts: Array.from(shifts) };
}

// --- GEOM-006: Anisotropic X/Y aspect ratio estimation from notehead blobs vs sp ---
export function estimateAnisotropicStretch(gray, w, h, staves = []) {
  if (!staves || staves.length === 0) return { detected: false, scaleX: 1, ratio: 1.3, samples: 0 };
  const ratios = [];
  for (const st of staves) {
    const ys = st.yLines || st.lines;
    if (!ys || ys.length < 5) continue;
    const sp = Math.max(4, st.sp || (ys[4] - ys[0]) / 4);
    const y0 = Math.max(0, Math.floor(ys[0] - sp * 1.5));
    const y1 = Math.min(h - 1, Math.ceil(ys[4] + sp * 1.5));
    // Measure contiguous dark horizontal runs representing noteheads (exclude thin stems & long beams)
    for (let y = y0; y <= y1; y += Math.max(1, Math.floor(sp * 0.25))) {
      let run = 0;
      for (let x = 0; x <= w; x++) {
        const isDark = x < w && gray[y * w + x] < 130;
        if (isDark) run++;
        else if (run > 0) {
          if (run >= sp * 0.65 && run <= sp * 2.6) ratios.push(run / sp);
          run = 0;
        }
      }
    }
  }
  if (ratios.length < 3) return { detected: false, scaleX: 1, ratio: 1.3, samples: ratios.length };
  ratios.sort((a, b) => a - b);
  const med = ratios[Math.floor(ratios.length / 2)];
  const target = 1.30;
  const scaleX = Number((target / Math.max(0.5, med)).toFixed(3));
  return { detected: Math.abs(med - target) > 0.25, scaleX, ratio: Number(med.toFixed(3)), samples: ratios.length };
}

// --- GEOM-007: Suppress thin continuous vertical fold/crease seams without cutting staff lines ---
export function suppressFoldCreasesGray(gray, w, h) {
  const out = new Uint8Array(gray);
  let suppressedCols = 0;
  const bgEst = new Uint8Array(w);
  for (let x = 0; x < w; x++) {
    let sum = 0;
    const step = Math.max(1, Math.floor(h / 32));
    let cnt = 0;
    for (let y = 0; y < h; y += step) { sum += gray[y * w + x]; cnt++; }
    bgEst[x] = Math.round(sum / Math.max(1, cnt));
  }
  for (let x = 3; x < w - 3; x++) {
    const nb = 0.5 * (bgEst[x - 3] + bgEst[x + 3]);
    const dip = nb - bgEst[x];
    // Thin vertical crease: darker than neighbors across most of page height
    if (dip >= 18 && dip <= 120) {
      let consistentRows = 0;
      const step = Math.max(1, Math.floor(h / 32));
      let totalRows = 0;
      for (let y = 0; y < h; y += step) {
        totalRows++;
        const pNb = 0.5 * (gray[y * w + x - 3] + gray[y * w + x + 3]);
        if (pNb - gray[y * w + x] >= 12) consistentRows++;
      }
      if (consistentRows / Math.max(1, totalRows) >= 0.65) {
        suppressedCols++;
        for (let y = 0; y < h; y++) {
          const pNb = 0.5 * (gray[y * w + x - 3] + gray[y * w + x + 3]);
          // Preserve horizontal staff lines & dark ink running continuously through the neighbors
          if (pNb < 160) continue;
          out[y * w + x] = Math.round(pNb);
        }
      }
    }
  }
  return { gray: out, suppressedCols };
}

// --- DAMAGE-006: Compensate yellowed cellophane tape strips across notation ---
export function compensateYellowTapeRgba(rgba, w, h) {
  const out = new Uint8ClampedArray(rgba);
  let tapePixels = 0;
  for (let i = 0; i < w * h * 4; i += 4) {
    const r = out[i];
    const g = out[i + 1];
    const b = out[i + 2];
    const y = 0.299 * r + 0.587 * g + 0.114 * b;
    const c2 = 0.5 * (r + g) - b; // positive = warm yellow shift
    // Yellow tape cast on bright/mid paper (keep dark ink untouched)
    if (y > 120 && c2 > 18 && r > b + 20 && g > b + 12) {
      const target = Math.min(252, Math.round(y * 1.06 + 8));
      out[i] = target;
      out[i + 1] = target;
      out[i + 2] = target;
      tapePixels++;
    }
  }
  return { rgba: out, tapePixels, tapeFrac: Number((tapePixels / Math.max(1, w * h)).toFixed(4)) };
}

// --- DAMAGE-007: Suppress colored pen/pencil annotations while preserving black engraving ink ---
export function suppressColoredAnnotationsRgba(rgba, w, h, opts = {}) {
  const chromaThr = opts.chromaThr || 42;
  const minLuma = opts.minLuma || 75;
  const out = new Uint8ClampedArray(rgba);
  let suppressedPixels = 0;
  for (let i = 0; i < w * h * 4; i += 4) {
    const r = out[i];
    const g = out[i + 1];
    const b = out[i + 2];
    const y = 0.299 * r + 0.587 * g + 0.114 * b;
    const chroma = Math.abs(r - g) + Math.abs(0.5 * (r + g) - b);
    // Colored annotations (red/blue/green pencil or highlighter) above pure black engraving ink
    if (chroma >= chromaThr && y >= minLuma) {
      out[i] = 250;
      out[i + 1] = 250;
      out[i + 2] = 250;
      suppressedPixels++;
    }
  }
  return { rgba: out, suppressedPixels, suppressedFrac: Number((suppressedPixels / Math.max(1, w * h)).toFixed(4)) };
}

export function prepareScorePageGray(gray, w, h, opts = {}) {
  const bounds = detectActivePageBounds(gray, w, h);
  const flat = flattenIlluminationGray(gray, w, h, opts);
  const maxDeg = opts.maxDeskewDeg || 15.0;
  const angleRad = estimateDeskewAngleRad(flat, w, h, { maxDeg, bounds });
  const deskewDeg = (angleRad * 180) / Math.PI;
  const deskewSaturated = Math.abs(Math.abs(deskewDeg) - maxDeg) < 0.15;
  const clean = rotateGray(flat, w, h, angleRad);
  const gutter = opts.detectGutter === true ? detectPageGutter(clean, w, h, { bounds }) : null;
  const tearOffset = opts.detectTear === true ? detectTearOffset(clean, w, h, { bounds }) : null;
  return {
    gray: clean,
    deskewDeg,
    deskewSaturated,
    polarityInverted: 0,
    bounds,
    gutter,
    tearOffset,
  };
}

export function prepareScorePageRgba(rgba, w, h, opts = {}) {
  const res = flattenOpponentColorRgba(rgba, w, h, opts);
  const bounds = detectActivePageBounds(res.gray, w, h);
  const maxDeg = opts.maxDeskewDeg || 15.0;
  const angleRad = estimateDeskewAngleRad(res.gray, w, h, { maxDeg, bounds });
  const deskewDeg = (angleRad * 180) / Math.PI;
  const deskewSaturated = Math.abs(Math.abs(deskewDeg) - maxDeg) < 0.15;
  const clean = rotateGray(res.gray, w, h, angleRad);
  const gutter = opts.detectGutter === true ? detectPageGutter(clean, w, h, { bounds }) : null;
  const tearOffset = opts.detectTear === true ? detectTearOffset(clean, w, h, { bounds }) : null;
  return {
    gray: clean,
    deskewDeg,
    deskewSaturated,
    polarityInverted: res.isInverted ? 1 : 0,
    glareClippedFrac: res.glareClippedFrac,
    bounds,
    gutter,
    tearOffset,
  };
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

export function createWasmCropExtractor(wasmExports, basePtrOverride = 0) {
  if (!wasmExports || typeof wasmExports.omr_extract_crop_64x48x2_u8 !== 'function' || !wasmExports.memory) {
    return null;
  }
  const CROP_BYTES = L2_H * L2_W * 2;
  const defaultBase = wasmExports.__heap_base ? ((wasmExports.__heap_base.value >>> 0) + 15) & ~15 : 65536;
  const base = basePtrOverride > 0 ? ((basePtrOverride + 15) & ~15) : defaultBase;
  let lastGrayRef = null;
  let lastGrayLen = 0;
  let grayPtr = 0;
  let staffPtr = 0;
  let outPtr = 0;
  const ensureBufs = (grayLen, staffLen) => {
    const gPtr = base;
    const sPtr = (gPtr + grayLen + 15) & ~15;
    const oPtr = (sPtr + Math.max(32, staffLen * 4) + 15) & ~15;
    const needed = oPtr + CROP_BYTES;
    if (needed > wasmExports.memory.buffer.byteLength) {
      wasmExports.memory.grow(Math.ceil((needed - wasmExports.memory.buffer.byteLength) / 65536));
    }
    grayPtr = gPtr; staffPtr = sPtr; outPtr = oPtr;
  };
  return function extractCropWasm(gray, w, h, cx, cy, staffYLines, sp, levels = null) {
    const syl = staffYLines || [];
    ensureBufs(gray.length, syl.length);
    if (gray !== lastGrayRef || gray.length !== lastGrayLen) {
      new Uint8Array(wasmExports.memory.buffer).set(gray, grayPtr);
      lastGrayRef = gray; lastGrayLen = gray.length;
    }
    const f32 = new Float32Array(wasmExports.memory.buffer, staffPtr, syl.length);
    for (let i = 0; i < syl.length; i++) f32[i] = syl[i];
    const pw = levels ? levels.paperWhite : 255.0;
    const spn = levels ? levels.span : 0.0;
    const rc = wasmExports.omr_extract_crop_64x48x2_u8(h, w, grayPtr, cx, cy, staffPtr, syl.length, sp, pw, spn, outPtr);
    if (rc !== 0) throw new Error(`omr_extract_crop_64x48x2_u8 failed rc=${rc}`);
    return new Uint8Array(wasmExports.memory.buffer.slice(outPtr, outPtr + CROP_BYTES));
  };
}

export function createWasmStage0Bridge(wasmExports, basePtrOverride = 0) {
  if (!wasmExports || !wasmExports.memory) return null;
  const defaultBase = wasmExports.__heap_base ? ((wasmExports.__heap_base.value >>> 0) + 15) & ~15 : 65536;
  const base = basePtrOverride > 0 ? ((basePtrOverride + 15) & ~15) : defaultBase;
  const growTo = (end) => {
    if (end > wasmExports.memory.buffer.byteLength) {
      wasmExports.memory.grow(Math.ceil((end - wasmExports.memory.buffer.byteLength) / 65536));
    }
  };
  const allocSeq = (cursor, bytes, align = 16) => {
    const p = (cursor + (align - 1)) & ~(align - 1);
    growTo(p + bytes);
    return [p, p + bytes];
  };
  return {
    detectPolarityInverted(gray, w, h) {
      const [gp] = allocSeq(base, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      return wasmExports.omr_stage0_detect_polarity_inverted_u8(h, w, gp);
    },
    detectActivePageBounds(gray, w, h, thr = 140) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, 16);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_detect_active_page_bounds_u8(h, w, gp, thr, op);
      if (rc !== 0) throw new Error(`detect_active_page_bounds failed rc=${rc}`);
      const a = new Int32Array(wasmExports.memory.buffer, op, 4);
      return { x: a[0], y: a[1], w: a[2], h: a[3] };
    },
    suppressFoldCreases(gray, w, h) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const cols = wasmExports.omr_stage0_suppress_fold_creases_u8(h, w, gp, op);
      if (cols < 0) throw new Error(`suppress_fold_creases failed rc=${cols}`);
      return { gray: new Uint8Array(wasmExports.memory.buffer.slice(op, op + gray.length)), suppressedCols: cols };
    },
    flattenIllumination(gray, w, h, radius = 16) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_flatten_illumination_u8(h, w, gp, radius, op);
      if (rc !== 0) throw new Error(`flatten_illumination failed rc=${rc}`);
      return new Uint8Array(wasmExports.memory.buffer.slice(op, op + gray.length));
    },
    flattenOpponentColorRgba(rgba, w, h) {
      const [rp, c1] = allocSeq(base, rgba.length);
      const [op] = allocSeq(c1, w * h);
      new Uint8Array(wasmExports.memory.buffer).set(rgba, rp);
      const inverted = wasmExports.omr_stage0_flatten_opponent_color_rgba_u8(h, w, rp, op);
      if (inverted < 0) throw new Error(`flatten_opponent_color failed rc=${inverted}`);
      return { gray: new Uint8Array(wasmExports.memory.buffer.slice(op, op + w * h)), inverted };
    },
    compensateYellowTapeRgba(rgba, w, h) {
      const [rp, c1] = allocSeq(base, rgba.length);
      const [op] = allocSeq(c1, rgba.length);
      new Uint8Array(wasmExports.memory.buffer).set(rgba, rp);
      const tapePixels = wasmExports.omr_stage0_compensate_yellow_tape_rgba_u8(h, w, rp, op);
      if (tapePixels < 0) throw new Error(`compensate_yellow_tape failed rc=${tapePixels}`);
      return { rgba: new Uint8ClampedArray(wasmExports.memory.buffer.slice(op, op + rgba.length)), tapePixels };
    },
    suppressColoredAnnotationsRgba(rgba, w, h, chromaThr = 42, minLuma = 75) {
      const [rp, c1] = allocSeq(base, rgba.length);
      const [op] = allocSeq(c1, rgba.length);
      new Uint8Array(wasmExports.memory.buffer).set(rgba, rp);
      const suppressedPixels = wasmExports.omr_stage0_suppress_colored_annotations_rgba_u8(h, w, rp, chromaThr, minLuma, op);
      if (suppressedPixels < 0) throw new Error(`suppress_colored_annotations failed rc=${suppressedPixels}`);
      return { rgba: new Uint8ClampedArray(wasmExports.memory.buffer.slice(op, op + rgba.length)), suppressedPixels };
    },
    rotateGray(gray, w, h, angleRad) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_rotate_gray_bilinear_u8(h, w, gp, Math.cos(angleRad), Math.sin(angleRad), op);
      if (rc !== 0) throw new Error(`rotate_gray failed rc=${rc}`);
      return new Uint8Array(wasmExports.memory.buffer.slice(op, op + gray.length));
    },
    detectPageQuadCorners(gray, w, h, thr = 140) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [qp] = allocSeq(c1, 32);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_detect_page_quad_corners_u8(h, w, gp, thr, qp);
      if (rc < 0) throw new Error(`detect_page_quad_corners failed rc=${rc}`);
      const q = new Float32Array(wasmExports.memory.buffer.slice(qp, qp + 32));
      return { detected: rc === 1, quad: q };
    },
    rectifyPerspectiveQuad(gray, w, h, quad8) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [qp, c2] = allocSeq(c1, 32);
      const [op] = allocSeq(c2, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      new Float32Array(wasmExports.memory.buffer, qp, 8).set(quad8);
      const rc = wasmExports.omr_stage0_rectify_perspective_quad_u8(h, w, gp, qp, op);
      if (rc !== 0) throw new Error(`rectify_perspective_quad failed rc=${rc}`);
      return new Uint8Array(wasmExports.memory.buffer.slice(op, op + gray.length));
    },
    detectPageGutter(gray, w, h) {
      const [gp] = allocSeq(base, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      return wasmExports.omr_stage0_detect_page_gutter_u8(h, w, gp);
    },
    detectTearOffset(gray, w, h, maxShift = 24) {
      const [gp] = allocSeq(base, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      return wasmExports.omr_stage0_detect_tear_offset_u8(h, w, gp, maxShift);
    },
    detectPageDamageStrips(gray, w, h, y0, y1) {
      const [gp] = allocSeq(base, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      return wasmExports.omr_stage0_detect_page_damage_strips_u8(h, w, gp, y0, y1);
    },
    estimateAnisotropicStretch(gray, w, h, y0, y4, sp) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, 8);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_estimate_anisotropic_stretch_f32(h, w, gp, y0, y4, sp, op);
      if (rc < 0) throw new Error(`estimate_anisotropic_stretch failed rc=${rc}`);
      const a = new Float32Array(wasmExports.memory.buffer, op, 2);
      return { detected: rc === 1, scaleX: a[0], ratio: a[1] };
    },
    detectStaves(gray, w, h, maxStaves = 16) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, maxStaves * 6 * 4);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const n = wasmExports.omr_stage0_detect_staves_from_gray_u8(h, w, gp, maxStaves, op);
      if (n < 0) throw new Error(`detect_staves failed rc=${n}`);
      const raw = new Float32Array(wasmExports.memory.buffer, op, n * 6);
      const staves = [];
      for (let i = 0; i < n; i++) {
        const b = i * 6;
        staves.push({ yLines: [raw[b], raw[b+1], raw[b+2], raw[b+3], raw[b+4]], sp: raw[b+5] });
      }
      return staves;
    },
    inferHeaderSig(classIds, confs) {
      const n = classIds.length;
      const [cp, c1] = allocSeq(base, n);
      const [fp, c2] = allocSeq(c1, n * 4);
      const [op] = allocSeq(c2, 12);
      new Uint8Array(wasmExports.memory.buffer).set(classIds, cp);
      new Float32Array(wasmExports.memory.buffer, fp, n).set(confs);
      const rc = wasmExports.omr_infer_header_sig(n, cp, fp, op);
      if (rc !== 0) throw new Error(`infer_header_sig failed rc=${rc}`);
      const a = new Int32Array(wasmExports.memory.buffer, op, 3);
      return { timeNum: a[0], timeDen: a[1], keyFifths: a[2] };
    },
    computePageLevels(gray) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, 12);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_compute_page_levels_u8(gray.length, gp, op);
      if (rc !== 0) throw new Error(`compute_page_levels failed rc=${rc}`);
      const a = new Float32Array(wasmExports.memory.buffer, op, 3);
      return { paperWhite: a[0], inkBlack: a[1], span: a[2] };
    },
    buildL0GridMask(gridH, gridW, vbW, vbH, boxesXywh, labels) {
      const total = gridH * gridW;
      const nb = labels.length;
      const [bp, c1] = allocSeq(base, boxesXywh.length * 4);
      const [lp, c2] = allocSeq(c1, nb);
      const [op] = allocSeq(c2, total);
      new Float32Array(wasmExports.memory.buffer, bp, boxesXywh.length).set(boxesXywh);
      new Uint8Array(wasmExports.memory.buffer).set(labels, lp);
      const rc = wasmExports.omr_build_l0_grid_mask_u8(gridH, gridW, vbW, vbH, nb, bp, lp, op);
      if (rc !== 0) throw new Error(`build_l0_grid_mask failed rc=${rc}`);
      return new Uint8Array(wasmExports.memory.buffer.slice(op, op + total));
    },
    letterboxResize(src, srcW, srcH, dstSize = 64, padVal = 255, margin = 4) {
      const [sp, c1] = allocSeq(base, src.length);
      const [op] = allocSeq(c1, dstSize * dstSize);
      new Uint8Array(wasmExports.memory.buffer).set(src, sp);
      const rc = wasmExports.omr_letterbox_resize_u8(srcH, srcW, sp, dstSize, padVal, margin, op);
      if (rc !== 0) throw new Error(`letterbox_resize failed rc=${rc}`);
      return new Uint8Array(wasmExports.memory.buffer.slice(op, op + dstSize * dstSize));
    },
    rectifyStaffCurvature(gray, w, h, yCenter, bandHalfH) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_stage0_rectify_staff_curvature_u8(h, w, gp, yCenter, bandHalfH, op);
      if (rc < 0) throw new Error(`rectify_staff_curvature failed rc=${rc}`);
      return { rectified: rc === 1, gray: new Uint8Array(wasmExports.memory.buffer.slice(op, op + gray.length)) };
    },
    encodeScoreTextTokens(text, maxTokens = 16) {
      const utf8 = new TextEncoder().encode(String(text || ''));
      const [tp, c1] = allocSeq(base, utf8.length);
      const [op] = allocSeq(c1, maxTokens * 2);
      new Uint8Array(wasmExports.memory.buffer).set(utf8, tp);
      const n = wasmExports.omr_encode_score_text_tokens(utf8.length, tp, maxTokens, op);
      if (n < 0) throw new Error(`encode_score_text_tokens failed rc=${n}`);
      return {
        length: n,
        ids: new Uint16Array(wasmExports.memory.buffer.slice(op, op + maxTokens * 2)),
      };
    },
    estimateSkewDeg(gray, w, h, maxAbsDeg = 12.0, stepDeg = 0.5) {
      const [gp] = allocSeq(base, gray.length);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      return wasmExports.omr_stage0_estimate_skew_deg(h, w, gp, maxAbsDeg, stepDeg);
    },
    extractL1TileFromBox(gray, w, h, x0, y0, x1, y1, dstSize = 64, padVal = 255, margin = 4) {
      const [gp, c1] = allocSeq(base, gray.length);
      const [op] = allocSeq(c1, dstSize * dstSize);
      new Uint8Array(wasmExports.memory.buffer).set(gray, gp);
      const rc = wasmExports.omr_extract_l1_tile_from_box_u8(h, w, gp, x0, y0, x1, y1, dstSize, padVal, margin, op);
      if (rc !== 0) throw new Error(`extract_l1_tile_from_box failed rc=${rc}`);
      return new Uint8Array(wasmExports.memory.buffer.slice(op, op + dstSize * dstSize));
    },
  };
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
      crop[(ry * L2_W + rx) * 2] = clampByte(inkVal);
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

/**
 * SEG-005: detect inter-staff lyric band in lower fringe below a staff
 * without dropping localized dynamics (mf/p) or low ledger-line notes.
 */
function findLyricCutBottom(gray, w, h, staff, yBot, levels) {
  const sp = staff.sp;
  const invSpan = 1.0 / levels.span;
  const fringeTop = Math.min(yBot, Math.ceil(staff.yLines[4] + 1.2 * sp));
  if (yBot - fringeTop < Math.max(6, Math.round(sp * 0.9))) return yBot;

  // Row ink density & horizontal transition rate in lower fringe
  let inGap = false;
  let gapRows = 0;
  const minGap = Math.max(2, Math.round(0.25 * sp));
  const minTransitions = Math.max(14, Math.round(w / (sp * 3.0)));

  for (let y = fringeTop; y <= yBot; y++) {
    const off = y * w;
    let dark = 0;
    let trans = 0;
    let prevOn = false;
    for (let x = Math.floor(w * 0.04); x < Math.ceil(w * 0.96); x++) {
      const on = (levels.paperWhite - gray[off + x]) * invSpan > 0.45;
      if (on) dark++;
      if (on !== prevOn) { if (on) trans++; prevOn = on; }
    }
    const dens = dark / Math.max(1, w * 0.92);
    if (dens < 0.025) {
      gapRows++;
      if (gapRows >= minGap) inGap = true;
    } else {
      if (inGap && trans >= minTransitions) {
        return Math.max(fringeTop, y - 1);
      }
      gapRows = 0;
    }
  }
  return yBot;
}

/**
 * SEG-003/004/005: extract 64x48x2 symbol windows from one staff.
 * - Adaptive inter-staff band preserves up to 3 ledger lines above/below (SEG-004).
 * - Lower-fringe lyric band exclusion preserves dynamics (mf/p) & ledger notes (SEG-005).
 * - Wide spans (> 2.4*sp, including > 8*sp) are split via valleys, stem clusters,
 *   and notehead-stride fallback with chord veto & wide-glyph exemptions (SEG-003).
 *   Zero silent drops of valid musical phrases!
 */
export function extractStaffSymbolWindows(gray, w, h, staff, opts = {}) {
  const sp = staff.sp;
  const maxSyms = opts.maxSymbolsPerStaff || 96;
  const prevStaff = opts.prevStaff || null;
  const nextStaff = opts.nextStaff || null;

  // SEG-004: adaptive inter-staff vertical bounds preserving up to 3 ledger lines
  const maxAbove = prevStaff
    ? Math.min(3.8 * sp, Math.floor(0.55 * Math.max(0, staff.yLines[0] - prevStaff.yLines[4])))
    : 3.8 * sp;
  const maxBelow = nextStaff
    ? Math.min(3.8 * sp, Math.floor(0.55 * Math.max(0, nextStaff.yLines[0] - staff.yLines[4])))
    : 3.8 * sp;
  const yTop = Math.max(0, Math.floor(staff.yLines[0] - Math.max(2.2 * sp, maxAbove)));
  const rawYBot = Math.min(h - 1, Math.ceil(staff.yLines[4] + Math.max(2.2 * sp, maxBelow)));

  const levels = estimateBandLevels(gray, w, h, yTop, rawYBot);
  const invSpan = 1.0 / levels.span;

  // SEG-005: exclude wide inter-staff lyric strips while keeping dynamics & low notes
  const yBot = opts.excludeLyrics === false ? rawYBot : findLyricCutBottom(gray, w, h, staff, rawYBot, levels);

  const bandH = yBot - yTop + 1;
  const linePad = opts.deskewSaturated ? 2 : 1;
  const lineMask = new Uint8Array(bandH);
  for (const ly of staff.yLines) {
    for (let dy = -linePad; dy <= linePad; dy++) {
      const idx = Math.round(ly + dy) - yTop;
      if (idx >= 0 && idx < bandH) lineMask[idx] = 1;
    }
  }

  // Raw ink energy (ignoring full-width staff lines only; ledger lines stay in crop ch0!)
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
  const xMin = Math.floor(w * 0.02);
  const xMax = Math.ceil(w * 0.98);
  const rawSpans = [];
  let x = xMin;
  while (x < xMax) {
    if (colInk[x] < thr) { x++; continue; }
    const sx0 = x;
    while (x < xMax && colInk[x] >= thr * 0.6) x++;
    const sx1 = x;
    if (sx1 - sx0 >= Math.max(2, Math.floor(sp * 0.25))) {
      rawSpans.push([sx0, sx1]);
    }
  }

  // Compute stem-score (longest contiguous vertical run bridging lineMask) inside a span
  const minCoreRun = Math.max(2, Math.round(0.28 * sp));
  function computeSpanProfiles(sx0, sx1) {
    const sw = sx1 - sx0;
    const core = new Float32Array(sw);
    const stemScore = new Float32Array(sw);
    for (let i = 0; i < sw; i++) {
      const xx = sx0 + i;
      let cur = 0;
      let best = 0;
      let bodySum = 0;
      // Vertical run lengths ignoring thin horizontal slurs/beams/ledger fragments
      let rStart = -1;
      for (let yi = 0; yi < bandH; yi++) {
        const y = yTop + yi;
        const isLine = lineMask[yi] === 1;
        const ink = (levels.paperWhite - gray[y * w + xx]) * invSpan;
        const on = ink > 0.45;
        if (on || (isLine && cur > 0)) {
          if (rStart < 0) rStart = yi;
          cur++;
          if (cur > best) best = cur;
        } else {
          if (cur >= minCoreRun) {
            for (let k = rStart; k < yi; k++) {
              if (!lineMask[k]) bodySum += Math.max(0, (levels.paperWhite - gray[(yTop + k) * w + xx]) * invSpan);
            }
          }
          cur = 0;
          rStart = -1;
        }
      }
      if (cur >= minCoreRun && rStart >= 0) {
        for (let k = rStart; k < bandH; k++) {
          if (!lineMask[k]) bodySum += Math.max(0, (levels.paperWhite - gray[(yTop + k) * w + xx]) * invSpan);
        }
      }
      core[i] = bodySum;
      stemScore[i] = best;
    }

    // Smooth core slightly so noteheads form single clean peaks
    const r = Math.max(1, Math.round(0.18 * sp));
    const smooth = new Float32Array(sw);
    for (let i = 0; i < sw; i++) {
      let s = 0, c = 0;
      for (let j = Math.max(0, i - r); j <= Math.min(sw - 1, i + r); j++) {
        const wt = r + 1 - Math.abs(j - i);
        s += core[j] * wt;
        c += wt;
      }
      smooth[i] = s / Math.max(1, c);
    }

    // Cluster stem columns (height >= 1.8*sp)
    const stems = [];
    let i = 0;
    while (i < sw) {
      if (stemScore[i] < 1.8 * sp) { i++; continue; }
      const s0 = i;
      let peakH = 0;
      while (i < sw && stemScore[i] >= 1.6 * sp) {
        if (stemScore[i] > peakH) peakH = stemScore[i];
        i++;
      }
      const thick = i - s0;
      if (thick <= Math.max(4, Math.ceil(0.45 * sp))) {
        stems.push({ x: sx0 + 0.5 * (s0 + i), relX: 0.5 * (s0 + i), h: peakH, thick });
      }
    }
    return { core, smooth, stems };
  }

  function emitWindow(sx0, sx1, splitMethod, parentSpanWidth) {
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
    if (mass < 1) return null;
    const cx = 0.5 * (sx0 + sx1);
    const cy = ySum / mass;
    const crop = (opts.wasmCropFn || extractCrop64x48x2)(gray, w, h, cx, cy, staff.yLines, sp, levels);
    return { cx, cy, x0: sx0, x1: sx1, splitMethod, parentSpanWidth, crop };
  }

  function splitWideSpan(sx0, sx1) {
    const sw = sx1 - sx0;
    if (sw <= 2.4 * sp) return [{ x0: sx0, x1: sx1, splitMethod: 'none' }];

    const { smooth, stems } = computeSpanProfiles(sx0, sx1);
    let maxSmooth = 0;
    for (let i = 0; i < sw; i++) if (smooth[i] > maxSmooth) maxSmooth = smooth[i];

    // Wide-glyph exemption: clefs, time signatures, wide multi-measure rests
    let maxStem = 0;
    for (let i = 0; i < stems.length; i++) if (stems[i].h > maxStem) maxStem = stems[i].h;
    const minPeakSep = Math.max(4, Math.round(1.05 * sp));
    const peaks = [];
    for (let i = 1; i < sw - 1; i++) {
      if (smooth[i] >= smooth[i - 1] && smooth[i] >= smooth[i + 1] && smooth[i] >= Math.max(thr * 0.65, 0.28 * maxSmooth)) {
        if (peaks.length === 0 || i - peaks[peaks.length - 1] >= minPeakSep) {
          peaks.push(i);
        } else if (smooth[i] > smooth[peaks[peaks.length - 1]]) {
          peaks[peaks.length - 1] = i;
        }
      }
    }

    if (sw <= 3.6 * sp && stems.length <= 1 && peaks.length <= 1) {
      return [{ x0: sx0, x1: sx1, splitMethod: 'none' }];
    }
    if (sw <= 4.0 * sp && stems.length === 0 && maxSmooth < thr * 1.4) {
      return [{ x0: sx0, x1: sx1, splitMethod: 'none' }];
    }

    // Priority 1: valley cuts between core peaks (with SEG-004 shared-stem chord veto)
    const cuts = [];
    for (let p = 0; p + 1 < peaks.length; p++) {
      const pL = peaks[p];
      const pR = peaks[p + 1];
      let vIdx = pL + 1;
      let vMin = smooth[vIdx];
      for (let k = pL + 2; k < pR; k++) {
        if (smooth[k] < vMin) { vMin = smooth[k]; vIdx = k; }
      }
      const deepEnough = vMin <= 0.55 * Math.min(smooth[pL], smooth[pR]) || vMin <= thr * 0.85;
      if (!deepEnough) continue;

      // SEG-004 chord veto: do not split staggered noteheads sharing one vertical stem
      const chordVeto = (pR - pL) < 1.35 * sp && stems.some((st) => Math.abs(st.relX - vIdx) <= 0.65 * sp || (pL < st.relX && pR > st.relX && (pR - pL) < 1.6 * sp));
      if (chordVeto) continue;

      cuts.push({ pos: vIdx, method: 'valley' });
    }

    // Priority 2: vertical stem anchoring for beamed/slurred runs where valleys stayed filled
    if (cuts.length === 0 && stems.length >= 2) {
      for (let k = 0; k + 1 < stems.length; k++) {
        const sL = stems[k].relX;
        const sR = stems[k + 1].relX;
        if (sR - sL < 1.15 * sp) continue;
        const lo = Math.max(1, Math.round(sL + 0.35 * sp));
        const hi = Math.min(sw - 2, Math.round(sR - 0.35 * sp));
        if (hi <= lo) continue;
        let vIdx = lo;
        let vMin = smooth[lo];
        for (let i = lo + 1; i <= hi; i++) {
          if (smooth[i] < vMin) { vMin = smooth[i]; vIdx = i; }
        }
        cuts.push({ pos: vIdx, method: 'stem' });
      }
    }

    // Priority 3: notehead-width stride fallback (NEVER silently drop width > 8*sp!)
    if (cuts.length === 0 && sw > 4.0 * sp) {
      const k = Math.max(2, Math.round(sw / (2.0 * sp)));
      for (let j = 1; j < k; j++) {
        const target = Math.round((j * sw) / k);
        const rad = Math.max(2, Math.round(0.35 * sp));
        let vIdx = target;
        let vMin = smooth[Math.min(sw - 1, Math.max(0, target))];
        for (let i = Math.max(1, target - rad); i <= Math.min(sw - 2, target + rad); i++) {
          if (smooth[i] < vMin) { vMin = smooth[i]; vIdx = i; }
        }
        cuts.push({ pos: vIdx, method: 'stride' });
      }
    }

    if (cuts.length === 0) return [{ x0: sx0, x1: sx1, splitMethod: 'none' }];

    cuts.sort((a, b) => a.pos - b.pos);
    const out = [];
    let prev = 0;
    for (const c of cuts) {
      if (c.pos - prev >= Math.max(2, Math.floor(sp * 0.25))) {
        out.push({ x0: sx0 + prev, x1: sx0 + c.pos, splitMethod: c.method });
        prev = c.pos;
      }
    }
    if (sw - prev >= Math.max(2, Math.floor(sp * 0.25))) {
      out.push({ x0: sx0 + prev, x1: sx1, splitMethod: cuts[cuts.length - 1].method });
    }
    return out;
  }

  const windows = [];
  for (const [sx0, sx1] of rawSpans) {
    if (windows.length >= maxSyms) break;
    const subs = splitWideSpan(sx0, sx1);
    const parentW = sx1 - sx0;
    for (const sub of subs) {
      if (windows.length >= maxSyms) break;
      const win = emitWindow(sub.x0, sub.x1, sub.splitMethod, parentW);
      if (win) windows.push(win);
    }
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

const VALID_TIME_DENS = new Set([2, 4, 8, 16]);
const SHARP_MAJOR_KEYS = ['C', 'G', 'D', 'A', 'E', 'B', 'F#', 'C#'];
const FLAT_MAJOR_KEYS = ['C', 'F', 'Bb', 'Eb', 'Ab', 'Db', 'Gb', 'Cb'];

function parseDigitClass(className) {
  if (!className || !className.startsWith('digit_')) return null;
  const n = parseInt(className.slice(6), 10);
  return Number.isFinite(n) && n >= 1 && n <= 16 ? n : null;
}

function isNoteOrRestClass(cls) {
  return cls === 'nh_solid' || cls === 'nh_half' || cls === 'nh_whole' || cls === 'nh_breve'
    || cls === 'rest_1_2' || cls === 'rest_4' || cls === 'rest_8' || cls === 'rest_16_plus';
}

export function inferScoreHeaderFromDetections(stavesWithDetections, opts = {}) {
  const minConf = opts.minConf || 0.20;
  const pairMeterVotes = new Map();
  const numVotes = new Map();
  const denVotes = new Map();
  const staffKeyVotes = [];
  const keySigIndicesByStaff = stavesWithDetections.map(() => new Set());
  let timeEvidenceCount = 0;
  let totalStavesWithHeader = 0;

  const addVote = (map, key, weight) => {
    map.set(key, (map.get(key) || 0) + weight);
  };

  for (let si = 0; si < stavesWithDetections.length; si++) {
    const { staff, detections } = stavesWithDetections[si];
    if (!detections || detections.length === 0) continue;
    const ys = staff.yLines || staff.lines;
    const sp = Math.max(4, staff.sp || (ys ? (ys[4] - ys[0]) / 4 : 12));
    const yMid = ys ? (ys[0] + ys[4]) * 0.5 : 0;
    let firstX = Infinity;
    let lastX = -Infinity;
    for (const d of detections) {
      if (d.cx < firstX) firstX = d.cx;
      if (d.cx > lastX) lastX = d.cx;
    }
    const headerMaxX = firstX + Math.max(12 * sp, (lastX - firstX) * 0.25);

    // 1. Collect opening-region time-sig candidates
    let seenNotes = 0;
    const digits = [];
    for (let di = 0; di < detections.length; di++) {
      const d = detections[di];
      if ((d.confidence ?? 1) < minConf) continue;
      if (d.cx > headerMaxX && seenNotes >= 3) break;
      const cls = d.className;
      if (cls === 'time_C') {
        addVote(pairMeterVotes, '4/4', 1.5 * (d.confidence ?? 1));
        timeEvidenceCount++;
      } else if (cls === 'time_cut') {
        addVote(pairMeterVotes, '2/2', 1.5 * (d.confidence ?? 1));
        timeEvidenceCount++;
      } else {
        const dv = parseDigitClass(cls);
        if (dv !== null) {
          digits.push({ di, val: dv, cx: d.cx, cy: d.cy, conf: d.confidence ?? 1 });
        }
      }
      if (isNoteOrRestClass(cls)) seenNotes++;
    }

    // Pair vertically stacked digits into num/den
    const paired = new Set();
    for (let i = 0; i < digits.length; i++) {
      if (paired.has(i)) continue;
      let bestJ = -1;
      let bestDx = 2.2 * sp;
      for (let j = i + 1; j < digits.length; j++) {
        if (paired.has(j)) continue;
        const dx = Math.abs(digits[i].cx - digits[j].cx);
        if (dx <= bestDx && Math.abs(digits[i].cy - digits[j].cy) >= 0.4 * sp) {
          bestDx = dx;
          bestJ = j;
        }
      }
      if (bestJ >= 0) {
        const top = digits[i].cy < digits[bestJ].cy ? digits[i] : digits[bestJ];
        const bot = digits[i].cy < digits[bestJ].cy ? digits[bestJ] : digits[i];
        if (VALID_TIME_DENS.has(bot.val) && top.val >= 1 && top.val <= 16) {
          addVote(pairMeterVotes, `${top.val}/${bot.val}`, 1.5 * (top.conf + bot.conf));
          timeEvidenceCount++;
          paired.add(i);
          paired.add(bestJ);
        }
      }
    }
    // Unpaired digits vote by vertical position relative to staff midline
    for (let i = 0; i < digits.length; i++) {
      if (paired.has(i)) continue;
      const g = digits[i];
      if (g.cy > yMid + 0.15 * sp && VALID_TIME_DENS.has(g.val)) {
        addVote(denVotes, g.val, g.conf);
        timeEvidenceCount++;
      } else {
        addVote(numVotes, g.val, g.conf);
        timeEvidenceCount++;
      }
    }

    // 2. Collect leading key-signature accidentals before the first note/rest
    let sharpCount = 0;
    let flatCount = 0;
    let sharpWeight = 0;
    let flatWeight = 0;
    const accIndices = [];
    for (let di = 0; di < detections.length; di++) {
      const d = detections[di];
      if ((d.confidence ?? 1) < minConf) continue;
      const cls = d.className;
      if (isNoteOrRestClass(cls)) break;
      if (d.cx > headerMaxX) break;
      if (cls === 'acc_#') {
        sharpCount++;
        sharpWeight += d.confidence ?? 1;
        accIndices.push(di);
      } else if (cls === 'acc_b') {
        flatCount++;
        flatWeight += d.confidence ?? 1;
        accIndices.push(di);
      }
    }
    if (sharpCount > 0 || flatCount > 0) {
      totalStavesWithHeader++;
      const kind = sharpWeight >= flatWeight ? 'sharp' : 'flat';
      const count = Math.min(7, kind === 'sharp' ? sharpCount : flatCount);
      const weight = kind === 'sharp' ? sharpWeight : flatWeight;
      staffKeyVotes.push({ si, kind, count, weight, accIndices });
    }
  }

  // Resolve time signature
  let timeNum = 4;
  let timeDen = 4;
  let timeSource = 'default';
  if (pairMeterVotes.size > 0) {
    let bestKey = '4/4';
    let bestW = -1;
    for (const [k, w] of pairMeterVotes.entries()) {
      if (w > bestW) { bestW = w; bestKey = k; }
    }
    const [nStr, dStr] = bestKey.split('/');
    timeNum = parseInt(nStr, 10);
    timeDen = parseInt(dStr, 10);
    timeSource = 'inferred';
  } else if (numVotes.size > 0 || denVotes.size > 0) {
    if (numVotes.size > 0) {
      let bestN = 4;
      let bestW = -1;
      for (const [n, w] of numVotes.entries()) {
        if (w > bestW) { bestW = w; bestN = n; }
      }
      timeNum = bestN;
    }
    if (denVotes.size > 0) {
      let bestD = 4;
      let bestW = -1;
      for (const [d, w] of denVotes.entries()) {
        if (w > bestW) { bestW = w; bestD = d; }
      }
      timeDen = bestD;
    }
    timeSource = 'inferred';
  }

  // Resolve key signature (require consensus across staves when many staves exist)
  let keySig = 'C';
  let keySource = 'default';
  if (staffKeyVotes.length > 0) {
    const minAgree = stavesWithDetections.length <= 2 ? 1 : Math.max(2, Math.ceil(stavesWithDetections.length * 0.25));
    if (staffKeyVotes.length >= minAgree) {
      let sW = 0;
      let fW = 0;
      for (const v of staffKeyVotes) {
        if (v.kind === 'sharp') sW += v.weight;
        else fW += v.weight;
      }
      const winKind = sW >= fW ? 'sharp' : 'flat';
      const matching = staffKeyVotes.filter((v) => v.kind === winKind);
      const counts = matching.map((v) => v.count).sort((a, b) => a - b);
      const medCount = Math.min(7, counts[Math.floor((counts.length - 1) / 2)]);
      keySig = winKind === 'sharp' ? SHARP_MAJOR_KEYS[medCount] : FLAT_MAJOR_KEYS[medCount];
      keySource = 'inferred';
      for (const v of matching) {
        for (const di of v.accIndices) keySigIndicesByStaff[v.si].add(di);
      }
    }
  }

  const beatsPerBar = timeNum * (4 / timeDen);
  return {
    timeSig: `${timeNum}/${timeDen}`,
    timeNum,
    timeDen,
    beatsPerBar,
    timeSource,
    timeEvidenceCount,
    keySig,
    keySource,
    keyStaffVotes: totalStavesWithHeader,
    keySigIndicesByStaff,
  };
}

export function symbolsToUrtextDsl(stavesWithDetections, opts = {}) {
  const minConf = opts.minConf || 0.20;
  const inferred = inferScoreHeaderFromDetections(stavesWithDetections, { minConf });
  const timeSig = opts.timeSig || inferred.timeSig;
  const [parsedNum, parsedDen] = String(timeSig).split('/').map((s) => parseInt(s, 10));
  const beatsPerBar = opts.beatsPerBar
    || (Number.isFinite(parsedNum) && Number.isFinite(parsedDen) && parsedDen > 0 ? parsedNum * (4 / parsedDen) : inferred.beatsPerBar);
  const keySig = opts.keySig || inferred.keySig;
  const title = String(opts.title || 'OMR Imported Score').replace(/[\r\n]+/g, ' ').trim();
  const maxVoices = 4; // Urtext Studio parser supports V1..V4
  const voiceTokens = [[], [], [], []];
  const voiceClefs = ['treble', 'treble', 'treble', 'bass'];
  let totalNotes = 0;
  let totalRests = 0;

  // Group staves into V1..V4 (e.g. 2 systems of 4-part SATB wrap cleanly across V1..V4)
  const useWrap4 = stavesWithDetections.length > maxVoices && stavesWithDetections.length % 4 === 0;
  for (let si = 0; si < stavesWithDetections.length; si++) {
    const { staff, detections } = stavesWithDetections[si];
    const vi = useWrap4 ? (si % 4) : Math.min(maxVoices - 1, si);
    const keyAccSet = inferred.keySigIndicesByStaff[si];
    let clef = 'treble';
    let pendingAcc = '';
    const tokens = [];

    for (let di = 0; di < detections.length; di++) {
      const d = detections[di];
      if (d.confidence < minConf) continue;
      if (keyAccSet && keyAccSet.has(di)) continue;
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
        tokens.push({ text: `r:${dur}`, beats });
        totalRests++;
      }
    }
    if (tokens.length > 0) {
      if (voiceTokens[vi].length === 0) voiceClefs[vi] = clef;
      voiceTokens[vi].push(...tokens);
    }
  }

  if (totalNotes === 0 && totalRests === 0) {
    return {
      ok: false,
      dsl: '',
      totalNotes: 0,
      totalRests: 0,
      timeSig,
      keySig,
      timeSource: inferred.timeSource,
      keySource: inferred.keySource,
      reason: 'No notes or rests detected on this page above confidence threshold.',
    };
  }

  const activeIndices = [];
  for (let vi = 0; vi < maxVoices; vi++) {
    if (voiceTokens[vi].length > 0) activeIndices.push(vi);
  }
  const headerClef = activeIndices.length === 1 ? voiceClefs[activeIndices[0]] : 'grand';
  const lines = [
    `title: ${title}`,
    `subtitle: Imported via Neural OMR v2 (${stavesWithDetections.length} staves, ${totalNotes} notes)`,
    `composer: OMR Draft`,
    `tempo: 100`,
    `time: ${timeSig}`,
    `key: ${keySig}`,
    `clef: ${headerClef}`,
  ];
  if (activeIndices.length > 2) {
    lines.push(`clefs: ${activeIndices.map((i) => voiceClefs[i]).join(',')}`);
  }
  lines.push('');

  for (let outIdx = 0; outIdx < activeIndices.length; outIdx++) {
    const vi = activeIndices[outIdx];
    const tokens = voiceTokens[vi];
    lines.push(`V${outIdx + 1}:`);
    let barBeats = 0;
    let barToks = [];
    const bars = [];
    for (const tok of tokens) {
      if (barBeats > 0 && barBeats + tok.beats > beatsPerBar + 1e-6) {
        bars.push(barToks.join(' '));
        barBeats = 0;
        barToks = [];
      }
      barToks.push(tok.text);
      barBeats += tok.beats;
      if (Math.abs(barBeats - beatsPerBar) < 1e-6) {
        bars.push(barToks.join(' '));
        barBeats = 0;
        barToks = [];
      }
    }
    if (barToks.length > 0) bars.push(barToks.join(' '));
    for (let bi = 0; bi < bars.length; bi += 4) {
      lines.push(bars.slice(bi, bi + 4).join(' | ') + ' |');
    }
    lines.push('');
  }

  return {
    ok: true,
    dsl: lines.join('\n').trim() + '\n',
    totalNotes,
    totalRests,
    timeSig,
    keySig,
    timeSource: opts.timeSig ? 'override' : inferred.timeSource,
    keySource: opts.keySig ? 'override' : inferred.keySource,
    clefs: activeIndices.map((i) => voiceClefs[i]),
  };
}

export async function decodeSinglePageToUrtext(gray, w, h, runner, opts = {}) {
  const onProgress = typeof opts.onProgress === 'function' ? opts.onProgress : null;
  let workGray = gray;
  let deskewDeg = 0;
  let deskewSaturated = false;
  let polarityInverted = 0;
  let glareClippedFrac = 0;
  let gutter = null;
  let tearOffset = null;
  if (opts.skipPreprocess !== true) {
    if (onProgress) onProgress(opts.rgba ? 'Normalizing RGB/polarity & deskewing page...' : 'Flattening lighting & deskewing page...');
    const prep = opts.rgba
      ? prepareScorePageRgba(opts.rgba, w, h, opts)
      : prepareScorePageGray(gray, w, h, opts);
    workGray = prep.gray;
    deskewDeg = prep.deskewDeg;
    deskewSaturated = prep.deskewSaturated;
    polarityInverted = prep.polarityInverted || 0;
    glareClippedFrac = prep.glareClippedFrac || 0;
    gutter = prep.gutter || null;
    tearOffset = prep.tearOffset || null;
  }
  const staves = detectStavesFromGray(workGray, w, h, opts);
  if (staves.length === 0) {
    return {
      ok: false,
      dsl: '',
      staves: 0,
      deskewDeg: Number(deskewDeg.toFixed(2)),
      deskewSaturated,
      polarityInverted,
      glareClippedFrac: Number(glareClippedFrac.toFixed(4)),
      gutter,
      tearOffset,
      damageRegions: [],
      splitMethods: {},
      totalSymbols: 0,
      totalNotes: 0,
      totalRests: 0,
      reason: 'No 5-line staves detected in image.',
    };
  }
  const damageRegions = detectPageDamage(workGray, w, h, staves);
  const stavesWithDetections = [];
  let totalSymbols = 0;
  const classCounts = {};
  const splitMethods = {};

  const transientBase = opts.transientBasePtr || (runner && runner.transientBasePtr) || 0;
  const wasmCropFn = opts.wasmCropFn || createWasmCropExtractor(opts.wasmExports || (runner && runner.wasmExports), transientBase);
  const cropEngine = wasmCropFn ? 'wasm' : 'js-fallback';
  for (let si = 0; si < staves.length; si++) {
    const staff = staves[si];
    const windows = extractStaffSymbolWindows(workGray, w, h, staff, {
      ...opts,
      wasmCropFn,
      prevStaff: si > 0 ? staves[si - 1] : null,
      nextStaff: si + 1 < staves.length ? staves[si + 1] : null,
      deskewSaturated,
    });
    const detections = [];
    for (let wi = 0; wi < windows.length; wi++) {
      const win = windows[wi];
      if (onProgress && (wi === 0 || wi % 4 === 0 || wi + 1 === windows.length)) {
        onProgress(`Decoding staff ${si + 1}/${staves.length} · symbol ${wi + 1}/${windows.length}...`);
      }
      const res = runner.classifyCrop64x48x2(win.crop);
      totalSymbols++;
      classCounts[res.className] = (classCounts[res.className] || 0) + 1;
      const sm = win.splitMethod || 'none';
      splitMethods[sm] = (splitMethods[sm] || 0) + 1;
      detections.push({ ...win, ...res });
    }
    stavesWithDetections.push({ staff, detections });
  }

  const out = symbolsToUrtextDsl(stavesWithDetections, opts);
  return {
    ...out,
    staves: staves.length,
    deskewDeg: Number(deskewDeg.toFixed(2)),
    deskewSaturated,
    polarityInverted,
    glareClippedFrac: Number(glareClippedFrac.toFixed(4)),
    gutter,
    tearOffset,
    damageRegions,
    splitMethods,
    cropEngine,
    canaryOk: runner && typeof runner.verifyCanary === 'function' ? runner.verifyCanary() : null,
    totalSymbols,
    classCounts,
  };
}
