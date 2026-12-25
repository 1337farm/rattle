/**
 * omr_wasm_bridge.mjs — Wave 19 bridge wiring `#![no_std]` `omr_engine.wasm`
 * directly into the RSAB v1 Zero-rAF worker (`omr_worker_rsab.mjs`).
 *
 * Strictly pure typed-array ABI (zero per-frame heap allocations on hot paths,
 * zero rAF, zero pixel coords emitted into `.urtext`, isolated from
 * `web/urtext_engine.wasm`).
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

const align16 = (x) => (x + 15) & ~15;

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
 * Instantiate `omr_engine.wasm` with a scratch offset placed strictly past the
 * static module base (default 64 KB) and bind an isolated 6-page RSAB v1 arena.
 */
export async function createOmrWasmSession(wasmBytes, opts = {}) {
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  const exports = instance.exports;
  const memory = exports.memory;
  const moduleHeapBase = align16(
    exports.__heap_base ? (exports.__heap_base.value >>> 0) : memory.buffer.byteLength,
  );
  const scratchBase = align16(opts.scratchBase ?? moduleHeapBase) >>> 0;
  let tier2aState = null;

  // Disjoint transient scratch base: strictly past persistent tier2aState + 64-byte guard
  // when Tier-2a is loaded so 256 KiB Stage 0 tiles can NEVER overwrite model weights.
  function transientScratchBase() {
    if (tier2aState === null) {
      return align16(scratchBase);
    }
    return align16(tier2aState.logitsPtr + TIER2A_NUM_CLASSES * 4 + 64);
  }

  // Single upfront growth check (never inside a loop -> BuildOp mem_grow_loop=0).
  function ensureWasmCapacity(totalNeeded) {
    if (totalNeeded > memory.buffer.byteLength) {
      const pages = Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536);
      memory.grow(pages);
    }
  }

  const sab = opts.sab ?? new SharedArrayBuffer(OMR_RSAB_MIN_PAGES * 65536);
  const rsabBinder = createOmrSabViews(sab);
  const rsabViews = rsabBinder.getViews();
  initOmrCtrl(rsabViews);

  return {
    exports,
    memory,
    scratchBase,
    sab,
    rsabBinder,
    rsabViews,


    /**
     * Load a 16-byte-aligned Tier-2a INT8 `.safetensors` buffer into a persistent
     * WASM linear memory slab placed strictly past `scratchBase + 64 KiB` so
     * `decodeMeasure` and `findZoomWindows` never overlap it.
     */
    loadTier2aModel(modelBytes) {
      if (typeof exports.omr_tier2a_infer_crop !== "function") {
        throw new Error("omr_engine.wasm missing omr_tier2a_infer_crop export");
      }
      const bytes = modelBytes instanceof Uint8Array ? modelBytes : new Uint8Array(modelBytes);
      const arenaBytes = exports.omr_tier2a_infer_arena_bytes() >>> 0;
      const slabBase = align16(scratchBase + 65536);
      const cropPtr = slabBase;
      const stPtr = align16(cropPtr + TIER2A_IN_BYTES);
      const arenaPtr = align16(stPtr + bytes.byteLength);
      const logitsPtr = align16(arenaPtr + arenaBytes);
      const totalNeeded = logitsPtr + TIER2A_NUM_CLASSES * 4 + 4096;

      if (totalNeeded > memory.buffer.byteLength) {
        const pages = Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536);
        memory.grow(pages);
      }
      new Uint8Array(memory.buffer, stPtr, bytes.byteLength).set(bytes);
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
      const { cropPtr, stPtr, stLen, arenaPtr, arenaBytes, logitsPtr } = tier2aState;

      // Place batch scratch buffers strictly past logitsPtr
      let ptr = align16(logitsPtr + TIER2A_NUM_CLASSES * 4);
      const imgPtr = ptr;
      ptr = align16(ptr + imgBytes);
      const centersPtr = ptr;
      ptr = align16(ptr + n * 8);
      const outClsPtr = ptr;
      ptr = align16(ptr + n);
      const outConfPtr = ptr;
      const totalNeeded = align16(outConfPtr + n * 4) + 4096;

      if (totalNeeded > memory.buffer.byteLength) {
        const pages = Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536);
        memory.grow(pages);
      }

      new Uint8Array(memory.buffer, imgPtr, imgBytes).set(
        rsabViews.imgTileIn.subarray(off, off + imgBytes),
      );
      const cView = new Float32Array(memory.buffer, centersPtr, n * 2);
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
     * Zero-alloc wrapper around `omr_find_zoom_windows`.
     */
    findZoomWindows(entropies, threshold = 1.65, innerCore = 12, maxOut = 32) {
      const n = entropies.length;
      const cap = maxOut >>> 0;
      const entPtr = scratchBase;
      const outPtr = (entPtr + n * 8 + 7) & ~7;
      const needed = outPtr + cap * 4;
      if (needed > memory.buffer.byteLength) {
        const pages = Math.ceil((needed - memory.buffer.byteLength) / 65536);
        memory.grow(pages);
      }
      const f64 = new Float64Array(memory.buffer, entPtr, n);
      for (let i = 0; i < n; i += 1) f64[i] = entropies[i];
      const count = exports.omr_find_zoom_windows(entPtr, n, threshold, innerCore, outPtr, cap);
      if (count < 0) {
        throw new Error(`omr_find_zoom_windows failed with code ${count}`);
      }
      const out = new Uint32Array(memory.buffer, outPtr, count);
      return Array.from(out);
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

      let ptr = scratchBase;
      const slotPtr = ptr;
      ptr = (ptr + (numSlots + 1) * 4 + 7) & ~7;
      const candsPtr = ptr;
      ptr = (ptr + numCands * OMR_CAND_STRIDE_BYTES + 7) & ~7;
      const ksPtr = ptr;
      ptr = (ptr + 7 + 7) & ~7;
      const resPtr = ptr;
      ptr = (ptr + OMR_RESULT_STRIDE_BYTES + 7) & ~7;
      const idxPtr = ptr;
      ptr = (ptr + outCap * 4 + 7) & ~7;
      const effPtr = ptr;
      ptr = (ptr + outCap + 7) & ~7;
      const crtPtr = ptr;
      ptr = (ptr + outCap + 7) & ~7;

      if (ptr > memory.buffer.byteLength) {
        const pages = Math.ceil((ptr - memory.buffer.byteLength) / 65536);
        memory.grow(pages);
      }

      const buf = memory.buffer;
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
      const result = {
        staffIndex: rd.getUint32(resPtr + 0, true),
        measureIndex: rd.getUint32(resPtr + 4, true),
        voiceIndex: rd.getUint32(resPtr + 8, true),
        totalTicks: rd.getUint32(resPtr + 12, true),
        expectedTicks: rd.getUint32(resPtr + 16, true),
        eventCount: rd.getUint32(resPtr + 20, true),
        flags: rd.getUint32(resPtr + 24, true),
        marginNats: rd.getFloat64(resPtr + 32, true),
        meterClosed: (rd.getUint32(resPtr + 24, true) & OMR_RES_FLAG_METER_CLOSED) !== 0,
        cadenzaFallback: (rd.getUint32(resPtr + 24, true) & OMR_RES_FLAG_CADENZA_FALLBACK) !== 0,
        anacrusisUsed: (rd.getUint32(resPtr + 24, true) & OMR_RES_FLAG_ANACRUSIS_USED) !== 0,
      };

      const chosenIndices = Array.from(new Uint32Array(memory.buffer, idxPtr, result.eventCount));
      const effAcc = Array.from(new Uint8Array(memory.buffer, effPtr, result.eventCount));
      const courtesy = Array.from(new Uint8Array(memory.buffer, crtPtr, result.eventCount));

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
      let ptr = transientScratchBase();
      const srcPtr = ptr;
      ptr = align16(ptr + srcLen);
      const mxPtr = ptr;
      ptr = align16(ptr + dstLen * 4);
      const myPtr = ptr;
      ptr = align16(ptr + dstLen * 4);
      const dstPtr = ptr;
      const totalNeeded = align16(dstPtr + dstLen) + 4096;
      if (totalNeeded > memory.buffer.byteLength) {
        memory.grow(Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536));
      }
      new Uint8Array(memory.buffer, srcPtr, srcLen).set(srcU8);
      new Float32Array(memory.buffer, mxPtr, dstLen).set(mapX);
      new Float32Array(memory.buffer, myPtr, dstLen).set(mapY);
      const rc = exports.omr_stage0_resample_lanczos3_u8(srcPtr, sw, sh, mxPtr, myPtr, dstPtr, dw, dh);
      if (rc !== 0) {
        throw new Error(`omr_stage0_resample_lanczos3_u8 failed with code ${rc}`);
      }
      const out = new Uint8Array(dstLen);
      out.set(new Uint8Array(memory.buffer, dstPtr, dstLen));
      return out;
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
      let ptr = transientScratchBase();
      const srcPtr = ptr;
      ptr = align16(ptr + n);
      const dstPtr = ptr;
      const totalNeeded = align16(dstPtr + n) + 4096;
      if (totalNeeded > memory.buffer.byteLength) {
        memory.grow(Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536));
      }
      new Uint8Array(memory.buffer, srcPtr, n).set(srcU8);
      const rc = exports.omr_stage0_permute_dihedral_u8(srcPtr, dstPtr, ww, hh, mode >>> 0);
      if (rc !== 0) {
        throw new Error(`omr_stage0_permute_dihedral_u8 failed with code ${rc}`);
      }
      const out = new Uint8Array(n);
      out.set(new Uint8Array(memory.buffer, dstPtr, n));
      return out;
    },

    /**
     * Stage 0 soft-knee cubic Hermite verso bleed-through lift (256-entry stack LUT).
     */
    stage0BleedLiftHermite(inkU8, tauLo, tauHi) {
      if (typeof exports.omr_stage0_bleed_lift_u8 !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_bleed_lift_u8 export");
      }
      const n = inkU8.length >>> 0;
      const ptr = transientScratchBase();
      const totalNeeded = align16(ptr + n) + 4096;
      if (totalNeeded > memory.buffer.byteLength) {
        memory.grow(Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536));
      }
      new Uint8Array(memory.buffer, ptr, n).set(inkU8);
      exports.omr_stage0_bleed_lift_u8(ptr, n, tauLo, tauHi);
      const out = new Uint8Array(n);
      out.set(new Uint8Array(memory.buffer, ptr, n));
      return out;
    },

    /**
     * Stage 0 zero-mean 5-line periodic comb scorer over a Float32Array projection.
     */
    stage0Score5LineComb(projF32, sp) {
      if (typeof exports.omr_stage0_score_5line_comb !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_score_5line_comb export");
      }
      const n = projF32.length >>> 0;
      const ptr = transientScratchBase();
      const totalNeeded = align16(ptr + n * 4) + 4096;
      if (totalNeeded > memory.buffer.byteLength) {
        memory.grow(Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536));
      }
      new Float32Array(memory.buffer, ptr, n).set(projF32);
      return exports.omr_stage0_score_5line_comb(ptr, n, sp >>> 0);
    },

    /**
     * Stage 0 iterative RDP polyline simplification in staff-relative (`sp`) units.
     */
    stage0TracePolylineRdp(xsF32, ysF32, epsSp = 0.08) {
      if (typeof exports.omr_stage0_trace_polyline_rdp !== "function") {
        throw new Error("omr_engine.wasm missing omr_stage0_trace_polyline_rdp export");
      }
      const n = xsF32.length >>> 0;
      let ptr = transientScratchBase();
      const xPtr = ptr;
      ptr = align16(ptr + n * 4);
      const yPtr = ptr;
      ptr = align16(ptr + n * 4);
      const kPtr = ptr;
      const totalNeeded = align16(kPtr + n) + 4096;
      if (totalNeeded > memory.buffer.byteLength) {
        memory.grow(Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536));
      }
      new Float32Array(memory.buffer, xPtr, n).set(xsF32);
      new Float32Array(memory.buffer, yPtr, n).set(ysF32);
      const kept = exports.omr_stage0_trace_polyline_rdp(xPtr, yPtr, n, epsSp, kPtr) >>> 0;
      const keepMask = new Uint8Array(n);
      keepMask.set(new Uint8Array(memory.buffer, kPtr, n));
      return { kept, keepMask };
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

      let ptr = transientScratchBase();
      const srcPtr = ptr;
      ptr = align16(ptr + srcLen);
      const dstPtr = ptr;
      ptr = align16(ptr + dstLen);
      const curlPtr = curlLen > 0 ? ptr : 0;
      const totalNeeded = align16(ptr + curlLen * 4) + 4096;

      ensureWasmCapacity(totalNeeded);
      new Uint8Array(memory.buffer, srcPtr, srcLen).set(srcU8);
      if (curlLen > 0) {
        new Float32Array(memory.buffer, curlPtr, curlLen).set(curlDyF32);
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
      const urtext = `% m${displayMeasureNumber}
V1: ${tokens.join(" ")}`;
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
