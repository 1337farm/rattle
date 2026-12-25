// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// https://github.com/1337farm/licensing

import assert from "node:assert/strict";
import {
  ARENA_CANARY_BYTES,
  ARENA_CANARY_SENTINEL,
  ARENA_CANARY_WORDS,
  align16,
  createLinearArenaPacker,
} from "./arena_packer.mjs";

const mem = new WebAssembly.Memory({ initial: 1 });
const arena = createLinearArenaPacker(mem, 1029);

assert.equal(align16(1029), 1040);
assert.equal(arena.getStats().arenaBase, 1040);
assert.equal(arena.getStats().disjoint, true);

const p1 = arena.allocPersistent(128, 16);
const p2 = arena.allocPersistent(70000, 16);
assert.ok(p2 >= p1 + 128);
const bufP = arena.commitPersistent();
new Uint8Array(bufP, p1, 128).fill(0xaa);
new Uint8Array(bufP, p2, 70000).fill(0x55);

const st = arena.getStats();
assert.equal(st.canaryArmed, true);
assert.ok(st.transientBase >= st.canaryBase + ARENA_CANARY_BYTES);

const f = arena.beginFrame();
try {
  const t1 = f.alloc(131072, 16);
  const t2 = f.alloc(4096, 16);
  assert.ok(t1 >= st.transientBase);
  assert.ok(t2 >= t1 + 131072);
  const bufT = f.commitCapacity();
  new Uint8Array(bufT, t1, 131072).fill(0x11);
  new Uint8Array(bufT, t2, 4096).fill(0x22);
} finally {
  f.end();
}

assert.equal(new Uint8Array(mem.buffer, p1, 128)[0], 0xaa);
assert.equal(new Uint8Array(mem.buffer, p2, 70000)[69999], 0x55);
assert.equal(arena.getStats().frameActive, false);
assert.equal(arena.getStats().transientCursor, arena.getStats().transientBase);

// Canary tamper detection
const f2 = arena.beginFrame();
f2.alloc(64, 16);
const b2 = f2.commitCapacity();
const canaryView = new Uint32Array(b2, st.canaryBase, ARENA_CANARY_WORDS);
canaryView[0] = 0;
assert.throws(() => f2.end(), /canary corrupted/i);
canaryView[0] = ARENA_CANARY_SENTINEL;
assert.equal(arena.verifyCanary(), true);


// Wave 6 anti-cheat: reject negative/non-finite sizes & offsets
{
  const mem = new WebAssembly.Memory({ initial: 1, maximum: 4 });
  assert.throws(() => createLinearArenaPacker(mem, -16), RangeError);
  assert.throws(() => createLinearArenaPacker(mem, Number.NaN), RangeError);
  const p = createLinearArenaPacker(mem, 0);
  assert.throws(() => p.allocPersistent(-1), RangeError);
  const fr = p.beginFrame();
  assert.throws(() => fr.alloc(-16), RangeError);
  assert.throws(() => fr.alloc(Number.POSITIVE_INFINITY), RangeError);
  fr.end();
}
console.log("arena_packer.test.mjs: PASS");
