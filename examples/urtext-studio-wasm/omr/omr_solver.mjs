// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// OMR v19: Deterministic exact-rational rhythmic & key/accidental constraint solver.
// Zero floating-point beat arithmetic, zero DOM, zero Math.random, zero requestAnimationFrame.

export function gcd(a, b) {
  let x = Math.abs(Math.trunc(a));
  let y = Math.abs(Math.trunc(b));
  while (y !== 0) {
    const t = x % y;
    x = y;
    y = t;
  }
  return x === 0 ? 1 : x;
}

export function rat(num, den = 1) {
  if (!Number.isInteger(num) || !Number.isInteger(den) || den === 0) {
    throw new Error(`Invalid rational: ${num}/${den}`);
  }
  if (den < 0) {
    num = -num;
    den = -den;
  }
  const g = gcd(num, den);
  return { num: num / g, den: den / g };
}

export function ratAdd(a, b) {
  return rat(a.num * b.den + b.num * a.den, a.den * b.den);
}

export function ratSub(a, b) {
  return rat(a.num * b.den - b.num * a.den, a.den * b.den);
}

export function ratMul(a, b) {
  return rat(a.num * b.num, a.den * b.den);
}

export function ratCmp(a, b) {
  const lhs = a.num * b.den;
  const rhs = b.num * a.den;
  return lhs < rhs ? -1 : lhs > rhs ? 1 : 0;
}

export function ratStr(r) {
  return `${r.num}/${r.den}`;
}

/**
 * Compute exact rational duration of a note event.
 * Supports baseDur (1,2,4,8,16,32), dotCount (0,1,2), and optional tuplet ratio {num, den}.
 */
export function eventDuration(ev) {
  const baseDen = ev.baseDur || 4;
  let d = rat(1, baseDen);
  const dots = ev.dots || 0;
  if (dots === 1) {
    d = ratMul(d, rat(3, 2));
  } else if (dots === 2) {
    d = ratMul(d, rat(7, 4));
  } else if (dots >= 3) {
    let add = d;
    for (let i = 0; i < dots; i++) {
      add = ratMul(add, rat(1, 2));
      d = ratAdd(d, add);
    }
  }
  if (Array.isArray(ev.tuplets)) {
    for (const tup of ev.tuplets) {
      d = ratMul(d, rat(tup.normal, tup.actual));
    }
  } else if (ev.tuplet) {
    d = ratMul(d, rat(ev.tuplet.normal, ev.tuplet.actual));
  }
  return d;
}

/**
 * Check per-measure/per-voice exact rational beat sums, handling pickup bars,
 * closing partial measures, tuplets, and mid-score meter changes.
 * Returns deterministically sorted violation records with minimal-edit proposals.
 */
export function checkRhythmicMeasures(measures) {
  const violations = [];
  let pickupSum = null;

  for (const m of measures) {
    const meterNum = m.meterNum || 4;
    const meterDen = m.meterDen || 4;
    const expected = rat(meterNum, meterDen);
    let actual = rat(0, 1);
    if ((m.events || []).length === 1 && m.events[0].isRest && (m.events[0].baseDur || 4) === 1) {
      actual = expected;
    } else {
      for (const ev of m.events || []) {
        actual = ratAdd(actual, eventDuration(ev));
      }
    }

    if (m.measureIdx === 0 && m.isPickup && ratCmp(actual, rat(0, 1)) > 0 && ratCmp(actual, expected) < 0) {
      pickupSum = actual;
      continue;
    }
    if (m.isClosingPartial && pickupSum !== null) {
      const combined = ratAdd(pickupSum, actual);
      if (ratCmp(combined, expected) === 0) {
        continue;
      }
    }

    const delta = ratSub(actual, expected);
    if (delta.num === 0) {
      continue;
    }

    const proposals = [];
    // Cost 1: single-symbol duration edit that closes exact delta
    for (const ev of m.events || []) {
      const evDur = eventDuration(ev);
      const target = ratSub(evDur, delta);
      if (ratCmp(target, rat(0, 1)) > 0 && [1, 2, 4, 8, 16, 32].includes(target.den) && target.num <= 3) {
        proposals.push({
          cost: 1,
          op: "SET_DURATION",
          symId: ev.symId,
          from: ratStr(evDur),
          to: ratStr(target),
          rationale: `Single-symbol edit closes ${ratStr(delta)} residual`,
        });
      }
    }
    // Cost 2: insert trailing rest when measure is short
    if (delta.num < 0) {
      const deficit = rat(-delta.num, delta.den);
      proposals.push({
        cost: 2,
        op: "INSERT_REST",
        symId: -1,
        atBeat: ratStr(actual),
        duration: ratStr(deficit),
        rationale: "Trailing rest preserves recognized noteheads",
      });
    }

    proposals.sort((a, b) =>
      a.cost - b.cost ||
      (a.symId || 0) - (b.symId || 0) ||
      a.op.localeCompare(b.op)
    );

    violations.push({
      id: `m${m.measureIdx}-v${m.voiceIdx || 0}-beat-sum`,
      measureIdx: m.measureIdx,
      voiceIdx: m.voiceIdx || 0,
      rule: "BEAT_SUM_MISMATCH",
      severity: "ERROR",
      actual: ratStr(actual),
      expected: ratStr(expected),
      delta: ratStr(delta),
      proposals,
    });
  }

  violations.sort((a, b) => a.measureIdx - b.measureIdx || a.voiceIdx - b.voiceIdx);
  return violations;
}

const KEY_SHARP_ORDER = ["F", "C", "G", "D", "A", "E", "B"];
const KEY_FLAT_ORDER = ["B", "E", "A", "D", "G", "C", "F"];

export function keySignatureAlterations(keyFifths) {
  const map = Object.create(null);
  if (keyFifths > 0) {
    for (let i = 0; i < Math.min(7, keyFifths); i++) map[KEY_SHARP_ORDER[i]] = "#";
  } else if (keyFifths < 0) {
    for (let i = 0; i < Math.min(7, -keyFifths); i++) map[KEY_FLAT_ORDER[i]] = "b";
  }
  return map;
}

/**
 * Resolve chronological key + octave-scoped in-measure accidental carry-over.
 * Tied notes across a barline carry the altered pitch ONLY to the tied continuation.
 */
export function resolveAccidentalState(measures, keyFifths = 0) {
  const keyMap = keySignatureAlterations(keyFifths);
  const resolved = [];
  let crossBarTie = null; // { step, octave, alt }

  for (const m of measures) {
    const active = Object.create(null); // `${step}${octave}` -> alt
    for (const ev of m.events || []) {
      if (ev.isRest) {
        resolved.push({ symId: ev.symId, measureIdx: m.measureIdx, pitch: "r" });
        continue;
      }
      const key = `${ev.step}${ev.octave}`;
      let alt;
      if (ev.accidental !== undefined && ev.accidental !== null) {
        alt = ev.accidental === "n" ? "" : ev.accidental;
        active[key] = alt;
        crossBarTie = null;
      } else if (crossBarTie && crossBarTie.step === ev.step && crossBarTie.octave === ev.octave) {
        alt = crossBarTie.alt;
        crossBarTie = null;
      } else if (Object.prototype.hasOwnProperty.call(active, key)) {
        alt = active[key];
      } else {
        alt = keyMap[ev.step] || "";
      }
      const pitch = `${ev.step}${alt}${ev.octave}`;
      resolved.push({ symId: ev.symId, measureIdx: m.measureIdx, pitch });
      if (ev.tieOut) {
        crossBarTie = { step: ev.step, octave: ev.octave, alt };
      }
    }
  }
  return resolved;
}

export function canonicalJson(value) {
  return JSON.stringify(value, (_k, v) => {
    if (v && typeof v === "object" && !Array.isArray(v)) {
      const sorted = {};
      for (const k of Object.keys(v).sort()) sorted[k] = v[k];
      return sorted;
    }
    return v;
  });
}
