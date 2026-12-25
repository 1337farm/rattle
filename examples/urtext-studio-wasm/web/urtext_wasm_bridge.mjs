// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Zero-dependency ES module bridge for `urtext_engine.wasm` (Rattle wasm32 + SIMD128 + SAB + Atomics).
// Wave 40: Adds dedicated Zero-rAF Web Worker (`urtext_worker.mjs`) + `Atomics.waitAsync`
// consumer loop on `ctrl[8]` (`0x20` offSignalState) with mandatory pre-drain `Atomics.store(0)`.
// Memory layout is 100% machine-checked in `examples/specs/src/UrtextMemory.antt`
// and `SimdVector.antt`.

const SENTINEL_UNUSED = 1e20;

/**
 * Canonical SharedArrayBuffer layout descriptor (aligned with UrtextMemory.antt).
 * Kept in one table so future binary-emitted descriptors from `rattle_wasm_opt`
 * drop straight into `bindSabViews(buf, descriptor)` without touching call sites.
 */
export const SAB_LAYOUT = Object.freeze({
  ctrl:     Object.freeze({ offset: 0x0000,  len: 16,       type: 'i32' }),
  kpIn:     Object.freeze({ offset: 0x0100,  len: 512,      type: 'f32' }), // 256 x [idealW, minW]
  kpPrev:   Object.freeze({ offset: 0x1140,  len: 257,      type: 'i32' }), // 257 x i32
  srIn:     Object.freeze({ offset: 0x1600,  len: 1024,     type: 'f32' }), // 512 x [idealGap, minRod]
  srOut:    Object.freeze({ offset: 0x2600,  len: 512,      type: 'f32' }), // 512 x f32
  vitIn:    Object.freeze({ offset: 0x3000,  len: 512 * 24, type: 'f32' }), // 512 x 12 x [localCost, avgFret]
  vitOut:   Object.freeze({ offset: 0x1B000, len: 512,      type: 'i32' }), // 512 x i32
  pcmIn:    Object.freeze({ offset: 0x1C000, len: 1024,     type: 'f32' }), // 1024 x f32
  pitchTel: Object.freeze({ offset: 0x1D800, len: 16,       type: 'f32' }), // [f0_hz, conf, rms, tau_star]
  ekfState: Object.freeze({ offset: 0x1D840, len: 16,       type: 'f32' }), // [bpm_est, variance, nominal_bpm, slew_max]
  perfInF:  Object.freeze({ offset: 0x1E000, len: 1024 * 6, type: 'f32' }),
  perfInI:  Object.freeze({ offset: 0x1E000, len: 1024 * 6, type: 'i32' }), // aliased view over perfIn
  perfOutF: Object.freeze({ offset: 0x24000, len: 1024 * 7, type: 'f32' }),
  perfOutI: Object.freeze({ offset: 0x24000, len: 1024 * 7, type: 'i32' }), // aliased view over perfOut
  pgArena:   Object.freeze({ offset: 0x2C000, len: 0xA000,   type: 'u16' }), // 80 KiB (40,960 u16 elements) PagePixelGuard arena (within 4 pages)
  dlHeader:  Object.freeze({ offset: 0x40000, len: 16,       type: 'u32' }),
  dlKind:    Object.freeze({ offset: 0x40040, len: 4096,     type: 'u8' }),
  dlLayer:   Object.freeze({ offset: 0x41040, len: 4096,     type: 'u8' }),
  dlFlags:   Object.freeze({ offset: 0x42040, len: 4096,     type: 'u16' }),
  dlStyleId: Object.freeze({ offset: 0x44040, len: 4096,     type: 'u16' }),
  dlX0:      Object.freeze({ offset: 0x46040, len: 4096,     type: 'f32' }),
  dlY0:      Object.freeze({ offset: 0x4A040, len: 4096,     type: 'f32' }),
  dlX1:      Object.freeze({ offset: 0x4E040, len: 4096,     type: 'f32' }),
  dlY1:      Object.freeze({ offset: 0x52040, len: 4096,     type: 'f32' }),
  dlAux:     Object.freeze({ offset: 0x56040, len: 4096,     type: 'u32' }),
  dlStrPool: Object.freeze({ offset: 0x5A040, len: 32768,    type: 'u8' }),
  hitBounds: Object.freeze({ offset: 0x62040, len: 4096,     type: 'f32' }),
  hitMeta:   Object.freeze({ offset: 0x66040, len: 2048,     type: 'u32' }),
});

const VIEW_CTORS = Object.freeze({
  u8: Uint8Array,
  u16: Uint16Array,
  i32: Int32Array,
  u32: Uint32Array,
  f32: Float32Array,
  f64: Float64Array,
  u64: typeof BigUint64Array !== 'undefined' ? BigUint64Array : null,
});

const RSAB_ELEM_NAME = Object.freeze(['u8', 'u16', 'i32', 'u32', 'f32', 'f64', 'u64']);
const URTEXT_SLOT_KEYS = Object.freeze([
  'ctrl', 'kpIn', 'kpPrev', 'srIn', 'srOut', 'vitIn', 'vitOut',
  'pcmIn', 'pitchTel', 'ekfState', 'perfInF', 'perfInI', 'perfOutF', 'perfOutI', 'pgArena',
  'dlHeader', 'dlKind', 'dlLayer', 'dlFlags', 'dlStyleId',
  'dlX0', 'dlY0', 'dlX1', 'dlY1', 'dlAux', 'dlStrPool', 'hitBounds', 'hitMeta',
]);

/**
 * Decodes the `rattle_sab_layout` (RSAB v1) custom section emitted by `rattle_wasm_opt` /
 * `urtext_wasm.rs` so JS binds SAB views directly from the compiled WASM binary.
 */
export function decodeSabDescriptor(moduleOrSectionBytes, slotKeys = URTEXT_SLOT_KEYS) {
  let raw = moduleOrSectionBytes;
  if (typeof WebAssembly !== 'undefined' && moduleOrSectionBytes instanceof WebAssembly.Module) {
    const secs = WebAssembly.Module.customSections(moduleOrSectionBytes, 'rattle_sab_layout');
    if (!secs || secs.length === 0) return null;
    raw = secs[0];
  }
  if (!raw || (!(raw instanceof DataView) && !(raw instanceof ArrayBuffer) && !ArrayBuffer.isView(raw))) {
    return null;
  }
  const dv = raw instanceof DataView ? raw : new DataView(raw instanceof ArrayBuffer ? raw : raw.buffer, raw.byteOffset || 0, raw.byteLength);
  if (dv.byteLength < 8) return null;
  if (dv.getUint8(0) !== 0x52 || dv.getUint8(1) !== 0x53 || dv.getUint8(2) !== 0x41 || dv.getUint8(3) !== 0x42) return null; // "RSAB"
  if (dv.getUint16(4, true) !== 1) return null;
  const count = dv.getUint16(6, true);
  if (dv.byteLength !== 8 + count * 16) return null;
  const out = {};
  const seenIds = new Set();
  const nonAliasSpans = [];
  const aliasSpans = [];
  for (let i = 0; i < count; i++) {
    const o = 8 + i * 16;
    const id = dv.getUint32(o, true);
    const offset = dv.getUint32(o + 4, true);
    const len = dv.getUint32(o + 8, true);
    const type = RSAB_ELEM_NAME[dv.getUint8(o + 12)];
    const flags = dv.getUint8(o + 13);
    const reserved = dv.getUint16(o + 14, true);
    if (!type || flags > 3 || reserved !== 0 || len === 0 || seenIds.has(id)) return null;
    seenIds.add(id);
    const Ctor = VIEW_CTORS[type];
    if (!Ctor) return null;
    const elemSize = Ctor.BYTES_PER_ELEMENT;
    if ((offset % elemSize) !== 0) return null;
    const byteEnd = offset + len * elemSize;
    if (byteEnd > 8 * 65536) return null;
    if ((flags & 1) === 0) nonAliasSpans.push([offset, byteEnd]);
    else aliasSpans.push([offset, byteEnd]);
    const key = slotKeys[id];
    if (key) {
      out[key] = Object.freeze({ offset, len, type, flags });
    }
  }
  nonAliasSpans.sort((a, b) => a[0] - b[0]);
  for (let i = 1; i < nonAliasSpans.length; i++) {
    if (nonAliasSpans[i - 1][1] > nonAliasSpans[i][0]) return null;
  }
  // Every ALIAS slot (flags & 1) must be byte-contained within a backing non-alias slot.
  for (const [aLo, aHi] of aliasSpans) {
    const backed = nonAliasSpans.some(([bLo, bHi]) => bLo <= aLo && aHi <= bHi);
    if (!backed) return null;
  }
  return Object.freeze(out);
}

export function bindSabViews(buf, layout = SAB_LAYOUT) {
  const views = {};
  for (const key of Object.keys(layout)) {
    const slot = layout[key];
    const Ctor = VIEW_CTORS[slot.type];
    if (!Ctor) throw new Error(`Unsupported SAB view type: ${slot.type}`);
    const align = Ctor.BYTES_PER_ELEMENT;
    if (
      !Number.isSafeInteger(slot.offset) || slot.offset < 0 || (slot.offset % align) !== 0 ||
      !Number.isSafeInteger(slot.len) || slot.len <= 0
    ) {
      throw new RangeError(`Invalid SAB slot "${key}" bounds or alignment`);
    }
    const byteEnd = slot.offset + slot.len * align;
    if (!Number.isSafeInteger(byteEnd)) {
      throw new RangeError(`SAB slot "${key}" byteEnd overflow`);
    }
    if (byteEnd <= buf.byteLength) {
      views[key] = new Ctor(buf, slot.offset, slot.len);
    }
  }
  return views;
}

export class UrtextWasmEngine {
  constructor() {
    this.ready = false;
    this.shared = false;
    this.workerActive = false;
    this.wasmBytes = 0;
    this.memory = null;
    this.exports = null;
    this.views = null;
    this.heapEpoch = 0;
    this._heapBuf = null;
    this._layout = SAB_LAYOUT;

    this._worker = null;
    this._jobSeq = 1;
    this._pendingJobs = new Map();
    this._waitLoopRunning = false;
    this._commitListeners = new Set();
    this._kpQueue = Promise.resolve();

    // 5-frame rolling median buffer for bowed-string / guitar vibrato smoothing
    this._hzRing = [];
    this._maxRing = 5;
    this._lastAudioFrame = -1;
    this._lastPitchResult = null;
    this._workletLoadedCtx = null;

    // Live microsecond telemetry
    this.stats = {
      kpUs: 0,
      srUs: 0,
      viterbiUs: 0,
      yinUs: 0,
      ekfUs: 0,
      signalVersion: 0,
      workerWakeups: 0,
      micMode: 'analyser',
      audioFrames: 0,
    };
  }

  /**
   * HEAP_GROWTH_EPOCH lazy TypedArray rebind: zero allocation when buffer identity
   * is unchanged; safely rebinds all SAB views if shared WebAssembly.Memory grows.
   */
  ensureViews() {
    if (!this.memory) return null;
    const buf = this.memory.buffer;
    if (this.views && this._heapBuf === buf && this._heapBuf.byteLength === buf.byteLength) {
      return this.views;
    }
    this.views = bindSabViews(buf, this._layout);
    this._heapBuf = buf;
    this.heapEpoch += 1;
    return this.views;
  }

  /**
   * Grow shared WebAssembly.Memory up to 8 pages on demand for the DisplayList SoA arena
   * and immediately rebind all TypedArray views via HEAP_GROWTH_EPOCH.
   */
  ensureDisplayListCapacity() {
    if (!this.memory) return null;
    let needBytes = 0x68040;
    if (this._layout) {
      needBytes = 0;
      for (const slot of Object.values(this._layout)) {
        const Ctor = VIEW_CTORS[slot.type];
        const end = slot.offset + slot.len * (Ctor ? Ctor.BYTES_PER_ELEMENT : 4);
        if (end > needBytes) needBytes = end;
      }
    }
    const maxBytes = 8 * 65536;
    if (needBytes > maxBytes) {
      return null;
    }
    const curBytes = this.memory.buffer.byteLength;
    if (curBytes < needBytes) {
      const addPages = Math.ceil((needBytes - curBytes) / 65536);
      this.memory.grow(addPages);
    }
    return this.ensureViews();
  }

  onSignalCommit(fn) {
    if (typeof fn === 'function') this._commitListeners.add(fn);
    return () => this._commitListeners.delete(fn);
  }

  _startWaitAsyncConsumer() {
    if (this._waitLoopRunning || !this.views || typeof Atomics.waitAsync !== 'function') return;
    this._waitLoopRunning = true;
    const ctrl = this.views.ctrl;
    const pump = () => {
      if (!this._waitLoopRunning) return;
      const res = Atomics.waitAsync(ctrl, 8, 0);
      const onWake = () => {
        if (!this._waitLoopRunning) return;
        // Mandatory pre-drain store(0) BEFORE reading payload/version (zero-lost-wakeup invariant)
        Atomics.store(ctrl, 8, 0);
        const ver = Atomics.load(ctrl, 0);
        this.stats.signalVersion = ver;
        this.stats.workerWakeups++;
        for (const fn of this._commitListeners) {
          try { fn(ver); } catch (_e) { /* listener error isolated */ }
        }
        queueMicrotask(pump);
      };
      if (res.async) {
        res.value.then(onWake);
      } else {
        onWake();
      }
    };
    pump();
  }

  async _initWorker(wasmBytes, workerUrl = './urtext_worker.mjs') {
    if (typeof Worker === 'undefined' || !this.memory) return false;
    return new Promise((resolve) => {
      try {
        const w = new Worker(workerUrl, { type: 'module' });
        const timeout = setTimeout(() => {
          try { w.terminate(); } catch (_e) { /* ignore */ }
          resolve(false);
        }, 3000);
        w.onmessage = (ev) => {
          const msg = ev.data || {};
          if (msg.type === 'ready') {
            clearTimeout(timeout);
            this._worker = w;
            this.workerActive = true;
            this._startWaitAsyncConsumer();
            resolve(true);
            return;
          }
          if (msg.type === 'error' && !this.workerActive) {
            clearTimeout(timeout);
            try { w.terminate(); } catch (_e) { /* ignore */ }
            resolve(false);
            return;
          }
          if (msg.type === 'done' && this._pendingJobs.has(msg.id)) {
            const { res, rej } = this._pendingJobs.get(msg.id);
            this._pendingJobs.delete(msg.id);
            if (msg.error) rej(new Error(msg.error));
            else res(msg);
          }
        };
        w.onerror = (err) => {
          clearTimeout(timeout);
          if (!this.workerActive) {
            try { w.terminate(); } catch (_e) { /* ignore */ }
            resolve(false);
            return;
          }
          this.workerActive = false;
          for (const [, pending] of this._pendingJobs.entries()) {
            pending.rej(new Error((err && err.message) || 'WASM worker runtime error'));
          }
          this._pendingJobs.clear();
        };
        w.postMessage({ type: 'init', wasmBytes, memory: this.memory });
      } catch (_err) {
        resolve(false);
      }
    });
  }

  dispatchWorkerJob(op, args = []) {
    if (!this.workerActive || !this._worker) {
      return Promise.reject(new Error('WASM Worker not active'));
    }
    const id = this._jobSeq++;
    return new Promise((res, rej) => {
      this._pendingJobs.set(id, { res, rej });
      this._worker.postMessage({ type: 'job', id, op, args });
    });
  }

  async init(wasmUrl = './urtext_engine.wasm') {
    if (typeof WebAssembly === 'undefined') {
      return { ok: false, reason: 'WebAssembly unsupported' };
    }
    if (typeof SharedArrayBuffer === 'undefined' || !self.crossOriginIsolated) {
      return { ok: false, reason: 'Awaiting COOP/COEP SharedArrayBuffer isolation' };
    }
    try {
      const resp = await fetch(wasmUrl);
      if (!resp.ok) {
        return { ok: false, reason: `HTTP ${resp.status} fetching ${wasmUrl}` };
      }
      const bytes = await resp.arrayBuffer();
      this.wasmBytes = bytes.byteLength;

      // 4 initial pages (256 KiB), max 8 pages (512 KiB) — proved in UrtextMemory.antt
      this.memory = new WebAssembly.Memory({ initial: 4, maximum: 8, shared: true });
      const mod = await WebAssembly.compile(bytes);
      const binLayout = decodeSabDescriptor(mod);
      if (binLayout) this._layout = binLayout;
      const instance = await WebAssembly.instantiate(mod, {
        env: { memory: this.memory },
      });

      this.exports = instance.exports;
      this.ensureViews();
      this.ready = true;
      this.shared = true;
      this.initEkfTempo(100);
      await this._initWorker(bytes);
      return { ok: true, bytes: this.wasmBytes, workerActive: this.workerActive };
    } catch (err) {
      return { ok: false, reason: String(err) };
    }
  }

  /**
   * Attach an AudioWorkletProcessor that streams 128-sample mic render quanta
   * directly into the Rattle WASM SharedArrayBuffer (`0x1C000..0x1D000`) with zero copies.
   */
  async attachAudioWorkletMic(audioCtx, mediaStreamSource, workletUrl = './mic_worklet.js') {
    if (!this.ready || !audioCtx || !audioCtx.audioWorklet) return null;
    try {
      if (this._workletLoadedCtx !== audioCtx) {
        await audioCtx.audioWorklet.addModule(workletUrl);
        this._workletLoadedCtx = audioCtx;
      }
      const node = new AudioWorkletNode(audioCtx, 'urtext-mic-sab-processor', {
        numberOfInputs: 1,
        numberOfOutputs: 0,
        channelCount: 1,
        processorOptions: {
          sab: this.memory.buffer,
          pcmOffset: this._layout.pcmIn.offset,
          pcmLen: this._layout.pcmIn.len,
          ctrlOffset: this._layout.ctrl.offset,
        },
      });
      mediaStreamSource.connect(node);
      this.stats.micMode = 'worklet-sab';
      this._lastAudioFrame = -1;
      return node;
    } catch (_err) {
      this.stats.micMode = 'analyser';
      return null;
    }
  }

  /**
   * Knuth-Plass optimal system line-breaking DP in Rattle WASM (up to 256 measures).
   */
  solveKnuthPlass(measureModels, contentWidth, preFirstW, preContW) {
    if (!Array.isArray(measureModels)) return null;
    const n = measureModels.length;
    if (!this.ready || n === 0 || n > 256) return null;
    const safeContentW = Number.isFinite(contentWidth) && contentWidth >= 0 ? contentWidth : 0;
    const safePreFirst = Number.isFinite(preFirstW) && preFirstW >= 0 ? preFirstW : 0;
    const safePreCont = Number.isFinite(preContW) && preContW >= 0 ? preContW : 0;

    const t0 = performance.now();
    const kpIn = this.ensureViews().kpIn;
    for (let i = 0; i < n; i++) {
      const m = measureModels[i];
      kpIn[i * 2] = m && Number.isFinite(m.idealW) && m.idealW >= 0 ? m.idealW : 10;
      kpIn[i * 2 + 1] = m && Number.isFinite(m.minW) && m.minW >= 0 ? m.minW : 6;
    }
    this.exports.solve_knuth_plass(n, safeContentW, safePreFirst, safePreCont);
    const prevBreak = new Int32Array(n + 1);
    prevBreak.set(this.ensureViews().kpPrev.subarray(0, n + 1));
    this.stats.kpUs = Math.round((performance.now() - t0) * 1000);
    this.signalCommit();
    return prevBreak;
  }

  /**
   * Async Worker-offloaded Knuth-Plass DP (Zero-rAF SAB commit).
   */
  solveKnuthPlassAsync(measureModels, contentWidth, preFirstW, preContW) {
    if (!Array.isArray(measureModels)) return Promise.resolve(null);
    const n = measureModels.length;
    if (!this.ready || n === 0 || n > 256) return Promise.resolve(null);
    const safeContentW = Number.isFinite(contentWidth) && contentWidth >= 0 ? contentWidth : 0;
    const safePreFirst = Number.isFinite(preFirstW) && preFirstW >= 0 ? preFirstW : 0;
    const safePreCont = Number.isFinite(preContW) && preContW >= 0 ? preContW : 0;
    const run = async () => {
      if (!this.workerActive) return this.solveKnuthPlass(measureModels, safeContentW, safePreFirst, safePreCont);
      const kpIn = this.ensureViews().kpIn;
      for (let i = 0; i < n; i++) {
        const ideal = measureModels[i] && Number.isFinite(measureModels[i].idealW) && measureModels[i].idealW >= 0 ? measureModels[i].idealW : 10;
        const minW = measureModels[i] && Number.isFinite(measureModels[i].minW) && measureModels[i].minW >= 0 ? measureModels[i].minW : 6;
        kpIn[i * 2] = ideal;
        kpIn[i * 2 + 1] = minW;
      }
      const done = await this.dispatchWorkerJob('solve_knuth_plass', [n, safeContentW, safePreFirst, safePreCont]);
      const prevBreak = new Int32Array(n + 1);
      prevBreak.set(this.ensureViews().kpPrev.subarray(0, n + 1));
      this.stats.kpUs = done.us;
      return prevBreak;
    };
    // Serialize SAB kpIn/kpPrev access across concurrent calls
    const next = this._kpQueue.then(run, run);
    this._kpQueue = next.catch(() => {});
    return next;
  }

  /**
   * Spring-and-Rod horizontal column solver in Rattle WASM (up to 512 columns).
   */
  solveSpringRod(cols, targetW, leftPad, rightPad) {
    const n = cols.length;
    if (!this.ready || n === 0 || n > 512) return null;

    const t0 = performance.now();
    const srIn = this.ensureViews().srIn;
    for (let i = 0; i < n; i++) {
      srIn[i * 2] = cols[i] && Number.isFinite(cols[i].idealGap) ? cols[i].idealGap : 2;
      srIn[i * 2 + 1] = cols[i] && Number.isFinite(cols[i].minRod) ? cols[i].minRod : 1;
    }
    const finalW = this.exports.solve_spring_rod(n, Number.isFinite(targetW) ? targetW : 0, Number.isFinite(leftPad) ? leftPad : 0, Number.isFinite(rightPad) ? rightPad : 0);
    const xs = new Float32Array(n);
    xs.set(this.views.srOut.subarray(0, n));
    this.stats.srUs = Math.round((performance.now() - t0) * 1000);
    return { xs, finalW };
  }

  /**
   * Guitar 6-string Viterbi auto-fretting DP in Rattle WASM (up to 512 events x 12 cands).
   */
  solveGuitarViterbi(allCands, avgFretFn, localCostFn) {
    const n = allCands.length;
    if (!this.ready || n === 0 || n > 512) return null;

    const t0 = performance.now();
    const vitIn = this.ensureViews().vitIn;
    for (let i = 0; i < n; i++) {
      const cands = allCands[i];
      const base = i * 24;
      const limit = Math.min(12, cands.length);
      for (let j = 0; j < limit; j++) {
        const lc = localCostFn(cands[j]);
        const af = avgFretFn(cands[j]);
        vitIn[base + j * 2] = Number.isFinite(lc) ? lc : SENTINEL_UNUSED;
        vitIn[base + j * 2 + 1] = Number.isFinite(af) ? af : 0.0;
      }
      for (let j = limit; j < 12; j++) {
        vitIn[base + j * 2] = SENTINEL_UNUSED;
        vitIn[base + j * 2 + 1] = 0.0;
      }
    }
    this.exports.solve_guitar_viterbi(n, 12);
    const chosen = new Int32Array(n);
    chosen.set(this.views.vitOut.subarray(0, n));
    this.stats.viterbiUs = Math.round((performance.now() - t0) * 1000);
    return chosen;
  }

  _finalizeYin(rawHz, conf, rms) {
    if (!(rawHz > 55 && rawHz < 2200)) {
      if (this._hzRing.length > 0) this._hzRing.shift();
      return null;
    }

    // 5-frame rolling median for bowed-string vibrato & transient rejection
    this._hzRing.push(rawHz);
    if (this._hzRing.length > this._maxRing) this._hzRing.shift();
    const sorted = this._hzRing.slice().sort((a, b) => a - b);
    const hz = sorted[sorted.length >> 1];

    const exactMidi = 69 + 12 * Math.log2(hz / 440);
    const midi = Math.round(exactMidi);
    const cents = Math.round((exactMidi - midi) * 100);
    return {
      hz,
      rawHz,
      midi,
      cents,
      inTune: Math.abs(cents) <= 15,
      conf,
      rms,
      wasmUs: this.stats.yinUs,
      micMode: this.stats.micMode,
    };
  }

  _runYinOnSab(sampleRate, threshold) {
    const t0 = performance.now();
    const rawHz = this.exports.pitch_yin_f32(1024, sampleRate, threshold);
    const rawConf = this.views.pitchTel[1];
    const rawRms = this.views.pitchTel[2];
    const conf = Number.isFinite(rawConf) ? rawConf : 0;
    const rms = Number.isFinite(rawRms) ? rawRms : 0;
    this.stats.yinUs = Math.round((performance.now() - t0) * 1000);
    return this._finalizeYin(Number.isFinite(rawHz) ? rawHz : 0, conf, rms);
  }

  /**
   * Zero-copy SIMD128 YIN pitch detection reading directly from the AudioWorklet SAB window
   * with lock-free seqlock torn-read detection on `ctrl[4]`.
   */
  detectPitchYinFromSab(sampleRate, threshold = 0.14) {
    if (!this.ready || !(Number.isFinite(sampleRate) && sampleRate > 0)) return null;
    const views = this.ensureViews();
    const seq1 = Atomics.load(views.ctrl, 4);
    if (seq1 & 1) {
      return this._lastPitchResult;
    }
    const frame = seq1 >>> 1;
    this.stats.audioFrames = frame;
    if (frame === this._lastAudioFrame) {
      return this._lastPitchResult;
    }
    const safeThresh = Number.isFinite(threshold) && threshold > 0 ? threshold : 0.14;
    const t0 = performance.now();
    const rawHz = this.exports.pitch_yin_f32(1024, sampleRate, safeThresh);
    const afterViews = this.ensureViews();
    const rawConf = afterViews.pitchTel[1];
    const rawRms = afterViews.pitchTel[2];
    const seq2 = Atomics.load(afterViews.ctrl, 4);
    if (seq2 !== seq1) {
      return this._lastPitchResult;
    }
    const conf = Number.isFinite(rawConf) ? rawConf : 0;
    const rms = Number.isFinite(rawRms) ? rawRms : 0;
    this.stats.yinUs = Math.round((performance.now() - t0) * 1000);
    this._lastAudioFrame = frame;
    this._lastPitchResult = this._finalizeYin(Number.isFinite(rawHz) ? rawHz : 0, conf, rms);
    return this._lastPitchResult;
  }

  /**
   * Live SIMD128 YIN fundamental pitch detector (fallback path copying from AnalyserNode).
   */
  detectPitchYin(pcmFloat32, sampleRate, threshold = 0.14) {
    if (!this.ready || !pcmFloat32 || pcmFloat32.length < 1024 || !(Number.isFinite(sampleRate) && sampleRate > 0)) return null;
    this.stats.micMode = 'analyser';
    this.ensureViews().pcmIn.set(pcmFloat32.subarray(0, 1024));
    return this._runYinOnSab(sampleRate, threshold);
  }

  /**
   * Initialize Cont EKF Tempo Follower state in SAB.
   */
  initEkfTempo(nominalBpm = 100, slewMax = 0.08) {
    if (!this.ready) return;
    const rawBpm = Number.isFinite(nominalBpm) && nominalBpm > 0 ? nominalBpm : 100;
    const clamped = Math.max(30, Math.min(260, rawBpm));
    const safeSlew = Number.isFinite(slewMax) ? Math.max(0.01, Math.min(0.5, slewMax)) : 0.08;
    const ekfState = this.ensureViews().ekfState;
    ekfState[0] = clamped;
    ekfState[1] = 16.0;
    ekfState[2] = clamped;
    ekfState[3] = safeSlew;
  }

  /**
   * Step Cont EKF Tempo Follower in Rattle WASM (with extended rest-freeze guard & ±8% slew limit).
   */
  stepEkfTempo(obsBpm, conf, isRest, dt) {
    if (!this.ready) return obsBpm;
    if (!Number.isFinite(dt) || dt <= 0 || !Number.isFinite(obsBpm) || !Number.isFinite(conf)) {
      return this.ensureViews().ekfState[0];
    }
    const t0 = performance.now();
    const bpm = this.exports.ekf_tempo_step(obsBpm, conf, isRest ? 1 : 0, dt);
    this.stats.ekfUs = Math.round((performance.now() - t0) * 1000);
    return bpm;
  }

  /**
   * Realize expressive dynamics (ppp..fff, sfz, fp), crescendo/diminuendo hairpins,
   * legato slurs, note-length phrasing, and articulations in Rattle WASM (`0x1E000 -> 0x24000`).
   */
  realizePerformance(events) {
    if (!Array.isArray(events)) return null;
    const n = Math.min(1024, events.length);
    if (!this.ready || n === 0 || typeof this.exports.realize_performance_events !== 'function') {
      return null;
    }
    const DYN_CODE = { ppp: 1, pp: 2, p: 3, mp: 4, mf: 5, f: 6, ff: 7, fff: 8, sfz: 9, fp: 10 };
    const HP_CODE = { '<': 1, '>': 2 };
    const ART_CODE = { stac: 1, port: 2, acc: 3, ten: 4, marc: 5, ferm: 6 };
    const SLUR_CODE = { none: 0, start: 1, mid: 2, end: 3 };

    const views = this.ensureViews();
    const inF = views.perfInF;
    const inI = views.perfInI;
    for (let i = 0; i < n; i++) {
      const ev = events[i] || {};
      const b = i * 6;
      inF[b] = Number.isFinite(ev.beat) ? ev.beat : 0;
      inF[b + 1] = Number.isFinite(ev.beats) && ev.beats >= 0 ? ev.beats : 0;
      inI[b + 2] = (ev.dynamic && DYN_CODE[ev.dynamic]) || 0;
      inI[b + 3] = (ev.hairpin && HP_CODE[ev.hairpin]) || 0;
      inI[b + 4] = (ev.articulation && ART_CODE[ev.articulation]) || 0;
      inI[b + 5] = SLUR_CODE[ev.slurPos || 'none'] || 0;
    }

    const outN = this.exports.realize_performance_events(n);
    if (!Number.isInteger(outN) || outN < 0 || outN > n) {
      return null;
    }
    const afterViews = this.ensureViews();
    const outF = afterViews.perfOutF;
    const outI = afterViews.perfOutI;
    const results = new Array(outN);
    for (let i = 0; i < outN; i++) {
      const o = i * 7;
      results[i] = {
        dynGain: outF[o],
        gate: outF[o + 1],
        attackScale: outF[o + 2],
        brightness: outF[o + 3],
        sustainScale: outF[o + 4],
        releaseSec: outF[o + 5],
        fpDrop: (outI[o + 6] & 1) !== 0,
      };
    }
    return results;
  }

  /**
   * Atomic score revision signal (`i32.atomic.rmw.add` + `cmpxchg` + `memory.atomic.notify`).
   */
  signalCommit() {
    if (!this.ready) return 0;
    const v = this.exports.signal_commit(0);
    this.stats.signalVersion = v;
    return v;
  }

  /**
   * Zero a PagePixelGuard u16 grid inside shared WASM linear memory via bulk memory.fill.
   */
  pgClear(basePtr, cells) {
    if (!this.ready || typeof this.exports.pg_clear !== 'function') return 0;
    return this.exports.pg_clear(basePtr | 0, cells | 0);
  }

  /**
   * Mark an inclusive integer rectangle with a u16 bitmask in WASM linear memory.
   */
  pgMarkRect(basePtr, w, h, x0, y0, x1, y1, mask) {
    if (!this.ready || typeof this.exports.pg_mark_rect !== 'function') return 0;
    return this.exports.pg_mark_rect(basePtr | 0, w | 0, h | 0, x0 | 0, y0 | 0, x1 | 0, y1 | 0, mask | 0);
  }

  /**
   * Early-exit collision probe against a u16 bitmask in WASM linear memory (returns 0|1).
   */
  pgCheckRect(basePtr, w, h, x0, y0, x1, y1, mask) {
    if (!this.ready || typeof this.exports.pg_check_rect !== 'function') return 0;
    return this.exports.pg_check_rect(basePtr | 0, w | 0, h | 0, x0 | 0, y0 | 0, x1 | 0, y1 | 0, mask | 0);
  }

  /**
   * Cleanly tear down worker thread, waitAsync loop, and pending promises.
   */
  dispose() {
    this._waitLoopRunning = false;
    this.workerActive = false;
    this.ready = false;
    this._kpQueue = Promise.resolve();
    if (this._worker) {
      try { this._worker.terminate(); } catch (_e) { /* ignore */ }
      this._worker = null;
    }
    for (const [, pending] of this._pendingJobs.entries()) {
      pending.rej(new Error('UrtextWasmEngine disposed'));
    }
    this._pendingJobs.clear();
    this._commitListeners.clear();
  }
}

export const urtextWasm = new UrtextWasmEngine();
if (typeof window !== 'undefined') {
  window.UrtextWasm = urtextWasm;
}
