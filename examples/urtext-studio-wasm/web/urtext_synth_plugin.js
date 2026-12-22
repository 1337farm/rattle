// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Wave 46: Pluggable Physical-Modeling Instrument Synthesizer Architecture.
// Zero dependencies, zero sample blobs, zero rAF, works identically on file:// and COOP/COEP http://.
//
// Plugin contract:
//   UrtextSynth.register({
//     id: 'my-instrument',
//     name: 'My Custom Instrument',
//     category: 'plucked' | 'keyboard' | 'bowed' | 'wind' | 'percussion',
//     renderVoice({ freq, midi, velocity, durSec, sampleRate, brightness, sustainScale, fpDrop }) -> Float32Array
//   });

(function (global) {
  'use strict';

  function clamp(v, lo, hi) {
    return v < lo ? lo : (v > hi ? hi : v);
  }

  function midiToFreq(midi) {
    return 440 * Math.pow(2, (midi - 69) / 12);
  }

  // Deterministic PRNG (Mulberry32) so waveguide excitation is 100% reproducible
  function mulberry32(seed) {
    let a = seed >>> 0;
    return function () {
      a |= 0;
      a = (a + 0x6D2B79F5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  // 1. Modal Concert Grand Piano (stiff-string inharmonicity + velocity-coupled hammer + dual decay)
  const ModalPianoPlugin = {
    id: 'modal-piano',
    name: 'Modal Grand Piano',
    category: 'keyboard',
    renderVoice({ freq, midi, velocity, durSec, sampleRate, brightness = 1.0, sustainScale = 1.0 }) {
      const totalSec = clamp(durSec + 0.38, 0.18, 4.5);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);

      // Piano inharmonicity coefficient B scales with register
      const B = clamp(0.00011 * Math.pow(2, (midi - 48) / 18), 0.00005, 0.0022);
      const vel = clamp(velocity, 0.08, 1.4);
      const bright = clamp(brightness * (0.45 + vel * 0.65), 0.35, 1.8);
      const maxPartials = midi > 84 ? 6 : 10;
      const nyq = sampleRate * 0.45;
      const detuneRatio = Math.pow(2, 0.7 / 1200); // ±0.7 cent unison warmth

      // Precompute partial parameters
      const partials = [];
      for (let k = 1; k <= maxPartials; k++) {
        const fk = k * freq * Math.sqrt(1 + B * k * k);
        if (fk >= nyq) break;
        const amp = (1 / Math.pow(k, 1.42 / Math.max(0.55, bright))) * (k === 1 ? 1.0 : 0.86);
        const decayRate = (1.35 + 0.48 * Math.pow(k, 1.25) + Math.max(0, (midi - 60) * 0.035)) / clamp(sustainScale, 0.4, 2.2);
        partials.push({
          w1: (2 * Math.PI * fk) / sampleRate,
          w2: (2 * Math.PI * fk * detuneRatio) / sampleRate,
          amp,
          decay: decayRate / sampleRate,
        });
      }

      const atkSamples = Math.max(16, Math.floor(sampleRate * clamp(0.006 / Math.max(0.5, vel), 0.002, 0.012)));
      const rng = mulberry32(midi * 7919 + 17);
      const hammerLen = Math.min(n, Math.floor(sampleRate * 0.014));

      for (let i = 0; i < n; i++) {
        const atk = i < atkSamples ? i / atkSamples : 1.0;
        let s = 0;
        for (let p = 0; p < partials.length; p++) {
          const pr = partials[p];
          const env = Math.exp(-pr.decay * i);
          if (env < 1e-4) continue;
          const pair = p < 3
            ? 0.58 * Math.sin(pr.w1 * i) + 0.42 * Math.sin(pr.w2 * i)
            : Math.sin(pr.w1 * i);
          s += pr.amp * env * pair;
        }
        // Subtle felt hammer thump transient
        if (i < hammerLen) {
          const hEnv = Math.exp(-i / (hammerLen * 0.25));
          s += (rng() * 2 - 1) * 0.06 * vel * hEnv;
        }
        out[i] = s * atk * 0.36;
      }
      return out;
    },
  };

  // 2. Karplus-Strong Classical Nylon Guitar (fractional delay waveguide + pluck comb + body resonance)
  const KarplusGuitarPlugin = {
    id: 'karplus-guitar',
    name: 'Karplus-Strong Guitar',
    category: 'plucked',
    renderVoice({ freq, midi, velocity, durSec, sampleRate, brightness = 1.0, sustainScale = 1.0 }) {
      const totalSec = clamp(durSec + 0.42, 0.2, 4.0);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);

      const period = clamp(sampleRate / Math.max(40, freq), 12, 2048);
      const bufLen = Math.floor(period);
      const frac = period - bufLen;
      const delay = new Float32Array(bufLen + 2);

      // Pluck excitation: band-limited noise + pluck-position comb filter (beta = 0.24)
      const rng = mulberry32(midi * 104729 + 31);
      const pluckDelay = Math.max(1, Math.floor(bufLen * 0.24));
      let lp = 0;
      const bright = clamp(brightness * (0.55 + velocity * 0.45), 0.35, 1.5);
      const exAlpha = clamp(0.28 + 0.32 * bright, 0.2, 0.85);
      for (let i = 0; i < bufLen; i++) {
        const white = rng() * 2 - 1;
        lp = lp + exAlpha * (white - lp);
        delay[i] = lp;
      }
      // Subtract delayed excitation to model pluck position along the string
      for (let i = bufLen - 1; i >= pluckDelay; i--) {
        delay[i] -= 0.72 * delay[i - pluckDelay];
      }

      // Bridge reflection damping + stretch factor
      const loss = clamp(0.992 + 0.0055 * clamp(sustainScale, 0.5, 1.5) - (midi > 72 ? 0.002 : 0), 0.985, 0.9985);
      const blend = clamp(0.45 + 0.2 * (1 - clamp(bright, 0.4, 1.2) * 0.4), 0.35, 0.65);

      // Simple acoustic guitar Helmholtz body resonator (~105 Hz)
      const bodyW = (2 * Math.PI * 105) / sampleRate;
      let b1 = 0, b2 = 0;
      const rBody = 0.985;
      const cBody = 2 * rBody * Math.cos(bodyW);
      const r2Body = rBody * rBody;

      let ptr = 0;
      let prevSample = 0;
      for (let i = 0; i < n; i++) {
        const nextPtr = (ptr + 1) % bufLen;
        const curr = delay[ptr] * (1 - frac) + delay[nextPtr] * frac;
        const filtered = loss * ((1 - blend) * curr + blend * prevSample);
        prevSample = curr;
        delay[ptr] = filtered;
        ptr = nextPtr;

        // Subtle body resonance blend
        const bodyOut = curr * 0.14 + cBody * b1 - r2Body * b2;
        b2 = b1;
        b1 = bodyOut;
        out[i] = clamp((curr * 0.86 + bodyOut * 0.28) * 0.55, -0.98, 0.98);
      }
      return out;
    },
  };

  // 3. Bowed String Ensemble (Helmholtz stick-slip sawtooth + vibrato + corpus warmth)
  const BowedStringsPlugin = {
    id: 'bowed-strings',
    name: 'Bowed Strings',
    category: 'bowed',
    renderVoice({ freq, midi, velocity, durSec, sampleRate, brightness = 1.0 }) {
      const totalSec = clamp(durSec + 0.28, 0.18, 4.5);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);

      const atkSamples = Math.max(64, Math.floor(sampleRate * clamp(0.065 / Math.max(0.6, velocity), 0.025, 0.11)));
      const relSamples = Math.max(64, Math.floor(sampleRate * 0.16));
      const vibRate = 5.4;
      const vibDepth = 0.007; // ~12 cents
      const bright = clamp(brightness * (0.5 + velocity * 0.5), 0.35, 1.5);
      const cutAlpha = clamp((freq * (2.6 + 2.2 * bright)) / sampleRate, 0.03, 0.45);

      let phase1 = 0;
      let phase2 = 0.37;
      let lp1 = 0;
      let lp2 = 0;
      for (let i = 0; i < n; i++) {
        const t = i / sampleRate;
        const vibEnv = clamp((t - 0.14) / 0.22, 0, 1);
        const vib = 1 + vibEnv * vibDepth * Math.sin(2 * Math.PI * vibRate * t);
        const f1 = freq * vib;
        const f2 = freq * 1.0028 * (1 - vibEnv * vibDepth * 0.6 * Math.sin(2 * Math.PI * (vibRate * 0.93) * t));
        phase1 = (phase1 + f1 / sampleRate) % 1;
        phase2 = (phase2 + f2 / sampleRate) % 1;
        const raw = ((2 * phase1 - 1) * 0.62 + (2 * phase2 - 1) * 0.38);
        lp1 += cutAlpha * (raw - lp1);
        lp2 += cutAlpha * 0.85 * (lp1 - lp2);

        let env = 1.0;
        if (i < atkSamples) env = i / atkSamples;
        else if (i > n - relSamples) env = Math.max(0, (n - i) / relSamples);
        out[i] = lp2 * env * 0.45;
      }
      return out;
    },
  };

  // 4. Baroque Pipe Organ (Principal 8' + Octave 4' + Superoctave 2' + chiff onset)
  const BaroqueOrganPlugin = {
    id: 'baroque-organ',
    name: 'Baroque Pipe Organ',
    category: 'wind',
    renderVoice({ freq, midi, durSec, sampleRate, brightness = 1.0 }) {
      const totalSec = clamp(durSec + 0.14, 0.15, 4.5);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);
      const nyq = sampleRate * 0.44;
      const stops = [
        [1, 1.0],
        [2, 0.58 * brightness],
        [3, 0.28 * brightness],
        [4, 0.36 * brightness],
        [6, 0.14 * brightness],
        [8, 0.12 * brightness],
      ].filter(([m]) => m * freq < nyq);

      const atkSamples = Math.max(32, Math.floor(sampleRate * 0.014));
      const relSamples = Math.max(48, Math.floor(sampleRate * 0.06));
      const chiffLen = Math.min(n, Math.floor(sampleRate * 0.022));
      const rng = mulberry32(midi * 4099 + 7);
      let chiffLp = 0;

      for (let i = 0; i < n; i++) {
        let s = 0;
        for (let k = 0; k < stops.length; k++) {
          const mult = stops[k][0];
          const amp = stops[k][1];
          s += amp * Math.sin((2 * Math.PI * freq * mult * i) / sampleRate);
        }
        if (i < chiffLen) {
          chiffLp = chiffLp * 0.7 + (rng() * 2 - 1) * 0.3;
          s += chiffLp * 0.22 * (1 - i / chiffLen);
        }
        let env = 1.0;
        if (i < atkSamples) env = i / atkSamples;
        else if (i > n - relSamples) env = Math.max(0, (n - i) / relSamples);
        out[i] = s * env * 0.22;
      }
      return out;
    },
  };

  class SynthPluginRegistry {
    constructor() {
      this._plugins = new Map();
      this._activeId = 'auto'; // 'auto' picks per-score instrument, or explicit plugin id
      this._bufferCache = new Map();
      this._maxCache = 180;
      this._listeners = new Set();

      this.register(ModalPianoPlugin);
      this.register(KarplusGuitarPlugin);
      this.register(BowedStringsPlugin);
      this.register(BaroqueOrganPlugin);
    }

    register(plugin) {
      if (!plugin || !plugin.id || typeof plugin.renderVoice !== 'function') {
        throw new Error('Synth plugin requires { id, name, renderVoice(params) }');
      }
      this._plugins.set(plugin.id, {
        id: String(plugin.id),
        name: String(plugin.name || plugin.id),
        category: String(plugin.category || 'custom'),
        renderVoice: plugin.renderVoice,
      });
      this._bufferCache.clear();
      this._emit();
      return this;
    }

    unregister(id) {
      const ok = this._plugins.delete(id);
      if (this._activeId === id) this._activeId = 'auto';
      this._bufferCache.clear();
      this._emit();
      return ok;
    }

    list() {
      return Array.from(this._plugins.values()).map(({ id, name, category }) => ({ id, name, category }));
    }

    get(id) {
      return this._plugins.get(id) || null;
    }

    setActive(id) {
      if (id === 'auto' || this._plugins.has(id)) {
        this._activeId = id;
        this._emit();
        return true;
      }
      return false;
    }

    getActive() {
      return this._activeId;
    }

    onChange(fn) {
      if (typeof fn === 'function') this._listeners.add(fn);
      return () => this._listeners.delete(fn);
    }

    _emit() {
      for (const fn of this._listeners) {
        try { fn(this.list(), this._activeId); } catch (_e) { /* isolate */ }
      }
    }

    resolvePlugin(scoreInstrument) {
      if (this._activeId !== 'auto' && this._plugins.has(this._activeId)) {
        return this._plugins.get(this._activeId);
      }
      const inst = String(scoreInstrument || 'piano').toLowerCase();
      if (inst.includes('guitar') || inst.includes('harp') || inst.includes('lute')) {
        return this._plugins.get('karplus-guitar') || this._plugins.get('modal-piano');
      }
      if (inst.includes('violin') || inst.includes('viola') || inst.includes('cello') || inst.includes('string')) {
        return this._plugins.get('bowed-strings') || this._plugins.get('modal-piano');
      }
      if (inst.includes('organ') || inst.includes('choir') || inst.includes('vocal')) {
        return this._plugins.get('baroque-organ') || this._plugins.get('modal-piano');
      }
      return this._plugins.get('modal-piano') || this._plugins.values().next().value;
    }

    renderPcm(pluginId, params) {
      const plugin = this._plugins.get(pluginId) || this.resolvePlugin(pluginId);
      if (!plugin) throw new Error(`No synth plugin registered for ${pluginId}`);
      const midi = params.midi != null ? params.midi : 60;
      const freq = params.freq || midiToFreq(midi);
      const sampleRate = params.sampleRate || 44100;
      return plugin.renderVoice({
        freq,
        midi,
        velocity: params.velocity != null ? params.velocity : 0.72,
        durSec: params.durSec != null ? params.durSec : 0.6,
        sampleRate,
        brightness: params.brightness != null ? params.brightness : 1.0,
        sustainScale: params.sustainScale != null ? params.sustainScale : 1.0,
        fpDrop: Boolean(params.fpDrop),
      });
    }

    playNote(ctx, masterGain, activeVoices, { midi, durSec, instrument, time, volume = 0.72, opts = {} }) {
      const plugin = this.resolvePlugin(instrument);
      if (!plugin || !ctx) return false;

      const sampleRate = ctx.sampleRate || 44100;
      const chordSize = Math.max(1, opts.chordSize || 1);
      const gate = opts.gate != null ? opts.gate : 0.90;
      const brightness = opts.brightness != null ? opts.brightness : 1.0;
      const sustainScale = opts.sustainScale != null ? opts.sustainScale : 1.0;
      const safeDur = Math.max(gate < 0.55 ? 0.06 : 0.1, durSec * gate);

      // Quantize cache key to avoid unbounded buffer churn while keeping dynamic sensitivity
      const velBucket = Math.round(clamp(volume, 0.1, 1.4) * 5);
      const durBucket = Math.min(20, Math.max(1, Math.round(safeDur * 4)));
      const cacheKey = `${plugin.id}|${midi}|${velBucket}|${durBucket}|${sampleRate}`;

      let audioBuf = this._bufferCache.get(cacheKey);
      if (!audioBuf) {
        const pcm = plugin.renderVoice({
          freq: midiToFreq(midi),
          midi,
          velocity: clamp(volume, 0.1, 1.4),
          durSec: safeDur,
          sampleRate,
          brightness,
          sustainScale,
          fpDrop: Boolean(opts.fpDrop),
        });
        audioBuf = ctx.createBuffer(1, pcm.length, sampleRate);
        audioBuf.getChannelData(0).set(pcm);
        if (this._bufferCache.size >= this._maxCache) {
          const oldest = this._bufferCache.keys().next().value;
          this._bufferCache.delete(oldest);
        }
        this._bufferCache.set(cacheKey, audioBuf);
      }

      const src = ctx.createBufferSource();
      src.buffer = audioBuf;
      const gain = ctx.createGain();
      const chordNorm = 1 / Math.pow(chordSize, 0.28);
      const lowLift = midi < 62 ? 1 + clamp((62 - midi) / 34, 0, 1) * 0.7 : 1.0;
      const effGain = clamp(volume * chordNorm * lowLift * 0.85, 0.04, 1.6);

      const rel = opts.releaseSec != null ? opts.releaseSec : 0.14;
      const tEnd = time + safeDur + rel;
      gain.gain.setValueAtTime(effGain, time);
      if (opts.fpDrop) {
        gain.gain.exponentialRampToValueAtTime(Math.max(0.001, effGain * 0.28), time + Math.min(0.12, safeDur * 0.5));
      }
      gain.gain.setValueAtTime(Math.max(0.001, effGain), Math.max(time + 0.02, time + safeDur));
      gain.gain.exponentialRampToValueAtTime(0.0002, tEnd);
      gain.gain.linearRampToValueAtTime(0, tEnd + 0.01);

      src.connect(gain).connect(masterGain);
      const voiceRec = { gain, nodes: [src], startTime: time };
      if (activeVoices) activeVoices.add(voiceRec);
      src.onended = () => {
        if (activeVoices) activeVoices.delete(voiceRec);
        try { src.disconnect(); gain.disconnect(); } catch (_e) { /* ignore */ }
      };
      src.start(time);
      src.stop(tEnd + 0.02);
      return true;
    }
  }

  const UrtextSynth = new SynthPluginRegistry();
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = UrtextSynth;
  }
  global.UrtextSynth = UrtextSynth;
})(typeof window !== 'undefined' ? window : globalThis);
