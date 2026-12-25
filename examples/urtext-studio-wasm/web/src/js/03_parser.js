  /* =========================================================================
     SECTION 3: URTEXT DSL PARSER WITH CIRCLE-OF-FIFTHS TRANSPOSITION
     ========================================================================= */
  const DUR_MAP = {
    '0': 8, '0.': 12,
    '1': 4, '2': 2, '4': 1, '8': 0.5, '16': 0.25, '32': 0.125, '64': 0.0625,
    '1.': 6, '2.': 3, '4.': 1.5, '8.': 0.75, '16.': 0.375, '32.': 0.1875, '64.': 0.09375,
    '1..': 7, '2..': 3.5, '4..': 1.75, '8..': 0.875, '16..': 0.4375,
    '4t': 2 / 3, '8t': 1 / 3, '16t': 1 / 6, '32t': 1 / 12
  };

  function parseNotePitch(str, transInfo) {
    const m = /^([A-Ga-g])(##|x|bb|#|b|n)?(-?\d)$/.exec(str.trim());
    if (!m) return null;
    const letter = m[1].toUpperCase();
    const accStr = m[2] || '';
    const oct = parseInt(m[3], 10);
    const origAcc = (accStr === '##' || accStr === 'x') ? 2
      : accStr === '#' ? 1
      : accStr === 'bb' ? -2
      : accStr === 'b' ? -1
      : 0;
    const origDiatonic = oct * 7 + LETTER_TO_STEP[letter];
    const origMidi = (oct + 1) * 12 + LETTER_TO_SEMI[letter] + origAcc;

    let diatonic = origDiatonic + transInfo.dStep;
    const midi = origMidi + transInfo.semitones;
    let acc = midi - diatonicToNaturalMidi(diatonic);

    if (acc > 2) { diatonic += 1; acc = midi - diatonicToNaturalMidi(diatonic); }
    else if (acc < -2) { diatonic -= 1; acc = midi - diatonicToNaturalMidi(diatonic); }

    return { midi, diatonic, acc, spelledName: formatSpelledPitch(diatonic, acc) };
  }

  function parseScoreDSL(dslText, transpose = 0) {
    const lines = dslText.split(/\r?\n/);
    const meta = {
      title: 'Untitled Score',
      subtitle: '',
      composer: '',
      instrument: 'piano',
      tempo: 84,
      tempoText: 'Moderato',
      timeNum: 4,
      timeDen: 4,
      key: 'C',
      clef: 'treble',
      clefs: null,
      parts: null,
      instruments: null,
      groups: null
    };

    const voiceBuffers = { V1: [], V1b: [], V2: [], V2b: [], V3: [], V4: [] };
    let currentVoice = null;
    const errors = [];

    for (let i = 0; i < lines.length; i++) {
      const raw = lines[i].trim();
      if (!raw || raw.startsWith('#')) continue;

      if (/^V1b\s*:/i.test(raw)) {
        currentVoice = 'V1b';
        const rest = raw.replace(/^V1b\s*:/i, '').trim();
        if (rest) voiceBuffers.V1b.push({ line: i + 1, text: rest });
        continue;
      }
      if (/^V1\s*:/i.test(raw)) {
        currentVoice = 'V1';
        const rest = raw.replace(/^V1\s*:/i, '').trim();
        if (rest) voiceBuffers.V1.push({ line: i + 1, text: rest });
        continue;
      }
      if (/^V2b\s*:/i.test(raw)) {
        currentVoice = 'V2b';
        const rest = raw.replace(/^V2b\s*:/i, '').trim();
        if (rest) voiceBuffers.V2b.push({ line: i + 1, text: rest });
        continue;
      }
      if (/^V2\s*:/i.test(raw)) {
        currentVoice = 'V2';
        const rest = raw.replace(/^V2\s*:/i, '').trim();
        if (rest) voiceBuffers.V2.push({ line: i + 1, text: rest });
        continue;
      }
      if (/^V3\s*:/i.test(raw)) {
        currentVoice = 'V3';
        const rest = raw.replace(/^V3\s*:/i, '').trim();
        if (rest) voiceBuffers.V3.push({ line: i + 1, text: rest });
        continue;
      }
      if (/^V4\s*:/i.test(raw)) {
        currentVoice = 'V4';
        const rest = raw.replace(/^V4\s*:/i, '').trim();
        if (rest) voiceBuffers.V4.push({ line: i + 1, text: rest });
        continue;
      }

      if (!currentVoice && raw.includes(':')) {
        const idx = raw.indexOf(':');
        const k = raw.slice(0, idx).trim().toLowerCase();
        const v = raw.slice(idx + 1).trim();
        if (k === 'title') meta.title = v;
        else if (k === 'subtitle') meta.subtitle = v;
        else if (k === 'composer') meta.composer = v;
        else if (k === 'instrument') meta.instrument = v.toLowerCase();
        else if (k === 'tempo') meta.tempo = clamp(parseInt(v, 10) || 84, 40, 200);
        else if (k === 'tempotext') meta.tempoText = v;
        else if (k === 'time') {
          if (v === 'C') { meta.timeNum = 4; meta.timeDen = 4; meta.timeSymbol = 'common'; }
          else if (v === 'C/') { meta.timeNum = 2; meta.timeDen = 2; meta.timeSymbol = 'cut'; }
          else {
            const tm = /^(\d+)\/(\d+)$/.exec(v);
            if (tm) { meta.timeNum = parseInt(tm[1], 10); meta.timeDen = parseInt(tm[2], 10); }
            else errors.push(`Line ${i + 1}: Invalid time signature "${v}"`);
          }
        }
        else if (k === 'key') meta.key = KEY_SIGS[v] ? v : 'C';
        else if (k === 'clef') meta.clef = v.toLowerCase();
        else if (k === 'clefs') meta.clefs = v.split(',').map(s => s.trim().toLowerCase()).filter(Boolean);
        else if (k === 'parts') meta.parts = v.split(',').map(s => s.trim()).filter(Boolean);
        else if (k === 'instruments') meta.instruments = v.split(',').map(s => s.trim().toLowerCase()).filter(Boolean);
        else if (k === 'groups') {
          meta.groups = v.split(',').map(g => {
            const gm = /^(\d+)-(\d+):(brace|bracket|sub)$/i.exec(g.trim());
            return gm ? { start: parseInt(gm[1], 10), end: parseInt(gm[2], 10), kind: gm[3].toLowerCase() } : null;
          }).filter(Boolean);
        }
        continue;
      }

      if (currentVoice) voiceBuffers[currentVoice].push({ line: i + 1, text: raw });
    }

    const transInfo = computeTransposition(meta.key, transpose);
    meta.origKey = meta.key;
    meta.key = transInfo.targetKey.name;
    meta.keySpec = transInfo.targetKey;
    meta.transpose = transpose;

    const CHORD_PC = { C:0, D:2, E:4, F:5, G:7, A:9, B:11 };
    const SHARP_NAMES = ['C','C#','D','D#','E','F','F#','G','G#','A','A#','B'];
    const FLAT_NAMES  = ['C','Db','D','Eb','E','F','Gb','G','Ab','A','Bb','B'];
    function transposeChordRoot(rootStr, semi, preferFlat) {
      const m = /^([A-G])([#b]?)$/.exec(rootStr);
      if (!m) return rootStr;
      let pc = CHORD_PC[m[1]] + (m[2] === '#' ? 1 : m[2] === 'b' ? -1 : 0);
      pc = ((pc + semi) % 12 + 12) % 12;
      return (preferFlat ? FLAT_NAMES : SHARP_NAMES)[pc];
    }
    function transposeChordSymbol(sym, ti) {
      if (!ti || !ti.semitones) return sym;
      const preferFlat = ti.targetKey && ti.targetKey.type < 0;
      const parts = sym.split('/');
      const m = /^([A-G][#b]?)(.*)$/.exec(parts[0]);
      if (!m) return sym;
      const main = transposeChordRoot(m[1], ti.semitones, preferFlat) + m[2];
      if (parts.length > 1) {
        return main + '/' + transposeChordRoot(parts[1], ti.semitones, preferFlat);
      }
      return main;
    }

    function parseVoiceStream(chunks, voiceIdx) {
      const measures = [];
      const measureMeta = [];
      let currentMeasure = [];
      let pendingDynamic = null;
      let pendingHairpin = null;
      let pendingClefChange = null;
      let pendingTsChange = null;
      let pendingKeyChange = null;
      let pendingMmr = 0;
      let pendingMrep = false;
      let pendingDashBar = false;
      let pendingFiguredBass = null;
      let pendingChordSym = null;
      let pendingQuarterTone = null;
      let pendingCue = false;
      let pendingCueLabel = null;
      let pendingBarre = null;
      let pendingPedLine = null;
      let pendingFeather = null;
      let pendingXStaff = null;
      let pendingTrillSpan = null;
      let pendingTextSpan = null;
      let activeArbTuplet = null;
      let arbTupletSeq = 1;
      let pendingSticking = null;
      let pendingChordGrid = null;
      let pendingHarp = null;
      let pendingGraces = [];
      let pendingReh = null;
      let pendingPed = null;
      let pendingOttava = null;
      let pendingNav = null;
      let pendingBreak = null;
      let pendingCaut = false;
      let pendingLyric = null;
      let pendingLyric2 = null;
      let pendingLyric3 = null;
      let pendingMallet = null;
      let pendingPercChange = null;
      let pendingAleaBox = null;
      let activeNestedTuplet = null;
      let nestedTupletSeq = 1;
      let pendingHarpEnh = null;
      let pendingDivisi = null;
      let pendingTransPart = null;
      let pendingTimeBracket = null;
      let pendingPageTurn = false;
      let voiceNoteIdx = 0;
      let pendingExpr = null;
      let pendingHairpinEnd = false;
      let pendingOrnaments = [];
      const slurStack = [];
      let nextSlurId = voiceIdx * 10000 + 1;
      const slurs = [];
      let noteIdCounter = voiceIdx * 10000;
      let globalBeat = 0;
      const ensureMeta = (idx) => {
        while (measureMeta.length <= idx) measureMeta.push({ startRepeat: false, endRepeat: false, doubleBar: false, volta: null });
        return measureMeta[idx];
      };

      for (const chunk of chunks) {
        const tokens = chunk.text
          .replace(/:?\|+(:)?/g, ' $& ')
          .replace(/\(/g, ' ( ')
          .replace(/\)/g, ' ) ')
          .split(/\s+/)
          .filter(Boolean);

        for (const tok of tokens) {
          if (tok === '|' || tok === '|:' || tok === ':|' || tok === ':|:' || tok === '||') {
            if (tok === '|:') {
              if (currentMeasure.length > 0) {
                measures.push(currentMeasure);
                currentMeasure = [];
                globalBeat = Math.round(globalBeat * 1200) / 1200;
              }
              ensureMeta(measures.length).startRepeat = true;
            } else {
              if (currentMeasure.length > 0) {
                const mMeta = ensureMeta(measures.length);
                if (tok === ':|' || tok === ':|:') mMeta.endRepeat = true;
                if (tok === '||') mMeta.doubleBar = true;
                measures.push(currentMeasure);
                currentMeasure = [];
                globalBeat = Math.round(globalBeat * 1200) / 1200;
                if (tok === ':|:') ensureMeta(measures.length).startRepeat = true;
              }
            }
            continue;
          }
          if (/^\[[1-4](?:,[1-4])*\.?$/.test(tok)) {
            const vTxt = tok.slice(1).endsWith('.') ? tok.slice(1) : (tok.slice(1) + '.');
            ensureMeta(measures.length).volta = vTxt;
            continue;
          }
          if (tok === '(') {
            slurStack.push({ id: nextSlurId++, noteIds: [], depth: slurStack.length });
            continue;
          }
          if (tok === ')') {
            if (slurStack.length > 0) {
              const closed = slurStack.pop();
              if (closed.noteIds.length >= 2) {
                slurs.push({
                  id: closed.id,
                  startId: closed.noteIds[0],
                  endId: closed.noteIds[closed.noteIds.length - 1],
                  noteIds: closed.noteIds.slice(),
                  depth: closed.depth,
                  voiceIdx
                });
              }
            }
            continue;
          }
          if (tok.startsWith('@')) {
            const tag = tok.slice(1).toLowerCase();
            if (tag.startsWith('clef:')) {
              const cName = tag.slice(5);
              if (['treble','bass','tenor','alto','soprano','mezzo','baritone','treble8va','treble8vb','bass8vb','perc','perc1'].includes(cName)) pendingClefChange = cName;
            } else if (tag.startsWith('volta:')) {
              ensureMeta(measures.length).volta = tok.slice(7).replace(/_/g, ' ').trim();
            } else if (tag === 'tup:end') {
              activeArbTuplet = null;
            } else if (tag.startsWith('tup:')) {
              const tm = /^(\d+):(\d+)$/.exec(tag.slice(4));
              if (tm) activeArbTuplet = { num: parseInt(tm[1], 10), den: parseInt(tm[2], 10), id: arbTupletSeq++ };
            } else if (tag.startsWith('stk:')) {
              pendingSticking = tok.slice(5).trim();
            } else if (tag.startsWith('grid:')) {
              pendingChordGrid = tok.slice(6).trim();
            } else if (tag.startsWith('harp:')) {
              pendingHarp = tok.slice(6).trim();
            } else if (tag === 'uc') {
              pendingPed = 'una corda';
            } else if (tag === 'tc') {
              pendingPed = 'tre corde';
            } else if (tag === 'sost') {
              pendingPed = 'Sost. Ped.';
            } else if (tag.startsWith('reh:')) {
              pendingReh = tok.slice(5).toUpperCase();
            } else if (tag === 'ped') {
              pendingPed = tag;
            } else if (tag === 'ped*') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].pedalRelease = true;
              else pendingPed = tag;
            } else if (tag === '8va' || tag === '8vb' || tag === '15ma' || tag === '15mb') {
              pendingOttava = tag;
            } else if (tag === 'mrep') {
              pendingMrep = 1;
            } else if (tag === 'mrep2') {
              pendingMrep = 2;
            } else if (tag === '8end') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].ottavaEnd = true;
              else pendingOttava = tag;
            } else if (tag === 'segno' || tag === 'coda') {
              pendingNav = tag;
            } else if (tag === 'dc' || tag === 'ds' || tag === 'fine') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].navEndMark = tag;
              else pendingNav = tag;
            } else if (tag === 'breath' || tag === 'caesura') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].breakAfter = tag;
              else pendingBreak = tag;
            } else if (tag === 'gliss' || tag === 'wgliss') {
              if (currentMeasure.length > 0) {
                currentMeasure[currentMeasure.length - 1].glissOut = true;
                if (tag === 'wgliss') currentMeasure[currentMeasure.length - 1].glissWavy = true;
              }
            } else if (tag.startsWith('ts:')) {
              const tsRaw = tok.slice(4).trim();
              if (/^(\d+\/\d+|C\/?)$/i.test(tsRaw)) pendingTsChange = tsRaw;
            } else if (tag.startsWith('key:')) {
              const kRaw = tok.slice(5).trim();
              if (KEY_SIGS[kRaw]) pendingKeyChange = kRaw;
            } else if (tag.startsWith('mmr:')) {
              const n = parseInt(tok.slice(5).trim(), 10);
              if (Number.isFinite(n) && n >= 2 && n <= 99) pendingMmr = n;
            } else if (tag === 'bar:dash') {
              pendingDashBar = true;
            } else if (tag.startsWith('fb:')) {
              pendingFiguredBass = tok.slice(4).trim();
            } else if (tag.startsWith('ch:')) {
              pendingChordSym = transposeChordSymbol(tok.slice(4).trim(), transInfo);
            } else if (tag === 'qt:sharp' || tag === 'qt:flat') {
              pendingQuarterTone = tag.slice(3);
            } else if (tag === 'cue') {
              pendingCue = true;
            } else if (tag.startsWith('cue:')) {
              pendingCue = true;
              pendingCueLabel = tok.slice(5).trim();
            } else if (tag === 'barre:end') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].barreEnd = true;
              else pendingBarre = 'end';
            } else if (tag.startsWith('barre:')) {
              pendingBarre = tok.slice(7).trim();
            } else if (tag === 'pedline') {
              pendingPedLine = 'start';
            } else if (tag === 'pedline*') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].pedLineEnd = true;
              else pendingPedLine = 'end';
            } else if (tag === 'pedchg') {
              pendingPedLine = 'change';
            } else if (tag === 'fbeam:accel' || tag === 'fbeam:rit') {
              pendingFeather = tag.slice(6);
            } else if (tag === 'xstaff:down' || tag === 'xstaff:up') {
              pendingXStaff = tag.slice(7);
            } else if (tag === 'trill') {
              pendingTrillSpan = 'start';
            } else if (tag === 'trill*') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].trillSpanEnd = true;
              else pendingTrillSpan = 'end';
            } else if (tag === 'cresc' || tag === 'dim') {
              pendingTextSpan = tag + '.';
            } else if (tag === 'endspan') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].textSpanEnd = true;
              else pendingTextSpan = 'end';
            } else if (tag === 'caut') {
              pendingCaut = true;
            } else if (tag.startsWith('lyr:')) {
              pendingLyric = tok.slice(5).replace(/_/g, ' ');
            } else if (tag.startsWith('lyr2:')) {
              pendingLyric2 = tok.slice(6).replace(/_/g, ' ');
            } else if (tag.startsWith('lyr3:')) {
              pendingLyric3 = tok.slice(6).replace(/_/g, ' ');
            } else if (tag.startsWith('mallet:')) {
              pendingMallet = tok.slice(8).trim().toLowerCase();
            } else if (tag.startsWith('change:')) {
              pendingPercChange = tok.slice(8).replace(/_/g, ' ').trim();
            } else if (tag === 'box' || tag.startsWith('box:')) {
              pendingAleaBox = tag === 'box' ? 'start' : ('start:' + tok.slice(5).replace(/_/g, ' '));
            } else if (tag === 'boxend') {
              pendingAleaBox = 'end';
            } else if (tag.startsWith('ntup:')) {
              const nv = tok.slice(6).trim();
              if (nv === 'end') {
                activeNestedTuplet = null;
              } else {
                const nm = /^(\d+):(\d+)$/.exec(nv);
                if (nm) activeNestedTuplet = { num: parseInt(nm[1], 10), den: parseInt(nm[2], 10), id: nestedTupletSeq++ };
              }
            } else if (tag.startsWith('henh:')) {
              pendingHarpEnh = tok.slice(6).replace(/_/g, ' ').trim();
            } else if (tag === 'div' || tag === 'unis') {
              pendingDivisi = tag === 'div' ? 'div.' : 'unis.';
            } else if (tag.startsWith('trans:')) {
              pendingTransPart = tok.slice(7).trim();
            } else if (tag.startsWith('tbr:')) {
              const tv = tok.slice(5).trim();
              pendingTimeBracket = tv === 'end' ? 'end' : ('start:' + tv);
            } else if (tag === 'vturn') {
              pendingPageTurn = true;
            } else if (tag === 'rit' || tag === 'accel' || tag === 'espress' || tag === 'rall') {
              pendingExpr = tag === 'espress' ? 'espress.' : (tag + '.');
            } else if (tag === '<' || tag === '>') pendingHairpin = tag;
            else if (tag === '!') {
              if (currentMeasure.length > 0) currentMeasure[currentMeasure.length - 1].hairpinEnd = true;
              else pendingHairpinEnd = true;
            } else if (tag === 'tr' || tag === 'mord' || tag === 'turn' || tag === 'ferm') {
              pendingOrnaments.push(tag);
            } else pendingDynamic = tag;
            continue;
          }
          const graceMatch = /^g([A-Ga-g](?:##|bb|[#bnx])?-?\d):(\d+)$/.exec(tok);
          if (graceMatch) {
            const gp = parseNotePitch(graceMatch[1], transInfo);
            if (gp) pendingGraces.push({ pitch: gp, baseDur: parseInt(graceMatch[2], 10) });
            else errors.push(`Line ${chunk.line}: Invalid grace pitch "${graceMatch[1]}"`);
            continue;
          }

          const _ART_ALIAS = { accent: 'acc', stacc: 'stac', trill: 'tr' };
          const standaloneArtMatch = /^!(stac|stacc|port|acc|accent|ten|marc|ferm|arp|tr|trill|mord|turn|trem1|trem2|trem3|harm|up|down|open|plus|xhead|brk|tri|rslash|lv|rtie|diamond|sq|arpUp|arpDown|snap|sferm|lferm)$/.exec(tok);
          if (standaloneArtMatch) {
            const artNorm = _ART_ALIAS[standaloneArtMatch[1]] || standaloneArtMatch[1];
            const lastEv = currentMeasure[currentMeasure.length - 1];
            if (lastEv) {
              if (!Array.isArray(lastEv.articulations)) lastEv.articulations = [];
              if (!lastEv.articulations.includes(artNorm)) lastEv.articulations.push(artNorm);
              lastEv.articulation = lastEv.articulations[0];
            }
            continue;
          }

          const evMatch = /^(\[[^\]]+\]|[rs]|[A-Ga-g](?:##|bb|[#bnx])?-?\d):(\d+(?:\.\.|\.|t)?)((?:!(?:stac|stacc|port|acc|accent|ten|marc|ferm|arp|tr|trill|mord|turn|trem1|trem2|trem3|harm|up|down|open|plus|xhead|brk|tri|rslash|lv|rtie|diamond|sq|arpUp|arpDown|snap|sferm|lferm))+)?(?:\^([1-5]))?(~)?$/.exec(tok);
          if (!evMatch) {
            errors.push(`Line ${chunk.line}: Unrecognized token "${tok}"`);
            continue;
          }

          const pitchPart = evMatch[1];
          const durKey = evMatch[2];
          const articulations = evMatch[3]
            ? evMatch[3].slice(1).split('!').map(a => _ART_ALIAS[a] || a)
            : [];
          const articulation = articulations[0] || null;
          let beats = DUR_MAP[durKey];
          if (!beats) {
            errors.push(`Line ${chunk.line}: Unsupported duration "${durKey}"`);
            continue;
          }
          if (activeArbTuplet) {
            beats = beats * (activeArbTuplet.den / activeArbTuplet.num);
          }

          const isSpacer = pitchPart.toLowerCase() === 's';
          const isRest = pitchPart.toLowerCase() === 'r' || isSpacer;
          const pitches = [];
          if (!isRest) {
            const rawPitches = pitchPart.startsWith('[') ? pitchPart.slice(1, -1).split(',') : [pitchPart];
            for (const rp of rawPitches) {
              const p = parseNotePitch(rp, transInfo);
              if (!p) errors.push(`Line ${chunk.line}: Invalid pitch "${rp}"`);
              else pitches.push(p);
            }
            pitches.sort((a, b) => a.midi - b.midi);
          }

          const id = `n_${++noteIdCounter}`;
          const ev = {
            id, voiceIdx, voiceNoteIdx: voiceNoteIdx++, isRest, isSpacer, pitches, durKey,
            baseDur: parseInt(durKey, 10),
            dotted: durKey.endsWith('.'),
            doubleDotted: durKey.endsWith('..'),
            dotCount: durKey.endsWith('..') ? 2 : (durKey.endsWith('.') ? 1 : 0),
            tuplet: durKey.endsWith('t') ? 3 : 0,
            arbTuplet: activeArbTuplet ? { ...activeArbTuplet } : null,
            sticking: pendingSticking,
            chordGrid: pendingChordGrid,
            harpDiagram: pendingHarp,
            beats, beat: globalBeat,
            dynamic: pendingDynamic,
            hairpin: pendingHairpin,
            articulation, articulations,
            fingering: evMatch[4] || null,
            tieOut: Boolean(evMatch[5]),
            clefChange: pendingClefChange,
            tsChange: pendingTsChange,
            keyChange: pendingKeyChange,
            mmrCount: pendingMmr,
            mrep: pendingMrep,
            dashBarBefore: pendingDashBar,
            figuredBass: pendingFiguredBass,
            chordSym: pendingChordSym,
            quarterTone: pendingQuarterTone,
            isCue: pendingCue,
            cueLabel: pendingCueLabel,
            barre: pendingBarre,
            pedLine: pendingPedLine,
            featherBeam: pendingFeather,
            xstaff: pendingXStaff,
            trillSpan: pendingTrillSpan,
            textSpan: pendingTextSpan,
            rehearsal: pendingReh,
            pedal: pendingPed,
            ottava: pendingOttava,
            navMark: pendingNav,
            breakAfter: pendingBreak,
            cautionary: pendingCaut,
            lyric: pendingLyric,
            lyric2: pendingLyric2,
            lyric3: pendingLyric3,
            mallet: pendingMallet,
            percChange: pendingPercChange,
            aleaBox: pendingAleaBox,
            nestedTuplet: activeNestedTuplet ? { ...activeNestedTuplet } : null,
            harpEnh: pendingHarpEnh,
            divisi: pendingDivisi,
            transPart: pendingTransPart,
            timeBracket: pendingTimeBracket,
            pageTurn: pendingPageTurn,
            exprText: pendingExpr,
            glissOut: false,
            graces: !isRest && pendingGraces.length ? pendingGraces.slice() : null,
            hairpinEnd: Boolean(pendingHairpinEnd),
            slurId: (!isRest && slurStack.length > 0) ? slurStack[slurStack.length - 1].id : null,
            slurIds: (!isRest && slurStack.length > 0) ? slurStack.map(s => s.id) : []
          };

          if (!isRest && pendingOrnaments.length > 0) {
            if (!Array.isArray(ev.articulations)) ev.articulations = [];
            for (const orn of pendingOrnaments) {
              if (!ev.articulations.includes(orn)) ev.articulations.push(orn);
            }
            ev.articulation = ev.articulations[0];
          }
          if (!isRest && slurStack.length > 0) {
            for (const s of slurStack) s.noteIds.push(id);
          }
          pendingDynamic = null;
          pendingHairpin = null;
          pendingHairpinEnd = false;
          pendingOrnaments = [];
          pendingClefChange = null;
          pendingTsChange = null;
          pendingKeyChange = null;
          pendingMmr = 0;
          pendingMrep = false;
          pendingDashBar = false;
          pendingFiguredBass = null;
          pendingChordSym = null;
          pendingQuarterTone = null;
          pendingCue = false;
          pendingCueLabel = null;
          pendingBarre = null;
          pendingPedLine = null;
          pendingFeather = null;
          pendingXStaff = null;
          pendingTrillSpan = null;
          pendingTextSpan = null;
          pendingSticking = null;
          pendingChordGrid = null;
          pendingHarp = null;
          pendingReh = null;
          pendingPed = null;
          pendingOttava = null;
          pendingNav = null;
          pendingBreak = null;
          pendingCaut = false;
          pendingLyric = null;
          pendingLyric2 = null;
          pendingLyric3 = null;
          pendingMallet = null;
          pendingPercChange = null;
          pendingAleaBox = null;
          pendingHarpEnh = null;
          pendingDivisi = null;
          pendingTransPart = null;
          pendingTimeBracket = null;
          pendingPageTurn = false;
          pendingExpr = null;
          if (!isRest) pendingGraces = [];

          currentMeasure.push(ev);
          globalBeat += beats;
        }
      }
      if (currentMeasure.length > 0) measures.push(currentMeasure);
      return { measures, measureMeta, slurs, totalBeats: globalBeat };
    }

    const v1 = parseVoiceStream(voiceBuffers.V1, 0);
    const v1b = voiceBuffers.V1b.length > 0 ? parseVoiceStream(voiceBuffers.V1b, 2) : null;
    const v2 = voiceBuffers.V2.length > 0 ? parseVoiceStream(voiceBuffers.V2, 1) : null;
    const v2b = voiceBuffers.V2b.length > 0 ? parseVoiceStream(voiceBuffers.V2b, 5) : null;
    const v3 = voiceBuffers.V3.length > 0 ? parseVoiceStream(voiceBuffers.V3, 3) : null;
    const v4 = voiceBuffers.V4.length > 0 ? parseVoiceStream(voiceBuffers.V4, 4) : null;
    const measureCount = Math.max(
      v1.measures.length,
      v1b ? v1b.measures.length : 0,
      v2 ? v2.measures.length : 0,
      v2b ? v2b.measures.length : 0,
      v3 ? v3.measures.length : 0,
      v4 ? v4.measures.length : 0
    );

    const measureMeta = [];
    for (let i = 0; i < measureCount; i++) {
      const a = (v1.measureMeta && v1.measureMeta[i]) || {};
      const b = (v2 && v2.measureMeta && v2.measureMeta[i]) || {};
      const c = (v3 && v3.measureMeta && v3.measureMeta[i]) || {};
      const d = (v4 && v4.measureMeta && v4.measureMeta[i]) || {};
      measureMeta.push({
        startRepeat: Boolean(a.startRepeat || b.startRepeat || c.startRepeat || d.startRepeat),
        endRepeat: Boolean(a.endRepeat || b.endRepeat || c.endRepeat || d.endRepeat),
        doubleBar: Boolean(a.doubleBar || b.doubleBar || c.doubleBar || d.doubleBar),
        volta: a.volta || b.volta || c.volta || d.volta || null
      });
    }
    return {
      meta, v1, v1b, v2, v2b, v3, v4, measureMeta, measureCount,
      totalBeats: Math.max(
        v1.totalBeats,
        v1b ? v1b.totalBeats : 0,
        v2 ? v2.totalBeats : 0,
        v3 ? v3.totalBeats : 0,
        v4 ? v4.totalBeats : 0
      ),
      errors
    };
  }

