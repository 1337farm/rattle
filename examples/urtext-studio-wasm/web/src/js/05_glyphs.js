  /* =========================================================================
     SECTION 5: PROCEDURAL C1-CONTINUOUS CALLIGRAPHIC RIBBON & PURE sp GLYPHS
     ========================================================================= */

  /**
   * Evaluates a chain of cubic Bézier centerline segments with variable width
   * profiles (quill pressure), computing exact analytical unit normals to emit
   * a silky-smooth closed SVG path with fill-rule="nonzero" and rounded end caps.
   */
  function buildCalligraphicRibbon(beziers, samplesPerSeg = 26, roundCaps = true) {
    const leftPts = [];
    const rightPts = [];
    let startCap = null;
    let endCap = null;

    for (let s = 0; s < beziers.length; s++) {
      const { p0, p1, p2, p3, w0, w1, w2, w3 } = beziers[s];
      const startI = s === 0 ? 0 : 1;
      for (let i = startI; i <= samplesPerSeg; i++) {
        const t = i / samplesPerSeg;
        const mt = 1 - t;
        const mt2 = mt * mt, t2 = t * t;
        const x = mt2 * mt * p0[0] + 3 * mt2 * t * p1[0] + 3 * mt * t2 * p2[0] + t2 * t * p3[0];
        const y = mt2 * mt * p0[1] + 3 * mt2 * t * p1[1] + 3 * mt * t2 * p2[1] + t2 * t * p3[1];
        const w = mt2 * mt * w0 + 3 * mt2 * t * w1 + 3 * mt * t2 * w2 + t2 * t * w3;

        let dx = 3 * mt2 * (p1[0] - p0[0]) + 6 * mt * t * (p2[0] - p1[0]) + 3 * t2 * (p3[0] - p2[0]);
        let dy = 3 * mt2 * (p1[1] - p0[1]) + 6 * mt * t * (p2[1] - p1[1]) + 3 * t2 * (p3[1] - p2[1]);
        const len = Math.hypot(dx, dy) || 1e-6;
        const tx = dx / len;
        const ty = dy / len;
        const nx = -ty;
        const ny = tx;
        const hw = w * 0.5;

        leftPts.push([x + nx * hw, y + ny * hw]);
        rightPts.push([x - nx * hw, y - ny * hw]);

        if (s === 0 && i === 0) startCap = { x, y, tx, ty, nx, ny, hw };
        if (s === beziers.length - 1 && i === samplesPerSeg) endCap = { x, y, tx, ty, nx, ny, hw };
      }
    }
    if (leftPts.length < 2) return '';

    let d = `M ${f3(leftPts[0][0])} ${f3(leftPts[0][1])}`;
    for (let i = 1; i < leftPts.length; i++) {
      d += ` L ${f3(leftPts[i][0])} ${f3(leftPts[i][1])}`;
    }

    if (roundCaps && endCap) {
      const capSteps = 8;
      for (let k = 1; k < capSteps; k++) {
        const a = (Math.PI * k) / capSteps;
        const cx = endCap.x + (endCap.nx * Math.cos(a) + endCap.tx * Math.sin(a)) * endCap.hw;
        const cy = endCap.y + (endCap.ny * Math.cos(a) + endCap.ty * Math.sin(a)) * endCap.hw;
        d += ` L ${f3(cx)} ${f3(cy)}`;
      }
    }

    for (let i = rightPts.length - 1; i >= 0; i--) {
      d += ` L ${f3(rightPts[i][0])} ${f3(rightPts[i][1])}`;
    }

    if (roundCaps && startCap) {
      const capSteps = 8;
      for (let k = 1; k < capSteps; k++) {
        const a = (Math.PI * k) / capSteps;
        const cx = startCap.x + (-startCap.nx * Math.cos(a) - startCap.tx * Math.sin(a)) * startCap.hw;
        const cy = startCap.y + (-startCap.ny * Math.cos(a) - startCap.ty * Math.sin(a)) * startCap.hw;
        d += ` L ${f3(cx)} ${f3(cy)}`;
      }
    }

    return d + ' Z';
  }

  // Unified single-stroke G1-continuous Treble G-clef (zero apex seam/sharp edge)
  const TREBLE_RIBBON = buildCalligraphicRibbon([
    // Inner G-curl (1.26, 3.30) -> left inner curl (0.94, 2.80) -> arch over G4 (1.46, 2.20)
    { p0: [1.26, 3.30], p1: [1.02, 3.22], p2: [0.90, 3.04], p3: [0.94, 2.80], w0: 0.11, w1: 0.13, w2: 0.15, w3: 0.17 },
    { p0: [0.94, 2.80], p1: [0.99, 2.50], p2: [1.18, 2.20], p3: [1.46, 2.20], w0: 0.17, w1: 0.21, w2: 0.24, w3: 0.25 },
    // Arch over G4 -> right belly (2.16, 2.92) -> bottom line E4 (1.32, 3.98)
    { p0: [1.46, 2.20], p1: [1.88, 2.20], p2: [2.16, 2.50], p3: [2.16, 2.92], w0: 0.25, w1: 0.25, w2: 0.24, w3: 0.23 },
    { p0: [2.16, 2.92], p1: [2.16, 3.52], p2: [1.78, 3.98], p3: [1.32, 3.98], w0: 0.23, w1: 0.24, w2: 0.24, w3: 0.24 },
    // Bottom line -> outer left belly (0.42, 3.10) -> rising diagonal (1.08, 1.28)
    { p0: [1.32, 3.98], p1: [0.76, 3.98], p2: [0.42, 3.60], p3: [0.42, 3.10], w0: 0.24, w1: 0.26, w2: 0.28, w3: 0.27 },
    { p0: [0.42, 3.10], p1: [0.42, 2.42], p2: [0.74, 1.84], p3: [1.08, 1.28], w0: 0.27, w1: 0.24, w2: 0.20, w3: 0.18 },
    // Rising diagonal -> widest upper-right loop (1.74, -0.86) -> smooth horizontal-tangent apex (1.34, -2.26)
    { p0: [1.08, 1.28], p1: [1.42, 0.72], p2: [1.74, -0.06], p3: [1.74, -0.86], w0: 0.18, w1: 0.21, w2: 0.25, w3: 0.26 },
    { p0: [1.74, -0.86], p1: [1.74, -1.68], p2: [1.62, -2.26], p3: [1.34, -2.26], w0: 0.26, w1: 0.26, w2: 0.24, w3: 0.21 },
    // Smooth horizontal-tangent apex -> left upper loop (0.96, -1.18) -> descending spine
    { p0: [1.34, -2.26], p1: [1.08, -2.26], p2: [0.96, -1.72], p3: [0.96, -1.18], w0: 0.21, w1: 0.18, w2: 0.155, w3: 0.142 },
    { p0: [0.96, -1.18], p1: [0.96, -0.64], p2: [1.00, -0.06], p3: [1.06, 0.44], w0: 0.142, w1: 0.138, w2: 0.135, w3: 0.135 },
    { p0: [1.06, 0.44], p1: [1.18, 1.44], p2: [1.32, 2.86], p3: [1.45, 4.35], w0: 0.135, w1: 0.135, w2: 0.135, w3: 0.135 },
    // Bottom J-hook wrapping seamlessly into center of finial dot at (0.78, 5.16)
    { p0: [1.45, 4.35], p1: [1.515, 5.095], p2: [1.34, 5.56], p3: [1.04, 5.56], w0: 0.135, w1: 0.145, w2: 0.155, w3: 0.155 },
    { p0: [1.04, 5.56], p1: [0.84, 5.56], p2: [0.76, 5.38], p3: [0.78, 5.16], w0: 0.155, w1: 0.15, w2: 0.145, w3: 0.14 }
  ], 26, true);

  const BASS_RIBBON = buildCalligraphicRibbon([
    // Bulb (0.44, 1.00) -> upper crest (1.08, 0.08) -> right belly (1.74, 0.95) -> taper (0.24, 3.45)
    { p0: [0.44, 1.00], p1: [0.40, 0.42], p2: [0.72, 0.08], p3: [1.08, 0.08], w0: 0.22, w1: 0.20, w2: 0.19, w3: 0.20 },
    { p0: [1.08, 0.08], p1: [1.50, 0.08], p2: [1.78, 0.44], p3: [1.74, 0.95], w0: 0.20, w1: 0.26, w2: 0.31, w3: 0.32 },
    { p0: [1.74, 0.95], p1: [1.70, 1.56], p2: [1.50, 2.08], p3: [1.24, 2.45], w0: 0.32, w1: 0.29, w2: 0.24, w3: 0.20 },
    { p0: [1.24, 2.45], p1: [0.96, 2.86], p2: [0.60, 3.22], p3: [0.24, 3.45], w0: 0.20, w1: 0.16, w2: 0.11, w3: 0.08 }
  ], 22, true);

  // Exact Mathematical Notehead Constants (in `sp`)
  const HEAD_SOLID = { a: 0.635, b: 0.455, xMax: 0.613, yTan: -0.111 };
  const HEAD_HALF  = { a: 0.665, b: 0.475, xMax: 0.642, yTan: -0.116 };
  const HEAD_WHOLE = { rx: 0.78, ry: 0.48 };

  const ACC_SHARP_D = 'M -0.24 -1.10 h 0.11 v 2.26 h -0.11 Z M 0.14 -1.20 h 0.11 v 2.26 h -0.11 Z M -0.42 -0.22 L 0.42 -0.50 L 0.42 -0.20 L -0.42 0.08 Z M -0.42 0.44 L 0.42 0.16 L 0.42 0.46 L -0.42 0.74 Z';
  const ACC_FLAT_D = 'M -0.30 -1.42 L -0.16 -1.42 L -0.16 -0.16 C 0.04 -0.38, 0.38 -0.32, 0.40 0.04 C 0.42 0.42, 0.04 0.74, -0.30 0.98 Z M -0.16 0.04 L -0.16 0.68 C 0.02 0.52, 0.18 0.32, 0.16 0.08 C 0.14 -0.10, -0.02 -0.10, -0.16 0.04 Z';
  const ACC_NAT_D = 'M -0.24 -1.16 h 0.11 v 1.66 h -0.11 Z M 0.13 -0.50 h 0.11 v 1.66 h -0.11 Z M -0.24 -0.22 L 0.24 -0.48 L 0.24 -0.20 L -0.24 0.06 Z M -0.24 0.32 L 0.24 0.06 L 0.24 0.34 L -0.24 0.60 Z';
  const ACC_DBL_SHARP_D = 'M -0.42 -0.42 L -0.14 -0.42 L 0 -0.16 L 0.14 -0.42 L 0.42 -0.42 L 0.42 -0.14 L 0.16 0 L 0.42 0.14 L 0.42 0.42 L 0.14 0.42 L 0 0.16 L -0.14 0.42 L -0.42 0.42 L -0.42 0.14 L -0.16 0 L -0.42 -0.14 Z';
  const ACC_DBL_FLAT_D = 'M -0.26 -1.36 L -0.13 -1.36 L -0.13 -0.16 C 0.04 -0.36, 0.34 -0.30, 0.36 0.04 C 0.38 0.40, 0.04 0.68, -0.26 0.92 Z M -0.13 0.04 L -0.13 0.64 C 0.02 0.48, 0.16 0.30, 0.14 0.08 C 0.12 -0.08, -0.02 -0.08, -0.13 0.04 Z';
  const NH_WHOLE_D = 'M 0 -0.48 C 0.46 -0.48, 0.78 -0.26, 0.78 0 C 0.78 0.26, 0.46 0.48, 0 0.48 C -0.46 0.48, -0.78 0.26, -0.78 0 C -0.78 -0.26, -0.46 -0.48, 0 -0.48 Z M -0.14 -0.34 C 0.12 -0.42, 0.40 -0.22, 0.38 0.04 C 0.36 0.30, 0.08 0.42, -0.18 0.30 C -0.42 0.18, -0.40 -0.24, -0.14 -0.34 Z';
  const NH_HALF_D = 'M 0 -0.475 C 0.39 -0.475, 0.665 -0.26, 0.665 0 C 0.665 0.26, 0.39 0.475, 0 0.475 C -0.39 0.475, -0.665 0.26, -0.665 0 C -0.665 -0.26, -0.39 -0.475, 0 -0.475 Z M 0.025 -0.240 C -0.265 -0.220, -0.475 -0.070, -0.468 0.050 C -0.462 0.170, -0.240 0.260, -0.025 0.240 C 0.265 0.220, 0.475 0.070, 0.468 -0.050 C 0.462 -0.170, 0.240 -0.260, 0.025 -0.240 Z';
  const FLAG_D_8  = 'M 0 0 C 0.18 0.46, 0.90 0.84, 0.94 1.60 C 0.96 2.02, 0.76 2.40, 0.52 2.66 C 0.64 2.28, 0.74 1.94, 0.66 1.54 C 0.58 1.06, 0.20 0.76, 0 0.54 Z';
  const FLAG_D_16 = FLAG_D_8  + ' M 0 0.74 C 0.18 1.18, 0.86 1.54, 0.90 2.26 C 0.92 2.62, 0.74 2.94, 0.54 3.16 C 0.64 2.82, 0.72 2.52, 0.64 2.18 C 0.56 1.74, 0.20 1.46, 0 1.24 Z';
  const FLAG_D_32 = FLAG_D_16 + ' M 0 1.44 C 0.18 1.88, 0.84 2.24, 0.88 2.92 C 0.90 3.26, 0.72 3.56, 0.52 3.76 C 0.62 3.44, 0.70 3.14, 0.62 2.82 C 0.54 2.40, 0.20 2.12, 0 1.92 Z';
  const FLAG_D_64 = FLAG_D_32 + ' M 0 2.12 C 0.18 2.54, 0.82 2.88, 0.86 3.54 C 0.88 3.86, 0.70 4.14, 0.52 4.32 C 0.62 4.02, 0.68 3.74, 0.60 3.44 C 0.52 3.04, 0.20 2.78, 0 2.58 Z';
  const REST_4_D  = 'M -0.16 -1.42 L 0.36 -0.70 C 0.10 -0.44, -0.06 -0.18, 0.06 0.06 L 0.42 0.54 C 0.14 0.42, -0.12 0.50, -0.16 0.72 C -0.20 0.96, -0.02 1.18, 0.20 1.36 L 0.10 1.48 C -0.26 1.26, -0.52 0.92, -0.42 0.54 C -0.34 0.22, -0.06 0.12, 0.14 0.20 L -0.32 -0.40 C -0.06 -0.68, 0.08 -0.98, -0.26 -1.32 Z';
  const REST_8_D  = 'M 0.32 -0.78 L -0.16 1.08 L -0.34 1.08 L 0.12 -0.54 C -0.06 -0.42, -0.26 -0.40, -0.40 -0.54 C -0.54 -0.68, -0.50 -0.92, -0.30 -1.00 C -0.12 -1.08, 0.06 -0.92, 0.06 -0.72 C 0.18 -0.72, 0.26 -0.76, 0.32 -0.78 Z';
  const REST_16_D = 'M 0.42 -0.94 L -0.26 1.56 L -0.44 1.56 L 0.00 -0.04 C -0.16 0.08, -0.38 0.08, -0.50 -0.06 C -0.64 -0.20, -0.60 -0.44, -0.42 -0.52 C -0.22 -0.60, -0.06 -0.44, -0.06 -0.24 C 0.04 -0.24, 0.12 -0.28, 0.16 -0.30 L 0.24 -0.66 C 0.06 -0.54, -0.16 -0.54, -0.28 -0.68 C -0.42 -0.80, -0.38 -1.04, -0.18 -1.12 C 0.00 -1.20, 0.18 -1.04, 0.18 -0.86 C 0.28 -0.86, 0.36 -0.90, 0.42 -0.94 Z';
  const GLYPHS = {
    // 1. Refined Hand-Engraved Treble G-Clef (origin: xLeft, yStaffTop; octaveShift = -1 for 8vb, +1 for 8va)
    trebleClef(g, xLeft, yStaffTop, ink, octaveShift = false) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})` }, g);
      el('path', { d: TREBLE_RIBBON, fill: ink, 'fill-rule': 'nonzero' }, grp);
      el('circle', { cx: 0.78, cy: 5.16, r: 0.25, fill: ink }, grp);
      if (octaveShift === true || octaveShift === -1) {
        grp.setAttribute('data-clef', 'treble8vb');
        el('text', {
          x: 1.05, y: 6.38, 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.15, 'font-style': 'italic', 'font-weight': 'bold', fill: ink
        }, grp).textContent = '8';
      } else if (octaveShift === 1) {
        grp.setAttribute('data-clef', 'treble8va');
        el('text', {
          x: 1.05, y: -1.62, 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.15, 'font-style': 'italic', 'font-weight': 'bold', fill: ink
        }, grp).textContent = '8';
      }
    },

    // 2. Refined Bass F-Clef (origin: xLeft, yStaffTop; line 4 is y = 1.0; octaveDown for 8vb)
    bassClef(g, xLeft, yStaffTop, ink, octaveDown = false) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})` }, g);
      el('circle', { cx: 0.44, cy: 1.00, r: 0.31, fill: ink }, grp);
      el('path', { d: BASS_RIBBON, fill: ink, 'fill-rule': 'nonzero' }, grp);
      el('circle', { cx: 2.16, cy: 0.50, r: 0.165, fill: ink }, grp);
      el('circle', { cx: 2.16, cy: 1.50, r: 0.165, fill: ink }, grp);
      if (octaveDown) {
        grp.setAttribute('data-clef', 'bass8vb');
        el('text', {
          x: 1.05, y: 4.55, 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.15, 'font-style': 'italic', 'font-weight': 'bold', fill: ink
        }, grp).textContent = '8';
      }
    },

    // 2a. Shared engraved C-clef body (4 staff spaces tall, centered on yCenter)
    _drawCClef(grp, yCenter, ink) {
      el('rect', { x: 0.06, y: f3(yCenter - 2.0), width: 0.38, height: 4.0, fill: ink }, grp);
      el('rect', { x: 0.58, y: f3(yCenter - 2.0), width: 0.12, height: 4.0, fill: ink }, grp);
      const lobeD = 'M 0.70 0.00 C 0.88 -0.02, 1.02 -0.10, 1.16 -0.26 C 1.32 -0.10, 1.54 -0.06, 1.80 -0.10 C 2.28 -0.18, 2.58 -0.54, 2.58 -1.04 C 2.58 -1.58, 2.22 -2.02, 1.66 -2.02 C 1.24 -2.02, 0.94 -1.78, 0.90 -1.38 C 0.88 -1.10, 1.06 -0.90, 1.30 -0.92 C 1.52 -0.94, 1.66 -1.12, 1.62 -1.34 C 1.58 -1.54, 1.40 -1.66, 1.22 -1.58 C 1.28 -1.76, 1.44 -1.84, 1.62 -1.84 C 1.94 -1.84, 2.12 -1.52, 2.12 -1.02 C 2.12 -0.52, 1.90 -0.24, 1.56 -0.24 C 1.36 -0.24, 1.18 -0.36, 1.06 -0.58 C 0.94 -0.40, 0.84 -0.22, 0.70 -0.04 Z';
      const wedgeD = 'M 0.70 -0.46 C 0.78 -0.22, 0.88 -0.08, 1.02 0.00 C 0.88 0.08, 0.78 0.22, 0.70 0.46 Z';
      el('path', { transform: `translate(0, ${f3(yCenter)})`, d: wedgeD, fill: ink, 'fill-rule': 'nonzero' }, grp);
      const upper = el('g', { transform: `translate(0, ${f3(yCenter)})` }, grp);
      el('path', { d: lobeD, fill: ink, 'fill-rule': 'nonzero' }, upper);
      el('circle', { cx: 1.26, cy: -1.34, r: 0.30, fill: ink }, upper);
      const lower = el('g', { transform: `translate(0, ${f3(yCenter)}) scale(1, -1)` }, grp);
      el('path', { d: lobeD, fill: ink, 'fill-rule': 'nonzero' }, lower);
      el('circle', { cx: 1.26, cy: -1.34, r: 0.30, fill: ink }, lower);
    },

    // 2b. Soprano C-Clef (centered on bottom line 1 = y 4.0)
    sopranoClef(g, xLeft, yStaffTop, ink) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})`, 'data-clef': 'soprano' }, g);
      this._drawCClef(grp, 4.0, ink);
    },

    // 2c. Mezzo-Soprano C-Clef (centered on line 2 = y 3.0)
    mezzoClef(g, xLeft, yStaffTop, ink) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})`, 'data-clef': 'mezzo' }, g);
      this._drawCClef(grp, 3.0, ink);
    },

    // 2d. Baritone C-Clef (centered on top line 5 = y 0.0)
    baritoneClef(g, xLeft, yStaffTop, ink) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})`, 'data-clef': 'baritone' }, g);
      this._drawCClef(grp, 0.0, ink);
    },

    // 3a. Alto C-Clef (centered on middle line 3 = y 2.0)
    altoClef(g, xLeft, yStaffTop, ink) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})`, 'data-clef': 'alto' }, g);
      this._drawCClef(grp, 2.0, ink);
    },

    // 3b. Neutral Percussion Clef (two vertical bars centered on middle line)
    percClef(g, xLeft, yStaffTop, ink) {
      const grp = el('g', { transform: `translate(${f3(xLeft + 0.35)}, ${f3(yStaffTop + 2.0)})`, 'data-clef': 'perc' }, g);
      el('rect', { x: 0.0, y: -1.0, width: 0.34, height: 2.0, fill: ink }, grp);
      el('rect', { x: 0.66, y: -1.0, width: 0.34, height: 2.0, fill: ink }, grp);
    },

    // 3. Tenor C-Clef (centered on line 4 = y 1.0)
    tenorClef(g, xLeft, yStaffTop, ink) {
      const grp = el('g', { transform: `translate(${f3(xLeft)}, ${f3(yStaffTop)})`, 'data-clef': 'tenor' }, g);
      this._drawCClef(grp, 1.0, ink);
    },

    // 4. All 5 Calligraphic Accidentals in `sp` (Wave 99: flattened single-path glyphs, zero <g> wrappers)
    accidental(g, type, x, y, ink) {
      if (type === 1) {
        el('path', { transform: `translate(${f3(x)}, ${f3(y)})`, d: ACC_SHARP_D, fill: ink, 'fill-rule': 'nonzero' }, g);
      } else if (type === -1) {
        el('path', { transform: `translate(${f3(x)}, ${f3(y)})`, d: ACC_FLAT_D, fill: ink, 'fill-rule': 'evenodd' }, g);
      } else if (type === 0) {
        el('path', { transform: `translate(${f3(x)}, ${f3(y)})`, d: ACC_NAT_D, fill: ink, 'fill-rule': 'nonzero' }, g);
      } else if (type === 2) {
        el('path', { transform: `translate(${f3(x)}, ${f3(y)})`, d: ACC_DBL_SHARP_D, fill: ink }, g);
      } else if (type === -2) {
        el('path', { transform: `translate(${f3(x - 0.26)}, ${f3(y)})`, d: ACC_DBL_FLAT_D, fill: ink, 'fill-rule': 'evenodd' }, g);
        el('path', { transform: `translate(${f3(x + 0.22)}, ${f3(y)})`, d: ACC_DBL_FLAT_D, fill: ink, 'fill-rule': 'evenodd' }, g);
      }
    },

    // 5. Mathematically Exact Tilted Noteheads (Wave 99: direct transform on shape, zero <g> wrapper for dur >= 1)
    notehead(g, baseDur, x, y, ink) {
      if (baseDur === 0) {
        // Breve (double whole note): whole notehead flanked by Gould double vertical bars
        const grp = el('g', { transform: `translate(${f3(x)}, ${f3(y)})`, 'data-notehead': 'breve' }, g);
        el('path', { class: 'notehead-shape', d: NH_WHOLE_D, fill: ink, 'fill-rule': 'evenodd' }, grp);
        el('rect', { x: -1.02, y: -0.74, width: 0.14, height: 1.48, fill: ink }, grp);
        el('rect', { x: 0.88, y: -0.74, width: 0.14, height: 1.48, fill: ink }, grp);
      } else if (baseDur === 1) {
        el('path', {
          class: 'notehead-shape',
          transform: `translate(${f3(x)}, ${f3(y)})`,
          d: NH_WHOLE_D,
          fill: ink, 'fill-rule': 'evenodd'
        }, g);
      } else if (baseDur === 2) {
        el('path', {
          class: 'notehead-shape',
          transform: `translate(${f3(x)}, ${f3(y)}) rotate(-22)`,
          d: NH_HALF_D,
          fill: ink, 'fill-rule': 'evenodd'
        }, g);
      } else {
        el('ellipse', {
          class: 'notehead-shape',
          cx: 0, cy: 0, rx: HEAD_SOLID.a, ry: HEAD_SOLID.b,
          transform: `translate(${f3(x)}, ${f3(y)}) rotate(-22)`,
          fill: ink
        }, g);
      }
    },

    // 6. Exact Beveled Tangent Stem Path (zero protruding corners, never pokes into hollow half)
    // stemDir = -1 (UP, toward smaller y), +1 (DOWN, toward larger y)
    stem(g, noteX, noteY, tipY, stemDir, baseDur, sw, ink) {
      const isHalf = baseDur === 2;
      const xMax = isHalf ? HEAD_HALF.xMax : HEAD_SOLID.xMax;
      const yTan = isHalf ? HEAD_HALF.yTan : HEAD_SOLID.yTan;
      const embed = isHalf ? 0.08 : 0.16;

      if (stemDir === -1) {
        // Stem UP on right edge
        const xOut = noteX + xMax;
        const xIn = xOut - sw;
        const yStartOut = noteY + yTan;
        const yStartIn = yStartOut + embed;
        el('path', {
          d: `M ${f3(xOut)} ${f3(yStartOut)} L ${f3(xOut)} ${f3(tipY)} L ${f3(xIn)} ${f3(tipY)} L ${f3(xIn)} ${f3(yStartIn)} Z`,
          fill: ink, 'fill-rule': 'nonzero'
        }, g);
        return xOut;
      } else {
        // Stem DOWN on left edge
        const xOut = noteX - xMax;
        const xIn = xOut + sw;
        const yStartOut = noteY - yTan;
        const yStartIn = yStartOut - embed;
        el('path', {
          d: `M ${f3(xOut)} ${f3(yStartOut)} L ${f3(xOut)} ${f3(tipY)} L ${f3(xIn)} ${f3(tipY)} L ${f3(xIn)} ${f3(yStartIn)} Z`,
          fill: ink, 'fill-rule': 'nonzero'
        }, g);
        return xOut;
      }
    },

    // 7. Refined Calligraphic Flags (Wave 99: merged single <path>, zero <g> wrapper)
    flag(g, baseDur, stemDir, xOut, tipY, sw, ink) {
      const xBase = stemDir === -1 ? (xOut - sw) : xOut;
      const syScale = stemDir === -1 ? 1 : -1;
      const d = baseDur >= 64 ? FLAG_D_64 : baseDur >= 32 ? FLAG_D_32 : baseDur >= 16 ? FLAG_D_16 : FLAG_D_8;
      el('path', {
        transform: `translate(${f3(xBase)}, ${f3(tipY)}) scale(1, ${syScale})`,
        d,
        fill: ink, 'fill-rule': 'nonzero'
      }, g);
    },

    // 8. Refined Calligraphic Rests in `sp` (Wave 99: direct placement, zero <g> wrapper)
    rest(g, baseDur, x, staffTop, ink, dotCount = 0) {
      const midY = staffTop + 2.0;
      if (baseDur === 0) {
        el('rect', { x: f3(x - 0.34), y: f3(midY - 1.0), width: 0.68, height: 1.0, fill: ink, 'data-rest': 'breve' }, g);
      } else if (baseDur === 1) {
        el('rect', { x: f3(x - 0.56), y: f3(midY - 1.0), width: 1.12, height: 0.46, fill: ink }, g);
      } else if (baseDur === 2) {
        el('rect', { x: f3(x - 0.56), y: f3(midY - 0.46), width: 1.12, height: 0.46, fill: ink }, g);
      } else if (baseDur === 4) {
        el('path', { transform: `translate(${f3(x)}, ${f3(midY)})`, d: REST_4_D, fill: ink, 'fill-rule': 'nonzero' }, g);
      } else if (baseDur === 8) {
        el('path', { transform: `translate(${f3(x)}, ${f3(midY)})`, d: REST_8_D, fill: ink, 'fill-rule': 'nonzero' }, g);
      } else {
        el('path', { transform: `translate(${f3(x)}, ${f3(midY)})`, d: REST_16_D, fill: ink, 'fill-rule': 'nonzero' }, g);
      }
      if (baseDur >= 32) {
        el('circle', { cx: f3(x - 0.44), cy: f3(midY + 0.72), r: 0.24, fill: ink }, g);
        el('line', { x1: f3(x - 0.42), y1: f3(midY + 0.72), x2: f3(x + 0.04), y2: f3(midY + 0.54), stroke: ink, 'stroke-width': 0.16 }, g);
      }
      if (baseDur >= 64) {
        el('circle', { cx: f3(x - 0.54), cy: f3(midY + 1.38), r: 0.22, fill: ink }, g);
        el('line', { x1: f3(x - 0.52), y1: f3(midY + 1.38), x2: f3(x - 0.08), y2: f3(midY + 1.22), stroke: ink, 'stroke-width': 0.15 }, g);
      }
      const nDots = typeof dotCount === 'number' ? dotCount : (dotCount ? 1 : 0);
      for (let di = 0; di < nDots; di++) {
        el('circle', { cx: f3(x + 0.92 + di * 0.48), cy: f3(midY - 0.5), r: 0.175, fill: ink }, g);
      }
    },

    // 9a. Orchestral Square Bracket with Gould Curved Tips in `sp`
    orchBracket(g, x, yTop, yBot, ink) {
      const bg = el('g', { 'data-orch-bracket': '1' }, g);
      el('rect', { x: f3(x - 0.56), y: f3(yTop - 0.16), width: 0.44, height: f3((yBot - yTop) + 0.32), fill: ink }, bg);
      el('path', {
        d: `M ${f3(x - 0.56)} ${f3(yTop - 0.16)} C ${f3(x + 0.12)} ${f3(yTop - 0.24)}, ${f3(x + 0.66)} ${f3(yTop - 0.62)}, ${f3(x + 0.96)} ${f3(yTop - 1.05)}
            C ${f3(x + 0.56)} ${f3(yTop - 0.32)}, ${f3(x + 0.10)} ${f3(yTop + 0.08)}, ${f3(x - 0.12)} ${f3(yTop + 0.14)} Z`,
        fill: ink
      }, bg);
      el('path', {
        d: `M ${f3(x - 0.56)} ${f3(yBot + 0.16)} C ${f3(x + 0.12)} ${f3(yBot + 0.24)}, ${f3(x + 0.66)} ${f3(yBot + 0.62)}, ${f3(x + 0.96)} ${f3(yBot + 1.05)}
            C ${f3(x + 0.56)} ${f3(yBot + 0.32)}, ${f3(x + 0.10)} ${f3(yBot - 0.08)}, ${f3(x - 0.12)} ${f3(yBot - 0.14)} Z`,
        fill: ink
      }, bg);
    },

    // 9. Curly Piano Grand-Staff Brace in `sp`
    pianoBrace(g, x, yTop, yBot, ink) {
      const h = Math.max(4, yBot - yTop);
      const mid = (yTop + yBot) * 0.5;
      const w = clamp(h * 0.095, 1.05, 1.55);
      const d = `M ${f3(x)} ${f3(yTop)}
                 C ${f3(x - w * 1.15)} ${f3(yTop + h * 0.14)}, ${f3(x - w * 0.22)} ${f3(mid - h * 0.14)}, ${f3(x - w)} ${f3(mid)}
                 C ${f3(x - w * 0.22)} ${f3(mid + h * 0.14)}, ${f3(x - w * 1.15)} ${f3(yBot - h * 0.14)}, ${f3(x)} ${f3(yBot)}
                 C ${f3(x - w * 0.72)} ${f3(yBot - h * 0.16)}, ${f3(x + w * 0.05)} ${f3(mid + h * 0.12)}, ${f3(x - w * 0.64)} ${f3(mid)}
                 C ${f3(x + w * 0.05)} ${f3(mid - h * 0.12)}, ${f3(x - w * 0.72)} ${f3(yTop + h * 0.16)}, ${f3(x)} ${f3(yTop)} Z`;
      el('path', { d, fill: ink, 'fill-rule': 'nonzero' }, g);
    },

    // 10. Tapered Crescent Cubic-Bézier Slur in `sp`
    taperedSlur(g, p0, p1, p2, p3, dir, ink, boost = 1.0) {
      const belly = 0.24 * boost * dir;
      const tip = 0.05 * boost * dir;
      const d = `M ${f3(p0.x)} ${f3(p0.y)}
                 C ${f3(p1.x)} ${f3(p1.y + belly)}, ${f3(p2.x)} ${f3(p2.y + belly)}, ${f3(p3.x)} ${f3(p3.y)}
                 C ${f3(p2.x)} ${f3(p2.y + tip)}, ${f3(p1.x)} ${f3(p1.y + tip)}, ${f3(p0.x)} ${f3(p0.y)} Z`;
      el('path', { d, fill: ink, 'fill-rule': 'nonzero' }, g);
    },

    // 11. Articulations in `sp`
    articulation(g, type, x, y, ink, boost = 1.0) {
      if (type === 'stac') {
        el('circle', { cx: x, cy: y, r: 0.19 * boost, fill: ink }, g);
      } else if (type === 'ten') {
        el('line', { x1: x - 0.40, y1: y, x2: x + 0.40, y2: y, stroke: ink, 'stroke-width': 0.20 * boost, 'stroke-linecap': 'round' }, g);
      } else if (type === 'acc') {
        const d = `M ${f3(x - 0.52)} ${f3(y - 0.30)} L ${f3(x + 0.52)} ${f3(y)} L ${f3(x - 0.52)} ${f3(y + 0.30)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.145 * boost, 'stroke-linejoin': 'miter' }, g);
      } else if (type === 'marc') {
        const d = `M ${f3(x - 0.36)} ${f3(y + 0.34)} L ${f3(x)} ${f3(y - 0.42)} L ${f3(x + 0.36)} ${f3(y + 0.34)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.16 * boost, 'stroke-linejoin': 'miter' }, g);
      } else if (type === 'port') {
        el('line', { x1: x - 0.48, y1: y - 0.20, x2: x + 0.48, y2: y - 0.20, stroke: ink, 'stroke-width': 0.15 * boost }, g);
        el('circle', { cx: x, cy: y + 0.22, r: 0.17 * boost, fill: ink }, g);
      } else if (type === 'ferm') {
        const d = `M ${f3(x - 0.90)} ${f3(y + 0.18)} C ${f3(x - 0.76)} ${f3(y - 0.90)}, ${f3(x + 0.76)} ${f3(y - 0.90)}, ${f3(x + 0.90)} ${f3(y + 0.18)}
                   C ${f3(x + 0.66)} ${f3(y - 0.52)}, ${f3(x - 0.66)} ${f3(y - 0.52)}, ${f3(x - 0.90)} ${f3(y + 0.18)} Z`;
        el('path', { d, fill: ink, 'fill-rule': 'nonzero' }, g);
        el('circle', { cx: x, cy: y - 0.10, r: 0.165, fill: ink }, g);
      } else if (type === 'sferm') {
        const d = `M ${f3(x - 0.78)} ${f3(y + 0.18)} L ${f3(x)} ${f3(y - 0.78)} L ${f3(x + 0.78)} ${f3(y + 0.18)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.18 * boost, 'stroke-linejoin': 'miter', 'stroke-linecap': 'round', 'data-articulation': 'sferm' }, g);
        el('circle', { cx: x, cy: y - 0.10, r: 0.15, fill: ink }, g);
      } else if (type === 'lferm') {
        const d = `M ${f3(x - 0.85)} ${f3(y + 0.18)} L ${f3(x - 0.85)} ${f3(y - 0.62)} L ${f3(x + 0.85)} ${f3(y - 0.62)} L ${f3(x + 0.85)} ${f3(y + 0.18)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.18 * boost, 'stroke-linejoin': 'miter', 'stroke-linecap': 'square', 'data-articulation': 'lferm' }, g);
        el('circle', { cx: x, cy: y - 0.12, r: 0.16, fill: ink }, g);
      } else if (type === 'snap') {
        el('circle', { cx: x, cy: y, r: 0.36, fill: 'none', stroke: ink, 'stroke-width': 0.14 * boost, 'data-articulation': 'snap' }, g);
        el('line', { x1: x, y1: y - 0.04, x2: x, y2: y - 0.62, stroke: ink, 'stroke-width': 0.14 * boost, 'stroke-linecap': 'round' }, g);
      } else if (type === 'tr') {
        el('text', {
          x: f3(x), y: f3(y + 0.30), 'text-anchor': 'middle',
          'font-family': 'Georgia, "Times New Roman", serif',
          'font-style': 'italic', 'font-weight': '700', 'font-size': 1.38, fill: ink
        }, g).textContent = 'tr';
      } else if (type === 'mord') {
        const d = `M ${f3(x - 0.66)} ${f3(y + 0.18)} L ${f3(x - 0.33)} ${f3(y - 0.28)} L ${f3(x)} ${f3(y + 0.18)} L ${f3(x + 0.33)} ${f3(y - 0.28)} L ${f3(x + 0.66)} ${f3(y + 0.18)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.16 * boost, 'stroke-linejoin': 'miter', 'stroke-linecap': 'round' }, g);
        el('line', { x1: f3(x), y1: f3(y - 0.48), x2: f3(x), y2: f3(y + 0.44), stroke: ink, 'stroke-width': 0.11 * boost }, g);
      } else if (type === 'turn') {
        const d = `M ${f3(x - 0.55)} ${f3(y + 0.20)} C ${f3(x - 0.55)} ${f3(y - 0.42)}, ${f3(x - 0.10)} ${f3(y - 0.38)}, ${f3(x)} ${f3(y)}
                   C ${f3(x + 0.10)} ${f3(y + 0.38)}, ${f3(x + 0.55)} ${f3(y + 0.42)}, ${f3(x + 0.55)} ${f3(y - 0.20)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.16 * boost, 'stroke-linecap': 'round' }, g);
      }
    }
  };

