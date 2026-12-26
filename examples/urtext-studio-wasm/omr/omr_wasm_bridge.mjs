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
  "clef_treble", "clef_bass", "clef_c", "BAD_CROP_BEAM_SLUR",
  "acc_#", "acc_b", "acc_n", "acc_##", "acc_bb",
  "nh_solid", "nh_half", "nh_whole",
  "rest_1_2", "rest_4", "rest_8", "rest_16_plus",
  "flag_8", "flag_16", "flag_32_plus",
  "digit_2", "digit_3", "digit_4", "digit_6", "digit_8", "time_C",
  "dyn_p", "dyn_f", "dyn_mp_mf", "dyn_pp_ff",
  "NONE_DUST_STAFF", "TEXT_LYRIC", "OTHER_SYMBOL",
]);
export const TIER2A_HARD_NEG_START = 29; // 29=NONE_DUST_STAFF, 30=TEXT_LYRIC

export const TIER2A_CLASSES_48 = Object.freeze([
  ...TIER2A_CLASSES,
  "augmentation_dot", "nh_breve", "clef_perc", "time_cut",
  "nh_diamond", "nh_xhead", "nh_slash", "nh_tri", "nh_sq",
  "orn_trill", "orn_mordent", "orn_turn", "fermata",
  "tremolo", "barline_repeat", "acc_cautionary",
]);

export const C_CLEF_LINE_NAMES = Object.freeze({
  1: "soprano",
  2: "mezzo",
  3: "alto",
  4: "tenor",
  5: "baritone",
});

export const TREE_V2_ARENA_BUDGET = Object.freeze({
  L0_H: 352,
  L0_W: 256,
  L1_TILE_SIZE: 64,
  L1_TEXT_VOCAB_SIZE: 192,
  L2_H: 64,
  L2_W: 48,
  L2_C: 2,
  CANARY_BYTES: 64,
  CANARY_SENTINEL: 0xDEADBEEF,
  TRANSIENT_CEILING_BYTES: 6 * 1024 * 1024,
});

/**
 * Exact JS parity with Python `tier2a_model.resolve_c_clef_line()`.
 * Resolves a detected `clef_c` notch Y coordinate to its 1..5 C4 staff line.
 * Accepts `staffYLines` ordered either top-to-bottom or bottom-to-top.
 */
export function resolveCClefLine(yNotch, staffYLines, ambiguityThresholdSp = 0.35) {
  if (!Array.isArray(staffYLines) && !ArrayBuffer.isView(staffYLines)) {
    throw new TypeError("staffYLines must be an array or typed array of 5 numbers");
  }
  if (staffYLines.length !== 5) {
    throw new RangeError(`expected 5 staff lines, got ${staffYLines.length}`);
  }
  const sorted = Array.from(staffYLines, Number).sort((a, b) => a - b);
  const yLine5 = sorted[0];
  const yLine1 = sorted[4];
  const sp = Math.max(1e-6, (yLine1 - yLine5) / 4.0);
  const rawLine = 1.0 + (yLine1 - Number(yNotch)) / sp;
  const lineIdx = Math.max(1, Math.min(5, Math.round(rawLine)));
  const residualSp = Math.round(Math.abs(rawLine - lineIdx) * 10000) / 10000;
  return {
    clefName: C_CLEF_LINE_NAMES[lineIdx],
    lineIndex: lineIdx,
    residualSp,
    isAmbiguous: residualSp > ambiguityThresholdSp,
  };
}

import {
  ARENA_SIMD_ALIGN,
  ARENA_CANARY_WORDS,
  ARENA_CANARY_BYTES,
  ARENA_CANARY_SENTINEL,
  ARENA_GROW_TAIL_PAD,
  alignUp,
  align16,
  createLinearArenaPacker,
} from "../../../plugins/wasm-backend/runtime/arena_packer.mjs";

export {
  ARENA_SIMD_ALIGN,
  ARENA_CANARY_WORDS,
  ARENA_CANARY_BYTES,
  ARENA_CANARY_SENTINEL,
  ARENA_GROW_TAIL_PAD,
  alignUp,
  align16,
  createLinearArenaPacker,
};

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

      tier2aState = null;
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
      if (
        !Number.isSafeInteger(imgW) || imgW < 0 ||
        !Number.isSafeInteger(imgH) || imgH < 0 ||
        !Number.isSafeInteger(tileByteOffset) || tileByteOffset < 0
      ) {
        throw new RangeError("extractAndInferTier2aBatch dimensions and offset must be non-negative safe integers");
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

      if (!Number.isFinite(rotDeg) || !Number.isFinite(scale) || scale <= 0) {
        throw new RangeError("runOmrTilePipelineOnRsab requires finite rotDeg and positive finite scale");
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
 
    omrV2: createOmrV2Bridge(instance, arena),

    /**
     * End-to-End OMR v2 Tree-Routed RSAB v1 Pipeline:
     * Reads grayscale page from `rsabViews.imgTileIn`, runs WASM L0 8x8 blank pruning,
     * extracts active L1 64x64 tiles, resolves optional 5-line C-clef geometry, L1 CTC text,
     * and Cycle-2 selective FiLM modulation over the collision-free two-zone bump arena,
     * then atomically publishes zero-px semantic `.urtext` via RSAB v1 `publishOmrCommit`.
     */
    runOmrV2PageTreeOnRsab({
      imgW,
      imgH,
      tileByteOffset = 0,
      inkThreshU8 = 200,
      minInkPixels = 2,
      tileSize = 64,
      maxL1Tiles = 32,
      padVal = 255,
      measureIdx = 0,
      isPickup = false,
      cClefQuery = null,
      l1TextCtc = null,
      cycle2Query = null,
    }) {
      const w = imgW >>> 0;
      const h = imgH >>> 0;
      const pageBytes = w * h;
      if (tileByteOffset + pageBytes > rsabViews.imgTileIn.length) {
        throw new RangeError(`OMR v2 page exceeds imgTileIn (${tileByteOffset + pageBytes} > ${rsabViews.imgTileIn.length})`);
      }
      const curGen = Atomics.load(rsabViews.ctrlU32, OMR_CTRL_GEN) >>> 0;
      const displayMeasureNumber = isPickup ? 0 : (measureIdx + 1);
      const pageU8 = new Uint8Array(pageBytes);
      pageU8.set(rsabViews.imgTileIn.subarray(tileByteOffset, tileByteOffset + pageBytes));

      const v2 = this.omrV2;
      const l0 = v2.l0BlankPruneWasm(pageU8, h, w, inkThreshU8, minInkPixels);
      if (l0.activeCells === 0) {
        const nextGen = (curGen + 1) >>> 0;
        publishOmrCommit(rsabViews, nextGen, new Uint8Array(0));
        return {
          status: "SKIPPED_BLANK_PAGE",
          l0,
          l1TileCount: 0,
          l1Tiles: new Uint8Array(0),
          cClef: null,
          l1Text: "",
          cycle2Selected: new Uint32Array(0),
          cycle2Modulated: null,
          displayMeasureNumber,
          urtext: "",
          publishedGen: nextGen,
        };
      }

      // Group active 8x8 L0 cells into coarse non-overlapping `tileSize x tileSize` L1 tile origins
      const stepCells = Math.max(1, (tileSize / 8) | 0);
      const origins = [];
      for (let gy = 0; gy < l0.gridH && origins.length < maxL1Tiles * 2; gy += stepCells) {
        for (let gx = 0; gx < l0.gridW && origins.length < maxL1Tiles * 2; gx += stepCells) {
          let hasInk = false;
          const gyEnd = Math.min(l0.gridH, gy + stepCells);
          const gxEnd = Math.min(l0.gridW, gx + stepCells);
          for (let yy = gy; yy < gyEnd && !hasInk; yy += 1) {
            const row = yy * l0.gridW;
            for (let xx = gx; xx < gxEnd; xx += 1) {
              if (l0.mask[row + xx] !== 0) {
                hasInk = true;
                break;
              }
            }
          }
          if (hasInk) {
            origins.push(gx * 8, gy * 8);
          }
        }
      }
      const originsI32 = new Int32Array(origins);
      const l1TileCount = (originsI32.length / 2) | 0;
      const l1Tiles = v2.l1TileExtractWasm(pageU8, h, w, originsI32, tileSize, padVal);

      const cClef = cClefQuery
        ? v2.resolveCClefWasm(cClefQuery.yNotch, cClefQuery.staffYLines, cClefQuery.ambiguityThresholdSp ?? 0.35)
        : null;
      const l1CtcRes = l1TextCtc
        ? v2.decodeL1TextCtcWasm(l1TextCtc.logitsFlatF32, l1TextCtc.timesteps, l1TextCtc.vocabSize ?? SCORE_TEXT_VOCAB_192.length)
        : null;
      const l1Text = l1CtcRes ? l1CtcRes.text : "";

      let cycle2Selected = new Uint32Array(0);
      let cycle2Modulated = null;
      if (cycle2Query) {
        cycle2Selected = v2.selectRequeryLeavesWasm(
          cycle2Query.logitsFlatF32,
          cycle2Query.nLeaves,
          cycle2Query.numClasses,
          cycle2Query.tauMargin ?? 0.25,
          cycle2Query.maxK ?? 32,
        );
        if (cycle2Selected.length > 0 && cycle2Query.featF32 && cycle2Query.gammaF32 && cycle2Query.betaF32) {
          const dim = cycle2Query.dim >>> 0;
          const selFeat = new Float32Array(cycle2Selected.length * dim);
          for (let i = 0; i < cycle2Selected.length; i += 1) {
            const srcOff = cycle2Selected[i] * dim;
            selFeat.set(cycle2Query.featF32.subarray(srcOff, srcOff + dim), i * dim);
          }
          cycle2Modulated = v2.filmModulateWasm(selFeat, cycle2Query.gammaF32, cycle2Query.betaF32, cycle2Selected.length, dim);
        }
      }

      const headerLines = [`% m${displayMeasureNumber}`];
      if (cClef && cClef.clefName) headerLines.push(`clef: ${cClef.clefName}`);
      if (l1Text) headerLines.push(`% text: ${l1Text}`);
      const urtext = headerLines.join("\n");
      const utf8Payload = new TextEncoder().encode(urtext);
      const nextGen = (curGen + 1) >>> 0;
      publishOmrCommit(rsabViews, nextGen, utf8Payload);

      return {
        status: "COMMITTED",
        l0,
        l1TileCount,
        l1TileOrigins: originsI32,
        l1Tiles,
        cClef,
        l1Text,
        cycle2Selected,
        cycle2Modulated,
        displayMeasureNumber,
        urtext,
        publishedGen: nextGen,
      };
    },
  };
}

/**
 * Exact 192-token L1 Text/Lyric CTC vocabulary (verbatim mirror of Python
 * `omr64m_spec.SCORE_TEXT_VOCAB_192`, including `<blank>` at 0 and `<cut>`).
 */
export const SCORE_TEXT_VOCAB_192 = Object.freeze(["<blank>", "<unk>", " ", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ".", ",", ":", ";", "!", "?", "'", "-", "(", ")", "/", "[", "]", "+", "=", "#", "&", "\"", "<ppp>", "<pp>", "<p>", "<mp>", "<mf>", "<f>", "<ff>", "<fff>", "<sf>", "<sfz>", "<sfp>", "<fp>", "<rf>", "<rfz>", "<fz>", "<sffz>", "<cresc>", "<decresc>", "<dim>", "<rit>", "<accel>", "<a_tempo>", "<legato>", "<espr>", "<dolce>", "<cantabile>", "<marcato>", "<ped>", "<ped*>", "<uc>", "<tc>", "<sost>", "<8va>", "<8vb>", "<15ma>", "<15mb>", "<8end>", "<D.C.>", "<D.S.>", "<Fine>", "<Coda>", "<Segno>", "<sim>", "<subito>", "<molto>", "<poco>", "<piu>", "<meno>", "<non>", "<troppo>", "<ma>", "<con>", "<moto>", "<brio>", "<fuoco>", "<grazia>", "<vivace>", "<allegro>", "<andante>", "<adagio>", "<largo>", "<presto>", "<moderato>", "<lento>", "<rubato>", "<tutti>", "<solo>", "<divisi>", "<unis>", "<pizz>", "<arco>", "<arco_sim>", "<muta>", "<sord>", "<senza>", "<ord>", "<sul>", "<pont>", "<tasto>", "<loco>", "<cut>", "<res_164>", "<res_165>", "<res_166>", "<res_167>", "<res_168>", "<res_169>", "<res_170>", "<res_171>", "<res_172>", "<res_173>", "<res_174>", "<res_175>", "<res_176>", "<res_177>", "<res_178>", "<res_179>", "<res_180>", "<res_181>", "<res_182>", "<res_183>", "<res_184>", "<res_185>", "<res_186>", "<res_187>", "<res_188>", "<res_189>", "<res_190>", "<res_191>"]);

/**
 * Create a collision-free OMR v2 WASM bridge operating over a two-zone dynamic
 * bump arena (`PersistentZone` + 64-byte `0xDEADBEEF` canary + `TransientFrameZone`).
 * Every transient frame automatically verifies the canary redzone before and after execution.
 */
export function createOmrV2Bridge(wasmInstance, arena = null) {
  const exp = wasmInstance?.exports;
  if (!exp || !exp.memory) {
    throw new TypeError("wasmInstance must expose .exports.memory");
  }
  const packer = arena || createLinearArenaPacker(exp.memory, 65536);

  return {
    arena: packer,

    resolveCClefWasm(yNotch, staffYLines, ambiguityThresholdSp = 0.35) {
      if (typeof exp.omr_resolve_c_clef_line_f32 !== "function") {
        throw new Error("WASM module missing omr_resolve_c_clef_line_f32");
      }
      if (staffYLines.length !== 5) {
        throw new RangeError(`expected 5 staff lines, got ${staffYLines.length}`);
      }
      const frame = packer.beginFrame();
      try {
        const linesPtr = frame.alloc(5 * 4, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Float32Array(buf, linesPtr, 5).set(staffYLines);
        const packed = exp.omr_resolve_c_clef_line_f32(yNotch, linesPtr, ambiguityThresholdSp) >>> 0;
        if (packed === 0) return null;
        const lineIndex = packed & 0xff;
        return {
          clefName: C_CLEF_LINE_NAMES[lineIndex],
          lineIndex,
          residualSp: (packed >>> 16) / 10000.0,
          isAmbiguous: ((packed >>> 8) & 0xff) !== 0,
        };
      } finally {
        frame.end();
      }
    },

    selectRequeryLeavesWasm(logitsFlatF32, nLeaves, numClasses, tauMargin = 0.25, maxK = 32) {
      if (typeof exp.omr_select_requery_leaves_f32 !== "function") {
        throw new Error("WASM module missing omr_select_requery_leaves_f32");
      }
      const frame = packer.beginFrame();
      try {
        const logitsPtr = frame.alloc(nLeaves * numClasses * 4, ARENA_SIMD_ALIGN);
        const outPtr = frame.alloc(Math.max(1, maxK) * 4, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Float32Array(buf, logitsPtr, nLeaves * numClasses).set(logitsFlatF32);
        const k = exp.omr_select_requery_leaves_f32(nLeaves, numClasses, logitsPtr, tauMargin, maxK, outPtr);
        if (k < 0) {
          throw new Error(`omr_select_requery_leaves_f32 failed with code ${k}`);
        }
        return new Uint32Array(exp.memory.buffer, outPtr, k).slice();
      } finally {
        frame.end();
      }
    },

    filmModulateWasm(featF32, gammaF32, betaF32, batch, dim) {
      if (typeof exp.omr_film_modulate_f32 !== "function") {
        throw new Error("WASM module missing omr_film_modulate_f32");
      }
      const total = batch * dim;
      const frame = packer.beginFrame();
      try {
        const featPtr = frame.alloc(total * 4, ARENA_SIMD_ALIGN);
        const gammaPtr = frame.alloc(dim * 4, ARENA_SIMD_ALIGN);
        const betaPtr = frame.alloc(dim * 4, ARENA_SIMD_ALIGN);
        const outPtr = frame.alloc(total * 4, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Float32Array(buf, featPtr, total).set(featF32);
        new Float32Array(buf, gammaPtr, dim).set(gammaF32);
        new Float32Array(buf, betaPtr, dim).set(betaF32);
        const rc = exp.omr_film_modulate_f32(batch, dim, featPtr, gammaPtr, betaPtr, outPtr);
        if (rc !== 0) {
          throw new Error(`omr_film_modulate_f32 failed with code ${rc}`);
        }
        return new Float32Array(exp.memory.buffer, outPtr, total).slice();
      } finally {
        frame.end();
      }
    },

    decodeL1TextCtcWasm(logitsFlatF32, timesteps, vocabSize = SCORE_TEXT_VOCAB_192.length) {
      if (typeof exp.omr_l1_ctc_greedy_decode_f32 !== "function") {
        throw new Error("WASM module missing omr_l1_ctc_greedy_decode_f32");
      }
      const frame = packer.beginFrame();
      try {
        const logitsPtr = frame.alloc(timesteps * vocabSize * 4, ARENA_SIMD_ALIGN);
        const outPtr = frame.alloc(Math.max(1, timesteps) * 2, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Float32Array(buf, logitsPtr, timesteps * vocabSize).set(logitsFlatF32);
        const n = exp.omr_l1_ctc_greedy_decode_f32(timesteps, vocabSize, logitsPtr, outPtr, timesteps);
        if (n < 0) {
          throw new Error(`omr_l1_ctc_greedy_decode_f32 failed with code ${n}`);
        }
        const tokenIds = new Uint16Array(exp.memory.buffer, outPtr, n).slice();
        let text = "";
        for (let i = 0; i < tokenIds.length; i += 1) {
          text += SCORE_TEXT_VOCAB_192[tokenIds[i]] ?? "";
        }
        return { tokenIds, text };
      } finally {
        frame.end();
      }
    },

    l0BlankPruneWasm(pageU8, h, w, inkThreshU8 = 200, minInkPixels = 2) {
      if (typeof exp.omr_l0_blank_prune_u8 !== "function") {
        throw new Error("WASM module missing omr_l0_blank_prune_u8");
      }
      if (h < 8 || w < 8 || pageU8.length < h * w) {
        throw new RangeError(`invalid L0 page dims ${h}x${w} (len=${pageU8.length})`);
      }
      const gridH = (h / 8) | 0;
      const gridW = (w / 8) | 0;
      const gridLen = gridH * gridW;
      const frame = packer.beginFrame();
      try {
        const pagePtr = frame.alloc(h * w, ARENA_SIMD_ALIGN);
        const maskPtr = frame.alloc(gridLen, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Uint8Array(buf, pagePtr, h * w).set(pageU8.subarray(0, h * w));
        const activeCells = exp.omr_l0_blank_prune_u8(h, w, pagePtr, inkThreshU8, minInkPixels, maskPtr);
        if (activeCells < 0) {
          throw new Error(`omr_l0_blank_prune_u8 failed with code ${activeCells}`);
        }
        const mask = new Uint8Array(exp.memory.buffer, maskPtr, gridLen).slice();
        return {
          gridH,
          gridW,
          activeCells,
          totalCells: gridLen,
          prunedRatio: gridLen > 0 ? 1.0 - activeCells / gridLen : 0.0,
          mask,
        };
      } finally {
        frame.end();
      }
    },

    l1TileExtractWasm(pageU8, h, w, originsXY, tileSize = 64, padVal = 255) {
      if (typeof exp.omr_l1_tile_extract_u8 !== "function") {
        throw new Error("WASM module missing omr_l1_tile_extract_u8");
      }
      const numTiles = (originsXY.length / 2) | 0;
      if (numTiles === 0) {
        return new Uint8Array(0);
      }
      const outLen = numTiles * tileSize * tileSize;
      const frame = packer.beginFrame();
      try {
        const pagePtr = frame.alloc(h * w, ARENA_SIMD_ALIGN);
        const origPtr = frame.alloc(numTiles * 2 * 4, ARENA_SIMD_ALIGN);
        const outPtr = frame.alloc(outLen, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Uint8Array(buf, pagePtr, h * w).set(pageU8.subarray(0, h * w));
        new Int32Array(buf, origPtr, numTiles * 2).set(originsXY.subarray(0, numTiles * 2));
        const rc = exp.omr_l1_tile_extract_u8(h, w, pagePtr, numTiles, origPtr, tileSize, padVal, outPtr);
        if (rc < 0) {
          throw new Error(`omr_l1_tile_extract_u8 failed with code ${rc}`);
        }
        return new Uint8Array(exp.memory.buffer, outPtr, outLen).slice();
      } finally {
        frame.end();
      }
    },

    fwht64F32Wasm(bufF32) {
      if (typeof exp.omr_fwht64_f32 !== "function") {
        throw new Error("WASM module missing omr_fwht64_f32");
      }
      const n = bufF32.length | 0;
      if (n <= 0 || (n & 63) !== 0) {
        throw new Error(`fwht64F32Wasm length must be a positive multiple of 64, got ${n}`);
      }
      const frame = packer.beginFrame();
      try {
        const ptr = frame.alloc(n * 4, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new Float32Array(buf, ptr, n).set(bufF32);
        const rc = exp.omr_fwht64_f32(ptr, n);
        if (rc < 0) {
          throw new Error(`omr_fwht64_f32 failed with code ${rc}`);
        }
        return new Float32Array(exp.memory.buffer, ptr, n).slice();
      } finally {
        frame.end();
      }
    },

    mpbdDotU64PopcntWasm(wU64, aU64) {
      if (typeof exp.omr_mpbd_dot_u64_popcnt !== "function") {
        throw new Error("WASM module missing omr_mpbd_dot_u64_popcnt");
      }
      const n = Math.min(wU64.length, aU64.length) | 0;
      if (n <= 0) {
        throw new Error(`mpbdDotU64PopcntWasm requires numWords > 0, got ${n}`);
      }
      const frame = packer.beginFrame();
      try {
        const wPtr = frame.alloc(n * 8, ARENA_SIMD_ALIGN);
        const aPtr = frame.alloc(n * 8, ARENA_SIMD_ALIGN);
        const outPtr = frame.alloc(8, ARENA_SIMD_ALIGN);
        const buf = frame.commitCapacity();
        new BigUint64Array(buf, wPtr, n).set(wU64.subarray(0, n));
        new BigUint64Array(buf, aPtr, n).set(aU64.subarray(0, n));
        const rc = exp.omr_mpbd_dot_u64_popcnt(wPtr, aPtr, n, outPtr);
        if (rc !== 0) {
          throw new Error(`omr_mpbd_dot_u64_popcnt failed with code ${rc}`);
        }
        return new BigUint64Array(exp.memory.buffer, outPtr, 1)[0];
      } finally {
        frame.end();
      }
    },
  };
}
