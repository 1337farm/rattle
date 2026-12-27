// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Wave 46-47: Pluggable Physical-Modeling Instrument Synthesizer Architecture
// with Per-Staff / Multi-Part Instrument Routing (Solo Violin, Bassoon, Modal Piano,
// Karplus-Strong Guitar, Bowed Strings, Baroque Pipe Organ).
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

  // 4096-entry sine LUT for fast real-time additive/waveguide synthesis (SNR > 78 dB)
  const SIN_SIZE = 4096;
  const SIN_MASK = SIN_SIZE - 1;
  const SIN_SCALE = SIN_SIZE / (2 * Math.PI);
  const SIN_TABLE = new Float32Array(SIN_SIZE);
  for (let i = 0; i < SIN_SIZE; i++) {
    SIN_TABLE[i] = Math.sin((i / SIN_SIZE) * 2 * Math.PI);
  }

  function clamp(v, lo, hi) {
    return v < lo ? lo : (v > hi ? hi : v);
  }

  function midiToFreq(midi) {
    return Number.isFinite(midi) ? 440 * Math.pow(2, (midi - 69) / 12) : 440;
  }

  // Deterministic PRNG (Mulberry32) so waveguide/reed excitation is 100% reproducible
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

  // Stateful biquad bandpass/peaking helper for acoustic body & woodwind formants
  function makeBandpass(fc, Q, sampleRate) {
    const f = clamp(fc, 40, sampleRate * 0.42);
    const w0 = (2 * Math.PI * f) / sampleRate;
    const alpha = Math.sin(w0) / (2 * Math.max(0.5, Q));
    const a0 = 1 + alpha;
    return {
      b0: alpha / a0,
      b1: 0,
      b2: -alpha / a0,
      a1: (-2 * Math.cos(w0)) / a0,
      a2: (1 - alpha) / a0,
      x1: 0, x2: 0, y1: 0, y2: 0,
      step(x) {
        const y = this.b0 * x + this.b1 * this.x1 + this.b2 * this.x2 - this.a1 * this.y1 - this.a2 * this.y2;
        this.x2 = this.x1; this.x1 = x;
        this.y2 = this.y1; this.y1 = y;
        return y;
      },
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

      const B = clamp(0.00011 * Math.pow(2, (midi - 48) / 18), 0.00005, 0.0022);
      const vel = clamp(velocity, 0.08, 1.4);
      const bright = clamp(brightness * (0.45 + vel * 0.65), 0.35, 1.8);
      const maxPartials = midi > 84 ? 6 : 10;
      const nyq = sampleRate * 0.45;
      const detuneRatio = Math.pow(2, 0.7 / 1200);

      const pStep1 = new Float64Array(maxPartials);
      const pStep2 = new Float64Array(maxPartials);
      const pPhase1 = new Float64Array(maxPartials);
      const pPhase2 = new Float64Array(maxPartials);
      const pAmp = new Float64Array(maxPartials);
      const pEnv = new Float64Array(maxPartials);
      const pEnvMul = new Float64Array(maxPartials);
      let pCount = 0;
      const twoPiSrScale = (2 * Math.PI * SIN_SCALE) / sampleRate;
      const susClamped = clamp(sustainScale, 0.4, 2.2);
      for (let k = 1; k <= maxPartials; k++) {
        const fk = k * freq * Math.sqrt(1 + B * k * k);
        if (fk >= nyq) break;
        const amp = (1 / Math.pow(k, 1.42 / Math.max(0.55, bright))) * (k === 1 ? 1.0 : 0.86);
        const decayRate = (1.35 + 0.48 * Math.pow(k, 1.25) + Math.max(0, (midi - 60) * 0.035)) / susClamped;
        pStep1[pCount] = fk * twoPiSrScale;
        pStep2[pCount] = fk * detuneRatio * twoPiSrScale;
        pAmp[pCount] = amp;
        pEnv[pCount] = 1.0;
        pEnvMul[pCount] = Math.exp(-decayRate / sampleRate);
        pCount++;
      }

      const atkSamples = Math.max(16, Math.floor(sampleRate * clamp(0.006 / Math.max(0.5, vel), 0.002, 0.012)));
      const invAtk = 1 / atkSamples;
      const rng = mulberry32(midi * 7919 + 17);
      const hammerLen = Math.min(n, Math.floor(sampleRate * 0.014));
      const hammerMul = Math.exp(-1 / (hammerLen * 0.25));
      let hEnv = 0.06 * vel;

      for (let i = 0; i < n; i++) {
        const atk = i < atkSamples ? i * invAtk : 1.0;
        let s = 0;
        for (let p = 0; p < pCount; p++) {
          const env = pEnv[p];
          if (env < 1e-4) continue;
          const ph1 = pPhase1[p];
          let pair = SIN_TABLE[ph1 & SIN_MASK];
          if (p < 3) {
            const ph2 = pPhase2[p];
            pair = 0.58 * pair + 0.42 * SIN_TABLE[ph2 & SIN_MASK];
            pPhase2[p] = ph2 + pStep2[p];
          }
          pPhase1[p] = ph1 + pStep1[p];
          pEnv[p] = env * pEnvMul[p];
          s += pAmp[p] * env * pair;
        }
        if (i < hammerLen) {
          s += (rng() * 2 - 1) * hEnv;
          hEnv *= hammerMul;
        }
        out[i] = s * atk * 0.36;
      }
      return applyTailFade(out, sampleRate, 32);
    },
  };

  // Biquad peaking/notch filter for realistic multi-mode acoustic body & bore response
  function makePeakNotch(fc, Q, gainDb, sampleRate) {
    const f = clamp(fc, 40, sampleRate * 0.42);
    const A = Math.pow(10, gainDb / 40);
    const w0 = (2 * Math.PI * f) / sampleRate;
    const alpha = Math.sin(w0) / (2 * Math.max(0.5, Q));
    const cosW0 = Math.cos(w0);
    const b0 = 1 + alpha * A;
    const b1 = -2 * cosW0;
    const b2 = 1 - alpha * A;
    const a0 = 1 + alpha / A;
    const a1 = -2 * cosW0;
    const a2 = 1 - alpha / A;
    return {
      b0: b0 / a0, b1: b1 / a0, b2: b2 / a0,
      a1: a1 / a0, a2: a2 / a0,
      x1: 0, x2: 0, y1: 0, y2: 0,
      step(x) {
        const y = this.b0 * x + this.b1 * this.x1 + this.b2 * this.x2 - this.a1 * this.y1 - this.a2 * this.y2;
        this.x2 = this.x1; this.x1 = x;
        this.y2 = this.y1; this.y1 = y;
        return y;
      },
    };
  }


  // Flat typed-array biquad bank (eliminates per-sample method dispatch & object field lookups)
  function makeBiquadBank(filters) {
    const m = filters.length;
    const b0 = new Float64Array(m);
    const b1 = new Float64Array(m);
    const b2 = new Float64Array(m);
    const a1 = new Float64Array(m);
    const a2 = new Float64Array(m);
    const x1 = new Float64Array(m);
    const x2 = new Float64Array(m);
    const y1 = new Float64Array(m);
    const y2 = new Float64Array(m);
    for (let k = 0; k < m; k++) {
      const f = filters[k];
      b0[k] = f.b0; b1[k] = f.b1; b2[k] = f.b2;
      a1[k] = f.a1; a2[k] = f.a2;
    }
    return { m, b0, b1, b2, a1, a2, x1, x2, y1, y2 };
  }

  // 1st-order DC blocker (removes waveshaping / feedback-loop DC bias)
  function applyDcBlock(buf, sampleRate) {
    const R = Math.max(0.985, Math.min(0.9985, 1 - (2 * Math.PI * 18) / sampleRate));
    let x1 = 0, y1 = 0;
    for (let i = 0; i < buf.length; i++) {
      const x = buf[i];
      const y = x - x1 + R * y1;
      x1 = x;
      y1 = y;
      buf[i] = y;
    }
    return buf;
  }

  // Smooth tail fade so voices never click at buffer boundary
  function applyTailFade(buf, sampleRate, ms) {
    const fade = Math.min(Math.floor(buf.length * 0.25), Math.max(16, Math.floor((ms / 1000) * sampleRate)));
    const start = buf.length - fade;
    for (let i = 0; i < fade; i++) {
      const u = 1 - i / fade;
      buf[start + i] *= u * u * (3 - 2 * u);
    }
    return buf;
  }

  // Gentle per-voice RMS leveler (keeps adjacent strings/registers balanced without flattening dynamics)
  function levelVoice(buf, targetRms, maxPeak) {
    let sumSq = 0, peak = 0;
    for (let i = 0; i < buf.length; i++) {
      const v = buf[i];
      sumSq += v * v;
      const a = Math.abs(v);
      if (a > peak) peak = a;
    }
    const rms = Math.sqrt(sumSq / Math.max(1, buf.length));
    if (rms < 1e-6) return buf;
    const g = Math.min(targetRms / rms, maxPeak / Math.max(peak, 1e-6), 2.8);
    for (let i = 0; i < buf.length; i++) {
      buf[i] = clamp(buf[i] * g, -0.98, 0.98);
    }
    return buf;
  }

  // Subtle chamber early reflections (gives woody acoustic space without washing out articulation)
  function applyChamberSpace(buf, sampleRate, wet, ms1, ms2) {
    const n = buf.length;
    const d1 = Math.max(8, Math.floor((ms1 / 1000) * sampleRate));
    const d2 = Math.max(12, Math.floor((ms2 / 1000) * sampleRate));
    const copy = new Float32Array(buf);
    let lp = 0;
    for (let i = 0; i < n; i++) {
      const r1 = i >= d1 ? copy[i - d1] : 0;
      const r2 = i >= d2 ? copy[i - d2] : 0;
      lp = lp * 0.62 + (r1 * 0.60 + r2 * 0.40) * 0.38;
      buf[i] = clamp(copy[i] * (1 - wet * 0.35) + lp * wet, -0.98, 0.98);
    }
    return buf;
  }

  // 2. Solo Violin — Bowed-String Stick-Slip Physics + 14-Mode Dark Guarneri Corpus + Human Vibrato Shimmer
  const SoloViolinPlugin = {
    id: 'violin',
    name: 'Solo Violin',
    category: 'bowed',
    renderVoice({ freq, midi, velocity, durSec, sampleRate, brightness = 1.0, fpDrop = false }) {
      const totalSec = clamp(durSec + 0.28, 0.16, 4.5);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);

      const vel = clamp(velocity, 0.12, 1.4);
      const bright = clamp(brightness * (0.56 + vel * 0.44), 0.4, 1.55);
      const rng = mulberry32(midi * 6271 + 43);

      // Select physical open string (G3=55, D4=62, A4=69, E5=76) for authentic string thickness & beta
      const stringBeta = midi < 62 ? 0.148 : (midi < 69 ? 0.136 : (midi < 76 ? 0.124 : 0.112));
      const beta = clamp(stringBeta + (0.9 - clamp(vel, 0.3, 1.2)) * 0.025, 0.095, 0.185);
      const nyq = sampleRate * 0.43;

      // 14-mode dark, warm Guarneri-inspired violin body admittance (sharp peaks + deep notches)
      // Vibrato sweeping pitch across these peaks/valleys creates unmistakable live violin shimmer.
      const bodyBank = makeBiquadBank([
        makePeakNotch(272, 10.0,  7.5, sampleRate),  // A0 Helmholtz air cavity
        makePeakNotch(402,  8.5, -5.5, sampleRate),  // CBR cavity dip
        makePeakNotch(468, 12.0,  8.2, sampleRate),  // B1- dark chest warmth
        makePeakNotch(528, 11.0,  6.2, sampleRate),  // B1+ singing core
        makePeakNotch(680,  7.0, -4.8, sampleRate),  // inter-mode valley
        makePeakNotch(845,  8.5,  5.0, sampleRate),  // lower bout warmth
        makePeakNotch(1015, 7.5, -5.2, sampleRate),  // anti-boxy notch
        makePeakNotch(1190, 9.0,  4.4, sampleRate),  // upper bout resonance
        makePeakNotch(1420, 8.0,  3.2, sampleRate),  // vowel/singing formant
        makePeakNotch(1680, 7.5, -4.5, sampleRate),  // anti-nasal dip
        makePeakNotch(1960, 6.5,  2.8 * bright, sampleRate), // restrained dark bridge hill
        makePeakNotch(2280, 7.0,  1.8 * bright, sampleRate), // warm bow clarity
        makePeakNotch(2780, 6.0, -6.5, sampleRate),  // anti-screech dip
        makePeakNotch(3350, 5.5, -4.0, sampleRate),  // smooth upper taper
      ]);
      const vbM = bodyBank.m, vb0 = bodyBank.b0, vb1 = bodyBank.b1, vb2 = bodyBank.b2;
      const va1 = bodyBank.a1, va2 = bodyBank.a2, vx1 = bodyBank.x1, vx2 = bodyBank.x2;
      const vy1 = bodyBank.y1, vy2 = bodyBank.y2;

      // Attack/release envelopes modeled on real bow catch, steady draw, and lift
      const isShort = durSec < 0.24;
      const atkSec = isShort ? clamp(0.022 / Math.max(0.6, vel), 0.014, 0.032) : clamp(0.068 / Math.max(0.55, vel), 0.036, 0.095);
      const atkSamples = Math.max(48, Math.floor(sampleRate * atkSec));
      const relSamples = Math.max(64, Math.floor(sampleRate * (isShort ? 0.095 : 0.165)));
      const rosinLen = Math.min(n, Math.floor(sampleRate * 0.055));

      // Human vibrato blooms only on sustained notes; rate drifts gently like a real left hand
      const vibAllowed = durSec >= 0.30;
      const baseVibRate = 5.25 + (rng() - 0.5) * 0.45;
      const maxVibDepth = vibAllowed ? (midi >= 74 ? 0.0052 : 0.0066) : 0;
      const scoopCents = isShort ? -3.0 : -7.5; // natural bow-catch pitch settling
      const scoopDecay = sampleRate * 0.038;

      // Precompute bow-position comb-weighted harmonic stack (authentic Helmholtz corner minus beta nodes)
      const maxH = midi < 62 ? 16 : (midi < 72 ? 13 : 10);
      const hMult = new Float64Array(maxH);
      const hAmp = new Float64Array(maxH);
      let hCount = 0;
      const hiReg = clamp((midi - 67) / 14, 0, 1);
      for (let k = 1; k <= maxH; k++) {
        const fk = k * freq;
        if (fk >= nyq) break;
        const comb = Math.abs(Math.sin(Math.PI * k * beta)) + 0.14;
        // Dark spruce rolloff with register-aware bridge hill (alive H2/H3 on A5/E5, warm G3/D4)
        const bridgeBoost = fk > 1500 && fk < 3200 ? (1.0 + 0.55 * hiReg) : 1.0;
        const roll = (1 / Math.pow(k, (1.02 - 0.16 * hiReg) + (fk > 3400 ? 0.32 : 0))) * bridgeBoost;
        // Slight string stiffness dispersion keeps overtones organic (not sterile integer ratios)
        const stiff = Math.sqrt(1 + 0.00004 * k * k);
        hMult[hCount] = k * stiff * (2 * Math.PI * SIN_SCALE);
        hAmp[hCount] = comb * roll;
        hCount++;
      }
      const vlnScoopEnd = Math.floor(scoopDecay * 7.5);
      const invSr = 1 / sampleRate;
      const twoPiInvSr = (2 * Math.PI) * invSr;
      const rosinEnd = rosinLen;
      const invRosinTau = 1 / (rosinLen * 0.38);
      const rosinDecay = Math.exp(-invRosinTau);
      const rosinScale = 0.6 + 0.4 * bright;
      const rosinSustain = 0.012 * rosinScale;
      let rosinEnv = 0.13 * rosinScale;
      const satGain = 0.95 + 0.55 * vel;
      const invScoopDecay = 1 / scoopDecay;
      const scoopDecayMul = Math.exp(-invScoopDecay);
      let scoopEnv = scoopCents * (Math.LN2 / 1200);

      let phase = rng(); // avoid identical phase locking across overlapping notes
      let vibPhase = rng() * Math.PI * 2;
      let lpRosin = 0;
      let lpOut = 0;
      const bowDriftRate = 2 * Math.PI * (1.8 + rng() * 0.9) / sampleRate;
      const vibDriftScale = bowDriftRate * 0.6 * SIN_SCALE;
      const vibStartSample = Math.floor(0.12 * sampleRate);
      const vibFullSample = Math.floor(0.36 * sampleRate);
      const invVibRamp = 1 / Math.max(1, vibFullSample - vibStartSample);
      const topLpAlpha = clamp(((midi >= 74 ? 5400 : 4100) * bright) / sampleRate, 0.14, 0.78);

      for (let i = 0; i < n; i++) {
        const t = i * invSr;
        // Attack pitch scoop (recurrence, skipped once settled) + organic drifting vibrato
        const scoopRatio = i < vlnScoopEnd ? Math.exp(scoopEnv) : 1.0;
        scoopEnv *= scoopDecayMul;
        let vibRatio = 1.0;
        if (vibAllowed && i > vibStartSample) {
          const vibEnv = i < vibFullSample ? (i - vibStartSample) * invVibRamp : 1.0;
          const instVibRate = baseVibRate + 0.32 * SIN_TABLE[(i * vibDriftScale) & SIN_MASK];
          vibPhase += twoPiInvSr * instVibRate;
          vibRatio = 1 + vibEnv * maxVibDepth * SIN_TABLE[(vibPhase * SIN_SCALE) & SIN_MASK];
        }
        const fInst = freq * scoopRatio * vibRatio;

        phase = (phase + fInst * invSr);
        if (phase >= 1) phase -= 1;

        // Bow-string friction excitation (flat typed-array LUT loop)
        let str = 0;
        for (let h = 0; h < hCount; h++) {
          str += hAmp[h] * SIN_TABLE[(phase * hMult[h]) & SIN_MASK];
        }
        // Subtle nonlinear bow-hair grip saturation
        str = Math.tanh(str * satGain) * 0.62;

        // Micro-jittered rosin bow noise (concentrated in bow catch, whisper-soft during sustain)
        const noise = rng() * 2 - 1;
        lpRosin = lpRosin * 0.78 + noise * 0.22;
        const rosinAmt = i < rosinEnd ? rosinEnv : rosinSustain;
        rosinEnv *= rosinDecay;
        let sig = str + lpRosin * rosinAmt;

        // Run through 14-mode dark Guarneri body admittance bank (flat typed arrays)
        for (let f = 0; f < vbM; f++) {
          const y = vb0[f] * sig + vb1[f] * vx1[f] + vb2[f] * vx2[f] - va1[f] * vy1[f] - va2[f] * vy2[f];
          vx2[f] = vx1[f]; vx1[f] = sig;
          vy2[f] = vy1[f]; vy1[f] = y;
          sig = y;
        }
        lpOut += topLpAlpha * (sig - lpOut);

        // Bow pressure/speed envelope (gentle swell across the bow stroke + optional fp drop)
        let env = 1.0;
        if (i < atkSamples) {
          const u = i / atkSamples;
          env = u * u * (3 - 2 * u);
        } else if (i > n - relSamples) {
          const u = Math.max(0, (n - i) / relSamples);
          env = u * u * (3 - 2 * u);
        }
        const bowSwell = 1.0 + 0.08 * Math.sin(Math.PI * clamp(i / Math.max(1, n), 0, 1))
          + 0.03 * Math.sin(i * bowDriftRate);
        if (fpDrop && t > 0.08) {
          env *= 0.45 + 0.55 * Math.exp(-(t - 0.08) * 9.0);
        }

        out[i] = clamp(lpOut * env * bowSwell * 0.95, -0.98, 0.98);
      }

      applyChamberSpace(out, sampleRate, 0.18, 11.5, 19.3);
      applyDcBlock(out, sampleRate);
      applyTailFade(out, sampleRate, 28);
      const targetVlnRms = clamp(0.165 + (vel - 0.7) * 0.045, 0.11, 0.22);
      return levelVoice(out, targetVlnRms, 0.62);
    },
  };

  // 3. Bassoon — Weak-Fundamental Heckel Conical-Bore + Hollow Inter-Formant Notch + Real Double-Reed Nuances
  const BassoonPlugin = {
    id: 'bassoon',
    name: 'Bassoon',
    category: 'wind',
    renderVoice({ freq, midi, velocity, durSec, sampleRate, brightness = 1.0, fpDrop = false }) {
      const totalSec = clamp(durSec + 0.22, 0.16, 4.5);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);

      const vel = clamp(velocity, 0.12, 1.4);
      const bright = clamp(brightness * (0.54 + vel * 0.46), 0.38, 1.48);
      const rng = mulberry32(midi * 8191 + 97);
      const nyq = sampleRate * 0.42;

      // Authentic Heckel maple bassoon formant + hollow notch curve:
      // Strong ~445 Hz singing "oh/oo" core, deep ~725 Hz hollow notch (removes boxy synth buzz!),
      // woody ~1060 Hz reed presence (rich overtones, NOT bright, NOT muffled), smooth rolloff above ~2 kHz.
      const boreBank = makeBiquadBank([
        makePeakNotch(195,  3.2,  4.5, sampleRate),  // low wooden chest anchor
        makePeakNotch(445,  5.5,  9.2, sampleRate),  // F1 primary bassoon singing formant
        makePeakNotch(725,  4.2, midi >= 56 ? -5.8 : -9.8, sampleRate),  // hollow woody inter-formant notch (softer in tenor)
        makePeakNotch(1060, 5.2,  6.8 * bright, sampleRate), // F2 double-reed presence
        makePeakNotch(1480, 4.8,  2.8 * bright, sampleRate), // F3 cane articulation overtone
        makePeakNotch(2150, 3.2, -8.5, sampleRate),  // eliminate harsh nasal/reed fizz
      ]);
      const bbM = boreBank.m, bb0 = boreBank.b0, bb1 = boreBank.b1, bb2 = boreBank.b2;
      const ba1 = boreBank.a1, ba2 = boreBank.a2, bx1 = boreBank.x1, bx2 = boreBank.x2;
      const by1 = boreBank.y1, by2 = boreBank.y2;

      // Register-authentic harmonic weights:
      // In real bassoon low register (G2–G3), fundamental k=1 is WEAKER than harmonics 2, 3, and 4!
      const lowRegBlend = clamp((58 - midi) / 16, 0, 1); // 1.0 around G2, 0.0 around Bb3+
      const maxH = midi < 50 ? 15 : (midi < 62 ? 12 : 9);
      const hMult = new Float64Array(maxH);
      const hAmp = new Float64Array(maxH);
      let hCount = 0;
      for (let k = 1; k <= maxH; k++) {
        const fk = k * freq;
        if (fk >= nyq) break;
        let w;
        const tenorBlend = clamp((midi - 54) / 13, 0, 1);
        if (k === 1) {
          w = 1.0 - 0.62 * lowRegBlend; // ~0.38 on low G2 (missing/weak fundamental!)
        } else if (k === 2) {
          w = 0.88 + 0.34 * lowRegBlend + 0.28 * tenorBlend; // octave warmth + tenor reed core
        } else if (k === 3) {
          w = 0.72 + 0.62 * lowRegBlend + 0.22 * tenorBlend; // iconic 3rd-harmonic woody roar
        } else if (k === 4) {
          w = 0.54 + 0.52 * lowRegBlend + 0.16 * tenorBlend;
        } else if (k <= 6) {
          w = 0.42 / Math.pow(k - 3, 0.58);
        } else {
          w = 0.28 / Math.pow(k - 4, 1.05);
        }
        hMult[hCount] = k * (2 * Math.PI * SIN_SCALE);
        hAmp[hCount] = w;
        hCount++;
      }

      const isShort = durSec < 0.24;
      const atkSec = isShort ? clamp(0.018 / Math.max(0.65, vel), 0.011, 0.025) : clamp(0.036 / Math.max(0.6, vel), 0.022, 0.052);
      const atkSamples = Math.max(36, Math.floor(sampleRate * atkSec));
      const relSamples = Math.max(56, Math.floor(sampleRate * (isShort ? 0.075 : 0.115)));
      const chiffLen = Math.min(n, Math.floor(sampleRate * 0.034));

      // Wind player nuances: subtle tongued pitch lock + restrained singing vibrato only on long notes
      const vibAllowed = durSec >= 0.36;
      const baseVibRate = 4.65 + (rng() - 0.5) * 0.35;
      const maxVibDepth = vibAllowed ? 0.0029 : 0; // delicate ~5 cent wind vibrato
      const tongueScoopCents = isShort ? -5.0 : -11.0;
      const scoopDecay = sampleRate * 0.024;
      const breathDriftRate = 2 * Math.PI * (2.1 + rng() * 0.7) / sampleRate;
      const lowRollAlpha = clamp((2650 * bright) / sampleRate, 0.12, 0.50);

      const bsnScoopEnd = Math.floor(scoopDecay * 7.5);
      const bsnInvSr = 1 / sampleRate;
      const bsnTwoPiInvSr = (2 * Math.PI) * bsnInvSr;
      const bsnReedDrive = (0.85 + 0.42 * vel) * 0.56;
      const invChiffTau = 1 / (chiffLen * 0.36);
      let phase = rng();
      let vibPhase = rng() * Math.PI * 2;
      let chiffLp = 0;
      let breathLp = 0;
      let lpOut = 0;

      for (let i = 0; i < n; i++) {
        const t = i / sampleRate;

        const scoopRatio = i < bsnScoopEnd ? Math.pow(2, (tongueScoopCents * Math.exp(-i / scoopDecay)) / 1200) : 1.0;
        let fInst = freq * scoopRatio;
        if (vibAllowed && t > 0.18) {
          const vibEnv = t < 0.44 ? (t - 0.18) / 0.26 : 1.0;
          vibPhase += bsnTwoPiInvSr * (baseVibRate + 0.18 * SIN_TABLE[((i * breathDriftRate) * SIN_SCALE) & SIN_MASK]);
          fInst *= (1 + vibEnv * maxVibDepth * SIN_TABLE[(vibPhase * SIN_SCALE) & SIN_MASK]);
        }

        phase = (phase + fInst * bsnInvSr);
        if (phase >= 1) phase -= 1;

        // Asymmetric double-reed conical-bore pressure wave (flat typed-array LUT loop)
        let bore = 0;
        for (let h = 0; h < hCount; h++) {
          const off = h === 1 ? (0.12 * SIN_SCALE) : 0;
          bore += hAmp[h] * SIN_TABLE[(phase * hMult[h] + off) & SIN_MASK];
        }
        const reed = Math.tanh(bore * bsnReedDrive) * 0.78;

        // Tongued woody chiff on attack + ultra-subtle living breath air through the bore
        const nSample = rng() * 2 - 1;
        let air = 0;
        if (i < chiffLen) {
          chiffLp = chiffLp * 0.72 + nSample * 0.28;
          air += chiffLp * 0.16 * Math.exp(-i * invChiffTau);
        }
        breathLp = breathLp * 0.84 + nSample * 0.16;
        air += breathLp * 0.014;

        let sig = reed + air;
        for (let f = 0; f < bbM; f++) {
          const y = bb0[f] * sig + bb1[f] * bx1[f] + bb2[f] * bx2[f] - ba1[f] * by1[f] - ba2[f] * by2[f];
          bx2[f] = bx1[f]; bx1[f] = sig;
          by2[f] = by1[f]; by1[f] = y;
          sig = y;
        }
        lpOut += lowRollAlpha * (sig - lpOut);

        // Real wind-player envelope: crisp tongued onset, slight mid-note breath bloom, clean tapered release
        let env = 1.0;
        if (i < atkSamples) {
          const u = i / atkSamples;
          env = u * u * (3 - 2 * u);
        } else if (i > n - relSamples) {
          const u = Math.max(0, (n - i) / relSamples);
          env = u * u * (3 - 2 * u);
        }
        const breathBloom = 1.0 + 0.06 * Math.sin(Math.PI * clamp(i / Math.max(1, n), 0, 1))
          + 0.025 * Math.sin(i * breathDriftRate);
        if (fpDrop && t > 0.07) {
          env *= 0.48 + 0.52 * Math.exp(-(t - 0.07) * 8.5);
        }

        out[i] = clamp(lpOut * env * breathBloom * 0.36, -0.98, 0.98);
      }

      applyChamberSpace(out, sampleRate, 0.18, 13.1, 22.7);
      applyDcBlock(out, sampleRate);
      applyTailFade(out, sampleRate, 26);
      const targetBsnRms = clamp(0.165 + (vel - 0.7) * 0.045, 0.11, 0.22);
      return levelVoice(out, targetBsnRms, 0.58);
    },
  };

  // 4. Karplus-Strong Classical Nylon Guitar (fractional delay waveguide + pluck comb + body resonance)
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

      const rng = mulberry32(midi * 104729 + 31);
      const pluckDelay = Math.max(1, Math.floor(bufLen * 0.18));
      let lp = 0;
      const bright = clamp(brightness * (0.55 + velocity * 0.45), 0.35, 1.5);
      const exAlpha = clamp(0.28 + 0.32 * bright, 0.2, 0.85);
      let mean = 0;
      for (let i = 0; i < bufLen; i++) {
        const white = rng() * 2 - 1;
        lp = lp + exAlpha * (white - lp);
        delay[i] = lp;
        mean += lp;
      }
      mean /= Math.max(1, bufLen);
      for (let i = 0; i < bufLen; i++) {
        delay[i] -= mean;
      }
      for (let i = bufLen - 1; i >= pluckDelay; i--) {
        delay[i] -= 0.28 * delay[i - pluckDelay];
      }
      // Subtle fundamental displacement prevents random PRNG-seed dropouts on any pitch
      const fundStep = SIN_SIZE / bufLen;
      for (let i = 0; i < bufLen; i++) {
        delay[i] += 0.11 * SIN_TABLE[(i * fundStep) & SIN_MASK];
      }

      const loss = clamp(0.992 + 0.0055 * clamp(sustainScale, 0.5, 1.5) - (midi > 72 ? 0.002 : 0), 0.985, 0.9985);
      const blend = clamp(0.45 + 0.2 * (1 - clamp(bright, 0.4, 1.2) * 0.4), 0.35, 0.65);

      const bodyFilter = makePeakNotch(108, 4.5, 4.8, sampleRate);
      const airFilter = makePeakNotch(210, 3.8, 2.5, sampleRate);

      let ptr = 0;
      let prevSample = 0;
      const dcR = 0.9992;
      let dcX = 0, dcY = 0;
      const oneMinusFrac = 1 - frac;
      for (let i = 0; i < n; i++) {
        let nextPtr = ptr + 1;
        if (nextPtr >= bufLen) nextPtr = 0;
        const curr = delay[ptr] * oneMinusFrac + delay[nextPtr] * frac;
        const filtered = loss * ((1 - blend) * curr + blend * prevSample);
        prevSample = curr;
        // High-pass DC leak inside loop prevents low-frequency rail drift
        const dcOut = filtered - dcX + dcR * dcY;
        dcX = filtered;
        dcY = dcOut;
        delay[ptr] = clamp(dcOut, -1.5, 1.5);
        ptr = nextPtr;

        const body = airFilter.step(bodyFilter.step(curr));
        out[i] = body * 0.55;
      }
      applyDcBlock(out, sampleRate);
      applyTailFade(out, sampleRate, 45);
      const targetGtrRms = clamp(0.145 + (velocity - 0.7) * 0.04, 0.09, 0.20);
      return levelVoice(out, targetGtrRms, 0.65);
    },
  };

  // 5. Bowed String Ensemble (Helmholtz stick-slip sawtooth + vibrato + corpus warmth)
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
      const invSr = 1 / sampleRate;
      const vibRate = 5.4;
      const vibDepth = 0.007;
      const vibStart = Math.floor(sampleRate * 0.14);
      const invVibRamp = 1 / (sampleRate * 0.22);
      const vibStep1 = vibRate * invSr * SIN_SIZE;
      const vibStep2 = vibRate * 0.93 * invSr * SIN_SIZE;
      const baseStep1 = freq * invSr;
      const baseStep2 = freq * 1.0028 * invSr;
      const invAtk = 1 / atkSamples;
      const invRel = 1 / relSamples;
      const relStart = n - relSamples;
      const bright = clamp(brightness * (0.5 + velocity * 0.5), 0.35, 1.5);
      const cutAlpha = clamp((freq * (2.6 + 2.2 * bright)) * invSr, 0.03, 0.45);
      const cutAlpha2 = cutAlpha * 0.85;

      let phase1 = 0;
      let phase2 = 0.37;
      let lp1 = 0;
      let lp2 = 0;
      for (let i = 0; i < n; i++) {
        let step1 = baseStep1;
        let step2 = baseStep2;
        if (i > vibStart) {
          const r = (i - vibStart) * invVibRamp;
          const vibEnv = r > 1 ? 1 : r;
          const vDepth = vibEnv * vibDepth;
          step1 = baseStep1 * (1 + vDepth * SIN_TABLE[(i * vibStep1) & SIN_MASK]);
          step2 = baseStep2 * (1 - vDepth * 0.6 * SIN_TABLE[(i * vibStep2) & SIN_MASK]);
        }
        phase1 += step1;
        if (phase1 >= 1) phase1 -= 1;
        phase2 += step2;
        if (phase2 >= 1) phase2 -= 1;
        const raw = ((2 * phase1 - 1) * 0.62 + (2 * phase2 - 1) * 0.38);
        lp1 += cutAlpha * (raw - lp1);
        lp2 += cutAlpha2 * (lp1 - lp2);

        let env = 1.0;
        if (i < atkSamples) env = i * invAtk;
        else if (i > relStart) {
          const rem = (n - i) * invRel;
          env = rem > 0 ? rem : 0;
        }
        out[i] = lp2 * env * 0.85;
      }
      applyDcBlock(out, sampleRate);
      return applyTailFade(out, sampleRate, 32);
    },
  };

  // 6. Baroque Pipe Organ (Principal 8' + Octave 4' + Superoctave 2' + chiff onset)
  const BaroqueOrganPlugin = {
    id: 'baroque-organ',
    name: 'Baroque Pipe Organ',
    category: 'wind',
    renderVoice({ freq, midi, durSec, sampleRate, brightness = 1.0 }) {
      const totalSec = clamp(durSec + 0.14, 0.15, 4.5);
      const n = Math.floor(totalSec * sampleRate);
      const out = new Float32Array(n);
      const nyq = sampleRate * 0.44;
      const rawStops = [
        [1, 1.0],
        [2, 0.58 * brightness],
        [3, 0.28 * brightness],
        [4, 0.36 * brightness],
        [6, 0.14 * brightness],
        [8, 0.12 * brightness],
      ].filter(([m]) => m * freq < nyq);
      const stCount = rawStops.length;
      const stStep = new Float64Array(stCount);
      const stPhase = new Float64Array(stCount);
      const stAmp = new Float64Array(stCount);
      const orgScale = (2 * Math.PI * SIN_SCALE * freq) / sampleRate;
      for (let k = 0; k < stCount; k++) {
        stStep[k] = rawStops[k][0] * orgScale;
        stAmp[k] = rawStops[k][1];
      }

      const atkSamples = Math.max(32, Math.floor(sampleRate * 0.014));
      const relSamples = Math.max(48, Math.floor(sampleRate * 0.06));
      const chiffLen = Math.min(n, Math.floor(sampleRate * 0.022));
      const invAtk = 1 / atkSamples;
      const invRel = 1 / relSamples;
      const relStart = n - relSamples;
      const invChiff = chiffLen > 0 ? 1 / chiffLen : 0;
      const rng = mulberry32(midi * 4099 + 7);
      let chiffLp = 0;

      for (let i = 0; i < n; i++) {
        let s = 0;
        for (let k = 0; k < stCount; k++) {
          const ph = stPhase[k];
          s += stAmp[k] * SIN_TABLE[ph & SIN_MASK];
          stPhase[k] = ph + stStep[k];
        }
        if (i < chiffLen) {
          chiffLp = chiffLp * 0.7 + (rng() * 2 - 1) * 0.3;
          s += chiffLp * 0.22 * (1 - i * invChiff);
        }
        let env = 1.0;
        if (i < atkSamples) env = i * invAtk;
        else if (i > relStart) {
          const rem = (n - i) * invRel;
          env = rem > 0 ? rem : 0;
        }
        out[i] = s * env * 0.22;
      }
      return applyTailFade(out, sampleRate, 24);
    },
  };

  class SynthPluginRegistry {
    constructor() {
      this._plugins = new Map();
      this._activeId = 'auto'; // 'auto' picks per-part/per-score instrument, or explicit plugin id
      this._partOverrides = new Map(); // staffIdx -> pluginId
      this._bufferCache = new Map();
      this._maxCache = 360;
      this._listeners = new Set();

      this.register(ModalPianoPlugin);
      this.register(SoloViolinPlugin);
      this.register(BassoonPlugin);
      this.register(KarplusGuitarPlugin);
      this.register(BowedStringsPlugin);
      this.register(BaroqueOrganPlugin);
    }

    register(plugin) {
      const pid = plugin && plugin.id != null ? String(plugin.id).trim() : '';
      if (!pid || typeof plugin.renderVoice !== 'function') {
        throw new Error('Synth plugin requires { id, name, renderVoice(params) }');
      }
      this._plugins.set(pid, {
        id: pid,
        name: String(plugin.name || pid),
        category: String(plugin.category || 'custom'),
        renderVoice: plugin.renderVoice,
      });
      this._bufferCache.clear();
      this._emit();
      return this;
    }

    unregister(id) {
      const ok = this._plugins.delete(id);
      if (!ok) return false;
      if (this._activeId === id) this._activeId = 'auto';
      for (const [si, pid] of this._partOverrides.entries()) {
        if (pid === id) this._partOverrides.delete(si);
      }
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

    setPartOverride(staffIdx, pluginId) {
      const idx = Number(staffIdx);
      if (!Number.isInteger(idx) || idx < 0) return false;
      if (!pluginId || pluginId === 'auto') {
        this._partOverrides.delete(idx);
        this._emit();
        return true;
      }
      if (this._plugins.has(pluginId)) {
        this._partOverrides.set(idx, pluginId);
        this._emit();
        return true;
      }
      return false;
    }

    getPartOverride(staffIdx) {
      const idx = Number(staffIdx);
      if (!Number.isInteger(idx) || idx < 0) return 'auto';
      return this._partOverrides.get(idx) || 'auto';
    }

    clearPartOverrides() {
      if (this._partOverrides.size === 0) return;
      this._partOverrides.clear();
      this._emit();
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

    resolvePluginByName(scoreInstrument) {
      const raw = String(scoreInstrument || 'piano').trim().toLowerCase();
      if (this._plugins.has(raw)) return this._plugins.get(raw);
      if (raw.includes('bassoon') || raw.includes('fagott') || /\bbsn\b/.test(raw) || raw.startsWith('bsn.')) {
        return this._plugins.get('bassoon') || this._plugins.get('modal-piano');
      }
      if (raw.includes('violin') || raw.includes('fiddle') || /\bvln\b/.test(raw) || raw.startsWith('vln.')) {
        return this._plugins.get('violin') || this._plugins.get('bowed-strings');
      }
      if (raw.includes('guitar') || raw.includes('harp') || raw.includes('lute') || /\bgt\.?\b/.test(raw)) {
        return this._plugins.get('karplus-guitar') || this._plugins.get('modal-piano');
      }
      if (raw.includes('viola') || raw.includes('cello') || raw.includes('string') || /\bvla\b|\bvc\b/.test(raw)) {
        return this._plugins.get('bowed-strings') || this._plugins.get('violin');
      }
      if (raw.includes('organ') || raw.includes('choir') || raw.includes('vocal') || raw.includes('flute') || raw.includes('oboe') || raw.includes('clarinet') || /\bfl\b|\bob\b|\bcl\b/.test(raw)) {
        return this._plugins.get('baroque-organ') || this._plugins.get('modal-piano');
      }
      return this._plugins.get('modal-piano') || this._plugins.values().next().value;
    }

    resolvePlugin(scoreInstrument) {
      if (this._activeId !== 'auto' && this._plugins.has(this._activeId)) {
        return this._plugins.get(this._activeId);
      }
      return this.resolvePluginByName(scoreInstrument);
    }

    resolveForStaff(scoreMeta, staffIdx = 0) {
      const idx = Math.max(0, Number(staffIdx) || 0);
      const partOv = this._partOverrides.get(idx);
      if (partOv && this._plugins.has(partOv)) {
        return this._plugins.get(partOv);
      }
      if (this._activeId !== 'auto' && this._plugins.has(this._activeId)) {
        return this._plugins.get(this._activeId);
      }
      const meta = scoreMeta || {};
      const instHint =
        (Array.isArray(meta.instruments) && meta.instruments[idx]) ||
        (Array.isArray(meta.parts) && meta.parts[idx]) ||
        meta.instrument ||
        'piano';
      return this.resolvePluginByName(instHint);
    }

    renderPcm(pluginId, params) {
      const plugin = this._plugins.get(pluginId) || this.resolvePluginByName(pluginId);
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
      const plugin = (opts && opts.scoreMeta != null && opts.staffIdx != null)
        ? this.resolveForStaff(opts.scoreMeta, opts.staffIdx)
        : this.resolvePlugin(instrument);
      if (!plugin || !ctx) return false;

      if (!Number.isFinite(midi) || !Number.isFinite(durSec) || !Number.isFinite(time) || durSec <= 0) return false;
      const safeVol = Number.isFinite(volume) ? volume : 0.72;
      const sampleRate = Number.isFinite(ctx.sampleRate) && ctx.sampleRate > 0 ? ctx.sampleRate : 44100;
      const chordSize = Math.max(1, opts.chordSize || 1);
      const gate = Number.isFinite(opts.gate) ? clamp(opts.gate, 0.05, 1.5) : 0.90;
      const brightness = Number.isFinite(opts.brightness) ? opts.brightness : 1.0;
      const sustainScale = Number.isFinite(opts.sustainScale) ? opts.sustainScale : 1.0;
      const safeDur = Math.max(gate < 0.55 ? 0.06 : 0.1, durSec * gate);

      const velClamped = clamp(safeVol, 0.1, 1.4);
      const velBucket = Math.round(velClamped * 12);
      const durBucket = Math.min(20, Math.max(1, Math.ceil(safeDur * 4)));
      const renderDur = durBucket < 20 ? Math.max(safeDur, durBucket * 0.25) : safeDur;
      const brBucket = Math.round(clamp(brightness, 0.3, 1.8) * 10);
      const susBucket = Math.round(clamp(sustainScale, 0.4, 1.8) * 5);
      const fpFlag = opts.fpDrop ? 1 : 0;
      const cacheKey = `${plugin.id}|${midi}|${velBucket}|${durBucket}|${brBucket}|${susBucket}|${fpFlag}|${sampleRate}`;

      let audioBuf = this._bufferCache.get(cacheKey);
      if (audioBuf) {
        // Refresh recency for true O(1) LRU eviction
        this._bufferCache.delete(cacheKey);
        this._bufferCache.set(cacheKey, audioBuf);
      } else {
        const pcm = plugin.renderVoice({
          freq: midiToFreq(midi),
          midi,
          velocity: velClamped,
          durSec: renderDur,
          sampleRate,
          brightness,
          sustainScale,
          fpDrop: Boolean(fpFlag),
        });
        if (!pcm || pcm.length === 0) return false;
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
      const effGain = clamp(safeVol * chordNorm * lowLift * 0.85, 0.04, 1.6);

      const rel = Number.isFinite(opts.releaseSec) ? Math.max(0.02, opts.releaseSec) : 0.14;
      const holdTime = time + Math.max(0.02, safeDur);
      const tEnd = holdTime + rel;
      const holdGain = fpFlag ? effGain * 0.28 : effGain;
      gain.gain.setValueAtTime(effGain, time);
      if (fpFlag) {
        gain.gain.exponentialRampToValueAtTime(Math.max(0.001, holdGain), time + Math.min(0.12, Math.max(0.01, safeDur * 0.5)));
      }
      gain.gain.setValueAtTime(Math.max(0.001, holdGain), holdTime);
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
