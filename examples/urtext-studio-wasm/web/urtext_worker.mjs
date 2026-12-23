// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Wave 40: Dedicated Zero-rAF Web Worker executing Rattle `urtext_engine.wasm` kernels
// directly on the shared `WebAssembly.Memory` (SharedArrayBuffer) and committing via
// `signal_commit(0)` (`ctrl[0]` monotonic version + `ctrl[8]` `0x20` atomic notify).

let exportsObj = null;

self.onmessage = async (ev) => {
  const msg = ev.data || {};
  if (msg.type === 'init') {
    if (!msg.wasmBytes || !msg.memory) {
      self.postMessage({ type: 'error', error: 'Missing wasmBytes or memory in worker init' });
      return;
    }
    try {
      const { instance } = await WebAssembly.instantiate(msg.wasmBytes, {
        env: { memory: msg.memory },
      });
      exportsObj = instance.exports;
      self.postMessage({ type: 'ready' });
    } catch (err) {
      self.postMessage({ type: 'error', error: String(err) });
    }
    return;
  }

  if (msg.type === 'job') {
    if (!exportsObj) {
      self.postMessage({ type: 'done', id: msg.id, error: 'WASM worker not initialized' });
      return;
    }
    const t0 = performance.now();
    try {
      let result = null;
      const a = msg.args || [];
      switch (msg.op) {
        case 'solve_knuth_plass':
          result = exportsObj.solve_knuth_plass(a[0], a[1], a[2], a[3]);
          break;
        case 'solve_spring_rod':
          result = exportsObj.solve_spring_rod(a[0], a[1], a[2], a[3]);
          break;
        case 'solve_guitar_viterbi':
          result = exportsObj.solve_guitar_viterbi(a[0], a[1]);
          break;
        case 'pitch_yin_f32':
          result = exportsObj.pitch_yin_f32(a[0], a[1], a[2]);
          break;
        case 'ekf_tempo_step':
          result = exportsObj.ekf_tempo_step(a[0], a[1], a[2], a[3]);
          break;
        case 'realize_performance_events':
          result = exportsObj.realize_performance_events(a[0]);
          break;
        case 'signal_commit':
          result = exportsObj.signal_commit(a[0] || 0);
          break;
        default:
          throw new Error(`Unknown WASM worker op: ${msg.op}`);
      }
      const version = msg.op === 'signal_commit'
        ? result
        : (typeof exportsObj.signal_commit === 'function' ? exportsObj.signal_commit(0) : 0);
      const us = Math.round((performance.now() - t0) * 1000);
      self.postMessage({ type: 'done', id: msg.id, result, version, us });
    } catch (err) {
      self.postMessage({ type: 'done', id: msg.id, error: String(err) });
    }
  }
};
