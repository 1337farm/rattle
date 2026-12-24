  /* =========================================================================
     SECTION 1: SAFE SVG HELPERS, THEME PALETTES & CIRCLE-OF-FIFTHS THEORY
     ========================================================================= */
  const SVG_NS = 'http://www.w3.org/2000/svg';

  function num(v, fallback = 0) { return Number.isFinite(v) ? v : fallback; }
  function f3(v, fallback = 0) { return num(v, fallback).toFixed(3); }
  function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)); }

  function el(tag, attrs, parent = null) {
    const node = document.createElementNS(SVG_NS, tag);
    if (attrs) {
      for (const k in attrs) {
        const v = attrs[k];
        if (v !== undefined && v !== null) {
          node.setAttribute(k, typeof v === 'number' ? f3(v) : String(v));
        }
      }
    }
    if (parent) parent.appendChild(node);
    return node;
  }

  // 4 Research-Backed Paper Themes (+8% optical stroke compensation on dark themes)
  const PAPER_THEMES = {
    cream: {
      bg: '#faf6ec',
      ink: '#181613',
      staff: '#595247',
      muted: '#554e45',
      accent: '#c88a3b',
      strokeBoost: 1.00,
      staffBoost: 1.00,
      hasGrain: false
    },
    manuscript: {
      bg: '#f2e7cf',
      ink: '#2c2117',
      staff: '#7e6a52',
      muted: '#65533e',
      accent: '#b36b24',
      strokeBoost: 1.02,
      staffBoost: 1.04,
      hasGrain: true
    },
    slate: {
      bg: '#1d1c1a',
      ink: '#c9c0ae',
      staff: '#968d7e',
      muted: '#b0a695',
      accent: '#d0b47c',
      strokeBoost: 0.96,
      staffBoost: 1.24,
      hasGrain: false
    },
    amber: {
      bg: '#1a140f',
      ink: '#cfa770',
      staff: '#9f7e56',
      muted: '#b89567',
      accent: '#f0c674',
      strokeBoost: 0.96,
      staffBoost: 1.24,
      hasGrain: false
    }
  };

  const NOTE_NAMES = ['C', 'C#', 'D', 'Eb', 'E', 'F', 'F#', 'G', 'Ab', 'A', 'Bb', 'B'];
  const LETTER_TO_SEMI = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
  const LETTER_TO_STEP = { C: 0, D: 1, E: 2, F: 3, G: 4, A: 5, B: 6 };
  const STEP_TO_LETTER = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
  const STEP_TO_SEMI = [0, 2, 4, 5, 7, 9, 11];
  const SHARP_ORDER = [3, 0, 4, 1, 5, 2, 6]; // F C G D A E B
  const FLAT_ORDER  = [6, 2, 5, 1, 4, 0, 3]; // B E A D G C F

  const MAJOR_KEYS = [
    { name: 'Cb', label: 'C♭ Major', fifths: -7, isMinor: false, tonicStep: 0, tonicAcc: -1, pc: 11 },
    { name: 'Gb', label: 'G♭ Major', fifths: -6, isMinor: false, tonicStep: 4, tonicAcc: -1, pc: 6 },
    { name: 'Db', label: 'D♭ Major', fifths: -5, isMinor: false, tonicStep: 1, tonicAcc: -1, pc: 1 },
    { name: 'Ab', label: 'A♭ Major', fifths: -4, isMinor: false, tonicStep: 5, tonicAcc: -1, pc: 8 },
    { name: 'Eb', label: 'E♭ Major', fifths: -3, isMinor: false, tonicStep: 2, tonicAcc: -1, pc: 3 },
    { name: 'Bb', label: 'B♭ Major', fifths: -2, isMinor: false, tonicStep: 6, tonicAcc: -1, pc: 10 },
    { name: 'F',  label: 'F Major',  fifths: -1, isMinor: false, tonicStep: 3, tonicAcc: 0,  pc: 5 },
    { name: 'C',  label: 'C Major',  fifths: 0,  isMinor: false, tonicStep: 0, tonicAcc: 0,  pc: 0 },
    { name: 'G',  label: 'G Major',  fifths: 1,  isMinor: false, tonicStep: 4, tonicAcc: 0,  pc: 7 },
    { name: 'D',  label: 'D Major',  fifths: 2,  isMinor: false, tonicStep: 1, tonicAcc: 0,  pc: 2 },
    { name: 'A',  label: 'A Major',  fifths: 3,  isMinor: false, tonicStep: 5, tonicAcc: 0,  pc: 9 },
    { name: 'E',  label: 'E Major',  fifths: 4,  isMinor: false, tonicStep: 2, tonicAcc: 0,  pc: 4 },
    { name: 'B',  label: 'B Major',  fifths: 5,  isMinor: false, tonicStep: 6, tonicAcc: 0,  pc: 11 },
    { name: 'F#', label: 'F♯ Major', fifths: 6,  isMinor: false, tonicStep: 3, tonicAcc: 1,  pc: 6 },
    { name: 'C#', label: 'C♯ Major', fifths: 7,  isMinor: false, tonicStep: 0, tonicAcc: 1,  pc: 1 }
  ];

  const MINOR_KEYS = [
    { name: 'Abm', label: 'A♭ Minor', fifths: -7, isMinor: true, tonicStep: 5, tonicAcc: -1, pc: 8 },
    { name: 'Ebm', label: 'E♭ Minor', fifths: -6, isMinor: true, tonicStep: 2, tonicAcc: -1, pc: 3 },
    { name: 'Bbm', label: 'B♭ Minor', fifths: -5, isMinor: true, tonicStep: 6, tonicAcc: -1, pc: 10 },
    { name: 'Fm',  label: 'F Minor',  fifths: -4, isMinor: true, tonicStep: 3, tonicAcc: 0,  pc: 5 },
    { name: 'Cm',  label: 'C Minor',  fifths: -3, isMinor: true, tonicStep: 0, tonicAcc: 0,  pc: 0 },
    { name: 'Gm',  label: 'G Minor',  fifths: -2, isMinor: true, tonicStep: 4, tonicAcc: 0,  pc: 7 },
    { name: 'Dm',  label: 'D Minor',  fifths: -1, isMinor: true, tonicStep: 1, tonicAcc: 0,  pc: 2 },
    { name: 'Am',  label: 'A Minor',  fifths: 0,  isMinor: true, tonicStep: 5, tonicAcc: 0,  pc: 9 },
    { name: 'Em',  label: 'E Minor',  fifths: 1,  isMinor: true, tonicStep: 2, tonicAcc: 0,  pc: 4 },
    { name: 'Bm',  label: 'B Minor',  fifths: 2,  isMinor: true, tonicStep: 6, tonicAcc: 0,  pc: 11 },
    { name: 'F#m', label: 'F♯ Minor', fifths: 3,  isMinor: true, tonicStep: 3, tonicAcc: 1,  pc: 6 },
    { name: 'C#m', label: 'C♯ Minor', fifths: 4,  isMinor: true, tonicStep: 0, tonicAcc: 1,  pc: 1 },
    { name: 'G#m', label: 'G♯ Minor', fifths: 5,  isMinor: true, tonicStep: 4, tonicAcc: 1,  pc: 8 },
    { name: 'D#m', label: 'D♯ Minor', fifths: 6,  isMinor: true, tonicStep: 1, tonicAcc: 1,  pc: 3 },
    { name: 'A#m', label: 'A♯ Minor', fifths: 7,  isMinor: true, tonicStep: 5, tonicAcc: 1,  pc: 10 }
  ];

  const KEY_SIGS = {};
  for (const k of [...MAJOR_KEYS, ...MINOR_KEYS]) {
    const accCount = Math.abs(k.fifths);
    const type = k.fifths > 0 ? 1 : k.fifths < 0 ? -1 : 0;
    const suffix = accCount > 0 ? ` (${accCount}${type > 0 ? '♯' : '♭'})` : '';
    KEY_SIGS[k.name] = {
      ...k,
      acc: accCount,
      type,
      badge: k.label + suffix,
      steps: type > 0 ? SHARP_ORDER.slice(0, accCount) : type < 0 ? FLAT_ORDER.slice(0, accCount) : []
    };
  }

  function diatonicToNaturalMidi(diatonic) {
    const oct = Math.floor(diatonic / 7);
    const step = ((diatonic % 7) + 7) % 7;
    return (oct + 1) * 12 + STEP_TO_SEMI[step];
  }

  function formatSpelledPitch(diatonic, acc) {
    const oct = Math.floor(diatonic / 7);
    const step = ((diatonic % 7) + 7) % 7;
    const accStr = acc === 2 ? '𝄪' : acc === 1 ? '♯' : acc === -1 ? '♭' : acc === -2 ? '𝄫' : '';
    return STEP_TO_LETTER[step] + accStr + oct;
  }

  function computeTransposition(origKeyName, semitones) {
    const orig = KEY_SIGS[origKeyName] || KEY_SIGS.C;
    if (semitones === 0) return { origKey: orig, targetKey: orig, semitones: 0, dStep: 0 };

    const targetPC = ((orig.pc + semitones) % 12 + 12) % 12;
    const pool = (orig.isMinor ? MINOR_KEYS : MAJOR_KEYS).filter(k => k.pc === targetPC);
    pool.sort((a, b) => {
      const diff = Math.abs(a.fifths) - Math.abs(b.fifths);
      if (diff !== 0) return diff;
      return orig.fifths < 0 ? (a.fifths - b.fifths) : (b.fifths - a.fifths);
    });
    const target = KEY_SIGS[pool[0].name];

    const origTonicDiat = 4 * 7 + orig.tonicStep;
    const origTonicMidi = diatonicToNaturalMidi(origTonicDiat) + orig.tonicAcc;
    const targetTonicMidi = origTonicMidi + semitones;
    const targetNatSemi = STEP_TO_SEMI[target.tonicStep];
    const targetOct = Math.round(((targetTonicMidi - target.tonicAcc) - targetNatSemi) / 12) - 1;
    const targetTonicDiat = targetOct * 7 + target.tonicStep;
    return { origKey: orig, targetKey: target, semitones, dStep: targetTonicDiat - origTonicDiat };
  }

  function midiToFreq(midi) { return 440 * Math.pow(2, (midi - 69) / 12); }
  function midiToName(midi) {
    if (!Number.isFinite(midi)) return '—';
    const m = Math.round(midi);
    return NOTE_NAMES[((m % 12) + 12) % 12] + (Math.floor(m / 12) - 1);
  }
  function diatonicToStaffPos(diatonic, clef) {
    // 0 = bottom line, 4 = middle line, 8 = top line
    const ref = clef === 'bass' ? 18 : clef === 'bass8vb' ? 11 : clef === 'baritone' ? 20 : clef === 'tenor' ? 22 : clef === 'alto' ? 24 : clef === 'mezzo' ? 26 : clef === 'soprano' ? 28 : clef === 'treble8vb' ? 23 : clef === 'treble8va' ? 37 : 30;
    if (clef === 'perc1') return 4;
    return diatonic - ref;
  }

