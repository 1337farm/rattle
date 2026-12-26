// SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
import assert from "node:assert/strict";
import test from "node:test";
import {
  ARENA_CANARY_BYTES,
  ARENA_CANARY_SENTINEL,
  ARENA_SIMD_ALIGN,
  C_CLEF_LINE_NAMES,
  TIER2A_CLASSES,
  TIER2A_CLASSES_48,
  TREE_V2_ARENA_BUDGET,
  resolveCClefLine,
} from "./omr_wasm_bridge.mjs";

test("OMR v2 JS <-> Python parity: 32/48 SIMD128 taxonomy & 5-line C-clef resolver", () => {
  assert.equal(TIER2A_CLASSES.length, 32);
  assert.equal(TIER2A_CLASSES.length % ARENA_SIMD_ALIGN, 0);
  assert.equal(TIER2A_CLASSES[2], "clef_c");
  assert.equal(TIER2A_CLASSES[3], "BAD_CROP_BEAM_SLUR");

  assert.equal(TIER2A_CLASSES_48.length, 48);
  assert.equal(TIER2A_CLASSES_48.length % ARENA_SIMD_ALIGN, 0);
  assert.equal(TIER2A_CLASSES_48[32], "augmentation_dot");
  assert.equal(TIER2A_CLASSES_48[35], "time_cut");

  assert.equal(TREE_V2_ARENA_BUDGET.CANARY_BYTES, ARENA_CANARY_BYTES);
  assert.equal(TREE_V2_ARENA_BUDGET.CANARY_SENTINEL, ARENA_CANARY_SENTINEL);
  assert.equal(TREE_V2_ARENA_BUDGET.L1_TEXT_VOCAB_SIZE % ARENA_SIMD_ALIGN, 0);

  // Staff lines top-to-bottom (L5=100, L4=116, L3=132, L2=148, L1=164; sp=16)
  const linesTopDown = [100, 116, 132, 148, 164];
  const expected = [
    [164, "soprano", 1],
    [148, "mezzo", 2],
    [132, "alto", 3],
    [116, "tenor", 4],
    [100, "baritone", 5],
  ];
  for (const [yNotch, expName, expLine] of expected) {
    const r1 = resolveCClefLine(yNotch, linesTopDown);
    assert.equal(r1.clefName, expName);
    assert.equal(r1.lineIndex, expLine);
    assert.equal(r1.residualSp, 0);
    assert.equal(r1.isAmbiguous, false);

    // Must also work identically with reversed (bottom-to-top) staff line order
    const r2 = resolveCClefLine(yNotch, [...linesTopDown].reverse());
    assert.deepEqual(r2, r1);
  }

  // Half-space offset (> 0.35 sp) must flag ambiguity for Cycle-2 FiLM re-query
  const ambig = resolveCClefLine(124, linesTopDown);
  assert.equal(ambig.isAmbiguous, true);
  assert.equal(C_CLEF_LINE_NAMES[ambig.lineIndex], ambig.clefName);
});
