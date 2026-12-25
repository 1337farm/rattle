// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Verification suite for OMR v18 RSAB v1 Zero-rAF Worker Contract & Delegated HitIndex.

import assert from "node:assert/strict";
import {
  OMR_CTRL_GEN,
  OMR_CTRL_MAGIC,
  OMR_RSAB_MIN_BYTES,
  OMR_RSAB_MIN_PAGES,
  OMR_RSAB_SLOTS,
  OMR_SYM_RING_CAP,
  consumeOmrSignal,
  createOmrSabViews,
  drainSymRing,
  hitTestPage,
  initOmrCtrl,
  publishOmrCommit,
  pushSymRecord,
  validateOmrCanaries,
} from "./omr_worker_rsab.mjs";

// 1. Exact 64-byte aligned 7-slot RSAB v1 layout fits in 6 WASM pages
let cursor = 0;
for (const s of OMR_RSAB_SLOTS) {
  assert.equal(s.offset % 64, 0, `${s.name} not 64B aligned`);
  assert.equal(s.offset, cursor, `${s.name} gap/overlap`);
  cursor += s.bytes;
}
assert.equal(cursor, OMR_RSAB_MIN_BYTES);
assert.ok(OMR_RSAB_MIN_BYTES <= OMR_RSAB_MIN_PAGES * 65536);

// 2. Shared WebAssembly.Memory + HEAP_GROWTH_EPOCH lazy rebind on grow()
const mem = new WebAssembly.Memory({ initial: OMR_RSAB_MIN_PAGES, maximum: 12, shared: true });
const binder = createOmrSabViews(mem);
const v1 = binder.getViews();
assert.equal(binder.getHeapEpoch(), 1);
assert.equal(binder.getViews(), v1); // zero-alloc reuse
initOmrCtrl(v1);
assert.equal(validateOmrCanaries(v1), true);
mem.grow(1);
const v2 = binder.getViews();
assert.notEqual(v2, v1);
assert.equal(binder.getHeapEpoch(), 2);

// 3. SPSC ring wrap-around across > 512 records + full u32 tick lane (94,080 double-dotted breve)
const totalPush = OMR_SYM_RING_CAP + 40;
let pushed = 0;
const seenTicks = [];
for (let i = 0; i < totalPush; i++) {
  const tick = i === 0 ? 94080 : 26880 + i;
  const rec = new Uint32Array([i + 1, 0, i % 8, i % 2, tick, 60 + (i % 12), 4, 950]);
  if (!pushSymRecord(v2, rec)) {
    drainSymRing(v2, (r) => seenTicks.push(r[4]));
    assert.equal(pushSymRecord(v2, rec), true);
  }
  pushed++;
}
drainSymRing(v2, (r) => seenTicks.push(r[4]));
assert.equal(pushed, totalPush);
assert.equal(seenTicks.length, totalPush);
assert.equal(seenTicks[0], 94080); // proves full u32 lane (overflows u16!)

// 4. Pre-drain Atomics.store(0) + non-shared TextDecoder scratch + canary corruption guard
const payload = new TextEncoder().encode("title: Urtext v18\nC4:4 ||");
publishOmrCommit(v2, 7, payload);
assert.equal(Atomics.load(v2.ctrl, 8), 1);
const got = [];
const res = consumeOmrSignal(binder, (r) => got.push(Array.from(r)));
assert.equal(Atomics.load(v2.ctrl, 8), 0); // re-armed pre-drain
assert.equal(res.ok, true);
assert.equal(res.gen, 7);
assert.equal(res.text, "title: Urtext v18\nC4:4 ||");

// Corrupt canary -> must fail closed
Atomics.store(v2.ctrlU32, OMR_CTRL_MAGIC, 0xbadc0de);
const bad = consumeOmrSignal(binder, () => {});
assert.equal(bad.ok, false);
assert.equal(bad.reason, "canary_mismatch");
assert.equal(Atomics.load(v2.ctrlU32, OMR_CTRL_GEN), 7);

// 5. Delegated HitIndex: noteHits circle check BEFORE measureRects + deterministic closest tie-break
v2.hitBounds.set([10.0, 20.0, 4.0, 0, 10.5, 20.0, 4.0, 0], 0);
v2.hitMeta.set([101, 1, 102, 2], 0);
const mRects = [{ pageIdx: 0, x: 0, y: 0, w: 50, h: 50, measureIdx: 3, startBeat: 0 }];
const nh = hitTestPage(v2, 2, 0, 10.6, 20.0, mRects);
assert.deepEqual(nh, { kind: "note", idx: 1, symId: 102, flags: 2 });
const mh = hitTestPage(v2, 2, 0, 35.0, 35.0, mRects);
assert.deepEqual(mh, { kind: "measure", idx: 0, measureIdx: 3, startBeat: 0 });
assert.equal(hitTestPage(v2, 2, 1, 10.0, 20.0, mRects), null);

console.log("OMR v18 RSAB WORKER TEST: 5/5 passed");
