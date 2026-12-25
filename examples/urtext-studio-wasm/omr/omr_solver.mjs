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
  const rn = num / g;
  return { num: rn === 0 ? 0 : rn, den: den / g };
}

export function ratAdd(a, b) {
  const g = gcd(a.den, b.den);
  const bd = b.den / g;
  const ad = a.den / g;
  return rat(a.num * bd + b.num * ad, ad * b.den);
}

export function ratSub(a, b) {
  const g = gcd(a.den, b.den);
  const bd = b.den / g;
  const ad = a.den / g;
  return rat(a.num * bd - b.num * ad, ad * b.den);
}

export function ratMul(a, b) {
  const g1 = gcd(a.num, b.den);
  const g2 = gcd(b.num, a.den);
  return rat((a.num / g1) * (b.num / g2), (a.den / g2) * (b.den / g1));
}

// OMR-64M §4: LCM(256, 3, 5, 7) = 26,880 ticks per whole note (u32 accumulator; 1 double-dotted breve = 94,080 overflows u16!)
export const TICKS_PER_WHOLE = 26880;
export const LEGACY_TICKS_PER_WHOLE = 6720;
export const MAX_TICKS_U32 = 0xffffffff;

export function durationToTicks(r, tpq = TICKS_PER_WHOLE) {
  if (!r || !Number.isInteger(r.num) || !Number.isInteger(r.den) || r.den <= 0) return null;
  const g = gcd(r.den, tpq);
  const rem = r.den / g;
  if (r.num % rem !== 0) return null; // non-exact -> caller retains rational fallback
  const ticks = (r.num / rem) * (tpq / g);
  if (ticks < 0 || ticks > MAX_TICKS_U32) return null; // u32 bounds guard
  return ticks;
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
  const pickupSums = Object.create(null); // `${staffIdx}:${voiceIdx}` -> rat

  for (const m of measures) {
    const svKey = `${m.staffIdx || 0}:${m.voiceIdx || 0}`;
    const meterNum = m.meterNum || 4;
    const meterDen = m.meterDen || 4;
    const expected = rat(meterNum, meterDen);
    let actual = rat(0, 1);
    const evs = m.events || [];
    if (evs.length === 1 && evs[0].isRest && (evs[0].baseDur || 4) === 1 && !(evs[0].dots > 0)) {
      actual = expected;
    } else {
      for (const ev of evs) {
        actual = ratAdd(actual, eventDuration(ev));
      }
    }

    if (m.isPickup && ratCmp(actual, rat(0, 1)) > 0 && ratCmp(actual, expected) < 0) {
      pickupSums[svKey] = actual;
      continue;
    }
    if (m.isClosingPartial && Object.prototype.hasOwnProperty.call(pickupSums, svKey)) {
      const combined = ratAdd(pickupSums[svKey], actual);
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
      if (ratCmp(target, rat(0, 1)) > 0 && [1, 2, 4, 8, 16, 32, 64].includes(target.den) && [1, 3, 7, 15].includes(target.num)) {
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
  const crossBarTies = Object.create(null); // `${step}${octave}` -> alt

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
        alt = ev.accidental === "n" ? "" : ev.accidental === "x" ? "##" : ev.accidental;
        active[key] = alt;
        delete crossBarTies[key];
      } else if (Object.prototype.hasOwnProperty.call(crossBarTies, key)) {
        alt = crossBarTies[key];
        delete crossBarTies[key];
      } else if (Object.prototype.hasOwnProperty.call(active, key)) {
        alt = active[key];
      } else {
        alt = keyMap[ev.step] || "";
      }
      const pitch = `${ev.step}${alt}${ev.octave}`;
      resolved.push({ symId: ev.symId, measureIdx: m.measureIdx, pitch });
      if (ev.tieOut) {
        crossBarTies[key] = alt;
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

// OMR-64M §3.5: Deterministic voice-crossing hysteresis penalties (in nats)
export const SWAP_PENALTY_IN_SLUR = 0.35;
export const SWAP_PENALTY_BARLINE = 0.15;
export const SWAP_PENALTY_DEFAULT = 1.25;

export function voiceCrossingPenalty({ crossed, inSlur = false, acrossBarline = false, holdCount = 0 } = {}) {
  if (!crossed) return 0;
  // Hysteresis latch: once crossed and held for >= 2 events inside slur, reduce chatter penalty
  if (inSlur && holdCount >= 2) return 0.10;
  if (acrossBarline) return SWAP_PENALTY_BARLINE;
  if (inSlur) return SWAP_PENALTY_IN_SLUR;
  return SWAP_PENALTY_DEFAULT;
}

// OMR-64M §3.3: Zoom refiner inner-core [centerT - halfCore .. centerT + halfCore] splice & dedup
export function spliceZoomEvents(trunkEvents, zoomEvents, centerT, halfContext = 16, halfCore = 12) {
  const coreLo = centerT - halfCore;
  const coreHi = centerT + halfCore;
  const keptZoom = (zoomEvents || []).filter((ev) => ev.t >= coreLo && ev.t <= coreHi);
  const keptTrunk = (trunkEvents || []).filter((ev) => {
    if (ev.t >= coreLo && ev.t <= coreHi) return false;
    // Boundary dedup guard within +-1 column of inner-core edges
    if (Math.abs(ev.t - coreLo) <= 1 || Math.abs(ev.t - coreHi) <= 1) {
      const dup = keptZoom.some(
        (z) =>
          (z.staffIdx || 0) === (ev.staffIdx || 0) &&
          (z.voiceIdx || 0) === (ev.voiceIdx || 0) &&
          z.pitch === ev.pitch &&
          Math.abs(z.t - ev.t) <= 1
      );
      if (dup) return false;
    }
    return true;
  });
  return [...keptTrunk, ...keptZoom].sort(
    (a, b) =>
      (a.staffIdx || 0) - (b.staffIdx || 0) ||
      (a.measureIdx || 0) - (b.measureIdx || 0) ||
      a.t - b.t ||
      (a.voiceIdx || 0) - (b.voiceIdx || 0) ||
      String(a.pitch || "").localeCompare(String(b.pitch || ""))
  );
}
