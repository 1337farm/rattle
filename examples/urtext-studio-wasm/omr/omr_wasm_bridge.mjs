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
  const scratchBase = (opts.scratchBase ?? 65536) >>> 0;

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
  };
}
