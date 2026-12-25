/**
 * SPDX-FileCopyrightText: 2026 Daniel White (1337farm)
 * SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
 * https://github.com/1337farm/licensing
 *
 * omr_wasm_bridge.mjs — Bridge wiring `#![no_std]` `omr_engine.wasm`
 * directly into the RSAB v1 Zero-rAF worker (`omr_worker_rsab.mjs`) over a
 * dynamic, collision-free two-zone linear memory arena packer
 * (`PersistentZone` + 64-byte `0xDEADBEEF` canary redzone + `TransientFrameZone`).
 *
 * Strictly pure typed-array ABI (zero per-frame heap allocations on hot paths,
 * zero hardcoded offset gaps, zero rAF, zero pixel coords emitted into `.urtext`,
 * isolated from `web/urtext_engine.wasm`).
 */

import {
  OMR_CTRL_GEN,
  OMR_RSAB_MIN_PAGES,
  createOmrSabViews,
  initOmrCtrl,
  publishOmrCommit,
  pushSymRecord,
} from "./omr_worker_rsab.mjs";

export const OMR_BASE_DUR_CODE = Object.freeze({
  0: 0, // breve
  1: 1,
  2: 2,
  4: 3,
  8: 4,
  16: 5,
  32: 6,
  64: 7,
  128: 8,
});

export const OMR_CAND_FLAG_IS_REST = 1 << 0;
export const OMR_CAND_FLAG_IN_SLUR = 1 << 1;

export const OMR_RES_FLAG_METER_CLOSED = 1 << 0;
export const OMR_RES_FLAG_CADENZA_FALLBACK = 1 << 1;
export const OMR_RES_FLAG_ANACRUSIS_USED = 1 << 2;

export const OMR_CAND_STRIDE_BYTES = 32;
export const OMR_RESULT_STRIDE_BYTES = 40;

export const TIER2A_IN_BYTES = 64 * 48 * 2; // 6,144 B (64x48x2 INT8, 1 sp = 8 px)
export const TIER2A_NUM_CLASSES = 32;
export const TIER2A_CLASSES = Object.freeze([
  "clef_treble", "clef_bass", "clef_alto", "clef_tenor",
  "acc_#", "acc_b", "acc_n", "acc_##", "acc_bb",
  "nh_solid", "nh_half", "nh_whole",
  "rest_1_2", "rest_4", "rest_8", "rest_16_plus",
  "flag_8", "flag_16", "flag_32_plus",
  "digit_2", "digit_3", "digit_4", "digit_6", "digit_8", "time_C",
  "dyn_p", "dyn_f", "dyn_mp_mf", "dyn_pp_ff",
  "NONE_DUST_STAFF", "TEXT_LYRIC", "OTHER_SYMBOL",
]);
export const TIER2A_HARD_NEG_START = 29; // 29=NONE_DUST_STAFF, 30=TEXT_LYRIC

export const ARENA_SIMD_ALIGN = 16;
export const ARENA_CANARY_WORDS = 16;
export const ARENA_CANARY_BYTES = ARENA_CANARY_WORDS * 4; // 64 bytes
export const ARENA_CANARY_SENTINEL = 0xdeadbeef >>> 0;
export const ARENA_GROW_TAIL_PAD = 4096;

const alignUp = (offset, align = ARENA_SIMD_ALIGN) => {
  const a = align < ARENA_SIMD_ALIGN ? ARENA_SIMD_ALIGN : align;
  if ((a & (a - 1)) !== 0) {
    throw new RangeError(`Arena alignment must be a power of two, got ${a}`);
  }
  const rem = offset % a;
  return rem === 0 ? offset : offset + (a - rem);
};

const align16 = (x) => alignUp(x, ARENA_SIMD_ALIGN);

/**
 * Dynamic Zero-Collision Two-Zone Linear Memory Arena Packer
 * (mirrors `examples/urtext-studio-wasm/src/wasm_arena_packer_core.rt`):
 *
 *   [arenaBase .. persistentCursor)   -> Persistent Zone (model weights, static slabs)
 *   [canaryBase .. canaryBase + 64)   -> 64-byte `0xDEADBEEF` sentinel redzone
 *   [transientBase .. transientCursor)-> Per-call Transient Scratch Frame (reset in `finally`)
 *
 * Guarantees:
 *   1. Zero hardcoded offset gaps: `transientBase = align16(align16(persistentCursor) + 64)`.
 *   2. Single upfront `memory.grow()` outside all loops (BuildOp `mem_grow_loop = 0`).
 *   3. All TypedArray/DataView views are materialized strictly AFTER `commitCapacity()`.
 *   4. Fail-closed canary verification on every frame completion & persistent inference.
 */
export function createLinearArenaPacker(memory, rawArenaBase) {
  const arenaBase = align16(rawArenaBase >>> 0);
  let persistentCursor = arenaBase;
  let canaryBase = arenaBase;
  let transientBase = align16(canaryBase + ARENA_CANARY_BYTES);
  let transientCursor = transientBase;
  let transientHighWater = transientBase;
  let frameActive = false;
  let canaryArmed = false;
  let persistentAllocs = 0;
  let transientFrames = 0;

  // Single upfront growth check (never inside a loop -> BuildOp mem_grow_loop=0).
  function ensureCapacity(totalNeeded) {
    if (totalNeeded > memory.buffer.byteLength) {
      const pages = Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536);
      memory.grow(pages);
    }
  }

  function stampCanary() {
    ensureCapacity(align16(transientBase) + ARENA_GROW_TAIL_PAD);
    const view = new Uint32Array(memory.buffer, canaryBase, ARENA_CANARY_WORDS);
    view.fill(ARENA_CANARY_SENTINEL);
    canaryArmed = true;
  }

  function verifyCanary() {
    if (!canaryArmed) return true;
    if (canaryBase + ARENA_CANARY_BYTES > memory.buffer.byteLength) {
      throw new Error(`WASM arena canary range [${canaryBase}, ${canaryBase + ARENA_CANARY_BYTES}) out of bounds`);
    }
    const view = new Uint32Array(memory.buffer, canaryBase, ARENA_CANARY_WORDS);
    for (let i = 0; i < ARENA_CANARY_WORDS; i += 1) {
      if (view[i] !== ARENA_CANARY_SENTINEL) {
        throw new Error(
          `WASM linear-memory arena canary corrupted at word ${i} ` +
          `(offset=${canaryBase + i * 4}, got=0x${(view[i] >>> 0).toString(16)}, expected=0xdeadbeef)`,
        );
      }
    }
    return true;
  }

  return {
    allocPersistent(bytes, align = ARENA_SIMD_ALIGN) {
      if (frameActive) {
        throw new Error("Cannot allocate persistent memory while a transient frame is active");
      }
      const len = bytes >>> 0;
      const ptr = alignUp(persistentCursor, align);
      persistentCursor = ptr + len;
      canaryBase = align16(persistentCursor);
      transientBase = align16(canaryBase + ARENA_CANARY_BYTES);
      transientCursor = transientBase;
      if (transientHighWater < transientBase) {
        transientHighWater = transientBase;
      }
      canaryArmed = false;
      persistentAllocs += 1;
      return ptr;
    },

    commitPersistent() {
      if (frameActive) {
        throw new Error("Cannot commit persistent zone while a transient frame is active");
      }
      stampCanary();
      return memory.buffer;
    },

    resetPersistent() {
      if (frameActive) {
        throw new Error("Cannot reset persistent zone while a transient frame is active");
      }
      persistentCursor = arenaBase;
      canaryBase = arenaBase;
      transientBase = align16(canaryBase + ARENA_CANARY_BYTES);
      transientCursor = transientBase;
      persistentAllocs = 0;
      canaryArmed = false;
      if (memory.buffer.byteLength >= transientBase) {
        stampCanary();
      }
    },

    beginFrame() {
      if (frameActive) {
        throw new Error("Reentrant transient frame detected; close prior frame before beginFrame()");
      }
      frameActive = true;
      transientCursor = transientBase;
      let committed = false;

      return {
        alloc(bytes, align = ARENA_SIMD_ALIGN) {
          if (!frameActive) {
            throw new Error("Cannot allocate from a closed transient frame");
          }
          if (committed) {
            throw new Error("Cannot allocate after commitCapacity(); declare all frame buffers before committing");
          }
          const len = bytes >>> 0;
          const ptr = alignUp(transientCursor, align);
          transientCursor = ptr + len;
          if (transientHighWater < transientCursor) {
            transientHighWater = transientCursor;
          }
          return ptr;
        },

        commitCapacity() {
          if (!frameActive) {
            throw new Error("Cannot commitCapacity() on a closed transient frame");
          }
          const needed = align16(Math.max(transientCursor, transientBase)) + ARENA_GROW_TAIL_PAD;
          ensureCapacity(needed);
          if (!canaryArmed) {
            stampCanary();
          } else {
            verifyCanary();
          }
          committed = true;
          return memory.buffer;
        },

        end() {
          if (!frameActive) return;
          let canaryErr = null;
          try {
            if (committed) {
              verifyCanary();
            }
          } catch (err) {
            canaryErr = err;
          } finally {
            transientCursor = transientBase;
            frameActive = false;
            transientFrames += 1;
          }
          if (canaryErr !== null) {
            throw canaryErr;
          }
        },
      };
    },

    verifyCanary,

    getStats() {
      return {
        arenaBase,
        persistentCursor,
        persistentBytes: persistentCursor - arenaBase,
        canaryBase,
        canaryBytes: ARENA_CANARY_BYTES,
        canaryArmed,
        transientBase,
        transientCursor,
        transientHighWater,
        frameActive,
        persistentAllocs,
        transientFrames,
        memoryBytes: memory.buffer.byteLength,
        disjoint:
          arenaBase <= persistentCursor &&
          persistentCursor <= canaryBase &&
          canaryBase + ARENA_CANARY_BYTES <= transientBase &&
          transientBase <= transientCursor,
      };
    },
  };
}

const PITCH_TO_SEMITONE = Object.freeze([0, 2, 4, 5, 7, 9, 11]);
const ACC_TO_SEMITONE = Object.freeze([0, 1, -1, 0, 2, -2, 2]);

/**
 * Compute MIDI pitch from diatonic fields (deterministic, integer-only).
 */
export function diatonicToMidi(pitchLetter, octave, effAcc) {
  const base = PITCH_TO_SEMITONE[pitchLetter] ?? 0;
  const shift = ACC_TO_SEMITONE[effAcc] ?? 0;
  return ((octave + 1) * 12 + base + shift) & 0x7f;
}

/**
 * Pack a single `wfst::CandidateEvent` (`#[repr(C)]`, 32 bytes) into `dv`.
 */
export function writeCandidateEvent(dv, byteOffset, c) {
  dv.setUint16(byteOffset + 0, c.staffIndex ?? 0, true);
  dv.setUint16(byteOffset + 2, c.voiceIndex ?? 0, true);
  dv.setUint32(byteOffset + 4, c.col >>> 0, true);
  const durCode = OMR_BASE_DUR_CODE[c.baseDur] ?? (c.baseDurCode ?? 3);
  dv.setUint8(byteOffset + 8, durCode);
  dv.setUint8(byteOffset + 9, c.dotCount ?? 0);
  dv.setUint8(byteOffset + 10, c.pitchLetter ?? 0);
  dv.setInt8(byteOffset + 11, c.octave ?? 4);
  dv.setUint8(byteOffset + 12, c.accidental ?? 0);
  dv.setUint8(byteOffset + 13, c.notehead ?? 0);
  let flags = 0;
  if (c.isRest) flags |= OMR_CAND_FLAG_IS_REST;
  if (c.inSlur) flags |= OMR_CAND_FLAG_IN_SLUR;
  dv.setUint8(byteOffset + 14, flags);
  dv.setUint8(byteOffset + 15, 0);
  dv.setUint16(byteOffset + 16, c.tupletNum ?? 0, true);
  dv.setUint16(byteOffset + 18, c.tupletDen ?? 0, true);
  dv.setUint32(byteOffset + 20, 0, true);
  dv.setFloat64(byteOffset + 24, c.logProb ?? -0.05, true);
}

/**
 * Instantiate `omr_engine.wasm` with a dynamic two-zone collision-free arena
 * placed strictly past `__heap_base` and bind an isolated 6-page RSAB v1 arena.
 */
export async function createOmrWasmSession(wasmBytes, opts = {}) {
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  const exports = instance.exports;
  const memory = exports.memory;
  const moduleHeapBase = align16(
    exports.__heap_base ? (exports.__heap_base.value >>> 0) : memory.buffer.byteLength,
  );
  const scratchBase = align16(opts.scratchBase ?? moduleHeapBase) >>> 0;
  const arena = createLinearArenaPacker(memory, scratchBase);
  let tier2aState = null;

  const sab = opts.sab ?? new SharedArrayBuffer(OMR_RSAB_MIN_PAGES * 65536);
  const rsabBinder = createOmrSabViews(sab);
  const rsabViews = rsabBinder.getViews();
  initOmrCtrl(rsabViews);

  return {
    exports,
    memory,
    scratchBase,
    arena,
    sab,
    rsabBinder,
    rsabViews,

    getArenaStats() {
      return arena.getStats();
    },

    /**
     * Load a 16-byte-aligned Tier-2a INT8 `.safetensors` buffer into the
     * dynamically packed Persistent Zone (zero hardcoded offset gaps; transient
     * calls are automatically placed strictly past the 64-byte canary redzone).
     */
    loadTier2aModel(modelBytes) {
      if (typeof exports.omr_tier2a_infer_crop !== "function") {
        throw new Error("omr_engine.wasm missing omr_tier2a_infer_crop export");
      }
      const bytes = modelBytes instanceof Uint8Array ? modelBytes : new Uint8Array(modelBytes);
      const arenaBytes = exports.omr_tier2a_infer_arena_bytes() >>> 0;

      arena.resetPersistent();
      const cropPtr = arena.allocPersistent(TIER2A_IN_BYTES, 16);
      const stPtr = arena.allocPersistent(bytes.byteLength, 16);
      const arenaPtr = arena.allocPersistent(arenaBytes, 16);
      const logitsPtr = arena.allocPersistent(TIER2A_NUM_CLASSES * 4, 16);
      const buf = arena.commitPersistent();

      new Uint8Array(buf, stPtr, bytes.byteLength).set(bytes);
      tier2aState = {
        cropPtr,
        stPtr,
        stLen: bytes.byteLength >>> 0,
        arenaPtr,
        arenaBytes,
        logitsPtr,
      };
      return { modelBytes: bytes.byteLength, arenaBytes };
    },

    /**
     * Run live zero-alloc Tier-2a SIMD128 inference on one 64x48x2 INT8 crop.
     */
    inferTier2aCrop(cropI8) {
      if (tier2aState === null) {
        throw new Error("Tier-2a model not loaded; call loadTier2aModel() first");
      }
      if (!cropI8 || cropI8.length !== TIER2A_IN_BYTES) {
        throw new RangeError(`Expected ${TIER2A_IN_BYTES}-byte Int8Array crop`);
      }
      const { cropPtr, stPtr, stLen, arenaPtr, arenaBytes, logitsPtr } = tier2aState;
      new Int8Array(memory.buffer, cropPtr, TIER2A_IN_BYTES).set(cropI8);
      const cls = exports.omr_tier2a_infer_crop(
        cropPtr,
        stPtr,
        stLen,
        arenaPtr,
        arenaBytes,
        logitsPtr,
      );
      arena.verifyCanary();
      if (cls < 0 || cls >= TIER2A_NUM_CLASSES) {
        throw new Error(`omr_tier2a_infer_crop failed with code ${cls}`);
      }
      const logits = new Float32Array(TIER2A_NUM_CLASSES);
      logits.set(new Float32Array(memory.buffer, logitsPtr, TIER2A_NUM_CLASSES));
      return {
        classIndex: cls,
        className: TIER2A_CLASSES[cls],
        maxLogit: logits[cls],
        isHardNegative: cls === 29 || cls === 30,
        logits,
      };
    },

    /**
     * Read a 64x48x2 INT8 crop directly from the RSAB v1 `imgTileIn` slot
     * (256 KiB shared tile buffer) and classify it with Tier-2a WASM SIMD128.
     */
    inferTier2aFromRsabTile(byteOffset = 0) {
      const off = byteOffset >>> 0;
      if (off + TIER2A_IN_BYTES > rsabViews.imgTileIn.byteLength) {
        throw new RangeError("RSAB imgTileIn crop offset out of bounds");
      }
      const view = new Int8Array(
        rsabViews.imgTileIn.buffer,
        rsabViews.imgTileIn.byteOffset + off,
        TIER2A_IN_BYTES,
      );
      return this.inferTier2aCrop(view);
    },

    /**
     * Extract and classify a batch of `(cx, cy)` candidate crops from a grayscale
     * `u8` tile stored in RSAB v1 `imgTileIn` in a single WASM SIMD128 call.
     */
    extractAndInferTier2aBatch({
      imgW,
      imgH,
      staffY0,
      staffSpacePx,
      centersXy,
      tileByteOffset = 0,
    }) {
      if (tier2aState === null) {
        throw new Error("Tier-2a model not loaded; call loadTier2aModel() first");
      }
      if (typeof exports.omr_tier2a_extract_and_infer_batch !== "function") {
        throw new Error("omr_engine.wasm missing omr_tier2a_extract_and_infer_batch export");
      }
      const w = imgW >>> 0;
      const h = imgH >>> 0;
      const imgBytes = w * h;
      const off = tileByteOffset >>> 0;
      if (off + imgBytes > rsabViews.imgTileIn.byteLength) {
        throw new RangeError("RSAB imgTileIn image slice out of bounds");
      }
      const n = (centersXy.length >>> 1) >>> 0;
      const { cropPtr, stPtr, stLen, arenaPtr, arenaBytes } = tier2aState;

      const frame = arena.beginFrame();
      try {
        const imgPtr = frame.alloc(imgBytes, 16);
        const centersPtr = frame.alloc(n * 8, 16);
        const outClsPtr = frame.alloc(n, 16);
        const outConfPtr = frame.alloc(n * 4, 16);
        const buf = frame.commitCapacity();

        new Uint8Array(buf, imgPtr, imgBytes).set(
          rsabViews.imgTileIn.subarray(off, off + imgBytes),
        );
        const cView = new Float32Array(buf, centersPtr, n * 2);
        for (let i = 0; i < n * 2; i += 1) cView[i] = centersXy[i];

        const rc = exports.omr_tier2a_extract_and_infer_batch(
          imgPtr,
          w,
          h,
          staffY0,
          staffSpacePx,
          centersPtr,
          n,
          stPtr,
          stLen,
          cropPtr,
          arenaPtr,
          arenaBytes,
          outClsPtr,
          outConfPtr,
        );
        if (rc !== n) {
          throw new Error(`omr_tier2a_extract_and_infer_batch failed with code ${rc}`);
        }

        const clsArr = new Uint8Array(memory.buffer, outClsPtr, n);
        const confArr = new Float32Array(memory.buffer, outConfPtr, n);
        const results = [];
        for (let i = 0; i < n; i += 1) {
          const ci = clsArr[i];
          results.push({
            classIndex: ci,
            className: TIER2A_CLASSES[ci],
            maxLogit: confArr[i],
            isHardNegative: ci === 29 || ci === 30,
          });
        }
        return results;
      } finally {
        frame.end();
      }
    },

    ticksPerWhole() {
      return exports.omr_ticks_per_whole() >>> 0;
    },

    recommendStripCols(numStaves) {
      return exports.omr_recommend_strip_cols(numStaves >>> 0) >>> 0;
    },

    convnextStripArenaBytes(numStaves, stripCols, haloCols = 3, pw1DtypeBytes = 1) {
      return exports.omr_convnext_strip_arena_bytes(
        numStaves >>> 0,
        stripCols >>> 0,
        haloCols >>> 0,
        pw1DtypeBytes >>> 0,
      ) >>> 0;
    },

    /**
     * Zero-collision wrapper around `omr_find_zoom_windows`.
     */
    findZoomWindows(entropies, threshold = 1.65, innerCore = 12, maxOut = 32) {
      const n = entropies.length >>> 0;
      const cap = maxOut >>> 0;
      const frame = arena.beginFrame();
      try {
        const entPtr = frame.alloc(n * 8, 16);
        const outPtr = frame.alloc(cap * 4, 16);
        const buf = frame.commitCapacity();

        const f64 = new Float64Array(buf, entPtr, n);
        for (let i = 0; i < n; i += 1) f64[i] = entropies[i];
        const count = exports.omr_find_zoom_windows(entPtr, n, threshold, innerCore, outPtr, cap);
        if (count < 0) {
          throw new Error(`omr_find_zoom_windows failed with code ${count}`);
        }
        const out = new Uint32Array(memory.buffer, outPtr, count);
        return Array.from(out);
      } finally {
        frame.end();
      }
    },

    /**
     * Decode one measure via `omr_wfst_decode_measure` and optionally emit
     * relational symbol records into the RSAB v1 SPSC `symRing`.
     */
    decodeMeasure({
      slotOffsets,
      candidates,
      staffIdx = 0,
      measureIdx = 0,
      voiceIdx = 0,
      meterNum = 4,
      meterDen = 4,
      keySig = [0, 0, 0, 0, 0, 0, 0],
      publishToRsab = false,
      utf8Payload = null,
    }) {
      const numSlots = slotOffsets.length - 1;
      const numCands = candidates.length;
      const outCap = Math.max(8, numSlots);

      let result;
      let chosenIndices;
      let effAcc;
      let courtesy;

      const frame = arena.beginFrame();
      try {
        const slotPtr = frame.alloc((numSlots + 1) * 4, 16);
        const candsPtr = frame.alloc(numCands * OMR_CAND_STRIDE_BYTES, 16);
        const ksPtr = frame.alloc(7, 16);
        const resPtr = frame.alloc(OMR_RESULT_STRIDE_BYTES, 16);
        const idxPtr = frame.alloc(outCap * 4, 16);
        const effPtr = frame.alloc(outCap, 16);
        const crtPtr = frame.alloc(outCap, 16);
        const buf = frame.commitCapacity();

        const slotView = new Uint32Array(buf, slotPtr, numSlots + 1);
        for (let i = 0; i <= numSlots; i += 1) slotView[i] = slotOffsets[i] >>> 0;

        const dv = new DataView(buf);
        for (let i = 0; i < numCands; i += 1) {
          writeCandidateEvent(dv, candsPtr + i * OMR_CAND_STRIDE_BYTES, candidates[i]);
        }

        const ksView = new Uint8Array(buf, ksPtr, 7);
        for (let i = 0; i < 7; i += 1) ksView[i] = keySig[i] & 0xff;

        const rc = exports.omr_wfst_decode_measure(
          slotPtr,
          numSlots,
          candsPtr,
          numCands,
          staffIdx >>> 0,
          measureIdx >>> 0,
          voiceIdx >>> 0,
          meterNum >>> 0,
          meterDen >>> 0,
          ksPtr,
          0, // NULL => WfstConfig::default_omr64m()
          resPtr,
          idxPtr,
          effPtr,
          crtPtr,
          outCap >>> 0,
        );
        if (rc !== 0) {
          throw new Error(`omr_wfst_decode_measure failed with code ${rc}`);
        }

        const rd = new DataView(memory.buffer);
        const flags = rd.getUint32(resPtr + 24, true);
        result = {
          staffIndex: rd.getUint32(resPtr + 0, true),
          measureIndex: rd.getUint32(resPtr + 4, true),
          voiceIndex: rd.getUint32(resPtr + 8, true),
          totalTicks: rd.getUint32(resPtr + 12, true),
          expectedTicks: rd.getUint32(resPtr + 16, true),
          eventCount: rd.getUint32(resPtr + 20, true),
          flags,
          marginNats: rd.getFloat64(resPtr + 32, true),
          meterClosed: (flags & OMR_RES_FLAG_METER_CLOSED) !== 0,
          cadenzaFallback: (flags & OMR_RES_FLAG_CADENZA_FALLBACK) !== 0,
          anacrusisUsed: (flags & OMR_RES_FLAG_ANACRUSIS_USED) !== 0,
        };

        chosenIndices = Array.from(new Uint32Array(memory.buffer, idxPtr, result.eventCount));
        effAcc = Array.from(new Uint8Array(memory.buffer, effPtr, result.eventCount));
        courtesy = Array.from(new Uint8Array(memory.buffer, crtPtr, result.eventCount));
      } finally {
        frame.end();
      }

      let publishedGen = null;
      if (publishToRsab) {
        for (let i = 0; i < result.eventCount; i += 1) {
          const ci = chosenIndices[i];
          const c = candidates[ci];
          const pitchMidi = c.isRest ? 0 : diatonicToMidi(c.pitchLetter ?? 0, c.octave ?? 4, effAcc[i]);
          const durCode = OMR_BASE_DUR_CODE[c.baseDur] ?? (c.baseDurCode ?? 3);
          const durFlags = (durCode & 0x0f) | (((c.dotCount ?? 0) & 0x03) << 4) | (c.isRest ? 0x80 : 0);
          const confU16 = Math.max(0, Math.min(65535, Math.round(Math.exp(c.logProb ?? -0.05) * 65535)));
          const tickU32 = (result.totalTicks >>> 0);
          const ok = pushSymRecord(rsabViews, [
            i + 1,
            result.staffIndex,
            result.measureIndex,
            result.voiceIndex,
            tickU32,
            pitchMidi,
            durFlags,
            confU16,
          ]);
          if (!ok) {
            throw new Error("RSAB symRing overflow while publishing decoded measure");
          }
        }
        const curGen = Atomics.load(rsabViews.ctrlU32, OMR_CTRL_GEN) >>> 0;
        publishedGen = (curGen + 1) >>> 0;
        publishOmrCommit(rsabViews, publishedGen, utf8Payload);
      }

      return { ...result, chosenIndices, effAcc, courtesy, publishedGen };
    },

    /**
     * Stage 0 single-pass clamped Lanczos-3 backward resample (zero Gibbs ringing).
     */
    stage0ResampleLanczos3Clamped(srcU8, srcW, srcH, mapX, mapY, dstW, dstH) {
      if (typeof exports.omr_stage0_resample_lanczos3_u8 !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_resample_lanczos3_u8 export");
      }
      const sw = srcW >>> 0;
      const sh = srcH >>> 0;
      const dw = dstW >>> 0;
      const dh = dstH >>> 0;
      const srcLen = sw * sh;
      const dstLen = dw * dh;

      const frame = arena.beginFrame();
      try {
        const srcPtr = frame.alloc(srcLen, 16);
        const mxPtr = frame.alloc(dstLen * 4, 16);
        const myPtr = frame.alloc(dstLen * 4, 16);
        const dstPtr = frame.alloc(dstLen, 16);
        const buf = frame.commitCapacity();

        new Uint8Array(buf, srcPtr, srcLen).set(srcU8);
        new Float32Array(buf, mxPtr, dstLen).set(mapX);
        new Float32Array(buf, myPtr, dstLen).set(mapY);
        const rc = exports.omr_stage0_resample_lanczos3_u8(srcPtr, sw, sh, mxPtr, myPtr, dstPtr, dw, dh);
        if (rc !== 0) {
          throw new Error(`omr_stage0_resample_lanczos3_u8 failed with code ${rc}`);
        }
        const out = new Uint8Array(dstLen);
        out.set(new Uint8Array(memory.buffer, dstPtr, dstLen));
        return out;
      } finally {
        frame.end();
      }
    },

    /**
     * Stage 0 lossless dihedral permutation (`mode`: 0=id, 1=rot180, 2=flip_h, 3=flip_v).
     */
    stage0PermuteDihedral(srcU8, w, h, mode) {
      if (typeof exports.omr_stage0_permute_dihedral_u8 !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_permute_dihedral_u8 export");
      }
      const ww = w >>> 0;
      const hh = h >>> 0;
      const n = ww * hh;

      const frame = arena.beginFrame();
      try {
        const srcPtr = frame.alloc(n, 16);
        const dstPtr = frame.alloc(n, 16);
        const buf = frame.commitCapacity();

        new Uint8Array(buf, srcPtr, n).set(srcU8);
        const rc = exports.omr_stage0_permute_dihedral_u8(srcPtr, dstPtr, ww, hh, mode >>> 0);
        if (rc !== 0) {
          throw new Error(`omr_stage0_permute_dihedral_u8 failed with code ${rc}`);
        }
        const out = new Uint8Array(n);
        out.set(new Uint8Array(memory.buffer, dstPtr, n));
        return out;
      } finally {
        frame.end();
      }
    },

    /**
     * Stage 0 soft-knee cubic Hermite verso bleed-through lift (256-entry stack LUT).
     */
    stage0BleedLiftHermite(inkU8, tauLo, tauHi) {
      if (typeof exports.omr_stage0_bleed_lift_u8 !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_bleed_lift_u8 export");
      }
      const n = inkU8.length >>> 0;

      const frame = arena.beginFrame();
      try {
        const ptr = frame.alloc(n, 16);
        const buf = frame.commitCapacity();

        new Uint8Array(buf, ptr, n).set(inkU8);
        exports.omr_stage0_bleed_lift_u8(ptr, n, tauLo, tauHi);
        const out = new Uint8Array(n);
        out.set(new Uint8Array(memory.buffer, ptr, n));
        return out;
      } finally {
        frame.end();
      }
    },

    /**
     * Stage 0 zero-mean 5-line periodic comb scorer over a Float32Array projection.
     */
    stage0Score5LineComb(projF32, sp) {
      if (typeof exports.omr_stage0_score_5line_comb !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_score_5line_comb export");
      }
      const n = projF32.length >>> 0;

      const frame = arena.beginFrame();
      try {
        const ptr = frame.alloc(n * 4, 16);
        const buf = frame.commitCapacity();

        new Float32Array(buf, ptr, n).set(projF32);
        return exports.omr_stage0_score_5line_comb(ptr, n, sp >>> 0);
      } finally {
        frame.end();
      }
    },

    /**
     * Stage 0 iterative RDP polyline simplification in staff-relative (`sp`) units.
     */
    stage0TracePolylineRdp(xsF32, ysF32, epsSp = 0.08) {
      if (typeof exports.omr_stage0_trace_polyline_rdp !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_trace_polyline_rdp export");
      }
      const n = xsF32.length >>> 0;

      const frame = arena.beginFrame();
      try {
        const xPtr = frame.alloc(n * 4, 16);
        const yPtr = frame.alloc(n * 4, 16);
        const kPtr = frame.alloc(n, 16);
        const buf = frame.commitCapacity();

        new Float32Array(buf, xPtr, n).set(xsF32);
        new Float32Array(buf, yPtr, n).set(ysF32);
        const kept = exports.omr_stage0_trace_polyline_rdp(xPtr, yPtr, n, epsSp, kPtr) >>> 0;
        const keepMask = new Uint8Array(n);
        keepMask.set(new Uint8Array(memory.buffer, kPtr, n));
        return { kept, keepMask };
      } finally {
        frame.end();
      }
    },

    /**
     * Stage 0 staff-relative (`sp`) stroke classifier (0=unknown..6=dot).
     */
    stage0ClassifyStroke(widthSp, heightSp, areaSp2, sagittaRatio, fillRatio) {
      if (typeof exports.omr_stage0_classify_stroke !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_classify_stroke export");
      }
      return exports.omr_stage0_classify_stroke(widthSp, heightSp, areaSp2, sagittaRatio, fillRatio) >>> 0;
    },

    /**
     * Canonicalize an `imgW x imgH` soft-ink `u8` tile directly in RSAB v1 `imgTileIn`:
     * applies Hermite verso bleed lift + optional dihedral permutation in place and returns
     * the 5-line comb score at `sp` (ready for `extractAndInferTier2aBatch`).
     */
    stage0CanonicalizeRsabTile({
      imgW,
      imgH,
      sp,
      tauLo = 2.0,
      tauHi = 45.0,
      dihedralMode = 0,
      tileByteOffset = 0,
    }) {
      const w = imgW >>> 0;
      const h = imgH >>> 0;
      const n = w * h;
      const off = tileByteOffset >>> 0;
      if (off + n > rsabViews.imgTileIn.byteLength) {
        throw new RangeError("RSAB imgTileIn tile slice out of bounds");
      }
      let tile = rsabViews.imgTileIn.subarray(off, off + n);
      tile = this.stage0BleedLiftHermite(tile, tauLo, tauHi);
      if ((dihedralMode >>> 0) !== 0) {
        tile = this.stage0PermuteDihedral(tile, w, h, dihedralMode >>> 0);
      }
      rsabViews.imgTileIn.set(tile, off);
      // Compute row-mean horizontal projection for 5-line comb verification
      const proj = new Float32Array(h);
      const invW = w > 0 ? 1.0 / w : 0.0;
      for (let y = 0; y < h; y += 1) {
        let sum = 0;
        const rowBase = y * w;
        for (let x = 0; x < w; x += 1) sum += tile[rowBase + x];
        proj[y] = sum * invW;
      }
      const combScore = this.stage0Score5LineComb(proj, sp >>> 0);
      return { combScore, bytesProcessed: n };
    },

    /**
     * Fused `#![no_std]` WASM single-pass affine (scale + inverse cv2 rotation) + 1D vertical
     * curl -> clamped Lanczos-3 warp with zero `map_x`/`map_y` buffers.
     */
    stage0WarpAffineCurl({
      srcU8,
      srcW,
      srcH,
      dstW = srcW,
      dstH = srcH,
      scale = 1.0,
      rotDeg = 0.0,
      curlDyF32 = null,
      borderVal = 0,
    }) {
      if (typeof exports.omr_stage0_warp_affine_curl_u8 !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_warp_affine_curl_u8 export");
      }
      const sw = srcW >>> 0;
      const sh = srcH >>> 0;
      const dw = dstW >>> 0;
      const dh = dstH >>> 0;
      const srcLen = sw * sh;
      const dstLen = dw * dh;
      const curlLen = curlDyF32 ? (curlDyF32.length >>> 0) : 0;

      const frame = arena.beginFrame();
      try {
        const srcPtr = frame.alloc(srcLen, 16);
        const dstPtr = frame.alloc(dstLen, 16);
        const curlPtr = curlLen > 0 ? frame.alloc(curlLen * 4, 16) : 0;
        const buf = frame.commitCapacity();

        new Uint8Array(buf, srcPtr, srcLen).set(srcU8);
        if (curlLen > 0) {
          new Float32Array(buf, curlPtr, curlLen).set(curlDyF32);
        }
        const rc = exports.omr_stage0_warp_affine_curl_u8(
          srcPtr, sw, sh, dstPtr, dw, dh, scale, rotDeg, curlPtr, curlLen, borderVal & 0xff,
        );
        if (rc !== 0) {
          throw new Error(`omr_stage0_warp_affine_curl_u8 failed with code ${rc}`);
        }
        const out = new Uint8Array(dstLen);
        out.set(new Uint8Array(memory.buffer, dstPtr, dstLen));
        return out;
      } finally {
        frame.end();
      }
    },

    /**
     * End-to-End RSAB v1 Zero-rAF OMR Tile Pipeline (Wave 29 Consensus):
     * Stage 0 (optional fused affine+curl warp + Hermite bleed lift + dihedral + 5-line comb)
     * -> blank-tile early exit -> Tier-2a SIMD128 batch -> strict lane & hard-negative filter
     * -> WFST exact 26,880-tick decode -> atomic RSAB v1 `symRing` + zero-px `.urtext` commit.
     */
    runOmrTilePipelineOnRsab({
      imgW,
      imgH,
      sp,
      staffY0,
      centersXy,
      rotDeg = 0.0,
      scale = 1.0,
      curlDyF32 = null,
      dihedralMode = 0,
      tauLo = 2.0,
      tauHi = 45.0,
      minComb = 20.0,
      minConf = 0.25,
      staffIdx = 0,
      measureIdx = 0,
      voiceIdx = 0,
      isPickup = false,
      meterNum = 4,
      meterDen = 4,
      keySig = new Uint8Array(7),
      tileByteOffset = 0,
    }) {
      const w = imgW >>> 0;
      const h = imgH >>> 0;
      const n = w * h;
      const off = tileByteOffset >>> 0;
      if (off + n > rsabViews.imgTileIn.byteLength) {
        throw new RangeError("RSAB imgTileIn tile slice out of bounds");
      }

      // 1. Optional fused WASM affine+curl warp in place on RSAB imgTileIn
      if (Math.abs(rotDeg) >= 0.08 || Math.abs(scale - 1.0) >= 1e-4 || (curlDyF32 && curlDyF32.length > 0)) {
        const warped = this.stage0WarpAffineCurl({
          srcU8: rsabViews.imgTileIn.subarray(off, off + n),
          srcW: w,
          srcH: h,
          dstW: w,
          dstH: h,
          scale,
          rotDeg,
          curlDyF32,
          borderVal: 0,
        });
        rsabViews.imgTileIn.set(warped, off);
      }

      // 2. Hermite bleed lift + optional dihedral permutation + 5-line comb score
      const { combScore } = this.stage0CanonicalizeRsabTile({
        imgW: w,
        imgH: h,
        sp,
        tauLo,
        tauHi,
        dihedralMode,
        tileByteOffset: off,
      });

      const displayMeasureNumber = isPickup ? (measureIdx >>> 0) : ((measureIdx >>> 0) + 1);
      const curGen = Atomics.load(rsabViews.ctrlU32, OMR_CTRL_GEN) >>> 0;

      // 3. Blank-tile early exit (preserves RSAB canaries & advances GEN so consumer never deadlocks)
      if (!Number.isFinite(combScore) || combScore < minComb) {
        const nextGen = (curGen + 1) >>> 0;
        publishOmrCommit(rsabViews, nextGen, new Uint8Array(0));
        return {
          status: "SKIPPED_LOW_COMB",
          combScore,
          emitted: 0,
          droppedHardNeg: 0,
          displayMeasureNumber,
          urtext: "",
          publishedGen: nextGen,
        };
      }

      // 4. Tier-2a SIMD128 batch extraction & inference directly from canonicalized RSAB tile
      const batch = this.extractAndInferTier2aBatch({
        imgW: w,
        imgH: h,
        staffY0,
        staffSpacePx: sp,
        centersXy,
        tileByteOffset: off,
      });

      // 5. Strict 32-class lane filter (only rhythmic classes 9..=15 enter WFST; 29/30 dropped)
      const RHYTHMIC_MAP = {
        9: { baseDur: 4, isRest: false },
        10: { baseDur: 2, isRest: false },
        11: { baseDur: 1, isRest: false },
        12: { baseDur: 2, isRest: true },
        13: { baseDur: 4, isRest: true },
        14: { baseDur: 8, isRest: true },
        15: { baseDur: 16, isRest: true },
      };
      const candidates = [];
      let droppedHardNeg = 0;
      let droppedNonRhythmic = 0;
      const limit = Math.min(batch.length, 256);
      for (let i = 0; i < limit; i += 1) {
        const det = batch[i];
        if (det.isHardNegative) {
          droppedHardNeg += 1;
          continue;
        }
        const conf = Number.isFinite(det.confidence)
          ? det.confidence
          : (Number.isFinite(det.maxLogit) ? (1.0 / (1.0 + Math.exp(-det.maxLogit / 64.0))) : 0.0);
        if (!Number.isFinite(conf) || conf < minConf) {
          continue;
        }
        const spec = RHYTHMIC_MAP[det.classIndex];
        if (!spec) {
          droppedNonRhythmic += 1;
          continue;
        }
        const pClamped = Math.min(1.0, Math.max(1e-6, conf));
        const logProb = Math.log(pClamped);
        candidates.push({
          staffIndex: staffIdx >>> 0,
          voiceIndex: voiceIdx >>> 0,
          col: i,
          baseDur: spec.baseDur,
          dotCount: 0,
          pitchLetter: 2,
          octave: 4,
          accidental: 0,
          notehead: 0,
          isRest: spec.isRest,
          inSlur: false,
          tupletNum: 0,
          tupletDen: 0,
          logProb,
        });
      }

      // 6. Empty rhythmic candidate guardrail
      if (candidates.length === 0) {
        const nextGen = (curGen + 1) >>> 0;
        publishOmrCommit(rsabViews, nextGen, new Uint8Array(0));
        return {
          status: "EMPTY_MEASURE",
          combScore,
          emitted: 0,
          droppedHardNeg,
          droppedNonRhythmic,
          displayMeasureNumber,
          urtext: "",
          publishedGen: nextGen,
        };
      }

      // 7. Build zero-pixel-coordinate semantic .urtext payload & decode via WFST + RSAB commit
      const tokens = [];
      for (let i = 0; i < candidates.length; i += 1) {
        const c = candidates[i];
        tokens.push(c.isRest ? `r:${c.baseDur}` : `E4:${c.baseDur}`);
      }
      const urtext = `% m${displayMeasureNumber}\nV1: ${tokens.join(" ")}`;
      const utf8Payload = new TextEncoder().encode(urtext);
      const slotOffsets = new Uint32Array(candidates.length + 1);
      for (let i = 0; i <= candidates.length; i += 1) slotOffsets[i] = i;

      const dec = this.decodeMeasure({
        slotOffsets,
        candidates,
        staffIdx,
        measureIdx,
        voiceIdx,
        meterNum,
        meterDen,
        keySig,
        publishToRsab: true,
        utf8Payload,
      });

      return {
        status: "COMMITTED",
        combScore,
        emitted: dec.eventCount,
        droppedHardNeg,
        droppedNonRhythmic,
        displayMeasureNumber,
        meterClosed: dec.meterClosed,
        anacrusisUsed: dec.anacrusisUsed,
        urtext,
        publishedGen: dec.publishedGen,
      };
    },
  };
}
