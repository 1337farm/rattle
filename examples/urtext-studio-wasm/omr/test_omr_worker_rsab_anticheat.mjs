#!/usr/bin/env node
/**
 * Adversarial & anti-cheat test suite for OMR v18 RSAB v1 Zero-rAF Worker & HitIndex.
 *
 * Covers:
 * 1. Slot layout non-overlap, 64-byte alignment, and exact OMR_RSAB_MIN_BYTES proof.
 * 2. Undersized buffer rejection (RangeError) and clean rebind after WebAssembly.Memory.grow().
 * 3. Canary tamper detection (bad magic, bad XOR gen) AND mid-drain torn-read detection.
 * 4. SymRing 2,500-record wrap-around stress, full-ring backpressure (no overwrite), and u32 index wrap.
 * 5. UTF-8 SharedArrayBuffer isolation, multi-byte round-trip, and out-of-range length clamping.
 * 6. Delegated HitIndex adversarial checks: closest-circle tiebreak, note-over-measure priority,
 *    multi-page isolation, and out-of-bounds/negative hitCount clamping.
 * 7. Zero-rAF & zero-Math.random static check on omr_worker_rsab.mjs.
 */

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  OMR_RSAB_CANARY_MAGIC,
  OMR_RSAB_CANARY_XOR,
  OMR_CTRL_GEN,
  OMR_CTRL_MAGIC,
  OMR_CTRL_CANARY_GEN,
  OMR_CTRL_HEAP_EPOCH,
  OMR_CTRL_RING_HEAD,
  OMR_CTRL_RING_TAIL,
  OMR_CTRL_UTF8_LEN,
  OMR_CTRL_SIGNAL,
  OMR_SYM_STRIDE_U32,
  OMR_SYM_RING_CAP,
  OMR_UTF8_MAX_BYTES,
  OMR_RSAB_SLOTS,
  OMR_RSAB_MIN_BYTES,
  OMR_RSAB_MIN_PAGES,
  createOmrSabViews,
  initOmrCtrl,
  validateOmrCanaries,
  publishOmrCommit,
  pushSymRecord,
  drainSymRing,
  consumeOmrSignal,
  hitTestPage,
} from "./omr_worker_rsab.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
let passed = 0;

function test(name, fn) {
  fn();
  passed++;
  console.log(`  [PASS] ${name}`);
}

// 1. Slot layout non-overlap & 64-byte alignment
test("slot_layout_alignment_and_non_overlap", () => {
  let prevEnd = 0;
  for (const s of OMR_RSAB_SLOTS) {
    assert.equal(s.offset % 64, 0, `${s.name} not 64-byte aligned`);
    assert.ok(s.offset >= prevEnd, `${s.name} overlaps previous slot`);
    const elemBytes = s.type === "u8" ? 1 : 4;
    assert.equal(s.len * elemBytes, s.bytes, `${s.name} byte size mismatch`);
    prevEnd = s.offset + s.bytes;
  }
  assert.equal(prevEnd, OMR_RSAB_MIN_BYTES);
  assert.ok(OMR_RSAB_MIN_PAGES * 65536 >= OMR_RSAB_MIN_BYTES);
});

// 2. Undersized buffer rejection & WebAssembly.Memory.grow() epoch rebind
test("undersized_buffer_and_wasm_memory_grow_rebind", () => {
  assert.throws(() => createOmrSabViews(new SharedArrayBuffer(OMR_RSAB_MIN_BYTES - 1)), RangeError);

  const mem = new WebAssembly.Memory({ initial: OMR_RSAB_MIN_PAGES, maximum: OMR_RSAB_MIN_PAGES + 4, shared: true });
  const binder = createOmrSabViews(mem);
  const v1 = binder.getViews();
  initOmrCtrl(v1);
  assert.equal(binder.getHeapEpoch(), 1);
  assert.equal(Atomics.load(v1.ctrlU32, OMR_CTRL_HEAP_EPOCH), 1);

  // Calling getViews without grow is cached (same epoch)
  assert.equal(binder.getViews(), v1);
  assert.equal(binder.getHeapEpoch(), 1);

  // Grow memory: must rebind cleanly and increment heapEpoch while preserving data
  publishOmrCommit(v1, 77, new TextEncoder().encode("C4:4 D4:4 |"));
  mem.grow(2);
  const v2 = binder.getViews();
  assert.notEqual(v2, v1);
  assert.equal(binder.getHeapEpoch(), 2);
  assert.equal(Atomics.load(v2.ctrlU32, OMR_CTRL_HEAP_EPOCH), 2);
  assert.ok(validateOmrCanaries(v2));
  assert.equal(v2.readUtf8(Atomics.load(v2.ctrlU32, OMR_CTRL_UTF8_LEN)), "C4:4 D4:4 |");
});

// 3. Canary tamper & mid-drain torn-read detection
test("canary_tamper_and_mid_drain_torn_read_detection", () => {
  const sab = new SharedArrayBuffer(OMR_RSAB_MIN_PAGES * 65536);
  const binder = createOmrSabViews(sab);
  const v = binder.getViews();
  initOmrCtrl(v);

  // Bad magic
  Atomics.store(v.ctrlU32, OMR_CTRL_MAGIC, 0x12345678);
  assert.equal(validateOmrCanaries(v), false);
  const rMagic = consumeOmrSignal(binder, () => {});
  assert.equal(rMagic.ok, false);
  assert.equal(rMagic.reason, "canary_mismatch");
  assert.equal(Atomics.load(v.ctrl, OMR_CTRL_SIGNAL), 0);

  // Bad XOR canary
  initOmrCtrl(v);
  publishOmrCommit(v, 5);
  Atomics.store(v.ctrlU32, OMR_CTRL_CANARY_GEN, ((5 ^ OMR_RSAB_CANARY_XOR) ^ 1) >>> 0);
  const rXor = consumeOmrSignal(binder, () => {});
  assert.equal(rXor.ok, false);
  assert.equal(rXor.reason, "canary_mismatch");

  // Mid-drain torn write: producer mutates GEN without updating CANARY_GEN during drain
  initOmrCtrl(v);
  assert.equal(pushSymRecord(v, new Uint32Array([1, 0, 0, 0, 6720, 60, 0, 999])), true);
  publishOmrCommit(v, 9, new TextEncoder().encode("E4:4"));
  const rTorn = consumeOmrSignal(binder, () => {
    Atomics.store(v.ctrlU32, OMR_CTRL_GEN, 10); // torn update!
  });
  assert.equal(rTorn.ok, false);
  assert.equal(rTorn.reason, "torn_post_drain");
  assert.equal(rTorn.text, "");
});

// 4. SymRing 2,500-record wrap-around, backpressure & u32 wrap boundary
test("sym_ring_wraparound_backpressure_and_u32_overflow", () => {
  const sab = new SharedArrayBuffer(OMR_RSAB_MIN_PAGES * 65536);
  const binder = createOmrSabViews(sab);
  const v = binder.getViews();
  initOmrCtrl(v);

  // Invalid record length rejected
  assert.throws(() => pushSymRecord(v, new Uint32Array(OMR_SYM_STRIDE_U32 - 1)), RangeError);

  // Fill to exact capacity (512) -> 513th must fail with backpressure without overwriting slot 0
  for (let i = 0; i < OMR_SYM_RING_CAP; i++) {
    assert.equal(pushSymRecord(v, new Uint32Array([i + 100, 0, i, 0, i * 210, 60, 0, 1000])), true);
  }
  assert.equal(pushSymRecord(v, new Uint32Array([999999, 0, 0, 0, 0, 0, 0, 0])), false);

  const out = [];
  const d1 = drainSymRing(v, (rec) => out.push(rec[0]));
  assert.equal(d1, OMR_SYM_RING_CAP);
  assert.equal(out[0], 100);
  assert.equal(out[OMR_SYM_RING_CAP - 1], 100 + OMR_SYM_RING_CAP - 1);

  // 2,500 records across ~5 full wrap-arounds in batches of 73
  let expectedId = 1;
  let nextPushId = 1;
  while (expectedId <= 2500) {
    for (let k = 0; k < 73 && nextPushId <= 2500; k++, nextPushId++) {
      assert.equal(pushSymRecord(v, new Uint32Array([nextPushId, 1, 2, 0, nextPushId * 10, 64, 1, 800])), true);
    }
    const got = [];
    drainSymRing(v, (rec) => got.push(rec[0]));
    for (const id of got) {
      assert.equal(id, expectedId++);
    }
  }
  assert.equal(expectedId, 2501);

  // Explicit u32 head/tail wrap-around boundary (0xfffffffc -> 0x00000004)
  Atomics.store(v.ctrlU32, OMR_CTRL_RING_HEAD, 0xfffffffc);
  Atomics.store(v.ctrlU32, OMR_CTRL_RING_TAIL, 0xfffffffc);
  for (let i = 0; i < 8; i++) {
    assert.equal(pushSymRecord(v, new Uint32Array([5000 + i, 0, 0, 0, 0, 60, 0, 100])), true);
  }
  const wrapped = [];
  const dWrap = drainSymRing(v, (rec) => wrapped.push(rec[0]));
  assert.equal(dWrap, 8);
  assert.deepEqual(wrapped, [5000, 5001, 5002, 5003, 5004, 5005, 5006, 5007]);
  assert.equal(Atomics.load(v.ctrlU32, OMR_CTRL_RING_HEAD) >>> 0, 4);
  assert.equal(Atomics.load(v.ctrlU32, OMR_CTRL_RING_TAIL) >>> 0, 4);
});

// 5. UTF-8 SharedArrayBuffer isolation & clamping
test("utf8_sab_isolation_multibyte_and_clamping", () => {
  const sab = new SharedArrayBuffer(OMR_RSAB_MIN_PAGES * 65536);
  const binder = createOmrSabViews(sab);
  const v = binder.getViews();
  initOmrCtrl(v);

  const msg = "Allegretto — Violine I (üöäß) 4/4";
  const enc = new TextEncoder().encode(msg);
  publishOmrCommit(v, 1, enc);
  const res = consumeOmrSignal(binder, () => {});
  assert.equal(res.ok, true);
  assert.equal(res.text, msg);

  // Negative & huge length clamping never throw
  assert.equal(v.readUtf8(-100), "");
  assert.equal(v.readUtf8(0), "");
  assert.equal(v.readUtf8(OMR_UTF8_MAX_BYTES * 10).length <= OMR_UTF8_MAX_BYTES, true);

  // Overlength publish truncates cleanly to OMR_UTF8_MAX_BYTES
  const huge = new Uint8Array(OMR_UTF8_MAX_BYTES + 512).fill(65); // 'A'
  publishOmrCommit(v, 2, huge);
  assert.equal(Atomics.load(v.ctrlU32, OMR_CTRL_UTF8_LEN), OMR_UTF8_MAX_BYTES);
  assert.equal(v.readUtf8(OMR_UTF8_MAX_BYTES).length, OMR_UTF8_MAX_BYTES);
});

// 6. Delegated HitIndex adversarial tests
test("hit_index_closest_priority_multipage_and_bounds", () => {
  const sab = new SharedArrayBuffer(OMR_RSAB_MIN_PAGES * 65536);
  const binder = createOmrSabViews(sab);
  const v = binder.getViews();
  initOmrCtrl(v);

  // Two overlapping circles on page 0 + one on page 1
  // idx 0: (100, 100), r^2 = 100, page 0, symId=10
  // idx 1: (102, 100), r^2 = 100, page 0, symId=20
  // idx 2: (100, 100), r^2 = 100, page 1, symId=30
  v.hitBounds.set([100, 100, 100, 0, 102, 100, 100, 0, 100, 100, 100, 1], 0);
  v.hitMeta.set([10, 1, 20, 2, 30, 3], 0);
  const mRects = [{ pageIdx: 0, x: 80, y: 80, w: 60, h: 40, measureIdx: 5, startBeat: 12 }];

  // Closest circle wins (102,100) over (100,100) when clicking (103,100), AND beats measureRect
  const h1 = hitTestPage(v, 3, 0, 103, 100, mRects);
  assert.equal(h1.kind, "note");
  assert.equal(h1.symId, 20);

  // Page 1 isolation: clicking (100,100) on page 1 hits symId=30, not page 0 notes
  const h2 = hitTestPage(v, 3, 1, 100, 100, mRects);
  assert.equal(h2.kind, "note");
  assert.equal(h2.symId, 30);

  // Outside circles but inside measureRect -> returns measure hit
  const h3 = hitTestPage(v, 3, 0, 82, 82, mRects);
  assert.equal(h3.kind, "measure");
  assert.equal(h3.measureIdx, 5);

  // Negative or oversized hitCount safely clamped (never throws)
  assert.equal(hitTestPage(v, -5, 0, 100, 100, []), null);
  const h4 = hitTestPage(v, 999999, 0, 103, 100, []);
  assert.equal(h4.kind, "note");
  assert.equal(h4.symId, 20);
});

// 7. Static Zero-rAF & zero-Math.random check
const workerSrcForStaticCheck = await fsp.readFile(path.join(__dirname, "omr_worker_rsab.mjs"), "utf-8");
test("static_zero_raf_and_zero_math_random", () => {
  const src = workerSrcForStaticCheck;
  const stripped = src.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, "");
  assert.ok(!/\b(requestAnimationFrame|redrawRaf|Math\.random)\b/.test(stripped));
  assert.ok(!/\bdocument\.|window\./.test(stripped));
});

// 8. Wave 2: publishOmrCommit must invalidate canary BEFORE mutating utf8Scratch
test("publish_commit_invalidates_canary_before_utf8_write", () => {
  const sab = new SharedArrayBuffer(OMR_RSAB_MIN_BYTES);
  const views = createOmrSabViews(sab).getViews();
  initOmrCtrl(views);
  assert.equal(validateOmrCanaries(views), true);
  let sawInvalidCanaryDuringWrite = false;
  const origSet = views.utf8Scratch.set.bind(views.utf8Scratch);
  views.utf8Scratch.set = (arr, off) => {
    sawInvalidCanaryDuringWrite = !validateOmrCanaries(views);
    return origSet(arr, off);
  };
  publishOmrCommit(views, 8, new TextEncoder().encode("V1: C4:4 ||"));
  assert.equal(sawInvalidCanaryDuringWrite, true, "canary must be invalidated BEFORE utf8Scratch write");
  assert.equal(validateOmrCanaries(views), true, "canary must be valid AFTER publishOmrCommit");
});


test("aba_gen_advance_mid_drain_fails_closed", () => {
  const sab = new SharedArrayBuffer(OMR_RSAB_MIN_BYTES);
  const binder = createOmrSabViews(sab);
  const v = binder.getViews();
  initOmrCtrl(v);
  publishOmrCommit(v, 1, new TextEncoder().encode("gen1"));
  pushSymRecord(v, new Uint32Array([42, 0, 1, 0, 0, 60, 4, 900]));
  const res = consumeOmrSignal(binder, () => {
    publishOmrCommit(v, 2, new TextEncoder().encode("gen2"));
  });
  assert.equal(res.ok, false, "ABA gen advance mid-drain must fail closed");
  assert.equal(res.reason, "torn_post_drain");
});

console.log(`OMR RSAB ANTI-CHEAT: ${passed}/${passed} passed`);
