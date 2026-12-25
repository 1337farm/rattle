// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Verification suite for OMR v19 deterministic exact-rational solver (omr_solver.mjs).

import assert from "node:assert/strict";
import crypto from "node:crypto";
import {
  canonicalJson,
  checkRhythmicMeasures,
  eventDuration,
  ratStr,
  resolveAccidentalState,
} from "./omr_solver.mjs";

// 1. Exact rational durations incl. dotted & nested tuplets
assert.equal(ratStr(eventDuration({ baseDur: 4, dots: 1 })), "3/8");
assert.equal(ratStr(eventDuration({ baseDur: 8, tuplet: { actual: 3, normal: 2 } })), "1/12");

// 2. Pickup + closing partial pair passes; bad measure produces ranked minimal-edit proposals
const measures = [
  {
    measureIdx: 0,
    voiceIdx: 0,
    meterNum: 4,
    meterDen: 4,
    isPickup: true,
    events: [{ symId: 1, baseDur: 4 }],
  },
  {
    measureIdx: 1,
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

// 3. Key signature + octave-scoped in-measure accidental + cross-barline tie carry (single-note only)
const accOut = resolveAccidentalState(
  [
    {
      measureIdx: 0,
      events: [
        { symId: 10, step: "F", octave: 4, accidental: "n" },
        { symId: 11, step: "F", octave: 4 },
        { symId: 12, step: "F", octave: 5 },
        { symId: 13, step: "G", octave: 4, accidental: "#", tieOut: true },
      ],
    },
    {
      measureIdx: 1,
      events: [
        { symId: 14, step: "G", octave: 4 },
        { symId: 15, step: "G", octave: 4 },
        { symId: 16, step: "F", octave: 4 },
      ],
    },
  ],
  2 // D major (F#, C#)
);
assert.deepEqual(
  accOut.map((x) => x.pitch),
  ["F4", "F4", "F#5", "G#4", "G#4", "G4", "F#4"]
);

// 4. Hash determinism across repeated canonicalizations
const digestA = crypto.createHash("sha256").update(canonicalJson({ violations, accOut })).digest("hex");
const digestB = crypto.createHash("sha256").update(canonicalJson({ accOut, violations })).digest("hex");
assert.equal(digestA, digestB);

// 5. Triple-dot duration + full-bar rest r:1 exception in 3/4
assert.equal(ratStr(eventDuration({ baseDur: 4, dots: 3 })), "15/32");
const barRestViol = checkRhythmicMeasures([
  { measureIdx: 0, voiceIdx: 0, meterNum: 3, meterDen: 4, events: [{ symId: 99, baseDur: 1, isRest: true }] },
]);
assert.equal(barRestViol.length, 0);

console.log(`OMR v19 SOLVER TEST: 5/5 passed (sha256=${digestA.slice(0, 12)})`);
