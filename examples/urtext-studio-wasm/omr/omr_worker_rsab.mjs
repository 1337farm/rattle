// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// OMR v18: RSAB v1 Zero-rAF Worker Contract & Delegated Typed-Array HitIndex.
// Standalone 6-page (393,216 B) SharedArrayBuffer layout keeping OMR's 256 KiB
// imgTileIn isolated from urtext_engine.wasm's 8-page DisplayList arena.
// Zero DOM, zero Math.random, zero requestAnimationFrame, all loops statically bounded.

export const OMR_RSAB_CANARY_MAGIC = 0xdeadbeef;
export const OMR_RSAB_CANARY_XOR = 0xa5a55a5a;
export const OMR_RSAB_SIGNAL_IDX = 8; // ctrl[8] @ 0x20 (matches urtext_wasm_bridge.mjs)

export const OMR_CTRL_GEN = 0;
export const OMR_CTRL_MAGIC = 1;
export const OMR_CTRL_CANARY_GEN = 2;
export const OMR_CTRL_HEAP_EPOCH = 3;
export const OMR_CTRL_RING_HEAD = 4;
export const OMR_CTRL_RING_TAIL = 5;
export const OMR_CTRL_HIT_COUNT = 6;
export const OMR_CTRL_UTF8_LEN = 7;
export const OMR_CTRL_SIGNAL = OMR_RSAB_SIGNAL_IDX;

export const OMR_SYM_STRIDE_U32 = 8; // [symId, staffIdx, measureIdx, voiceIdx, tick_u32, pitchMidi, durFlags, confU16]
export const OMR_SYM_RING_CAP = 512; // power of 2 (4096 / 8)
export const OMR_SYM_RING_MASK = OMR_SYM_RING_CAP - 1;
export const OMR_UTF8_MAX_BYTES = 8192;

// 64-byte aligned, element-count SabSlotDesc lengths; total = 327,744 B (0x50040) -> 6 WASM pages (393,216 B)
export const OMR_RSAB_SLOTS = Object.freeze([
  Object.freeze({ name: "ctrl", offset: 0x00000, len: 16, type: "u32", bytes: 64 }),
  Object.freeze({ name: "imgTileIn", offset: 0x00040, len: 262144, type: "u8", bytes: 262144 }),
  Object.freeze({ name: "symRing", offset: 0x40040, len: 4096, type: "u32", bytes: 16384 }),
  Object.freeze({ name: "hitBounds", offset: 0x44040, len: 4096, type: "f32", bytes: 16384 }),
  Object.freeze({ name: "hitMeta", offset: 0x48040, len: 2048, type: "u32", bytes: 8192 }),
  Object.freeze({ name: "anchorGraph", offset: 0x4a040, len: 4096, type: "u32", bytes: 16384 }),
  Object.freeze({ name: "utf8Scratch", offset: 0x4e040, len: 8192, type: "u8", bytes: 8192 }),
]);

export const OMR_RSAB_MIN_BYTES = 0x50040; // 327,744 B
export const OMR_RSAB_MIN_PAGES = 6; // 6 * 65,536 = 393,216 B

export function createOmrSabViews(memoryOrSab) {
  const isMemory = typeof WebAssembly !== "undefined" && memoryOrSab instanceof WebAssembly.Memory;
  let boundBuf = null;
  let boundLen = 0;
  let heapEpoch = 0;
  let views = null;
  // Pre-allocated non-shared scratch buffer so TextDecoder.decode() never touches SharedArrayBuffer directly
  const localUtf8 = new Uint8Array(OMR_UTF8_MAX_BYTES);
  const decoder = new TextDecoder("utf-8");

  function rebind() {
    const buf = isMemory ? memoryOrSab.buffer : memoryOrSab;
    if (buf.byteLength < OMR_RSAB_MIN_BYTES) {
      throw new RangeError(`OMR RSAB buffer too small: ${buf.byteLength} < ${OMR_RSAB_MIN_BYTES}`);
    }
    if (views !== null && buf === boundBuf && buf.byteLength === boundLen) {
      return views;
    }
    boundBuf = buf;
    boundLen = buf.byteLength;
    heapEpoch = (heapEpoch + 1) >>> 0;
    const ctrl = new Int32Array(buf, 0x00000, 16);
    const ctrlU32 = new Uint32Array(buf, 0x00000, 16);
    views = {
      ctrl,
      ctrlU32,
      imgTileIn: new Uint8Array(buf, 0x00040, 262144),
      symRing: new Uint32Array(buf, 0x40040, 4096),
      hitBounds: new Float32Array(buf, 0x44040, 4096),
      hitMeta: new Uint32Array(buf, 0x48040, 2048),
      anchorGraph: new Uint32Array(buf, 0x4a040, 4096),
      utf8Scratch: new Uint8Array(buf, 0x4e040, 8192),
      get heapEpoch() {
        return heapEpoch;
      },
      readUtf8(lenBytes) {
        const raw = Number.isSafeInteger(lenBytes) && lenBytes > 0 ? lenBytes : 0;
        const n = Math.min(raw, OMR_UTF8_MAX_BYTES);
        localUtf8.set(views.utf8Scratch.subarray(0, n));
        return decoder.decode(localUtf8.subarray(0, n));
      },
    };
    Atomics.store(ctrlU32, OMR_CTRL_HEAP_EPOCH, heapEpoch);
    return views;
  }

  rebind();
  return { getViews: rebind, getHeapEpoch: () => heapEpoch };
}

export function initOmrCtrl(views) {
  const cu = views.ctrlU32;
  Atomics.store(cu, OMR_CTRL_GEN, 0);
  Atomics.store(cu, OMR_CTRL_MAGIC, OMR_RSAB_CANARY_MAGIC);
  Atomics.store(cu, OMR_CTRL_CANARY_GEN, OMR_RSAB_CANARY_XOR >>> 0);
  Atomics.store(cu, OMR_CTRL_RING_HEAD, 0);
  Atomics.store(cu, OMR_CTRL_RING_TAIL, 0);
  Atomics.store(cu, OMR_CTRL_HIT_COUNT, 0);
  Atomics.store(cu, OMR_CTRL_UTF8_LEN, 0);
  Atomics.store(views.ctrl, OMR_CTRL_SIGNAL, 0);
}

export function validateOmrCanaries(views) {
  const cu = views.ctrlU32;
  const gen = Atomics.load(cu, OMR_CTRL_GEN) >>> 0;
  const magic = Atomics.load(cu, OMR_CTRL_MAGIC) >>> 0;
  const cgen = Atomics.load(cu, OMR_CTRL_CANARY_GEN) >>> 0;
  return magic === OMR_RSAB_CANARY_MAGIC && cgen === ((gen ^ OMR_RSAB_CANARY_XOR) >>> 0);
}

export function publishOmrCommit(views, nextGen, utf8Bytes = null) {
  const cu = views.ctrlU32;
  const g = nextGen >>> 0;
  // Seqlock-style write-window guard: invalidate canary BEFORE mutating utf8Scratch / len
  // so a concurrent reader can never pass validateOmrCanaries() against the prior gen
  // while observing torn UTF-8 payload bytes.
  const prevGen = Atomics.load(cu, OMR_CTRL_GEN) >>> 0;
  Atomics.store(cu, OMR_CTRL_CANARY_GEN, (~(prevGen ^ OMR_RSAB_CANARY_XOR)) >>> 0);
  if (utf8Bytes !== null) {
    const n = Math.min(utf8Bytes.length, OMR_UTF8_MAX_BYTES);
    views.utf8Scratch.set(utf8Bytes.subarray(0, n), 0);
    Atomics.store(cu, OMR_CTRL_UTF8_LEN, n);
  }
  Atomics.store(cu, OMR_CTRL_GEN, g);
  Atomics.store(cu, OMR_CTRL_MAGIC, OMR_RSAB_CANARY_MAGIC);
  Atomics.store(cu, OMR_CTRL_CANARY_GEN, (g ^ OMR_RSAB_CANARY_XOR) >>> 0);
  Atomics.store(views.ctrl, OMR_CTRL_SIGNAL, 1);
  Atomics.notify(views.ctrl, OMR_CTRL_SIGNAL, 1);
}

export function pushSymRecord(views, rec8u32) {
  if (!rec8u32 || rec8u32.length !== OMR_SYM_STRIDE_U32) {
    throw new RangeError(`Expected ${OMR_SYM_STRIDE_U32} u32 words per symRing record`);
  }
  const cu = views.ctrlU32;
  const head = Atomics.load(cu, OMR_CTRL_RING_HEAD) >>> 0;
  const tail = Atomics.load(cu, OMR_CTRL_RING_TAIL) >>> 0;
  if (((head - tail) >>> 0) >= OMR_SYM_RING_CAP) {
    return false; // backpressure: ring full
  }
  const off = (head & OMR_SYM_RING_MASK) * OMR_SYM_STRIDE_U32;
  views.symRing.set(rec8u32, off);
  Atomics.store(cu, OMR_CTRL_RING_HEAD, (head + 1) >>> 0);
  return true;
}

export function drainSymRing(views, onRecord) {
  const cu = views.ctrlU32;
  let tail = Atomics.load(cu, OMR_CTRL_RING_TAIL) >>> 0;
  const head = Atomics.load(cu, OMR_CTRL_RING_HEAD) >>> 0;
  let drained = 0;
  const rec = new Uint32Array(OMR_SYM_STRIDE_U32);
  // Bounded by OMR_SYM_RING_CAP for guaranteed termination (BuildOp unbounded=0)
  while (((head - tail) >>> 0) > 0 && drained < OMR_SYM_RING_CAP) {
    const off = (tail & OMR_SYM_RING_MASK) * OMR_SYM_STRIDE_U32;
    rec.set(views.symRing.subarray(off, off + OMR_SYM_STRIDE_U32));
    tail = (tail + 1) >>> 0;
    drained++;
    onRecord(rec);
  }
  if (drained > 0) {
    Atomics.store(cu, OMR_CTRL_RING_TAIL, tail);
  }
  return drained;
}

// Pre-drain Atomics.store(0) wake step (Zero-rAF; caller uses Atomics.waitAsync)
export function consumeOmrSignal(binder, onRecord) {
  const views = binder.getViews();
  Atomics.store(views.ctrl, OMR_CTRL_SIGNAL, 0);
  const preGen = Atomics.load(views.ctrlU32, OMR_CTRL_GEN) >>> 0;
  if (!validateOmrCanaries(views)) {
    return { ok: false, reason: "canary_mismatch", drained: 0, text: "" };
  }
  const drained = drainSymRing(views, onRecord);
  const utf8Len = Atomics.load(views.ctrlU32, OMR_CTRL_UTF8_LEN) >>> 0;
  const text = utf8Len > 0 ? views.readUtf8(utf8Len) : "";
  const postGen = Atomics.load(views.ctrlU32, OMR_CTRL_GEN) >>> 0;
  if (postGen !== preGen || !validateOmrCanaries(views)) {
    return { ok: false, reason: "torn_post_drain", drained, text: "" };
  }
  return { ok: true, reason: "", drained, text, gen: postGen };
}

// Pure delegated HitIndex lookup: noteHits circle check BEFORE measureRects (zero DOM .note-hit circles)
export function hitTestPage(views, hitCount, pageIdx, sx, sy, measureRects = []) {
  if (!Number.isFinite(sx) || !Number.isFinite(sy)) return null;
  const hb = views.hitBounds;
  const hm = views.hitMeta;
  const n = Math.min(Math.max(0, hitCount | 0), hb.length >>> 2, hm.length >>> 1);
  let bestIdx = -1;
  let bestDist2 = Infinity;
  for (let i = 0; i < n; i++) {
    const o = i << 2;
    if ((hb[o + 3] | 0) !== pageIdx) continue;
    const dx = sx - hb[o];
    const dy = sy - hb[o + 1];
    const d2 = dx * dx + dy * dy;
    if (d2 <= hb[o + 2] && d2 < bestDist2) {
      bestDist2 = d2;
      bestIdx = i;
    }
  }
  if (bestIdx >= 0) {
    const mo = bestIdx << 1;
    return { kind: "note", idx: bestIdx, symId: hm[mo] >>> 0, flags: hm[mo + 1] >>> 0 };
  }
  for (let i = 0; i < measureRects.length; i++) {
    const mr = measureRects[i];
    if (
      mr.pageIdx === pageIdx &&
      sx >= mr.x &&
      sx <= mr.x + mr.w &&
      sy >= mr.y - 1.5 &&
      sy <= mr.y + mr.h + 1.5
    ) {
      return { kind: "measure", idx: i, measureIdx: mr.measureIdx ?? i, startBeat: mr.startBeat };
    }
  }
  return null;
}
