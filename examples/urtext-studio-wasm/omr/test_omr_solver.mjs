// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Verification suite for OMR v17/v19 deterministic exact-rational solver (omr_solver.mjs).

import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs/promises";
import {
  TICKS_PER_WHOLE,
  canonicalJson,
  checkRhythmicMeasures,
  durationToTicks,
  eventDuration,
  rat,
  ratStr,
  resolveAccidentalState,
  spliceZoomEvents,
  voiceCrossingPenalty,
} from "./omr_solver.mjs";

// 1. Exact rational durations incl. dotted & nested tuplets
assert.equal(ratStr(eventDuration({ baseDur: 4, dots: 1 })), "3/8");
assert.equal(ratStr(eventDuration({ baseDur: 8, tuplet: { actual: 3, normal: 2 } })), "1/12");

// 2. Pickup + closing partial pair passes; bad measure produces ranked minimal-edit proposals
const measures = [
  {
    measureIdx: 0,
    staffIdx: 0,
    voiceIdx: 0,
    meterNum: 4,
    meterDen: 4,
    isPickup: true,
    events: [{ symId: 1, baseDur: 4 }],
  },
  {
    measureIdx: 1,
    staffIdx: 0,
    voiceIdx: 0,
    meterNum: 4,
    meterDen: 4,
    events: [
      { symId: 2, baseDur: 4 },
      { symId: 3, baseDur: 4 },
      { symId: 4, baseDur: 4 },
      { symId: 5, baseDur: 8 },
    ],
  },
  {
    measureIdx: 2,
    staffIdx: 0,
    voiceIdx: 0,
    meterNum: 4,
    meterDen: 4,
    isClosingPartial: true,
    events: [{ symId: 6, baseDur: 2 }, { symId: 7, baseDur: 4 }],
  },
];

const violations = checkRhythmicMeasures(measures);
assert.equal(violations.length, 1);
assert.equal(violations[0].measureIdx, 1);
assert.equal(violations[0].actual, "7/8");
assert.equal(violations[0].delta, "-1/8");
assert.equal(violations[0].proposals[0].cost, 1);
assert.equal(violations[0].proposals[0].op, "SET_DURATION");

// 3. Key signature + octave-scoped accidental + polyphonic cross-bar tie map + 'x' -> '##'
const accOut = resolveAccidentalState(
  [
    {
      measureIdx: 0,
      events: [
        { symId: 10, step: "F", octave: 4, accidental: "n" },
        { symId: 11, step: "F", octave: 4 },
        { symId: 12, step: "F", octave: 5 },
        { symId: 13, step: "G", octave: 4, accidental: "#", tieOut: true },
        { symId: 14, step: "C", octave: 5, accidental: "x", tieOut: true },
      ],
    },
    {
      measureIdx: 1,
      events: [
        { symId: 15, step: "D", octave: 4, accidental: "b" }, // unrelated accidental must NOT clobber ties
        { symId: 16, step: "G", octave: 4 },
        { symId: 17, step: "C", octave: 5 },
        { symId: 18, step: "G", octave: 4 },
        { symId: 19, step: "F", octave: 4 },
      ],
    },
  ],
  2 // D major (F#, C#)
);
assert.deepEqual(
  accOut.map((x) => x.pitch),
  ["F4", "F4", "F#5", "G#4", "C##5", "Db4", "G#4", "C##5", "G4", "F#4"]
);

// 4. Hash determinism across repeated canonicalizations
const digestA = crypto.createHash("sha256").update(canonicalJson({ violations, accOut })).digest("hex");
const digestB = crypto.createHash("sha256").update(canonicalJson({ accOut, violations })).digest("hex");
assert.equal(digestA, digestB);

// 5. Triple-dot duration + full-bar rest r:1 exception in 3/4 (and dotted r:1. NOT exempted)
assert.equal(ratStr(eventDuration({ baseDur: 4, dots: 3 })), "15/32");
const barRestViol = checkRhythmicMeasures([
  { measureIdx: 0, voiceIdx: 0, meterNum: 3, meterDen: 4, events: [{ symId: 99, baseDur: 1, isRest: true }] },
]);
assert.equal(barRestViol.length, 0);
const dottedRestViol = checkRhythmicMeasures([
  { measureIdx: 0, voiceIdx: 0, meterNum: 3, meterDen: 4, events: [{ symId: 100, baseDur: 1, dots: 1, isRest: true }] },
]);
assert.equal(dottedRestViol.length, 1);

// 6. OMR-64M §4: LCM(256,3,5,7)=26,880 ticks/whole (u32) + shared v18 parity fixture
const fx = JSON.parse(await fs.readFile(new URL("./fixtures/wfst_parity_v18.json", import.meta.url), "utf8"));
assert.equal(TICKS_PER_WHOLE, fx.ticks_per_whole);
assert.equal(durationToTicks(rat(1, 1)), 26880);
for (const row of fx.exact_durations) {
  const ev = { baseDur: row.base_dur, dots: row.dots, ...(row.tuplet ? { tuplet: row.tuplet } : {}) };
  assert.equal(durationToTicks(eventDuration(ev)), row.ticks);
}
assert.equal(durationToTicks(rat(7, 2)), 94080); // 1 double-dotted breve fits u32 (overflows u16!)
assert.equal(durationToTicks(rat(1, 18)), null);  // nested 3:2x3:2 non-exact -> rat fallback
assert.equal(durationToTicks(rat(200000, 1)), null); // > u32 max -> rat fallback

// 7. OMR-64M §3.3 & §3.5: Zoom inner-core [t-12..t+12] splice + dedup & voice-crossing hysteresis
const spliced = spliceZoomEvents(
  [
    { staffIdx: 0, measureIdx: 0, t: 6, voiceIdx: 0, pitch: "C4" },
    { staffIdx: 0, measureIdx: 0, t: 20, voiceIdx: 0, pitch: "E4" }, // inside core -> dropped
    { staffIdx: 0, measureIdx: 0, t: 33, voiceIdx: 0, pitch: "G4" }, // boundary edge dup -> dropped
  ],
  [
    { staffIdx: 0, measureIdx: 0, t: 5, voiceIdx: 0, pitch: "A3" },  // in halo -> dropped
    { staffIdx: 0, measureIdx: 0, t: 20, voiceIdx: 0, pitch: "F4" }, // kept
    { staffIdx: 0, measureIdx: 0, t: 32, voiceIdx: 0, pitch: "G4" }, // kept
  ],
  20
);
assert.deepEqual(spliced.map((e) => e.pitch), ["C4", "F4", "G4"]);
assert.equal(voiceCrossingPenalty({ crossed: false }), 0);
assert.equal(voiceCrossingPenalty({ crossed: true, inSlur: true }), 0.35);
assert.equal(voiceCrossingPenalty({ crossed: true, inSlur: true, holdCount: 2 }), 0.10);
assert.equal(voiceCrossingPenalty({ crossed: true, acrossBarline: true }), 0.15);
assert.equal(voiceCrossingPenalty({ crossed: true }), 1.25);

console.log(`OMR v18/v19 SOLVER TEST: 7/7 passed (sha256=${digestA.slice(0, 12)})`);
