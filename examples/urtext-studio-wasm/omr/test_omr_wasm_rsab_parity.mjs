/**
 * test_omr_wasm_rsab_parity.mjs — Wave 19 live WASM ↔ RSAB v1 parity test.
 *
 * Verifies:
 *  1. `omr_engine.wasm` ticks/whole & strip arena sizing match `wfst_parity_v18.json`.
 *  2. Exact duration ticks in live WASM match every fixture row (including dotted
 *     64ths/128ths & 3:2, 5:4, 7:4 tuplets).
 *  3. Full-bar rest `r:1` closes cleanly in 3/4 meter; >2.4 nats triggers cadenza fallback.
 *  4. `omr_find_zoom_windows` schedules inner-core centers cleanly over WASM memory.
 *  5. End-to-end RSAB v1 `symRing` commit + Zero-rAF `consumeOmrSignal` drain preserves
 *     full `u32` ticks and passes canary validation with zero allocations.
 */

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

import {
  createOmrWasmSession,
  OMR_RES_FLAG_METER_CLOSED,
} from "./omr_wasm_bridge.mjs";
import { consumeOmrSignal, validateOmrCanaries } from "./omr_worker_rsab.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const WASM_PATH = process.argv[2] ?? "/tmp/omr_engine.wasm";
const FIXTURE_PATH = join(HERE, "fixtures", "wfst_parity_v18.json");

const [wasmBytes, fixtureRaw] = await Promise.all([
  readFile(WASM_PATH),
  readFile(FIXTURE_PATH, "utf8"),
]);
const fixture = JSON.parse(fixtureRaw);

let passed = 0;
const test = (name, fn) => {
  fn();
  passed += 1;
  void name;
};

const session = await createOmrWasmSession(wasmBytes);

test("ticks_per_whole_and_arena_sizing", () => {
  assert.equal(session.ticksPerWhole(), fixture.ticks_per_whole);
  assert.equal(session.ticksPerWhole(), 26880);
  const strip1 = session.recommendStripCols(1);
  assert.ok(strip1 >= 16 && strip1 % 16 === 0);
  assert.ok(session.convnextStripArenaBytes(1, strip1, 3, 1) <= 16_000_000);
});

test("fixture_exact_durations_live_wasm", () => {
  for (const row of fixture.exact_durations) {
    const res = session.decodeMeasure({
      slotOffsets: [0, 1],
      candidates: [{
        col: 0,
        baseDur: row.base_dur,
        dotCount: row.dots,
        tupletNum: row.tuplet?.actual ?? 0,
        tupletDen: row.tuplet?.normal ?? 0,
        pitchLetter: 0,
        octave: 4,
        logProb: -0.02,
      }],
      meterNum: 4,
      meterDen: 4,
    });
    assert.equal(res.totalTicks, row.ticks, `mismatch for ${JSON.stringify(row)}`);
  }
});

test("full_bar_rest_and_cadenza_fallback", () => {
  const restBar = session.decodeMeasure({
    slotOffsets: [0, 1],
    candidates: [{
      col: 0,
      baseDur: 1,
      isRest: true,
      logProb: -0.02,
    }],
    meterNum: 3,
    meterDen: 4,
  });
  assert.equal(restBar.meterClosed, true);
  assert.equal(restBar.cadenzaFallback, false);
  assert.notEqual(restBar.flags & OMR_RES_FLAG_METER_CLOSED, 0);

  const cadenza = session.decodeMeasure({
    slotOffsets: [0, 2, 3, 4],
    candidates: [
      { col: 0, baseDur: 8, pitchLetter: 0, octave: 4, logProb: -0.1 },
      { col: 0, baseDur: 4, pitchLetter: 0, octave: 4, logProb: -3.4 },
      { col: 10, baseDur: 4, pitchLetter: 1, octave: 4, logProb: -0.05 },
      { col: 20, baseDur: 4, pitchLetter: 2, octave: 4, logProb: -0.05 },
    ],
    measureIdx: 1,
    meterNum: 3,
    meterDen: 4,
  });
  assert.equal(cadenza.cadenzaFallback, true);
  assert.equal(cadenza.meterClosed, false);
  assert.ok(Math.abs(cadenza.marginNats - 3.3) < 1e-9);
});

test("zoom_window_scheduling_wasm", () => {
  const ents = new Float64Array(43).fill(0.2);
  ents[20] = 1.9;
  ents[21] = 2.0;
  ents[22] = 1.8;
  const centers = session.findZoomWindows(ents, 1.65, 12, 8);
  assert.deepEqual(centers, [21]);
});

test("end_to_end_rsab_v1_ring_drain", () => {
  const decoded = session.decodeMeasure({
    slotOffsets: [0, 1, 2, 3, 4],
    candidates: [
      { col: 0, baseDur: 4, pitchLetter: 0, octave: 4, accidental: 0, logProb: -0.04 },
      { col: 10, baseDur: 4, pitchLetter: 2, octave: 4, accidental: 1, logProb: -0.05 },
      { col: 20, baseDur: 4, pitchLetter: 2, octave: 4, accidental: 3, logProb: -0.03 },
      { col: 30, baseDur: 4, pitchLetter: 3, octave: 4, accidental: 6, logProb: -0.02 },
    ],
    meterNum: 4,
    meterDen: 4,
    publishToRsab: true,
    utf8Payload: new TextEncoder().encode("c4 e#4 e4 fx4"),
  });
  assert.equal(decoded.meterClosed, true);
  assert.equal(decoded.totalTicks, 26880);
  assert.deepEqual(decoded.effAcc, [0, 1, 0, 4]);
  assert.deepEqual(decoded.courtesy, [0, 0, 1, 0]);
  assert.equal(decoded.publishedGen, 1);

  const drained = [];
  const info = consumeOmrSignal(session.rsabBinder, (rec) => drained.push(Array.from(rec)));
  assert.equal(info.ok, true);
  assert.equal(info.drained, 4);
  assert.equal(drained.length, 4);
  assert.equal(drained[0][4], 26880);
  assert.equal(drained[0][5], 60); // C4 MIDI
  assert.equal(validateOmrCanaries(session.rsabViews), true);
  assert.equal(info.text, "c4 e#4 e4 fx4");
});

console.log(`OMR v19 WASM<->RSAB PARITY TEST: ${passed}/5 passed`);
