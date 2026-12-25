#!/usr/bin/env node
/**
 * Adversarial & metamorphic anti-cheat test suite for `omr/omr_solver.mjs`.
 *
 * Covers:
 * 1. Exact rational field invariants (coprimality, sign normalization, commutativity,
 *    associativity, additive/multiplicative inverse) across 200 seeded pairs.
 * 2. Proposal self-verification anti-cheat: across 150 randomized broken measures,
 *    EVERY emitted SET_DURATION or INSERT_REST proposal is actually applied and
 *    re-checked to prove it genuinely closes the measure to 0 violations.
 * 3. durationToTicks exactness vs 26,880 (and rejection of 9:8, 128.., negative, u32 overflow).
 * 4. Cross-barline tie & octave-scoped accidental isolation (no octave bleed, no post-tie leak).
 * 5. Voice-crossing hysteresis strict penalty ordering & spliceZoomEvents halo immunity + idempotency.
 * 6. canonicalJson permutation invariance across 100 randomly key-shuffled objects.
 * 7. Zero-rAF, zero-DOM, zero-Math.random static check on omr_solver.mjs.
 */

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  gcd,
  rat,
  ratAdd,
  ratSub,
  ratMul,
  ratCmp,
  ratStr,
  TICKS_PER_WHOLE,
  LEGACY_TICKS_PER_WHOLE,
  durationToTicks,
  eventDuration,
  checkRhythmicMeasures,
  resolveAccidentalState,
  canonicalJson,
  SWAP_PENALTY_IN_SLUR,
  SWAP_PENALTY_BARLINE,
  SWAP_PENALTY_DEFAULT,
  voiceCrossingPenalty,
  spliceZoomEvents,
} from "./omr_solver.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
let passed = 0;

function lcg(seed) {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s;
  };
}

function test(name, fn) {
  fn();
  passed++;
  console.log(`  [PASS] ${name}`);
}

// 1. Exact rational field invariants
test("rational_algebra_invariants_200_seeded_pairs", () => {
  const rand = lcg(20261225);
  assert.throws(() => rat(1, 0));
  assert.throws(() => rat(1.5, 2));

  for (let i = 0; i < 200; i++) {
    const a = rat(((rand() % 41) - 20), (rand() % 16) + 1);
    const b = rat(((rand() % 41) - 20), (rand() % 16) + 1);
    const c = rat(((rand() % 41) - 20), (rand() % 16) + 1);

    assert.ok(a.den > 0 && gcd(a.num, a.den) === 1);
    // Commutativity
    assert.deepEqual(ratAdd(a, b), ratAdd(b, a));
    assert.deepEqual(ratMul(a, b), ratMul(b, a));
    // Associativity
    assert.deepEqual(ratAdd(ratAdd(a, b), c), ratAdd(a, ratAdd(b, c)));
    assert.deepEqual(ratMul(ratMul(a, b), c), ratMul(a, ratMul(b, c)));
    // Inverse: (a + b) - b == a
    assert.deepEqual(ratSub(ratAdd(a, b), b), a);
    // Distributivity: a * (b + c) == a*b + a*c
    assert.deepEqual(ratMul(a, ratAdd(b, c)), ratAdd(ratMul(a, b), ratMul(a, c)));
  }
});

// 2. Proposal self-verification anti-cheat (150 randomized broken measures)
test("proposals_genuinely_close_150_broken_measures", () => {
  const rand = lcg(13379001);
  const meters = [[2, 4], [3, 4], [4, 4], [6, 8], [5, 4]];
  const baseDurs = [2, 4, 8, 16];
  let setDurChecked = 0;
  let insertRestChecked = 0;

  function parseRat(s) {
    const [n, d] = s.split("/").map(Number);
    return rat(n, d);
  }

  for (let m = 0; m < 150; m++) {
    const [mn, md] = meters[rand() % meters.length];
    const nEv = 1 + (rand() % 5);
    const events = [];
    for (let e = 0; e < nEv; e++) {
      events.push({
        symId: m * 100 + e,
        baseDur: baseDurs[rand() % baseDurs.length],
        dots: rand() % 2,
      });
    }
    const measure = { staffIdx: 0, voiceIdx: 0, measureIdx: m, meterNum: mn, meterDen: md, events };
    const viols = checkRhythmicMeasures([measure]);
    if (viols.length === 0) continue;

    assert.equal(viols.length, 1);
    const v = viols[0];
    // Verify EVERY single proposal actually closes the exact rational sum!
    for (const prop of v.proposals) {
      if (prop.op === "SET_DURATION") {
        const target = parseRat(prop.to);
        let sum = rat(0, 1);
        for (const ev of events) {
          sum = ratAdd(sum, ev.symId === prop.symId ? target : eventDuration(ev));
        }
        assert.equal(ratCmp(sum, rat(mn, md)), 0, `SET_DURATION proposal failed to close m=${m}: ${ratStr(sum)} vs ${mn}/${md}`);
        setDurChecked++;
      } else if (prop.op === "INSERT_REST") {
        const deficit = parseRat(prop.duration);
        let sum = deficit;
        for (const ev of events) sum = ratAdd(sum, eventDuration(ev));
        assert.equal(ratCmp(sum, rat(mn, md)), 0, `INSERT_REST proposal failed to close m=${m}`);
        insertRestChecked++;
      }
    }
  }
  assert.ok(setDurChecked >= 20 && insertRestChecked >= 20, `insufficient coverage: set=${setDurChecked}, rest=${insertRestChecked}`);
});

// 3. durationToTicks exactness & boundary rejection
test("duration_to_ticks_26880_exactness_and_rejections", () => {
  assert.equal(TICKS_PER_WHOLE, 26880);
  assert.equal(durationToTicks(rat(7, 4), TICKS_PER_WHOLE), 47040); // double-dotted whole
  assert.equal(durationToTicks(rat(7, 2), TICKS_PER_WHOLE), 94080); // double-dotted breve (> u16!)
  assert.equal(durationToTicks(rat(7, 128), TICKS_PER_WHOLE), 1470); // 32.. exact in 26880
  assert.equal(durationToTicks(rat(7, 128), LEGACY_TICKS_PER_WHOLE), null); // rejected in 6720
  assert.equal(durationToTicks(rat(7, 256), TICKS_PER_WHOLE), 735); // 64.. exact in 26880
  assert.equal(durationToTicks(rat(1, 128), TICKS_PER_WHOLE), 210); // 128th
  assert.equal(durationToTicks(rat(7, 512), TICKS_PER_WHOLE), null); // 128.. = 367.5 -> null
  assert.equal(durationToTicks(rat(1, 9), TICKS_PER_WHOLE), null); // 9:8 non-exact -> null
  assert.equal(durationToTicks(rat(-1, 4), TICKS_PER_WHOLE), null); // negative -> null
  assert.equal(durationToTicks(rat(200000, 1), TICKS_PER_WHOLE), null); // u32 overflow -> null
});

// 4. Cross-barline tie & octave-scoped accidental isolation
test("cross_barline_tie_and_octave_isolation", () => {
  const measures = [
    {
      measureIdx: 0,
      events: [
        { symId: 1, step: "F", octave: 4, accidental: "#", tieOut: true },
        { symId: 2, step: "F", octave: 5 }, // different octave: must NOT inherit F#4
      ],
    },
    {
      measureIdx: 1,
      events: [
        { symId: 3, step: "F", octave: 4 }, // tied continuation: inherits F#4
        { symId: 4, step: "F", octave: 4 }, // untied next note in m1: reverts to key sig (C major -> F4)
        { symId: 5, step: "G", octave: 4, accidental: "x" }, // canonicalizes to ##
        { symId: 6, step: "G", octave: 4 }, // carries ## within m1
      ],
    },
    {
      measureIdx: 2,
      events: [
        { symId: 7, step: "G", octave: 4 }, // resets across barline
      ],
    },
  ];
  const res = resolveAccidentalState(measures, 0);
  assert.deepEqual(
    res.map((r) => r.pitch),
    ["F#4", "F5", "F#4", "F4", "G##4", "G##4", "G4"]
  );
});

// 5. Voice-crossing hysteresis & zoom splice halo immunity + idempotency
test("voice_crossing_hysteresis_and_zoom_splice_anticheat", () => {
  assert.equal(voiceCrossingPenalty({ crossed: false }), 0);
  const pLatch = voiceCrossingPenalty({ crossed: true, inSlur: true, holdCount: 2 });
  const pBar = voiceCrossingPenalty({ crossed: true, acrossBarline: true });
  const pSlur = voiceCrossingPenalty({ crossed: true, inSlur: true, holdCount: 1 });
  const pDef = voiceCrossingPenalty({ crossed: true });
  assert.ok(0 < pLatch && pLatch < pBar && pBar < pSlur && pSlur < pDef);
  assert.equal(pBar, SWAP_PENALTY_BARLINE);
  assert.equal(pSlur, SWAP_PENALTY_IN_SLUR);
  assert.equal(pDef, SWAP_PENALTY_DEFAULT);

  const trunk = [
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 10, pitch: "C4" },
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 37, pitch: "D4" }, // boundary edge (coreLo=38, |37-38|=1) -> deduped!
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 50, pitch: "E4" }, // replaced by zoom
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 90, pitch: "G4" },
  ];
  const zoomClean = [
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 38, pitch: "D4" },
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 50, pitch: "F#4" },
  ];
  const zoomWithHaloJunk = [
    ...zoomClean,
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 35, pitch: "A9" }, // outside coreLo=38
    { staffIdx: 0, measureIdx: 1, voiceIdx: 0, t: 65, pitch: "B9" }, // outside coreHi=62
  ];
  const s1 = spliceZoomEvents(trunk, zoomClean, 50, 16, 12);
  const s2 = spliceZoomEvents(trunk, zoomWithHaloJunk, 50, 16, 12);
  assert.deepEqual(s1, s2, "Halo junk leaked into spliced output!");
  assert.deepEqual(s1.map((e) => [e.t, e.pitch]), [[10, "C4"], [38, "D4"], [50, "F#4"], [90, "G4"]]);
  // Double-splice idempotency
  assert.deepEqual(spliceZoomEvents(s1, zoomClean, 50, 16, 12), s1);
});

// 6. canonicalJson key-order permutation invariance
test("canonical_json_key_permutation_invariance_100_trials", () => {
  const rand = lcg(88887777);
  const keys = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];
  const baseline = canonicalJson({ alpha: 1, beta: { z: 9, a: 2 }, gamma: [3, 1], delta: "x", epsilon: true, zeta: null });
  for (let t = 0; t < 100; t++) {
    const perm = [...keys];
    for (let i = perm.length - 1; i > 0; i--) {
      const j = rand() % (i + 1);
      [perm[i], perm[j]] = [perm[j], perm[i]];
    }
    const obj = {};
    for (const k of perm) {
      if (k === "alpha") obj[k] = 1;
      else if (k === "beta") obj[k] = (t % 2 === 0) ? { a: 2, z: 9 } : { z: 9, a: 2 };
      else if (k === "gamma") obj[k] = [3, 1];
      else if (k === "delta") obj[k] = "x";
      else if (k === "epsilon") obj[k] = true;
      else obj[k] = null;
    }
    assert.equal(canonicalJson(obj), baseline);
  }
});

// 7. Zero-rAF, zero-DOM, zero-Math.random static check
const solverSrcForStaticCheck = await fsp.readFile(path.join(__dirname, "omr_solver.mjs"), "utf-8");
test("static_zero_raf_dom_random", () => {
  const src = solverSrcForStaticCheck;
  const stripped = src.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, "");
  assert.ok(!/\b(requestAnimationFrame|redrawRaf|Math\.random)\b/.test(stripped));
  assert.ok(!/\bdocument\.|window\./.test(stripped));
});

console.log(`OMR SOLVER ANTI-CHEAT: ${passed}/${passed} passed`);
