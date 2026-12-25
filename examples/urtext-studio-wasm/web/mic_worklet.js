// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Zero-allocation AudioWorkletProcessor for Urtext Studio.
// Streams 128-sample Web Audio render quanta (~2.67 ms @ 48 kHz) directly into
// the Rattle WASM SharedArrayBuffer PCM window (`0x1C000..0x1D000`, proved in
// `UrtextMemory.antt`) using a lock-free seqlock at `ctrl[4]` (odd = write in
// progress, even = coherent published frame).

class UrtextMicSabProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const opts = (options && options.processorOptions) || {};
    this.pcm = null;
    this.ctrl = null;
    if (opts.sab) {
      try {
        this.pcm = new Float32Array(opts.sab, opts.pcmOffset ?? 0x1C000, opts.pcmLen ?? 1024);
        this.ctrl = new Int32Array(opts.sab, opts.ctrlOffset ?? 0x0000, 16);
      } catch (_e) {
        this.pcm = null;
        this.ctrl = null;
      }
    }
  }

  process(inputs) {
    if (!this.pcm || !this.ctrl) return true;
    const input = inputs[0];
    if (!input || !input[0]) return true;
    const ch = input[0];
    const n = ch.length;
    const cap = this.pcm.length;
    if (n > 0) {
      // Lock-free seqlock: odd during in-place slide/write, even once coherent.
      // try/finally guarantees ctrl[4] can never remain permanently odd on throw.
      Atomics.add(this.ctrl, 4, 1);
      try {
        if (n < cap) {
          this.pcm.copyWithin(0, n, cap);
          this.pcm.set(ch, cap - n);
        } else {
          this.pcm.set(ch.subarray(n - cap), 0);
        }
      } finally {
        Atomics.add(this.ctrl, 4, 1);
      }
    }
    return true;
  }
}

registerProcessor('urtext-mic-sab-processor', UrtextMicSabProcessor);
