  /* =========================================================================
     SECTION 6: PURE sp-UNIT 6-PASS ENGRAVING ENGINE (ZERO ZOOM JITTER)
     ========================================================================= */
  /**
   * Dual-layer engraving collision guard (pure synchronous logic, zero rAF):
   * 1) Tight outline-shrunk hitboxes (piecewise contour slices for slurs, beams, notes, and text)
   * 2) Direct layer-bitmask pixel occupancy raster (Uint16Array @ 4 px/sp) with self-diagnostics.
   */
  const PG_LAYER = {
    STAFF:   1 << 0,
    LEDGER:  1 << 1,
    CLEF:    1 << 2,
    NOTE:    1 << 3,
    STEM:    1 << 4,
    BEAM:    1 << 5,
    SLUR:    1 << 6,
    ARTIC:   1 << 7,
    TEXT:    1 << 8,
    HAIRPIN: 1 << 9,
    HEADER:  1 << 10,
  };
  const PG_KIND_TO_LAYER = {
    staff: PG_LAYER.STAFF,
    ledger: PG_LAYER.LEDGER,
    clef: PG_LAYER.CLEF,
    note: PG_LAYER.NOTE,
    stem: PG_LAYER.STEM,
    beam: PG_LAYER.BEAM,
    slur: PG_LAYER.SLUR,
    artic: PG_LAYER.ARTIC,
    text: PG_LAYER.TEXT,
    hairpin: PG_LAYER.HAIRPIN,
    header: PG_LAYER.HEADER,
    ink: PG_LAYER.NOTE,
    stroke: PG_LAYER.STEM,
  };
  const PG_LAYER_NAMES = Object.entries(PG_LAYER);

  class PagePixelGuard {
    constructor(widthSp, heightSp, res = 4, pool = null) {
      this.res = res;
      this.w = Math.max(1, Math.ceil(widthSp * res));
      this.h = Math.max(1, Math.ceil(heightSp * res));
      const need = this.w * this.h;
      if (pool && pool.length >= need) {
        this.grid = pool.subarray(0, need);
        this.grid.fill(0);
      } else {
        this.grid = new Uint16Array(need);
      }
      this.outlines = [];
    }

    _markPixel(px, py, mask = PG_LAYER.NOTE) {
      if (px >= 0 && px < this.w && py >= 0 && py < this.h) {
        this.grid[py * this.w + px] |= mask;
      }
    }

    addRect(x0, y0, x1, y1, kind = 'ink') {
      if (!Number.isFinite(x0) || !Number.isFinite(y0) || !Number.isFinite(x1) || !Number.isFinite(y1)) return;
      const ax0 = Math.min(x0, x1), ax1 = Math.max(x0, x1);
      const ay0 = Math.min(y0, y1), ay1 = Math.max(y0, y1);
      this.outlines.push({ x0: ax0, y0: ay0, x1: ax1, y1: ay1, kind });
      const mask = PG_KIND_TO_LAYER[kind] || PG_LAYER.NOTE;
      const r = this.res;
      const px0 = clamp(Math.floor(ax0 * r), 0, this.w - 1);
      const px1 = clamp(Math.ceil(ax1 * r), 0, this.w - 1);
      const py0 = clamp(Math.floor(ay0 * r), 0, this.h - 1);
      const py1 = clamp(Math.ceil(ay1 * r), 0, this.h - 1);
      for (let py = py0; py <= py1; py++) {
        const row = py * this.w;
        for (let px = px0; px <= px1; px++) this.grid[row + px] |= mask;
      }
    }

    addEllipse(cx, cy, rx, ry, kind = 'note') {
      if (!Number.isFinite(cx) || !Number.isFinite(cy) || !Number.isFinite(rx) || !Number.isFinite(ry) || rx < 0 || ry < 0) return;
      this.outlines.push({ x0: cx - rx, y0: cy - ry, x1: cx + rx, y1: cy + ry, kind });
      const mask = PG_KIND_TO_LAYER[kind] || PG_LAYER.NOTE;
      const r = this.res;
      const px0 = clamp(Math.floor((cx - rx) * r), 0, this.w - 1);
      const px1 = clamp(Math.ceil((cx + rx) * r), 0, this.w - 1);
      const py0 = clamp(Math.floor((cy - ry) * r), 0, this.h - 1);
      const py1 = clamp(Math.ceil((cy + ry) * r), 0, this.h - 1);
      const invRx2 = 1 / Math.max(1e-6, rx * rx);
      const invRy2 = 1 / Math.max(1e-6, ry * ry);
      for (let py = py0; py <= py1; py++) {
        const dy = (py + 0.5) / r - cy;
        const dy2 = dy * dy * invRy2;
        const row = py * this.w;
        for (let px = px0; px <= px1; px++) {
          const dx = (px + 0.5) / r - cx;
          if (dx * dx * invRx2 + dy2 <= 1.04) this.grid[row + px] |= mask;
        }
      }
    }

    addSegment(x0, y0, x1, y1, halfThick = 0.08, kind = 'stroke') {
      if (!Number.isFinite(x0) || !Number.isFinite(y0) || !Number.isFinite(x1) || !Number.isFinite(y1) || !Number.isFinite(halfThick) || halfThick < 0) return;
      // For slanted beams/strokes, emit tight piecewise outline slices along the slope instead of a coarse AABB
      if (Math.abs(y1 - y0) > 0.15 && Math.abs(x1 - x0) > 0.5) {
        const slices = 8;
        for (let i = 0; i < slices; i++) {
          const t0 = i / slices, t1 = (i + 1) / slices;
          const sx0 = x0 + (x1 - x0) * t0, sy0 = y0 + (y1 - y0) * t0;
          const sx1 = x0 + (x1 - x0) * t1, sy1 = y0 + (y1 - y0) * t1;
          this.outlines.push({
            x0: Math.min(sx0, sx1) - halfThick, y0: Math.min(sy0, sy1) - halfThick,
            x1: Math.max(sx0, sx1) + halfThick, y1: Math.max(sy0, sy1) + halfThick,
            kind
          });
        }
      } else {
        this.outlines.push({
          x0: Math.min(x0, x1) - halfThick, y0: Math.min(y0, y1) - halfThick,
          x1: Math.max(x0, x1) + halfThick, y1: Math.max(y0, y1) + halfThick,
          kind
        });
      }
      const mask = PG_KIND_TO_LAYER[kind] || PG_LAYER.STEM;
      const r = this.res;
      const steps = Math.max(2, Math.ceil(Math.hypot(x1 - x0, y1 - y0) * r));
      const htPx = Math.max(0, Math.ceil(halfThick * r));
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        const cx = Math.round((x0 + (x1 - x0) * t) * r);
        const cy = Math.round((y0 + (y1 - y0) * t) * r);
        for (let dy = -htPx; dy <= htPx; dy++) {
          for (let dx = -htPx; dx <= htPx; dx++) this._markPixel(cx + dx, cy + dy, mask);
        }
      }
    }

    addSlurRibbon(p0, p1, p2, p3, dir, boost = 1.0) {
      if (!p0 || !p1 || !p2 || !p3 || !Number.isFinite(p0.x) || !Number.isFinite(p0.y) || !Number.isFinite(p1.x) || !Number.isFinite(p1.y) || !Number.isFinite(p2.x) || !Number.isFinite(p2.y) || !Number.isFinite(p3.x) || !Number.isFinite(p3.y) || !Number.isFinite(dir) || !Number.isFinite(boost)) return;
      const belly = 0.24 * boost * dir;
      const tip = 0.05 * boost * dir;
      const evalB = (t, off) => {
        const mt = 1 - t;
        const x = mt * mt * mt * p0.x + 3 * mt * mt * t * p1.x + 3 * mt * t * t * p2.x + t * t * t * p3.x;
        const y = mt * mt * mt * p0.y + 3 * mt * mt * t * (p1.y + off) + 3 * mt * t * t * (p2.y + off) + t * t * t * p3.y;
        return { x, y };
      };
      // Layer 1: 20 tight piecewise contour hitboxes shrunk to the curved slur outline
      const slices = 20;
      let prevOut = evalB(0, belly);
      let prevIn = evalB(0, tip);
      for (let i = 1; i <= slices; i++) {
        const t = i / slices;
        const curOut = evalB(t, belly);
        const curIn = evalB(t, tip);
        this.outlines.push({
          x0: Math.min(prevOut.x, curOut.x, prevIn.x, curIn.x),
          y0: Math.min(prevOut.y, curOut.y, prevIn.y, curIn.y),
          x1: Math.max(prevOut.x, curOut.x, prevIn.x, curIn.x),
          y1: Math.max(prevOut.y, curOut.y, prevIn.y, curIn.y),
          kind: 'slur'
        });
        prevOut = curOut;
        prevIn = curIn;
      }
      // Layer 2: Direct pixel rasterization of the tapered Bezier ribbon
      const r = this.res;
      const samples = Math.max(24, Math.ceil(Math.hypot(p3.x - p0.x, p3.y - p0.y) * r * 1.5));
      for (let i = 0; i <= samples; i++) {
        const t = i / samples;
        const oPt = evalB(t, belly);
        const iPt = evalB(t, tip);
        const px = Math.round(oPt.x * r);
        const pyA = Math.floor(Math.min(oPt.y, iPt.y) * r);
        const pyB = Math.ceil(Math.max(oPt.y, iPt.y) * r);
        for (let py = pyA; py <= pyB; py++) this._markPixel(px, py, PG_LAYER.SLUR);
      }
    }

    static textOutlineBox(text, x, baselineY, fontSize, anchor = 'start', isBold = false) {
      const s = String(text ?? '');
      const sx = Number.isFinite(x) ? x : 0;
      const sy = Number.isFinite(baselineY) ? baselineY : 0;
      const fs = (Number.isFinite(fontSize) && fontSize > 0) ? fontSize : 1;
      let advance = 0;
      for (const ch of s) {
        if (ch === ' ') advance += 0.28;
        else if ('ilI1.,:;\'|!'.includes(ch)) advance += 0.30;
        else if ('()[]ftjr'.includes(ch)) advance += 0.36;
        else if ('mwMW'.includes(ch)) advance += 0.84;
        else if (ch === '♩') advance += 0.62;
        else if (ch >= 'A' && ch <= 'Z') advance += 0.68;
        else advance += 0.54;
      }
      const w = advance * fs * (isBold ? 1.05 : 1.0);
      const hasTall = /[♩()A-Z0-9bdfhklt]/.test(s);
      const hasDesc = /[gjpqy(),;♩]/.test(s);
      const ascent = fs * (s.includes('♩') ? 0.88 : (hasTall ? 0.74 : 0.56));
      const descent = fs * (hasDesc ? 0.24 : 0.06);
      const x0 = anchor === 'middle' ? (sx - w * 0.5) : (anchor === 'end' ? (sx - w) : sx);
      return { x0, y0: sy - ascent, x1: x0 + w, y1: sy + descent, ascent, descent, w };
    }

    queryOutlineMinY(x0, x1, bandMinY, bandMaxY, skipKind = null) {
      let minY = Infinity;
      for (const b of this.outlines) {
        if (skipKind && b.kind === skipKind) continue;
        if (b.x1 < x0 || b.x0 > x1) continue;
        if (b.y1 < bandMinY || b.y0 > bandMaxY) continue;
        if (b.y0 < minY) minY = b.y0;
      }
      return minY;
    }

    queryOutlineMaxY(x0, x1, bandMinY, bandMaxY) {
      let maxY = -Infinity;
      for (const b of this.outlines) {
        if (b.x1 < x0 || b.x0 > x1) continue;
        if (b.y1 < bandMinY || b.y0 > bandMaxY) continue;
        if (b.y1 > maxY) maxY = b.y1;
      }
      return maxY;
    }

    countPixelOverlap(x0, y0, x1, y1, haloPx = 1, ignoreMask = 0) {
      const r = this.res;
      const px0 = clamp(Math.floor(x0 * r) - haloPx, 0, this.w - 1);
      const px1 = clamp(Math.ceil(x1 * r) + haloPx, 0, this.w - 1);
      const py0 = clamp(Math.floor(y0 * r) - haloPx, 0, this.h - 1);
      const py1 = clamp(Math.ceil(y1 * r) + haloPx, 0, this.h - 1);
      const keep = ~ignoreMask;
      let hits = 0;
      for (let py = py0; py <= py1; py++) {
        const row = py * this.w;
        for (let px = px0; px <= px1; px++) {
          if (this.grid[row + px] & keep) hits++;
        }
      }
      return hits;
    }

    inspectPixelOverlap(x0, y0, x1, y1, haloPx = 1, ignoreMask = 0) {
      const r = this.res;
      const px0 = clamp(Math.floor(x0 * r) - haloPx, 0, this.w - 1);
      const px1 = clamp(Math.ceil(x1 * r) + haloPx, 0, this.w - 1);
      const py0 = clamp(Math.floor(y0 * r) - haloPx, 0, this.h - 1);
      const py1 = clamp(Math.ceil(y1 * r) + haloPx, 0, this.h - 1);
      const keep = ~ignoreMask;
      let hits = 0, mask = 0;
      for (let py = py0; py <= py1; py++) {
        const row = py * this.w;
        for (let px = px0; px <= px1; px++) {
          const v = this.grid[row + px] & keep;
          if (v) { hits++; mask |= v; }
        }
      }
      const layers = [];
      for (const [name, bit] of PG_LAYER_NAMES) if (mask & bit) layers.push(name);
      return { hits, mask, layers };
    }

    resolveTextY(text, x, preferredBaselineY, fontSize, anchor, isBold, opts = {}) {
      const dir = opts.dir || -1;
      const minY = opts.minY != null ? opts.minY : 1.0;
      const maxY = opts.maxY != null ? opts.maxY : (this.h / this.res - 1.0);
      const padSp = opts.padSp != null ? opts.padSp : 0.45;
      const haloPx = opts.haloPx != null ? opts.haloPx : 2;

      let y = preferredBaselineY;
      let box = PagePixelGuard.textOutlineBox(text, x, y, fontSize, anchor, isBold);

      // Layer 1: Tight outline-shrunk hitbox pass
      if (dir === -1) {
        const obsMinY = this.queryOutlineMinY(box.x0 - 0.15, box.x1 + 0.15, box.y0 - padSp, box.y1 + padSp, 'header');
        if (obsMinY < Infinity && box.y1 > obsMinY - padSp) {
          y = Math.max(minY + box.ascent, obsMinY - padSp - box.descent);
          box = PagePixelGuard.textOutlineBox(text, x, y, fontSize, anchor, isBold);
        }
      } else {
        const obsMaxY = this.queryOutlineMaxY(box.x0 - 0.15, box.x1 + 0.15, box.y0 - padSp, box.y1 + padSp);
        if (obsMaxY > -Infinity && box.y0 < obsMaxY + padSp) {
          y = Math.min(maxY - box.descent, obsMaxY + padSp + box.ascent);
          box = PagePixelGuard.textOutlineBox(text, x, y, fontSize, anchor, isBold);
        }
      }

      // Layer 2: Direct pixel guard (strictly 0 foreground pixel overlap)
      let nudged = Math.abs(y - preferredBaselineY) > 0.01;
      let clamped = false;
      const step = 0.15;
      let overlaps = this.countPixelOverlap(box.x0, box.y0, box.x1, box.y1, haloPx);
      if (overlaps > 0 && opts.tryBidirectional) {
        let bestY = y, bestOv = overlaps;
        for (let k = 1; k <= 28; k++) {
          for (const sign of [-1, 1]) {
            const candY = y + sign * k * step;
            const cBox = PagePixelGuard.textOutlineBox(text, x, candY, fontSize, anchor, isBold);
            if (cBox.y0 < minY || cBox.y1 > maxY) continue;
            const ov = this.countPixelOverlap(cBox.x0, cBox.y0, cBox.x1, cBox.y1, haloPx);
            if (ov < bestOv) { bestOv = ov; bestY = candY; }
            if (bestOv === 0) break;
          }
          if (bestOv === 0) break;
        }
        y = bestY;
        overlaps = bestOv;
        nudged = true;
        box = PagePixelGuard.textOutlineBox(text, x, y, fontSize, anchor, isBold);
      } else {
        let guard = 0;
        while (overlaps > 0 && guard < 48) {
          const nextY = y + dir * step;
          const nextBox = PagePixelGuard.textOutlineBox(text, x, nextY, fontSize, anchor, isBold);
          if (nextBox.y0 < minY || nextBox.y1 > maxY) { clamped = true; break; }
          y = nextY;
          box = nextBox;
          overlaps = this.countPixelOverlap(box.x0, box.y0, box.x1, box.y1, haloPx);
          nudged = true;
          guard++;
        }
      }

      const conflictInfo = overlaps > 0
        ? this.inspectPixelOverlap(box.x0, box.y0, box.x1, box.y1, haloPx)
        : { hits: 0, mask: 0, layers: [] };
      this.addRect(box.x0, box.y0, box.x1, box.y1, 'text');
      return { y, box, nudged, clamped, residualOverlaps: overlaps, conflictLayers: conflictInfo.layers };
    }
  }

