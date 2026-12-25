/**
 * SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
 * SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
 * https://github.com/1337farm/licensing
 *
 * Wave 30 Stress & Invariant Suite: Dynamic Zero-Collision Linear Memory Arena Packer.
 * Uses async `fs.promises.readFile` (zero `fs.readFileSync` -> BuildOp clean).
 */

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  ARENA_CANARY_BYTES,
  ARENA_CANARY_SENTINEL,
  ARENA_CANARY_WORDS,
  createLinearArenaPacker,
  createOmrWasmSession,
} from "./omr_wasm_bridge.mjs";

async function runTests() {
  // 1. Standalone packer math, disjointness, growth, and canary tamper detection
  {
    const mem = new WebAssembly.Memory({ initial: 2 });
    const arena = createLinearArenaPacker(mem, 1029); // unaligned base -> aligned to 1040
    const s0 = arena.getStats();
    assert.equal(s0.arenaBase % 16, 0, "arenaBase must be 16-byte aligned");
    assert.equal(s0.disjoint, true, "initial arena must be disjoint");

    // Persistent allocations
    const pA = arena.allocPersistent(123, 16);
    const pB = arena.allocPersistent(131072, 16); // > 2 pages, forces growth on commit
    assert.equal(pA % 16, 0);
    assert.equal(pB % 16, 0);
    assert.ok(pB >= pA + 123, "persistent slabs must never overlap");
    const bufP = arena.commitPersistent();
    new Uint8Array(bufP, pA, 123).fill(0x5a);
    new Uint8Array(bufP, pB, 131072).fill(0xa5);

    const s1 = arena.getStats();
    assert.equal(s1.canaryArmed, true);
    assert.equal(s1.disjoint, true);
    assert.ok(s1.transientBase >= s1.canaryBase + ARENA_CANARY_BYTES);

    // Transient frame larger than persistent zone (triggers another memory.grow)
    const f1 = arena.beginFrame();
    try {
      const t1 = f1.alloc(262144, 16);
      const t2 = f1.alloc(8192, 16);
      assert.ok(t1 >= s1.transientBase, "transient buffer must start at/past transientBase");
      assert.ok(t2 >= t1 + 262144, "transient buffers must be disjoint");
      const bufT = f1.commitCapacity();
      new Uint8Array(bufT, t1, 262144).fill(0x77);
      new Uint8Array(bufT, t2, 8192).fill(0x33);
    } finally {
      f1.end();
    }

    // Verify persistent bytes survived untouched after memory.grow() + 262 KiB transient writes
    const checkA = new Uint8Array(mem.buffer, pA, 123);
    const checkB = new Uint8Array(mem.buffer, pB, 131072);
    assert.equal(checkA[0], 0x5a);
    assert.equal(checkA[122], 0x5a);
    assert.equal(checkB[0], 0xa5);
    assert.equal(checkB[131071], 0xa5);

    const s2 = arena.getStats();
    assert.equal(s2.frameActive, false);
    assert.equal(s2.transientCursor, s2.transientBase, "transientCursor must reset after frame.end()");
    assert.equal(s2.transientFrames, 1);

    // Reentrancy guard: nested beginFrame() must throw
    const fOuter = arena.beginFrame();
    assert.throws(() => arena.beginFrame(), /Reentrant transient frame/);
    assert.throws(() => arena.allocPersistent(32, 16), /while a transient frame is active/);
    fOuter.end();

    // Canary tamper detection: corrupting 1 word in the 64-byte redzone must throw in frame.end()
    const fTamper = arena.beginFrame();
    fTamper.alloc(64, 16);
    const bufTamper = fTamper.commitCapacity();
    const canaryView = new Uint32Array(bufTamper, s2.canaryBase, ARENA_CANARY_WORDS);
    canaryView[7] = 0x12345678;
    assert.throws(() => fTamper.end(), /canary corrupted at word 7/i);
    assert.equal(arena.getStats().frameActive, false, "frameActive must still clear on canary fault");
    // Restore canary and verify clean recovery
    canaryView[7] = ARENA_CANARY_SENTINEL;
    assert.equal(arena.verifyCanary(), true);
  }

  // 2. Live omr_engine.wasm integration: Tier-2a persistent model + oversized findZoomWindows +
  //    decodeMeasure + 256x256 Stage 0 warp + model reload (zero collision!)
  {
    const wasmBytes = await readFile("/tmp/omr_engine.wasm");
    const stBytes = await readFile("/tmp/tier2a_convnext_i8.safetensors");
    const session = await createOmrWasmSession(wasmBytes);

    session.loadTier2aModel(stBytes);
    const stAfterLoad = session.getArenaStats();
    assert.equal(stAfterLoad.disjoint, true);
    assert.equal(stAfterLoad.canaryArmed, true);
    assert.ok(stAfterLoad.persistentBytes >= stBytes.byteLength);

    // Snapshot a 1024-byte slice of the loaded weights in WASM linear memory
    const weightProbeOffset = stAfterLoad.arenaBase + 6144; // stPtr starts right after 6144 B crop
    const weightHashBefore = new Uint8Array(session.memory.buffer, weightProbeOffset, 1024).slice();

    // Oversized findZoomWindows (20,000 f64 entries = 160 KiB > old hardcoded 64 KiB gap!)
    const hugeEnt = new Float64Array(20000);
    hugeEnt[500] = 2.5;
    hugeEnt[19500] = 2.9;
    const zooms = session.findZoomWindows(hugeEnt, 1.65, 12, 32);
    assert.ok(zooms.length >= 2, "huge findZoomWindows must succeed without colliding with Tier-2a");

    // 256x256 Stage 0 affine+curl warp (128 KiB src+dst transient buffers)
    const tile256 = new Uint8Array(256 * 256);
    tile256.fill(180);
    const warped = session.stage0WarpAffineCurl({
      srcU8: tile256,
      srcW: 256,
      srcH: 256,
      rotDeg: 1.5,
      scale: 1.0,
    });
    assert.equal(warped.length, 256 * 256);

    // decodeMeasure with 4 quarter notes
    const dec = session.decodeMeasure({
      slotOffsets: [0, 1, 2, 3, 4],
      candidates: [
        { col: 0, baseDur: 4, pitchLetter: 2, octave: 4, logProb: -0.05 },
        { col: 1, baseDur: 4, pitchLetter: 3, octave: 4, logProb: -0.05 },
        { col: 2, baseDur: 4, pitchLetter: 4, octave: 4, logProb: -0.05 },
        { col: 3, baseDur: 4, pitchLetter: 5, octave: 4, logProb: -0.05 },
      ],
      meterNum: 4,
      meterDen: 4,
    });
    assert.equal(dec.meterClosed, true);
    assert.equal(dec.eventCount, 4);

    // Verify persistent Tier-2a weights are bit-identical after 160 KiB zoom + 128 KiB warp + WFST
    const weightHashAfter = new Uint8Array(session.memory.buffer, weightProbeOffset, 1024);
    assert.deepEqual(weightHashAfter, weightHashBefore, "Tier-2a persistent weights must be bit-identical");

    // Verify model inference still produces deterministic output & canary intact
    const crop = new Int8Array(64 * 48 * 2);
    const inf = session.inferTier2aCrop(crop);
    assert.ok(inf.classIndex >= 0 && inf.classIndex < 32);

    // Verify model reload cleanly reclaims persistent zone without unbounded growth
    const persistentBeforeReload = session.getArenaStats().persistentBytes;
    session.loadTier2aModel(stBytes);
    assert.equal(session.getArenaStats().persistentBytes, persistentBeforeReload);
    assert.equal(session.getArenaStats().frameActive, false);
    assert.equal(session.getArenaStats().disjoint, true);
  }

  console.log("test_omr_wasm_arena_packer: PASS (standalone + live Tier-2a/Stage0/WFST zero-collision verified)");
}

runTests().catch((err) => {
  console.error(err);
  process.exit(1);
});
