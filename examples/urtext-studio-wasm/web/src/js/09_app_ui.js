  /* =========================================================================
     SECTION 8: APPLICATION STATE, TRANSPORT, LOOPING & WAIT MODE
     ========================================================================= */
  const state = {
    presetId: 'bach_prelude',
    dsl: PRESET_SCORES.bach_prelude.dsl,
    score: null,
    waitMode: false,
    ekfFollow: false,
    balanceMode: 'balanced',
    lastHitTimeMs: 0,
    lastHitBeat: -1,
    isPlaying: false,
    playAnchorAudioTime: 0,
    playAnchorBeat: 0,
    bpm: 80,
    zoom: 1.0,
    transpose: 0,
    viewMode: 'page',
    autoTurn: true,
    currentPage: 0,
    lastScrolledSys: -1,
    theme: 'cream',
    hand: 'both',
    guitarView: 'both',
    capo: 0,
    clefOverrides: {},
    partOverrides: {},
    metronome: false,
    loopEnabled: false,
    loopStartBar: 1,
    loopEndBar: 4,
    overlays: { skylines: false, springs: false, beziers: false, hitboxes: false },
    currentBeat: 0,
    nextEventIdx: 0,
    lastFrameTime: 0,
    waitTargetBeat: 0,
    waitTargetMidis: []
  };

  const engraver = new UrtextEngraver();
  const audio = new AudioEngine();
  let flatEvents = [];
  const activeNoteIds = new Set();
  const nextActiveIdsScratch = new Set();
  const waitTargetEls = new Set();
  const hitNoteEls = new Set();
  let tBeatEl = null;
  function clearWaitTargets() {
    for (const n of waitTargetEls) n.classList.remove('wait-target');
    waitTargetEls.clear();
  }
  function clearHitNotes() {
    for (const n of hitNoteEls) n.classList.remove('hit-note');
    hitNoteEls.clear();
  }
  const noteElById = new Map();
  let activeCursorPage = -1;
  let lastMetroBeat = -1;
  let lastViewportW = 0;
  let redrawQueued = false;
  let schedulerTimer = null;

  const $ = (id) => document.getElementById(id);

  let toastTimer = null;
  function showToast(msg) {
    const t = $('toast');
    if (!t) return;
    t.textContent = msg;
    t.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.remove('show'), 2500);
  }

  function getViewportWidth() {
    const vp = $('score-viewport');
    return Math.round(Math.min(960, Math.max(520, (vp.clientWidth || 960) - 38)));
  }

  function scheduleEngrave() {
    if (redrawQueued) return;
    redrawQueued = true;
    queueMicrotask(() => {
      redrawQueued = false;
      reEngrave();
    });
  }

  function buildVoiceSeq(voice, inheritedMarks) {
    const slurRoleById = new Map();
    for (const sl of (voice.slurs || [])) {
      const ids = sl.noteIds || [];
      for (let i = 0; i < ids.length; i++) {
        slurRoleById.set(ids[i], i === 0 ? 'start' : (i === ids.length - 1 ? 'end' : 'mid'));
      }
    }
    const seq = [];
    let hasOwnDyn = false;
    for (const m of voice.measures) {
      for (const ev of m) {
        if (ev.dynamic || ev.hairpin) hasOwnDyn = true;
        seq.push({ ...ev, slurPos: slurRoleById.get(ev.id) || 'none' });
      }
    }
    // Grand-staff & inner-voice inheritance: attach inherited dynamics/hairpins at matching beats without overriding explicit ones
    if (inheritedMarks && inheritedMarks.length > 0) {
      let mi = 0;
      for (let i = 0; i < seq.length && mi < inheritedMarks.length; i++) {
        while (mi < inheritedMarks.length && inheritedMarks[mi].beat <= seq[i].beat + 1e-4) {
          const mk = inheritedMarks[mi++];
          if (mk.dynamic && !seq[i].dynamic) seq[i].dynamic = mk.dynamic;
          if (mk.hairpin && !seq[i].hairpin) seq[i].hairpin = mk.hairpin;
        }
      }
    }
    const marks = [];
    for (const ev of seq) {
      if (ev.dynamic || ev.hairpin) marks.push({ beat: ev.beat, dynamic: ev.dynamic, hairpin: ev.hairpin });
    }
    return { seq, marks };
  }

  const DYN_LEVEL_MAP = {
    ppp: 0.16, pp: 0.24, p: 0.34, mp: 0.46, mf: 0.58,
    f: 0.74, ff: 0.90, fff: 1.06, sfz: 1.08, fp: 0.92,
  };

  function shapeOrganicDynamics(seq, rawPerfList) {
    const n = seq.length;
    if (n === 0) return [];
    const baseGains = new Float32Array(n);
    const isSudden = new Uint8Array(n);
    const isExplicit = new Uint8Array(n);
    const hpStart = new Int8Array(n);

    // 1. Seed perceptual target gains anchored to musical dB spacing (no 20:1 brick walls)
    let curLevel = DYN_LEVEL_MAP.mf;
    for (let i = 0; i < n; i++) {
      const ev = seq[i];
      const raw = rawPerfList && rawPerfList[i];
      if (ev.dynamic && DYN_LEVEL_MAP[ev.dynamic] != null) {
        curLevel = DYN_LEVEL_MAP[ev.dynamic];
        isExplicit[i] = 1;
        if (ev.dynamic === 'sfz' || ev.dynamic === 'fp') isSudden[i] = 1;
      } else if (raw && Number.isFinite(raw.dynGain) && raw.dynGain > 0 && !ev.hairpin) {
        // Gentle musical compression around mf (0.56) preserving monotonic ordering
        curLevel = clamp(Math.pow(clamp(raw.dynGain, 0.05, 1.50) / 0.56, 0.62) * 0.56, 0.14, 1.12);
      }
      baseGains[i] = curLevel;
      if (ev.hairpin === '<') hpStart[i] = 1;
      else if (ev.hairpin === '>') hpStart[i] = -1;
    }

    // 2. Perceptual log-gain (equal-dB) smoothstep interpolation across hairpins
    const shaped = new Float32Array(baseGains);
    let i = 0;
    while (i < n) {
      if (hpStart[i] !== 0) {
        const dir = hpStart[i];
        const b0 = seq[i].beat;
        const g0 = Math.max(0.10, shaped[i]);
        let endIdx = Math.min(n - 1, i + 1);
        let g1 = dir > 0 ? clamp(g0 * 1.52, 0.24, 1.06) : clamp(g0 * 0.62, 0.14, 0.90);
        for (let j = i + 1; j < n; j++) {
          const dt = seq[j].beat - b0;
          if (dt > 16.0) break;
          endIdx = j;
          if (isExplicit[j]) {
            g1 = Math.max(0.10, baseGains[j]);
            break;
          }
          if (seq[j].hairpinEnd || hpStart[j] !== 0) {
            if (hpStart[j] !== 0) endIdx = Math.max(i + 1, j - 1);
            break;
          }
        }
        const b1 = Math.max(b0 + 0.25, seq[endIdx].beat);
        const ln0 = Math.log(g0);
        const ln1 = Math.log(Math.max(0.10, g1));
        for (let j = i; j <= endIdx; j++) {
          const t = clamp((seq[j].beat - b0) / (b1 - b0), 0, 1);
          const s = t * t * (3 - 2 * t);
          const u = 0.40 * t + 0.60 * s;
          shaped[j] = Math.exp(ln0 + (ln1 - ln0) * u);
        }
        i = endIdx + 1;
        continue;
      }
      i++;
    }

    // 3. Soft exponential transition follower across terraced dynamic changes
    //    (keeps sfz/fp crisp and immediate; smooths abrupt @mp <-> @mf <-> @p <-> @f steps)
    const outGains = new Float32Array(shaped);
    let prev = outGains[0];
    let prevBeat = seq[0].beat;
    for (let k = 1; k < n; k++) {
      const db = Math.max(0.0, seq[k].beat - prevBeat);
      prevBeat = seq[k].beat;
      if (isSudden[k]) {
        prev = outGains[k];
        continue;
      }
      const target = outGains[k];
      const deltaDb = Math.abs(Math.log(Math.max(0.05, target) / Math.max(0.05, prev)));
      if (deltaDb > 0.08 && db > 0) {
        // Organic ~0.75-beat time constant so shifts breathe over a phrase instead of clicking/stepping
        const tauBeats = 0.75;
        const alpha = 1 - Math.exp(-db / tauBeats);
        const lnCur = Math.log(Math.max(0.05, prev)) + (Math.log(Math.max(0.05, target)) - Math.log(Math.max(0.05, prev))) * alpha;
        outGains[k] = Math.exp(lnCur);
      }
      prev = outGains[k];
    }

    // 4. Couple gentle velocity-dependent attack, brightness & micro-phrase breathing
    const bPerBar = (state.score && state.score.meta && state.score.meta.timeSig && state.score.meta.timeSig.beatsPerMeasure) || 4;
    const out = new Array(n);
    for (let k = 0; k < n; k++) {
      const ev = seq[k];
      const base = (rawPerfList && rawPerfList[k]) || {
        dynGain: 0.56, gate: ev.beats >= 2 ? 0.95 : 0.87,
        attackScale: 1.0, brightness: 1.0, sustainScale: 1.0,
        releaseSec: ev.beats >= 2 ? 0.22 : 0.11, fpDrop: false,
      };
      // Subtle human metric breathing: slight lift on downbeat, gentle easing on inner subdivisions
      const barPos = ((ev.beat % bPerBar) + bPerBar) % bPerBar;
      const phraseWave = 1.0 + 0.032 * Math.cos((barPos / bPerBar) * Math.PI * 2);
      const dynGain = clamp(outGains[k] * phraseWave, 0.12, 1.18);
      const normDyn = clamp((dynGain - 0.18) / 0.88, 0, 1);
      const dynAtk = 1.24 - normDyn * 0.34;      // pp gentler onset (1.24x), ff firmer (0.90x)
      const dynBright = 0.86 + normDyn * 0.26;   // pp warmer (0.86x), ff brighter (1.12x)
      out[k] = {
        dynGain,
        gate: base.gate,
        attackScale: clamp((base.attackScale || 1.0) * dynAtk, 0.72, 1.65),
        brightness: clamp((base.brightness || 1.0) * dynBright, 0.70, 1.45),
        sustainScale: base.sustainScale || 1.0,
        releaseSec: base.releaseSec || (ev.beats >= 2 ? 0.22 : 0.11),
        fpDrop: Boolean(base.fpDrop),
      };
    }
    return out;
  }

  function realizeVoiceWithRattleWasm(voice, voiceIdx, inheritedMarks) {
    const { seq, marks } = buildVoiceSeq(voice, inheritedMarks);
    // Primary path: execute formally bounded `realize_performance_events` in Rattle WASM (`urtext_engine.wasm`)
    const rawPerfList = (urtextWasm && typeof urtextWasm.realizePerformance === 'function') ? urtextWasm.realizePerformance(seq) : null;
    const perfList = shapeOrganicDynamics(seq, rawPerfList);
    const realized = [];
    for (let i = 0; i < seq.length; i++) {
      const ev = seq[i];
      if (ev.isRest || !ev.pitches.length) continue;
      const perf = perfList[i] || {
        dynGain: 0.56, gate: ev.beats >= 2 ? 0.95 : 0.87,
        attackScale: 1.0, brightness: 1.0, sustainScale: 1.0,
        releaseSec: ev.beats >= 2 ? 0.22 : 0.11, fpDrop: false,
      };
      realized.push({ ...ev, voiceIdx, perf });
    }
    return { realized, marks };
  }

  function rebuildFlatEvents() {
    flatEvents = [];
    if (!state.score) return;
    const v1Res = realizeVoiceWithRattleWasm(state.score.v1, 0, null);
    flatEvents.push(...v1Res.realized);
    let sharedMarks = v1Res.marks.slice();
    if (state.score.v1b) {
      const v1bRes = realizeVoiceWithRattleWasm(state.score.v1b, 2, v1Res.marks);
      flatEvents.push(...v1bRes.realized);
      sharedMarks = [...v1Res.marks, ...v1bRes.marks].sort((a, b) => a.beat - b.beat);
    }
    if (state.score.v2) {
      const v2Res = realizeVoiceWithRattleWasm(state.score.v2, 1, sharedMarks);
      flatEvents.push(...v2Res.realized);
    }
    if (state.score.v2b) {
      const v2bRes = realizeVoiceWithRattleWasm(state.score.v2b, 5, sharedMarks);
      flatEvents.push(...v2bRes.realized);
    }
    if (state.score.v3) {
      const v3Res = realizeVoiceWithRattleWasm(state.score.v3, 3, sharedMarks);
      flatEvents.push(...v3Res.realized);
    }
    if (state.score.v4) {
      const v4Res = realizeVoiceWithRattleWasm(state.score.v4, 4, sharedMarks);
      flatEvents.push(...v4Res.realized);
    }
    flatEvents.sort((a, b) => a.beat - b.beat);
  }

  function syncPageVisibility() {
    const container = $('pages-container');
    container.classList.toggle('page-mode', state.viewMode === 'page');
    container.querySelectorAll('.paper-sheet').forEach((sheet, idx) => {
      sheet.classList.toggle('active-page', idx === state.currentPage);
    });
    $('page-indicator').textContent = `${state.currentPage + 1} / ${engraver.pageCount}`;
    $('btn-page-prev').disabled = state.currentPage <= 0;
    $('btn-page-next').disabled = state.currentPage >= engraver.pageCount - 1;
    $('btn-view-mode').textContent = state.viewMode === 'page' ? 'Page' : 'Scroll';
    if (state.viewMode === 'page') $('score-viewport').scrollTop = 0;
  }

  function goToPage(pageIdx, jumpPlayback = false) {
    const clamped = clamp(pageIdx, 0, engraver.pageCount - 1);
    state.currentPage = clamped;
    syncPageVisibility();
    if (state.viewMode === 'scroll') {
      const sheet = $('pages-container').querySelector(`.paper-sheet[data-page="${clamped}"]`);
      if (sheet) sheet.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
    if (jumpPlayback) {
      const firstM = engraver.measureRects.find(m => m.pageIdx === clamped);
      if (firstM) jumpToBeat(firstM.startBeat);
    }
  }

  function reEngrave() {
    try {
      const parsed = parseScoreDSL(state.dsl, state.transpose);
      state.score = parsed;

      const isPiano = parsed.meta.instrument === 'piano';
      const isGuitar = parsed.meta.instrument === 'guitar';
      $('qs-piano-hands').style.display = isPiano ? 'inline-flex' : 'none';
      $('qs-guitar-view').style.display = isGuitar ? 'inline-flex' : 'none';
      $('key-badge').textContent = parsed.meta.keySpec.badge;
      $('loop-start').max = String(parsed.measureCount);
      $('loop-end').max = String(parsed.measureCount);

      const vpW = getViewportWidth();
      lastViewportW = vpW;
      const tel = engraver.engrave(parsed, {
        viewportWidth: vpW,
        zoom: state.zoom,
        guitarView: state.guitarView,
        capo: state.capo,
        paperTheme: state.theme,
        overlays: state.overlays,
        activePage: state.currentPage,
        clefOverrides: state.clefOverrides,
        partOverrides: state.partOverrides,
        fitOnePage: Boolean(window.__urtextFitOnePage)
      });

      if (state.currentPage >= engraver.pageCount) state.currentPage = Math.max(0, engraver.pageCount - 1);
      syncClefControls();
      syncPageVisibility();
      rebuildFlatEvents();

      $('t-ms').textContent = `${tel.ms.toFixed(2)} ms`;
      if (typeof refreshWasmTelemetry === 'function') refreshWasmTelemetry();
      $('t-pages').textContent = String(tel.pages);
      $('t-sys').textContent = String(tel.systems);
      $('t-meas').textContent = String(tel.measures);
      $('t-notes').textContent = String(tel.notes);
      $('t-key').textContent = tel.keyBadge;

      const status = $('dsl-status');
      if (parsed.errors.length > 0) {
        status.className = 'dsl-status error';
        status.textContent = `⚠ ${parsed.errors[0]}`;
      } else {
        status.className = 'dsl-status';
        status.textContent = `✓ Engraved ${tel.measures} bars (${tel.pages} pages) in ${tel.ms.toFixed(2)} ms`;
      }

      if (typeof refreshDiagnosticsUI === 'function') refreshDiagnosticsUI();
      bindScoreInteractions();
      updateCursorAtBeat(state.currentBeat, false);
      if (state.waitMode) setWaitTargetAtBeat(state.currentBeat);
    } catch (err) {
      console.error('Urtext Engraver Error:', err);
      const status = $('dsl-status');
      if (status) {
        status.className = 'dsl-status error';
        status.textContent = `⚠ Render error: ${err.message}`;
      }
    }
  }

  function bindScoreInteractions() {
    const container = $('pages-container');
    const tooltip = $('note-tooltip');
    noteElById.clear();
    waitTargetEls.clear();
    hitNoteEls.clear();
    activeNoteIds.clear();
    activeCursorPage = -1;

    container.querySelectorAll('svg[data-page]').forEach(svg => {
      const pageIdx = parseInt(svg.getAttribute('data-page'), 10);
      svg.addEventListener('click', (e) => {
        const r = svg.getBoundingClientRect();
        const vb = svg.viewBox && svg.viewBox.baseVal;
        if (!vb || r.width <= 0 || r.height <= 0) return;
        const sx = vb.x + ((e.clientX - r.left) / r.width) * vb.width;
        const sy = vb.y + ((e.clientY - r.top) / r.height) * vb.height;
        const nhits = engraver.noteHits;
        for (let i = 0; i < nhits.length; i++) {
          const nh = nhits[i];
          if (nh.pageIdx === pageIdx) {
            const dx = sx - nh.x, dy = sy - nh.y;
            if (dx * dx + dy * dy <= nh.r2) {
              nh.el.dispatchEvent(new MouseEvent('click', { bubbles: true }));
              return;
            }
          }
        }
        const rects = engraver.measureRects;
        for (let i = 0; i < rects.length; i++) {
          const mr = rects[i];
          if (mr.pageIdx === pageIdx && sx >= mr.x && sx <= mr.x + mr.w && sy >= mr.y - 1.5 && sy <= mr.y + mr.h + 1.5) {
            jumpToBeat(mr.startBeat);
            return;
          }
        }
      });
    });

    container.querySelectorAll('.note-group').forEach(ng => {
      const nid = ng.getAttribute('data-note-id');
      if (nid != null) noteElById.set(nid, ng);
      ng.addEventListener('mouseenter', () => {
        const midis = ng.getAttribute('data-midi').split(',').map(Number);
        const beat = parseFloat(ng.getAttribute('data-beat'));
        const meas = ng.getAttribute('data-measure');
        const names = ng.getAttribute('data-names') || midis.map(midiToName).join(' + ');
        tooltip.textContent = `${names}  |  MIDI ${midis.join(',')}  |  Bar ${meas} · Beat ${(beat + 1).toFixed(2)}`;
        tooltip.style.opacity = '1';
      });
      ng.addEventListener('mousemove', (e) => {
        tooltip.style.left = `${e.clientX}px`;
        tooltip.style.top = `${e.clientY}px`;
      });
      ng.addEventListener('mouseleave', () => { tooltip.style.opacity = '0'; });
      ng.addEventListener('click', (e) => {
        e.stopPropagation();
        const midis = ng.getAttribute('data-midi').split(',').map(Number);
        const beat = parseFloat(ng.getAttribute('data-beat'));
        jumpToBeat(beat);
        if (!state.isPlaying) {
          audio.ensureContext();
          const staffIdx = parseInt(ng.getAttribute('data-staff') || '0', 10) || 0;
          midis.forEach(m => audio.playNote(m, 0.55, state.score.meta.instrument, audio.ctx.currentTime, 0.72, {
            chordSize: midis.length,
            scoreMeta: state.score.meta,
            staffIdx
          }));
        }
      });
    });
  }

  function syncPlayAnchor(beat = state.currentBeat) {
    if (audio.ctx) {
      state.playAnchorAudioTime = audio.ctx.currentTime + 0.025;
      state.playAnchorBeat = beat;
    }
  }

  function isVoiceAllowedForPractice(ev) {
    if (!state.score || !ev) return false;
    const isGrand = state.score.meta.instrument === 'piano';
    if (!isGrand || state.hand === 'both') return true;
    if (state.hand === 'rh') return ev.voiceIdx === 0 || ev.voiceIdx === 2;
    if (state.hand === 'lh') return ev.voiceIdx === 1;
    return true;
  }

  function scheduleEventAudio(ev, schedTime, durSec, resumeOpts = null) {
    if (!state.score) return;
    const isGrand = state.score.meta.instrument === 'piano';
    if (!isVoiceAllowedForPractice(ev)) return;
    const chordSize = ev.pitches.length;
    const perf = ev.perf || { dynGain: 0.56, gate: 0.88, attackScale: 1.0, brightness: 1.0, sustainScale: 1.0, releaseSec: 0.11, fpDrop: false };
    // Cap legato overlap to <= 38ms so harmony stays crystal clear at slow tempos
    let effGate = perf.gate;
    if (effGate > 1.0 && ev.articulation !== 'ferm') {
      const maxOverlapSec = 0.038;
      effGate = Math.min(effGate, 1.0 + maxOverlapSec / Math.max(0.08, durSec));
    }
    if (resumeOpts && resumeOpts.gateCap != null) effGate = Math.min(effGate, resumeOpts.gateCap);
    const atkScale = resumeOpts && resumeOpts.attackScale != null ? resumeOpts.attackScale : perf.attackScale;
    const bright = (resumeOpts && resumeOpts.brightnessMul != null) ? (perf.brightness * resumeOpts.brightnessMul) : perf.brightness;

    ev.pitches.forEach(p => {
      const isBass = isGrand ? (ev.voiceIdx === 1) : (p.midi < 60);
      let balMul = isBass ? 1.18 : (ev.voiceIdx === 2 ? 0.74 : 1.0);
      if (state.balanceMode === 'melody') balMul = isBass ? 0.90 : (ev.voiceIdx === 2 ? 0.80 : 1.12);
      else if (state.balanceMode === 'bass') balMul = isBass ? 1.38 : 0.78;
      const vol = clamp(perf.dynGain * balMul, 0.05, 1.65);
      const staffIdx = (ev.voiceIdx === 1 || ev.voiceIdx === 5) ? 1 : (ev.voiceIdx === 3 ? 2 : (ev.voiceIdx === 4 ? 3 : 0));
      audio.playNote(p.midi, durSec, state.score.meta.instrument, schedTime, vol, {
        chordSize,
        gate: effGate,
        attackScale: atkScale,
        brightness: bright,
        sustainScale: perf.sustainScale,
        releaseSec: perf.releaseSec,
        fpDrop: resumeOpts ? false : perf.fpDrop,
        scoreMeta: state.score.meta,
        staffIdx,
      });
    });
  }

  function resumeHeldNotesAt(beat) {
    if (!state.score || !audio.ctx) return;
    const beatsPerSec = state.bpm / 60;
    const schedTime = audio.ctx.currentTime + 0.008;
    for (const ev of flatEvents) {
      if (ev.beat >= beat - 0.005) break;
      const perfGate = (ev.perf && ev.perf.gate != null) ? ev.perf.gate : 0.90;
      const soundedEnd = ev.beat + ev.beats * Math.min(perfGate, 1.0);
      const remBeats = soundedEnd - beat;
      if (remBeats <= 0.04) continue;
      const remSec = remBeats / beatsPerSec;
      if (remSec < 0.05) continue;
      scheduleEventAudio(ev, schedTime, remSec, {
        gateCap: 1.0,
        attackScale: 2.2,
        brightnessMul: 0.85,
      });
    }
  }

  function jumpToBeat(beat) {
    state.currentBeat = beat;
    state.nextEventIdx = flatEvents.findIndex(ev => ev.beat >= beat - 0.001);
    if (state.nextEventIdx < 0) state.nextEventIdx = flatEvents.length;
    lastMetroBeat = -1;
    state.lastScrolledSys = -1;
    syncPlayAnchor(beat);
    updateCursorAtBeat(beat, true);
    if (state.isPlaying) {
      audio.releaseAll(0.045);
      resumeHeldNotesAt(beat);
    }
    if (state.waitMode) setWaitTargetAtBeat(beat);
  }

  function updateCursorAtBeat(beat, allowAutoTurn = true) {
    const pt = engraver.interpolateBeatPosition(beat);
    if (!pt) return;

    if (allowAutoTurn && state.autoTurn && pt.pageIdx !== state.currentPage) {
      state.currentPage = pt.pageIdx;
      syncPageVisibility();
    }

    if (activeCursorPage !== pt.pageIdx) {
      if (activeCursorPage >= 0) {
        const prevCursor = $(`playhead-cursor-${activeCursorPage}`);
        if (prevCursor) prevCursor.setAttribute('opacity', '0');
      } else {
        document.querySelectorAll('.playhead-cursor').forEach(c => c.setAttribute('opacity', '0'));
      }
      activeCursorPage = pt.pageIdx;
    }
    const cursor = $(`playhead-cursor-${pt.pageIdx}`);
    if (cursor) {
      cursor.setAttribute('x1', f3(pt.x));
      cursor.setAttribute('x2', f3(pt.x));
      cursor.setAttribute('y1', f3(pt.yTop));
      cursor.setAttribute('y2', f3(pt.yBot));
      cursor.setAttribute('opacity', '0.92');
    }

    const nextActive = nextActiveIdsScratch;
    nextActive.clear();
    if (state.isPlaying) {
      for (let i = 0; i < flatEvents.length; i++) {
        const ev = flatEvents[i];
        if (ev.beat > beat + 0.005) break;
        if (!isVoiceAllowedForPractice(ev)) continue;
        const perfGate = (ev.perf && ev.perf.gate != null) ? ev.perf.gate : 0.90;
        const soundedEnd = ev.beat + Math.max(0.05, ev.beats * Math.min(perfGate, 1.0));
        if (beat < soundedEnd) nextActive.add(String(ev.id));
      }
    }
    for (const id of activeNoteIds) {
      if (!nextActive.has(id)) {
        const elNode = noteElById.get(id);
        if (elNode) elNode.classList.remove('active-note');
        activeNoteIds.delete(id);
      }
    }
    for (const id of nextActive) {
      if (!activeNoteIds.has(id)) {
        const elNode = noteElById.get(id);
        if (elNode) elNode.classList.add('active-note');
        activeNoteIds.add(id);
      }
    }

    if (allowAutoTurn && state.autoTurn && state.viewMode === 'scroll' && pt.sysIdx !== state.lastScrolledSys) {
      state.lastScrolledSys = pt.sysIdx;
      const vp = $('score-viewport');
      const sheet = $('pages-container').querySelector(`.paper-sheet[data-page="${pt.pageIdx}"]`);
      if (sheet && vp) {
        const scale = sheet.clientHeight / Math.max(1, pt.pageH_sp);
        const sysMid = sheet.offsetTop + ((pt.yTop + pt.yBot) * 0.5) * scale;
        vp.scrollTo({ top: Math.max(0, sysMid - vp.clientHeight * 0.4), behavior: 'smooth' });
      }
    }

    if (!tBeatEl) tBeatEl = $('t-beat');
    if (tBeatEl) tBeatEl.textContent = (beat + 1).toFixed(2);
  }

  function setWaitTargetAtBeat(beat) {
    clearWaitTargets();
    const nextEv = flatEvents.find(ev => ev.beat >= beat - 0.001 && isVoiceAllowedForPractice(ev));
    if (!nextEv) {
      state.waitTargetMidis = [];
      $('wait-target-label').textContent = 'Finished!';
      return;
    }
    state.waitTargetBeat = nextEv.beat;
    const targetEvs = flatEvents.filter(ev => Math.abs(ev.beat - nextEv.beat) < 0.01 && isVoiceAllowedForPractice(ev));
    const midiSet = new Set();
    const nameSet = new Set();
    for (const ev of targetEvs) {
      for (const p of ev.pitches) {
        midiSet.add(p.midi);
        nameSet.add(p.spelledName);
      }
      const node = noteElById.get(String(ev.id)) || document.querySelector(`[data-note-id="${ev.id}"]`);
      if (node) { node.classList.add('wait-target'); waitTargetEls.add(node); }
    }
    state.waitTargetMidis = Array.from(midiSet);
    $('wait-target-label').textContent = Array.from(nameSet).join(' + ');
    updateCursorAtBeat(nextEv.beat, true);
  }

  const practiceStats = {
    hits: 0,
    streak: 0,
    samples: 0,
    inTuneSamples: 0,
    centsSum: 0,
    lastSampleMs: 0,
  };
  function refreshPracticeStatsUI() {
    if ($('ps-hits')) $('ps-hits').textContent = String(practiceStats.hits);
    if ($('ps-streak')) $('ps-streak').textContent = String(practiceStats.streak);
    if ($('ps-intune')) {
      $('ps-intune').textContent = practiceStats.samples > 0
        ? `${Math.round((practiceStats.inTuneSamples / practiceStats.samples) * 100)}%`
        : '—';
    }
    if ($('ps-bias')) {
      if (practiceStats.samples > 0) {
        const mean = practiceStats.centsSum / practiceStats.samples;
        const sign = mean > 0.05 ? '+' : '';
        $('ps-bias').textContent = `${sign}${mean.toFixed(1)}¢`;
      } else {
        $('ps-bias').textContent = '—';
      }
    }
  }

  function updateIntonationUI(midi, det) {
    const noteName = midiToName(midi);
    const hasCents = det && typeof det.cents === 'number';
    const cents = hasCents ? det.cents : 0;
    const sign = cents > 0 ? '+' : '';
    $('t-det').textContent = hasCents ? `${noteName} (${sign}${cents}¢)` : noteName;

    const readout = $('cents-readout');
    const needle = $('cents-needle');
    if (readout && needle) {
      const absC = Math.abs(cents);
      const color = absC <= 15 ? 'var(--emerald)' : (absC <= 30 ? 'var(--accent)' : 'var(--danger)');
      const label = absC <= 15 ? 'In Tune' : (cents < 0 ? 'Flat' : 'Sharp');
      readout.textContent = hasCents ? `${noteName} ${sign}${cents}¢ · ${label}` : `${noteName} · MIDI`;
      readout.style.color = color;
      const track = needle.parentElement;
      const halfSpan = track ? Math.max(0, (track.clientWidth - 8) * 0.5) : 0;
      const norm = clamp(cents / 50, -0.92, 0.92);
      needle.style.transform = `translateX(calc(-50% + ${(norm * halfSpan).toFixed(1)}px))`;
      needle.style.backgroundColor = color;
      needle.style.opacity = '1';
      if (hasCents) {
        const nowMs = performance.now();
        if (nowMs - practiceStats.lastSampleMs >= 250) {
          practiceStats.lastSampleMs = nowMs;
          practiceStats.samples += 1;
          practiceStats.centsSum += cents;
          if (absC <= 15) practiceStats.inTuneSamples += 1;
          refreshPracticeStatsUI();
        }
      }
    }
    if (urtextWasm.ready) {
      const yinEl = $('t-wasm-yin');
      if (yinEl) yinEl.textContent = `${urtextWasm.stats.yinUs} µs`;
      const micModeEl = $('t-wasm-mic');
      if (micModeEl) micModeEl.textContent = urtextWasm.stats.micMode === 'worklet-sab' ? 'Worklet SAB' : 'Analyser';
      const framesEl = $('t-wasm-frames');
      if (framesEl) framesEl.textContent = `${urtextWasm.stats.audioFrames}`;
    }
  }

  function handleLivePitchInput(midi, det = null) {
    updateIntonationUI(midi, det);
    if (state.waitMode && state.waitTargetMidis.length > 0) {
      const matched = state.waitTargetMidis.some(t => t === midi || (t % 12 === midi % 12 && Math.abs(t - midi) <= 12));
      if (matched) {
        const curEvs = flatEvents.filter(ev => Math.abs(ev.beat - state.waitTargetBeat) < 0.01 && isVoiceAllowedForPractice(ev));
        if (curEvs.length > 0) {
          const nowMs = performance.now();
          if (state.ekfFollow && state.lastHitTimeMs > 0 && state.waitTargetBeat > state.lastHitBeat) {
            const dBeat = state.waitTargetBeat - state.lastHitBeat;
            const dSec = (nowMs - state.lastHitTimeMs) / 1000;
            if (dSec > 0.08 && dSec < 4.0) {
              const obsBpm = clamp((dBeat / dSec) * 60, 35, 240);
              const conf = det && typeof det.conf === 'number' ? det.conf : 0.9;
              const estBpm = urtextWasm.stepEkfTempo(obsBpm, conf, false, dSec);
              state.bpm = clamp(Math.round(estBpm), 40, 180);
              $('bpm-slider').value = String(state.bpm);
              $('bpm-val').textContent = String(state.bpm);
              if ($('ekf-bpm-label')) $('ekf-bpm-label').textContent = `${estBpm.toFixed(1)} BPM`;
            }
          }
          state.lastHitTimeMs = nowMs;
          state.lastHitBeat = state.waitTargetBeat;
          practiceStats.hits += 1;
          if (!det || typeof det.cents !== 'number' || Math.abs(det.cents) <= 15) {
            practiceStats.streak += 1;
          } else {
            practiceStats.streak = 0;
          }
          refreshPracticeStatsUI();

          for (const ev of curEvs) {
            const node = noteElById.get(String(ev.id)) || document.querySelector(`[data-note-id="${ev.id}"]`);
            if (node) { node.classList.remove('wait-target'); waitTargetEls.delete(node); node.classList.add('hit-note'); hitNoteEls.add(node); }
          }
          let loopStartBeat = 0;
          let loopEndBeat = Infinity;
          if (state.loopEnabled && engraver.measureRects.length > 0) {
            const sIdx = clamp(state.loopStartBar - 1, 0, engraver.measureRects.length - 1);
            const eIdx = clamp(state.loopEndBar - 1, sIdx, engraver.measureRects.length - 1);
            loopStartBeat = engraver.measureRects[sIdx].startBeat;
            loopEndBeat = engraver.measureRects[eIdx].endBeat;
          }
          const nextAllowed = flatEvents.find(ev =>
            ev.beat > state.waitTargetBeat + 0.01 &&
            ev.beat < loopEndBeat - 0.001 &&
            isVoiceAllowedForPractice(ev)
          );
          state.currentBeat = nextAllowed ? nextAllowed.beat : loopStartBeat;
          setWaitTargetAtBeat(state.currentBeat);
        }
      }
    }
  }

  function stepMicPitch(dtSec) {
    if (!audio.micActive) return false;
    const det = audio.detectMicPitch();
    if (det) {
      handleLivePitchInput(det.midi, det);
      return true;
    }
    if (state.ekfFollow && urtextWasm.ready && dtSec > 0) {
      // Extended rest-freeze guard: hold EKF tempo steady during rests/silence
      urtextWasm.stepEkfTempo(state.bpm, 0.0, true, dtSec);
    }
    return false;
  }

  function stepPlayback(nowAudioOverride = null) {
    if (!state.isPlaying || state.waitMode || !state.score) return null;
    audio.ensureContext();
    const beatsPerSec = state.bpm / 60;
    const nowAudio = nowAudioOverride != null ? nowAudioOverride : audio.ctx.currentTime;
    if (!state.playAnchorAudioTime) syncPlayAnchor(state.currentBeat);

    // Pure audio-clock-locked beat (zero display/paint loop dependency)
    const audioBeat = state.playAnchorBeat + (nowAudio - state.playAnchorAudioTime) * beatsPerSec;
    // Hardware output latency compensation so the red playback bar aligns with the actual heard attack
    const hwLatency = Math.min(0.25, (audio.ctx.outputLatency || 0) + (audio.ctx.baseLatency || 0));
    const visualBeat = Math.max(0, state.playAnchorBeat + (nowAudio - hwLatency - state.playAnchorAudioTime) * beatsPerSec);
    const prevBeat = state.currentBeat;
    state.currentBeat = visualBeat;

    let scheduleHorizonBeat = state.score.totalBeats;
    if (state.loopEnabled && engraver.measureRects.length > 0) {
      const sIdx = clamp(state.loopStartBar - 1, 0, engraver.measureRects.length - 1);
      const eIdx = clamp(state.loopEndBar - 1, sIdx, engraver.measureRects.length - 1);
      const loopStartBeat = engraver.measureRects[sIdx].startBeat;
      const loopEndBeat = engraver.measureRects[eIdx].endBeat;
      scheduleHorizonBeat = loopEndBeat;
      if (audioBeat >= loopEndBeat) {
        jumpToBeat(loopStartBeat);
        return { wrapped: true, scheduledCount: 0, audioBeat, visualBeat };
      }
    } else if (visualBeat >= state.score.totalBeats) {
      jumpToBeat(0);
      return { wrapped: true, scheduledCount: 0, audioBeat, visualBeat };
    }

    // Schedule lookahead (110ms ahead on the audio clock, clamped strictly before loop/score end)
    const lookaheadBeats = 0.11 * beatsPerSec;
    const maxScheduleBeat = Math.min(audioBeat + lookaheadBeats, scheduleHorizonBeat - 0.001);

    if (state.metronome) {
      const wholeBeat = Math.floor(maxScheduleBeat);
      if (wholeBeat >= 0 && wholeBeat <= scheduleHorizonBeat - 0.001 && wholeBeat !== lastMetroBeat) {
        lastMetroBeat = wholeBeat;
        const mTime = Math.max(nowAudio + 0.004, state.playAnchorAudioTime + (wholeBeat - state.playAnchorBeat) / beatsPerSec);
        audio.playMetronome(mTime, wholeBeat % state.score.meta.timeNum === 0);
      }
    }

    let scheduledCount = 0;
    while (state.nextEventIdx < flatEvents.length && flatEvents[state.nextEventIdx].beat <= maxScheduleBeat) {
      const ev = flatEvents[state.nextEventIdx++];
      // Guard against timer stalls / background-tab wakeups firing a burst of missed notes
      if (ev.beat < audioBeat - 0.20) continue;
      const durSec = ev.beats / beatsPerSec;
      const schedTime = Math.max(nowAudio + 0.005, state.playAnchorAudioTime + (ev.beat - state.playAnchorBeat) / beatsPerSec);
      scheduleEventAudio(ev, schedTime, durSec);
      scheduledCount++;
    }

    if (Math.abs(visualBeat - prevBeat) > 0.0001) {
      updateCursorAtBeat(visualBeat, true);
    }
    return { wrapped: false, scheduledCount, audioBeat, visualBeat };
  }

  function stepEngine(nowMs = performance.now()) {
    const dt = state.lastFrameTime ? Math.min(0.1, (nowMs - state.lastFrameTime) / 1000) : 0;
    state.lastFrameTime = nowMs;
    stepMicPitch(dt);
    return stepPlayback();
  }

  function syncScheduler() {
    const needActive = (state.isPlaying && !state.waitMode) || audio.micActive;
    if (needActive && !schedulerTimer) {
      state.lastFrameTime = performance.now();
      schedulerTimer = setInterval(() => stepEngine(), 16);
    } else if (!needActive && schedulerTimer) {
      clearInterval(schedulerTimer);
      schedulerTimer = null;
      state.lastFrameTime = 0;
    }
  }

  function buildMiniKeyboard() {
    const kbd = $('mini-kbd');
    kbd.innerHTML = '';
    const whites = [60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83];
    const blackOffsets = [
      { midi: 61, slot: 0.68 }, { midi: 63, slot: 1.68 },
      { midi: 66, slot: 3.68 }, { midi: 68, slot: 4.68 }, { midi: 70, slot: 5.68 },
      { midi: 73, slot: 7.68 }, { midi: 75, slot: 8.68 },
      { midi: 78, slot: 10.68 }, { midi: 80, slot: 11.68 }, { midi: 82, slot: 12.68 }
    ];

    const whiteEls = [];
    const blackEls = [];
    const activePointers = new Map(); // pointerId -> { midi, el, voice }
    const pressCounts = new Map();    // el -> count

    whites.forEach(m => {
      const b = document.createElement('div');
      b.className = 'k-white';
      b.dataset.midi = String(m);
      b.textContent = midiToName(m).replace(/\d/, '');
      kbd.appendChild(b);
      whiteEls.push({ midi: m, el: b });
    });
    blackOffsets.forEach(bk => {
      const b = document.createElement('div');
      b.className = 'k-black';
      b.dataset.midi = String(bk.midi);
      b.style.left = `${(bk.slot / 14) * 100}%`;
      kbd.appendChild(b);
      blackEls.push({ midi: bk.midi, el: b });
    });

    // Always test black keys FIRST so they remain strictly on top for taps & glissandos
    const keyByEl = new Map();
    for (const k of blackEls) keyByEl.set(k.el, k);
    for (const k of whiteEls) keyByEl.set(k.el, k);
    const keyAtPoint = (clientX, clientY) => {
      const el = document.elementFromPoint(clientX, clientY);
      if (!el) return null;
      const keyEl = el.closest('.k-black, .k-white');
      return keyEl ? (keyByEl.get(keyEl) || null) : null;
    };

    const pressEl = (el) => {
      const c = (pressCounts.get(el) || 0) + 1;
      pressCounts.set(el, c);
      el.classList.add('pressed');
    };
    const releaseEl = (el) => {
      const c = Math.max(0, (pressCounts.get(el) || 1) - 1);
      pressCounts.set(el, c);
      if (c === 0) el.classList.remove('pressed');
    };

    const startPointerKey = (pointerId, hit) => {
      const inst = state.score ? state.score.meta.instrument : 'piano';
      const voice = audio.startSustainedNote(hit.midi, inst, 0.78);
      pressEl(hit.el);
      activePointers.set(pointerId, { midi: hit.midi, el: hit.el, voice });
      handleLivePitchInput(hit.midi);
    };

    const endPointer = (pointerId, releaseSec = 0.14) => {
      const prev = activePointers.get(pointerId);
      if (!prev) return;
      activePointers.delete(pointerId);
      releaseEl(prev.el);
      if (prev.voice) prev.voice.stop(releaseSec);
    };

    // Suppress mobile press-and-hold copy selector, haptics, callouts & context menu completely
    const blockTouch = (e) => {
      if (e.cancelable) e.preventDefault();
    };
    kbd.addEventListener('touchstart', blockTouch, { passive: false });
    kbd.addEventListener('touchmove', blockTouch, { passive: false });
    kbd.addEventListener('touchend', blockTouch, { passive: false });
    kbd.addEventListener('touchcancel', blockTouch, { passive: false });
    kbd.addEventListener('contextmenu', (e) => e.preventDefault());
    kbd.addEventListener('selectstart', (e) => e.preventDefault());
    kbd.addEventListener('dragstart', (e) => e.preventDefault());

    kbd.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      audio.ensureContext();
      try { kbd.setPointerCapture(e.pointerId); } catch (_) {}
      const hit = keyAtPoint(e.clientX, e.clientY);
      if (hit) startPointerKey(e.pointerId, hit);
    });

    kbd.addEventListener('pointermove', (e) => {
      if (!activePointers.has(e.pointerId)) return;
      e.preventDefault();
      const prev = activePointers.get(e.pointerId);
      const hit = keyAtPoint(e.clientX, e.clientY);
      if (!hit) {
        endPointer(e.pointerId, 0.10);
      } else if (hit.midi !== prev.midi) {
        // Smooth glissando transition onto the new key
        endPointer(e.pointerId, 0.065);
        startPointerKey(e.pointerId, hit);
      }
    });

    const handleUp = (e) => {
      if (!activePointers.has(e.pointerId)) return;
      e.preventDefault();
      endPointer(e.pointerId, 0.15);
    };
    kbd.addEventListener('pointerup', handleUp);
    kbd.addEventListener('pointercancel', handleUp);
    kbd.addEventListener('lostpointercapture', handleUp);

    // Release any active keys cleanly if the OS steals focus mid-chord (e.g., 3-finger screenshot / app switch)
    const releaseAllKeys = () => {
      for (const pid of Array.from(activePointers.keys())) {
        endPointer(pid, 0.08);
      }
    };
    window.addEventListener('blur', releaseAllKeys);
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) releaseAllKeys();
    });
  }

  const midiState = {
    activeVoices: new Map(),   // midi -> voice handle
    sustainedNotes: new Set(), // notes released while damper pedal is down
    sustainPedal: false,
  };

  function handleMidiMessage(data) {
    if (!data || data.length < 2) return;
    const status = data[0] & 0xF0;
    const d1 = data[1];
    const d2 = data.length > 2 ? data[2] : 0;

    if (status === 0x90 && d2 > 0) {
      // Note On with musical velocity curve
      const prev = midiState.activeVoices.get(d1);
      if (prev) { prev.stop(0.035); midiState.activeVoices.delete(d1); }
      midiState.sustainedNotes.delete(d1);
      audio.ensureContext();
      const inst = state.score ? state.score.meta.instrument : 'piano';
      const velGain = clamp(0.18 + Math.pow(d2 / 127, 1.35) * 0.92, 0.15, 1.10);
      const voice = audio.startSustainedNote(d1, inst, velGain);
      midiState.activeVoices.set(d1, voice);
      handleLivePitchInput(d1);
    } else if (status === 0x80 || (status === 0x90 && d2 === 0)) {
      // Note Off (defer release while sustain pedal is held)
      if (midiState.sustainPedal) {
        if (midiState.activeVoices.has(d1)) midiState.sustainedNotes.add(d1);
      } else {
        const v = midiState.activeVoices.get(d1);
        if (v) { v.stop(0.14); midiState.activeVoices.delete(d1); }
      }
    } else if (status === 0xB0 && d1 === 64) {
      // CC 64 Damper / Sustain Pedal
      const down = d2 >= 64;
      midiState.sustainPedal = down;
      if (!down) {
        for (const n of midiState.sustainedNotes) {
          const v = midiState.activeVoices.get(n);
          if (v) { v.stop(0.16); midiState.activeVoices.delete(n); }
        }
        midiState.sustainedNotes.clear();
      }
    }
  }

  function initWebMIDI() {
    const badge = $('midi-badge');
    if (!navigator.requestMIDIAccess) { badge.textContent = 'MIDI: N/A'; return; }
    navigator.requestMIDIAccess().then(access => {
      const bind = () => {
        let count = 0;
        for (const input of access.inputs.values()) {
          count++;
          input.onmidimessage = (msg) => handleMidiMessage(msg.data);
        }
        badge.textContent = count > 0 ? `MIDI: ${count} Ready` : 'MIDI: Ready (0)';
      };
      bind();
      access.onstatechange = bind;
    }).catch(() => { badge.textContent = 'MIDI: Denied'; });
  }

  function loadPreset(id) {
    state.presetId = id;
    state.dsl = PRESET_SCORES[id].dsl;
    $('dsl-editor').value = state.dsl;
    state.isPlaying = false;
    syncScheduler();
    audio.releaseAll(0.065);
    $('btn-play').textContent = '▶ Play';
    state.currentBeat = 0;
    state.nextEventIdx = 0;
    lastMetroBeat = -1;
    state.currentPage = 0;
    state.lastScrolledSys = -1;
    state.transpose = 0;
    state.clefOverrides = {};
    state.partOverrides = {};
    state.fullClefOverrides = {};
    state.fullPartOverrides = {};
    if (window.UrtextSynth && typeof window.UrtextSynth.clearPartOverrides === 'function') {
      window.UrtextSynth.clearPartOverrides();
    }
    $('tr-val').textContent = '0';
    reEngrave();
    if (state.score) {
      state.bpm = state.score.meta.tempo;
      $('bpm-slider').value = String(state.bpm);
      $('bpm-val').textContent = String(state.bpm);
      const maxBar = Math.max(1, state.score.measureCount);
      state.loopStartBar = clamp(state.loopStartBar, 1, maxBar);
      state.loopEndBar = clamp(state.loopEndBar, state.loopStartBar, maxBar);
      $('loop-start').value = String(state.loopStartBar);
      $('loop-end').value = String(state.loopEndBar);
    }
  }

  // Wire UI Events
  function syncClefControls() {
    const staffSel = $('clef-staff-select');
    const clefSel = $('clef-select');
    if (!staffSel || !clefSel || !state.score) return;
    const defClefs = engraver.lastDefaultClefs || ['treble'];
    const parts = Array.isArray(state.score.meta.parts) ? state.score.meta.parts : [];
    const prevIdx = clamp(parseInt(staffSel.value || '0', 10) || 0, 0, Math.max(0, defClefs.length - 1));
    staffSel.innerHTML = '';
    defClefs.forEach((c, idx) => {
      const opt = document.createElement('option');
      opt.value = String(idx);
      const label = parts[idx] ? `S${idx + 1}: ${parts[idx]}` : `Staff ${idx + 1}`;
      opt.textContent = label;
      staffSel.appendChild(opt);
    });
    const targetIdx = defClefs.length > 0 ? prevIdx : 0;
    staffSel.value = String(targetIdx);
    const curOverride = state.clefOverrides && state.clefOverrides[targetIdx];
    clefSel.value = curOverride || 'default';
    const defOpt = clefSel.querySelector('option[value="default"]');
    if (defOpt) {
      const defName = defClefs[targetIdx] || 'treble';
      defOpt.textContent = `Default (${defName})`;
    }
    const instSel = $('part-inst-select');
    if (instSel) {
      const curPartOv = state.partOverrides && state.partOverrides[targetIdx];
      instSel.value = curPartOv || 'default';
      const defInstOpt = instSel.querySelector('option[value="default"]');
      if (defInstOpt) {
        const defPartName = (engraver.lastDefaultParts && engraver.lastDefaultParts[targetIdx]) || '';
        defInstOpt.textContent = defPartName ? `Inst: Default (${defPartName})` : 'Inst: Default';
      }
    }
  }

  if ($('clef-staff-select')) {
    $('clef-staff-select').addEventListener('change', () => syncClefControls());
  }
  if ($('clef-select')) {
    $('clef-select').addEventListener('change', (e) => {
      const staffIdx = parseInt(($('clef-staff-select') && $('clef-staff-select').value) || '0', 10) || 0;
      const val = e.target.value;
      if (!state.clefOverrides) state.clefOverrides = {};
      if (val === 'default') delete state.clefOverrides[staffIdx];
      else state.clefOverrides[staffIdx] = val;
      reEngrave();
    });
  }
  function syncPartSynthOverrides() {
    const reg = window.UrtextSynth;
    if (!reg || typeof reg.clearPartOverrides !== 'function' || typeof reg.setPartOverride !== 'function') return;
    reg.clearPartOverrides();
    const ov = state.partOverrides || {};
    for (const [k, name] of Object.entries(ov)) {
      const idx = parseInt(k, 10);
      if (!Number.isInteger(idx) || idx < 0 || !name) continue;
      const plugin = reg.resolvePluginByName(String(name));
      if (plugin && plugin.id) reg.setPartOverride(idx, plugin.id);
    }
  }
  window.__urtextSyncPartSynthOverrides = syncPartSynthOverrides;

  if ($('part-inst-select')) {
    $('part-inst-select').addEventListener('change', (e) => {
      const staffIdx = parseInt(($('clef-staff-select') && $('clef-staff-select').value) || '0', 10) || 0;
      const val = e.target.value;
      if (!state.partOverrides) state.partOverrides = {};
      if (val === 'default') delete state.partOverrides[staffIdx];
      else state.partOverrides[staffIdx] = val;
      syncPartSynthOverrides();
      reEngrave();
    });
  }

  $('score-select').addEventListener('change', (e) => loadPreset(e.target.value));

  $('btn-play').addEventListener('click', () => {
    audio.ensureContext();
    if (state.waitMode) {
      setWaitTargetAtBeat(state.currentBeat);
      showToast('Wait Mode: Play the highlighted red note');
      return;
    }
    state.isPlaying = !state.isPlaying;
    if (state.isPlaying) {
      syncPlayAnchor(state.currentBeat);
      state.nextEventIdx = flatEvents.findIndex(ev => ev.beat >= state.currentBeat - 0.001);
      if (state.nextEventIdx < 0) state.nextEventIdx = flatEvents.length;
      resumeHeldNotesAt(state.currentBeat);
      syncScheduler();
      stepEngine();
    } else {
      syncScheduler();
      audio.releaseAll(0.065);
      updateCursorAtBeat(state.currentBeat, false);
    }
    $('btn-play').textContent = state.isPlaying ? '❚❚ Pause' : '▶ Play';
  });

  $('btn-stop').addEventListener('click', () => {
    state.isPlaying = false;
    syncScheduler();
    audio.releaseAll(0.065);
    $('btn-play').textContent = '▶ Play';
    clearHitNotes();
    jumpToBeat(0);
  });

  $('bpm-slider').addEventListener('input', (e) => {
    state.bpm = parseInt(e.target.value, 10);
    $('bpm-val').textContent = String(state.bpm);
    if (state.isPlaying) {
      audio.cancelPending();
      syncPlayAnchor(state.currentBeat);
      state.nextEventIdx = flatEvents.findIndex(ev => ev.beat >= state.currentBeat - 0.001);
      if (state.nextEventIdx < 0) state.nextEventIdx = flatEvents.length;
    }
  });

  function applyTranspose(nextVal) {
    const clamped = clamp(nextVal, -12, 12);
    if (clamped === state.transpose) return;
    state.transpose = clamped;
    $('tr-val').textContent = state.transpose > 0 ? `+${state.transpose}` : String(state.transpose);
    if (state.isPlaying) {
      // Re-engrave & rebuild transposed flatEvents immediately, crossfade old held notes out, and resume at the new pitch
      reEngrave();
      audio.releaseAll(0.045);
      syncPlayAnchor(state.currentBeat);
      state.nextEventIdx = flatEvents.findIndex(ev => ev.beat >= state.currentBeat - 0.001);
      if (state.nextEventIdx < 0) state.nextEventIdx = flatEvents.length;
      resumeHeldNotesAt(state.currentBeat);
    } else {
      scheduleEngrave();
    }
  }

  $('btn-tr-down').addEventListener('click', () => applyTranspose(state.transpose - 1));
  $('btn-tr-up').addEventListener('click', () => applyTranspose(state.transpose + 1));

  $('zoom-slider').addEventListener('input', (e) => {
    const pct = parseInt(e.target.value, 10);
    state.zoom = pct / 100;
    $('zoom-val').textContent = `${pct}%`;
    scheduleEngrave();
  });

  $('btn-view-mode').addEventListener('click', () => {
    state.viewMode = state.viewMode === 'page' ? 'scroll' : 'page';
    state.lastScrolledSys = -1;
    syncPageVisibility();
  });

  $('btn-page-prev').addEventListener('click', () => goToPage(state.currentPage - 1, !state.isPlaying));
  $('btn-page-next').addEventListener('click', () => goToPage(state.currentPage + 1, !state.isPlaying));

  $('btn-auto-turn').addEventListener('click', () => {
    state.autoTurn = !state.autoTurn;
    $('btn-auto-turn').textContent = state.autoTurn ? 'Auto-Turn: ON' : 'Auto-Turn: OFF';
    $('btn-auto-turn').classList.toggle('active', state.autoTurn);
  });

  $('theme-select').addEventListener('change', (e) => {
    state.theme = e.target.value;
    document.body.setAttribute('data-theme', state.theme);
    scheduleEngrave();
  });

  $('btn-wait-toggle').addEventListener('click', () => {
    state.waitMode = !state.waitMode;
    $('btn-wait-toggle').textContent = state.waitMode ? 'Wait Mode: ON' : 'Wait Mode: OFF';
    $('btn-wait-toggle').classList.toggle('active', state.waitMode);
    if (state.waitMode) {
      state.isPlaying = false;
      syncScheduler();
      audio.releaseAll(0.065);
      $('btn-play').textContent = '▶ Play';
      setWaitTargetAtBeat(state.currentBeat);
      showToast('Wait Mode ON — use MIDI, Mic, or Mini Piano in Studio Drawer');
    } else {
      clearWaitTargets();
      clearHitNotes();
    }
  });

  const bindOverlay = (id, key) => {
    $(id).addEventListener('click', () => {
      state.overlays[key] = !state.overlays[key];
      $(id).classList.toggle('active', state.overlays[key]);
      scheduleEngrave();
    });
  };
  bindOverlay('ov-skylines', 'skylines');
  bindOverlay('ov-springs', 'springs');
  bindOverlay('ov-beziers', 'beziers');

  $('btn-drawer').addEventListener('click', () => {
    $('studio-drawer').classList.toggle('closed');
    $('btn-drawer').classList.toggle('active', !$('studio-drawer').classList.contains('closed'));
  });

  document.querySelectorAll('.drawer-tabs button').forEach(btn => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('.drawer-tabs button').forEach(b => b.classList.remove('active'));
      document.querySelectorAll('.tab-pane').forEach(p => p.classList.remove('active'));
      btn.classList.add('active');
      $(`tab-${btn.dataset.tab}`).classList.add('active');
    });
  });

  $('hand-pills').addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-hand]');
    if (!btn) return;
    $('hand-pills').querySelectorAll('button').forEach(b => b.classList.remove('active'));
    btn.classList.add('active');
    state.hand = btn.dataset.hand;
    if (state.isPlaying) {
      audio.releaseAll(0.045);
      resumeHeldNotesAt(state.currentBeat);
      updateCursorAtBeat(state.currentBeat, false);
    } else if (state.waitMode) {
      setWaitTargetAtBeat(state.currentBeat);
    }
  });

  $('guitar-view-pills').addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-gview]');
    if (!btn) return;
    $('guitar-view-pills').querySelectorAll('button').forEach(b => b.classList.remove('active'));
    btn.classList.add('active');
    state.guitarView = btn.dataset.gview;
    scheduleEngrave();
  });

  $('capo-slider').addEventListener('input', (e) => {
    state.capo = parseInt(e.target.value, 10);
    $('capo-val').textContent = String(state.capo);
    scheduleEngrave();
  });

  $('btn-metro').addEventListener('click', () => {
    state.metronome = !state.metronome;
    $('btn-metro').textContent = state.metronome ? 'On' : 'Off';
    $('btn-metro').classList.toggle('active', state.metronome);
  });

  $('balance-mode').addEventListener('change', (e) => {
    state.balanceMode = e.target.value;
    if (state.isPlaying) {
      audio.releaseAll(0.045);
      resumeHeldNotesAt(state.currentBeat);
    }
    const labels = { balanced: 'Balanced (Equal Hands)', melody: 'Melody Lead (RH +)', bass: 'Bass Focus (LH +)' };
    showToast(`Playback Balance: ${labels[state.balanceMode] || state.balanceMode}`);
  });

  function syncLoopBoundsFromInputs(jumpIfOutside = false) {
    const maxBar = Math.max(1, state.score ? state.score.measureCount : 1);
    state.loopStartBar = clamp(parseInt($('loop-start').value, 10) || 1, 1, maxBar);
    state.loopEndBar = clamp(parseInt($('loop-end').value, 10) || state.loopStartBar, state.loopStartBar, maxBar);
    $('loop-start').value = String(state.loopStartBar);
    $('loop-end').value = String(state.loopEndBar);
    if (jumpIfOutside && state.loopEnabled && engraver.measureRects.length > 0) {
      const sRect = engraver.measureRects[state.loopStartBar - 1];
      const eRect = engraver.measureRects[state.loopEndBar - 1];
      if (sRect && eRect && (state.currentBeat < sRect.startBeat - 0.001 || state.currentBeat >= eRect.endBeat)) {
        jumpToBeat(sRect.startBeat);
      }
    }
  }

  $('loop-start').addEventListener('change', () => syncLoopBoundsFromInputs(true));
  $('loop-end').addEventListener('change', () => syncLoopBoundsFromInputs(true));

  $('btn-loop').addEventListener('click', () => {
    state.loopEnabled = !state.loopEnabled;
    syncLoopBoundsFromInputs(true);
    $('btn-loop').textContent = state.loopEnabled ? 'On' : 'Off';
    $('btn-loop').classList.toggle('active', state.loopEnabled);
    showToast(state.loopEnabled ? `Looping bars ${state.loopStartBar}–${state.loopEndBar}` : 'Loop disabled');
  });

  document.addEventListener('visibilitychange', () => {
    if (document.hidden && state.isPlaying) {
      state.isPlaying = false;
      syncScheduler();
      audio.releaseAll(0.065);
      updateCursorAtBeat(state.currentBeat, false);
      $('btn-play').textContent = '▶ Play';
    }
  });

  $('btn-mic').addEventListener('click', async () => {
    try {
      const on = await audio.toggleMic();
      syncScheduler();
      $('btn-mic').textContent = on ? 'Mic Active' : 'Enable Mic';
      $('btn-mic').classList.toggle('active', on);
      showToast(on ? 'Microphone YIN pitch detector enabled' : 'Microphone disabled');
    } catch {
      showToast('Microphone unavailable or permission denied');
    }
  });

  $('btn-dsl-apply').addEventListener('click', () => {
    state.dsl = $('dsl-editor').value;
    reEngrave();
    showToast('Score re-engraved');
  });

  $('btn-dsl-reset').addEventListener('click', () => loadPreset(state.presetId));

  window.addEventListener('keydown', (e) => {
    if (e.target.tagName === 'TEXTAREA' || e.target.tagName === 'INPUT') return;
    if (e.code === 'Space') { e.preventDefault(); $('btn-play').click(); }
    else if (e.code === 'PageDown' || e.code === 'ArrowRight') { e.preventDefault(); goToPage(state.currentPage + 1, !state.isPlaying); }
    else if (e.code === 'PageUp' || e.code === 'ArrowLeft') { e.preventDefault(); goToPage(state.currentPage - 1, !state.isPlaying); }
  });

  window.addEventListener('resize', () => {
    if (Math.abs(getViewportWidth() - lastViewportW) >= 2) scheduleEngrave();
  });

  function refreshWasmTelemetry() {
    const pill = $('t-wasm-pill');
    if (pill) {
      if (urtextWasm.ready) {
        pill.textContent = `Active · ${(urtextWasm.wasmBytes / 1024).toFixed(1)} KB SAB`;
        pill.classList.remove('fallback');
      } else {
        pill.textContent = 'JS Fallback';
        pill.classList.add('fallback');
      }
    }
    if ($('t-wasm-kp')) $('t-wasm-kp').textContent = urtextWasm.ready ? `${urtextWasm.stats.kpUs} µs` : '—';
    if ($('t-wasm-vit')) $('t-wasm-vit').textContent = urtextWasm.ready ? `${urtextWasm.stats.viterbiUs} µs` : '—';
    if ($('t-wasm-yin')) $('t-wasm-yin').textContent = urtextWasm.ready ? `${urtextWasm.stats.yinUs} µs` : '—';
    if ($('t-wasm-mic')) {
      $('t-wasm-mic').textContent = !audio.micActive
        ? 'Idle'
        : (urtextWasm.stats.micMode === 'worklet-sab' ? 'Worklet SAB' : 'Analyser');
    }
    if ($('t-wasm-ver')) $('t-wasm-ver').textContent = `v${urtextWasm.stats.signalVersion}`;
    if ($('t-wasm-frames')) $('t-wasm-frames').textContent = `${urtextWasm.stats.audioFrames}`;
  }

  $('btn-ekf').addEventListener('click', () => {
    state.ekfFollow = !state.ekfFollow;
    $('btn-ekf').textContent = state.ekfFollow ? 'On' : 'Off';
    $('btn-ekf').classList.toggle('active', state.ekfFollow);
    if (state.ekfFollow) {
      urtextWasm.initEkfTempo(state.bpm);
      state.lastHitTimeMs = 0;
      if ($('ekf-bpm-label')) $('ekf-bpm-label').textContent = `${state.bpm} BPM`;
      showToast('Cont EKF Tempo Follower enabled (rest-freeze guarded)');
    } else {
      if ($('ekf-bpm-label')) $('ekf-bpm-label').textContent = '—';
      showToast('EKF Tempo Follower disabled');
    }
  });

  if ($('btn-ps-reset')) {
    $('btn-ps-reset').addEventListener('click', () => {
      practiceStats.hits = 0;
      practiceStats.streak = 0;
      practiceStats.samples = 0;
      practiceStats.inTuneSamples = 0;
      practiceStats.centsSum = 0;
      practiceStats.lastSampleMs = 0;
      refreshPracticeStatsUI();
      showToast('Practice intonation session reset');
    });
  }

