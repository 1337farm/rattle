// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Pure-JS port of the deterministic classical (zero-weight) OMR pipeline from
// examples/urtext-studio-wasm/omr/omr_pipeline.py:
//   Sauvola adaptive binarization (integral image, O(W*H))
//   -> staff line thickness & 5-line staff detection
//   -> horizontal staff removal (preserving stems/noteheads/barlines)
//   -> vertical barline & repeat-dot detection
//   -> connected-component notehead detection, fill & stem duration scan
//   -> Urtext Studio DSL emission (pickup measure 0 convention).
//
// Zero neural weights, zero external deps, zero rAF, zero Math.random, zero DOM/innerHTML.

(function (globalScope) {
  'use strict';

  const STEP_NAMES = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
  const CLEF_BOTTOM_STEP = {
    treble: 4 * 7 + 2,     // E4
    alto: 3 * 7 + 3,       // F3
    tenor: 3 * 7 + 1,      // D3
    bass: 2 * 7 + 4,       // G2
    treble8vb: 3 * 7 + 2,  // E3
    bass8vb: 1 * 7 + 4,    // G1
    soprano: 4 * 7 + 0,    // C4
    mezzo: 3 * 7 + 5,      // A3
    baritone: 2 * 7 + 6,   // B2
  };

  function stepToPitch(diatonicStep) {
    const s = Math.max(0, Math.min(62, Math.round(diatonicStep)));
    const octv = Math.floor(s / 7);
    const name = STEP_NAMES[s % 7];
    return `${name}${octv}`;
  }

  function medianFloat(arr) {
    if (!arr || arr.length === 0) return 0;
    const s = Array.from(arr).sort((a, b) => a - b);
    const mid = s.length >> 1;
    return (s.length & 1) ? s[mid] : 0.5 * (s[mid - 1] + s[mid]);
  }

  // O(W*H) Sauvola adaptive binarization returning binary inverted Uint8Array (1 = ink, 0 = paper).
  function sauvolaBinarize(gray, w, h, winSize, k, rDyn) {
    const ws = Math.max(5, (winSize || 31) | 1);
    const half = ws >> 1;
    const kv = typeof k === 'number' ? k : 0.20;
    const r = typeof rDyn === 'number' ? rDyn : 128.0;
    const stride = w + 1;
    const sum = new Float64Array((h + 1) * stride);
    const sumSq = new Float64Array((h + 1) * stride);

    for (let y = 0; y < h; y++) {
      let rowS = 0;
      let rowSq = 0;
      const gOff = y * w;
      const pOff = y * stride;
      const cOff = (y + 1) * stride;
      for (let x = 0; x < w; x++) {
        const v = gray[gOff + x];
        rowS += v;
        rowSq += v * v;
        sum[cOff + x + 1] = sum[pOff + x + 1] + rowS;
        sumSq[cOff + x + 1] = sumSq[pOff + x + 1] + rowSq;
      }
    }

    const out = new Uint8Array(w * h);
    for (let y = 0; x0_unused_check(y, h); y++) {
      const y0 = Math.max(0, y - half);
      const y1 = Math.min(h, y + half + 1);
      const r0 = y0 * stride;
      const r1 = y1 * stride;
      const rowOff = y * w;
      for (let x = 0; x < w; x++) {
        const x0 = Math.max(0, x - half);
        const x1 = Math.min(w, x + half + 1);
        const area = (x1 - x0) * (y1 - y0);
        const s1 = sum[r1 + x1] - sum[r1 + x0] - sum[r0 + x1] + sum[r0 + x0];
        const s2 = sumSq[r1 + x1] - sumSq[r1 + x0] - sumSq[r0 + x1] + sumSq[r0 + x0];
        const mean = s1 / area;
        const variance = Math.max(0, s2 / area - mean * mean);
        const std = Math.sqrt(variance);
        const thresh = mean * (1.0 + kv * (std / r - 1.0));
        out[rowOff + x] = gray[rowOff + x] < thresh ? 1 : 0;
      }
    }
    return out;
  }

  function x0_unused_check(y, h) {
    return y < h;
  }

  function estimateStaffLineThickness(binInv, w, h) {
    const runs = [];
    const colStep = Math.max(1, Math.floor(w / 120));
    for (let x = 0; x < w; x += colStep) {
      let y = 0;
      while (y < h) {
        if (binInv[y * w + x]) {
          let r = 1;
          while (y + r < h && binInv[(y + r) * w + x]) r++;
          if (r >= 1 && r <= 8) runs.push(r);
          y += r;
        } else {
          y++;
        }
      }
    }
    if (runs.length === 0) return 1;
    const med = Math.round(medianFloat(runs));
    return Math.max(1, Math.min(5, med));
  }

  function detectStaves(binInv, w, h, mode) {
    const m = mode || 'camera';
    const lineH = estimateStaffLineThickness(binInv, w, h);
    const proj = new Float32Array(h);
    let maxProj = 0;
    for (let y = 0; y < h; y++) {
      let cnt = 0;
      const off = y * w;
      for (let x = 0; x < w; x++) cnt += binInv[off + x];
      proj[y] = cnt;
      if (cnt > maxProj) maxProj = cnt;
    }

    // Light 1D smoothing [0.2, 0.6, 0.2] for camera/handwritten waviness
    if (m === 'camera' || m === 'handwritten') {
      const sm = new Float32Array(h);
      for (let y = 0; y < h; y++) {
        const a = y > 0 ? proj[y - 1] : proj[y];
        const b = proj[y];
        const c = y + 1 < h ? proj[y + 1] : proj[y];
        sm[y] = 0.2 * a + 0.6 * b + 0.2 * c;
      }
      proj.set(sm);
      maxProj = 0;
      for (let y = 0; y < h; y++) {
        if (proj[y] > maxProj) maxProj = proj[y];
      }
    }

    function findPeaks(minRatio, peakFrac) {
      const thresh = Math.max(w * minRatio, maxProj * peakFrac);
      if (thresh <= 0) return [];
      const maxBand = Math.max(12, lineH * (m === 'handwritten' ? 6 : 4));
      const peaks = [];
      let y = 0;
      while (y < h) {
        if (proj[y] >= thresh) {
          const s = y;
          let ws = 0;
          let wsum = 0;
          while (y < h && proj[y] >= thresh) {
            ws += y * proj[y];
            wsum += proj[y];
            y++;
          }
          const e = y;
          if (e - s <= maxBand && wsum > 0) {
            peaks.push(ws / wsum);
          }
        } else {
          y++;
        }
      }
      return peaks;
    }

    const minRatio = m === 'handwritten' ? 0.16 : (m === 'camera' ? 0.22 : 0.24);
    const peakFrac = m === 'handwritten' ? 0.24 : 0.30;
    let peaks = findPeaks(minRatio, peakFrac);
    if (peaks.length < 5) {
      peaks = findPeaks(m === 'handwritten' ? 0.12 : 0.13, 0.20);
    }
    if (peaks.length < 5) return { staves: [], lineH };

    const smallGaps = [];
    for (let i = 0; i + 1 < peaks.length; i++) {
      const g = peaks[i + 1] - peaks[i];
      if (g >= 4.0 && g <= h * 0.08) smallGaps.push(g);
    }
    if (smallGaps.length === 0) return { staves: [], lineH };
    const estSp = medianFloat(smallGaps);
    const tol = (m === 'handwritten' ? 0.42 : 0.30) * estSp;

    const staves = [];
    let i = 0;
    while (i + 4 < peaks.length) {
      const cand = peaks.slice(i, i + 5);
      let ok = true;
      let gsum = 0;
      for (let j = 0; j < 4; j++) {
        const g = cand[j + 1] - cand[j];
        if (Math.abs(g - estSp) > tol) { ok = false; break; }
        gsum += g;
      }
      if (ok) {
        const avgSp = gsum / 4.0;
        const y0 = Math.max(0, Math.floor(cand[0] - lineH));
        const y1 = Math.min(h, Math.ceil(cand[4] + lineH + 1));
        let xStart = -1;
        let xEnd = -1;
        for (let x = 0; x < w; x++) {
          let hits = 0;
          for (let y = y0; y < y1; y++) hits += binInv[y * w + x];
          if (hits >= 2) {
            if (xStart < 0) xStart = x;
            xEnd = x;
          }
        }
        staves.push({
          index: staves.length,
          yLines: cand.map((v) => Math.round(v * 100) / 100),
          staffSpace: Math.round(avgSp * 100) / 100,
          xStart: xStart >= 0 ? xStart : 0,
          xEnd: xEnd >= 0 ? xEnd : w - 1,
          barlinesX: [],
          barlineTypes: [],
        });
        i += 5;
      } else {
        i++;
      }
    }
    return { staves, lineH };
  }

  function removeStaves(binInv, w, h, staves, lineH, mode) {
    const m = mode || 'camera';
    const cleaned = new Uint8Array(binInv);
    const maxRun = Math.max(3, lineH * (m === 'handwritten' ? 3 : 2) + 1);
    const driftTol = m === 'handwritten' ? 2 : (m === 'camera' ? 1 : 0);

    for (let si = 0; si < staves.length; si++) {
      const st = staves[si];
      const xEnd = Math.min(w - 1, st.xEnd);
      for (let li = 0; li < st.yLines.length; li++) {
        const yc = Math.round(st.yLines[li]);
        const yLo = Math.max(0, yc - maxRun);
        const yHi = Math.min(h - 1, yc + maxRun);
        for (let x = st.xStart; x <= xEnd; x++) {
          let hit = -1;
          if (cleaned[yc * w + x]) {
            hit = yc;
          } else if (driftTol > 0) {
            for (let off = 1; off <= driftTol; off++) {
              if (yc - off >= yLo && cleaned[(yc - off) * w + x]) { hit = yc - off; break; }
              if (yc + off <= yHi && cleaned[(yc + off) * w + x]) { hit = yc + off; break; }
            }
          }
          if (hit < 0) continue;
          let r0 = hit;
          while (r0 > yLo && cleaned[(r0 - 1) * w + x]) r0--;
          let r1 = hit;
          while (r1 < yHi && cleaned[(r1 + 1) * w + x]) r1++;
          if (r1 - r0 + 1 <= maxRun) {
            for (let y = r0; y <= r1; y++) cleaned[y * w + x] = 0;
          }
        }
      }
    }
    return cleaned;
  }

  function hasRepeatDots(noStaff, w, h, st, x0, x1) {
    const lx0 = Math.max(0, x0);
    const lx1 = Math.min(w - 1, x1);
    if (lx1 <= lx0) return false;
    const sp = st.staffSpace;
    const yMidTop = Math.round(0.5 * (st.yLines[1] + st.yLines[2]));
    const yMidBot = Math.round(0.5 * (st.yLines[2] + st.yLines[3]));
    const r = Math.max(2, Math.round(sp * 0.25));
    let topInk = 0;
    let botInk = 0;
    for (let x = lx0; x <= lx1; x++) {
      for (let y = Math.max(0, yMidTop - r); y <= Math.min(h - 1, yMidTop + r); y++) {
        topInk += noStaff[y * w + x];
      }
      for (let y = Math.max(0, yMidBot - r); y <= Math.min(h - 1, yMidBot + r); y++) {
        botInk += noStaff[y * w + x];
      }
    }
    return topInk >= 3 && botInk >= 3;
  }

  function detectBarlines(noStaff, w, h, staves) {
    for (let si = 0; si < staves.length; si++) {
      const st = staves[si];
      const sp = st.staffSpace;
      const yTop = Math.max(0, Math.round(st.yLines[0]));
      const yBot = Math.min(h - 1, Math.round(st.yLines[4]));
      const staffH = Math.max(1, yBot - yTop);
      const edgeBand = Math.max(2, Math.round(sp * 0.25));
      const candX = [];

      for (let x = st.xStart; x <= Math.min(w - 1, st.xEnd); x++) {
        let hits = 0;
        let topOk = false;
        let botOk = false;
        for (let y = yTop; y <= yBot; y++) {
          if (noStaff[y * w + x]) {
            hits++;
            if (y < yTop + edgeBand) topOk = true;
            if (y > yBot - edgeBand) botOk = true;
          }
        }
        if (topOk && botOk && hits / staffH >= 0.85) {
          candX.push(x);
        }
      }

      if (candX.length === 0) {
        st.barlinesX = [];
        st.barlineTypes = [];
        continue;
      }

      const mergeGap = Math.max(1, Math.floor(sp * 0.18));
      const groups = [[candX[0]]];
      for (let i = 1; i < candX.length; i++) {
        const g = groups[groups.length - 1];
        if (candX[i] - g[g.length - 1] <= mergeGap) g.push(candX[i]);
        else groups.push([candX[i]]);
      }

      const rawBars = [];
      const maxW = Math.max(8, Math.round(sp * 1.1));
      for (let i = 0; i < groups.length; i++) {
        const g = groups[i];
        if (g.length > maxW) continue;
        let sum = 0;
        for (let j = 0; j < g.length; j++) sum += g[j];
        rawBars.push({ x: Math.round(sum / g.length), w: g.length });
      }

      const bars = [];
      const btypes = [];
      let i = 0;
      const thickMin = Math.max(3, Math.round(sp * 0.38));
      while (i < rawBars.length) {
        const b = rawBars[i];
        if (i + 1 < rawBars.length) {
          const n = rawBars[i + 1];
          const dx = n.x - b.x;
          if (dx >= 0.20 * sp && dx <= 1.15 * sp) {
            const hasL = hasRepeatDots(noStaff, w, h, st, b.x - Math.round(1.3 * sp), b.x - Math.round(0.12 * sp));
            const hasR = hasRepeatDots(noStaff, w, h, st, n.x + Math.round(0.12 * sp), n.x + Math.round(1.3 * sp));
            if (n.w >= thickMin || n.w >= b.w * 1.7 || b.w >= thickMin || b.w >= n.w * 1.7) {
              btypes.push(hasL && hasR ? 'repeat_both' : (hasL ? 'repeat_end' : (hasR ? 'repeat_start' : 'final')));
            } else {
              btypes.push('double');
            }
            bars.push(b.x);
            i += 2;
            continue;
          }
        }
        bars.push(b.x);
        btypes.push('single');
        i++;
      }
      st.barlinesX = bars;
      st.barlineTypes = btypes;
    }
  }

  function scanStem(noStaff, w, h, cx, cy, sp) {
    const xLo = Math.max(0, Math.round(cx - sp * 0.85));
    const xHi = Math.min(w - 1, Math.round(cx + sp * 0.85));
    const minLen = Math.max(6, Math.round(sp * 1.9));
    let bestLen = 0;
    let bestDir = 0;

    for (let x = xLo; x <= xHi; x++) {
      // Check upward from cy
      let upLen = 0;
      const upMax = Math.min(Math.round(sp * 4.5), Math.round(cy));
      for (let dy = 0; dy <= upMax; dy++) {
        const y = Math.round(cy) - dy;
        if (y >= 0 && noStaff[y * w + x]) upLen++;
        else if (upLen > 0) break;
      }
      if (upLen > bestLen) { bestLen = upLen; bestDir = -1; }

      // Check downward from cy
      let dnLen = 0;
      const dnMax = Math.min(Math.round(sp * 4.5), h - 1 - Math.round(cy));
      for (let dy = 0; dy <= dnMax; dy++) {
        const y = Math.round(cy) + dy;
        if (y < h && noStaff[y * w + x]) dnLen++;
        else if (dnLen > 0) break;
      }
      if (dnLen > bestLen) { bestLen = dnLen; bestDir = 1; }
    }
    return { hasStem: bestLen >= minLen, len: bestLen, dir: bestDir };
  }

  function isNearBarline(x, barlinesX, sp) {
    const tol = Math.max(3, sp * 0.35);
    for (let i = 0; i < barlinesX.length; i++) {
      if (Math.abs(x - barlinesX[i]) <= tol) return true;
    }
    return false;
  }

  function findMeasureIndex(x, barlinesX) {
    let m = 0;
    for (let i = 0; i < barlinesX.length; i++) {
      if (x > barlinesX[i]) m = i + 1;
      else break;
    }
    return m;
  }

  function stripThinStems(noStaff, w, h, sp) {
    // Copy image and erase pixels on thin vertical stem runs so noteheads separate cleanly.
    const out = new Uint8Array(noStaff);
    const minStemH = Math.max(8, Math.round(sp * 1.55));
    const maxStemW = Math.max(3, Math.round(sp * 0.30));
    for (let x = 0; x < w; x++) {
      let y = 0;
      while (y < h) {
        if (!noStaff[y * w + x]) { y++; continue; }
        const y0 = y;
        while (y < h && noStaff[y * w + x]) y++;
        const runH = y - y0;
        if (runH >= minStemH) {
          for (let ry = y0; ry < y; ry++) {
            // Check horizontal ink run width at (x, ry) — wide regions are noteheads, narrow are stems
            let lx = x;
            while (lx > 0 && noStaff[ry * w + (lx - 1)]) lx--;
            let rx = x;
            while (rx + 1 < w && noStaff[ry * w + (rx + 1)]) rx++;
            if (rx - lx + 1 <= maxStemW) {
              out[ry * w + x] = 0;
            }
          }
        }
      }
    }
    return out;
  }

  function detectNotes(noStaff, w, h, staves, clef) {
    const effClef = CLEF_BOTTOM_STEP[clef] !== undefined ? clef : 'treble';
    const baseStep = CLEF_BOTTOM_STEP[effClef];
    const notes = [];
    const headsMask = stripThinStems(noStaff, w, h, staves[0] ? staves[0].staffSpace : 10);
    const visited = new Uint8Array(w * h);
    const queue = new Int32Array(w * h > 4096 ? 4096 : w * h);

    for (let si = 0; si < staves.length; si++) {
      const st = staves[si];
      const sp = st.staffSpace;
      const yMin = Math.max(0, Math.floor(st.yLines[0] - sp * 2.5));
      const yMax = Math.min(h - 1, Math.ceil(st.yLines[4] + sp * 2.5));
      const xMin = Math.max(0, st.xStart + Math.round(sp * 1.5));
      const xMax = Math.min(w - 1, st.xEnd);

      // Expected notehead bounding box roughly sp x (0.9..1.6)*sp
      const minArea = Math.max(8, Math.round(sp * sp * 0.14));
      const maxArea = Math.max(40, Math.round(sp * sp * 2.6));
      const minW = Math.max(3, Math.round(sp * 0.48));
      const maxW = Math.max(12, Math.round(sp * 2.0));
      const minH = Math.max(3, Math.round(sp * 0.45));
      const maxH = Math.max(12, Math.round(sp * 2.2));

      for (let y = yMin; y <= yMax; y++) {
        for (let x = xMin; x <= xMax; x++) {
          const idx = y * w + x;
          if (!headsMask[idx] || visited[idx]) continue;

          // Iterative BFS flood-fill (capped queue)
          let qHead = 0;
          let qTail = 0;
          visited[idx] = 1;
          queue[qTail++] = idx;
          let minX = x, maxX = x, minY = y, maxY = y;
          let area = 0, sumX = 0, sumY = 0;
          let overflow = false;

          while (qHead < qTail) {
            const cur = queue[qHead++];
            const cy = Math.floor(cur / w);
            const cx = cur - cy * w;
            area++;
            sumX += cx;
            sumY += cy;
            if (cx < minX) minX = cx;
            if (cx > maxX) maxX = cx;
            if (cy < minY) minY = cy;
            if (cy > maxY) maxY = cy;

            for (let dy = -1; dy <= 1; dy++) {
              const ny = cy + dy;
              if (ny < yMin || ny > yMax) continue;
              const rOff = ny * w;
              for (let dx = -1; dx <= 1; dx++) {
                if (dx === 0 && dy === 0) continue;
                const nx = cx + dx;
                if (nx < xMin || nx > xMax) continue;
                const ni = rOff + nx;
                if (headsMask[ni] && !visited[ni]) {
                  visited[ni] = 1;
                  if (qTail < queue.length) queue[qTail++] = ni;
                  else overflow = true;
                }
              }
            }
          }

          if (overflow) continue;
          const bw = maxX - minX + 1;
          const bh = maxY - minY + 1;
          if (area < minArea || area > maxArea) continue;
          if (bw < minW || bw > maxW || bh < minH || bh > maxH) continue;

          const cx = sumX / area;
          const cy = sumY / area;
          if (isNearBarline(cx, st.barlinesX, sp)) continue;

          const aspect = bw / Math.max(1, bh);
          if (aspect < 0.55 || aspect > 2.2) continue;

          const fillRatio = area / (bw * bh);
          const filled = fillRatio >= 0.55;
          const stemInfo = scanStem(noStaff, w, h, cx, cy, sp);
          let dur = '4';
          if (!filled) {
            dur = stemInfo.hasStem ? '2' : '1';
          }

          // Diatonic half-spaces above bottom staff line (yLines[4])
          const offsetHalfSpaces = Math.round((st.yLines[4] - cy) / (sp * 0.5));
          const pitch = stepToPitch(baseStep + offsetHalfSpaces);
          const measIdx = findMeasureIndex(cx, st.barlinesX);
          const conf = Math.max(0.2, Math.min(0.95, 0.55 + (filled ? 0.2 : 0.1) + (stemInfo.hasStem ? 0.15 : 0)));

          notes.push({
            staffIndex: st.index,
            measureIndex: measIdx,
            x: Math.round(cx * 10) / 10,
            y: Math.round(cy * 10) / 10,
            pitch,
            duration: dur,
            filled,
            hasStem: stemInfo.hasStem,
            confidence: Math.round(conf * 100) / 100,
            diatonicOffset: offsetHalfSpaces,
          });
        }
      }
    }

    // NMS deduplication: merge split arcs of the same notehead (especially hollow open notes)
    notes.sort((a, b) => (b.confidence - a.confidence));
    const dedup = [];
    for (let i = 0; i < notes.length; i++) {
      const n = notes[i];
      const sp = staves[n.staffIndex] ? staves[n.staffIndex].staffSpace : 12;
      let dup = false;
      for (let j = 0; j < dedup.length; j++) {
        const d = dedup[j];
        if (d.staffIndex === n.staffIndex && Math.abs(d.x - n.x) < sp * 0.95 && Math.abs(d.y - n.y) < sp * 0.55) {
          dup = true;
          break;
        }
      }
      if (!dup) dedup.push(n);
    }
    dedup.sort((a, b) => (a.staffIndex - b.staffIndex) || (a.measureIndex - b.measureIndex) || (a.x - b.x));
    return dedup;
  }

  function emitUrtextDsl(meta) {
    const title = meta.title || 'Classical OMR Scan';
    const clef = meta.clef || 'treble';
    const keySig = meta.keySig || 'C';
    const timeSig = meta.timeSig || '4/4';
    const staves = meta.staves || [];
    const notes = meta.notes || [];

    const lines = [
      `title: ${title}`,
      `clef: ${clef}`,
      `time: ${timeSig}`,
      `key: ${keySig}`,
      '# Classical zero-weight OMR scan (verify pitches/durations)',
      'V1:',
    ];

    if (staves.length === 0) {
      return lines.join('\n') + '\nr:1 |\n';
    }

    const byStaff = new Map();
    for (let i = 0; i < notes.length; i++) {
      const n = notes[i];
      if (!byStaff.has(n.staffIndex)) byStaff.set(n.staffIndex, new Map());
      const mMap = byStaff.get(n.staffIndex);
      if (!mMap.has(n.measureIndex)) mMap.set(n.measureIndex, []);
      mMap.get(n.measureIndex).push(n);
    }

    const measureTokens = [];
    for (let si = 0; si < staves.length; si++) {
      const st = staves[si];
      const nMeasures = Math.max(1, st.barlinesX.length + 1);
      const mMap = byStaff.get(st.index) || new Map();
      for (let m = 0; m < nMeasures; m++) {
        const mn = mMap.get(m);
        if (mn && mn.length > 0) {
          const toks = mn.map((n) => `${n.pitch}:${n.duration}`).join(' ');
          measureTokens.push(toks);
        } else if (m > 0) {
          measureTokens.push('r:1');
        }
      }
    }

    if (measureTokens.length === 0) {
      lines.push('r:1 |');
    } else {
      // Group 4 measures per line for readable Urtext source
      for (let i = 0; i < measureTokens.length; i += 4) {
        const chunk = measureTokens.slice(i, i + 4);
        lines.push(chunk.join(' | ') + ' |');
      }
    }
    return lines.join('\n') + '\n';
  }

  function runClassicalOmr(gray, w, h, opts) {
    const o = opts || {};
    const mode = o.mode || 'camera';
    const clef = o.clef || 'treble';
    const winSize = Math.max(15, Math.min(51, (Math.round(Math.min(w, h) / 22) | 1)));
    const binInv = sauvolaBinarize(gray, w, h, winSize, 0.20, 128.0);
    const staffRes = detectStaves(binInv, w, h, mode);
    const staves = staffRes.staves;
    const lineH = staffRes.lineH;
    const noStaff = staves.length > 0 ? removeStaves(binInv, w, h, staves, lineH, mode) : binInv;
    if (staves.length > 0) detectBarlines(noStaff, w, h, staves);
    const notes = staves.length > 0 ? detectNotes(noStaff, w, h, staves, clef) : [];
    const totalBarlines = staves.reduce((acc, st) => acc + st.barlinesX.length, 0);
    const dsl = emitUrtextDsl({
      title: o.title || 'Classical OMR Scan',
      clef,
      keySig: o.keySig || 'C',
      timeSig: o.timeSig || '4/4',
      staves,
      notes,
    });
    return {
      width: w,
      height: h,
      lineThickness: lineH,
      staves,
      totalBarlines,
      notes,
      dsl,
    };
  }

  const api = {
    STEP_NAMES,
    CLEF_BOTTOM_STEP,
    stepToPitch,
    sauvolaBinarize,
    estimateStaffLineThickness,
    detectStaves,
    removeStaves,
    detectBarlines,
    detectNotes,
    emitUrtextDsl,
    runClassicalOmr,
  };

  if (typeof globalScope !== 'undefined') globalScope.UrtextOmrClassical = api;
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
})(typeof window !== 'undefined' ? window : globalThis);
