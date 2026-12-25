// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Urtext Studio Interchange (MusicXML 4.0, MEI 5.0, Standard MIDI File, SVG),
// Part Extraction, and Single-Source-of-Truth WYSIWYG DSL Token Editing.
// Zero dependencies, zero rAF, works on both file:// and COOP/COEP http://.

(function (global) {
  'use strict';

  const KEY_FIFTHS = {
    C: 0, Am: 0, G: 1, Em: 1, D: 2, Bm: 2, A: 3, 'F#m': 3, E: 4, 'C#m': 4,
    B: 5, 'G#m': 5, 'F#': 6, 'D#m': 6, 'C#': 7, 'A#m': 7,
    F: -1, Dm: -1, Bb: -2, Gm: -2, Eb: -3, Cm: -3, Ab: -4, Fm: -4,
    Db: -5, Bbm: -5, Gb: -6, Ebm: -6, Cb: -7, Abm: -7
  };

  const FIFTHS_TO_MAJOR = {
    '-7': 'Cb', '-6': 'Gb', '-5': 'Db', '-4': 'Ab', '-3': 'Eb', '-2': 'Bb', '-1': 'F',
    '0': 'C', '1': 'G', '2': 'D', '3': 'A', '4': 'E', '5': 'B', '6': 'F#', '7': 'C#'
  };

  const FIFTHS_TO_MINOR = {
    '-7': 'Abm', '-6': 'Ebm', '-5': 'Bbm', '-4': 'Fm', '-3': 'Cm', '-2': 'Gm', '-1': 'Dm',
    '0': 'Am', '1': 'Em', '2': 'Bm', '3': 'F#m', '4': 'C#m', '5': 'G#m', '6': 'D#m', '7': 'A#m'
  };

  const DUR_TO_XML_TYPE = {
    0: 'breve', 1: 'whole', 2: 'half', 4: 'quarter', 8: 'eighth', 16: '16th', 32: '32nd', 64: '64th'
  };

  const XML_TYPE_TO_DUR = {
    breve: 0, whole: 1, half: 2, quarter: 4, eighth: 8, '16th': 16, '32nd': 32, '64th': 64
  };

  const DIATONIC_STEPS = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
  const STEP_TO_SEMI = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

  function xmlEsc(str) {
    return String(str == null ? '' : str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&apos;');
  }

  function pitchParts(p) {
    if (!p || typeof p !== 'object') return { step: 'C', alter: 0, octave: 4, midi: 60 };
    const step = (p.letter || p.step || 'C').toUpperCase();
    const octave = typeof p.octave === 'number' ? p.octave : (typeof p.oct === 'number' ? p.oct : 4);
    let alter = 0;
    if (typeof p.acc === 'number') alter = p.acc;
    else if (p.acc === '#' || p.acc === 's') alter = 1;
    else if (p.acc === '##' || p.acc === 'x') alter = 2;
    else if (p.acc === 'b') alter = -1;
    else if (p.acc === 'bb') alter = -2;
    else if (typeof p.alter === 'number') alter = p.alter;
    const midi = typeof p.midi === 'number'
      ? p.midi
      : (octave + 1) * 12 + (STEP_TO_SEMI[step] || 0) + alter;
    return { step, alter, octave, midi };
  }

  function getActiveVoices(score) {
    const list = [];
    const defs = [
      ['V1', score.v1, 'treble'],
      ['V1b', score.v1b, 'treble'],
      ['V2', score.v2, 'bass'],
      ['V2b', score.v2b, 'bass'],
      ['V3', score.v3, 'treble'],
      ['V4', score.v4, 'bass']
    ];
    for (const [id, voice, fallbackClef] of defs) {
      if (voice && Array.isArray(voice.measures) && voice.measures.length > 0) {
        list.push({ id, voice, defaultClef: fallbackClef });
      }
    }
    return list;
  }

  function exportSVG(containerEl, title) {
    if (!containerEl) return '';
    const svgs = Array.from(containerEl.querySelectorAll('svg'));
    if (svgs.length === 0) return '';
    if (svgs.length === 1) {
      const clone = svgs[0].cloneNode(true);
      clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
      return '<?xml version="1.0" encoding="UTF-8"?>\n' + clone.outerHTML;
    }
    // Stack multi-page SVGs cleanly into a single standalone SVG document
    let totalH = 0;
    let maxW = 0;
    const parts = [];
    for (const s of svgs) {
      const vb = (s.getAttribute('viewBox') || '0 0 85 110').trim().split(/[\s,]+/).map(Number);
      const w = Number.isFinite(vb[2]) && vb[2] > 0 ? vb[2] : 85;
      const h = Number.isFinite(vb[3]) && vb[3] > 0 ? vb[3] : 110;
      if (w > maxW) maxW = w;
      parts.push(`<g transform="translate(0,${totalH.toFixed(2)})">${s.innerHTML}</g>`);
      totalH += h + 4;
    }
    const finalH = Math.max(0, totalH - 4);
    return `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${maxW.toFixed(2)} ${finalH.toFixed(2)}" data-title="${xmlEsc(title || 'Urtext Score')}">\n${parts.join('\n')}\n</svg>`;
  }

  const CLEF_MAP = {
    treble:    { sign: 'G',          line: 2, octChange: 0,  meiShape: 'G',    meiLine: 2 },
    treble8va: { sign: 'G',          line: 2, octChange: 1,  meiShape: 'G',    meiLine: 2, dis: 8, disPlace: 'above' },
    treble8vb: { sign: 'G',          line: 2, octChange: -1, meiShape: 'G',    meiLine: 2, dis: 8, disPlace: 'below' },
    bass:      { sign: 'F',          line: 4, octChange: 0,  meiShape: 'F',    meiLine: 4 },
    bass8vb:   { sign: 'F',          line: 4, octChange: -1, meiShape: 'F',    meiLine: 4, dis: 8, disPlace: 'below' },
    alto:      { sign: 'C',          line: 3, octChange: 0,  meiShape: 'C',    meiLine: 3 },
    tenor:     { sign: 'C',          line: 4, octChange: 0,  meiShape: 'C',    meiLine: 4 },
    soprano:   { sign: 'C',          line: 1, octChange: 0,  meiShape: 'C',    meiLine: 1 },
    mezzo:     { sign: 'C',          line: 2, octChange: 0,  meiShape: 'C',    meiLine: 2 },
    baritone:  { sign: 'C',          line: 5, octChange: 0,  meiShape: 'C',    meiLine: 5 },
    perc:      { sign: 'percussion', line: 2, octChange: 0,  meiShape: 'perc', meiLine: 2 },
    perc1:     { sign: 'percussion', line: 1, octChange: 0,  meiShape: 'perc', meiLine: 1 }
  };
  const VOICE_CLEF_SLOT = { V1: 0, V1b: 0, V2: 1, V2b: 1, V3: 2, V4: 3 };

  function resolveClefSpec(meta, voiceEntry, idx) {
    const slot = VOICE_CLEF_SLOT[voiceEntry.id] != null ? VOICE_CLEF_SLOT[voiceEntry.id] : idx;
    const raw = (voiceEntry.voice && voiceEntry.voice.clef)
      || (Array.isArray(meta.clefs) && (meta.clefs[slot] || meta.clefs[idx]))
      || (meta.clef && meta.clef !== 'grand' && slot === 0 ? meta.clef : voiceEntry.defaultClef);
    const key = String(raw || voiceEntry.defaultClef || 'treble').toLowerCase();
    return CLEF_MAP[key] || CLEF_MAP[voiceEntry.defaultClef] || CLEF_MAP.treble;
  }

  const VALID_DYNAMICS = new Set(['ppp', 'pp', 'p', 'mp', 'mf', 'f', 'ff', 'fff', 'fp', 'sf', 'sfz', 'sffz', 'rf', 'rfz', 'fz']);

  function normalizeDynamic(raw) {
    const d = String(raw || '').trim().toLowerCase();
    return VALID_DYNAMICS.has(d) ? d : '';
  }

  function quarterBeatToMeiTstamp(q, timeDen) {
    const den = Number(timeDen) || 4;
    return Number((1 + Math.max(0, q) * (den / 4)).toFixed(3));
  }

  function meiTstampToQuarterBeat(tstamp, timeDen) {
    const den = Number(timeDen) || 4;
    const t = Number(tstamp);
    if (!Number.isFinite(t)) return 0;
    return Math.max(0, (t - 1) * (4 / den));
  }

  function appendDirectionDynamics(dirEl, staffPendingDyn) {
    const st = dirEl.querySelector('staff')?.textContent?.trim() || '1';
    const dynEls = Array.from(dirEl.querySelectorAll('direction-type dynamics > *'));
    for (const dEl of dynEls) {
      const mark = normalizeDynamic(dEl.localName);
      if (!mark) continue;
      if (!staffPendingDyn.has(st)) staffPendingDyn.set(st, []);
      staffPendingDyn.get(st).push(mark);
    }
  }

  function reverseClefName(sign, line, octChange, staffLines) {
    let s = String(sign || '').trim().toLowerCase();
    if (s === 'perc') s = 'percussion';
    const l = parseInt(line || '0', 10) || 0;
    const oc = parseInt(octChange || '0', 10) || 0;
    const sl = parseInt(staffLines || '0', 10) || 0;
    if (s === 'percussion' && (l === 1 || sl === 1)) return 'perc1';
    for (const [name, spec] of Object.entries(CLEF_MAP)) {
      if (spec.sign.toLowerCase() === s && spec.line === l && (spec.octChange || 0) === oc) {
        return name;
      }
    }
    if (s === 'g') return oc > 0 ? 'treble8va' : (oc < 0 ? 'treble8vb' : 'treble');
    if (s === 'f') return oc < 0 ? 'bass8vb' : 'bass';
    if (s === 'c') return l === 4 ? 'tenor' : (l === 1 ? 'soprano' : (l === 2 ? 'mezzo' : (l === 5 ? 'baritone' : 'alto')));
    if (s === 'percussion') return 'perc';
    return 'treble';
  }

  function resolveKeyMode(key) {
    return typeof key === 'string' && key.endsWith('m') ? 'minor' : 'major';
  }

  function scoreHasPickup(voices, timeNum, timeDen) {
    const nominalBeats = (Number(timeNum) || 4) * (4 / (Number(timeDen) || 4));
    if (!Number.isFinite(nominalBeats) || nominalBeats <= 0 || !Array.isArray(voices) || voices.length === 0) {
      return false;
    }
    let maxBeats = 0;
    let sawWholeRest = false;
    for (const v of voices) {
      const m0 = (v && v.voice && Array.isArray(v.voice.measures) && Array.isArray(v.voice.measures[0]))
        ? v.voice.measures[0] : [];
      if (m0.length === 1 && m0[0] && m0[0].isRest && (m0[0].baseDur === 1 || m0[0].baseDur === '1') && !m0[0].dotCount) {
        sawWholeRest = true;
        continue;
      }
      let sum = 0;
      for (const ev of m0) {
        if (!ev || ev.isSpacer) continue;
        if (!Number.isFinite(ev.beats) || ev.beats < 0) return false;
        sum += ev.beats;
      }
      if (sum > maxBeats) maxBeats = sum;
    }
    if (maxBeats <= 0 && sawWholeRest) return false;
    return maxBeats > 0 && maxBeats < nominalBeats - 1e-6;
  }

  function exportMusicXML(score) {
    const meta = (score && score.meta) || {};
    const voices = getActiveVoices(score || {});
    const divisions = 24;
    const fifths = KEY_FIFTHS[meta.key] != null ? KEY_FIFTHS[meta.key] : 0;
    const keyMode = resolveKeyMode(meta.key);
    const timeNum = meta.timeNum || 4;
    const timeDen = meta.timeDen || 4;
    const measureCount = (score && score.measureCount) || (voices[0] ? voices[0].voice.measures.length : 0);

    const out = [];
    out.push('<?xml version="1.0" encoding="UTF-8"?>');
    out.push('<score-partwise version="4.0">');
    out.push(`  <work><work-title>${xmlEsc(meta.title || 'Untitled Score')}</work-title></work>`);
    if (meta.composer) {
      out.push(`  <identification><creator type="composer">${xmlEsc(meta.composer)}</creator></identification>`);
    }
    out.push('  <part-list>');
    voices.forEach((v, idx) => {
      out.push(`    <score-part id="P${idx + 1}"><part-name>${xmlEsc(v.id)}</part-name></score-part>`);
    });
    out.push('  </part-list>');

    const hasPickup = scoreHasPickup(voices, timeNum, timeDen);
    voices.forEach((v, idx) => {
      out.push(`  <part id="P${idx + 1}">`);
      const clefSpec = resolveClefSpec(meta, v, idx);
      let prevTieOut = false;
      for (let m = 0; m < measureCount; m++) {
        const mNum = hasPickup ? m : (m + 1);
        const impAttr = (hasPickup && m === 0) ? ' implicit="yes"' : '';
        out.push(`    <measure number="${mNum}"${impAttr}>`);
        if (m === 0) {
          out.push('      <attributes>');
          out.push(`        <divisions>${divisions}</divisions>`);
          out.push(`        <key><fifths>${fifths}</fifths><mode>${keyMode}</mode></key>`);
          out.push(`        <time><beats>${xmlEsc(timeNum)}</beats><beat-type>${xmlEsc(timeDen)}</beat-type></time>`);
          out.push(`        <clef><sign>${clefSpec.sign}</sign><line>${clefSpec.line}</line>${clefSpec.octChange ? `<clef-octave-change>${clefSpec.octChange}</clef-octave-change>` : ''}</clef>`);
          if (clefSpec.sign === 'percussion' && clefSpec.line === 1) {
            out.push('        <staff-details><staff-lines>1</staff-lines></staff-details>');
          }
          out.push('      </attributes>');
        }
        const evs = Array.isArray(v.voice.measures[m]) ? v.voice.measures[m] : [];
        for (const ev of evs) {
          if (!ev || ev.isSpacer) continue;
          const dyn = normalizeDynamic(ev.dynamic);
          if (dyn) {
            out.push('      <direction placement="below">');
            out.push(`        <direction-type><dynamics><${dyn}/></dynamics></direction-type>`);
            out.push('      </direction>');
          }
          const rawBeats = Number.isFinite(ev.beats) && ev.beats > 0 ? ev.beats : 1;
          const durTicks = Math.max(1, Math.round(rawBeats * divisions));
          const xmlType = DUR_TO_XML_TYPE[ev.baseDur] || 'quarter';
          const dots = ev.dotCount || 0;
          if (ev.isRest || !ev.pitches || ev.pitches.length === 0) {
            prevTieOut = false;
            out.push('      <note>');
            out.push('        <rest/>');
            out.push(`        <duration>${durTicks}</duration>`);
            out.push(`        <type>${xmlType}</type>`);
            for (let d = 0; d < dots; d++) out.push('        <dot/>');
            out.push('      </note>');
          } else {
            const isTieIn = prevTieOut;
            const isTieOut = Boolean(ev.tieOut);
            ev.pitches.forEach((p, pi) => {
              const pp = pitchParts(p);
              out.push('      <note>');
              if (pi > 0) out.push('        <chord/>');
              out.push('        <pitch>');
              out.push(`          <step>${xmlEsc(pp.step)}</step>`);
              if (pp.alter !== 0) out.push(`          <alter>${xmlEsc(pp.alter)}</alter>`);
              out.push(`          <octave>${xmlEsc(pp.octave)}</octave>`);
              out.push('        </pitch>');
              out.push(`        <duration>${durTicks}</duration>`);
              out.push(`        <type>${xmlType}</type>`);
              for (let d = 0; d < dots; d++) out.push('        <dot/>');
              if (isTieIn) out.push('        <tie type="stop"/>');
              if (isTieOut) out.push('        <tie type="start"/>');
              out.push('      </note>');
            });
            prevTieOut = isTieOut;
          }
        }
        out.push('    </measure>');
      }
      out.push('  </part>');
    });
    out.push('</score-partwise>');
    return out.join('\n') + '\n';
  }

  function exportMEI(score) {
    const meta = (score && score.meta) || {};
    const voices = getActiveVoices(score || {});
    const fifths = KEY_FIFTHS[meta.key] != null ? KEY_FIFTHS[meta.key] : 0;
    const keyMode = resolveKeyMode(meta.key);
    const keySig = fifths === 0 ? '0' : (fifths > 0 ? `${fifths}s` : `${Math.abs(fifths)}f`);
    const timeNum = meta.timeNum || 4;
    const timeDen = meta.timeDen || 4;
    const measureCount = (score && score.measureCount) || (voices[0] ? voices[0].voice.measures.length : 0);

    const out = [];
    out.push('<?xml version="1.0" encoding="UTF-8"?>');
    out.push('<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.0">');
    out.push('  <meiHead><fileDesc><titleStmt>');
    out.push(`    <title>${xmlEsc(meta.title || 'Untitled Score')}</title>`);
    out.push('  </titleStmt><pubStmt/></fileDesc></meiHead>');
    out.push('  <music><body><mdiv><score>');
    out.push(`    <scoreDef meter.count="${xmlEsc(timeNum)}" meter.unit="${xmlEsc(timeDen)}" key.sig="${xmlEsc(keySig)}" key.mode="${xmlEsc(keyMode)}">`);
    out.push('      <staffGrp>');
    voices.forEach((v, idx) => {
      const clefSpec = resolveClefSpec(meta, v, idx);
      const staffLines = clefSpec.meiShape === 'perc' && clefSpec.meiLine === 1 ? 1 : 5;
      const disAttrs = clefSpec.dis ? ` clef.dis="${clefSpec.dis}" clef.dis.place="${clefSpec.disPlace}"` : '';
      out.push(`        <staffDef n="${idx + 1}" lines="${staffLines}" clef.shape="${clefSpec.meiShape}" clef.line="${clefSpec.meiLine}"${disAttrs} label="${xmlEsc(v.id)}"/>`);
    });
    out.push('      </staffGrp>');
    out.push('    </scoreDef>');
    out.push('    <section>');
    const hasPickup = scoreHasPickup(voices, timeNum, timeDen);
    const prevTieByVoice = voices.map(() => false);
    for (let m = 0; m < measureCount; m++) {
      const mNum = hasPickup ? m : (m + 1);
      out.push(`      <measure n="${mNum}">`);
      const measureDynams = [];
      voices.forEach((v, idx) => {
        out.push(`        <staff n="${idx + 1}"><layer n="1">`);
        const evs = v.voice.measures[m] || [];
        let mBeatPos = 0;
        for (const ev of evs) {
          if (ev.isSpacer) {
            mBeatPos += (Number.isFinite(ev.beats) && ev.beats > 0 ? ev.beats : 1);
            continue;
          }
          const dyn = normalizeDynamic(ev.dynamic);
          if (dyn) {
            const tstamp = quarterBeatToMeiTstamp(mBeatPos, timeDen);
            measureDynams.push(`        <dynam staff="${idx + 1}" place="below" tstamp="${tstamp}">${xmlEsc(dyn)}</dynam>`);
          }
          const rawBeats = Number.isFinite(ev.beats) && ev.beats > 0 ? ev.beats : 1;
          const dur = ev.baseDur === 0 ? 'breve' : (ev.baseDur != null ? ev.baseDur : 4);
          const dotsAttr = ev.dotCount ? ` dots="${xmlEsc(ev.dotCount)}"` : '';
          if (ev.isRest || !ev.pitches || ev.pitches.length === 0) {
            prevTieByVoice[idx] = false;
            out.push(`          <rest dur="${xmlEsc(dur)}"${dotsAttr}/>`);
          } else {
            const isTieIn = prevTieByVoice[idx];
            const isTieOut = Boolean(ev.tieOut);
            const tieVal = isTieIn && isTieOut ? 'm' : (isTieOut ? 'i' : (isTieIn ? 't' : ''));
            const tieAttr = tieVal ? ` tie="${tieVal}"` : '';
            if (ev.pitches.length === 1) {
              const pp = pitchParts(ev.pitches[0]);
              const acc = pp.alter === 1 ? ' accid="s"' : (pp.alter === -1 ? ' accid="f"' : (pp.alter >= 2 ? ' accid="ss"' : (pp.alter <= -2 ? ' accid="ff"' : '')));
              out.push(`          <note pname="${xmlEsc(pp.step.toLowerCase())}" oct="${xmlEsc(pp.octave)}" dur="${xmlEsc(dur)}"${dotsAttr}${acc}${tieAttr}/>`);
            } else {
              out.push(`          <chord dur="${xmlEsc(dur)}"${dotsAttr}${tieAttr}>`);
              for (const p of ev.pitches) {
                const pp = pitchParts(p);
                const acc = pp.alter === 1 ? ' accid="s"' : (pp.alter === -1 ? ' accid="f"' : (pp.alter >= 2 ? ' accid="ss"' : (pp.alter <= -2 ? ' accid="ff"' : '')));
                out.push(`            <note pname="${xmlEsc(pp.step.toLowerCase())}" oct="${xmlEsc(pp.octave)}"${acc}/>`);
              }
              out.push('          </chord>');
            }
            prevTieByVoice[idx] = isTieOut;
          }
          mBeatPos += rawBeats;
        }
        out.push('        </layer></staff>');
      });
      for (const dLine of measureDynams) out.push(dLine);
      out.push('      </measure>');
    }
    out.push('    </section>');
    out.push('  </score></mdiv></body></music>');
    out.push('</mei>');
    return out.join('\n') + '\n';
  }

  function encodeVLQ(val) {
    let v = Math.max(0, Math.floor(val));
    const bytes = [v & 0x7F];
    v >>= 7;
    while (v > 0) {
      bytes.unshift((v & 0x7F) | 0x80);
      v >>= 7;
    }
    return bytes;
  }

  function u32be(n) {
    return [(n >>> 24) & 0xFF, (n >>> 16) & 0xFF, (n >>> 8) & 0xFF, n & 0xFF];
  }

  function u16be(n) {
    return [(n >>> 8) & 0xFF, n & 0xFF];
  }

  function exportMIDI(score, bpm, realizeFn) {
    const ppq = 480;
    const rawBpm = Number(bpm || (score && score.meta && score.meta.tempo) || 90);
    const tempoBpm = Math.max(30, Math.min(260, Number.isFinite(rawBpm) ? rawBpm : 90));
    const usPerQuarter = Math.round(60000000 / tempoBpm);
    const voices = getActiveVoices(score || {});

    const tracks = [];
    // Track 0: Tempo & Time Signature meta track
    const t0 = [];
    t0.push(0x00, 0xFF, 0x51, 0x03, (usPerQuarter >>> 16) & 0xFF, (usPerQuarter >>> 8) & 0xFF, usPerQuarter & 0xFF);
    const timeNum = (score && score.meta && score.meta.timeNum) || 4;
    const timeDen = (score && score.meta && score.meta.timeDen) || 4;
    const denPow = Math.max(0, Math.round(Math.log2(Math.max(1, Number(timeDen) || 4))));
    t0.push(0x00, 0xFF, 0x58, 0x04, timeNum & 0xFF, denPow & 0xFF, 24, 8);
    t0.push(0x00, 0xFF, 0x2F, 0x00);
    tracks.push(t0);

    const GM_MELODIC_CHANNELS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];
    voices.forEach((v, chIdx) => {
      const ch = GM_MELODIC_CHANNELS[chIdx % GM_MELODIC_CHANNELS.length];
      const evList = [];
      const flat = [];
      for (const m of v.voice.measures) {
        for (const ev of m) {
          if (!ev.isRest && !ev.isSpacer && ev.pitches && ev.pitches.length > 0) {
            flat.push(ev);
          }
        }
      }
      let perf = null;
      if (typeof realizeFn === 'function') {
        try { const res = realizeFn(flat); if (Array.isArray(res) && res.length === flat.length) perf = res; } catch (_e) { perf = null; }
      }
      flat.forEach((ev, idx) => {
        const startTick = Math.max(0, Math.round((ev.beat || 0) * ppq));
        const rawGate = perf && perf[idx] && Number.isFinite(perf[idx].gate) && perf[idx].gate > 0 ? perf[idx].gate : 0.92;
        const gate = Math.max(0.05, Math.min(1.5, rawGate));
        const rawBeats = Number.isFinite(ev.beats) && ev.beats > 0 ? ev.beats : 1;
        const durTicks = Math.max(12, Math.round(rawBeats * ppq * gate));
        const rawGain = perf && perf[idx] && Number.isFinite(perf[idx].dynGain) && perf[idx].dynGain > 0 ? perf[idx].dynGain : 0.72;
        const gain = Math.max(0.05, Math.min(1.5, rawGain));
        const vel = Math.max(24, Math.min(127, Math.round(gain * 110)));
        for (const p of ev.pitches) {
          const pp = pitchParts(p);
          const midi = Math.max(0, Math.min(127, Math.round(Number.isFinite(pp.midi) ? pp.midi : 60)));
          evList.push({ tick: startTick, status: 0x90 | ch, d1: midi, d2: vel });
          evList.push({ tick: startTick + durTicks, status: 0x80 | ch, d1: midi, d2: 0 });
        }
      });
      evList.sort((a, b) => a.tick - b.tick || (a.status & 0xF0) - (b.status & 0xF0));
      const trk = [];
      let prevTick = 0;
      for (const e of evList) {
        const dt = Math.max(0, e.tick - prevTick);
        prevTick = e.tick;
        trk.push(...encodeVLQ(dt), e.status, e.d1, e.d2);
      }
      trk.push(0x00, 0xFF, 0x2F, 0x00);
      tracks.push(trk);
    });

    const bytes = [];
    // MThd
    bytes.push(0x4D, 0x54, 0x68, 0x64, ...u32be(6), ...u16be(1), ...u16be(tracks.length), ...u16be(ppq));
    for (const trk of tracks) {
      bytes.push(0x4D, 0x54, 0x72, 0x6B, ...u32be(trk.length), ...trk);
    }
    return new Uint8Array(bytes);
  }

  function durationTicksToUrtext(ticks, divisions) {
    const q = Math.max(0.125, ticks / Math.max(1, divisions));
    if (q >= 3.75) return '1';
    if (q >= 2.75) return '2.';
    if (q >= 1.75) return '2';
    if (q >= 1.35) return '4.';
    if (q >= 0.85) return '4';
    if (q >= 0.65) return '8.';
    if (q >= 0.42) return '8';
    if (q >= 0.20) return '16';
    return '32';
  }

  function importMusicXML(xmlText) {
    const parser = new DOMParser();
    const doc = parser.parseFromString(xmlText, 'application/xml');
    if (doc.querySelector('parsererror')) {
      throw new Error('Invalid MusicXML document');
    }
    const cleanHdr = (s) => String(s || '').replace(/[\r\n]+/g, ' ').trim();
    const title = cleanHdr((doc.querySelector('work-title') || doc.querySelector('movement-title'))?.textContent) || 'Imported MusicXML';
    const composer = cleanHdr(doc.querySelector('creator[type="composer"]')?.textContent);
    const fifths = doc.querySelector('attributes key fifths')?.textContent?.trim() || '0';
    const keyMode = (doc.querySelector('attributes key mode')?.textContent?.trim() || 'major').toLowerCase();
    const key = keyMode === 'minor' ? (FIFTHS_TO_MINOR[fifths] || 'Am') : (FIFTHS_TO_MAJOR[fifths] || 'C');
    const beats = doc.querySelector('attributes time beats')?.textContent?.trim() || '4';
    const beatType = doc.querySelector('attributes time beat-type')?.textContent?.trim() || '4';

    const header = [`title: ${title}`];
    if (composer) header.push(`composer: ${composer}`);
    header.push(`time: ${beats}/${beatType}`);
    header.push(`key: ${key}`);

    const parts = Array.from(doc.querySelectorAll('part'));
    const voiceStreams = []; // each entry: array of measure strings
    const voiceClefs = [];

    for (const part of parts) {
      let divisions = 1;
      const measures = Array.from(part.querySelectorAll('measure'));
      const staffClefMap = new Map();
      const staffLinesMap = new Map();
      // Track per-staff (or per-part) streams cleanly when <backup>/<staff> appear
      const staffMeasureMap = new Map(); // staffKey -> array of measure token strings
      for (let mi = 0; mi < measures.length; mi++) {
        const m = measures[mi];
        const attrEl = m.querySelector('attributes');
        if (attrEl) {
          const divEl = attrEl.querySelector('divisions');
          if (divEl) {
            const parsedDiv = parseInt(divEl.textContent.trim(), 10);
            if (parsedDiv > 0) divisions = parsedDiv;
          }
          for (const sd of Array.from(attrEl.querySelectorAll('staff-details'))) {
            const sn = sd.getAttribute('number') || '1';
            const sl = parseInt(sd.querySelector('staff-lines')?.textContent?.trim() || '0', 10);
            if (sl > 0 && !staffLinesMap.has(sn)) staffLinesMap.set(sn, sl);
          }
          for (const cf of Array.from(attrEl.querySelectorAll('clef'))) {
            const sn = cf.getAttribute('number') || '1';
            if (!staffClefMap.has(sn)) {
              const sign = cf.querySelector('sign')?.textContent?.trim() || 'G';
              const line = cf.querySelector('line')?.textContent?.trim() || '2';
              const octCh = cf.querySelector('clef-octave-change')?.textContent?.trim() || '0';
              staffClefMap.set(sn, reverseClefName(sign, line, octCh, staffLinesMap.get(sn) || 0));
            }
          }
        }
        // Group notes and pending FIFO dynamics in this measure by staff number (default '1')
        const staffNotes = new Map();
        const staffPrimaryVoice = new Map();
        const staffPendingDyn = new Map();
        const staffNoteDyns = new WeakMap();
        for (const child of Array.from(m.children)) {
          const tag = child.localName;
          if (tag === 'direction') {
            appendDirectionDynamics(child, staffPendingDyn);
            continue;
          }
          if (tag !== 'note') continue;
          if (child.querySelector('grace')) continue; // skip zero-duration grace ornaments for beat stability
          const st = child.querySelector('staff')?.textContent?.trim() || '1';
          const vc = child.querySelector('voice')?.textContent?.trim() || '1';
          if (!staffPrimaryVoice.has(st)) staffPrimaryVoice.set(st, vc);
          if (vc !== staffPrimaryVoice.get(st)) continue;
          if (!staffNotes.has(st)) staffNotes.set(st, []);
          staffNotes.get(st).push(child);
          const isChord = Boolean(child.querySelector('chord'));
          if (!isChord && staffPendingDyn.has(st) && staffPendingDyn.get(st).length > 0) {
            staffNoteDyns.set(child, staffPendingDyn.get(st).shift());
          }
        }
        if (staffNotes.size === 0) {
          const restTok = `r:${beatType === '4' && beats === '4' ? '1' : '2'}`;
          if (staffMeasureMap.size === 0) staffMeasureMap.set('1', []);
          for (const [, list] of staffMeasureMap.entries()) list.push(restTok);
          continue;
        }
        const formatXmlStaffTokens = (notes) => {
          const toks = [];
          let chordBuf = null;
          const flushChord = () => {
            if (!chordBuf) return;
            const prefix = chordBuf.dyn ? `@${chordBuf.dyn} ` : '';
            toks.push(
              chordBuf.pitches.length === 1
                ? `${prefix}${chordBuf.pitches[0]}:${chordBuf.dur}`
                : `${prefix}[${chordBuf.pitches.join(',')}]:${chordBuf.dur}`,
            );
            chordBuf = null;
          };
          for (const n of notes) {
            const isRest = Boolean(n.querySelector('rest'));
            const isChord = Boolean(n.querySelector('chord'));
            const dynMark = staffNoteDyns.get(n) || '';
            const typeEl = n.querySelector('type');
            const durEl = n.querySelector('duration');
            let durStr;
            const xmlTypeKey = typeEl ? typeEl.textContent.trim() : '';
            if (xmlTypeKey && XML_TYPE_TO_DUR[xmlTypeKey] != null) {
              const baseDur = XML_TYPE_TO_DUR[xmlTypeKey];
              const dots = n.querySelectorAll('dot').length;
              durStr = `${baseDur}${dots === 2 ? '..' : (dots === 1 ? '.' : '')}`;
            } else if (durEl) {
              durStr = durationTicksToUrtext(parseInt(durEl.textContent.trim(), 10) || divisions, divisions);
            } else {
              durStr = '4';
            }
            const tieStart = Boolean(n.querySelector('tie[type="start"]'));
            if (isRest) {
              flushChord();
              toks.push(dynMark ? `@${dynMark} r:${durStr}` : `r:${durStr}`);
              continue;
            }
            const step = (n.querySelector('pitch step')?.textContent?.trim() || 'C').toUpperCase();
            const alterRaw = parseFloat(n.querySelector('pitch alter')?.textContent?.trim() || '0');
            const alter = Number.isFinite(alterRaw) ? Math.round(alterRaw) : 0;
            const octave = n.querySelector('pitch octave')?.textContent?.trim() || '4';
            const acc = alter === 1 ? '#' : (alter === -1 ? 'b' : (alter >= 2 ? '##' : (alter <= -2 ? 'bb' : '')));
            const pitchStr = `${step}${acc}${octave}`;
            if (isChord && chordBuf) {
              chordBuf.pitches.push(pitchStr);
              if (tieStart && !chordBuf.dur.endsWith('~')) chordBuf.dur += '~';
            } else {
              flushChord();
              chordBuf = { pitches: [pitchStr], dur: durStr + (tieStart ? '~' : ''), dyn: dynMark };
            }
          }
          flushChord();
          return toks.length > 0 ? toks.join(' ') : 'r:1';
        };
        for (const [st, notes] of staffNotes.entries()) {
          if (!staffMeasureMap.has(st)) {
            staffMeasureMap.set(st, new Array(mi).fill('r:1'));
          }
          staffMeasureMap.get(st).push(formatXmlStaffTokens(notes));
        }
        const restPad = `r:${beatType === '4' && beats === '4' ? '1' : '2'}`;
        for (const [trackedSt, list] of staffMeasureMap.entries()) {
          if (!staffNotes.has(trackedSt)) list.push(restPad);
        }
      }
      for (const [stKey, mList] of Array.from(staffMeasureMap.entries()).sort((a, b) => Number(a[0]) - Number(b[0]))) {
        voiceStreams.push(mList);
        if (staffClefMap.has(stKey)) {
          const cf = staffClefMap.get(stKey);
          const sl = staffLinesMap.get(stKey) || 0;
          voiceClefs.push(cf === 'perc' && sl === 1 ? 'perc1' : cf);
        } else {
          voiceClefs.push('');
        }
      }
    }

    const activeClefs = voiceClefs.slice(0, 4);
    if (activeClefs.some(Boolean)) {
      if (voiceStreams.length <= 1) header.push(`clef: ${activeClefs[0] || 'treble'}`);
      else header.push(`clefs: ${activeClefs.map((c) => c || 'treble').join(', ')}`);
    }

    const voiceNames = ['V1', 'V2', 'V3', 'V4'];
    const body = [];
    voiceStreams.slice(0, 4).forEach((mTokens, idx) => {
      const nonEmpty = mTokens.filter(Boolean);
      if (nonEmpty.length > 0) {
        body.push(`${voiceNames[idx]}:\n${nonEmpty.join(' | ')} ||`);
      }
    });
    return header.join('\n') + '\n' + body.join('\n');
  }

  function collectMeiLayerTokens(node, entries, state) {
    const st = state || { beat: 0, scale: 1, barBeats: 4 };
    const MAX_DEPTH = 32;
    const stack = [];
    const rootChildren = node.children;
    for (let i = rootChildren.length - 1; i >= 0; i--) {
      stack.push({ el: rootChildren[i], scale: st.scale, depth: 0 });
    }
    while (stack.length > 0) {
      const frame = stack.pop();
      const child = frame.el;
      const tag = child.localName;
      if (tag === 'beam' || tag === 'tuplet' || tag === 'bTrem' || tag === 'fTrem' || tag === 'layer') {
        if (frame.depth >= MAX_DEPTH) continue;
        let nextScale = frame.scale;
        if (tag === 'tuplet') {
          const num = parseInt(child.getAttribute('num') || '0', 10);
          const numbase = parseInt(child.getAttribute('numbase') || '0', 10);
          if (num > 0 && numbase > 0) nextScale = frame.scale * (numbase / num);
        }
        const nested = child.children;
        for (let i = nested.length - 1; i >= 0; i--) {
          stack.push({ el: nested[i], scale: nextScale, depth: frame.depth + 1 });
        }
        continue;
      }
      if (tag === 'graceGrp') continue;
      const rawDur = child.getAttribute('dur') || '4';
      const dur = rawDur === 'breve' ? '0' : rawDur;
      const dots = parseInt(child.getAttribute('dots') || '0', 10);
      const durStr = `${dur}${dots === 2 ? '..' : (dots === 1 ? '.' : '')}`;
      const baseQ = tag === 'mRest' ? st.barBeats : (dur === '0' ? 8 : (4 / (parseFloat(dur) || 4)));
      const qDur = (tag === 'mRest' ? baseQ : (dots === 2 ? baseQ * 1.75 : (dots === 1 ? baseQ * 1.5 : baseQ))) * frame.scale;
      if (tag === 'rest' || tag === 'mRest') {
        entries.push({ tok: `r:${tag === 'mRest' ? '1' : durStr}`, beat: st.beat, dyns: [] });
        st.beat += qDur;
      } else if (tag === 'note') {
        const pname = (child.getAttribute('pname') || 'c').toUpperCase();
        const oct = child.getAttribute('oct') || '4';
        const acc = child.getAttribute('accid') || child.getAttribute('accid.ges') || '';
        const accSym = acc === 's' ? '#' : (acc === 'f' ? 'b' : (acc === 'ss' || acc === 'x' ? '##' : (acc === 'ff' ? 'bb' : '')));
        entries.push({ tok: `${pname}${accSym}${oct}:${durStr}`, beat: st.beat, dyns: [] });
        st.beat += qDur;
      } else if (tag === 'chord') {
        const notes = Array.from(child.getElementsByTagNameNS('*', 'note')).map((n) => {
          const pname = (n.getAttribute('pname') || 'c').toUpperCase();
          const oct = n.getAttribute('oct') || '4';
          const acc = n.getAttribute('accid') || n.getAttribute('accid.ges') || '';
          const accSym = acc === 's' ? '#' : (acc === 'f' ? 'b' : (acc === 'ss' || acc === 'x' ? '##' : (acc === 'ff' ? 'bb' : '')));
          return `${pname}${accSym}${oct}`;
        });
        if (notes.length > 0) {
          entries.push({ tok: `[${notes.join(',')}]:${durStr}`, beat: st.beat, dyns: [] });
          st.beat += qDur;
        }
      }
    }
  }

  function importMEI(meiText) {
    const parser = new DOMParser();
    const doc = parser.parseFromString(meiText, 'application/xml');
    if (doc.querySelector('parsererror')) {
      throw new Error('Invalid MEI document');
    }
    const title = String(doc.getElementsByTagNameNS('*', 'title')[0]?.textContent || '').replace(/[\r\n]+/g, ' ').trim() || 'Imported MEI';
    const scoreDef = doc.getElementsByTagNameNS('*', 'scoreDef')[0];
    const beats = scoreDef?.getAttribute('meter.count') || '4';
    const beatType = scoreDef?.getAttribute('meter.unit') || '4';
    const barBeats = (parseInt(beats, 10) || 4) * (4 / (parseInt(beatType, 10) || 4));
    const keySig = scoreDef?.getAttribute('key.sig') || '0';
    const keyMode = (scoreDef?.getAttribute('key.mode') || 'major').toLowerCase();
    let fifths = '0';
    if (/^\d+s$/i.test(keySig)) fifths = String(parseInt(keySig, 10));
    else if (/^\d+f$/i.test(keySig)) fifths = String(-parseInt(keySig, 10));
    const key = keyMode === 'minor' ? (FIFTHS_TO_MINOR[fifths] || 'Am') : (FIFTHS_TO_MAJOR[fifths] || 'C');

    const staffClefMap = new Map();
    for (const sd of Array.from(doc.getElementsByTagNameNS('*', 'staffDef'))) {
      const sn = sd.getAttribute('n') || '1';
      const shape = sd.getAttribute('clef.shape');
      if (!shape) continue;
      const line = sd.getAttribute('clef.line') || '2';
      const dis = parseInt(sd.getAttribute('clef.dis') || '0', 10) || 0;
      const disPlace = (sd.getAttribute('clef.dis.place') || '').toLowerCase();
      const octCh = dis === 8 ? (disPlace === 'below' ? -1 : 1) : 0;
      const sl = parseInt(sd.getAttribute('lines') || '5', 10) || 5;
      staffClefMap.set(sn, reverseClefName(shape, line, octCh, sl));
    }

    const measures = Array.from(doc.getElementsByTagNameNS('*', 'measure'));
    const staffMap = new Map();
    for (let mi = 0; mi < measures.length; mi++) {
      const m = measures[mi];
      const measureDyns = Array.from(m.children).filter((c) => c.localName === 'dynam');
      const staves = Array.from(m.getElementsByTagNameNS('*', 'staff'));
      const seenStaves = new Set();
      for (const st of staves) {
        const sn = st.getAttribute('n') || '1';
        seenStaves.add(sn);
        if (!staffMap.has(sn)) staffMap.set(sn, new Array(mi).fill('r:1'));
        const layer = st.getElementsByTagNameNS('*', 'layer')[0] || st;
        const entries = [];
        collectMeiLayerTokens(layer, entries, { beat: 0, scale: 1, barBeats });
        if (entries.length > 0 && measureDyns.length > 0) {
          for (const dEl of measureDyns) {
            const staffAttr = (dEl.getAttribute('staff') || '1').trim().split(/\s+/);
            if (!staffAttr.includes(sn)) continue;
            const mark = normalizeDynamic(dEl.textContent);
            if (!mark) continue;
            const targetBeat = meiTstampToQuarterBeat(dEl.getAttribute('tstamp') || '1', parseInt(beatType, 10) || 4);
            let idx = entries.findIndex((e) => e.beat >= targetBeat - 0.05);
            if (idx < 0) idx = entries.length - 1;
            entries[idx].dyns.push(mark);
          }
        }
        const toks = entries.map((e) => (e.dyns.length > 0 ? `@${e.dyns[e.dyns.length - 1]} ${e.tok}` : e.tok));
        staffMap.get(sn).push(toks.length > 0 ? toks.join(' ') : 'r:1');
      }
      for (const [trackedSn, list] of staffMap.entries()) {
        if (!seenStaves.has(trackedSn)) list.push('r:1');
      }
    }
    const header = [`title: ${title}`, `time: ${beats}/${beatType}`, `key: ${key}`];
    const sortedEntries = Array.from(staffMap.entries()).sort((a, b) => Number(a[0]) - Number(b[0])).slice(0, 4);
    if (staffClefMap.size > 0 && sortedEntries.length > 0) {
      const clefs = sortedEntries.map(([sn]) => staffClefMap.get(sn) || 'treble');
      if (clefs.length <= 1) header.push(`clef: ${clefs[0]}`);
      else header.push(`clefs: ${clefs.join(', ')}`);
    }
    const voiceNames = ['V1', 'V2', 'V3', 'V4'];
    const body = [];
    sortedEntries.forEach(([, mList], idx) => {
      const nonEmpty = mList.filter(Boolean);
      if (nonEmpty.length > 0) body.push(`${voiceNames[idx]}:\n${nonEmpty.join(' | ')} ||`);
    });
    return header.join('\n') + '\n' + body.join('\n');
  }

  function midiToPitchToken(midi) {
    const names = ['C', 'C#', 'D', 'Eb', 'E', 'F', 'F#', 'G', 'Ab', 'A', 'Bb', 'B'];
    const oct = Math.floor(midi / 12) - 1;
    return `${names[((midi % 12) + 12) % 12]}${oct}`;
  }

  function beatsToUrtextDur(beats) {
    if (!Number.isFinite(beats) || beats <= 0) return '4';
    if (beats >= 3.5) return '1';
    if (beats >= 2.75) return '2.';
    if (beats >= 1.75) return '2';
    if (beats >= 1.35) return '4.';
    if (beats >= 0.75) return '4';
    if (beats >= 0.375) return '8';
    return '16';
  }

  function readMidiVLQ(data, pos, end) {
    let value = 0;
    for (let vi = 0; vi < 4; vi++) {
      if (pos >= end) return { value: 0, nextPos: pos, ok: false };
      const b = data[pos++];
      value = value * 128 + (b & 0x7F);
      if (!(b & 0x80)) return { value, nextPos: pos, ok: true };
    }
    return { value: 0, nextPos: pos, ok: false };
  }

  function importMIDI(arrayBuffer) {
    const data = arrayBuffer instanceof Uint8Array ? arrayBuffer : new Uint8Array(arrayBuffer);
    if (data.length < 14 || String.fromCharCode(data[0], data[1], data[2], data[3]) !== 'MThd') {
      throw new Error('Invalid MIDI file header');
    }
    const hdrLen = ((data[4] << 24) | (data[5] << 16) | (data[6] << 8) | data[7]) >>> 0;
    if (hdrLen < 6 || 8 + hdrLen > data.length) {
      throw new Error('Invalid MIDI file header length');
    }
    const numTracks = (data[10] << 8) | data[11];
    const rawDiv = (data[12] << 8) | data[13];
    const ppq = (rawDiv > 0 && !(rawDiv & 0x8000)) ? rawDiv : 480;
    let pos = 8 + hdrLen;
    let bpm = 90;
    let timeNum = 4;
    let timeDen = 4;
    let sawTimeSig = false;
    let keyName = 'C';
    let sawKeySig = false;
    const MAJ_KEYS = { '-7': 'Cb', '-6': 'Gb', '-5': 'Db', '-4': 'Ab', '-3': 'Eb', '-2': 'Bb', '-1': 'F', '0': 'C', '1': 'G', '2': 'D', '3': 'A', '4': 'E', '5': 'B', '6': 'F#', '7': 'C#' };
    const MIN_KEYS = { '-7': 'Abm', '-6': 'Ebm', '-5': 'Bbm', '-4': 'Fm', '-3': 'Cm', '-2': 'Gm', '-1': 'Dm', '0': 'Am', '1': 'Em', '2': 'Bm', '3': 'F#m', '4': 'C#m', '5': 'G#m', '6': 'D#m', '7': 'A#m' };
    const voiceNotes = [];

    for (let t = 0; t < numTracks && pos + 8 <= data.length; t++) {
      const tag = String.fromCharCode(data[pos], data[pos + 1], data[pos + 2], data[pos + 3]);
      const len = ((data[pos + 4] << 24) | (data[pos + 5] << 16) | (data[pos + 6] << 8) | data[pos + 7]) >>> 0;
      pos += 8;
      const end = Math.min(data.length, pos + len);
      if (tag !== 'MTrk') { pos = end; continue; }

      let tick = 0;
      let running = 0;
      const active = new Map();
      const notes = [];
      while (pos < end) {
        const dVlq = readMidiVLQ(data, pos, end);
        if (!dVlq.ok) break;
        pos = dVlq.nextPos;
        tick += dVlq.value;
        if (pos >= end) break;
        let status = data[pos];
        if (status & 0x80) {
          pos++;
          if (status < 0xF0) running = status;
          else if (status < 0xF8) running = 0;
        } else {
          status = running;
        }
        if (status < 0x80) break;

        if (status === 0xFF) {
          if (pos >= end) break;
          const metaType = data[pos++];
          const mVlq = readMidiVLQ(data, pos, end);
          if (!mVlq.ok) break;
          pos = mVlq.nextPos;
          const mlen = mVlq.value;
          if (mlen < 0 || pos + mlen > end) break;
          if (metaType === 0x51 && mlen === 3 && pos + 3 <= end) {
            const us = (data[pos] << 16) | (data[pos + 1] << 8) | data[pos + 2];
            if (us > 0) bpm = Math.max(20, Math.min(400, Math.round(60000000 / us)));
          } else if (metaType === 0x58 && mlen >= 2 && pos + 2 <= end && !sawTimeSig) {
            const nn = data[pos];
            const dd = 1 << Math.min(data[pos + 1], 6);
            if (nn > 0 && dd > 0) { timeNum = nn; timeDen = dd; sawTimeSig = true; }
          } else if (metaType === 0x59 && mlen >= 2 && pos + 2 <= end && !sawKeySig) {
            const sf = data[pos] > 127 ? data[pos] - 256 : data[pos];
            const mi = data[pos + 1];
            const k = (mi === 1 ? MIN_KEYS : MAJ_KEYS)[String(sf)];
            if (k) { keyName = k; sawKeySig = true; }
          }
          pos += mlen;
        } else if (status === 0xF0 || status === 0xF7) {
          const sVlq = readMidiVLQ(data, pos, end);
          if (!sVlq.ok) break;
          pos = sVlq.nextPos;
          const slen = sVlq.value;
          if (slen < 0 || pos + slen > end) break;
          pos += slen;
        } else if (status >= 0xF8) {
          continue;
        } else {
          const hi = status & 0xF0;
          const need = (hi === 0xC0 || hi === 0xD0) ? 1 : 2;
          if (pos + need > end) break;
          const d1 = data[pos++];
          const d2 = need === 1 ? 0 : data[pos++];
          if (hi === 0x90 && d2 > 0) {
            let q = active.get(d1);
            if (!q) { q = []; active.set(d1, q); }
            q.push(tick);
          } else if (hi === 0x80 || (hi === 0x90 && d2 === 0)) {
            const q = active.get(d1);
            if (q && q.length > 0) {
              const st = q.shift();
              if (q.length === 0) active.delete(d1);
              notes.push({ start: st / ppq, dur: Math.max(0.25, (tick - st) / ppq), midi: d1 });
            }
          }
        }
      }
      for (const [d1, q] of active.entries()) {
        for (const st of q) {
          notes.push({ start: st / ppq, dur: Math.max(0.25, (tick - st) / ppq), midi: d1 });
        }
      }
      active.clear();
      pos = end;
      if (notes.length > 0) {
        notes.sort((a, b) => a.start - b.start || a.midi - b.midi);
        voiceNotes.push(notes);
      }
    }

    const barBeats = Math.max(0.25, timeNum * (4 / timeDen));
    const header = [`title: Imported MIDI`, `tempo: ${bpm}`, `time: ${timeNum}/${timeDen}`, `key: ${keyName}`];
    const voiceNames = ['V1', 'V2', 'V3', 'V4'];
    const body = [];
    voiceNotes.slice(0, 4).forEach((notes, vIdx) => {
      const measures = [];
      let cur = [];
      let mBeats = 0;
      for (const n of notes) {
        const dStr = beatsToUrtextDur(n.dur);
        const stepBeats = dStr === '1' ? 4 : (dStr === '2.' ? 3 : (dStr === '2' ? 2 : (dStr === '4.' ? 1.5 : (dStr === '4' ? 1 : (dStr === '8' ? 0.5 : 0.25)))));
        if (mBeats + stepBeats > barBeats + 0.01 && cur.length > 0) {
          measures.push(cur.join(' '));
          cur = [];
          mBeats = 0;
        }
        cur.push(`${midiToPitchToken(n.midi)}:${dStr}`);
        mBeats += stepBeats;
      }
      if (cur.length > 0) measures.push(cur.join(' '));
      body.push(`${voiceNames[vIdx]}:\n${measures.join(' | ')} ||`);
    });
    return header.join('\n') + '\n' + body.join('\n');
  }

  function listDslParts(dslText) {
    const found = [];
    const seen = new Set();
    for (const ln of String(dslText || '').split(/\r?\n/)) {
      const m = ln.trim().match(/^(V1b|V1|V2b|V2|V3|V4)\s*:/i);
      if (m) {
        const id = m[1].toUpperCase().replace('B', 'b');
        if (!seen.has(id)) { seen.add(id); found.push(id); }
      }
    }
    return found;
  }

  function filterDslByPart(dslText, partId) {
    if (!partId || partId === 'all') return dslText;
    const target = partId.toUpperCase().replace('B', 'b');
    const staffIdx = (target === 'V4') ? 3 : (target === 'V3') ? 2 : (target === 'V2' || target === 'V2b') ? 1 : 0;
    const lines = String(dslText || '').split(/\r?\n/);
    const out = [];
    let currentVoice = null;
    let isGrandLayout = false;
    let hasClefHeader = false;
    let extractedClef = null;
    let extractedInstrument = null;
    let hasSingleInstIdx = -1;
    let insertedVoice = false;
    for (const ln of lines) {
      const trimmed = ln.trim();
      const vm = trimmed.match(/^(V1b|V1|V2b|V2|V3|V4)\s*:(.*)$/i);
      if (vm) {
        currentVoice = vm[1].toUpperCase().replace('B', 'b');
        if (currentVoice === target) {
          if (!insertedVoice && !hasClefHeader) {
            if (extractedClef) {
              out.push(`clef: ${extractedClef}`);
            } else if (isGrandLayout && (target === 'V2' || target === 'V2b')) {
              out.push('clef: bass');
            }
          }
          out.push(`V1:${vm[2]}`);
          insertedVoice = true;
        }
        continue;
      }
      if (currentVoice === null) {
        if (/^layout\s*:\s*grand/i.test(trimmed)) {
          isGrandLayout = true;
          out.push('layout: single');
        } else if (/^layout\s*:/i.test(trimmed) && !/^layout\s*:\s*single/i.test(trimmed)) {
          out.push('layout: single');
        } else if (/^groups\s*:/i.test(trimmed)) {
          continue;
        } else if (/^clefs\s*:/i.test(trimmed)) {
          const vals = trimmed.split(':').slice(1).join(':').split(',').map(s => s.trim()).filter(Boolean);
          const pick = vals[staffIdx] || vals[0];
          if (pick) {
            extractedClef = pick;
            out.push(`clefs: ${pick}`);
          }
        } else if (/^parts\s*:/i.test(trimmed)) {
          const vals = trimmed.split(':').slice(1).join(':').split(',').map(s => s.trim()).filter(Boolean);
          const pick = vals[staffIdx] || vals[0];
          if (pick) out.push(`parts: ${pick}`);
        } else if (/^instruments\s*:/i.test(trimmed)) {
          const vals = trimmed.split(':').slice(1).join(':').split(',').map(s => s.trim()).filter(Boolean);
          const pick = vals[staffIdx] || vals[0];
          if (pick) {
            extractedInstrument = pick;
            out.push(`instruments: ${pick}`);
            if (hasSingleInstIdx >= 0) out[hasSingleInstIdx] = `instrument: ${pick}`;
          }
        } else if (/^instrument\s*:/i.test(trimmed)) {
          hasSingleInstIdx = out.length;
          out.push(extractedInstrument ? `instrument: ${extractedInstrument}` : ln);
        } else {
          if (/^clef\s*:/i.test(trimmed)) hasClefHeader = true;
          out.push(ln);
        }
      } else if (currentVoice === target) {
        out.push(ln);
      }
    }
    return out.join('\n');
  }

  function shiftDiatonicPitch(letter, acc, oct, deltaSteps) {
    const idx = DIATONIC_STEPS.indexOf(letter.toUpperCase());
    if (idx < 0) return `${letter}${acc}${oct}`;
    const total = Math.max(7, Math.min(55, oct * 7 + idx + deltaSteps));
    const newOct = Math.floor(total / 7);
    const newIdx = total % 7;
    return `${DIATONIC_STEPS[newIdx]}${acc}${newOct}`;
  }

  /**
   * Deterministically edit the `noteIdx`-th pitched note or rest token inside `voiceId` in `dslText`.
   * action: { pitchDelta?: number, accidental?: '#' | 'b' | '', duration?: string, toggleRest?: boolean }
   */
  function editNoteTokenInDsl(dslText, voiceId, noteIdx, action) {
    const targetVoice = (voiceId || 'V1').toUpperCase().replace('B', 'b');
    const lines = String(dslText || '').split(/\r?\n/);
    let curVoice = null;
    let seenIdx = 0;
    let modified = false;

    const singlePitchRe = /^([A-Ga-g])(##|bb|[#bnx])?(-?\d)$/;
    const noteRe = /^([A-Ga-g])(##|bb|[#bnx])?(-?\d):(\d+(?:\.\.|\.|t)?)(.*)$/;
    const chordRe = /^\[([^\]]+)\]:(\d+(?:\.\.|\.|t)?)(.*)$/;
    const restRe = /^([rs]):(\d+(?:\.\.|\.|t)?)(.*)$/i;

    for (let li = 0; li < lines.length; li++) {
      const raw = lines[li];
      const trimmed = raw.trim();
      if (!trimmed || trimmed.startsWith('#')) continue;

      let prefix = '';
      let body = raw;
      const vm = trimmed.match(/^(V1b|V1|V2b|V2|V3|V4)\s*:(.*)$/i);
      if (vm) {
        curVoice = vm[1].toUpperCase().replace('B', 'b');
        const colonPos = raw.indexOf(':');
        prefix = raw.slice(0, colonPos + 1);
        body = raw.slice(colonPos + 1);
      }
      if (curVoice !== targetVoice) continue;

      const tokens = body.split(/(\s+)/);
      for (let ti = 0; ti < tokens.length; ti++) {
        const tok = tokens[ti];
        if (!tok || /^\s+$/.test(tok) || tok === '|' || tok === '||' || tok === '|:' || tok === ':|' || tok === '(' || tok === ')' || tok.startsWith('@')) {
          continue;
        }
        const leadMatch = tok.match(/^(\(+)/);
        const trailMatch = tok.match(/(\)+)$/);
        const leadParen = leadMatch ? leadMatch[1] : '';
        const trailParen = trailMatch ? trailMatch[1] : '';
        const core = tok.slice(leadParen.length, tok.length - trailParen.length);
        if (!core || core.startsWith('@')) continue;

        const nm = core.match(noteRe);
        const cm = !nm ? core.match(chordRe) : null;
        const rm = (!nm && !cm) ? core.match(restRe) : null;
        if (!nm && !cm && !rm) continue;

        if (seenIdx === noteIdx) {
          if (nm) {
            let letter = nm[1].toUpperCase();
            let acc = nm[2] || '';
            if (acc === 'x') acc = '##';
            else if (acc === 'n') acc = '';
            let oct = parseInt(nm[3], 10);
            let dur = nm[4];
            const suffix = nm[5] || '';
            if (action.toggleRest) {
              tokens[ti] = `${leadParen}r:${dur}${trailParen}`;
            } else {
              if (typeof action.accidental === 'string') acc = action.accidental;
              if (typeof action.duration === 'string' && action.duration) dur = action.duration;
              const pitched = typeof action.pitchDelta === 'number' && action.pitchDelta !== 0
                ? shiftDiatonicPitch(letter, acc, oct, action.pitchDelta)
                : `${letter}${acc}${oct}`;
              tokens[ti] = `${leadParen}${pitched}:${dur}${suffix}${trailParen}`;
            }
            modified = tokens[ti] !== tok;
          } else if (cm) {
            let dur = cm[2];
            const suffix = cm[3] || '';
            if (action.toggleRest) {
              tokens[ti] = `${leadParen}r:${dur}${trailParen}`;
            } else {
              if (typeof action.duration === 'string' && action.duration) dur = action.duration;
              const parts = cm[1].split(',').map(p => {
                const pm = p.trim().match(singlePitchRe);
                if (!pm) return p.trim();
                const letter = pm[1].toUpperCase();
                let acc = pm[2] || '';
                if (acc === 'x') acc = '##';
                else if (acc === 'n') acc = '';
                const oct = parseInt(pm[3], 10);
                if (typeof action.accidental === 'string') acc = action.accidental;
                return (typeof action.pitchDelta === 'number' && action.pitchDelta !== 0)
                  ? shiftDiatonicPitch(letter, acc, oct, action.pitchDelta)
                  : `${letter}${acc}${oct}`;
              });
              tokens[ti] = `${leadParen}[${parts.join(',')}]:${dur}${suffix}${trailParen}`;
            }
            modified = tokens[ti] !== tok;
          } else if (rm) {
            const kind = rm[1];
            let dur = rm[2];
            const suffix = rm[3] || '';
            const hasDur = typeof action.duration === 'string' && action.duration && action.duration !== dur;
            if (action.toggleRest) {
              tokens[ti] = `${leadParen}C4:${dur}${suffix}${trailParen}`;
              modified = true;
            } else if (hasDur) {
              tokens[ti] = `${leadParen}${kind}:${action.duration}${suffix}${trailParen}`;
              modified = true;
            }
          }
          break;
        }
        seenIdx++;
      }
      if (modified) {
        lines[li] = prefix + tokens.join('');
        break;
      }
    }
    return { dsl: lines.join('\n'), modified };
  }

  class UndoRedoStack {
    constructor(maxDepth = 50) {
      this._undo = [];
      this._redo = [];
      this._max = maxDepth;
    }
    push(snapshot) {
      if (this._undo.length > 0 && this._undo[this._undo.length - 1] === snapshot) return;
      this._undo.push(snapshot);
      if (this._undo.length > this._max) this._undo.shift();
      this._redo.length = 0;
    }
    undo(current) {
      if (this._undo.length === 0) return null;
      this._redo.push(current);
      return this._undo.pop();
    }
    redo(current) {
      if (this._redo.length === 0) return null;
      this._undo.push(current);
      return this._redo.pop();
    }
    canUndo() { return this._undo.length > 0; }
    canRedo() { return this._redo.length > 0; }
  }


  // ── LilyPond (.ly) native importer ──────────────────────────────────────
  function _lyStripComments(text) {
    // Strip %{ ... %} block comments and % line comments while preserving newlines
    let out = '';
    let i = 0;
    const n = text.length;
    while (i < n) {
      if (text[i] === '%' && text[i + 1] === '{') {
        i += 2;
        while (i < n && !(text[i] === '%' && text[i + 1] === '}')) {
          if (text[i] === '\n') out += '\n';
          i++;
        }
        i += 2;
      } else if (text[i] === '%') {
        while (i < n && text[i] !== '\n') i++;
      } else {
        out += text[i++];
      }
    }
    return out;
  }

  function _lyMatchBrace(str, openIdx) {
    let depth = 0;
    let inStr = false;
    for (let i = openIdx; i < str.length; i++) {
      const ch = str[i];
      if (ch === '\\' && inStr) { i++; continue; }
      if (ch === '"') { inStr = !inStr; continue; }
      if (inStr) continue;
      if (ch === '{') depth++;
      else if (ch === '}') {
        depth--;
        if (depth === 0) return i;
      }
    }
    return -1;
  }

  function _lyPitchToParts(tok) {
    // Supports Dutch/English LilyPond pitches: c, cis, des, ces, fis, bes, ees, as, cisis, ceses
    const m = /^([a-g])(isis|eses|is|es|ss|ff|s|f)?([',]*)([!?]*)$/.exec(tok);
    if (!m) return null;
    const letter = m[1].toUpperCase();
    const accRaw = m[2] || '';
    const octMarks = m[3] || '';
    let acc = '';
    if (accRaw === 'is' || accRaw === 's') acc = '#';
    else if (accRaw === 'es' || accRaw === 'f') acc = 'b';
    else if (accRaw === 'isis' || accRaw === 'ss') acc = '##';
    else if (accRaw === 'eses' || accRaw === 'ff') acc = 'bb';
    let octShift = 0;
    for (const c of octMarks) octShift += c === "'" ? 1 : -1;
    const diatonicMap = { C: 0, D: 1, E: 2, F: 3, G: 4, A: 5, B: 6 };
    return { letter, acc, octShift, step: diatonicMap[letter], hasMarks: octMarks.length > 0 };
  }

  function _lyResolveOctave(parts, relState) {
    if (!relState) {
      return Math.max(1, Math.min(7, 3 + parts.octShift));
    }
    // LilyPond \relative rule: pick octave minimizing diatonic step distance (<= 3)
    const prevAbs = relState.oct * 7 + relState.step;
    let bestOct = relState.oct;
    let bestDiff = 999;
    for (let o = 0; o <= 9; o++) {
      const d = Math.abs((o * 7 + parts.step) - prevAbs);
      if (d < bestDiff) { bestDiff = d; bestOct = o; }
    }
    const oct = Math.max(1, Math.min(7, bestOct + parts.octShift));
    relState.oct = oct;
    relState.step = parts.step;
    return oct;
  }

  function _lyNormClef(raw) {
    const c = (raw || '').replace(/['"]/g, '').toLowerCase();
    if (c === 'bass_8') return 'bass8vb';
    if (c === 'bass' || c === 'f' || c === 'subbass' || c === 'bass^8') return 'bass';
    if (c === 'treble_8' || c === 'g_8') return 'treble8vb';
    if (c === 'treble^8' || c === 'g^8') return 'treble8va';
    if (c === 'alto' || c === 'c') return 'alto';
    if (c === 'tenor') return 'tenor';
    if (c === 'mezzosoprano' || c === 'mezzo') return 'mezzo';
    if (c === 'soprano') return 'soprano';
    if (c === 'baritone' || c === 'varbaritone') return 'baritone';
    if (c === 'percussion') return 'percussion';
    return 'treble';
  }

  function _lyNormKey(pitchTok, modeTok) {
    const p = _lyPitchToParts(pitchTok);
    if (!p) return 'C';
    const isMinor = (modeTok || '').toLowerCase().includes('minor');
    const name = p.letter + p.acc;
    return isMinor ? `${name}m` : name;
  }

  function _lyCleanDur(durRaw) {
    if (!durRaw) return null;
    if (durRaw === '\\breve' || durRaw === 'breve') return '1';
    if (durRaw === '\\longa' || durRaw === 'longa') return '1';
    const m = /^(64|32|16|8|4|2|1)(\.{0,2})/.exec(durRaw);
    return m ? (m[1] + m[2]) : null;
  }

  function _lyExtractStaffBlocks(clean) {
    // Prefer explicit \new Staff ... { ... } blocks if present
    const blocks = [];
    const re = /\\new\s+(?:Staff|RhythmicStaff|TabStaff|GregorianTranscriptionStaff|MensuralStaff)(?:\s*=\s*"([^"]*)")?(?:\s*\\with\s*\{[^{}]*\})?/g;
    let m;
    while ((m = re.exec(clean)) !== null) {
      let idx = m.index + m[0].length;
      while (idx < clean.length && /\s/.test(clean[idx])) idx++;
      // Allow \relative <pitch>? before {
      let relRef = null;
      const relMatch = /^\\relative(?:\s+([a-g](?:isis|eses|is|es|s|f)?[',]*))?\s*/.exec(clean.slice(idx));
      if (relMatch) {
        relRef = relMatch[1] || 'c';
        idx += relMatch[0].length;
      }
      if (clean[idx] === '{') {
        const end = _lyMatchBrace(clean, idx);
        if (end > idx) {
          blocks.push({ name: m[1] || `Part ${blocks.length + 1}`, body: clean.slice(idx + 1, end), relRef });
          re.lastIndex = end + 1;
        }
      } else if (clean[idx] === '<' && clean[idx + 1] === '<') {
        let depth = 1;
        let j = idx + 2;
        while (j < clean.length - 1 && depth > 0) {
          if (clean[j] === '<' && clean[j + 1] === '<') { depth++; j += 2; continue; }
          if (clean[j] === '>' && clean[j + 1] === '>') { depth--; if (depth === 0) break; j += 2; continue; }
          j++;
        }
        if (depth === 0) {
          blocks.push({ name: m[1] || `Part ${blocks.length + 1}`, body: clean.slice(idx + 2, j), relRef });
          re.lastIndex = j + 2;
        }
      }
    }
    if (blocks.length > 0) return blocks;

    // Fallback: look for \relative <ref>? { ... } or top-level music { ... }
    const skipKw = /\\(header|layout|midi|paper|with|context|lyricmode|lyrics|addlyrics|figuremode|figures|drummode|drums)\s*$/;
    let searchIdx = 0;
    while (searchIdx < clean.length) {
      const bIdx = clean.indexOf('{', searchIdx);
      if (bIdx === -1) break;
      const prefix = clean.slice(Math.max(0, bIdx - 48), bIdx);
      const end = _lyMatchBrace(clean, bIdx);
      if (end === -1) break;
      if (!skipKw.test(prefix)) {
        const relMatch = /\\relative(?:\s+([a-g](?:isis|eses|is|es|s|f)?[',]*))?\s*$/.exec(prefix);
        const body = clean.slice(bIdx + 1, end);
        // Ignore pure \score wrapper if it contains inner braces with music
        if (/\\score\s*$/.test(prefix) && body.includes('{')) {
          searchIdx = bIdx + 1;
          continue;
        }
        blocks.push({ name: 'Part 1', body, relRef: relMatch ? (relMatch[1] || 'c') : null });
        break;
      }
      searchIdx = end + 1;
    }
    return blocks;
  }

  const _LY_MAX_BODY_DEPTH = 16;
  function _lyParseBody(body, relRef, initRelState, initPrevDur) {
    let clef = 'treble';
    let key = 'C';
    let time = '4/4';
    let tempo = null;
    let prevDur = initPrevDur || '4';
    let noteHeadStyle = null;
    let relState = initRelState ? { oct: initRelState.oct, step: initRelState.step } : null;
    if (!relState && relRef) {
      const rp = _lyPitchToParts(relRef);
      if (rp) relState = { oct: 3 + rp.octShift, step: rp.step };
    }

    const bars = [[]];
    let noteCount = 0;
    let restCount = 0;
    let i = 0;
    let n = body.length;
    let tupDepth = 0;
    let repExpansions = 0;

    const pushNoteToken = (tok) => {
      bars[bars.length - 1].push(tok);
    };

    const consumeLyArticulations = () => {
      const arts = [];
      while (i + 1 < n) {
        let a = '';
        if (body.startsWith('-.', i)) { a = '!stac'; i += 2; }
        else if (body.startsWith('--', i)) { a = '!ten'; i += 2; }
        else if (body.startsWith('->', i)) { a = '!acc'; i += 2; }
        else if (body.startsWith('-^', i)) { a = '!marc'; i += 2; }
        else if (body.startsWith('-_', i)) { a = '!port'; i += 2; }
        else break;
        if (a && !arts.includes(a)) arts.push(a);
      }
      if (noteHeadStyle && !arts.includes(`!${noteHeadStyle}`)) arts.push(`!${noteHeadStyle}`);
      return arts.join('');
    };
    const prependTagToLastEvent = (tag) => {
      const curBar = bars[bars.length - 1];
      let idx = curBar.length - 1;
      while (idx >= 0 && (curBar[idx] === ')' || curBar[idx] === '(' || curBar[idx].startsWith('@'))) {
        idx--;
      }
      if (idx >= 0) {
        // Avoid duplicating the exact same tag immediately before the event
        if (idx > 0 && curBar[idx - 1] === tag) return;
        curBar.splice(idx, 0, tag);
      } else {
        curBar.push(tag);
      }
    };

    while (i < n) {
      const ch = body[i];
      if (/\s/.test(ch)) { i++; continue; }
      if (ch === '_' && body.startsWith('__URTEXT_TUP_END__', i)) {
        bars[bars.length - 1].push('@tup:end');
        tupDepth = Math.max(0, tupDepth - 1);
        i += '__URTEXT_TUP_END__'.length;
        continue;
      }
      if (ch === '|') {
        if (bars[bars.length - 1].length > 0) bars.push([]);
        i++;
        continue;
      }
      if (ch === '~') {
        const curBar = bars[bars.length - 1];
        if (curBar.length > 0 && !curBar[curBar.length - 1].endsWith('~') && curBar[curBar.length - 1] !== '(' && curBar[curBar.length - 1] !== ')') {
          curBar[curBar.length - 1] += '~';
        }
        i++;
        continue;
      }
      if (ch === '(') {
        // LilyPond places '(' after the note it starts; Urtext places '(' before that note
        const curBar = bars[bars.length - 1];
        if (curBar.length > 0 && curBar[curBar.length - 1] !== '(' && curBar[curBar.length - 1] !== ')') {
          const last = curBar.pop();
          curBar.push('(');
          curBar.push(last);
        }
        i++;
        continue;
      }
      if (ch === ')') {
        bars[bars.length - 1].push(')');
        i++;
        continue;
      }
      if (ch === '[' || ch === ']' || ch === '{' || ch === '}') {
        i++;
        continue;
      }
      if (ch === '"' ) {
        i++;
        while (i < n && body[i] !== '"') { if (body[i] === '\\') i++; i++; }
        i++;
        continue;
      }
      if (ch === '#' && body[i + 1] === '(') {
        let depth = 1; i += 2;
        while (i < n && depth > 0) {
          if (body[i] === '(') depth++;
          else if (body[i] === ')') depth--;
          i++;
        }
        continue;
      }
      if (ch === '\\') {
        if (body[i + 1] === '<') {
          prependTagToLastEvent('@<');
          i += 2;
          continue;
        }
        if (body[i + 1] === '>') {
          prependTagToLastEvent('@>');
          i += 2;
          continue;
        }
        if (body[i + 1] === '!') {
          prependTagToLastEvent('@!');
          i += 2;
          continue;
        }
        const cm = /^\\([a-zA-Z_-]+)/.exec(body.slice(i));
        if (!cm) { i++; continue; }
        const cmd = cm[1];
        i += cm[0].length;
        if (cmd === 'clef') {
          const am = /^\s+"?([a-zA-Z0-9_^]+)"?/.exec(body.slice(i));
          if (am) { clef = _lyNormClef(am[1]); i += am[0].length; }
        } else if (cmd === 'key') {
          const km = /^\s+([a-g][a-z]*)\s+\\(major|minor)/.exec(body.slice(i));
          if (km) { key = _lyNormKey(km[1], km[2]); i += km[0].length; }
        } else if (cmd === 'time') {
          const tm = /^\s+(\d+\/\d+)/.exec(body.slice(i));
          if (tm) { time = tm[1]; i += tm[0].length; }
        } else if (cmd === 'tempo') {
          const tmp = /^\s*(?:"[^"]*"\s*)?(?:\d+\.*\s*=\s*(\d+))?/.exec(body.slice(i));
          if (tmp && tmp[1]) tempo = parseInt(tmp[1], 10);
          if (tmp) i += tmp[0].length;
        } else if (cmd === 'override' || cmd === 'set' || cmd === 'unset' || cmd === 'revert' || cmd === 'tweak') {
          let lineEnd = i;
          while (lineEnd < n && body[lineEnd] !== '\n' && body[lineEnd] !== '}') lineEnd++;
          const directive = body.slice(i, lineEnd);
          const nhMatch = cmd === 'override' ? /NoteHead\s*\.\s*style\s*=\s*#'([a-zA-Z-]+)/.exec(directive) : null;
          if (nhMatch) {
            const st = nhMatch[1].toLowerCase();
            if (st === 'harmonic' || st === 'diamond' || st === 'harmonic-mixed') noteHeadStyle = 'diamond';
            else if (st === 'mensural' || st === 'neomensural' || st === 'square') noteHeadStyle = 'sq';
            else noteHeadStyle = null;
          } else if (cmd === 'revert' && /NoteHead\s*\.\s*style/.test(directive)) {
            noteHeadStyle = null;
          }
          i = lineEnd;
        } else if (cmd === 'tuplet' || cmd === 'times') {
          const tm2 = /^\s+(\d+)\/(\d+)\s*/.exec(body.slice(i));
          if (tm2) {
            const num = cmd === 'tuplet' ? tm2[1] : tm2[2];
            const den = cmd === 'tuplet' ? tm2[2] : tm2[1];
            i += tm2[0].length;
            if (body[i] === '{') {
              const end = _lyMatchBrace(body, i);
              if (end > i && tupDepth < _LY_MAX_BODY_DEPTH) {
                const validTup = parseInt(num, 10) >= 2 && parseInt(den, 10) >= 2;
                if (validTup) bars[bars.length - 1].push(`@tup:${num}:${den}`);
                const inner = body.slice(i + 1, end);
                body = inner + (validTup ? ' __URTEXT_TUP_END__ ' : ' ') + body.slice(end + 1);
                n = body.length;
                i = 0;
                tupDepth++;
                continue;
              }
            }
          }
        } else if (cmd === 'staccato' || cmd === 'tenuto' || cmd === 'accent' || cmd === 'marcato' || cmd === 'portato' || cmd === 'fermata' || cmd === 'trill' || cmd === 'prall' || cmd === 'mordent' || cmd === 'turn') {
          const artMap = {
            staccato: '!stac', tenuto: '!ten', accent: '!acc', marcato: '!marc',
            portato: '!port', fermata: '!ferm', trill: '!tr', prall: '!mord', mordent: '!mord', turn: '!turn'
          };
          const curBar = bars[bars.length - 1];
          const mark = artMap[cmd];
          let idx = curBar.length - 1;
          while (idx >= 0 && (curBar[idx] === ')' || curBar[idx] === '(' || curBar[idx].startsWith('@'))) idx--;
          if (idx >= 0 && !curBar[idx].includes(mark)) {
            if (curBar[idx].endsWith('~')) curBar[idx] = curBar[idx].slice(0, -1) + mark + '~';
            else curBar[idx] += mark;
          }
        } else if (cmd === 'repeat') {
          const rm2 = /^\s+(percent|volta|unfold|tremolo)\s+(\d+)\s*/.exec(body.slice(i));
          if (rm2) {
            const repKind = rm2[1];
            const repN = Math.max(1, Math.min(8, parseInt(rm2[2], 10)));
            i += rm2[0].length;
            if (body[i] === '{') {
              const end = _lyMatchBrace(body, i);
              if (end > i && repExpansions < 64) {
                const inner = body.slice(i + 1, end);
                let expanded = '';
                if (repKind === 'percent' && !inner.includes('|')) {
                  expanded = inner;
                  for (let c = 1; c < repN; c++) expanded += ' | \\__urtextInternalMrep__ ';
                } else {
                  const copies = (repKind === 'percent' || repKind === 'unfold') ? repN : 1;
                  for (let c = 0; c < copies; c++) expanded += (c > 0 ? ' | ' : '') + inner;
                }
                body = expanded + ' ' + body.slice(end + 1);
                n = body.length;
                i = 0;
                repExpansions++;
                continue;
              }
            }
          }
        } else if (cmd === '__urtextInternalMrep__' && repExpansions > 0) {
          bars[bars.length - 1].push('@mrep');
          bars[bars.length - 1].push('r:1');
        } else if (cmd === 'bar' || cmd === 'mark' || cmd === 'ottava' || cmd === 'tag' || cmd === 'version') {
          const am = /^\s*(?:"[^"]*"|#\S+|\\[a-zA-Z]+)/.exec(body.slice(i));
          if (am) i += am[0].length;
        } else if (cmd === 'ppppp' || cmd === 'pppp' || cmd === 'ppp' || cmd === 'pp' || cmd === 'p' ||
                   cmd === 'mp' || cmd === 'mf' || cmd === 'f' || cmd === 'ff' || cmd === 'fff' ||
                   cmd === 'ffff' || cmd === 'fffff' || cmd === 'sfz' || cmd === 'rfz' || cmd === 'fp' ||
                   cmd === 'sfp' || cmd === 'sf' || cmd === 'fz' || cmd === 'rf' || cmd === 'n') {
          const dynMap = {
            ppppp: 'ppp', pppp: 'ppp', ffff: 'fff', fffff: 'fff',
            sf: 'sfz', fz: 'sfz', rf: 'rfz'
          };
          prependTagToLastEvent('@' + (dynMap[cmd] || cmd));
        } else if (cmd === 'markup' || cmd === 'harp-pedal') {
          // Skip standalone markup blocks / strings so text letters never parse as notes
          while (i < n && /\s/.test(body[i])) i++;
          if (body[i] === '\\') {
            const sub = /^\\([a-zA-Z-]+)/.exec(body.slice(i));
            if (sub) {
              i += sub[0].length;
              while (i < n && /\s/.test(body[i])) i++;
            }
          }
          if (body[i] === '{') {
            const end = _lyMatchBrace(body, i);
            i = end > i ? end + 1 : i + 1;
          } else if (body[i] === '"') {
            i++;
            while (i < n && body[i] !== '"') { if (body[i] === '\\') i++; i++; }
            if (i < n) i++;
          }
        } else if (cmd === 'breve' || cmd === 'longa') {
          const curBar = bars[bars.length - 1];
          let idx = curBar.length - 1;
          while (idx >= 0 && (curBar[idx] === ')' || curBar[idx] === '(' || curBar[idx].startsWith('@'))) idx--;
          if (idx >= 0 && /:(\d+)(\.+)?/.test(curBar[idx])) {
            curBar[idx] = curBar[idx].replace(/:(\d+)/, ':0');
          }
        }
        continue;
      }
      // Chord: <c e g>4
      if (ch === '<' && body[i + 1] !== '<') {
        const close = body.indexOf('>', i + 1);
        if (close !== -1) {
          const inner = body.slice(i + 1, close).trim().split(/\s+/).filter(Boolean);
          const pitches = [];
          for (const pt of inner) {
            const pp = _lyPitchToParts(pt);
            if (!pp) continue;
            const oct = _lyResolveOctave(pp, relState);
            pitches.push(`${pp.letter}${pp.acc}${oct}`);
          }
          i = close + 1;
          const dm = /^(64|32|16|8|4|2|1)(\.{0,2})/.exec(body.slice(i));
          const dur = dm ? dm[1] + dm[2] : prevDur;
          if (dm) { prevDur = dur; i += dm[0].length; }
          const art = consumeLyArticulations();
          if (pitches.length > 0) {
            pushNoteToken(`[${pitches.join(',')}]:${dur}${art}`);
            noteCount += pitches.length;
          }
          continue;
        }
      }
      // Rest: r, R, s
      const rm = /^(r|R|s)(64|32|16|8|4|2|1)?(\.{0,2})(?:\*(\d+))?(?=[\s|~()[\]{}<>\\^_\-]|$)/.exec(body.slice(i));
      if (rm) {
        const dur = rm[2] ? (rm[2] + (rm[3] || '')) : prevDur;
        if (rm[2]) prevDur = dur;
        const mult = (rm[1] === 'R' && rm[4]) ? Math.max(1, Math.min(16, parseInt(rm[4], 10))) : 1;
        for (let mIdx = 0; mIdx < mult; mIdx++) {
          if (rm[1] === 'R' && bars[bars.length - 1].length > 0) bars.push([]);
          pushNoteToken(`r:${dur}`);
          restCount++;
        }
        i += rm[0].length;
        continue;
      }
      // Pitched note
      const nm = /^([a-g](?:isis|eses|is|es|ss|ff|s|f)?[',]*[!?]*)(64|32|16|8|4|2|1)?(\.{0,2})/.exec(body.slice(i));
      if (nm) {
        const pp = _lyPitchToParts(nm[1]);
        if (pp) {
          const oct = _lyResolveOctave(pp, relState);
          const dur = nm[2] ? (nm[2] + (nm[3] || '')) : prevDur;
          if (nm[2]) prevDur = dur;
          i += nm[0].length;
          const art = consumeLyArticulations();
          pushNoteToken(`${pp.letter}${pp.acc}${oct}:${dur}${art}`);
          noteCount++;
          continue;
        }
      }
      i++;
    }

    const cleanBars = bars.filter(b => b.length > 0);
    if (cleanBars.length === 0) cleanBars.push(['r:1']);
    // Balance slur markers across bars so unmatched LilyPond phrasing slurs never fail DSL parse
    const openStack = [];
    for (let bi = 0; bi < cleanBars.length; bi++) {
      for (let ti = 0; ti < cleanBars[bi].length; ti++) {
        if (cleanBars[bi][ti] === '(') openStack.push([bi, ti]);
        else if (cleanBars[bi][ti] === ')') {
          if (openStack.length > 0) openStack.pop();
          else cleanBars[bi][ti] = null;
        }
      }
    }
    for (const [bi, ti] of openStack) cleanBars[bi][ti] = null;
    for (let bi = 0; bi < cleanBars.length; bi++) {
      cleanBars[bi] = cleanBars[bi].filter(t => t !== null);
    }
    const finalBars = cleanBars.filter(b => b.length > 0); if (finalBars.length === 0) finalBars.push(['r:1']); return { clef, key, time, tempo, bars: finalBars, noteCount, restCount, endRelState: relState, endPrevDur: prevDur };
  }

  function _lyExpandVars(clean) {
    const vars = {};
    const vRe = /(?:^|\n)\s*([a-zA-Z][a-zA-Z0-9_]*)\s*=\s*(?:\\(?:chordmode|relative|chords)(?:\s+[a-g][a-z',]*)?\s*)?\{/g;
    let m;
    while ((m = vRe.exec(clean)) !== null) {
      const name = m[1];
      if (['title', 'composer', 'tagline', 'texidoc', 'instrumentName', 'shortInstrumentName'].includes(name)) continue;
      const bStart = clean.indexOf('{', m.index);
      if (bStart === -1) continue;
      const bEnd = _lyMatchBrace(clean, bStart);
      if (bEnd > bStart) {
        vars[name] = clean.slice(bStart + 1, bEnd);
        vRe.lastIndex = bEnd + 1;
      }
    }
    if (Object.keys(vars).length === 0) return clean;
    // Substitute \varname (1 pass) so \new Staff { \music } resolves cleanly
    return clean.replace(/\\([a-zA-Z][a-zA-Z0-9_]*)(?![a-zA-Z0-9_])/g, (full, nm) => {
      return Object.prototype.hasOwnProperty.call(vars, nm) ? `{ ${vars[nm]} }` : full;
    });
  }

  function importLilyPondDetailed(lyText) {
    const raw = String(lyText || '');
    const clean = _lyExpandVars(_lyStripComments(raw));
    const titleM = /title\s*=\s*"([^"]+)"/.exec(clean);
    const compM = /composer\s*=\s*"([^"]+)"/.exec(clean);
    const title = titleM ? titleM[1].trim() : 'Imported LilyPond Score';
    const composer = compM ? compM[1].trim() : '';

    const staffBlocks = _lyExtractStaffBlocks(clean);
    const warnings = [];
    if (/\\include\s+"/.test(clean)) {
      warnings.push('External \\include files are not loaded in standalone import.');
    }
    if (staffBlocks.length === 0) {
      warnings.push('No music block found; emitted fallback rest bar.');
      const dsl = [`title: ${title}`, ...(composer ? [`composer: ${composer}`] : []), 'clef: treble', 'key: C', 'time: 4/4', 'V1:', 'r:1 ||'].join('\n');
      return { dsl, staves: 1, noteCount: 0, measureCount: 1, warnings };
    }

    let parsed = staffBlocks.map(sb => ({ name: sb.name, ..._lyParseBody(sb.body, sb.relRef) }));
    if (parsed.length > 4) {
      warnings.push(`Truncated ${parsed.length} staves to 4 voices (V1..V4).`);
      parsed = parsed.slice(0, 4);
    }
    const first = parsed[0];
    const lines = [
      `title: ${title}`,
      ...(composer ? [`composer: ${composer}`] : []),
      ...(first.tempo ? [`tempo: ${first.tempo}`] : []),
      `time: ${first.time}`,
      `key: ${first.key}`,
    ];
    if (parsed.length > 1) {
      lines.push(`clefs: ${parsed.map(st => st.clef).join(',')}`);
      lines.push(`parts: ${parsed.map(st => st.name).join(',')}`);
    } else {
      lines.push(`clef: ${first.clef}`);
    }

    let totalNotes = 0;
    let totalRests = 0;
    let totalMeasures = 0;
    parsed.forEach((st, idx) => {
      const vid = `V${idx + 1}`;
      totalNotes += st.noteCount;
      totalRests += st.restCount;
      totalMeasures += st.bars.length;
      lines.push(`${vid}:`);
      lines.push(`${st.bars.map(b => b.join(' ')).join(' | ')} ||`);
    });

    return {
      dsl: lines.join('\n'),
      staves: parsed.length,
      noteCount: totalNotes,
      restCount: totalRests,
      eventCount: totalNotes + totalRests,
      measureCount: totalMeasures,
      warnings,
    };
  }

  function importLilyPond(lyText) {
    return importLilyPondDetailed(lyText).dsl;
  }

  const UrtextIO = {
    exportSVG,
    exportMusicXML,
    exportMEI,
    exportMIDI,
    importMusicXML,
    importMEI,
    importMIDI,
    importLilyPond,
    importLilyPondDetailed,
    listDslParts,
    filterDslByPart,
    editNoteTokenInDsl,
    UndoRedoStack
  };

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = UrtextIO;
  }
  global.UrtextIO = UrtextIO;
})(typeof window !== 'undefined' ? window : globalThis);
