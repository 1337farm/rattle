  class UrtextEngraver {
    constructor() {
      this.noteCoords = new Map();
      this.measureRects = [];
      this.noteHits = [];
      this.beatTimeline = [];
      this.pixelGuardStats = { checked: 0, nudged: 0, residualOverlaps: 0 };
      this.diagnostics = [];
      this.pageGuards = [];
      this.pageCount = 1;
      this.telemetry = { ms: 0, pages: 1, systems: 0, measures: 0, notes: 0, keyBadge: 'C Major' };
    }

    interpolateBeatPosition(beat) {
      const tl = this.beatTimeline;
      if (!tl || tl.length === 0) return null;
      let entry = tl[0];
      if (beat <= tl[0].startBeat) {
        entry = tl[0];
      } else if (beat >= tl[tl.length - 1].endBeat) {
        entry = tl[tl.length - 1];
      } else {
        let lo = 0, hi = tl.length - 1;
        while (lo <= hi) {
          const mid = (lo + hi) >> 1;
          const m = tl[mid];
          if (beat < m.startBeat) hi = mid - 1;
          else if (beat >= m.endBeat && mid < tl.length - 1) lo = mid + 1;
          else { entry = m; break; }
        }
      }
      const stops = entry.stops;
      let x = stops[0].x;
      if (beat <= stops[0].beat) {
        x = stops[0].x;
      } else if (beat >= stops[stops.length - 1].beat) {
        x = stops[stops.length - 1].x;
      } else {
        for (let i = 0; i < stops.length - 1; i++) {
          const a = stops[i], b = stops[i + 1];
          if (beat >= a.beat && beat <= b.beat) {
            const span = b.beat - a.beat;
            const t = span > 1e-9 ? (beat - a.beat) / span : 0;
            x = a.x + (b.x - a.x) * t;
            break;
          }
        }
      }
      return {
        x,
        yTop: entry.yTop,
        yBot: entry.yBot,
        sysIdx: entry.sysIdx,
        pageIdx: entry.pageIdx,
        pageH_sp: entry.pageH_sp,
        measureIdx: entry.measureIdx
      };
    }

    engrave(score, opts) {
      const t0 = performance.now();
      this.noteCoords.clear();
      this.measureRects = [];
      this.noteHits = [];
      this.beatTimeline = [];
      this.pixelGuardStats = { checked: 0, nudged: 0, residualOverlaps: 0 };
      this.diagnostics = [];
      this.pageGuards = [];

      // AST Rhythm & Notation Linter (runs before layout)
      if (score.meta.timeNum === 4 && score.meta.timeDen === 4) {
        const checkVoiceRests = (voice, vName) => {
          if (!voice) return;
          for (let mi = 0; mi < voice.measures.length; mi++) {
            let beatInBar = 0;
            for (const ev of voice.measures[mi]) {
              if (ev.isRest && !ev.isSpacer && ev.baseDur === 2 && ev.dotted && Math.abs(beatInBar) < 0.01) {
                this.diagnostics.push({
                  code: 'REST_MIDPOINT_44', severity: 'warn', pageIdx: 0, measure: mi + 1,
                  label: `${vName} m.${mi + 1}: dotted half rest crosses beat 3 in 4/4 (use r:2 r:4)`,
                  x: 0, y: 0, box: null, overlapPx: 0, layers: ['RHYTHM']
                });
              }
              beatInBar += ev.beats;
            }
          }
        };
        checkVoiceRests(score.v1, 'V1');
        checkVoiceRests(score.v1b, 'V1b');
        checkVoiceRests(score.v2, 'V2');
      }

      const {
        viewportWidth = 920,
        zoom = 1.0,
        guitarView = 'both',
        capo = 0,
        paperTheme = 'cream',
        overlays = { skylines: false, springs: false, beziers: false },
        activePage = 0,
        clefOverrides = {},
        partOverrides = {},
        fitOnePage = false
      } = opts;

      const pal = PAPER_THEMES[paperTheme] || PAPER_THEMES.cream;
      const ink = pal.ink;
      const staffColor = pal.staff;
      const mutedColor = pal.muted;
      const boost = pal.strokeBoost;
      const staffBoost = pal.staffBoost || boost;

      // Pure `sp` coordinate system: `sp` is only the physical px-per-sp display scale!
      const sp = 8.4 * zoom;
      const fitWide = Boolean(window.__urtextFitLandscape);
      const _preMultiPartDuo = Boolean(score.v2 && !score.v3 && !score.v4 && score.meta.clef !== 'grand' && score.meta.instrument !== 'piano' && (
        (Array.isArray(score.meta.parts) && score.meta.parts.length >= 2) ||
        (Array.isArray(score.meta.instruments) && score.meta.instruments.length >= 2) ||
        (Array.isArray(score.meta.clefs) && score.meta.clefs.length >= 2)
      ));
      const _preIsOrch = Boolean(score.v3 || score.v4 || _preMultiPartDuo);
      const _preIsGrand = !_preIsOrch && (score.meta.clef === 'grand' || (score.meta.instrument === 'piano' && score.v2));
      const _preSingleStaff = !_preIsOrch && !_preIsGrand;
      // Single-staff portrait export uses a narrower engraving width (~60-66 sp) so notes are
      // larger and a typical 16-24 bar part breaks into ~4 balanced systems across the page.
      const pageW_sp = fitOnePage
        ? (fitWide ? clamp(viewportWidth / sp, 175, 225) : (_preSingleStaff ? clamp(viewportWidth / sp, 68, 76) : clamp(viewportWidth / sp, 92, 128)))
        : clamp(viewportWidth / sp, 58, 114);
      const hasParts = Array.isArray(score.meta.parts) && score.meta.parts.length > 0;
      const hasSidePartLabels = !_preSingleStaff && hasParts;
      const marginX = hasSidePartLabels ? 8.8 : 5.4;
      const contentWidth = Math.max(42, pageW_sp - marginX - 5.4);
      const _INST_ABBR = {
        violin: 'Vln.', viola: 'Vla.', cello: 'Vc.', violoncello: 'Vc.',
        'double bass': 'Cb.', contrabass: 'Cb.', bassoon: 'Bsn.',
        flute: 'Fl.', oboe: 'Ob.', clarinet: 'Cl.', horn: 'Hn.',
        'french horn': 'Hn.', trumpet: 'Tpt.', trombone: 'Tbn.',
        piano: 'Pno.', guitar: 'Gtr.'
      };
      const formatPartLabel = (raw, shortForm = false) => {
        const s = String(raw || '').trim();
        if (!s || !shortForm) return s;
        const m = /^(violin|viola|cello|violoncello|double bass|contrabass|bassoon|flute|oboe|clarinet|french horn|horn|trumpet|trombone|piano|guitar)(\s+.*)?$/i.exec(s);
        if (!m) return s;
        const abbr = _INST_ABBR[m[1].toLowerCase()] || m[1];
        return m[2] ? (abbr + m[2]) : abbr;
      };
      const effectivePartNames = Array.from({ length: (_preIsOrch ? (score.v4 ? 4 : score.v3 ? 3 : 2) : 1) }, (_, si) =>
        (partOverrides && partOverrides[si]) ? String(partOverrides[si]) :
        (Array.isArray(score.meta.parts) && score.meta.parts[si]) ? String(score.meta.parts[si]) : ''
      );
      this.lastDefaultParts = Array.from({ length: effectivePartNames.length }, (_, si) =>
        (Array.isArray(score.meta.parts) && score.meta.parts[si]) ? String(score.meta.parts[si]) : ''
      );

      // Calibrated Urtext stroke weights in `sp` (separate staffBoost prevents dark-mode halation from washing out staff lines)
      const staffLineW = 0.105 * staffBoost;
      const ledgerLineW = 0.155 * staffBoost;
      const stemW = 0.115 * boost;
      const thinBarW = 0.14 * staffBoost;
      const finalBarW = 0.48 * boost;
      const beamThick = 0.46;
      const beamGap2 = 0.26;

      const isMultiPartDuo = Boolean(score.v2 && (
        (Array.isArray(score.meta.parts) && score.meta.parts.length >= 2) ||
        (Array.isArray(score.meta.instruments) && score.meta.instruments.length >= 2) ||
        (Array.isArray(score.meta.clefs) && score.meta.clefs.length >= 2)
      ));
      const isOrch = Boolean(score.v3 || score.v4 || isMultiPartDuo);
      const isGrand = !isOrch && (score.meta.clef === 'grand' || (score.meta.instrument === 'piano' && score.v2));
      const numStaves = score.v4 ? 4 : score.v3 ? 3 : ((isGrand || isOrch) ? 2 : 1);
      const defaultClefs = numStaves === 4 ? ['treble', 'treble', 'alto', 'bass']
        : numStaves === 3 ? ['treble', 'alto', 'bass']
        : numStaves === 2 ? ['treble', 'bass']
        : [score.meta.clef];
      const staffClefs = Array.from({ length: numStaves }, (_, si) =>
        (clefOverrides && clefOverrides[si]) ? clefOverrides[si] :
        (score.meta.clefs && score.meta.clefs[si]) ? score.meta.clefs[si] : defaultClefs[si]
      );
      this.lastStaffClefs = staffClefs.slice();
      this.lastDefaultClefs = Array.from({ length: numStaves }, (_, si) =>
        (score.meta.clefs && score.meta.clefs[si]) ? score.meta.clefs[si] : defaultClefs[si]
      );
      const isGuitar = !isOrch && score.meta.instrument === 'guitar';
      const showStd = !isGuitar || guitarView !== 'tab';
      const showTab = isGuitar && guitarView !== 'std';
      const keySig = score.meta.keySpec || KEY_SIGS.C;
      const measureBeats = score.meta.timeNum * (4 / score.meta.timeDen);

      if (isGuitar) solveGuitarFretting(score.v1.measures, capo);

      // Stem direction convention: -1 = UP (toward smaller y), +1 = DOWN (toward larger y)
      const pickStemDir = (positions) => {
        if (!positions.length) return -1;
        let maxPos = -Infinity, minPos = Infinity, sum = 0;
        for (const p of positions) {
          if (p > maxPos) maxPos = p;
          if (p < minPos) minPos = p;
          sum += p;
        }
        const upDist = maxPos - 4;
        const downDist = 4 - minPos;
        if (upDist > downDist) return 1;    // high notes -> stem DOWN (+1)
        if (downDist > upDist) return -1;   // low notes -> stem UP (-1)
        return (sum / positions.length) >= 4 ? 1 : -1;
      };

      const metricBeamBucket = (localBeat, tNum, tDen, has16) => {
        const b = localBeat + 1e-4;
        if (tDen === 8) {
          if (tNum % 3 === 0) return Math.floor(b / 1.5); // 3/8, 6/8, 9/8, 12/8 (3 eighths per beat)
          if (tNum === 5) return b < 1.5 ? 0 : 1;         // 5/8 = 3 + 2
          if (tNum === 7) return b < 1.5 ? 0 : (b < 2.5 ? 1 : 2); // 7/8 = 3 + 2 + 2
          if (tNum === 11) return b < 1.5 ? 0 : (b < 3.0 ? 1 : (b < 4.5 ? 2 : 3)); // 11/8 = 3+3+3+2
          return Math.floor(b);
        }
        if (has16) return Math.floor(b);
        if ((tNum === 4 && tDen === 4) || (tNum === 2 && tDen === 2)) return Math.floor(b / 2);
        return Math.floor(b);
      };

      const buildBeamGroups = (evs, tNum = score.meta.timeNum, tDen = score.meta.timeDen) => {
        const groups = [];
        let cur = [];
        const flush = () => { if (cur.length >= 2) groups.push(cur); cur = []; };

        for (const item of evs) {
          const ev = item.ev;
          const beamable = !ev.isRest && (ev.baseDur === 8 || ev.baseDur === 16 || ev.baseDur === 32 || ev.baseDur === 64);
          if (!beamable) { flush(); continue; }
          if (cur.length === 0) { cur.push(item); continue; }

          const prev = cur[cur.length - 1];
          const has16 = cur.some(x => x.ev.baseDur >= 16) || ev.baseDur >= 16;
          const sameSlurGroup = (prev.ev.slurId === ev.slurId);
          const prevArbId = prev.ev.arbTuplet ? prev.ev.arbTuplet.id : 0;
          const curArbId = ev.arbTuplet ? ev.arbTuplet.id : 0;
          const sameTuplet = (prev.ev.tuplet === ev.tuplet) && (prevArbId === curArbId);

          let sameBucket = false;
          if (sameSlurGroup && sameTuplet) {
            if (ev.tuplet === 3) {
              if (ev.baseDur === 16) {
                sameBucket = Math.floor((item.col.localBeat + 1e-4) * 2) === Math.floor((prev.col.localBeat + 1e-4) * 2);
              } else {
                sameBucket = Math.floor(item.col.localBeat + 1e-4) === Math.floor(prev.col.localBeat + 1e-4);
              }
            } else {
              sameBucket = metricBeamBucket(item.col.localBeat, tNum, tDen, has16) === metricBeamBucket(prev.col.localBeat, tNum, tDen, has16);
            }
          }
          if (sameBucket) cur.push(item);
          else { flush(); cur.push(item); }
        }
        flush();
        return groups;
      };

      // Hoisted outside PASS 1 measure loop to keep JS loop nesting <= 3
      const hasVoiceCollision = (evA, evB) => {
        if (!evA || evA.isRest || !evB || evB.isRest) return false;
        const h1 = evA.baseDur <= 2;
        const h2 = evB.baseDur <= 2;
        for (const n1 of evA.layoutNotes) {
          for (const n2 of evB.layoutNotes) {
            const dp = Math.abs(n1.pos - n2.pos);
            if (dp === 1 || (dp === 0 && (h1 !== h2 || evA.baseDur === 1 || evB.baseDur === 1))) {
              return true;
            }
          }
        }
        return false;
      };
      const packStaffAccidentals = (evs, col) => {
        const active = evs.filter(e => e && !e.isRest && e.layoutNotes && e.layoutNotes.length);
        if (!active.length) return;
        const sharedLeftEdge = Math.min(...active.map(e => (e.voiceDx || 0) + e.minNoteDx - (e.headHalfW || 0.62)));
        const accItems = [];
        for (const e of active) {
          e.accAnchorOffset = sharedLeftEdge;
          for (const it of e.layoutNotes) {
            if (it.drawAcc !== null) accItems.push(it);
          }
        }
        accItems.sort((a, b) => b.pos - a.pos);
        const accColLastPos = [];
        for (const it of accItems) {
          let placed = false;
          for (let c = 0; c < accColLastPos.length; c++) {
            if (accColLastPos[c] - it.pos >= 4) {
              it.accCol = c;
              accColLastPos[c] = it.pos;
              placed = true;
              break;
            }
          }
          if (!placed) {
            it.accCol = accColLastPos.length;
            accColLastPos.push(it.pos);
          }
        }
        const accWidth = accColLastPos.length > 0 ? (0.48 + accColLastPos.length * 0.96) : 0;
        let extraLeft = accWidth;
        for (const e of active) {
          let cursor = sharedLeftEdge - accWidth;
          if (e.articulation === 'arp' || e.articulation === 'arpUp' || e.articulation === 'arpDown') {
            e.arpOffset = cursor - 0.56;
            cursor -= 0.98;
            extraLeft = Math.max(extraLeft, -cursor + sharedLeftEdge);
          }
          if (e.layoutGraces && e.layoutGraces.length) {
            const gStep = 1.28;
            const gTotal = e.layoutGraces.length * gStep + 0.42;
            e.graceEndOffset = cursor - 0.52;
            cursor -= gTotal;
            extraLeft = Math.max(extraLeft, -cursor + sharedLeftEdge);
          }
          if (e.tsChange) {
            e.tsChangeOffset = cursor - 1.45;
            cursor -= 1.85;
            extraLeft = Math.max(extraLeft, -cursor + sharedLeftEdge);
          }
          if (e.keyChange && KEY_SIGS[e.keyChange]) {
            const ks = KEY_SIGS[e.keyChange];
            const kw = Math.max(1.1, ks.acc * 0.88 + 0.35);
            e.keyChangeOffset = cursor - kw - 0.15;
            cursor -= (kw + 0.35);
            extraLeft = Math.max(extraLeft, -cursor + sharedLeftEdge);
          }
          if (e.clefChange) {
            e.clefChangeOffset = cursor - 2.05;
            cursor -= 2.35;
            extraLeft = Math.max(extraLeft, -cursor + sharedLeftEdge);
          }
        }
        if (extraLeft > 0) {
          col.leftExtent = Math.max(col.leftExtent, -sharedLeftEdge + extraLeft);
        }
      };

      /* PASS 1: Synchronized Columns, Musical Beaming, Unified Stems & Pure-sp Extents */
      const measureModels = [];
      let totalNotes = 0;
      let prevBarAcc = [new Map(), new Map(), new Map(), new Map()];
      const activeClef = [staffClefs[0] || 'treble', staffClefs[1] || 'bass', staffClefs[2] || 'alto', staffClefs[3] || 'bass'];
      const activeOttava = [0, 0, 0, 0];
      let activeTimeNum = score.meta.timeNum;
      let activeTimeDen = score.meta.timeDen;

      const scoreHasPickup0 = (() => {
        const nom = (score.meta.timeNum || 4) * (4 / (score.meta.timeDen || 4));
        const vList = [score.v1, score.v1b, score.v2, score.v2b, score.v3, score.v4].filter(Boolean);
        if (!Number.isFinite(nom) || nom <= 0 || !vList.length) return false;
        let maxB = 0;
        for (const v of vList) {
          const evs0 = (v && v.measures && v.measures[0]) || [];
          if (evs0.length === 1 && evs0[0] && evs0[0].isRest && evs0[0].baseDur === 1 && !evs0[0].dotCount) return false;
          let s = 0;
          for (const ev of evs0) s += (ev && Number.isFinite(ev.beats) && ev.beats > 0 ? ev.beats : 0);
          if (s > maxB) maxB = s;
        }
        return maxB > 0 && maxB < nom - 1e-6;
      })();
      for (let mIdx = 0; mIdx < score.measureCount; mIdx++) {
        const mV1 = score.v1.measures[mIdx] || [];
        const mV1b = score.v1b ? (score.v1b.measures[mIdx] || []) : [];
        const mV2 = score.v2 ? (score.v2.measures[mIdx] || []) : [];
        const mV2b = score.v2b ? (score.v2b.measures[mIdx] || []) : [];
        const mV3 = score.v3 ? (score.v3.measures[mIdx] || []) : [];
        const mV4 = score.v4 ? (score.v4.measures[mIdx] || []) : [];

        const colMap = new Map();
        const addEvents = (evs, layerKey) => {
          let localBeat = 0;
          for (const ev of evs) {
            const key = Math.round(localBeat * 1000);
            if (!colMap.has(key)) {
              colMap.set(key, { localBeat, globalBeat: ev.beat, v1: null, v1b: null, v2: null, v2b: null, v3: null, v4: null, minDur: ev.beats });
            }
            const col = colMap.get(key);
            col[layerKey] = ev;
            col.minDur = Math.min(col.minDur, ev.beats);
            localBeat = Math.round((localBeat + ev.beats) * 1200) / 1200;
          }
          return localBeat;
        };
        const durV1 = addEvents(mV1, 'v1');
        const durV1b = score.v1b ? addEvents(mV1b, 'v1b') : 0;
        const durV2 = (isGrand || isOrch) ? addEvents(mV2, 'v2') : 0;
        const durV2b = ((isGrand || isOrch) && score.v2b) ? addEvents(mV2b, 'v2b') : 0;
        const durV3 = score.v3 ? addEvents(mV3, 'v3') : 0;
        const durV4 = score.v4 ? addEvents(mV4, 'v4') : 0;
        const actualMeasureBeats = Math.max(0.25, durV1, durV1b, durV2, durV2b, durV3, durV4) || measureBeats;

        const cols = Array.from(colMap.values()).sort((a, b) => a.localBeat - b.localBeat);
        const hasPolyV1 = cols.some(c => c.v1 && !c.v1.isSpacer) && cols.some(c => c.v1b && !c.v1b.isSpacer);
        const hasPolyV2 = cols.some(c => c.v2 && !c.v2.isSpacer) && cols.some(c => c.v2b && !c.v2b.isSpacer);

        const activeAcc = [new Map(), new Map(), new Map(), new Map()];
        const keyStepAcc = new Map();
        for (const st of keySig.steps) keyStepAcc.set(st, keySig.type);

        const initColEvent = (ev, accMap, prevMap, staffIdx, forcedStemDir = 0) => {
          if (!ev) return;
          if (ev.clefChange) activeClef[staffIdx] = ev.clefChange;
          if (ev.tsChange) {
            const tsUp = ev.tsChange.toUpperCase();
            if (tsUp === 'C') { activeTimeNum = 4; activeTimeDen = 4; }
            else if (tsUp === 'C/') { activeTimeNum = 2; activeTimeDen = 2; }
            else if (tsUp.includes('/')) {
              const [tn, td] = tsUp.split('/').map(v => parseInt(v, 10));
              if (tn > 0 && td > 0) { activeTimeNum = tn; activeTimeDen = td; }
            }
          }
          if (ev.keyChange && KEY_SIGS[ev.keyChange]) {
            const ks = KEY_SIGS[ev.keyChange];
            keyStepAcc.clear();
            for (const st of ks.steps) keyStepAcc.set(st, ks.type);
            ev.keyChangeSig = ks;
          }
          if (ev.ottava === '8va') activeOttava[staffIdx] = -7;
          else if (ev.ottava === '8vb') activeOttava[staffIdx] = 7;
          else if (ev.ottava === '15ma') activeOttava[staffIdx] = -14;
          else if (ev.ottava === '15mb') activeOttava[staffIdx] = 14;
          else if (ev.ottava === '8end') activeOttava[staffIdx] = 0;
          const ottShift = activeOttava[staffIdx];
          if (ev.ottavaEnd) activeOttava[staffIdx] = 0;
          const clef = activeClef[staffIdx];
          if (ev.isRest) return;
          totalNotes += ev.pitches.length;
          if (ev.graces && ev.graces.length) {
            ev.layoutGraces = ev.graces.map(g => {
              const p = g.pitch;
              const pos = diatonicToStaffPos(p.diatonic + ottShift, clef);
              const stepMod = ((p.diatonic % 7) + 7) % 7;
              const keyAcc = keyStepAcc.get(stepMod) || 0;
              const defAcc = accMap.has(p.diatonic) ? accMap.get(p.diatonic) : keyAcc;
              let drawAcc = null;
              if (p.acc !== defAcc) { drawAcc = p.acc; accMap.set(p.diatonic, p.acc); }
              return { pos, drawAcc, baseDur: g.baseDur };
            });
          } else {
            ev.layoutGraces = null;
          }
          const items = ev.pitches.map(p => {
            const pos = diatonicToStaffPos(p.diatonic + ottShift, clef);
            const stepMod = ((p.diatonic % 7) + 7) % 7;
            const keyAcc = keyStepAcc.get(stepMod) || 0;
            const hasCur = accMap.has(p.diatonic);
            const defaultAcc = hasCur ? accMap.get(p.diatonic) : keyAcc;
            let drawAcc = null;
            if (p.acc !== defaultAcc) {
              drawAcc = p.acc;
              accMap.set(p.diatonic, p.acc);
            } else if (!hasCur && prevMap.has(p.diatonic) && prevMap.get(p.diatonic) !== keyAcc && p.acc === keyAcc) {
              // Gould p.81 / LilyPond accidental-voice.ly: courtesy accidental across barline
              drawAcc = p.acc;
              accMap.set(p.diatonic, p.acc);
            } else if (ev.cautionary) {
              drawAcc = p.acc;
              accMap.set(p.diatonic, p.acc);
            }
            return { midi: p.midi, diatonic: p.diatonic, spelledName: p.spelledName, pos, drawAcc, dx: 0, accCol: 0 };
          });
          ev.layoutNotes = items;
          ev.stemDir = forcedStemDir !== 0 ? forcedStemDir : pickStemDir(items.map(it => it.pos));
          ev.isBeamed = false;
          ev.voiceDx = 0;
        };

        for (const col of cols) {
          initColEvent(col.v1, activeAcc[0], prevBarAcc[0], 0, hasPolyV1 ? -1 : 0);
          if (score.v1b) initColEvent(col.v1b, activeAcc[0], prevBarAcc[0], 0, hasPolyV1 ? 1 : 0);
          if (isGrand || isOrch) initColEvent(col.v2, activeAcc[1], prevBarAcc[1], 1, hasPolyV2 ? -1 : 0);
          if ((isGrand || isOrch) && score.v2b) initColEvent(col.v2b, activeAcc[1], prevBarAcc[1], 1, hasPolyV2 ? 1 : 0);
          if (score.v3) initColEvent(col.v3, activeAcc[2], prevBarAcc[2], 2, 0);
          if (score.v4) initColEvent(col.v4, activeAcc[3], prevBarAcc[3], 3, 0);
        }
        prevBarAcc = [activeAcc[0], activeAcc[1], activeAcc[2], activeAcc[3]];

        const beamGroupsByStaff = [[], [], [], [], [], []];
        const prepareStems = (slotIdx, layerKey, forcedStemDir = 0) => {
          const evs = cols.map(c => ({ col: c, ev: c[layerKey] })).filter(x => x.ev);
          const beamGroups = buildBeamGroups(evs, activeTimeNum, activeTimeDen);
          beamGroupsByStaff[slotIdx] = beamGroups;

          for (const grp of beamGroups) {
            const allPos = grp.flatMap(g => g.ev.layoutNotes.map(n => n.pos));
            const dir = forcedStemDir !== 0 ? forcedStemDir : pickStemDir(allPos);
            for (const g of grp) { g.ev.stemDir = dir; g.ev.isBeamed = true; }
          }

          if (forcedStemDir !== 0) return;

          // Unify stem directions inside single-measure slurs when comfortable
          const slurBuckets = new Map();
          for (const { ev } of evs) {
            if (!ev.isRest && ev.slurId !== null) {
              if (!slurBuckets.has(ev.slurId)) slurBuckets.set(ev.slurId, []);
              slurBuckets.get(ev.slurId).push(ev);
            }
          }
          for (const sEvs of slurBuckets.values()) {
            if (sEvs.length < 2) continue;
            if (new Set(sEvs.map(e => e.stemDir)).size <= 1) continue;
            const allPos = sEvs.flatMap(e => e.layoutNotes.map(n => n.pos));
            const minP = Math.min(...allPos), maxP = Math.max(...allPos);
            const unified = pickStemDir(allPos);
            if ((unified === 1 && minP >= 1) || (unified === -1 && maxP <= 7)) {
              for (const e of sEvs) e.stemDir = unified;
            }
          }
        };

        prepareStems(0, 'v1', hasPolyV1 ? -1 : 0);
        if (score.v1b) prepareStems(2, 'v1b', hasPolyV1 ? 1 : 0);
        if (isGrand || isOrch) prepareStems(1, 'v2', hasPolyV2 ? -1 : 0);
        if ((isGrand || isOrch) && score.v2b) prepareStems(5, 'v2b', hasPolyV2 ? 1 : 0);
        if (score.v3) prepareStems(3, 'v3', 0);
        if (score.v4) prepareStems(4, 'v4', 0);

        // Compute exact incompressible leftExtent & rightExtent in `sp`
        for (const col of cols) {
          col.leftExtent = 0.68;
          col.rightExtent = 0.68;

          // Gould polyphonic voice-collision resolution: same-column V1 (stem-up) vs V1b (stem-down)
          if (hasVoiceCollision(col.v1, col.v1b)) col.v1b.voiceDx = 1.12;

          const finalizeEv = (ev) => {
            if (!ev) return;
            if (ev.isRest) {
              if (ev.isSpacer) return;
              col.leftExtent = Math.max(col.leftExtent, 0.65);
              col.rightExtent = Math.max(col.rightExtent, ev.dotted ? 1.25 : 0.70);
              return;
            }

            const items = ev.layoutNotes;
            items.forEach(it => { it.dx = 0; });
            const xMax = ev.baseDur === 0 ? 1.02 : (ev.baseDur === 1 ? HEAD_WHOLE.rx : (ev.baseDur === 2 ? HEAD_HALF.xMax : HEAD_SOLID.xMax));
            const secondShift = ev.baseDur === 1 ? (2 * HEAD_WHOLE.rx - 0.08) : (2 * xMax - stemW); // Flush touch against opposite edge of stem!

            if (ev.stemDir === -1) {
              // Stem UP: upper note of a 2nd shifts right
              for (let i = 1; i < items.length; i++) {
                if (items[i].pos - items[i - 1].pos <= 1 && items[i - 1].dx === 0) items[i].dx = secondShift;
              }
            } else {
              // Stem DOWN: lower note of a 2nd shifts left
              for (let i = items.length - 2; i >= 0; i--) {
                if (items[i + 1].pos - items[i].pos <= 1 && items[i + 1].dx === 0) items[i].dx = -secondShift;
              }
            }

            const minNoteDx = Math.min(0, ...items.map(it => it.dx));
            const maxNoteDx = Math.max(0, ...items.map(it => it.dx));
            ev.minNoteDx = minNoteDx;
            ev.maxNoteDx = maxNoteDx;
            ev.headHalfW = xMax;

            const vDx = ev.voiceDx || 0;
            const leftEdge = vDx + minNoteDx - xMax;
            col.leftExtent = Math.max(col.leftExtent, -leftEdge);

            let rightNote = vDx + maxNoteDx + xMax;
            if (ev.dotted) rightNote += 0.38 + 0.36;
            if (!ev.isBeamed && ev.baseDur >= 8 && ev.stemDir === -1) {
              rightNote = Math.max(rightNote, vDx + xMax + 0.98);
            }
            col.rightExtent = Math.max(col.rightExtent, rightNote);
          };

          finalizeEv(col.v1);
          if (score.v1b) finalizeEv(col.v1b);
          if (hasVoiceCollision(col.v2, col.v2b)) col.v2b.voiceDx = 1.12;
          if (isGrand || isOrch) finalizeEv(col.v2);
          if ((isGrand || isOrch) && score.v2b) finalizeEv(col.v2b);
          if (score.v3) finalizeEv(col.v3);
          if (score.v4) finalizeEv(col.v4);
          packStaffAccidentals(score.v1b ? [col.v1, col.v1b] : [col.v1], col);
          if (isGrand || isOrch) packStaffAccidentals(score.v2b ? [col.v2, col.v2b] : [col.v2], col);
          if (score.v3) packStaffAccidentals([col.v3], col);
          if (score.v4) packStaffAccidentals([col.v4], col);
        }

        /* PASS 2: Audited Barline Margins & Incompressible Rods + Optical Springs (pure `sp`) */
        const mMeta = (score.measureMeta && score.measureMeta[mIdx]) || {};
        const leftPad = (cols.length > 0 ? (1.25 + cols[0].leftExtent) : 2.0) + (mMeta.startRepeat ? 1.85 : 0);
        const springs = [];
        let minMeasureW = leftPad;
        let idealMeasureW = leftPad;

        for (let i = 0; i < cols.length; i++) {
          const col = cols[i];
          const next = cols[i + 1];
          const dt = next
            ? Math.max(0.125, next.localBeat - col.localBeat)
            : Math.max(0.125, actualMeasureBeats - col.localBeat);

          const rod = next
            ? (col.rightExtent + next.leftExtent + 0.72)
            : (col.rightExtent + 0.85 + ((mMeta.endRepeat || mMeta.doubleBar) ? 1.05 : 0));

          const optical = 1.65 + 1.38 * Math.pow(dt / 0.25, 0.56);
          const ideal = Math.max(rod + 0.28, optical);

          springs.push({ rod, ideal, elastic: ideal - rod, dt });
          minMeasureW += rod;
          idealMeasureW += ideal;
        }

        if (cols.length === 0) { minMeasureW = 6.0; idealMeasureW = 8.0; }

        const startBeat = cols.length ? cols[0].globalBeat : 0;
        const endBeat = cols.length ? (startBeat + actualMeasureBeats) : startBeat;
        measureModels.push({
          mIdx, cols, springs, leftPad,
          minW: minMeasureW, idealW: idealMeasureW, elasticW: idealMeasureW - minMeasureW,
          beamGroupsByStaff, hasPolyV1, hasPolyV2, startBeat, endBeat
        });
      }

      /* PASS 3: Compact Publication-Grade Preamble & Knuth-Plass Line Breaking (pure `sp`) */
      const clefZoneW = 2.95; // Synchronized across staves (Treble 2.02, Bass+colon 2.73, Tenor 2.00)
      const calcPreamble = (isFirstSys) => {
        const clefX = marginX + 0.55;
        const clefRight = clefX + clefZoneW;
        const hasKey = keySig.acc > 0 && showStd;
        const accStep = keySig.type > 0 ? 0.85 : 0.78;
        const keyStartX = clefRight + 0.48;
        const keyRight = hasKey ? (keyStartX + (keySig.acc - 1) * accStep + 0.50) : clefRight;

        const timeStart = hasKey ? (keyRight + 0.62) : (clefRight + 0.68);
        const timeW = (isFirstSys && showStd) ? 1.55 : 0;
        const timeCenterX = timeStart + timeW * 0.5;
        const preEnd = (isFirstSys && showStd)
          ? (timeStart + timeW + 0.20)
          : (hasKey ? (keyRight + 0.25) : (clefRight + 0.25));

        return { clefX, keyStartX, accStep, timeStart, timeCenterX, width: preEnd - marginX };
      };

      const preFirst = calcPreamble(true);
      const preCont = calcPreamble(false);
      const N = measureModels.length;
      let prevBreak = urtextWasm.solveKnuthPlass(measureModels, contentWidth, preFirst.width, preCont.width);
      if (!prevBreak) {
        const dp = new Float64Array(N + 1).fill(Infinity);
        prevBreak = new Int32Array(N + 1).fill(0);
        dp[0] = 0;

        for (let i = 0; i < N; i++) {
          if (!Number.isFinite(dp[i])) continue;
          const availW = contentWidth - (i === 0 ? preFirst.width : preCont.width);
          let sumIdeal = 0, sumMin = 0;
          for (let j = i + 1; j <= N; j++) {
            sumIdeal += measureModels[j - 1].idealW;
            sumMin += measureModels[j - 1].minW;
            const isLast = (j === N);
            if (j > i + 1 && sumMin > availW * 0.96) break;
            const ratio = availW / Math.max(1, sumIdeal);
            if (j > i + 1 && ratio < 0.70) break;
            if (!isLast && ratio > 2.25) continue;

            const force = isLast && ratio > 1.15 ? 0 : (ratio - 1.0);
            const badness = force * force * 115 + (isLast ? 0 : 4.2);
            if (dp[i] + badness < dp[j]) {
              dp[j] = dp[i] + badness;
              prevBreak[j] = i;
            }
          }
        }
      }

      const systems = [];
      let cur = N;
      while (cur > 0) {
        const start = prevBreak[cur];
        systems.unshift({ start, end: cur, measures: measureModels.slice(start, cur) });
        cur = start;
      }

      /* SKYLINE-DRIVEN VERTICAL METRICS & PAGINATION (pure `sp`) */
      const staffH = 4.0;
      const tabSp = 1.38;
      const tabH = 5 * tabSp;

      const updateEvBounds = (ev, bounds) => {
        const artUpPad = (ev.articulation === 'ferm' || ev.articulation === 'sferm' || ev.articulation === 'lferm' || ev.articulation === 'tr' || ev.articulation === 'mord' || ev.articulation === 'turn') ? 2.4 : 0;
        const ottUpPad = (ev.ottava === '8va' || ev.ottava === '15ma') ? 2.2 : 0;
        const rehUpPad = (ev.rehearsal || ev.navMark || ev.exprText) ? 3.4 : 0;
        const fingUpPad = ev.fingering ? 1.5 : 0;
        const extraUp = Math.max(artUpPad + ottUpPad + fingUpPad, rehUpPad);
        for (const n of ev.layoutNotes) {
          const ny = (8 - n.pos) * 0.5;
          bounds.minY = Math.min(bounds.minY, ny - (ev.stemDir === -1 ? 3.6 : 0.9) - extraUp);
          bounds.maxY = Math.max(bounds.maxY, ny + (ev.stemDir === 1 ? 3.6 : 0.9));
        }
      };

      // Estimate per-system vertical bounds for skyline-driven spacing
      const estStaffBounds = (measures, staffIdx) => {
        const bounds = { minY: 0, maxY: staffH };
        for (const m of measures) {
          for (const col of m.cols) {
            const list = staffIdx === 0 ? [col.v1, col.v1b] : staffIdx === 1 ? [col.v2, col.v2b] : staffIdx === 2 ? [col.v3] : [col.v4];
            for (const ev of list) {
              if (!ev || ev.isRest) continue;
              updateEvBounds(ev, bounds);
            }
          }
        }
        return bounds;
      };

      systems.forEach((sys, sIdx) => {
        sys.sysIdx = sIdx;
        if (isOrch) {
          const bounds = Array.from({ length: numStaves }, (_, si) => estStaffBounds(sys.measures, si));
          sys.staffOffsets = [0];
          for (let si = 1; si < numStaves; si++) {
            const gap = Math.max(6.8, bounds[si - 1].maxY - bounds[si].minY + 3.0);
            sys.staffOffsets.push(sys.staffOffsets[si - 1] + staffH + gap);
          }
          sys.grandGap = sys.staffOffsets[1] - staffH;
          sys.topSky = bounds[0].minY;
          sys.botSky = sys.staffOffsets[numStaves - 1] + bounds[numStaves - 1].maxY;
          sys.blockH = sys.staffOffsets[numStaves - 1] + staffH;
        } else if (isGrand) {
          const b1 = estStaffBounds(sys.measures, 0);
          const b2 = estStaffBounds(sys.measures, 1);
          sys.grandGap = Math.max(8.6, b1.maxY - b2.minY + 4.4);
          sys.topSky = b1.minY;
          sys.botSky = staffH + sys.grandGap + b2.maxY;
          sys.blockH = staffH + sys.grandGap + staffH;
        } else if (isGuitar) {
          const b1 = estStaffBounds(sys.measures, 0);
          sys.guitarGap = Math.max(9.2, b1.maxY + 4.0);
          sys.topSky = showStd ? b1.minY : 0;
          sys.botSky = guitarView === 'both' ? (staffH + sys.guitarGap + tabH) : guitarView === 'tab' ? tabH : b1.maxY;
          sys.blockH = guitarView === 'both' ? (staffH + sys.guitarGap + tabH) : guitarView === 'tab' ? tabH : staffH;
        } else {
          const b1 = estStaffBounds(sys.measures, 0);
          sys.topSky = b1.minY;
          sys.botSky = b1.maxY;
          sys.blockH = staffH;
        }
      });

      const maxSystemsFirst = fitOnePage ? Math.max(1, systems.length) : (isOrch ? (numStaves >= 4 ? 1 : 2) : (isGrand ? 3 : 4));
      const maxSystemsCont = fitOnePage ? Math.max(1, systems.length) : (isOrch ? 2 : (isGrand ? 3 : 5));
      const pages = [];
      let pCursor = 0;
      while (pCursor < systems.length) {
        const limit = pages.length === 0 ? maxSystemsFirst : maxSystemsCont;
        pages.push(systems.slice(pCursor, pCursor + limit));
        pCursor += limit;
      }
      if (pages.length === 0) pages.push([]);
      this.pageCount = pages.length;
      const clampedActivePage = clamp(activePage, 0, pages.length - 1);

      const container = opts.targetContainer || document.getElementById('pages-container');
      const frag = document.createDocumentFragment();

      const renderedNotesById = new Map();
      const renderedNotesByStaff = new Map();
      const systemBounds = new Map();
      const pageOverlayLayers = [];
      const pageSlurLayers = [];
      const pageSvgs = [];
      const pageGuards = [];
      const deferredTempoTasks = [];
      const deferredMeasNumTasks = [];
      const deferredVoltaTasks = [];
      const deferredRehTasks = [];
      const deferredPedalTasks = [];
      const deferredOttavaTasks = [];
      const deferredNavTasks = [];
      const deferredGlissTasks = [];
      const deferredLyricTasks = [];
      const deferredExprTasks = [];
      const deferredChordTasks = [];
      const deferredFbTasks = [];
      const deferredBarreTasks = [];
      const deferredPedLineTasks = [];
      const deferredTrillSpanTasks = [];
      const deferredTextSpanTasks = [];
      const deferredArbTupletTasks = [];
      const deferredStickTasks = [];
      const deferredMalletTasks = [];
      const deferredPercChangeTasks = [];
      const deferredAleaBoxTasks = [];
      const deferredNestedTupletTasks = [];
      const deferredHarpEnhTasks = [];
      const deferredDivisiTasks = [];
      const deferredTransPartTasks = [];
      const deferredTimeBracketTasks = [];
      const deferredPageTurnTasks = [];
      const deferredGridTasks = [];
      const deferredHarpTasks = [];
      const deferredMarkTasks = [];
      const deferredTupletTasks = [];
      const tripletStreakByVoice = new Map();

      const KEY_SIG_POS = {
        treble:    { s: [8, 5, 9, 6, 3, 7, 4], f: [4, 7, 3, 6, 2, 5, 1] },
        treble8va: { s: [8, 5, 9, 6, 3, 7, 4], f: [4, 7, 3, 6, 2, 5, 1] },
        treble8vb: { s: [8, 5, 9, 6, 3, 7, 4], f: [4, 7, 3, 6, 2, 5, 1] },
        bass:      { s: [6, 3, 7, 4, 1, 5, 2], f: [2, 5, 1, 4, 0, 3, -1] },
        bass8vb:   { s: [6, 3, 7, 4, 1, 5, 2], f: [2, 5, 1, 4, 0, 3, -1] },
        alto:      { s: [7, 4, 8, 5, 2, 6, 3], f: [3, 6, 2, 5, 1, 4, 0] },
        tenor:     { s: [2, 6, 3, 7, 4, 8, 5], f: [5, 8, 4, 7, 3, 6, 2] },
        soprano:   { s: [3, 7, 4, 8, 5, 2, 6], f: [6, 2, 5, 1, 4, 0, 3] },
        mezzo:     { s: [5, 2, 6, 3, 7, 4, 1], f: [8, 4, 7, 3, 6, 2, 5] },
        baritone:  { s: [4, 1, 5, 2, 6, 3, 7], f: [7, 3, 6, 2, 5, 1, 4] }
      };
      const keyPosForClef = (clef, type, idx) => {
        const entry = KEY_SIG_POS[clef] || KEY_SIG_POS.treble;
        return (type > 0 ? entry.s : entry.f)[idx];
      };

      pages.forEach((pageSystems, pageIdx) => {
        const sheet = document.createElement('div');
        sheet.className = pageIdx === clampedActivePage ? 'paper-sheet active-page' : 'paper-sheet';
        sheet.setAttribute('data-page', String(pageIdx));
        frag.appendChild(sheet);

        // Compute exact skyline-driven Y positions for each system on this page (in `sp`)
        const headerBottom = pageIdx === 0 ? ((fitOnePage && !fitWide) ? (score.meta.subtitle ? 9.6 : 7.8) : (score.meta.subtitle ? 11.2 : 9.4)) : 4.2;
        const sysYs = [];
        let cursorY = 0;
        pageSystems.forEach((sys, localIdx) => {
          if (localIdx === 0) {
            cursorY = pageIdx === 0
              ? Math.max(headerBottom + 4.4, headerBottom + 2.4 - sys.topSky)
              : Math.max(headerBottom + 4.4, headerBottom + 2.8 - sys.topSky);
          } else {
            const prev = pageSystems[localIdx - 1];
            // LilyPond-aligned system-system-spacing: basic-distance ~12 sp (for 1-staff),
            // minimum-distance ~8 sp, skyline padding >= 1 sp (here +4.4 covers staff-ref clearance).
            const _baseSysDist = (fitOnePage && !fitWide && _preSingleStaff) ? 12.0 : 8.6;
            const gap = Math.max(_baseSysDist, prev.botSky - sys.topSky + 4.4);
            cursorY = sysYs[localIdx - 1] + gap;
          }
          sysYs.push(cursorY);
        });

        const lastSys = pageSystems[pageSystems.length - 1];
        const _naturalH = lastSys
          ? Math.max(66, sysYs[sysYs.length - 1] + lastSys.botSky + 6.5)
          : 66;
        let pageH_sp = _naturalH;
        // LilyPond-aligned portrait pagination heuristic (ragged-last-bottom):
        // - Always anchor pageH_sp to at least the true Letter printable ratio so the
        //   page-number footer rests at the bottom margin rather than mid-page.
        // - Only justify inter-system gaps when the page is already >= 70% full; even
        //   then cap stretchability to <= 3.0 sp per gap so staves never drift apart.
        if (fitOnePage && !fitWide && lastSys && pageSystems.length >= 2) {
          const _targetPortraitH = pageW_sp * (10.2 / 7.8);
          if (_targetPortraitH > _naturalH) {
            const _fillRatio = _naturalH / _targetPortraitH;
            if (_fillRatio >= 0.70) {
              const _extra = _targetPortraitH - _naturalH;
              const _gaps = pageSystems.length - 1;
              const _perGap = Math.min(_gaps > 0 ? _extra / _gaps : 0, 3.0);
              for (let _li = 1; _li < sysYs.length; _li++) {
                sysYs[_li] += _perGap * _li;
              }
            }
            pageH_sp = _targetPortraitH;
          }
        }

        // Pure `sp`-unit viewBox with geometricPrecision (zero pixel edges!)
        const svg = document.createElementNS(SVG_NS, 'svg');
        svg.setAttribute('class', 'page-svg');
        svg.setAttribute('xmlns', SVG_NS);
        svg.setAttribute('viewBox', `0 0 ${f3(pageW_sp)} ${f3(pageH_sp)}`);
        svg.setAttribute('width', String(Math.round(pageW_sp * sp)));
        svg.setAttribute('height', String(Math.round(pageH_sp * sp)));
        svg.setAttribute('shape-rendering', 'geometricPrecision');
        svg.setAttribute('data-page', String(pageIdx));
        sheet.appendChild(svg);
        pageSvgs.push(svg);

        // Subtle SVG paper grain for Hand-Inked Manuscript theme (strictly non-interactive background)
        if (pal.hasGrain) {
          const defs = el('defs', {}, svg);
          const flt = el('filter', { id: `grain-${pageIdx}`, x: '0%', y: '0%', width: '100%', height: '100%' }, defs);
          el('feTurbulence', { type: 'fractalNoise', baseFrequency: '0.75', numOctaves: '2', result: 'noise' }, flt);
          el('feColorMatrix', { type: 'saturate', values: '0', in: 'noise', result: 'mono' }, flt);
          el('feComponentTransfer', { in: 'mono', result: 'soft' }, flt);
          const bgLayer = el('g', { class: 'svg-noninteractive' }, svg);
          el('rect', { x: 0, y: 0, width: pageW_sp, height: pageH_sp, fill: pal.bg }, bgLayer);
          el('rect', { x: 0, y: 0, width: pageW_sp, height: pageH_sp, fill: '#8a7356', opacity: '0.045', filter: `url(#grain-${pageIdx})` }, bgLayer);
        }

        if (!this._pgPool) this._pgPool = [];
        const _pgNeed = Math.max(1, Math.ceil(pageW_sp * 4)) * Math.max(1, Math.ceil(pageH_sp * 4));
        let _pgBuf = this._pgPool[pageIdx];
        if (!_pgBuf || _pgBuf.length < _pgNeed) {
          _pgBuf = new Uint16Array(_pgNeed);
          this._pgPool[pageIdx] = _pgBuf;
        }
        const pageGuard = new PagePixelGuard(pageW_sp, pageH_sp, 4, _pgBuf);
        pageGuards.push(pageGuard);

        // Refined Urtext Title Block (Page 1) & Running Header (Pages 2+) — auto-fit for narrow/mobile viewports
        const maxHeaderW = Math.max(16, pageW_sp - marginX * 2);
        const fitTextSize = (txt, baseSize, bold) => {
          const estW = String(txt || '').length * baseSize * (bold ? 0.62 : 0.56);
          if (estW <= maxHeaderW || estW <= 0) return baseSize;
          return Math.max(0.95, +(baseSize * (maxHeaderW / estW)).toFixed(3));
        };
        const headerG = el('g', { class: 'svg-noninteractive' }, svg);
        if (pageIdx === 0) {
          const rawTitle = score.meta.title || '';
          const titleSingleSize = fitTextSize(rawTitle, 3.0, true);
          const _titleY = (fitOnePage && !fitWide) ? 3.4 : 5.0;
          let titleBottomY = _titleY;
          if (titleSingleSize < 1.75 && rawTitle.includes(' ')) {
            // Wrap long title cleanly across 2 balanced centered lines on narrow mobile screens
            const words = rawTitle.split(/\s+/);
            let splitAt = Math.max(1, Math.floor(words.length / 2));
            let bestDiff = Infinity;
            for (let k = 1; k < words.length; k++) {
              const l1 = words.slice(0, k).join(' ').length;
              const l2 = words.slice(k).join(' ').length;
              const d = Math.abs(l1 - l2);
              if (d < bestDiff) { bestDiff = d; splitAt = k; }
            }
            const line1 = words.slice(0, splitAt).join(' ');
            const line2 = words.slice(splitAt).join(' ');
            const wrapSize = Math.min(2.0, fitTextSize(line1, 2.0, true), fitTextSize(line2, 2.0, true));
            const y1 = 2.65;
            const y2 = +(y1 + wrapSize * 1.08).toFixed(3);
            titleBottomY = y2;
            const t1 = el('text', {
              x: pageW_sp * 0.5, y: y1, 'text-anchor': 'middle',
              'font-family': 'Georgia, "Palatino Linotype", serif',
              'font-size': wrapSize, 'font-weight': '600', 'letter-spacing': '0.02', fill: ink
            }, headerG);
            t1.textContent = line1;
            const t2 = el('text', {
              x: pageW_sp * 0.5, y: y2, 'text-anchor': 'middle',
              'font-family': 'Georgia, "Palatino Linotype", serif',
              'font-size': wrapSize, 'font-weight': '600', 'letter-spacing': '0.02', fill: ink
            }, headerG);
            t2.textContent = line2;
            const b1 = PagePixelGuard.textOutlineBox(line1, pageW_sp * 0.5, y1, wrapSize, 'middle', true);
            const b2 = PagePixelGuard.textOutlineBox(line2, pageW_sp * 0.5, y2, wrapSize, 'middle', true);
            pageGuard.addRect(b1.x0, b1.y0, b1.x1, b1.y1, 'header');
            pageGuard.addRect(b2.x0, b2.y0, b2.x1, b2.y1, 'header');
          } else {
            el('text', {
              x: pageW_sp * 0.5, y: _titleY, 'text-anchor': 'middle',
              'font-family': 'Georgia, "Palatino Linotype", serif',
              'font-size': titleSingleSize, 'font-weight': '600', 'letter-spacing': '0.03', fill: ink
            }, headerG).textContent = rawTitle;
            const tBox = PagePixelGuard.textOutlineBox(rawTitle, pageW_sp * 0.5, _titleY, titleSingleSize, 'middle', true);
            pageGuard.addRect(tBox.x0, tBox.y0, tBox.x1, tBox.y1, 'header');
          }

          let subY = titleBottomY;
          if (score.meta.subtitle) {
            const subSize = fitTextSize(score.meta.subtitle, 1.45, false);
            subY = Math.min(7.1, +(titleBottomY + Math.max(1.75, subSize * 1.45)).toFixed(3));
            el('text', {
              x: pageW_sp * 0.5, y: subY, 'text-anchor': 'middle',
              'font-family': 'Georgia, "Palatino Linotype", serif',
              'font-size': subSize, 'font-style': 'italic', fill: mutedColor
            }, headerG).textContent = score.meta.subtitle;
            const sBox = PagePixelGuard.textOutlineBox(score.meta.subtitle, pageW_sp * 0.5, subY, subSize, 'middle', false);
            pageGuard.addRect(sBox.x0, sBox.y0, sBox.x1, sBox.y1, 'header');
          }

          const compY = score.meta.composer
            ? Math.min(9.4, +(subY + Math.max(1.85, fitTextSize(score.meta.composer, 1.45, false) * 1.59)).toFixed(3))
            : Math.min(9.4, +(subY + 1.85).toFixed(3));
          if (score.meta.composer) {
            const compSize = fitTextSize(score.meta.composer, 1.45, false);
            el('text', {
              x: pageW_sp - marginX, y: compY, 'text-anchor': 'end',
              'font-family': 'Georgia, "Palatino Linotype", serif',
              'font-size': compSize, fill: ink
            }, headerG).textContent = score.meta.composer;
            const cBox = PagePixelGuard.textOutlineBox(score.meta.composer, pageW_sp - marginX, compY, compSize, 'end', false);
            pageGuard.addRect(cBox.x0, cBox.y0, cBox.x1, cBox.y1, 'header');
          }
          // Standard single-staff extracted part header: instrument/part name left-aligned above system 1
          if (_preSingleStaff && effectivePartNames[0]) {
            const pHeader = effectivePartNames[0];
            const pSize = fitTextSize(pHeader, 1.65, true);
            el('text', {
              x: marginX, y: compY, 'text-anchor': 'start',
              'font-family': 'Georgia, "Palatino Linotype", serif',
              'font-size': pSize, 'font-weight': '600', fill: ink, 'data-part-name': pHeader
            }, headerG).textContent = pHeader;
            const pBox = PagePixelGuard.textOutlineBox(pHeader, marginX, compY, pSize, 'start', true);
            pageGuard.addRect(pBox.x0, pBox.y0, pBox.x1, pBox.y1, 'header');
          }

          // Defer Tempo & Character until PASS 7 (after all notes, beams & slurs are rasterized in pageGuard!)
          const sys1Y = sysYs[0] || 15.6;
          const sys1Top = pageSystems[0] ? pageSystems[0].topSky : -2.4;
          const preferredTempoY = Math.min(sys1Y - 2.3, sys1Y + sys1Top - 1.1);
          deferredTempoTasks.push({
            pageIdx,
            parent: headerG,
            x: marginX + preFirst.timeStart - 0.35,
            preferredY: preferredTempoY,
            minY: subY + 0.9,
            maxY: sys1Y - 0.6,
            tempoText: String(score.meta.tempoText || ''),
            tempoValue: score.meta.tempo,
            text: `${score.meta.tempoText}  (♩ = ${score.meta.tempo})`
          });
        } else {
          el('text', {
            x: marginX, y: 2.8,
            'font-family': 'Georgia, "Palatino Linotype", serif',
            'font-size': fitTextSize(score.meta.title, 1.25, false), 'font-style': 'italic', fill: mutedColor
          }, headerG).textContent = score.meta.title;
        }

        // Page Number Footer
        el('text', {
          x: pageW_sp * 0.5, y: pageH_sp - 2.0, 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.25, fill: mutedColor
        }, headerG).textContent = `— ${pageIdx + 1} / ${pages.length} —`;

        // Strict back-to-front z-order layers:
        // 1. notationLayer   (staves, clefs, beams, barlines, rests, dynamics — pointer-events: none)
        // 2. slurLayer       (cubic-Bézier slurs — pointer-events: none)
        // 3. noteLayer       (interactive noteheads + generous hit targets — strictly ON TOP of measures/slurs!)
        // 4. overlayLayer    (debug skylines/springs/beziers — pointer-events: none)
        // 5. cursorLayer     (playhead bar — strictly ON TOP, pointer-events: none)
        const notationLayer = el('g', { class: 'notation-layer svg-noninteractive' }, svg);
        const slurLayer = el('g', { class: 'slur-layer svg-noninteractive' }, svg);
        pageSlurLayers.push(slurLayer);
        const noteLayer = el('g', { class: 'note-hit-layer' }, svg);
        const overlayLayer = el('g', { class: 'engraving-overlays svg-noninteractive' }, svg);
        pageOverlayLayers.push(overlayLayer);
        const cursorLayer = el('g', { class: 'playhead-layer svg-noninteractive' }, svg);

        pageSystems.forEach((sys, localSysIdx) => {
          const sysIdx = sys.sysIdx;
          const sysG = el('g', { class: 'system-group' }, notationLayer);
          const yTop = sysYs[localSysIdx];
          const isFirst = sysIdx === 0;
          const isLast = sysIdx === systems.length - 1;
          const pre = isFirst ? preFirst : preCont;
          const availW = contentWidth - pre.width;

          const sumMin = sys.measures.reduce((s, m) => s + m.minW, 0);
          const sumIdeal = sys.measures.reduce((s, m) => s + m.idealW, 0);
          const sumElastic = Math.max(0.001, sumIdeal - sumMin);

          // Final/Sparse System Justification Audit: never over-stretch short closing lines (< 68%)
          const sparseLast = isLast && (sumIdeal < availW * 0.68);
          let rodScale = 1.0, springScale = 1.0;
          let sysEndX = marginX + contentWidth;

          if (sparseLast) {
            const cappedW = Math.min(availW, sumIdeal * 1.12);
            springScale = (cappedW - sumMin) / sumElastic;
            sysEndX = marginX + pre.width + cappedW;
          } else {
            if (availW >= sumMin) springScale = (availW - sumMin) / sumElastic;
            else { rodScale = availW / Math.max(1, sumMin); springScale = 0; }
            sysEndX = marginX + contentWidth;
          }

          const yStaff1 = yTop;
          const yStaves = isOrch
            ? sys.staffOffsets.map(off => yTop + off)
            : [yTop, isGrand ? (yTop + staffH + sys.grandGap) : (isGuitar && guitarView === 'both' ? (yTop + staffH + sys.guitarGap) : yTop)];
          const yStaff2 = yStaves[1];

          for (let si = 0; si < numStaves; si++) {
            systemBounds.set(`${sysIdx}_${si}`, { startX: marginX + pre.width, endX: sysEndX, pageIdx });
          }

          // Wave 97: Batch system staff lines, join bars & barlines into 1 <path> per (stroke, width)
          const createLineBatcher = () => {
            const groups = new Map();
            return {
              add(x1, y1, x2, y2, stroke, width) {
                const key = stroke + '|' + width;
                let g = groups.get(key);
                if (!g) { g = { stroke, width, d: '' }; groups.set(key, g); }
                g.d += 'M' + f3(x1) + ' ' + f3(y1) + 'L' + f3(x2) + ' ' + f3(y2);
              },
              flush(parent) {
                for (const g of groups.values()) {
                  el('path', { d: g.d, fill: 'none', stroke: g.stroke, 'stroke-width': g.width }, parent);
                }
                groups.clear();
              }
            };
          };
          // Wave 100: Batch plain beams & beamed stems into 1 <path fill="..." fill-rule="nonzero"> per fill per system
          const createFillBatcher = () => {
            const groups = new Map();
            return {
              addQuad(x0, y0, x1, y1, x2, y2, x3, y3, fill, isBeam = false) {
                let g = groups.get(fill);
                if (!g) { g = { d: '', beams: 0 }; groups.set(fill, g); }
                // Enforce consistent CW winding so overlapping stems & beams never cancel under nonzero fill-rule
                const cross = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
                if (cross < 0) {
                  g.d += 'M' + f3(x0) + ' ' + f3(y0) + 'L' + f3(x3) + ' ' + f3(y3) + 'L' + f3(x2) + ' ' + f3(y2) + 'L' + f3(x1) + ' ' + f3(y1) + 'Z';
                } else {
                  g.d += 'M' + f3(x0) + ' ' + f3(y0) + 'L' + f3(x1) + ' ' + f3(y1) + 'L' + f3(x2) + ' ' + f3(y2) + 'L' + f3(x3) + ' ' + f3(y3) + 'Z';
                }
                if (isBeam) g.beams++;
              },
              addStem(noteX, noteY, tipY, stemDir, baseDur, sw, fill) {
                const isHalf = baseDur === 2;
                const xMax = isHalf ? HEAD_HALF.xMax : HEAD_SOLID.xMax;
                const yTan = isHalf ? HEAD_HALF.yTan : HEAD_SOLID.yTan;
                const embed = isHalf ? 0.08 : 0.16;
                if (stemDir === -1) {
                  const xOut = noteX + xMax, xIn = xOut - sw;
                  const yStartOut = noteY + yTan, yStartIn = yStartOut + embed;
                  this.addQuad(xOut, yStartOut, xOut, tipY, xIn, tipY, xIn, yStartIn, fill);
                  return xOut;
                } else {
                  const xOut = noteX - xMax, xIn = xOut + sw;
                  const yStartOut = noteY - yTan, yStartIn = yStartOut - embed;
                  this.addQuad(xOut, yStartOut, xOut, tipY, xIn, tipY, xIn, yStartIn, fill);
                  return xOut;
                }
              },
              flush(parent) {
                for (const [fill, g] of groups) {
                  const attrs = { d: g.d, fill, 'fill-rule': 'nonzero' };
                  if (g.beams > 0) attrs['data-beam-count'] = String(g.beams);
                  el('path', attrs, parent);
                }
                groups.clear();
              }
            };
          };
          const staffLineBatch = createLineBatcher();
          const barLineBatch = createLineBatcher();
          const sysFillBatch = createFillBatcher();

          // Draw Staff Lines & stamp into direct pixel guard
          const drawFiveLineStaff = (sy, clefName = score.meta.clef) => {
            if (clefName === 'perc1') {
              el('line', { x1: marginX, y1: sy + 2, x2: sysEndX, y2: sy + 2, stroke: staffColor, 'stroke-width': staffLineW * 1.15, 'data-staff': 'perc1' }, sysG);
              pageGuard.addSegment(marginX, sy + 2, sysEndX, sy + 2, staffLineW * 0.5, 'staff');
              return;
            }
            for (let l = 0; l < 5; l++) {
              staffLineBatch.add(marginX, sy + l, sysEndX, sy + l, staffColor, staffLineW);
              pageGuard.addSegment(marginX, sy + l, sysEndX, sy + l, staffLineW * 0.5, 'staff');
            }
          };

          if (isOrch) {
            for (let si = 0; si < numStaves; si++) drawFiveLineStaff(yStaves[si], staffClefs[si]);
            const topY0 = yStaves[0], botY0 = yStaves[numStaves - 1] + staffH;
            staffLineBatch.add(marginX, topY0, marginX, botY0, staffColor, thinBarW);
            if (Array.isArray(score.meta.groups) && score.meta.groups.length > 0) {
              for (const g of score.meta.groups) {
                if (g.start < 0 || g.end >= numStaves || g.start > g.end) continue;
                const gy0 = yStaves[g.start], gy1 = yStaves[g.end] + staffH;
                if (g.kind === 'brace') {
                  GLYPHS.pianoBrace(sysG, marginX - 0.35, gy0, gy1, ink);
                } else if (g.kind === 'sub') {
                  const sbg = el('g', { 'data-sub-bracket': '1' }, sysG);
                  el('path', {
                    d: `M ${f3(marginX - 0.15)} ${f3(gy0)} L ${f3(marginX - 0.85)} ${f3(gy0)} L ${f3(marginX - 0.85)} ${f3(gy1)} L ${f3(marginX - 0.15)} ${f3(gy1)}`,
                    fill: 'none', stroke: ink, 'stroke-width': 0.22
                  }, sbg);
                } else {
                  GLYPHS.orchBracket(sysG, marginX - 0.55, gy0, gy1, ink);
                }
              }
            } else {
              GLYPHS.orchBracket(sysG, marginX - 0.55, topY0, botY0, ink);
            }
            if (hasSidePartLabels) {
              const _isFirstSys = (sys.sysIdx === 0);
              for (let si = 0; si < numStaves; si++) {
                const fullLbl = effectivePartNames[si] || '';
                if (!fullLbl) continue;
                const pLbl = _isFirstSys ? fullLbl : formatPartLabel(fullLbl, true);
                el('text', {
                  x: f3(marginX - 1.55), y: f3(yStaves[si] + 2.42), 'text-anchor': 'end',
                  'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 1.25, 'font-weight': '600',
                  fill: ink, 'data-part-name': fullLbl
                }, sysG).textContent = pLbl;
              }
            }
          } else if (showStd) drawFiveLineStaff(yStaff1);
          if (isGrand) {
            drawFiveLineStaff(yStaff2);
            staffLineBatch.add(marginX, yStaff1, marginX, yStaff2 + staffH, staffColor, thinBarW);
            GLYPHS.pianoBrace(sysG, marginX - 0.35, yStaff1, yStaff2 + staffH, ink);
          } else if (showTab) {
            const ty0 = guitarView === 'both' ? yStaff2 : yStaff1;
            for (let s = 0; s < 6; s++) {
              staffLineBatch.add(marginX, ty0 + s * tabSp, sysEndX, ty0 + s * tabSp, staffColor, staffLineW);
            }
            if (guitarView === 'both') {
              staffLineBatch.add(marginX, yStaff1, marginX, ty0 + tabH, staffColor, thinBarW);
            }
          }
          staffLineBatch.flush(sysG);

          // Draw Synchronized Preamble (Clef, Key Signature, Time Signature)
          const drawClef = (clef, sy) => {
            if (clef === 'bass' || clef === 'bass8vb') {
              GLYPHS.bassClef(sysG, pre.clefX, sy, ink, clef === 'bass8vb');
              pageGuard.addRect(pre.clefX, sy, pre.clefX + 2.78, sy + (clef === 'bass8vb' ? 4.8 : 3.5), 'clef');
            } else if (clef === 'tenor') {
              GLYPHS.tenorClef(sysG, pre.clefX, sy, ink);
              pageGuard.addRect(pre.clefX, sy, pre.clefX + 2.0, sy + 4.0, 'clef');
            } else if (clef === 'alto') {
              GLYPHS.altoClef(sysG, pre.clefX, sy, ink);
              pageGuard.addRect(pre.clefX, sy, pre.clefX + 2.0, sy + 4.0, 'clef');
            } else if (clef === 'soprano') {
              GLYPHS.sopranoClef(sysG, pre.clefX, sy, ink);
              pageGuard.addRect(pre.clefX, sy + 2.0, pre.clefX + 2.0, sy + 6.0, 'clef');
            } else if (clef === 'mezzo') {
              GLYPHS.mezzoClef(sysG, pre.clefX, sy, ink);
              pageGuard.addRect(pre.clefX, sy + 1.0, pre.clefX + 2.0, sy + 5.0, 'clef');
            } else if (clef === 'baritone') {
              GLYPHS.baritoneClef(sysG, pre.clefX, sy, ink);
              pageGuard.addRect(pre.clefX, sy - 2.0, pre.clefX + 2.0, sy + 2.0, 'clef');
            } else if (clef === 'perc' || clef === 'perc1') {
              GLYPHS.percClef(sysG, pre.clefX, sy, ink);
              pageGuard.addRect(pre.clefX, sy + 0.9, pre.clefX + 1.5, sy + 3.1, 'clef');
            } else {
              const octShift = clef === 'treble8vb' ? -1 : (clef === 'treble8va' ? 1 : 0);
              GLYPHS.trebleClef(sysG, pre.clefX, sy, ink, octShift);
              pageGuard.addRect(pre.clefX, sy - (octShift === 1 ? 2.5 : 1.6), pre.clefX + 2.05, sy + (octShift === -1 ? 6.4 : 5.4), 'clef');
            }
          };
          const drawInlineClef = (parent, clef, cx, sy, inkColor) => {
            const cg = el('g', { transform: `translate(${f3(cx)},${f3(sy + 2.0)}) scale(0.72) translate(${f3(-cx)},${f3(-(sy + 2.0))})` }, parent);
            if (clef === 'bass' || clef === 'bass8vb') GLYPHS.bassClef(cg, cx, sy, inkColor, clef === 'bass8vb');
            else if (clef === 'tenor') GLYPHS.tenorClef(cg, cx, sy, inkColor);
            else if (clef === 'alto') GLYPHS.altoClef(cg, cx, sy, inkColor);
            else if (clef === 'soprano') GLYPHS.sopranoClef(cg, cx, sy, inkColor);
            else if (clef === 'mezzo') GLYPHS.mezzoClef(cg, cx, sy, inkColor);
            else if (clef === 'baritone') GLYPHS.baritoneClef(cg, cx, sy, inkColor);
            else if (clef === 'perc' || clef === 'perc1') GLYPHS.percClef(cg, cx, sy, inkColor);
            else GLYPHS.trebleClef(cg, cx, sy, inkColor, clef === 'treble8vb' ? -1 : (clef === 'treble8va' ? 1 : 0));
            const guardTop = clef === 'baritone' ? sy - 0.90 : (clef === 'soprano' ? sy + 1.98 : sy - 0.6);
            const guardBot = clef === 'soprano' ? sy + 4.90 : (clef === 'baritone' ? sy + 2.02 : sy + 4.4);
            pageGuard.addRect(cx - 0.1, guardTop, cx + 1.65, guardBot, 'clef');
          };

          if (isOrch) {
            for (let si = 0; si < numStaves; si++) drawClef(staffClefs[si], yStaves[si]);
          } else {
            if (showStd) drawClef(staffClefs[0] || (isGrand ? 'treble' : score.meta.clef), yStaff1);
            if (isGrand) drawClef(staffClefs[1] || 'bass', yStaff2);
          }
          if (showTab) {
            const ty0 = guitarView === 'both' ? yStaff2 : yStaff1;
            ['T', 'A', 'B'].forEach((ch, idxChar) => {
              el('text', {
                x: pre.clefX + 1.1, y: ty0 + (1.42 + idxChar * 1.58) * tabSp,
                'text-anchor': 'middle', 'font-family': 'Georgia, serif',
                'font-weight': 'bold', 'font-size': 1.32, fill: ink
              }, sysG).textContent = ch;
            });
          }

          if (showStd && keySig.acc > 0) {
            for (let k = 0; k < keySig.acc; k++) {
              const ax = pre.keyStartX + k * pre.accStep;
              for (let si = 0; si < numStaves; si++) {
                if (staffClefs[si] === 'perc' || staffClefs[si] === 'perc1') continue;
                const pk = keyPosForClef(staffClefs[si], keySig.type, k);
                const ay = yStaves[si] + (8 - pk) * 0.5;
                GLYPHS.accidental(sysG, keySig.type, ax, ay, ink);
                pageGuard.addRect(ax - 0.35, ay - 0.90, ax + 0.35, ay + 0.90, 'clef');
              }
            }
          }

          if (isFirst && showStd) {
            const drawTime = (sy) => {
              el('text', {
                x: pre.timeCenterX, y: sy + 1.92, 'text-anchor': 'middle',
                'font-family': 'Georgia, "Times New Roman", serif', 'font-weight': 'bold', 'font-size': 2.52, fill: ink
              }, sysG).textContent = String(score.meta.timeNum);
              el('text', {
                x: pre.timeCenterX, y: sy + 3.92, 'text-anchor': 'middle',
                'font-family': 'Georgia, "Times New Roman", serif', 'font-weight': 'bold', 'font-size': 2.52, fill: ink
              }, sysG).textContent = String(score.meta.timeDen);
            };
            for (let si = 0; si < numStaves; si++) {
              drawTime(yStaves[si]);
              pageGuard.addRect(pre.timeCenterX - 0.72, yStaves[si], pre.timeCenterX + 0.72, yStaves[si] + 4.0, 'clef');
            }
          }

          /* PASS 5: Piecewise-Linear Skylines */
          const topSkyline = [];
          const botSkyline = [];
          const pushSky = overlays.skylines
            ? (arr, x0, x1, y) => {
                if (Number.isFinite(x0) && Number.isFinite(x1) && Number.isFinite(y)) arr.push({ x0, x1, y });
              }
            : () => {};

          // Hoisted outside sys.measures loop to keep JS loop nesting <= 3
          const renderSubBeamLevel = (grp, bl, dir, xOutFirst, y0, slope, bt, beamThick, beamGap2, ink, itemX, sysFillBatch, sysG) => {
            if (!grp.some(x => x.ev.baseDur >= bl.dur)) return;
            const btOff = -(bl.lv * (beamThick + beamGap2)) * dir;
            for (let i = 0; i < grp.length; i++) {
              if (grp[i].ev.baseDur >= bl.dur) {
                const subDivBreakPrev = bl.dur >= 32 && i > 0 &&
                  Math.floor((grp[i].col.localBeat + 1e-4) * 2) !== Math.floor((grp[i - 1].col.localBeat + 1e-4) * 2);
                const subDivBreakNext = bl.dur >= 32 && i + 1 < grp.length &&
                  Math.floor((grp[i + 1].col.localBeat + 1e-4) * 2) !== Math.floor((grp[i].col.localBeat + 1e-4) * 2);
                const hasPrev = i > 0 && grp[i - 1].ev.baseDur >= bl.dur && !subDivBreakPrev;
                const hasNext = i + 1 < grp.length && grp[i + 1].ev.baseDur >= bl.dur && !subDivBreakNext;
                if (!hasNext && hasPrev) continue;
                const sxA = itemX(grp[i]) + (dir === -1 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);
                const sxB = hasNext
                  ? (itemX(grp[i + 1]) + (dir === -1 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax))
                  : (sxA + (i === grp.length - 1 || subDivBreakNext ? -0.88 : 0.88));
                const syA = y0 + slope * (sxA - xOutFirst) + btOff;
                const syB = y0 + slope * (sxB - xOutFirst) + btOff;
                if (bl.dur >= 32) {
                  el('polygon', {
                    points: `${f3(sxA)},${f3(syA)} ${f3(sxB)},${f3(syB)} ${f3(sxB)},${f3(syB + bt * 0.86)} ${f3(sxA)},${f3(syA + bt * 0.86)}`,
                    fill: ink,
                    'data-beam-level': String(bl.dur)
                  }, sysG);
                } else {
                  sysFillBatch.addQuad(sxA, syA, sxB, syB, sxB, syB + bt * 0.86, sxA, syA + bt * 0.86, ink, true);
                }
              }
            }
          };

          let mx = marginX + pre.width;
          const sysBotY = isOrch ? (yStaves[numStaves - 1] + staffH) : isGrand ? (yStaff2 + staffH) : (showTab ? (guitarView === 'both' ? yStaff2 + tabH : yStaff1 + tabH) : yStaff1 + staffH);
          const deferredMarks = [];

          for (const m of sys.measures) {
            const mW = m.minW * rodScale + m.elasticW * springScale;
            const mStartX = mx;
            const mEndX = mx + mW;

            this.measureRects.push({
              measureIdx: m.mIdx, pageIdx, x: mStartX, y: yStaff1, w: mW, h: sysBotY - yStaff1,
              startBeat: m.startBeat, endBeat: m.endBeat
            });

            let colX = mStartX + m.leftPad * rodScale;
            for (let ci = 0; ci < m.cols.length; ci++) {
              const col = m.cols[ci];
              col.x = colX;
              const spring = m.springs[ci];
              const actualW = spring.rod * rodScale + spring.elastic * springScale;

              if (overlays.springs && ci < m.cols.length - 1) {
                const tension = springScale < 0.85 ? '#3b82f6' : springScale > 1.15 ? '#f97316' : '#10b981';
                el('line', {
                  x1: colX + 0.3, y1: yStaff1 - 2.3,
                  x2: colX + actualW - 0.3, y2: yStaff1 - 2.3,
                  stroke: tension, 'stroke-width': 0.18, 'stroke-dasharray': '0.35,0.22', opacity: '0.9'
                }, overlayLayer);
                el('line', {
                  x1: colX, y1: yStaff1 - 1.65,
                  x2: colX + spring.rod * rodScale, y2: yStaff1 - 1.65,
                  stroke: '#dc2626', 'stroke-width': 0.22, opacity: '0.75'
                }, overlayLayer);
              }
              colX += actualW;
            }

            const stops = [];
            for (const col of m.cols) {
              if (stops.length === 0 || col.globalBeat > stops[stops.length - 1].beat + 1e-6) {
                stops.push({ beat: col.globalBeat, x: col.x });
              }
            }
            if (stops.length === 0) {
              stops.push({ beat: m.startBeat, x: mStartX + m.leftPad * rodScale });
            }
            const endStopX = Math.max(stops[stops.length - 1].x, mEndX - 0.35);
            if (m.endBeat > stops[stops.length - 1].beat + 1e-6) {
              stops.push({ beat: m.endBeat, x: endStopX });
            }
            this.beatTimeline.push({
              measureIdx: m.mIdx,
              startBeat: m.startBeat,
              endBeat: m.endBeat,
              yTop: yStaff1 - 1.2,
              yBot: sysBotY + 1.2,
              sysIdx,
              pageIdx,
              pageH_sp,
              stops
            });

            /* PASS 4: Continuous Zero-Jitter Beaming, Tangent Stems & Noteheads */
            const renderStaffMeasure = (staffIdx, sy, layerKey, beamSlot) => {
              const evs = m.cols.map(c => ({ col: c, ev: c[layerKey] })).filter(x => x.ev);
              const staffKey = `${sysIdx}_${staffIdx}`;
              if (!renderedNotesByStaff.has(staffKey)) renderedNotesByStaff.set(staffKey, []);
              const staffNotesList = renderedNotesByStaff.get(staffKey);

              const otherSy = isGrand ? (staffIdx === 0 ? yStaff2 : yStaff1) : null;
              const isEvCrossed = (e) => otherSy !== null && ((staffIdx === 0 && e.xstaff === 'down') || (staffIdx === 1 && e.xstaff === 'up'));
              const evSy = (e) => isEvCrossed(e) ? otherSy : sy;
              const evPos = (e, pos) => isEvCrossed(e) ? (staffIdx === 0 ? pos + 12 : pos - 12) : pos;

              const beamGroups = m.beamGroupsByStaff[beamSlot] || [];
              const beamedSet = new Set();
              const beamedTipY = new Map();

              if (showStd) {
                for (const grp of beamGroups) {
                  const dir = grp[0].ev.stemDir; // -1 = UP, +1 = DOWN
                  const has16 = grp.some(g => g.ev.baseDur >= 16);
                  const has32 = grp.some(g => g.ev.baseDur >= 32);
                  const has64 = grp.some(g => g.ev.baseDur >= 64);
                  const isCrossStaff = otherSy !== null && grp.some(g => (staffIdx === 0 && g.ev.xstaff === 'down') || (staffIdx === 1 && g.ev.xstaff === 'up'));
                  const feather = (grp.find(g => g.ev.featherBeam) || { ev: {} }).ev.featherBeam || null;
                  grp.forEach(g => beamedSet.add(g.ev.id));

                  const itemX = (item) => item.col.x + (item.ev.voiceDx || 0);
                  const first = grp[0], last = grp[grp.length - 1];
                  const xFirst = itemX(first), xLast = itemX(last);
                  const dx = Math.max(0.5, xLast - xFirst);

                  let slope = 0, xOutFirst = xFirst, xOutLast = xLast, y0 = 0, y1 = 0;

                  if (isCrossStaff) {
                    const topSy = Math.min(sy, otherSy);
                    const botSy = Math.max(sy, otherSy);
                    const midBetweenY = (topSy + staffH + botSy) * 0.5;
                    const yFirstC = evSy(first.ev) + (8 - evPos(first.ev, first.ev.layoutNotes[0].pos)) * 0.5;
                    const yLastC = evSy(last.ev) + (8 - evPos(last.ev, last.ev.layoutNotes[0].pos)) * 0.5;
                    slope = clamp((yLastC - yFirstC) * 0.08 / dx, -0.14, 0.14);
                    y0 = midBetweenY - slope * dx * 0.5;
                    y1 = midBetweenY + slope * dx * 0.5;
                    const firstAnchorY = yFirstC;
                    const lastAnchorY = yLastC;
                    xOutFirst = xFirst + (firstAnchorY > y0 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);
                    xOutLast = xLast + (lastAnchorY > y1 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);

                    for (const item of grp) {
                      const ix = itemX(item);
                      const ty = y0 + slope * (ix - xFirst);
                      beamedTipY.set(item.ev.id, ty);
                      const anchorNote = item.ev.layoutNotes[0];
                      const hy = evSy(item.ev) + (8 - evPos(item.ev, anchorNote.pos)) * 0.5;
                      const ndir = hy < ty ? 1 : -1;
                      sysFillBatch.addStem(ix, hy, ty, ndir, item.ev.baseDur, stemW, ink);
                    }
                    const halfBt = beamThick * 0.5;
                    el('polygon', {
                      points: `${f3(xOutFirst)},${f3(y0 - halfBt)} ${f3(xOutLast)},${f3(y1 - halfBt)} ${f3(xOutLast)},${f3(y1 + halfBt)} ${f3(xOutFirst)},${f3(y0 + halfBt)}`,
                      fill: ink,
                      'data-beam-style': 'cross-staff'
                    }, sysG);
                    pageGuard.addSegment(xOutFirst, y0, xOutLast, y1, beamThick * 0.5, 'beam');
                    if (has16) {
                      const secOff = beamThick + beamGap2;
                      const halfBt2 = beamThick * 0.44;
                      for (let i = 0; i < grp.length; i++) {
                        if (grp[i].ev.baseDur === 16) {
                          const hasPrev16 = i > 0 && grp[i - 1].ev.baseDur === 16;
                          const hasNext16 = i + 1 < grp.length && grp[i + 1].ev.baseDur === 16;
                          if (!hasNext16 && hasPrev16) continue;
                          const ayI = evSy(grp[i].ev) + (8 - evPos(grp[i].ev, grp[i].ev.layoutNotes[0].pos)) * 0.5;
                          const tyI = y0 + slope * (itemX(grp[i]) - xFirst);
                          const sideSign = ayI > tyI ? 1 : -1;
                          const sxA = itemX(grp[i]) + (ayI > tyI ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);
                          let sxB;
                          if (hasNext16) {
                            const ayN = evSy(grp[i + 1].ev) + (8 - evPos(grp[i + 1].ev, grp[i + 1].ev.layoutNotes[0].pos)) * 0.5;
                            const tyN = y0 + slope * (itemX(grp[i + 1]) - xFirst);
                            sxB = itemX(grp[i + 1]) + (ayN > tyN ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);
                          } else {
                            sxB = sxA + (i === grp.length - 1 ? -0.92 : 0.92);
                          }
                          const syA = y0 + slope * (sxA - xOutFirst) + sideSign * secOff;
                          const syB = y0 + slope * (sxB - xOutFirst) + sideSign * secOff;
                          el('polygon', {
                            points: `${f3(sxA)},${f3(syA - halfBt2)} ${f3(sxB)},${f3(syB - halfBt2)} ${f3(sxB)},${f3(syB + halfBt2)} ${f3(sxA)},${f3(syA + halfBt2)}`,
                            fill: ink,
                            'data-beam-style': 'cross-staff-16'
                          }, sysG);
                        }
                      }
                    }
                  } else {
                    // Extreme notehead step & Y closest to the beam
                    const extNote = (item) => item.ev.layoutNotes[dir === -1 ? item.ev.layoutNotes.length - 1 : 0];
                    const extHeadY = (item) => sy + (8 - extNote(item).pos) * 0.5;

                    const firstStep = extNote(first).pos;
                    const lastStep = extNote(last).pos;
                    const yFirst = extHeadY(first), yLast = extHeadY(last);

                    // Concave or equal outer pitches -> exact slope = 0
                    let isConcave = (firstStep === lastStep);
                    if (!isConcave && grp.length >= 3) {
                      const hiEnd = Math.min(yFirst, yLast), loEnd = Math.max(yFirst, yLast);
                      for (let i = 1; i < grp.length - 1; i++) {
                        const yi = extHeadY(grp[i]);
                        if ((dir === -1 && yi < hiEnd - 0.05) || (dir === 1 && yi > loEnd + 0.05)) {
                          isConcave = true; break;
                        }
                      }
                    }

                    // Smooth pitch-driven slope (100% pure `sp`, ZERO discrete snapping or zoom jitter!)
                    if (!isConcave) {
                      const rise = clamp((lastStep - firstStep) * 0.24, -1.0, 1.0);
                      slope = clamp(-rise / dx, -0.26, 0.26);
                    }

                    const minStemLen = feather ? 4.0 : (has64 ? 4.85 : (has32 ? 4.25 : (has16 ? 3.5 : 3.25)));
                    let baseBeamY = yFirst + dir * minStemLen;

                    for (const item of grp) {
                      const headY = extHeadY(item);
                      const beamAtX = baseBeamY + slope * (itemX(item) - xFirst);
                      const stemLen = (beamAtX - headY) * dir;
                      if (stemLen < minStemLen) baseBeamY += dir * (minStemLen - stemLen);
                    }

                    // Smooth middle-line pull (y = sy + 2.0)
                    const midLineY = sy + 2.0;
                    for (const item of grp) {
                      const beamAtX = baseBeamY + slope * (itemX(item) - xFirst);
                      if (dir === -1 && beamAtX > midLineY) baseBeamY -= (beamAtX - midLineY);
                      if (dir === 1 && beamAtX < midLineY) baseBeamY += (midLineY - beamAtX);
                    }

                    xOutFirst = xFirst + (dir === -1 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);
                    xOutLast = xLast + (dir === -1 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax);
                    y0 = baseBeamY;
                    y1 = baseBeamY + slope * (xLast - xFirst);

                    // Draw beveled tangent stems for every beamed note
                    for (const item of grp) {
                      const ix = itemX(item);
                      const ty = y0 + slope * (ix - xFirst);
                      beamedTipY.set(item.ev.id, ty);
                      const anchorNote = dir === -1 ? item.ev.layoutNotes[0] : item.ev.layoutNotes[item.ev.layoutNotes.length - 1];
                      const hy = sy + (8 - anchorNote.pos) * 0.5;
                      sysFillBatch.addStem(ix, hy, ty, dir, item.ev.baseDur, stemW, ink);
                    }

                    // Primary beam polygon (flush with outer stem edges)
                    const bt = -beamThick * dir; // extends inward toward noteheads
                    if (feather) {
                      el('polygon', {
                        points: `${f3(xOutFirst)},${f3(y0)} ${f3(xOutLast)},${f3(y1)} ${f3(xOutLast)},${f3(y1 + bt)} ${f3(xOutFirst)},${f3(y0 + bt)}`,
                        fill: ink,
                        'data-beam-style': 'feather-' + feather
                      }, sysG);
                    } else {
                      sysFillBatch.addQuad(xOutFirst, y0, xOutLast, y1, xOutLast, y1 + bt, xOutFirst, y0 + bt, ink, true);
                    }
                    pageGuard.addSegment(xOutFirst, y0 + bt * 0.5, xOutLast, y1 + bt * 0.5, beamThick * 0.5, 'beam');

                    if (feather) {
                      // Feathered fan beams (Gould p.22 / LP beam-feather.ly): 2 extra tapering beams
                      for (let b = 1; b <= 2; b++) {
                        const offWide = -(b * (beamThick + beamGap2)) * dir;
                        const offL = feather === 'rit' ? offWide : 0;
                        const offR = feather === 'accel' ? offWide : 0;
                        const btF = bt * 0.82;
                        el('polygon', {
                          points: `${f3(xOutFirst)},${f3(y0 + offL)} ${f3(xOutLast)},${f3(y1 + offR)} ${f3(xOutLast)},${f3(y1 + offR + btF)} ${f3(xOutFirst)},${f3(y0 + offL + btF)}`,
                          fill: ink,
                          'data-beam-style': 'feather-' + feather
                        }, sysG);
                      }
                    } else {
                      // Multi-level secondary/tertiary/quaternary beams (16th, 32nd, 64th) with Gould p.28 beat subdivision
                      const beamLevels = [{ dur: 16, lv: 1 }, { dur: 32, lv: 2 }, { dur: 64, lv: 3 }];
                      for (const bl of beamLevels) {
                        renderSubBeamLevel(grp, bl, dir, xOutFirst, y0, slope, bt, beamThick, beamGap2, ink, itemX, sysFillBatch, sysG);
                      }
                    }
                  }

                  // Urtext tuplet numeral '3' rule (Gould / Henle):
                  // Show '3' for the first 4 consecutive identical beamed triplets (1 full 4/4 bar) to establish
                  // the subdivision, omit on unbroken continuation, restate 1 courtesy '3' after a page turn,
                  // and always restate after any rhythmic interruption or internal rhythm change.
                  const isTripletGrp = grp.length === 3 && grp.every(g => g.ev.tuplet === 3);
                  let showTripletNum = false;
                  if (isTripletGrp) {
                    const grpStartBeat = grp[0].ev.beat;
                    const grpLastEv = grp[grp.length - 1].ev;
                    const grpEndBeat = grpLastEv.beat + grpLastEv.beats;
                    const grpSig = grp.map(g => g.ev.baseDur + (g.ev.dotted ? '.' : '')).join('-');
                    const st = tripletStreakByVoice.get(layerKey);
                    const isCont = !!(st && st.sig === grpSig && Math.abs(grpStartBeat - st.lastEndBeat) < 0.05);
                    const nextCount = isCont ? (st.count + 1) : 1;
                    const pageTurnCourtesy = isCont && st.pageIdx !== pageIdx && st.count >= 4;
                    showTripletNum = nextCount <= 4 || pageTurnCourtesy;
                    tripletStreakByVoice.set(layerKey, { count: nextCount, pageIdx, lastEndBeat: grpEndBeat, sig: grpSig });
                  }
                  if (showTripletNum) {
                    const midX = (xOutFirst + xOutLast) * 0.5;
                    const midY = (y0 + y1) * 0.5;
                    // y0/y1 is the outer beam edge; place '3' ~0.46 sp clear of it
                    const numY = dir === -1 ? (midY - 0.55) : (midY + 1.38);
                    // Reserve outer space on middle triplet note so Pass 6 slurs arch cleanly outside the '3'
                    grp[1].ev._tupletOuterY = dir === -1 ? (numY - 1.05) : (numY + 0.45);
                    deferredTupletTasks.push({
                      pageIdx,
                      parent: sysG,
                      x: midX,
                      preferredY: numY,
                      dir,
                      minY: Math.max(3.5, Math.min(sy - 6.0, midY - 4.5)),
                      maxY: (isGrand && staffIdx === 0) ? (yStaff2 - 0.5) : (pageH_sp - 2.5),
                      text: '3'
                    });
                  }

                  const skyExtra = showTripletNum ? 1.55 : 0.32;
                  if (dir === -1) pushSky(topSkyline, xOutFirst, xOutLast, Math.min(y0, y1) - skyExtra);
                  else pushSky(botSkyline, xOutFirst, xOutLast, Math.max(y0, y1) + skyExtra);
                }
              }

              let nonSpacerCount = -1;
              for (const { col, ev } of evs) {
                if (ev.isRest) {
                  if (showStd && !ev.isSpacer) {
                    if (ev.dashBarBefore) {
                      el('line', {
                        x1: f3(col.x - 0.95), y1: f3(sy), x2: f3(col.x - 0.95), y2: f3(sy + staffH),
                        stroke: staffColor, 'stroke-width': thinBarW, 'stroke-dasharray': '0.45,0.40'
                      }, sysG);
                    }
                    if (nonSpacerCount < 0) {
                      nonSpacerCount = 0;
                      for (let _i = 0; _i < evs.length; _i++) if (!evs[_i].ev.isSpacer) nonSpacerCount++;
                    }
                    const isWholeMeasureRest = ev.baseDur === 1 && nonSpacerCount === 1 && !(m.hasPolyV1 && (layerKey === 'v1' || layerKey === 'v1b'));
                    const restX = (ev.mmrCount >= 2 || ev.mrep || isWholeMeasureRest) ? ((mStartX + mEndX) * 0.5) : col.x;
                    if (ev.mrep === 2) {
                      const mg = el('g', { 'data-measure-repeat': '2' }, sysG);
                      el('polygon', {
                        points: `${f3(restX - 1.15)},${f3(sy + 3.15)} ${f3(restX + 0.22)},${f3(sy + 0.85)} ${f3(restX + 0.55)},${f3(sy + 0.85)} ${f3(restX - 0.82)},${f3(sy + 3.15)}`,
                        fill: ink
                      }, mg);
                      el('polygon', {
                        points: `${f3(restX - 0.55)},${f3(sy + 3.15)} ${f3(restX + 0.82)},${f3(sy + 0.85)} ${f3(restX + 1.15)},${f3(sy + 0.85)} ${f3(restX - 0.22)},${f3(sy + 3.15)}`,
                        fill: ink
                      }, mg);
                      el('circle', { cx: f3(restX - 0.88), cy: f3(sy + 1.42), r: 0.26, fill: ink }, mg);
                      el('circle', { cx: f3(restX + 0.88), cy: f3(sy + 2.58), r: 0.26, fill: ink }, mg);
                      const m2Lbl = el('text', {
                        x: f3(restX), y: f3(sy - 0.65), 'text-anchor': 'middle',
                        'font-family': 'Georgia, serif', 'font-size': 1.45, 'font-weight': '700', fill: ink
                      }, mg);
                      m2Lbl.textContent = '2';
                      pageGuard.addRect(restX - 1.3, sy - 1.9, restX + 1.3, sy + 3.25, 'note');
                    } else if (ev.mrep) {
                      const mg = el('g', { 'data-measure-repeat': '1' }, sysG);
                      el('polygon', {
                        points: `${f3(restX - 0.85)},${f3(sy + 3.05)} ${f3(restX + 0.52)},${f3(sy + 0.95)} ${f3(restX + 0.88)},${f3(sy + 0.95)} ${f3(restX - 0.49)},${f3(sy + 3.05)}`,
                        fill: ink
                      }, mg);
                      el('circle', { cx: f3(restX - 0.62), cy: f3(sy + 1.48), r: 0.28, fill: ink }, mg);
                      el('circle', { cx: f3(restX + 0.62), cy: f3(sy + 2.52), r: 0.28, fill: ink }, mg);
                      pageGuard.addRect(restX - 1.0, sy + 0.8, restX + 1.0, sy + 3.2, 'note');
                    } else if (ev.mmrCount >= 2) {
                      const padM = Math.min(1.8, (mEndX - mStartX) * 0.16);
                      const hx0 = mStartX + padM;
                      const hx1 = mEndX - padM;
                      const hMidX = (hx0 + hx1) * 0.5;
                      const hBarY = sy + 2.0;
                      el('line', { x1: f3(hx0), y1: f3(hBarY), x2: f3(hx1), y2: f3(hBarY), stroke: ink, 'stroke-width': 0.58 }, sysG);
                      el('line', { x1: f3(hx0), y1: f3(sy + 1.0), x2: f3(hx0), y2: f3(sy + 3.0), stroke: ink, 'stroke-width': 0.17 }, sysG);
                      el('line', { x1: f3(hx1), y1: f3(sy + 1.0), x2: f3(hx1), y2: f3(sy + 3.0), stroke: ink, 'stroke-width': 0.17 }, sysG);
                      const mmrLbl = el('text', {
                        x: f3(hMidX), y: f3(sy - 0.65), 'text-anchor': 'middle',
                        'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 1.85, 'font-weight': '700', fill: ink
                      }, sysG);
                      mmrLbl.textContent = String(ev.mmrCount);
                      pageGuard.addRect(hx0 - 0.1, sy - 2.35, hx1 + 0.1, sy + 3.1, 'note');
                    } else {
                    let restSy = sy;
                    if (m.hasPolyV1 && (layerKey === 'v1' || layerKey === 'v1b')) {
                      restSy = layerKey === 'v1' ? (sy - 1.25) : (sy + 1.25);
                      const opp = layerKey === 'v1' ? col.v1b : col.v1;
                      if (opp && !opp.isRest && opp.layoutNotes && opp.layoutNotes.length) {
                        const oppYs = opp.layoutNotes.map(n => sy + (8 - n.pos) * 0.5);
                        if (layerKey === 'v1') {
                          const oppTop = Math.min(...oppYs);
                          restSy = Math.min(restSy, oppTop - 2.65);
                        } else {
                          const oppBot = Math.max(...oppYs);
                          restSy = Math.max(restSy, oppBot - 1.15);
                        }
                      }
                    }
                    GLYPHS.rest(sysG, ev.baseDur, restX, restSy, ink, ev.dotCount || (ev.dotted ? 1 : 0));
                    pageGuard.addRect(restX - 0.52, restSy + 0.85, restX + 0.52, restSy + 3.15, 'note');
                    if (ev.articulation === 'ferm' || ev.articulation === 'sferm' || ev.articulation === 'lferm') {
                      const fy = restSy - 0.65;
                      el('path', { d: `M ${f3(restX - 0.82)} ${f3(fy + 0.25)} A 0.82 0.72 0 0 1 ${f3(restX + 0.82)} ${f3(fy + 0.25)}`, fill: 'none', stroke: ink, 'stroke-width': 0.16, 'stroke-linecap': 'round' }, sysG);
                      el('circle', { cx: f3(restX), cy: f3(fy + 0.12), r: 0.16, fill: ink }, sysG);
                      pageGuard.addRect(restX - 0.88, fy - 0.62, restX + 0.88, fy + 0.35, 'note');
                    }
                    }
                    if (ev.tsChange) {
                      const tx = mStartX + 0.45;
                      if (ev.tsChange.toUpperCase() === 'C' || ev.tsChange.toUpperCase() === 'C/') {
                        el('text', { x: f3(tx + 0.55), y: f3(sy + 2.75), 'text-anchor': 'middle', 'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 2.55, 'font-weight': '700', fill: ink }, sysG).textContent = 'C';
                        if (ev.tsChange.includes('/')) el('line', { x1: f3(tx + 0.55), y1: f3(sy + 0.65), x2: f3(tx + 0.55), y2: f3(sy + 3.35), stroke: ink, 'stroke-width': 0.15 }, sysG);
                      } else {
                        const [tNum, tDen] = ev.tsChange.split('/');
                        el('text', { x: f3(tx + 0.55), y: f3(sy + 1.85), 'text-anchor': 'middle', 'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 2.15, 'font-weight': '700', fill: ink }, sysG).textContent = tNum;
                        el('text', { x: f3(tx + 0.55), y: f3(sy + 3.85), 'text-anchor': 'middle', 'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 2.15, 'font-weight': '700', fill: ink }, sysG).textContent = tDen;
                      }
                      pageGuard.addRect(tx - 0.05, sy, tx + 1.15, sy + 4.0, 'note');
                    }
                    if (ev.clefChange) {
                      const cx = mStartX + (ev.tsChange ? 1.85 : 0.45);
                      drawInlineClef(sysG, ev.clefChange, cx, sy, ink);
                    }
                    if (ev.keyChangeSig) {
                      const ks = ev.keyChangeSig;
                      const kx0 = mStartX + (ev.tsChange ? 1.85 : 0.45) + (ev.clefChange ? 1.95 : 0);
                      const activeC = ev.clefChange || staffClefs[staffIdx] || (staffIdx === 1 ? 'bass' : 'treble');
                      if (activeC !== 'perc' && activeC !== 'perc1') {
                        if (ks.acc === 0) {
                          el('line', { x1: f3(kx0 + 0.4), y1: f3(sy + 0.5), x2: f3(kx0 + 0.4), y2: f3(sy + 3.5), stroke: ink, 'stroke-width': 0.12, 'stroke-dasharray': '0.35,0.3' }, sysG);
                        } else {
                          for (let ki = 0; ki < ks.acc; ki++) {
                            GLYPHS.accidental(sysG, ks.type, kx0 + 0.35 + ki * 0.85, sy + (8 - keyPosForClef(activeC, ks.type, ki)) * 0.5, ink);
                          }
                          pageGuard.addRect(kx0 - 0.1, sy - 0.3, kx0 + 0.45 + ks.acc * 0.85, sy + 4.3, 'clef');
                        }
                      }
                    }
                    if (ev.exprText) {
                      deferredExprTasks.push({ pageIdx, parent: sysG, x: mStartX + 0.35, yStaff1, text: ev.exprText });
                    }
                    if (ev.rehearsal) {
                      deferredRehTasks.push({ pageIdx, parent: sysG, x: mStartX, yStaff1, text: ev.rehearsal });
                    }
                    if (ev.navMark) {
                      deferredNavTasks.push({ pageIdx, parent: sysG, x: restX, mEndX, yStaff1, tag: ev.navMark });
                    }
                    if (ev.navEndMark) {
                      deferredNavTasks.push({ pageIdx, parent: sysG, x: restX, mEndX, yStaff1, tag: ev.navEndMark });
                    }
                    if (ev.pedal) {
                      deferredPedalTasks.push({ pageIdx, parent: sysG, x: col.x, yBot: sysBotY, pageH_sp, text: ev.pedal });
                    }
                    if (ev.pedalRelease) {
                      deferredPedalTasks.push({ pageIdx, parent: sysG, x: Math.min(mEndX - 0.8, col.x + 1.8), yBot: sysBotY, pageH_sp, text: 'ped*' });
                    }
                  }
                  if (showStd && (ev.dynamic || ev.hairpin)) {
                    deferredMarks.push({ colX: col.x, mEndX, sy, staffIdx, dynamic: ev.dynamic, hairpin: ev.hairpin, hasMultiVerse: Boolean(ev.lyric2 || ev.lyric3) });
                  }
                  if (showStd && ev.textSpan && ev.textSpan !== 'end') {
                    deferredTextSpanTasks.push({ pageIdx, sysIdx, parent: sysG, x: col.x, yBot: sysBotY, pageH_sp, mEndX, tag: ev.textSpan });
                  }
                  if (showStd && (ev.textSpanEnd || ev.textSpan === 'end')) {
                    deferredTextSpanTasks.push({ pageIdx, sysIdx, parent: sysG, x: Math.min(mEndX - 0.35, col.x + 1.0), yBot: sysBotY, pageH_sp, mEndX, tag: 'end' });
                  }
                  continue;
                }

                const hitVoiceId = (['V1', 'V2', 'V1b', 'V3', 'V4', 'V2b'][ev.voiceIdx] || 'V1');
                const ng = el('g', {
                  class: 'note-group',
                  'data-note-id': ev.id,
                  'data-beat': ev.beat.toFixed(3),
                  'data-midi': ev.pitches.map(p => p.midi).join(','),
                  'data-names': ev.pitches.map(p => p.spelledName).join(' + '),
                  'data-measure': scoreHasPickup0 ? m.mIdx : (m.mIdx + 1),
                  'data-staff': String(staffIdx),
                  'data-voice': hitVoiceId,
                  'data-voice-note-idx': String(ev.voiceNoteIdx != null ? ev.voiceNoteIdx : '')
                }, noteLayer);

                const evX = col.x + (ev.voiceDx || 0);
                let headMinY = Infinity, headMaxY = -Infinity;
                let fullMinY = Infinity, fullMaxY = -Infinity;

                if (showStd) {
                  const usedDotSpaces = new Set();
                  const headHalfW = ev.baseDur === 0 ? 1.02 : (ev.baseDur === 1 ? HEAD_WHOLE.rx : (ev.baseDur === 2 ? HEAD_HALF.xMax : HEAD_SOLID.xMax));

                  const curSy = evSy(ev);
                  if (curSy !== sy) ng.setAttribute('data-xstaff', '1');
                  for (const n of ev.layoutNotes) {
                    const nx = evX + n.dx;
                    const nPos = evPos(ev, n.pos);
                    const ny = curSy + (8 - nPos) * 0.5;
                    headMinY = Math.min(headMinY, ny - 0.48);
                    headMaxY = Math.max(headMaxY, ny + 0.48);

                    // Gould p.25 / LilyPond accidental-ledger.ly: shorten left ledger extension next to accidentals
                    const ledExt = headHalfW + 0.38;
                    const ledLeftExt = n.drawAcc !== null ? (headHalfW + 0.14) : ledExt;
                    if (nPos < 0) {
                      for (let lp = -2; lp >= nPos; lp -= 2) {
                        const ly = curSy + (8 - lp) * 0.5;
                        barLineBatch.add(nx - ledLeftExt, ly, nx + ledExt, ly, staffColor, ledgerLineW);
                        pageGuard.addSegment(nx - ledLeftExt, ly, nx + ledExt, ly, ledgerLineW * 0.5, 'ledger');
                      }
                    } else if (nPos > 8) {
                      for (let lp = 10; lp <= nPos; lp += 2) {
                        const ly = curSy + (8 - lp) * 0.5;
                        barLineBatch.add(nx - ledLeftExt, ly, nx + ledExt, ly, staffColor, ledgerLineW);
                        pageGuard.addSegment(nx - ledLeftExt, ly, nx + ledExt, ly, ledgerLineW * 0.5, 'ledger');
                      }
                    }

                    if (n.drawAcc !== null) {
                      const baseColX = evX - (ev.voiceDx || 0);
                      const anchorOff = ev.accAnchorOffset !== undefined ? ev.accAnchorOffset : (ev.minNoteDx - headHalfW);
                      const accX = baseColX + anchorOff - 0.46 - n.accCol * 0.96;
                      GLYPHS.accidental(ng, n.drawAcc, accX, ny, ink);
                      if (ev.cautionary) {
                        const pw = 0.56, ph = 0.68;
                        el('path', { d: `M ${f3(accX - pw)} ${f3(ny - ph)} Q ${f3(accX - pw - 0.28)} ${f3(ny)} ${f3(accX - pw)} ${f3(ny + ph)}`, fill: 'none', stroke: ink, 'stroke-width': 0.13, 'stroke-linecap': 'round' }, ng);
                        el('path', { d: `M ${f3(accX + pw)} ${f3(ny - ph)} Q ${f3(accX + pw + 0.28)} ${f3(ny)} ${f3(accX + pw)} ${f3(ny + ph)}`, fill: 'none', stroke: ink, 'stroke-width': 0.13, 'stroke-linecap': 'round' }, ng);
                        pageGuard.addRect(accX - 0.80, ny - 0.95, accX + 0.80, ny + 0.95, 'note');
                      } else {
                        pageGuard.addRect(accX - 0.42, ny - 0.95, accX + 0.42, ny + 0.95, 'note');
                      }
                    }

                    const qtShift = (n.drawAcc !== null) ? (1.05 + (n.accCol || 0) * 0.96) : 0;
                    if (ev.quarterTone === 'sharp') {
                      const qx = nx - headHalfW - 0.55 - qtShift;
                      el('line', { x1: f3(qx), y1: f3(ny - 0.85), x2: f3(qx), y2: f3(ny + 0.85), stroke: ink, 'stroke-width': 0.13 }, ng);
                      el('line', { x1: f3(qx - 0.28), y1: f3(ny - 0.22), x2: f3(qx + 0.28), y2: f3(ny - 0.36), stroke: ink, 'stroke-width': 0.17 }, ng);
                      el('line', { x1: f3(qx - 0.28), y1: f3(ny + 0.30), x2: f3(qx + 0.28), y2: f3(ny + 0.16), stroke: ink, 'stroke-width': 0.17 }, ng);
                      pageGuard.addRect(qx - 0.34, ny - 0.90, qx + 0.34, ny + 0.90, 'note');
                    } else if (ev.quarterTone === 'flat') {
                      const qx = nx - headHalfW - 0.55 - qtShift;
                      el('path', {
                        d: `M ${f3(qx + 0.18)} ${f3(ny - 0.92)} L ${f3(qx + 0.18)} ${f3(ny + 0.42)} C ${f3(qx - 0.40)} ${f3(ny + 0.38)} ${f3(qx - 0.40)} ${f3(ny - 0.18)} ${f3(qx + 0.18)} ${f3(ny - 0.08)}`,
                        fill: 'none', stroke: ink, 'stroke-width': 0.14, 'stroke-linejoin': 'round'
                      }, ng);
                      pageGuard.addRect(qx - 0.40, ny - 0.95, qx + 0.28, ny + 0.52, 'note');
                    }
                    if (ev.articulation === 'xhead') {
                      const xr = 0.48, yr = 0.44;
                      el('line', { x1: f3(nx - xr), y1: f3(ny - yr), x2: f3(nx + xr), y2: f3(ny + yr), stroke: ink, 'stroke-width': 0.19, 'stroke-linecap': 'round' }, ng);
                      el('line', { x1: f3(nx - xr), y1: f3(ny + yr), x2: f3(nx + xr), y2: f3(ny - yr), stroke: ink, 'stroke-width': 0.19, 'stroke-linecap': 'round' }, ng);
                    } else if (ev.articulation === 'harm') {
                      const dx = 0.58, dy = 0.48;
                      el('polygon', {
                        points: `${f3(nx)},${f3(ny - dy)} ${f3(nx + dx)},${f3(ny)} ${f3(nx)},${f3(ny + dy)} ${f3(nx - dx)},${f3(ny)}`,
                        fill: pal.bg || '#fbf7ef', stroke: ink, 'stroke-width': 0.17, 'stroke-linejoin': 'miter'
                      }, ng);
                    } else if (ev.articulation === 'tri') {
                      const dx = 0.56, dy = 0.48;
                      el('polygon', {
                        points: `${f3(nx)},${f3(ny - dy)} ${f3(nx + dx)},${f3(ny + dy)} ${f3(nx - dx)},${f3(ny + dy)}`,
                        fill: ev.baseDur <= 2 ? (pal.bg || '#fbf7ef') : ink,
                        stroke: ink, 'stroke-width': 0.16, 'stroke-linejoin': 'miter',
                        'data-notehead': 'tri'
                      }, ng);
                    } else if (ev.articulation === 'rslash') {
                      el('polygon', {
                        points: `${f3(nx - 0.36)},${f3(ny + 0.52)} ${f3(nx + 0.12)},${f3(ny - 0.52)} ${f3(nx + 0.42)},${f3(ny - 0.52)} ${f3(nx - 0.06)},${f3(ny + 0.52)}`,
                        fill: ink, 'data-notehead': 'rslash'
                      }, ng);
                    } else if (ev.articulation === 'diamond') {
                      const dx = 0.60, dy = 0.50;
                      el('polygon', {
                        points: `${f3(nx)},${f3(ny - dy)} ${f3(nx + dx)},${f3(ny)} ${f3(nx)},${f3(ny + dy)} ${f3(nx - dx)},${f3(ny)}`,
                        fill: ev.baseDur <= 2 ? (pal.bg || '#fbf7ef') : ink,
                        stroke: ink, 'stroke-width': 0.17, 'stroke-linejoin': 'miter',
                        'data-notehead': 'diamond'
                      }, ng);
                    } else if (ev.articulation === 'sq') {
                      el('rect', {
                        x: f3(nx - 0.52), y: f3(ny - 0.40), width: 1.04, height: 0.80,
                        fill: ev.baseDur <= 2 ? (pal.bg || '#fbf7ef') : ink,
                        stroke: ink, 'stroke-width': 0.16,
                        'data-notehead': 'square'
                      }, ng);
                    } else if (ev.isCue) {
                      const cg = el('g', { transform: `translate(${f3(nx)},${f3(ny)}) scale(0.68) translate(${f3(-nx)},${f3(-ny)})` }, ng);
                      GLYPHS.notehead(cg, ev.baseDur, nx, ny, ink);
                    } else {
                      GLYPHS.notehead(ng, ev.baseDur, nx, ny, ink);
                    }
                    pageGuard.addEllipse(nx, ny, headHalfW, 0.46, 'note');
                    this.noteHits.push({ pageIdx, x: nx, y: ny, r2: 0.7396, el: ng });

                    const nDots = ev.dotCount || (ev.dotted ? 1 : 0);
                    if (nDots > 0) {
                      const baseDot = (n.pos % 2 === 0) ? (n.pos + 1) : n.pos;
                      let dotPos = baseDot;
                      for (const off of [0, -2, 2, -4, 4, -6, 6]) {
                        if (!usedDotSpaces.has(baseDot + off)) { dotPos = baseDot + off; break; }
                      }
                      usedDotSpaces.add(dotPos);
                      const dotY = sy + (8 - dotPos) * 0.5;
                      for (let di = 0; di < nDots; di++) {
                        const dotX = evX + ev.maxNoteDx + headHalfW + 0.38 + di * 0.48;
                        el('circle', { cx: f3(dotX), cy: f3(dotY), r: 0.175, fill: ink, 'data-dot': String(di + 1) }, ng);
                        pageGuard.addEllipse(dotX, dotY, 0.22, 0.22, 'note');
                      }
                    }
                    if (ev.articulation === 'lv') {
                      const lvDir = ev.stemDir === -1 ? 1 : -1;
                      const sx = nx + headHalfW + 0.24;
                      const syLv = ny + lvDir * 0.16;
                      el('path', {
                        d: `M ${f3(sx)} ${f3(syLv)} Q ${f3(sx + 0.72)} ${f3(syLv + lvDir * 0.55)}, ${f3(sx + 1.38)} ${f3(syLv + lvDir * 0.12)}`,
                        fill: 'none', stroke: ink, 'stroke-width': 0.16, 'stroke-linecap': 'round', 'data-articulation': 'lv'
                      }, ng);
                      pageGuard.addRect(sx, Math.min(syLv, syLv + lvDir * 0.55), sx + 1.42, Math.max(syLv, syLv + lvDir * 0.55), 'note');
                    }
                    if (ev.articulation === 'rtie') {
                      const rtDir = ev.stemDir === -1 ? 1 : -1;
                      const ex = nx - headHalfW - 0.24;
                      const syRt = ny + rtDir * 0.16;
                      el('path', {
                        d: `M ${f3(ex - 1.38)} ${f3(syRt + rtDir * 0.12)} Q ${f3(ex - 0.72)} ${f3(syRt + rtDir * 0.55)}, ${f3(ex)} ${f3(syRt)}`,
                        fill: 'none', stroke: ink, 'stroke-width': 0.16, 'stroke-linecap': 'round', 'data-articulation': 'rtie'
                      }, ng);
                      pageGuard.addRect(ex - 1.42, Math.min(syRt, syRt + rtDir * 0.55), ex, Math.max(syRt, syRt + rtDir * 0.55), 'note');
                    }
                  }

                  fullMinY = headMinY;
                  fullMaxY = headMaxY;

                  if (beamedSet.has(ev.id)) {
                    const bTip = beamedTipY.get(ev.id);
                    if (Number.isFinite(bTip)) {
                      fullMinY = Math.min(fullMinY, bTip - 0.12);
                      fullMaxY = Math.max(fullMaxY, bTip + 0.12);
                    }
                  } else if (ev.baseDur >= 2) {
                    const dir = ev.stemDir; // -1 = UP, +1 = DOWN
                    const anchorNote = dir === -1 ? ev.layoutNotes[0] : ev.layoutNotes[ev.layoutNotes.length - 1];
                    const farNote = dir === -1 ? ev.layoutNotes[ev.layoutNotes.length - 1] : ev.layoutNotes[0];
                    const anchorY = sy + (8 - anchorNote.pos) * 0.5;
                    const farY = sy + (8 - farNote.pos) * 0.5;
                    const baseStem = ev.isCue ? 2.45 : (ev.baseDur >= 64 ? 4.85 : (ev.baseDur >= 32 ? 4.15 : 3.45));
                    const rawTip = farY + dir * baseStem;
                    const midLineY = sy + 2.0;
                    const tipY = dir === -1 ? Math.min(rawTip, midLineY) : Math.max(rawTip, midLineY);

                    const xOut = GLYPHS.stem(ng, evX, anchorY, tipY, dir, ev.baseDur, stemW, ink);
                    if (ev.baseDur >= 8) {
                      GLYPHS.flag(ng, ev.baseDur, dir, xOut, tipY, stemW, ink);
                      pageGuard.addRect(xOut, Math.min(tipY, tipY - dir * 1.9), xOut + 0.92, Math.max(tipY, tipY - dir * 1.9), 'stem');
                    }
                    fullMinY = Math.min(fullMinY, tipY - 0.12);
                    fullMaxY = Math.max(fullMaxY, tipY + 0.12);
                  }
                } else {
                  headMinY = sy; headMaxY = sy + tabH;
                  fullMinY = headMinY; fullMaxY = headMaxY;
                }

                // Notehead-side Articulations (opposite stem), snapped into spaces
                let artMinY = headMinY, artMaxY = headMaxY;
                if (showStd && ev.clefChange && ev.clefChangeOffset !== undefined) {
                  const baseColX = evX - (ev.voiceDx || 0);
                  const cx = baseColX + ev.clefChangeOffset;
                  drawInlineClef(sysG, ev.clefChange, cx, sy, ink);
                }
                if (showStd && ev.tsChange && ev.tsChangeOffset !== undefined) {
                  const baseColX = evX - (ev.voiceDx || 0);
                  const tx = baseColX + ev.tsChangeOffset;
                  if (ev.tsChange.toUpperCase() === 'C' || ev.tsChange.toUpperCase() === 'C/') {
                    el('text', {
                      x: f3(tx + 0.55), y: f3(sy + 2.75), 'text-anchor': 'middle',
                      'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 2.55, 'font-weight': '700', fill: ink
                    }, sysG).textContent = 'C';
                    if (ev.tsChange.includes('/')) {
                      el('line', { x1: f3(tx + 0.55), y1: f3(sy + 0.65), x2: f3(tx + 0.55), y2: f3(sy + 3.35), stroke: ink, 'stroke-width': 0.15 }, sysG);
                    }
                  } else {
                    const [tNum, tDen] = ev.tsChange.split('/');
                    el('text', {
                      x: f3(tx + 0.55), y: f3(sy + 1.85), 'text-anchor': 'middle',
                      'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 2.15, 'font-weight': '700', fill: ink
                    }, sysG).textContent = tNum;
                    el('text', {
                      x: f3(tx + 0.55), y: f3(sy + 3.85), 'text-anchor': 'middle',
                      'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 2.15, 'font-weight': '700', fill: ink
                    }, sysG).textContent = tDen;
                  }
                  pageGuard.addRect(tx - 0.05, sy, tx + 1.15, sy + 4.0, 'note');
                }
                if (showStd && ev.keyChangeSig && ev.keyChangeOffset !== undefined) {
                  const baseColX = evX - (ev.voiceDx || 0);
                  const kx0 = baseColX + ev.keyChangeOffset;
                  const ks = ev.keyChangeSig;
                  const activeC = ev.clefChange || staffClefs[staffIdx] || (staffIdx === 1 ? 'bass' : 'treble');
                  if (activeC !== 'perc' && activeC !== 'perc1') {
                    if (ks.acc === 0) {
                      el('line', { x1: f3(kx0 + 0.4), y1: f3(sy + 0.5), x2: f3(kx0 + 0.4), y2: f3(sy + 3.5), stroke: ink, 'stroke-width': 0.12, 'stroke-dasharray': '0.35,0.3' }, sysG);
                    } else {
                      for (let ki = 0; ki < ks.acc; ki++) {
                        const kpx = kx0 + 0.35 + ki * 0.85;
                        const kpy = sy + (8 - keyPosForClef(activeC, ks.type, ki)) * 0.5;
                        GLYPHS.accidental(sysG, ks.type, kpx, kpy, ink);
                      }
                      pageGuard.addRect(kx0 - 0.1, sy - 0.3, kx0 + 0.45 + ks.acc * 0.85, sy + 4.3, 'clef');
                    }
                  }
                }
                if (showStd && ev.dashBarBefore) {
                  const baseColX = evX - (ev.voiceDx || 0);
                  el('line', {
                    x1: f3(baseColX - 1.15), y1: f3(sy), x2: f3(baseColX - 1.15), y2: f3(sy + staffH),
                    stroke: staffColor, 'stroke-width': thinBarW, 'stroke-dasharray': '0.45,0.40'
                  }, sysG);
                }
                if (showStd && ev.layoutGraces && ev.layoutGraces.length) {
                  const baseColX = evX - (ev.voiceDx || 0);
                  const gCount = ev.layoutGraces.length;
                  const gStep = 1.28;
                  const gEndX = baseColX + ev.graceEndOffset;
                  const gXs = [];
                  const gYs = [];
                  let gMinY = Infinity;
                  for (let gi = 0; gi < gCount; gi++) {
                    const g = ev.layoutGraces[gi];
                    const gx = gEndX - (gCount - 1 - gi) * gStep;
                    const gy = sy + (8 - g.pos) * 0.5;
                    gXs.push(gx); gYs.push(gy);
                    gMinY = Math.min(gMinY, gy);
                    if (g.pos < 0) {
                      for (let lp = -2; lp >= g.pos; lp -= 2) {
                        const ly = sy + (8 - lp) * 0.5;
                        barLineBatch.add(gx - 0.55, ly, gx + 0.55, ly, staffColor, ledgerLineW * 0.85);
                      }
                    } else if (g.pos > 8) {
                      for (let lp = 10; lp <= g.pos; lp += 2) {
                        const ly = sy + (8 - lp) * 0.5;
                        barLineBatch.add(gx - 0.55, ly, gx + 0.55, ly, staffColor, ledgerLineW * 0.85);
                      }
                    }
                    if (g.drawAcc !== null) {
                      const ag = el('g', { transform: `translate(${f3(gx - 0.65)},${f3(gy)}) scale(0.68) translate(${f3(-(gx - 0.65))},${f3(-gy)})` }, ng);
                      GLYPHS.accidental(ag, g.drawAcc, gx - 0.65, gy, ink);
                    }
                    el('ellipse', {
                      cx: f3(gx), cy: f3(gy), rx: 0.42, ry: 0.30,
                      transform: `rotate(-20 ${f3(gx)} ${f3(gy)})`, fill: ink
                    }, ng);
                    pageGuard.addEllipse(gx, gy, 0.44, 0.34, 'note');
                  }
                  const gTipY = gMinY - 2.15;
                  for (let gi = 0; gi < gCount; gi++) {
                    const sx = gXs[gi] + 0.38;
                    const syTop = gCount > 1 ? gTipY : (gYs[gi] - 2.15);
                    el('line', { x1: f3(sx), y1: f3(gYs[gi]), x2: f3(sx), y2: f3(syTop), stroke: ink, 'stroke-width': stemW * 0.85 }, ng);
                    pageGuard.addRect(sx - 0.15, syTop, sx + 0.15, gYs[gi], 'stem');
                  }
                  if (gCount > 1) {
                    el('line', {
                      x1: f3(gXs[0] + 0.38), y1: f3(gTipY), x2: f3(gXs[gCount - 1] + 0.38), y2: f3(gTipY),
                      stroke: ink, 'stroke-width': 0.28
                    }, ng);
                    el('line', {
                      x1: f3(gXs[0] + 0.38), y1: f3(gTipY + 0.44), x2: f3(gXs[gCount - 1] + 0.38), y2: f3(gTipY + 0.44),
                      stroke: ink, 'stroke-width': 0.24
                    }, ng);
                  } else {
                    const sx = gXs[0] + 0.38, syTop = gYs[0] - 2.15;
                    el('path', {
                      d: `M ${f3(sx)} ${f3(syTop)} C ${f3(sx + 0.55)} ${f3(syTop + 0.35)} ${f3(sx + 0.72)} ${f3(syTop + 0.95)} ${f3(sx + 0.42)} ${f3(syTop + 1.45)}`,
                      fill: 'none', stroke: ink, 'stroke-width': 0.18, 'stroke-linecap': 'round'
                    }, ng);
                    if (ev.layoutGraces[0].baseDur <= 8) {
                      el('line', {
                        x1: f3(sx - 0.36), y1: f3(syTop + 0.95), x2: f3(sx + 0.56), y2: f3(syTop + 0.22),
                        stroke: ink, 'stroke-width': 0.14
                      }, ng);
                    }
                  }
                  const mainY = sy + (8 - ev.layoutNotes[0].pos) * 0.5;
                  const gp0 = { x: gXs[0] + 0.1, y: gYs[0] + 0.45 };
                  const gp3 = { x: evX - 0.35, y: mainY + 0.48 };
                  const gp1 = { x: gp0.x + (gp3.x - gp0.x) * 0.35, y: Math.max(gp0.y, gp3.y) + 0.55 };
                  const gp2 = { x: gp0.x + (gp3.x - gp0.x) * 0.65, y: Math.max(gp0.y, gp3.y) + 0.55 };
                  GLYPHS.taperedSlur(ng, gp0, gp1, gp2, gp3, 1, ink, boost);
                  fullMinY = Math.min(fullMinY, gTipY - 0.2);
                }
                if (showStd && (ev.articulation === 'arp' || ev.articulation === 'arpUp' || ev.articulation === 'arpDown') && ev.arpOffset !== undefined) {
                  const baseColX = evX - (ev.voiceDx || 0);
                  const ax = baseColX + ev.arpOffset;
                  const yTop = headMinY + 0.10;
                  const yBot = headMaxY - 0.10;
                  const span = Math.max(1.2, yBot - yTop);
                  const segs = Math.max(3, Math.round(span / 0.55));
                  const stepY = span / segs;
                  let d = `M ${f3(ax)} ${f3(yTop)}`;
                  for (let si = 0; si < segs; si++) {
                    const yA = yTop + si * stepY;
                    const yB = yA + stepY;
                    const dirX = (si % 2 === 0) ? 0.26 : -0.26;
                    d += ` Q ${f3(ax + dirX)} ${f3((yA + yB) * 0.5)} ${f3(ax)} ${f3(yB)}`;
                  }
                  el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.22, 'stroke-linecap': 'round' }, sysG);
                  if (ev.articulation === 'arpUp') {
                    el('path', { d: `M ${f3(ax - 0.36)} ${f3(yTop + 0.45)} L ${f3(ax)} ${f3(yTop - 0.25)} L ${f3(ax + 0.36)} ${f3(yTop + 0.45)}`, fill: 'none', stroke: ink, 'stroke-width': 0.18, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'data-articulation': 'arpUp' }, sysG);
                  } else if (ev.articulation === 'arpDown') {
                    el('path', { d: `M ${f3(ax - 0.36)} ${f3(yBot - 0.45)} L ${f3(ax)} ${f3(yBot + 0.25)} L ${f3(ax + 0.36)} ${f3(yBot - 0.45)}`, fill: 'none', stroke: ink, 'stroke-width': 0.18, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'data-articulation': 'arpDown' }, sysG);
                  }
                  pageGuard.addRect(ax - 0.38, yTop - 0.25, ax + 0.38, yBot + 0.25, 'artic');
                }
                if (showStd && ev.articulation && ev.articulation.startsWith('trem') && ev.baseDur >= 1) {
                  const nSl = parseInt(ev.articulation.slice(4), 10) || 1;
                  const dir = ev.stemDir || -1;
                  const midY = ev.baseDur === 1
                    ? (headMinY - 1.25)
                    : (dir === -1 ? (headMinY - 1.55) : (headMaxY + 1.55));
                  const tx = evX + (ev.baseDur === 1 ? 0 : (dir === -1 ? HEAD_SOLID.xMax : -HEAD_SOLID.xMax));
                  for (let si = 0; si < nSl; si++) {
                    const syS = midY + (si - (nSl - 1) * 0.5) * 0.52;
                    el('line', {
                      x1: f3(tx - 0.52), y1: f3(syS + 0.22),
                      x2: f3(tx + 0.52), y2: f3(syS - 0.22),
                      stroke: ink, 'stroke-width': 0.24 * boost, 'stroke-linecap': 'butt'
                    }, sysG);
                  }
                  pageGuard.addRect(tx - 0.55, midY - nSl * 0.35, tx + 0.55, midY + nSl * 0.35, 'artic');
                }
                if (showStd && ev.fingering) {
                  const fDir = m.hasPolyV1 ? (layerKey === 'v1' ? -1 : 1) : -1;
                  let fy = fDir === -1 ? Math.min(sy - 1.05, fullMinY - 0.65) : Math.max(sy + staffH + 1.05, fullMaxY + 1.25);
                  if (pageGuard.countPixelOverlap(evX - 0.38, fy - 0.90, evX + 0.38, fy + 0.15, 1) > 0) {
                    for (let k = 1; k <= 16; k++) {
                      const cand = fy + fDir * k * 0.22;
                      if (pageGuard.countPixelOverlap(evX - 0.38, cand - 0.90, evX + 0.38, cand + 0.15, 1) === 0) {
                        fy = cand; break;
                      }
                    }
                  }
                  el('text', {
                    x: f3(evX), y: f3(fy), 'text-anchor': 'middle',
                    'font-family': 'Georgia, serif', 'font-size': 1.05, 'font-weight': '600', fill: ink
                  }, sysG).textContent = ev.fingering;
                  pageGuard.addRect(evX - 0.36, fy - 0.85, evX + 0.36, fy + 0.10, 'text');
                  if (fDir === -1) fullMinY = Math.min(fullMinY, fy - 0.9);
                  else fullMaxY = Math.max(fullMaxY, fy + 0.2);
                }
                if (showStd && ev.breakAfter) {
                  const bx = Math.min(mEndX - 0.65, evX + 1.35);
                  if (ev.breakAfter === 'breath') {
                    el('text', {
                      x: f3(bx), y: f3(sy + 0.15), 'text-anchor': 'middle',
                      'font-family': 'Georgia, serif', 'font-size': 2.2, 'font-weight': '700', fill: ink
                    }, sysG).textContent = '’';
                    pageGuard.addRect(bx - 0.30, sy - 1.1, bx + 0.30, sy + 0.2, 'artic');
                  } else {
                    for (const dxC of [-0.22, 0.22]) {
                      el('line', {
                        x1: f3(bx + dxC - 0.24), y1: f3(sy + 1.0),
                        x2: f3(bx + dxC + 0.24), y2: f3(sy - 0.95),
                        stroke: ink, 'stroke-width': 0.18 * boost, 'stroke-linecap': 'round'
                      }, sysG);
                    }
                    pageGuard.addRect(bx - 0.55, sy - 1.0, bx + 0.55, sy + 1.05, 'artic');
                  }
                }
                if (ev.articulation && showStd) {
                  const _drawArts = (ev.articulations && ev.articulations.length ? ev.articulations : [ev.articulation])
                    .filter(a => !['arp','arpUp','arpDown','xhead','harm','tri','rslash','lv','rtie','brk','diamond','sq'].includes(a) && !a.startsWith('trem'));
                  // Gould polyphonic rule: on two-voice staves, place articulations on the OUTER side of each voice
                  // (V1 above, V1b below) so markings never sit between voices or mimic inner-voice ledger lines.
                  const _stdArtDir = m.hasPolyV1 ? (layerKey === 'v1' ? -1 : 1) : (ev.stemDir === -1 ? 1 : -1);
                  let _stackAbove = Math.min(sy - 1.35, fullMinY - 1.05);
                  let _stackEdge = _stdArtDir === 1
                    ? (_stdArtDir === ev.stemDir ? fullMaxY : headMaxY)
                    : (_stdArtDir === ev.stemDir ? fullMinY : headMinY);
                  let _stdOffset = 0;
                  for (const _art of _drawArts) {
                    if (_art === 'ferm' || _art === 'sferm' || _art === 'lferm' || _art === 'tr' || _art === 'mord' || _art === 'turn') {
                      const fy = Math.min(_stackAbove, fullMinY - 1.05);
                      GLYPHS.articulation(sysG, _art, evX, fy, ink, boost);
                      const hwA = (_art === 'ferm' || _art === 'sferm' || _art === 'lferm') ? 0.90 : 0.72;
                      pageGuard.addRect(evX - hwA, fy - 0.78, evX + hwA, fy + 0.34, 'artic');
                      artMinY = Math.min(artMinY, fy - 0.85);
                      fullMinY = Math.min(fullMinY, fy - 0.85);
                      _stackAbove = fy - 1.15;
                    } else {
                      let ay = _stackEdge + _stdArtDir * (0.72 + _stdOffset);
                      if (ay >= sy - 0.25 && ay <= sy + staffH + 0.25) {
                        const rel = ay - sy;
                        const nearestLine = Math.round(rel);
                        if (Math.abs(rel - nearestLine) < 0.28) ay = sy + nearestLine + _stdArtDir * 0.5;
                      }
                      GLYPHS.articulation(sysG, _art, evX, ay, ink, boost);
                      pageGuard.addRect(evX - 0.45, ay - 0.30, evX + 0.45, ay + 0.30, 'artic');
                      if (_stdArtDir === -1) { artMinY = Math.min(artMinY, ay - 0.5); fullMinY = Math.min(fullMinY, ay - 0.5); }
                      else { artMaxY = Math.max(artMaxY, ay + 0.5); fullMaxY = Math.max(fullMaxY, ay + 0.5); }
                      _stdOffset += 0.78;
                    }
                  }
                }

                // Stamp stem/articulation tight vertical envelope into pageGuard
                if (fullMinY < headMinY - 0.05) pageGuard.addRect(evX - 0.35, fullMinY, evX + 0.35, headMinY, 'stem');
                if (fullMaxY > headMaxY + 0.05) pageGuard.addRect(evX - 0.35, headMaxY, evX + 0.35, fullMaxY, 'stem');
                if (ev._tupletOuterY != null) {
                  if (ev.stemDir === -1) fullMinY = Math.min(fullMinY, ev._tupletOuterY);
                  else fullMaxY = Math.max(fullMaxY, ev._tupletOuterY);
                  delete ev._tupletOuterY;
                }
                pushSky(topSkyline, evX - 0.8, evX + 0.8, fullMinY - 0.35);
                pushSky(botSkyline, evX - 0.8, evX + 0.8, fullMaxY + 0.35);

                const hasPoly = (layerKey === 'v1' || layerKey === 'v1b') ? !!m.hasPolyV1
                  : (layerKey === 'v2' || layerKey === 'v2b') ? !!m.hasPolyV2 : false;
                const noteBox = {
                  id: ev.id, x: evX, headMinY, headMaxY, artMinY, artMaxY, fullMinY, fullMaxY,
                  stemDir: ev.stemDir, isBeamed: ev.isBeamed, baseDur: ev.baseDur,
                  sysIdx, pageIdx, staffIdx, sy, hasPoly,
                  notes: ev.layoutNotes ? ev.layoutNotes.map(n => ({
                    diatonic: n.diatonic, pos: n.pos,
                    x: evX + n.dx, y: sy + (8 - n.pos) * 0.5
                  })) : []
                };
                renderedNotesById.set(ev.id, noteBox);
                staffNotesList.push(noteBox);

                const beatKey = Math.round(ev.beat * 100);
                if (!this.noteCoords.has(beatKey)) this.noteCoords.set(beatKey, []);
                this.noteCoords.get(beatKey).push({
                  x: col.x, yTop: yStaff1 - 1.2, yBot: sysBotY + 1.2,
                  sysIdx, pageIdx, pageH_sp, id: ev.id, beat: ev.beat
                });

                if (showTab && staffIdx === 0 && ev.tabFrets) {
                  const ty0 = guitarView === 'both' ? yStaff2 : yStaff1;
                  for (const tf of ev.tabFrets) {
                    const fy = ty0 + tf.s * tabSp;
                    const txt = String(tf.fret);
                    const kw = txt.length > 1 ? 1.5 : 1.0;
                    el('rect', { x: col.x - kw * 0.5, y: fy - 0.60, width: kw, height: 1.20, rx: 0.2, fill: pal.bg }, ng);
                    el('text', {
                      x: col.x, y: fy + 0.40, 'text-anchor': 'middle',
                      'font-family': 'var(--font-ui)', 'font-size': 1.15, 'font-weight': '700', fill: ink
                    }, ng).textContent = txt;
                  }
                }

                if (ev.navMark) {
                  deferredNavTasks.push({ pageIdx, parent: sysG, x: col.x, mEndX, yStaff1, tag: ev.navMark });
                }
                if (ev.navEndMark) {
                  deferredNavTasks.push({ pageIdx, parent: sysG, x: col.x, mEndX, yStaff1, tag: ev.navEndMark });
                }
                if (showStd && !ev.isRest && ev.layoutNotes && ev.layoutNotes.length) {
                  const midN = ev.layoutNotes[Math.floor(ev.layoutNotes.length / 2)];
                  deferredGlissTasks.push({
                    pageIdx, sysIdx, staffIdx, voiceIdx: ev.voiceIdx, parent: sysG,
                    x: evX + midN.dx, y: sy + (8 - midN.pos) * 0.5, glissOut: Boolean(ev.glissOut), glissWavy: Boolean(ev.glissWavy)
                  });
                }
                if (ev.lyric) {
                  deferredLyricTasks.push({ pageIdx, parent: sysG, x: evX, yBot: sy + staffH, pageH_sp, text: ev.lyric, verse: 1 });
                }
                if (ev.lyric2) {
                  deferredLyricTasks.push({ pageIdx, parent: sysG, x: evX, yBot: sy + staffH, pageH_sp, text: ev.lyric2, verse: 2 });
                }
                if (ev.lyric3) {
                  deferredLyricTasks.push({ pageIdx, parent: sysG, x: evX, yBot: sy + staffH, pageH_sp, text: ev.lyric3, verse: 3 });
                }
                if (ev.mallet && showStd) {
                  deferredMalletTasks.push({ pageIdx, parent: sysG, x: evX, yTop: Math.min(sy - 0.6, fullMinY), yStaff1: sy, kind: ev.mallet });
                }
                if (ev.percChange && showStd) {
                  deferredPercChangeTasks.push({ pageIdx, staffIdx, parent: sysG, x: evX, yStaff1: sy, text: ev.percChange });
                }
                if (ev.aleaBox && showStd) {
                  deferredAleaBoxTasks.push({
                    pageIdx, sysIdx, staffIdx, parent: sysG, sy, staffH,
                    x: evX, minY: fullMinY, maxY: fullMaxY, tag: ev.aleaBox, sysEndX
                  });
                }
                if (ev.nestedTuplet && showStd) {
                  deferredNestedTupletTasks.push({
                    pageIdx, sysIdx, staffIdx, parent: sysG, sy,
                    x: evX, minY: fullMinY, maxY: fullMaxY, ntup: ev.nestedTuplet
                  });
                }
                if (ev.harpEnh && showStd) {
                  deferredHarpEnhTasks.push({ pageIdx, staffIdx, parent: sysG, x: evX, yBot: sy + staffH, pageH_sp, text: ev.harpEnh });
                }
                if (ev.divisi && showStd) {
                  deferredDivisiTasks.push({ pageIdx, staffIdx, parent: sysG, x: evX, yStaff1: sy, text: ev.divisi });
                }
                if (ev.transPart && showStd) {
                  deferredTransPartTasks.push({ pageIdx, staffIdx, parent: sysG, x: evX, yStaff1: sy, text: ev.transPart });
                }
                if (ev.timeBracket && showStd) {
                  deferredTimeBracketTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, sy, x: evX, minY: fullMinY, tag: ev.timeBracket });
                }
                if (ev.pageTurn && showStd) {
                  deferredPageTurnTasks.push({ pageIdx, parent: sysG, x: sysEndX - 0.35, yBot: sy + staffH + 1.85, pageH_sp });
                }
                if (ev.exprText) {
                  deferredExprTasks.push({ pageIdx, parent: sysG, x: evX, yStaff1, text: ev.exprText });
                }
                if (ev.cueLabel) {
                  deferredExprTasks.push({ pageIdx, parent: sysG, x: evX, yStaff1, text: ev.cueLabel });
                }
                if (ev.chordSym) {
                  deferredChordTasks.push({ pageIdx, parent: sysG, x: evX, yStaff1, text: ev.chordSym });
                }
                if (ev.arbTuplet && showStd) {
                  deferredArbTupletTasks.push({
                    pageIdx, sysIdx, staffIdx, parent: sysG, sy,
                    x: evX, minY: fullMinY, maxY: fullMaxY,
                    dir: ev.stemDir, tup: ev.arbTuplet
                  });
                }
                if (ev.sticking && showStd) {
                  deferredStickTasks.push({
                    pageIdx, parent: sysG, x: evX, yTop: Math.min(sy - 1.1, fullMinY - 0.8),
                    text: ev.sticking
                  });
                }
                if (ev.chordGrid && staffIdx === 0) {
                  deferredGridTasks.push({
                    pageIdx, parent: sysG, x: evX, yStaff1, spec: ev.chordGrid
                  });
                }
                if (ev.harpDiagram) {
                  deferredHarpTasks.push({
                    pageIdx, parent: sysG, x: evX, yBot: sysBotY, pageH_sp, spec: ev.harpDiagram
                  });
                }
                if (ev.figuredBass) {
                  deferredFbTasks.push({ pageIdx, parent: sysG, x: evX, yBot: sysBotY, pageH_sp, text: ev.figuredBass });
                }
                if (ev.barre && ev.barre !== 'end') {
                  deferredBarreTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, x: evX, sy, mEndX, tag: ev.barre });
                }
                if (ev.barreEnd || ev.barre === 'end') {
                  deferredBarreTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, x: evX + 0.75, sy, mEndX, tag: 'end' });
                }
                if (ev.pedLine === 'start') {
                  deferredPedLineTasks.push({ pageIdx, sysIdx, parent: sysG, x: evX, yBot: sysBotY, pageH_sp, mEndX, tag: 'start' });
                }
                if (ev.pedLine === 'change') {
                  deferredPedLineTasks.push({ pageIdx, sysIdx, parent: sysG, x: evX, yBot: sysBotY, pageH_sp, mEndX, tag: 'change' });
                }
                if (ev.pedLineEnd || ev.pedLine === 'end') {
                  deferredPedLineTasks.push({ pageIdx, sysIdx, parent: sysG, x: Math.min(mEndX - 0.35, evX + 1.2), yBot: sysBotY, pageH_sp, mEndX, tag: 'end' });
                }
                if (ev.trillSpan === 'start') {
                  deferredTrillSpanTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, x: evX, sy, mEndX, tag: 'start' });
                }
                if (ev.trillSpanEnd || ev.trillSpan === 'end') {
                  deferredTrillSpanTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, x: Math.min(mEndX - 0.35, evX + 1.1), sy, mEndX, tag: 'end' });
                }
                if (ev.textSpan && ev.textSpan !== 'end') {
                  deferredTextSpanTasks.push({ pageIdx, sysIdx, parent: sysG, x: evX, yBot: sysBotY, pageH_sp, mEndX, tag: ev.textSpan });
                }
                if (ev.textSpanEnd || ev.textSpan === 'end') {
                  deferredTextSpanTasks.push({ pageIdx, sysIdx, parent: sysG, x: Math.min(mEndX - 0.35, evX + 1.0), yBot: sysBotY, pageH_sp, mEndX, tag: 'end' });
                }
                if (showStd && !ev.isRest && ev.articulation === 'brk' && ev.layoutNotes && ev.layoutNotes.length) {
                  const ys = ev.layoutNotes.map(n => sy + (8 - n.pos) * 0.5);
                  const by0 = Math.min(...ys) - 0.55;
                  const by1 = Math.max(...ys) + 0.55;
                  const bx = evX - 1.27;
                  el('path', {
                    d: `M ${f3(bx + 0.42)} ${f3(by0)} L ${f3(bx)} ${f3(by0)} L ${f3(bx)} ${f3(by1)} L ${f3(bx + 0.42)} ${f3(by1)}`,
                    fill: 'none', stroke: ink, 'stroke-width': 0.16
                  }, sysG);
                  pageGuard.addRect(bx - 0.1, by0 - 0.1, bx + 0.45, by1 + 0.1, 'note');
                }
                if (showStd && !ev.isRest && (ev.articulation === 'up' || ev.articulation === 'down' || ev.articulation === 'open' || ev.articulation === 'plus')) {
                  const by = Math.min(fullMinY, sy - 0.55) - 1.15;
                  if (ev.articulation === 'up') {
                    el('path', { d: `M ${f3(evX - 0.36)} ${f3(by - 0.65)} L ${f3(evX)} ${f3(by + 0.25)} L ${f3(evX + 0.36)} ${f3(by - 0.65)}`, fill: 'none', stroke: ink, 'stroke-width': 0.15, 'stroke-linejoin': 'miter' }, sysG);
                  } else if (ev.articulation === 'down') {
                    el('path', { d: `M ${f3(evX - 0.38)} ${f3(by + 0.25)} L ${f3(evX - 0.38)} ${f3(by - 0.55)} L ${f3(evX + 0.38)} ${f3(by - 0.55)} L ${f3(evX + 0.38)} ${f3(by + 0.25)}`, fill: 'none', stroke: ink, 'stroke-width': 0.15 }, sysG);
                    el('line', { x1: f3(evX - 0.38), y1: f3(by - 0.45), x2: f3(evX + 0.38), y2: f3(by - 0.45), stroke: ink, 'stroke-width': 0.28 }, sysG);
                  } else if (ev.articulation === 'open') {
                    el('circle', { cx: f3(evX), cy: f3(by - 0.20), r: 0.34, fill: 'none', stroke: ink, 'stroke-width': 0.15 }, sysG);
                  } else if (ev.articulation === 'plus') {
                    el('line', { x1: f3(evX - 0.34), y1: f3(by - 0.20), x2: f3(evX + 0.34), y2: f3(by - 0.20), stroke: ink, 'stroke-width': 0.16 }, sysG);
                    el('line', { x1: f3(evX), y1: f3(by - 0.54), x2: f3(evX), y2: f3(by + 0.14), stroke: ink, 'stroke-width': 0.16 }, sysG);
                  }
                  pageGuard.addRect(evX - 0.46, by - 0.72, evX + 0.46, by + 0.34, 'note');
                }
                if (ev.rehearsal) {
                  deferredRehTasks.push({ pageIdx, parent: sysG, x: mStartX, yStaff1, text: ev.rehearsal });
                }
                if (ev.pedal) {
                  deferredPedalTasks.push({ pageIdx, parent: sysG, x: col.x, yBot: sysBotY, pageH_sp, text: ev.pedal });
                }
                if (ev.pedalRelease) {
                  deferredPedalTasks.push({ pageIdx, parent: sysG, x: Math.min(mEndX - 0.8, col.x + 1.8), yBot: sysBotY, pageH_sp, text: 'ped*' });
                }
                if (ev.ottava) {
                  deferredOttavaTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, x: col.x, sy, yBot: sy + staffH, pageH_sp, tag: ev.ottava, mEndX });
                }
                if (ev.ottavaEnd) {
                  deferredOttavaTasks.push({ pageIdx, sysIdx, staffIdx, parent: sysG, x: col.x, sy, yBot: sy + staffH, pageH_sp, tag: '8end', mEndX });
                }
                if (ev.dynamic || ev.hairpin) {
                  deferredMarks.push({ colX: col.x, mEndX, sy, staffIdx, dynamic: ev.dynamic, hairpin: ev.hairpin, hasMultiVerse: Boolean(ev.lyric2 || ev.lyric3) });
                }
              }
            };

            if (showStd || showTab) renderStaffMeasure(0, yStaff1, 'v1', 0);
            if (showStd && score.v1b) renderStaffMeasure(0, yStaff1, 'v1b', 2);
            if (isGrand || isOrch) renderStaffMeasure(1, yStaves[1], 'v2', 1);
            if ((isGrand || isOrch) && score.v2b) renderStaffMeasure(1, yStaves[1], 'v2b', 5);
            if (score.v3) renderStaffMeasure(2, yStaves[2], 'v3', 3);
            if (score.v4) renderStaffMeasure(3, yStaves[3], 'v4', 4);

            const drawRepeatDots = (dxPos) => {
              const dotStaves = isOrch ? yStaves : (isGrand ? [yStaff1, yStaff2] : [yStaff1]);
              for (const dsy of dotStaves) {
                el('circle', { cx: f3(dxPos), cy: f3(dsy + 1.5), r: 0.21, fill: ink }, sysG);
                el('circle', { cx: f3(dxPos), cy: f3(dsy + 2.5), r: 0.21, fill: ink }, sysG);
              }
            };
            const mMeta = (score.measureMeta && score.measureMeta[m.mIdx]) || {};
            if (mMeta.startRepeat) {
              const xThick = mStartX + finalBarW * 0.5;
              const xThin = mStartX + finalBarW + 0.34 + thinBarW * 0.5;
              barLineBatch.add(xThick, yStaff1, xThick, sysBotY, ink, finalBarW);
              barLineBatch.add(xThin, yStaff1, xThin, sysBotY, staffColor, thinBarW);
              drawRepeatDots(xThin + 0.44);
              pageGuard.addRect(mStartX, yStaff1, xThin + 0.72, sysBotY, 'clef');
            }
            if (mMeta.volta) {
              deferredVoltaTasks.push({
                pageIdx, parent: sysG, x0: mStartX + 0.35, x1: mEndX - 0.35,
                yStaff1, text: mMeta.volta, openRight: !mMeta.endRepeat && !mMeta.doubleBar && m.mIdx === score.measureCount - 1
              });
            }
            // Barlines (thin 0.14 sp; final double: 0.14 sp + 0.36 sp gap + 0.48 sp)
            const isFinal = m.mIdx === score.measureCount - 1;
            if (mMeta.endRepeat) {
              const xThick = mEndX - finalBarW * 0.5;
              const xThin = mEndX - finalBarW - 0.34 - thinBarW * 0.5;
              barLineBatch.add(xThin, yStaff1, xThin, sysBotY, staffColor, thinBarW);
              barLineBatch.add(xThick, yStaff1, xThick, sysBotY, ink, finalBarW);
              drawRepeatDots(xThin - 0.44);
              pageGuard.addRect(xThin - 0.72, yStaff1, mEndX, sysBotY, 'clef');
            } else if (isFinal || mMeta.doubleBar) {
              const xThick = mEndX - finalBarW * 0.5;
              const xThin = mEndX - finalBarW - 0.36 - thinBarW * 0.5;
              barLineBatch.add(xThin, yStaff1, xThin, sysBotY, staffColor, thinBarW);
              barLineBatch.add(xThick, yStaff1, xThick, sysBotY, ink, isFinal ? finalBarW : thinBarW);
            } else {
              barLineBatch.add(mEndX, yStaff1, mEndX, sysBotY, staffColor, thinBarW);
            }
            mx = mEndX;
          }
          barLineBatch.flush(sysG);
          sysFillBatch.flush(sysG);

          // Defer measure numbers & dynamics/hairpins until PASS 7 (after Pass 6 slurs are rasterized!)
          if (sysIdx > 0) {
            const prevBottom = localSysIdx > 0 ? (sysYs[localSysIdx - 1] + pageSystems[localSysIdx - 1].botSky + 0.6) : 3.6;
            deferredMeasNumTasks.push({
              pageIdx,
              parent: sysG,
              x: marginX,
              preferredY: yStaff1 - 2.60,
              minY: Math.max(3.6, prevBottom),
              maxY: yStaff1 - 0.8,
              text: String(sys.start + 1)
            });
          }

          const seenGrandDynX = new Set();
          for (const dm of deferredMarks) {
            if (isGrand && dm.dynamic) {
              const gxKey = `${Math.round(dm.colX * 4)}_${dm.dynamic}`;
              if (seenGrandDynX.has(gxKey)) continue;
              seenGrandDynX.add(gxKey);
            }
            let preferredMarkY;
            let minMarkY, maxMarkY, tryBidirectional = false;
            if (isGrand) {
              preferredMarkY = yStaff1 + staffH + sys.grandGap * 0.52;
              minMarkY = yStaff1 + staffH + 0.6;
              maxMarkY = yStaff2 - 0.5;
              tryBidirectional = true;
            } else if (showTab && guitarView === 'both') {
              preferredMarkY = yStaff1 + staffH + sys.guitarGap * 0.54;
              minMarkY = yStaff1 + staffH + 0.6;
              maxMarkY = yStaff2 - 0.5;
              tryBidirectional = true;
            } else {
              const sNotes = renderedNotesByStaff.get(`${sysIdx}_${dm.staffIdx}`) || [];
              let localBot = dm.sy + staffH + 1.5;
              for (const nb of sNotes) {
                if (Math.abs(nb.x - dm.colX) <= 3.8) localBot = Math.max(localBot, nb.fullMaxY + 1.65);
              }
              preferredMarkY = Math.max(dm.sy + staffH + 2.5, localBot + 0.8);
              minMarkY = dm.sy + staffH + 1.2;
              maxMarkY = pageH_sp - 3.0;
            }
            let dynDir = 1;
            if (dm.hasMultiVerse) {
              preferredMarkY = dm.sy - 1.45;
              minMarkY = Math.max(2.0, dm.sy - 6.0);
              maxMarkY = dm.sy - 0.65;
              tryBidirectional = false;
              dynDir = -1;
            }
            deferredMarkTasks.push({
              pageIdx, parent: sysG, dm,
              preferredMarkY, minMarkY, maxMarkY, tryBidirectional, dynDir
            });
          }

          if (overlays.skylines) {
            const drawSky = (segs, color) => {
              if (!segs.length) return;
              segs.sort((a, b) => a.x0 - b.x0);
              let d = `M ${f3(segs[0].x0)} ${f3(segs[0].y)}`;
              for (const s of segs) d += ` L ${f3(s.x0)} ${f3(s.y)} L ${f3(s.x1)} ${f3(s.y)}`;
              el('path', { d, fill: 'none', stroke: color, 'stroke-width': 0.18, opacity: '0.88' }, overlayLayer);
            };
            drawSky(topSkyline, '#d946ef');
            drawSky(botSkyline, '#06b6d4');
          }
        });

        el('line', {
          id: `playhead-cursor-${pageIdx}`,
          class: 'playhead-cursor',
          x1: 0, y1: 0, x2: 0, y2: 6,
          stroke: pal.accent, 'stroke-width': 0.28,
          opacity: '0', 'stroke-linecap': 'round'
        }, cursorLayer);
      });

      /* PASS 6: Notehead-Side, Collision-Free Cubic-Bézier Slur Optimizer (pure `sp`) */
      if (showStd) {
        const drawOptimizedSlur = (p0, p3, slurDir, obstacles, pageIdx) => {
          const dx = Math.max(0.5, p3.x - p0.x);
          let dy = p3.y - p0.y;
          const maxTilt = Math.max(2.3, dx * 0.40);
          if (Math.abs(dy) > maxTilt) {
            if (slurDir === -1) {
              if (p0.y > p3.y) p0.y = p3.y + maxTilt;
              else p3.y = p0.y + maxTilt;
            } else {
              if (p0.y < p3.y) p0.y = p3.y - maxTilt;
              else p3.y = p0.y - maxTilt;
            }
            dy = p3.y - p0.y;
          }

          const arch = clamp(dx * 0.13, 1.0, 2.35);
          const p1 = { x: p0.x + dx * 0.28, y: p0.y + dy * 0.25 + slurDir * arch };
          const p2 = { x: p0.x + dx * 0.72, y: p0.y + dy * 0.75 + slurDir * arch };

          const pad = 0.62;
          for (let iter = 0; iter < 4; iter++) {
            let maxDeficit = 0;
            for (const obs of obstacles) {
              if (obs.x <= p0.x + 0.25 || obs.x >= p3.x - 0.25) continue;
              const t = clamp((obs.x - p0.x) / dx, 0.06, 0.94);
              const mt = 1 - t;
              const by = mt * mt * mt * p0.y + 3 * mt * mt * t * p1.y + 3 * mt * t * t * p2.y + t * t * t * p3.y;
              const boundY = slurDir === -1 ? (obs.fullMinY - pad) : (obs.fullMaxY + pad);
              const deficit = slurDir === -1 ? (by - boundY) : (boundY - by);
              if (deficit > 0) {
                maxDeficit = Math.max(maxDeficit, deficit);
                const w1 = 3 * mt * mt * t, w2 = 3 * mt * t * t, wSum = w1 + w2;
                if (wSum > 0.25) {
                  const shift = (deficit / wSum) + 0.08;
                  p1.y += slurDir * shift * (0.35 + 0.65 * (w1 / wSum));
                  p2.y += slurDir * shift * (0.35 + 0.65 * (w2 / wSum));
                } else {
                  if (t < 0.5) { p0.y += slurDir * (deficit + 0.1); p1.y += slurDir * (deficit * 0.8); }
                  else { p3.y += slurDir * (deficit + 0.1); p2.y += slurDir * (deficit * 0.8); }
                }
              }
            }
            if (maxDeficit < 0.05) break;
          }

          GLYPHS.taperedSlur(pageSlurLayers[pageIdx], p0, p1, p2, p3, slurDir, ink, boost);
          if (pageGuards[pageIdx]) pageGuards[pageIdx].addSlurRibbon(p0, p1, p2, p3, slurDir, boost);

          if (overlays.beziers) {
            const ov = pageOverlayLayers[pageIdx];
            el('polyline', {
              points: `${f3(p0.x)},${f3(p0.y)} ${f3(p1.x)},${f3(p1.y)} ${f3(p2.x)},${f3(p2.y)} ${f3(p3.x)},${f3(p3.y)}`,
              fill: 'none', stroke: '#9333ea', 'stroke-width': 0.12, 'stroke-dasharray': '0.25,0.25', opacity: '0.85'
            }, ov);
            [p0, p1, p2, p3].forEach((pt, idxPt) => {
              el('circle', {
                cx: pt.x, cy: pt.y, r: idxPt === 1 || idxPt === 2 ? 0.30 : 0.24,
                fill: idxPt === 1 || idxPt === 2 ? '#ec4899' : '#9333ea'
              }, ov);
            });
          }
        };

        const allSlurs = [...score.v1.slurs, ...(score.v1b ? score.v1b.slurs : []), ...(score.v2 ? score.v2.slurs : []), ...(score.v2b ? score.v2b.slurs : []), ...(score.v3 ? score.v3.slurs : []), ...(score.v4 ? score.v4.slurs : [])];
        for (const sl of allSlurs) {
          const spanned = (sl.noteIds || []).map(id => renderedNotesById.get(id)).filter(Boolean);
          if (spanned.length < 2) continue;
          const a = spanned[0], b = spanned[spanned.length - 1];
          // Polyphonic staff: upper voice slurs ABOVE (-1), inner voice slurs BELOW (+1)
          const allStemsUp = spanned.every(n => n.stemDir === -1);
          const slurDir = (score.v1b && sl.voiceIdx === 0) ? -1
            : (score.v1b && sl.voiceIdx === 2) ? 1
            : (allStemsUp ? 1 : -1);

          const anchorY = (n) => {
            if (slurDir === -1) return (n.stemDir === 1 ? n.artMinY : n.fullMinY) - 0.62;
            return (n.stemDir === -1 ? n.artMaxY : n.fullMaxY) + 0.62;
          };

          if (a.sysIdx === b.sysIdx && a.pageIdx === b.pageIdx) {
            const p0 = { x: a.x + 0.10, y: anchorY(a) };
            const p3 = { x: b.x - 0.10, y: anchorY(b) };
            const staffNotes = renderedNotesByStaff.get(`${a.sysIdx}_${a.staffIdx}`) || [];
            const obstacles = staffNotes.filter(n => n.x > p0.x + 0.25 && n.x < p3.x - 0.25);
            drawOptimizedSlur(p0, p3, slurDir, obstacles, a.pageIdx);
          } else {
            const bA = systemBounds.get(`${a.sysIdx}_${a.staffIdx}`);
            const bB = systemBounds.get(`${b.sysIdx}_${b.staffIdx}`);
            if (bA && bA.endX > a.x + 1.4) {
              const p0 = { x: a.x + 0.10, y: anchorY(a) };
              const p3 = { x: bA.endX - 0.4, y: p0.y + slurDir * 0.4 };
              const obsA = (renderedNotesByStaff.get(`${a.sysIdx}_${a.staffIdx}`) || []).filter(n => n.x > p0.x + 0.25);
              drawOptimizedSlur(p0, p3, slurDir, obsA, a.pageIdx);
            }
            if (bB && b.x > bB.startX + 1.4) {
              const p3 = { x: b.x - 0.10, y: anchorY(b) };
              const p0 = { x: bB.startX + 0.3, y: p3.y + slurDir * 0.4 };
              const obsB = (renderedNotesByStaff.get(`${b.sysIdx}_${b.staffIdx}`) || []).filter(n => n.x < p3.x - 0.25);
              drawOptimizedSlur(p0, p3, slurDir, obsB, b.pageIdx);
            }
          }
        }
        // Gould Ties (Ch. 2 / LilyPond tie-chord.ly & tie-barline.ly)
        const drawTieArc = (x0, y0, x1, y1, dir, pIdx) => {
          const dx = Math.max(0.4, x1 - x0);
          const arch = clamp(dx * 0.12, 0.58, 1.18);
          const p0 = { x: x0, y: y0 + dir * 0.42 };
          const p3 = { x: x1, y: y1 + dir * 0.42 };
          const p1 = { x: x0 + dx * 0.30, y: p0.y + dir * arch };
          const p2 = { x: x0 + dx * 0.70, y: p3.y + dir * arch };
          GLYPHS.taperedSlur(pageSlurLayers[pIdx], p0, p1, p2, p3, dir, ink, boost);
          if (pageGuards[pIdx]) pageGuards[pIdx].addSlurRibbon(p0, p1, p2, p3, dir, boost);
        };
        for (const [voiceKey, stream] of [
          ['v1', score.v1], ['v1b', score.v1b],
          ['v2', score.v2], ['v2b', score.v2b],
          ['v3', score.v3], ['v4', score.v4]
        ]) {
          if (!stream) continue;
          const polyTieDir = (voiceKey === 'v1' || voiceKey === 'v2') ? -1
            : (voiceKey === 'v1b' || voiceKey === 'v2b') ? 1 : 0;
          const flatEvs = stream.measures.flat().filter(e => !e.isRest);
          for (let i = 0; i < flatEvs.length - 1; i++) {
            const evA = flatEvs[i], evB = flatEvs[i + 1];
            if (!evA.tieOut) continue;
            const rA = renderedNotesById.get(evA.id), rB = renderedNotesById.get(evB.id);
            if (!rA || !rB || !rA.notes.length || !rB.notes.length) continue;
            const isPolyTie = !!(rA.hasPoly || rB.hasPoly) && polyTieDir !== 0;
            const pairs = [];
            for (const nA of rA.notes) {
              const nB = rB.notes.find(n => n.diatonic === nA.diatonic);
              if (nB) pairs.push([nA, nB]);
            }
            pairs.sort((a, b) => a[0].pos - b[0].pos);
            pairs.forEach(([nA, nB], idxP) => {
              const tieDir = pairs.length === 1
                ? (isPolyTie ? polyTieDir : (rA.stemDir === 0 ? -1 : -rA.stemDir))
                : (idxP === 0 ? 1 : (idxP === pairs.length - 1 ? -1 : (idxP < pairs.length / 2 ? 1 : -1)));
              if (rA.sysIdx === rB.sysIdx && rA.pageIdx === rB.pageIdx) {
                drawTieArc(nA.x + 0.62, nA.y, nB.x - 0.62, nB.y, tieDir, rA.pageIdx);
              } else {
                const bA = systemBounds.get(`${rA.sysIdx}_${rA.staffIdx}`);
                const bB = systemBounds.get(`${rB.sysIdx}_${rB.staffIdx}`);
                if (bA && bA.endX > nA.x + 1.1) drawTieArc(nA.x + 0.62, nA.y, bA.endX - 0.3, nA.y, tieDir, rA.pageIdx);
                if (bB && nB.x > bB.startX + 1.1) drawTieArc(bB.startX + 0.2, nB.y, nB.x - 0.62, nB.y, tieDir, rB.pageIdx);
              }
            });
          }
        }
      }

      /* PASS 7: Outline-Shrunk Hitbox + Direct Pixel Guard for All Text & Markings (Post-Slur) */
      const recordTextDiag = (kindLabel, task, res) => {
        if (res.residualOverlaps > 0) {
          this.diagnostics.push({
            code: res.clamped ? 'CLAMPED_BY_BOUND' : 'PIXEL_OVERLAP',
            severity: 'error',
            pageIdx: task.pageIdx,
            label: `${kindLabel} "${task.text}" ↔ ${res.conflictLayers.join('+') || 'INK'} (${res.residualOverlaps}px)`,
            x: task.x, y: res.y, box: res.box, overlapPx: res.residualOverlaps, layers: res.conflictLayers
          });
        }
      };
      for (const task of deferredTupletTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.preferredY, 1.24, 'middle', true, {
          dir: task.dir, minY: task.minY, maxY: task.maxY, padSp: 0.32, haloPx: 1
        });
        this.pixelGuardStats.checked++;
        if (res.nudged) this.pixelGuardStats.nudged++;
        this.pixelGuardStats.residualOverlaps += res.residualOverlaps;
        recordTextDiag('Tuplet', task, res);
        el('text', {
          class: 'tuplet-text',
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'middle',
          'font-family': 'Georgia, "Times New Roman", serif',
          'font-style': 'italic', 'font-weight': '700', 'font-size': 1.24, fill: ink
        }, task.parent).textContent = task.text;
      }

      for (const task of deferredTempoTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.preferredY, 1.50, 'start', true, {
          dir: -1, minY: task.minY, maxY: task.maxY, padSp: 0.52, haloPx: 2
        });
        this.pixelGuardStats.checked++;
        if (res.nudged) this.pixelGuardStats.nudged++;
        this.pixelGuardStats.residualOverlaps += res.residualOverlaps;
        recordTextDiag('Tempo', task, res);
        const tSize = 1.50;
        const prefix = `${task.tempoText} (`;
        const suffix = ` = ${task.tempoValue})`;
        const tPrefix = el('text', {
          class: 'tempo-text',
          x: f3(task.x), y: f3(res.y),
          'font-family': 'Georgia, "Palatino Linotype", serif',
          'font-size': tSize, 'font-weight': '700', fill: ink
        }, task.parent);
        tPrefix.textContent = prefix;
        // Measure prefix width accurately for vector SVG quarter-note placement (no tiny fallback Unicode ♩!)
        // Accurate Georgia Bold advance-width estimate (works identically in detached fragments & headless CDP)
        const _geoAdv = (ch) => {
          if (ch === ' ') return 0.25;
          if ('iljtfrI.,!|:;'.includes(ch)) return 0.30;
          if ('()[]'.includes(ch)) return 0.36;
          if ('mMwW'.includes(ch)) return 0.86;
          if (ch >= 'A' && ch <= 'Z') return 0.68;
          return 0.52;
        };
        let prefixW = 0;
        for (const ch of prefix) prefixW += _geoAdv(ch) * tSize;
        // Keep tight, symmetric spacing around the vector quarter note: `Allegretto (♩ = 108)`
        const noteCx = task.x + prefixW + 0.52;
        const noteCy = res.y - 0.18;
        const ng = el('g', { class: 'tempo-note-glyph', 'aria-hidden': 'true' }, task.parent);
        el('ellipse', {
          cx: f3(noteCx), cy: f3(noteCy), rx: '0.38', ry: '0.26',
          transform: `rotate(-20 ${f3(noteCx)} ${f3(noteCy)})`, fill: ink
        }, ng);
        el('line', {
          x1: f3(noteCx + 0.34), y1: f3(noteCy - 0.04),
          x2: f3(noteCx + 0.34), y2: f3(noteCy - 1.52),
          stroke: ink, 'stroke-width': '0.11', 'stroke-linecap': 'round'
        }, ng);
        const tSuffix = el('text', {
          class: 'tempo-text',
          x: f3(noteCx + 0.68), y: f3(res.y),
          'font-family': 'Georgia, "Palatino Linotype", serif',
          'font-size': tSize, 'font-weight': '700', fill: ink
        }, task.parent);
        tSuffix.textContent = suffix;
      }

      for (const task of deferredNavTasks) {
        const pg = pageGuards[task.pageIdx];
        const isEnd = task.tag === 'dc' || task.tag === 'ds' || task.tag === 'fine';
        const nx = isEnd ? (task.mEndX - 0.4) : task.x;
        const anchor = isEnd ? 'end' : 'middle';
        let ny = task.yStaff1 - 2.95;
        const wEst = isEnd ? 5.6 : 1.4;
        const x0 = isEnd ? (nx - wEst) : (nx - wEst * 0.5);
        for (let k = 0; k < 20; k++) {
          const cand = ny - k * 0.25;
          if (cand < 3.4) { ny = cand; break; }
          if (pg.countPixelOverlap(x0, cand - 1.15, x0 + wEst, cand + 0.35, 1) === 0) {
            ny = cand; break;
          }
        }
        if (task.tag === 'coda') {
          const cy = ny - 0.45;
          el('ellipse', { cx: f3(nx), cy: f3(cy), rx: 0.62, ry: 0.72, fill: 'none', stroke: ink, 'stroke-width': 0.16 * boost }, task.parent);
          el('line', { x1: f3(nx), y1: f3(cy - 1.05), x2: f3(nx), y2: f3(cy + 1.05), stroke: ink, 'stroke-width': 0.14 * boost }, task.parent);
          el('line', { x1: f3(nx - 0.92), y1: f3(cy), x2: f3(nx + 0.92), y2: f3(cy), stroke: ink, 'stroke-width': 0.14 * boost }, task.parent);
          pg.addRect(nx - 0.95, cy - 1.05, nx + 0.95, cy + 1.05, 'text');
        } else if (task.tag === 'segno') {
          const cy = ny - 0.45;
          el('path', {
            d: `M ${f3(nx + 0.42)} ${f3(cy - 0.62)} C ${f3(nx - 0.10)} ${f3(cy - 1.05)}, ${f3(nx - 0.52)} ${f3(cy - 0.40)}, ${f3(nx)} ${f3(cy)}
                C ${f3(nx + 0.52)} ${f3(cy + 0.40)}, ${f3(nx + 0.10)} ${f3(cy + 1.05)}, ${f3(nx - 0.42)} ${f3(cy + 0.62)}`,
            fill: 'none', stroke: ink, 'stroke-width': 0.22 * boost, 'stroke-linecap': 'round'
          }, task.parent);
          el('line', { x1: f3(nx - 0.62), y1: f3(cy + 0.85), x2: f3(nx + 0.62), y2: f3(cy - 0.85), stroke: ink, 'stroke-width': 0.14 * boost }, task.parent);
          el('circle', { cx: f3(nx - 0.50), cy: f3(cy - 0.12), r: 0.16, fill: ink }, task.parent);
          el('circle', { cx: f3(nx + 0.50), cy: f3(cy + 0.12), r: 0.16, fill: ink }, task.parent);
          pg.addRect(nx - 0.75, cy - 1.0, nx + 0.75, cy + 1.0, 'text');
        } else {
          const lbl = task.tag === 'dc' ? 'D.C. al Fine' : task.tag === 'ds' ? 'D.S. al Coda' : 'Fine';
          el('text', {
            x: f3(nx), y: f3(ny), 'text-anchor': anchor,
            'font-family': 'Georgia, serif', 'font-size': 1.18, 'font-style': 'italic', 'font-weight': '700', fill: ink
          }, task.parent).textContent = lbl;
          pg.addRect(x0, ny - 1.0, x0 + wEst, ny + 0.2, 'text');
        }
      }

      for (const task of deferredRehTasks) {
        const pg = pageGuards[task.pageIdx];
        const w = Math.max(1.85, task.text.length * 0.95 + 0.75);
        const h = 1.95;
        let ry = task.yStaff1 - 3.65;
        for (let k = 0; k < 20; k++) {
          const cand = ry - k * 0.25;
          if (cand < 3.4) { ry = cand; break; }
          if (pg.countPixelOverlap(task.x - 0.1, cand - 0.1, task.x + w + 0.1, cand + h + 0.1, 1) === 0) {
            ry = cand; break;
          }
        }
        el('rect', { x: f3(task.x), y: f3(ry), width: f3(w), height: f3(h), fill: pal.bg || '#fbf7ef', stroke: ink, 'stroke-width': 0.16 }, task.parent);
        el('text', {
          x: f3(task.x + w * 0.5), y: f3(ry + h - 0.44), 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.38, 'font-weight': '700', fill: ink
        }, task.parent).textContent = task.text;
        pg.addRect(task.x, ry, task.x + w, ry + h, 'text');
      }

      for (let gi = 0; gi < deferredGlissTasks.length; gi++) {
        const g0 = deferredGlissTasks[gi];
        if (!g0.glissOut) continue;
        let g1 = null;
        for (let gj = gi + 1; gj < deferredGlissTasks.length; gj++) {
          const cand = deferredGlissTasks[gj];
          if (cand.pageIdx === g0.pageIdx && cand.sysIdx === g0.sysIdx && cand.staffIdx === g0.staffIdx && cand.voiceIdx === g0.voiceIdx) {
            g1 = cand;
            break;
          }
        }
        if (!g1) continue;
        const x1 = g0.x + 0.85, y1 = g0.y;
        const x2 = g1.x - 0.85, y2 = g1.y;
        if (x2 > x1 + 0.5) {
          const dx = x2 - x1, dy = y2 - y1;
          const len = Math.hypot(dx, dy);
          const steps = Math.max(4, Math.round(len / 0.55));
          const ux = dx / len, uy = dy / len;
          const nx = -uy, ny = ux;
          let gd = `M ${f3(x1)} ${f3(y1)}`;
          for (let s = 1; s <= steps; s++) {
            const t = s / steps;
            const px = x1 + dx * t;
            const py = y1 + dy * t;
            const amp = (s === steps) ? 0 : ((s % 2 === 1 ? 1 : -1) * (g0.glissWavy ? 0.24 : 0.16));
            gd += ` L ${f3(px + nx * amp)} ${f3(py + ny * amp)}`;
          }
          const gAttrs = { d: gd, fill: 'none', stroke: ink, 'stroke-width': g0.glissWavy ? 0.15 : 0.125, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' };
          if (g0.glissWavy) gAttrs['data-gliss-style'] = 'wavy';
          el('path', gAttrs, g0.parent);
          const pg = pageGuards[g0.pageIdx];
          pg.addSegment(x1, y1, x2, y2, 0.22, 'note');
          if (dx >= 4.2) {
            const mx = (x1 + x2) * 0.5;
            const my = (y1 + y2) * 0.5 - 0.45;
            const deg = Math.atan2(dy, dx) * 180 / Math.PI;
            const gt = el('text', {
              x: f3(mx), y: f3(my), 'text-anchor': 'middle',
              transform: `rotate(${f3(deg)} ${f3(mx)} ${f3(my)})`,
              'font-family': 'Georgia, serif', 'font-size': 0.92, 'font-style': 'italic', fill: ink
            }, g0.parent);
            gt.textContent = 'gliss.';
          }
        }
      }

      for (const task of deferredLyricTasks) {
        const pg = pageGuards[task.pageIdx];
        const verse = task.verse || 1;
        const hasElision = task.text.includes('^');
        const renderedText = hasElision ? task.text.replace(/\^/g, '\u203F') : task.text;
        const baseOffset = 2.05 + (verse - 1) * 1.48;
        const res = pg.resolveTextY(renderedText, task.x, task.yBot + baseOffset, 1.24, 'middle', false, {
          dir: 1, minY: task.yBot + 0.9 + (verse - 1) * 1.25, maxY: task.pageH_sp - 1.5, padSp: 0.24, haloPx: 1
        });
        const attrs = {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'middle',
          'font-family': 'Georgia, "Palatino Linotype", serif', 'font-size': 1.22, fill: ink,
          'data-lyric-verse': String(verse)
        };
        if (hasElision) attrs['data-vocal-elision'] = '1';
        el('text', attrs, task.parent).textContent = renderedText;
      }

      for (const task of deferredExprTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.yStaff1 - 2.15, 1.26, 'start', true, {
          dir: -1, minY: 3.4, maxY: task.yStaff1 - 0.9, padSp: 0.28, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'start',
          'font-family': 'Georgia, serif', 'font-size': 1.24, 'font-style': 'italic', 'font-weight': '600', fill: ink
        }, task.parent).textContent = task.text;
      }

      for (const task of deferredChordTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.yStaff1 - 2.95, 1.38, 'middle', true, {
          dir: -1, minY: 3.4, maxY: task.yStaff1 - 1.1, padSp: 0.30, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'middle',
          'font-family': 'system-ui, -apple-system, sans-serif', 'font-size': 1.34, 'font-weight': '700', fill: ink
        }, task.parent).textContent = task.text;
      }

      // Arbitrary Bracketed Tuplets (@tup:N:M ... @tup:end, Gould p.199)
      const arbGroups = new Map();
      for (const item of deferredArbTupletTasks) {
        const k = `${item.pageIdx}_${item.sysIdx}_${item.staffIdx}_${item.tup.id}`;
        if (!arbGroups.has(k)) arbGroups.set(k, []);
        arbGroups.get(k).push(item);
      }
      for (const [, grp] of arbGroups) {
        if (grp.length < 2) continue;
        const first = grp[0], last = grp[grp.length - 1];
        const pg = pageGuards[first.pageIdx];
        const x1 = first.x - 0.65, x2 = last.x + 0.65;
        const midX = (x1 + x2) * 0.5;
        const label = `${first.tup.num}:${first.tup.den}`;
        const minY = Math.min(...grp.map(g => g.minY));
        const res = pg.resolveTextY(label, midX, Math.min(first.sy - 1.5, minY - 1.1), 1.18, 'middle', true, {
          dir: -1, minY: 2.2, maxY: first.sy - 0.8, padSp: 0.24, haloPx: 1
        });
        const by = res.y - 0.35;
        const gapHalf = Math.max(0.85, label.length * 0.34);
        const tg = el('g', { 'data-tuplet-bracket': label }, first.parent);
        el('path', {
          d: `M ${f3(x1)} ${f3(by + 0.65)} L ${f3(x1)} ${f3(by)} L ${f3(Math.max(x1, midX - gapHalf))} ${f3(by)}`,
          fill: 'none', stroke: ink, 'stroke-width': 0.13
        }, tg);
        el('path', {
          d: `M ${f3(Math.min(x2, midX + gapHalf))} ${f3(by)} L ${f3(x2)} ${f3(by)} L ${f3(x2)} ${f3(by + 0.65)}`,
          fill: 'none', stroke: ink, 'stroke-width': 0.13
        }, tg);
        el('text', {
          x: f3(midX), y: f3(by + 0.36), 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.12, 'font-style': 'italic', 'font-weight': '700', fill: ink
        }, tg).textContent = label;
        pg.addRect(x1, by - 0.4, x2, by + 0.7, 'text');
      }

      // Percussion Sticking (@stk:R / @stk:L)
      for (const task of deferredStickTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.yTop - 0.65, 1.12, 'middle', true, {
          dir: -1, minY: 2.0, maxY: task.yTop, padSp: 0.22, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'middle',
          'font-family': 'system-ui, -apple-system, sans-serif', 'font-size': 1.08, 'font-weight': '700', fill: ink,
          'data-sticking': task.text
        }, task.parent).textContent = task.text;
      }

      // Wave 28: Percussion Mallet Pictograms (@mallet:soft|hard|yarn|brush|stick, Gould p.289)
      for (const task of deferredMalletTasks) {
        const pg = pageGuards[task.pageIdx];
        const kind = task.kind || 'hard';
        let my = Math.min(task.yStaff1 - 2.35, task.yTop - 1.25);
        for (let k = 0; k < 24; k++) {
          const cand = my - k * 0.28;
          if (cand < 2.2) break;
          if (pg.countPixelOverlap(task.x - 0.75, cand - 1.35, task.x + 0.75, cand + 0.85, 1) === 0) {
            my = cand;
            break;
          }
        }
        const mg = el('g', { 'data-mallet': kind }, task.parent);
        // Vertical shaft
        el('line', {
          x1: f3(task.x), y1: f3(my + 0.72), x2: f3(task.x), y2: f3(my - 0.55),
          stroke: ink, 'stroke-width': 0.14, 'stroke-linecap': 'round'
        }, mg);
        if (kind === 'hard') {
          el('circle', { cx: f3(task.x), cy: f3(my - 0.75), r: 0.34, fill: ink }, mg);
        } else if (kind === 'soft') {
          el('circle', { cx: f3(task.x), cy: f3(my - 0.75), r: 0.38, fill: '#fffdf7', stroke: ink, 'stroke-width': 0.14 }, mg);
          el('circle', { cx: f3(task.x), cy: f3(my - 0.75), r: 0.16, fill: 'none', stroke: ink, 'stroke-width': 0.09 }, mg);
        } else if (kind === 'yarn') {
          el('ellipse', { cx: f3(task.x), cy: f3(my - 0.78), rx: 0.34, ry: 0.44, fill: '#fffdf7', stroke: ink, 'stroke-width': 0.13 }, mg);
          el('path', {
            d: `M ${f3(task.x - 0.24)} ${f3(my - 1.02)} L ${f3(task.x + 0.24)} ${f3(my - 0.54)} M ${f3(task.x + 0.24)} ${f3(my - 1.02)} L ${f3(task.x - 0.24)} ${f3(my - 0.54)}`,
            stroke: ink, 'stroke-width': 0.09
          }, mg);
        } else if (kind === 'brush') {
          el('path', {
            d: `M ${f3(task.x)} ${f3(my - 0.52)} L ${f3(task.x - 0.46)} ${f3(my - 1.25)} M ${f3(task.x)} ${f3(my - 0.52)} L ${f3(task.x - 0.18)} ${f3(my - 1.32)} M ${f3(task.x)} ${f3(my - 0.52)} L ${f3(task.x + 0.18)} ${f3(my - 1.32)} M ${f3(task.x)} ${f3(my - 0.52)} L ${f3(task.x + 0.46)} ${f3(my - 1.25)}`,
            stroke: ink, 'stroke-width': 0.10, 'stroke-linecap': 'round'
          }, mg);
        } else {
          // stick: tapered wooden snare bead
          el('ellipse', { cx: f3(task.x), cy: f3(my - 0.80), rx: 0.22, ry: 0.34, fill: ink }, mg);
        }
        pg.addRect(task.x - 0.65, my - 1.35, task.x + 0.65, my + 0.80, 'text');
      }

      // Wave 28: Percussion Instrument Changeover Boxes (@change:To_Timpani, Gould p.291)
      for (const task of deferredPercChangeTasks) {
        const pg = pageGuards[task.pageIdx];
        const label = task.text;
        const estW = Math.max(3.6, label.length * 0.56 + 1.0);
        const res = pg.resolveTextY(label, task.x, task.yStaff1 - 2.1, 1.12, 'start', true, {
          dir: -1, minY: task.staffIdx > 0 ? Math.max(2.2, task.yStaff1 - 4.0) : 2.2, maxY: task.yStaff1 - 1.0, padSp: 0.34, haloPx: 1
        });
        const cg = el('g', { 'data-perc-change': label }, task.parent);
        el('rect', {
          x: f3(task.x - 0.35), y: f3(res.y - 1.08), width: f3(estW), height: 1.48, rx: 0.16,
          fill: '#fffdf7', stroke: ink, 'stroke-width': 0.13
        }, cg);
        el('text', {
          x: f3(task.x + 0.08), y: f3(res.y), 'text-anchor': 'start',
          'font-family': 'system-ui, -apple-system, sans-serif', 'font-size': 1.04, 'font-weight': '700', fill: ink
        }, cg).textContent = label;
        pg.addRect(task.x - 0.40, res.y - 1.15, task.x + estW, res.y + 0.48, 'text');
      }

      // Wave 28: Aleatoric / Contemporary Frame Box (@box ... @boxend, Gould Ch.20)
      {
        let openBox = null;
        for (const item of deferredAleaBoxTasks) {
          if (item.tag.startsWith('start')) {
            openBox = item;
          } else if (item.tag === 'end' && openBox && openBox.pageIdx === item.pageIdx && openBox.sysIdx === item.sysIdx && openBox.staffIdx === item.staffIdx) {
            const x1 = Math.min(openBox.x, item.x) - 1.0;
            const x2 = Math.max(openBox.x, item.x) + 1.15;
            const yTop = Math.min(openBox.sy - 0.7, openBox.minY - 0.65, item.minY - 0.65);
            const yBot = Math.max(openBox.sy + openBox.staffH + 0.7, openBox.maxY + 0.65, item.maxY + 0.65);
            const bg = el('g', { 'data-aleatoric-box': '1' }, openBox.parent);
            el('rect', {
              x: f3(x1), y: f3(yTop), width: f3(x2 - x1), height: f3(yBot - yTop), rx: 0.20,
              fill: 'none', stroke: ink, 'stroke-width': 0.18
            }, bg);
            // Continuation arrow extending rightward from box mid-height
            const midY = (yTop + yBot) * 0.5;
            const arrowEnd = Math.min(openBox.sysEndX - 0.8, x2 + 4.8);
            if (arrowEnd > x2 + 1.2) {
              el('line', {
                x1: f3(x2), y1: f3(midY), x2: f3(arrowEnd), y2: f3(midY),
                stroke: ink, 'stroke-width': 0.16
              }, bg);
              el('path', {
                d: `M ${f3(arrowEnd - 0.55)} ${f3(midY - 0.34)} L ${f3(arrowEnd)} ${f3(midY)} L ${f3(arrowEnd - 0.55)} ${f3(midY + 0.34)}`,
                fill: 'none', stroke: ink, 'stroke-width': 0.16, 'stroke-linejoin': 'round'
              }, bg);
            }
            const label = openBox.tag.includes(':') ? openBox.tag.slice(6) : '';
            if (label) {
              const pg = pageGuards[openBox.pageIdx];
              const res = pg.resolveTextY(label, x1 + 0.2, yTop - 0.45, 1.05, 'start', true, {
                dir: -1, minY: 2.2, maxY: yTop - 0.2, padSp: 0.2, haloPx: 1
              });
              el('text', {
                x: f3(x1 + 0.2), y: f3(res.y), 'text-anchor': 'start',
                'font-family': 'Georgia, serif', 'font-size': 1.04, 'font-style': 'italic', fill: ink
              }, bg).textContent = label;
            }
            openBox = null;
          }
        }
      }

      // Wave 29 (Ch.10): Nested Tuplet Brackets (@ntup:N:M ... @ntup:end, Gould p.206)
      {
        const nGroups = new Map();
        for (const item of deferredNestedTupletTasks) {
          const k = `${item.pageIdx}_${item.sysIdx}_${item.staffIdx}_${item.ntup.id}`;
          if (!nGroups.has(k)) nGroups.set(k, []);
          nGroups.get(k).push(item);
        }
        for (const [, grp] of nGroups) {
          if (grp.length < 2) continue;
          const first = grp[0], last = grp[grp.length - 1];
          const pg = pageGuards[first.pageIdx];
          const x1 = first.x - 0.55, x2 = last.x + 0.55;
          const midX = (x1 + x2) * 0.5;
          const label = `${first.ntup.num}:${first.ntup.den}`;
          const minY = Math.min(...grp.map(g => g.minY));
          // Nested tuplet sits cleanly above outer tuplet tier
          const res = pg.resolveTextY(label, midX, Math.min(first.sy - 2.9, minY - 2.45), 1.08, 'middle', true, {
            dir: -1, minY: 2.0, maxY: first.sy - 1.2, padSp: 0.28, haloPx: 1
          });
          const by = res.y - 0.32;
          const gapHalf = Math.max(0.80, label.length * 0.32);
          const ntg = el('g', { 'data-nested-tuplet': label }, first.parent);
          el('path', {
            d: `M ${f3(x1)} ${f3(by + 0.55)} L ${f3(x1)} ${f3(by)} L ${f3(Math.max(x1, midX - gapHalf))} ${f3(by)}`,
            fill: 'none', stroke: ink, 'stroke-width': 0.12
          }, ntg);
          el('path', {
            d: `M ${f3(Math.min(x2, midX + gapHalf))} ${f3(by)} L ${f3(x2)} ${f3(by)} L ${f3(x2)} ${f3(by + 0.55)}`,
            fill: 'none', stroke: ink, 'stroke-width': 0.12
          }, ntg);
          el('text', {
            x: f3(midX), y: f3(by + 0.34), 'text-anchor': 'middle',
            'font-family': 'Georgia, serif', 'font-size': 1.02, 'font-style': 'italic', 'font-weight': '700', fill: ink
          }, ntg).textContent = label;
          pg.addRect(x1, by - 0.4, x2, by + 0.65, 'text');
        }
      }

      // Wave 29 (Ch.14): Harp Enharmonic Spelling Indicator (@henh:Cb=B, Gould p.351)
      for (const task of deferredHarpEnhTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.yBot + 2.25, 1.08, 'middle', true, {
          dir: 1, minY: task.yBot + 1.0, maxY: task.pageH_sp - 1.5, padSp: 0.24, haloPx: 1
        });
        const eg = el('g', { 'data-harp-enh': task.text }, task.parent);
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': 1.04, 'font-style': 'italic', fill: ink
        }, eg).textContent = `(${task.text})`;
      }

      // Wave 29 (Ch.19): Divisi / unis. markers (@div / @unis, Gould p.512)
      for (const task of deferredDivisiTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY(task.text, task.x, task.yStaff1 - 1.75, 1.12, 'start', true, {
          dir: -1, minY: task.staffIdx > 0 ? Math.max(2.2, task.yStaff1 - 3.6) : 2.2, maxY: task.yStaff1 - 0.8, padSp: 0.28, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'start',
          'font-family': 'Georgia, serif', 'font-size': 1.12, 'font-style': 'italic', 'font-weight': '600', fill: ink,
          'data-divisi': task.text
        }, task.parent).textContent = task.text;
      }

      // Wave 29 (Ch.19): Transposing-Instrument Part Label (@trans:Bb, Gould p.521)
      for (const task of deferredTransPartTasks) {
        const pg = pageGuards[task.pageIdx];
        const label = `in ${task.text}`;
        const res = pg.resolveTextY(label, task.x, task.yStaff1 - 2.35, 1.04, 'start', true, {
          dir: -1, minY: task.staffIdx > 0 ? Math.max(2.2, task.yStaff1 - 4.0) : 2.2, maxY: task.yStaff1 - 1.1, padSp: 0.26, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'start',
          'font-family': 'system-ui, -apple-system, sans-serif', 'font-size': 0.98, 'font-weight': '600', fill: ink,
          'data-trans-part': task.text
        }, task.parent).textContent = label;
      }

      // Wave 29 (Ch.20): Proportional Duration Time Bracket (@tbr:5s ... @tbr:end, Gould p.643)
      {
        let openTb = null;
        for (const item of deferredTimeBracketTasks) {
          if (item.tag.startsWith('start:')) {
            openTb = item;
          } else if (item.tag === 'end' && openTb && openTb.pageIdx === item.pageIdx && openTb.sysIdx === item.sysIdx && openTb.staffIdx === item.staffIdx) {
            const label = openTb.tag.slice(6);
            const pg = pageGuards[openTb.pageIdx];
            const x1 = Math.min(openTb.x, item.x) - 0.55;
            const x2 = Math.max(openTb.x, item.x) + 0.75;
            const midX = (x1 + x2) * 0.5;
            const minY = Math.min(openTb.minY, openTb.sy - 1.5);
            const res = pg.resolveTextY(label, midX, minY - 1.2, 1.12, 'middle', true, {
              dir: -1, minY: 2.0, maxY: openTb.sy - 0.9, padSp: 0.26, haloPx: 1
            });
            const by = res.y - 0.30;
            const gapHalf = Math.max(0.95, label.length * 0.36);
            const tg = el('g', { 'data-time-bracket': label }, openTb.parent);
            el('path', {
              d: `M ${f3(x1)} ${f3(by + 0.6)} L ${f3(x1)} ${f3(by)} L ${f3(Math.max(x1, midX - gapHalf))} ${f3(by)}`,
              fill: 'none', stroke: ink, 'stroke-width': 0.14
            }, tg);
            el('path', {
              d: `M ${f3(Math.min(x2, midX + gapHalf))} ${f3(by)} L ${f3(x2)} ${f3(by)} L ${f3(x2)} ${f3(by + 0.6)}`,
              fill: 'none', stroke: ink, 'stroke-width': 0.14
            }, tg);
            el('text', {
              x: f3(midX), y: f3(by + 0.35), 'text-anchor': 'middle',
              'font-family': 'system-ui, -apple-system, sans-serif', 'font-size': 1.06, 'font-weight': '600', fill: ink
            }, tg).textContent = label;
            pg.addRect(x1, by - 0.4, x2, by + 0.7, 'text');
            openTb = null;
          }
        }
      }

      // Wave 29 (Ch.20): Automatic Page-Turn Cue (V.S. / Volti Subito, Gould p.488)
      for (const task of deferredPageTurnTasks) {
        const pg = pageGuards[task.pageIdx];
        const res = pg.resolveTextY('V.S.', task.x, task.yBot, 1.12, 'end', true, {
          dir: 1, minY: task.yBot - 0.4, maxY: task.pageH_sp - 1.5, padSp: 0.25, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'end',
          'font-family': 'Georgia, serif', 'font-size': 1.12, 'font-style': 'italic', 'font-weight': '700', fill: ink,
          'data-page-turn': 'VS'
        }, task.parent).textContent = 'V.S.';
      }

      // Guitar Chord Fretboard Grids (@grid:Name:frets)
      for (const task of deferredGridTasks) {
        const pg = pageGuards[task.pageIdx];
        const parts = task.spec.split(':');
        const cName = parts[0] || '';
        const frets = (parts[1] || 'x02210').slice(0, 6);
        const gw = 2.6, gh = 2.5;
        const baseGy = task.yStaff1 - 4.2;
        let gy = baseGy, bestOv = Infinity;
        for (let k = 0; k < 32; k++) {
          const cand = baseGy - k * 0.25;
          if (cand < 2.0) break;
          const ov = pg.countPixelOverlap(task.x - gw * 0.68, cand - 1.45, task.x + gw * 0.68, cand + gh + 0.35, 1);
          if (ov < bestOv) { bestOv = ov; gy = cand; }
          if (ov === 0) break;
        }
        const x0 = task.x - gw * 0.5;
        const gg = el('g', { 'data-chord-grid': cName }, task.parent);
        el('text', {
          x: f3(task.x), y: f3(gy - 0.55), 'text-anchor': 'middle',
          'font-family': 'system-ui, -apple-system, sans-serif', 'font-size': 1.12, 'font-weight': '700', fill: ink
        }, gg).textContent = cName;
        // Nut bar
        el('rect', { x: f3(x0), y: f3(gy), width: f3(gw), height: 0.22, fill: ink }, gg);
        for (let f = 1; f <= 4; f++) {
          el('line', { x1: f3(x0), y1: f3(gy + f * (gh / 4)), x2: f3(x0 + gw), y2: f3(gy + f * (gh / 4)), stroke: ink, 'stroke-width': 0.09 }, gg);
        }
        for (let s = 0; s < 6; s++) {
          const sx = x0 + s * (gw / 5);
          el('line', { x1: f3(sx), y1: f3(gy), x2: f3(sx), y2: f3(gy + gh), stroke: ink, 'stroke-width': 0.09 }, gg);
          const ch = (frets[s] || 'x').toLowerCase();
          if (ch === 'x') {
            el('text', { x: f3(sx), y: f3(gy - 0.14), 'text-anchor': 'middle', 'font-size': 0.58, 'font-weight': '700', fill: ink }, gg).textContent = '×';
          } else if (ch === '0' || ch === 'o') {
            el('circle', { cx: f3(sx), cy: f3(gy - 0.24), r: 0.16, fill: 'none', stroke: ink, 'stroke-width': 0.09 }, gg);
          } else {
            const fn = parseInt(ch, 10);
            if (fn >= 1 && fn <= 4) {
              el('circle', { cx: f3(sx), cy: f3(gy + (fn - 0.5) * (gh / 4)), r: 0.20, fill: ink }, gg);
            }
          }
        }
        pg.addRect(x0 - 0.2, gy - 1.35, x0 + gw + 0.2, gy + gh + 0.2, 'text');
      }

      // Harp Pedal Diagrams (@harp:D-C-B|E+F-G-A, Gould p.351)
      for (const task of deferredHarpTasks) {
        const pg = pageGuards[task.pageIdx];
        const tokens = task.spec.replace(/[^-+0^v|/]/g, '');
        const sep = tokens.includes('/') ? '/' : (tokens.includes('|') ? '|' : null);
        const [leftStr, rightStr] = sep ? tokens.split(sep) : [tokens.slice(0, 3), tokens.slice(3, 7)];
        const hw = 3.2;
        let hy = task.yBot + 2.4;
        for (let k = 0; k < 14; k++) {
          const cand = hy + k * 0.25;
          if (cand + 1.2 > task.pageH_sp - 1.2) { hy = cand; break; }
          if (pg.countPixelOverlap(task.x - hw * 0.55, cand - 0.9, task.x + hw * 0.55, cand + 0.9, 1) === 0) {
            hy = cand; break;
          }
        }
        const hg = el('g', { 'data-harp-diagram': task.spec }, task.parent);
        const xL = task.x - hw * 0.5, xR = task.x + hw * 0.5;
        const divX = xL + hw * (3.2 / 7.4);
        el('line', { x1: f3(xL), y1: f3(hy), x2: f3(xR), y2: f3(hy), stroke: ink, 'stroke-width': 0.12 }, hg);
        el('line', { x1: f3(divX), y1: f3(hy - 0.72), x2: f3(divX), y2: f3(hy + 0.72), stroke: ink, 'stroke-width': 0.13 }, hg);
        const drawPedTicks = (str, startX, step) => {
          for (let i = 0; i < str.length; i++) {
            const px = startX + i * step;
            const c = str[i];
            if (c === '-' || c === '^') {
              el('line', { x1: f3(px), y1: f3(hy), x2: f3(px), y2: f3(hy - 0.62), stroke: ink, 'stroke-width': 0.16 }, hg);
            } else if (c === '+' || c === 'v') {
              el('line', { x1: f3(px), y1: f3(hy), x2: f3(px), y2: f3(hy + 0.62), stroke: ink, 'stroke-width': 0.16 }, hg);
            } else {
              el('circle', { cx: f3(px), cy: f3(hy), r: 0.14, fill: ink }, hg);
            }
          }
        };
        drawPedTicks((leftStr || '000').slice(0, 3), xL + 0.34, 0.38);
        drawPedTicks((rightStr || '0000').slice(0, 4), divX + 0.38, 0.38);
        pg.addRect(xL - 0.2, hy - 0.85, xR + 0.2, hy + 0.85, 'text');
      }

      for (const task of deferredFbTasks) {
        const pg = pageGuards[task.pageIdx];
        const rows = task.text.split('/');
        let baseY = task.yBot + 2.0;
        const maxH = rows.length * 1.28;
        for (let k = 0; k < 18; k++) {
          const cand = baseY + k * 0.25;
          if (cand + maxH > task.pageH_sp - 1.5) { baseY = cand; break; }
          if (pg.countPixelOverlap(task.x - 0.85, cand - 1.05, task.x + 0.85, cand + maxH - 0.85, 1) === 0) {
            baseY = cand; break;
          }
        }
        rows.forEach((r, ri) => {
          el('text', {
            x: f3(task.x), y: f3(baseY + ri * 1.22), 'text-anchor': 'middle',
            'font-family': 'Georgia, "Times New Roman", serif', 'font-size': 1.16, 'font-weight': '600', fill: ink
          }, task.parent).textContent = r;
        });
        pg.addRect(task.x - 0.80, baseY - 1.0, task.x + 0.80, baseY + (rows.length - 1) * 1.22 + 0.2, 'text');
      }

      const activeBarre = new Map();
      const barreSpans = [];
      for (const ev of deferredBarreTasks) {
        const key = `${ev.pageIdx}_${ev.sysIdx}_${ev.staffIdx}`;
        if (ev.tag === 'end') {
          if (activeBarre.has(key)) {
            barreSpans.push({ st: activeBarre.get(key), endX: ev.x });
            activeBarre.delete(key);
          }
        } else {
          activeBarre.set(key, ev);
        }
      }
      for (const st of activeBarre.values()) {
        barreSpans.push({ st, endX: st.mEndX - 0.35 });
      }
      for (const { st, endX } of barreSpans) {
        const pg = pageGuards[st.pageIdx];
        const res = pg.resolveTextY(st.tag, st.x, st.sy - 2.35, 1.15, 'start', true, {
          dir: -1, minY: 3.4, maxY: st.sy - 1.1, padSp: 0.28, haloPx: 1
        });
        el('text', {
          x: f3(st.x), y: f3(res.y),
          'font-family': 'Georgia, serif', 'font-size': 1.14, 'font-weight': '700', fill: ink
        }, st.parent).textContent = st.tag;
        const startX = st.x + st.tag.length * 0.72 + 0.4;
        const ly = res.y - 0.34;
        if (endX > startX + 0.5) {
          el('line', { x1: f3(startX), y1: f3(ly), x2: f3(endX), y2: f3(ly), stroke: ink, 'stroke-width': 0.13, 'stroke-dasharray': '0.45,0.32' }, st.parent);
          el('line', { x1: f3(endX), y1: f3(ly), x2: f3(endX), y2: f3(ly + 0.58), stroke: ink, 'stroke-width': 0.13 }, st.parent);
        }
        pg.addRect(st.x, ly - 0.6, endX, ly + 0.6, 'text');
      }

      // Pedal line brackets (Gould p.319 / LP piano-pedal-bracket.ly)
      const activePedL = new Map();
      const pedLSpans = [];
      for (const ev of deferredPedLineTasks) {
        const key = `${ev.pageIdx}_${ev.sysIdx}`;
        if (ev.tag === 'end') {
          if (activePedL.has(key)) { pedLSpans.push({ st: activePedL.get(key), endX: ev.x }); activePedL.delete(key); }
        } else if (ev.tag === 'change') {
          if (activePedL.has(key)) activePedL.get(key).notches.push(ev.x);
        } else {
          activePedL.set(key, { ...ev, notches: [] });
        }
      }
      for (const st of activePedL.values()) pedLSpans.push({ st, endX: st.mEndX - 0.35 });
      for (const { st, endX } of pedLSpans) {
        const pg = pageGuards[st.pageIdx];
        const pedRes = pg.resolveTextY('Ped.', st.x, st.yBot + 2.45, 1.25, 'start', true, {
          dir: 1, minY: st.yBot + 1.8, maxY: st.pageH_sp - 1.2, padSp: 0.28, haloPx: 1
        });
        const py = pedRes.y;
        el('text', { x: f3(st.x), y: f3(py), 'font-family': 'Georgia, serif', 'font-size': 1.25, 'font-style': 'italic', 'font-weight': '600', fill: ink }, st.parent).textContent = 'Ped.';
        const lx0 = st.x + 2.85;
        if (endX > lx0 + 0.4) {
          const validNotches = (st.notches || []).filter(nx => nx > lx0 + 0.55 && nx < endX - 0.55).sort((a, b) => a - b);
          let pd = `M ${f3(lx0)} ${f3(py - 0.18)}`;
          for (const nx of validNotches) {
            pd += ` L ${f3(nx - 0.36)} ${f3(py - 0.18)} L ${f3(nx)} ${f3(py - 0.78)} L ${f3(nx + 0.36)} ${f3(py - 0.18)}`;
          }
          pd += ` L ${f3(endX)} ${f3(py - 0.18)} L ${f3(endX)} ${f3(py - 0.85)}`;
          const pAttrs = { d: pd, fill: 'none', stroke: ink, 'stroke-width': 0.14, 'data-role': 'pedline-bracket' };
          if (validNotches.length > 0) pAttrs['data-ped-notches'] = String(validNotches.length);
          el('path', pAttrs, st.parent);
        }
        pg.addRect(st.x, py - 0.95, endX, py + 0.25, 'text');
      }

      // Trill spanners (Gould p.136 / LP trill-spanner.ly)
      const activeTr = new Map();
      const trSpans = [];
      for (const ev of deferredTrillSpanTasks) {
        const key = `${ev.pageIdx}_${ev.sysIdx}_${ev.staffIdx}`;
        if (ev.tag === 'end') {
          if (activeTr.has(key)) { trSpans.push({ st: activeTr.get(key), endX: ev.x }); activeTr.delete(key); }
        } else {
          activeTr.set(key, ev);
        }
      }
      for (const st of activeTr.values()) trSpans.push({ st, endX: st.mEndX - 0.35 });
      for (const { st, endX } of trSpans) {
        const pg = pageGuards[st.pageIdx];
        const res = pg.resolveTextY('tr', st.x, st.sy - 2.1, 1.32, 'start', true, {
          dir: -1, minY: 3.4, maxY: st.sy - 0.9, padSp: 0.28, haloPx: 1
        });
        el('text', { x: f3(st.x), y: f3(res.y), 'font-family': 'Georgia, serif', 'font-size': 1.32, 'font-style': 'italic', 'font-weight': '700', fill: ink }, st.parent).textContent = 'tr';
        const wx0 = st.x + 1.55;
        const wy = res.y - 0.38;
        if (endX > wx0 + 0.4) {
          const steps = Math.max(4, Math.round((endX - wx0) / 0.55));
          let wd = `M ${f3(wx0)} ${f3(wy)}`;
          for (let i = 1; i <= steps; i++) {
            const px = wx0 + (endX - wx0) * (i / steps);
            const py = wy + (i % 2 === 1 ? -0.18 : 0.18);
            wd += ` L ${f3(px)} ${f3(py)}`;
          }
          el('path', { d: wd, fill: 'none', stroke: ink, 'stroke-width': 0.13, 'stroke-linejoin': 'round' }, st.parent);
        }
        pg.addRect(st.x, wy - 0.45, endX, wy + 0.45, 'text');
      }

      // Dynamic text spanners: cresc. - - - / dim. - - - (Gould p.104 / LP dynamic-text-spanner.ly)
      const activeTs = new Map();
      const tsSpans = [];
      for (const ev of deferredTextSpanTasks) {
        const key = `${ev.pageIdx}_${ev.sysIdx}`;
        if (ev.tag === 'end') {
          if (activeTs.has(key)) { tsSpans.push({ st: activeTs.get(key), endX: ev.x }); activeTs.delete(key); }
        } else {
          activeTs.set(key, ev);
        }
      }
      for (const st of activeTs.values()) tsSpans.push({ st, endX: st.mEndX - 0.35 });
      for (const { st, endX } of tsSpans) {
        const pg = pageGuards[st.pageIdx];
        const res = pg.resolveTextY(st.tag, st.x, st.yBot + 1.95, 1.24, 'start', true, {
          dir: 1, minY: st.yBot + 0.85, maxY: st.pageH_sp - 2.0, padSp: 0.28, haloPx: 1
        });
        el('text', { x: f3(st.x), y: f3(res.y), 'font-family': 'Georgia, serif', 'font-size': 1.24, 'font-style': 'italic', 'font-weight': '600', fill: ink }, st.parent).textContent = st.tag;
        const dx0 = st.x + st.tag.length * 0.62 + 0.45;
        const dy = res.y - 0.32;
        if (endX > dx0 + 0.5) {
          el('line', { x1: f3(dx0), y1: f3(dy), x2: f3(endX), y2: f3(dy), stroke: ink, 'stroke-width': 0.12, 'stroke-dasharray': '0.45,0.45' }, st.parent);
        }
        pg.addRect(st.x, dy - 0.45, endX, dy + 0.45, 'text');
      }

      for (const task of deferredPedalTasks) {
        const pg = pageGuards[task.pageIdx];
        const isRel = task.text === 'ped*';
        const txt = isRel ? '*' : (task.text === 'ped' ? 'Ped.' : task.text);
        const res = pg.resolveTextY(txt, task.x, task.yBot + 2.35, 1.48, 'middle', !isRel, {
          dir: 1, minY: task.yBot + 1.0, maxY: task.pageH_sp - 2.2, padSp: 0.35, haloPx: 1
        });
        el('text', {
          x: f3(task.x), y: f3(res.y), 'text-anchor': 'middle',
          'font-family': 'Georgia, serif', 'font-size': isRel ? 1.85 : 1.45,
          'font-style': isRel ? 'normal' : 'italic', 'font-weight': isRel ? '700' : '600', fill: ink
        }, task.parent).textContent = txt;
      }

      // Group Ottava start/end markers into brackets per (pageIdx, sysIdx, staffIdx)
      const activeOttStart = new Map();
      const ottSpans = [];
      for (const ev of deferredOttavaTasks) {
        const key = `${ev.pageIdx}_${ev.sysIdx}_${ev.staffIdx}`;
        if (ev.tag === '8va' || ev.tag === '8vb' || ev.tag === '15ma' || ev.tag === '15mb') {
          activeOttStart.set(key, ev);
        } else if (ev.tag === '8end' && activeOttStart.has(key)) {
          const st = activeOttStart.get(key);
          ottSpans.push({ st, endX: ev.x + 0.75 });
          activeOttStart.delete(key);
        }
      }
      for (const st of activeOttStart.values()) {
        ottSpans.push({ st, endX: st.mEndX - 0.35 });
      }
      for (const { st, endX } of ottSpans) {
        const pg = pageGuards[st.pageIdx];
        const isUp = st.tag === '8va' || st.tag === '15ma';
        const lbl = st.tag;
        const syRef = isUp ? (st.sy - 2.5) : (st.yBot + 2.5);
        const res = pg.resolveTextY(lbl, st.x, syRef, 1.18, 'start', true, {
          dir: isUp ? -1 : 1,
          minY: isUp ? 3.5 : (st.yBot + 0.9),
          maxY: isUp ? (st.sy - 1.1) : (st.pageH_sp - 2.2),
          padSp: 0.30, haloPx: 1
        });
        let textY = res.y;
        const stepDir = isUp ? -1 : 1;
        const spanEnd = Math.max(endX, st.x + (lbl.length >= 4 ? 2.95 : 2.25));
        for (let k = 0; k < 28; k++) {
          const candY = textY + stepDir * k * 0.28;
          if (isUp && candY < 3.5) { textY = candY; break; }
          if (!isUp && candY > st.pageH_sp - 2.2) { textY = candY; break; }
          if (pg.countPixelOverlap(st.x - 0.1, candY - 0.95, spanEnd + 0.15, candY + 0.35, 1) === 0) {
            textY = candY;
            break;
          }
        }
        const ly = textY - 0.36;
        const parent = st.parent;
        el('text', {
          x: f3(st.x), y: f3(textY), 'data-ottava': lbl,
          'font-family': 'Georgia, serif', 'font-size': 1.18, 'font-style': 'italic', 'font-weight': '700', fill: ink
        }, parent).textContent = lbl;
        const lineStartX = st.x + (lbl.length >= 4 ? 2.95 : 2.25);
        if (endX > lineStartX + 0.6) {
          el('line', {
            x1: f3(lineStartX), y1: f3(ly), x2: f3(endX), y2: f3(ly),
            stroke: ink, 'stroke-width': 0.14, 'stroke-dasharray': '0.45,0.35'
          }, parent);
          el('line', {
            x1: f3(endX), y1: f3(ly), x2: f3(endX), y2: f3(ly + (isUp ? 0.65 : -0.65)),
            stroke: ink, 'stroke-width': 0.14
          }, parent);
        }
        pg.addRect(st.x, ly - 0.65, endX, ly + 0.65, 'text');
      }

      for (const task of deferredVoltaTasks) {
        const pg = pageGuards[task.pageIdx];
        let vy = task.yStaff1 - 2.35;
        for (let k = 0; k < 24; k++) {
          const cand = vy - k * 0.25;
          if (cand < 3.4) { vy = cand; break; }
          if (pg.countPixelOverlap(task.x0, cand - 0.25, task.x1, cand + 1.15, 1) === 0) {
            vy = cand;
            break;
          }
        }
        const hookH = 1.25;
        let d = `M ${f3(task.x0)} ${f3(vy + hookH)} L ${f3(task.x0)} ${f3(vy)} L ${f3(task.x1)} ${f3(vy)}`;
        if (!task.openRight) d += ` L ${f3(task.x1)} ${f3(vy + hookH)}`;
        el('path', { d, fill: 'none', stroke: ink, 'stroke-width': 0.14 }, task.parent);
        el('text', {
          x: f3(task.x0 + 0.45), y: f3(vy + 1.05),
          'font-family': 'Georgia, serif', 'font-size': 1.15, 'font-weight': '700', fill: ink
        }, task.parent).textContent = task.text;
        pg.addRect(task.x0, vy - 0.15, task.x1, vy + 1.20, 'text');
      }

      for (const task of deferredMeasNumTasks) {
        const pg = pageGuards[task.pageIdx];
        let mxUse = task.x;
        let res = pg.resolveTextY(task.text, mxUse, task.preferredY, 1.12, 'start', false, {
          dir: -1, minY: task.minY, maxY: task.maxY, padSp: 0.35, haloPx: 1
        });
        if (res.residualOverlaps > 0) {
          for (const dxTry of [-1.6, -0.9, 2.35, 3.4, 4.6, 5.8]) {
            const candX = Math.max(0.4, task.x + dxTry);
            const candRes = pg.resolveTextY(task.text, candX, task.preferredY, 1.12, 'start', false, {
              dir: -1, minY: task.minY, maxY: task.maxY, padSp: 0.35, haloPx: 1
            });
            if (candRes.residualOverlaps < res.residualOverlaps) {
              res = candRes;
              mxUse = candX;
              if (res.residualOverlaps === 0) break;
            }
          }
        }
        this.pixelGuardStats.checked++;
        if (res.nudged || mxUse !== task.x) this.pixelGuardStats.nudged++;
        this.pixelGuardStats.residualOverlaps += res.residualOverlaps;
        recordTextDiag('Measure#', task, res);
        el('text', {
          class: 'measure-num-text',
          x: mxUse, y: res.y,
          'font-family': 'Georgia, serif', 'font-size': 1.12,
          'font-style': 'italic', fill: mutedColor
        }, task.parent).textContent = task.text;
      }

      for (const task of deferredMarkTasks) {
        const pg = pageGuards[task.pageIdx];
        const { dm } = task;
        let markY = task.preferredMarkY;
        const baseDynX = dm.colX;
        let dynX = baseDynX;
        if (dm.dynamic) {
          let res = pg.resolveTextY(dm.dynamic, dynX, task.preferredMarkY, 1.55, 'middle', true, {
            dir: task.dynDir || 1, minY: task.minMarkY, maxY: task.maxMarkY, padSp: 0.35, haloPx: 1,
            tryBidirectional: task.tryBidirectional
          });
          if (res.residualOverlaps > 0) {
            for (const dx of [-0.45, 0.45, -0.9, 0.9, -1.35, 1.35, -1.8, 1.8, 2.25, -2.25]) {
              const candX = baseDynX + dx;
              const cand = pg.resolveTextY(dm.dynamic, candX, task.preferredMarkY, 1.55, 'middle', true, {
                dir: task.dynDir || 1, minY: task.minMarkY, maxY: task.maxMarkY, padSp: 0.35, haloPx: 1,
                tryBidirectional: task.tryBidirectional
              });
              if (cand.residualOverlaps < res.residualOverlaps) {
                dynX = candX;
                res = cand;
                if (res.residualOverlaps === 0) break;
              }
            }
          }
          markY = res.y;
          this.pixelGuardStats.checked++;
          if (res.nudged) this.pixelGuardStats.nudged++;
          this.pixelGuardStats.residualOverlaps += res.residualOverlaps;
          recordTextDiag('Dynamic', { pageIdx: task.pageIdx, x: dynX, text: dm.dynamic }, res);
          el('text', {
            class: 'dynamic-text',
            x: dynX, y: markY, 'text-anchor': 'middle',
            'font-family': 'Georgia, serif', 'font-size': 1.55,
            'font-style': 'italic', 'font-weight': 'bold', fill: ink
          }, task.parent).textContent = dm.dynamic;
        }
        if (dm.hairpin) {
          const startX = dm.dynamic ? (dynX + 1.75) : dm.colX;
          const availW = dm.mEndX - startX - 1.0;
          const hw = Math.min(availW, Math.max(5.5, availW * 0.78));
          if (hw > 1.2) {
            let hy = markY - 0.40;
            // Direct pixel corridor finder: locate the widest collision-free vertical corridor
            // between treble slurs/beams and bass staff, then center the hairpin inside it.
            if (task.tryBidirectional) {
              const yStart = task.minMarkY + 0.50;
              const yEnd = task.maxMarkY - 0.50;
              const scanCorridor = (halo) => {
                let bMid = hy, bSpan = -1, rStart = null;
                for (let y = yStart; y <= yEnd + 0.01; y += 0.20) {
                  const free = y <= yEnd && pg.countPixelOverlap(startX, y - 0.42, startX + hw, y + 0.42, halo) === 0;
                  if (free && rStart === null) {
                    rStart = y;
                  } else if (!free && rStart !== null) {
                    const span = (y - 0.20) - rStart;
                    const mid = (rStart + (y - 0.20)) * 0.5;
                    if (span > bSpan + 0.05 || (Math.abs(span - bSpan) <= 0.05 && Math.abs(mid - hy) < Math.abs(bMid - hy))) {
                      bSpan = span;
                      bMid = mid;
                    }
                    rStart = null;
                  }
                }
                return { bestMid: bMid, bestSpan: bSpan };
              };
              let cRes = scanCorridor(2);
              if (cRes.bestSpan < 0) cRes = scanCorridor(1);
              if (cRes.bestSpan >= 0) {
                hy = cRes.bestMid;
              } else {
                let minOv = Infinity, minY = hy;
                for (let y = yStart; y <= yEnd; y += 0.20) {
                  const ov = pg.countPixelOverlap(startX, y - 0.42, startX + hw, y + 0.42, 1);
                  if (ov < minOv) { minOv = ov; minY = y; }
                }
                hy = minY;
              }
            } else if (pg.countPixelOverlap(startX, hy - 0.42, startX + hw, hy + 0.42, 2) > 0) {
              for (let k = 1; k <= 32; k++) {
                const cand = hy + k * 0.15;
                if (cand + 0.42 > task.maxMarkY) break;
                if (pg.countPixelOverlap(startX, cand - 0.42, startX + hw, cand + 0.42, 2) === 0) {
                  hy = cand; break;
                }
              }
            }
            const d = dm.hairpin === '<'
              ? `M ${f3(startX)} ${f3(hy)} L ${f3(startX + hw)} ${f3(hy - 0.38)} M ${f3(startX)} ${f3(hy)} L ${f3(startX + hw)} ${f3(hy + 0.38)}`
              : `M ${f3(startX)} ${f3(hy - 0.38)} L ${f3(startX + hw)} ${f3(hy)} M ${f3(startX)} ${f3(hy + 0.38)} L ${f3(startX + hw)} ${f3(hy)}`;
            const hpInfo = pg.inspectPixelOverlap(startX, hy - 0.42, startX + hw, hy + 0.42, 1);
            this.pixelGuardStats.checked++;
            this.pixelGuardStats.residualOverlaps += hpInfo.hits;
            if (hpInfo.hits > 0) {
              this.diagnostics.push({
                code: 'HAIRPIN_OVERLAP', severity: 'error', pageIdx: task.pageIdx,
                label: `Hairpin "${dm.hairpin}" ↔ ${hpInfo.layers.join('+') || 'INK'} (${hpInfo.hits}px)`,
                x: startX, y: hy,
                box: { x0: startX, y0: hy - 0.42, x1: startX + hw, y1: hy + 0.42 },
                overlapPx: hpInfo.hits, layers: hpInfo.layers
              });
            }
            el('path', { d, stroke: ink, 'stroke-width': 0.125 * boost, fill: 'none' }, task.parent);
            pg.addRect(startX, hy - 0.42, startX + hw, hy + 0.42, 'hairpin');
          }
        }
      }

      this.pageGuards = pageGuards;

      // Optional Hitbox & Diagnostic Overlays
      if (overlays.hitboxes) {
        pageGuards.forEach((pg, pIdx) => {
          const ov = pageOverlayLayers[pIdx];
          if (!ov) return;
          for (const b of pg.outlines) {
            if (b.kind === 'staff') continue;
            const stroke = b.kind === 'slur' ? '#ec4899' : b.kind === 'text' ? '#10b981' : b.kind === 'beam' ? '#3b82f6' : '#f59e0b';
            el('rect', { x: b.x0, y: b.y0, width: Math.max(0.05, b.x1 - b.x0), height: Math.max(0.05, b.y1 - b.y0), fill: 'none', stroke, 'stroke-width': 0.08, opacity: '0.65' }, ov);
          }
        });
      }
      for (const diag of this.diagnostics) {
        if (!diag.box) continue;
        const ov = pageOverlayLayers[diag.pageIdx];
        if (!ov) continue;
        el('rect', {
          x: diag.box.x0 - 0.25, y: diag.box.y0 - 0.25,
          width: (diag.box.x1 - diag.box.x0) + 0.5, height: (diag.box.y1 - diag.box.y0) + 0.5,
          fill: 'rgba(239, 68, 68, 0.14)', stroke: '#ef4444', 'stroke-width': 0.18, 'stroke-dasharray': '0.35,0.2'
        }, ov);
      }

      // Atomic off-DOM swap — zero flicker, zero jitter
      container.replaceChildren(frag);

      this.telemetry = {
        ms: performance.now() - t0,
        pages: pages.length,
        systems: systems.length,
        measures: score.measureCount,
        notes: totalNotes,
        keyBadge: keySig.badge
      };
      return this.telemetry;
    }
  }

