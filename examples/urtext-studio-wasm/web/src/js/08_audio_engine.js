  /* =========================================================================
     SECTION 7: ZERO-DEP WEB AUDIO SYNTHESIZER & YIN PITCH DETECTOR
     ========================================================================= */
  class AudioEngine {
    constructor() {
      this.ctx = null;
      this.masterGain = null;
      this.micStream = null;
      this.micAnalyser = null;
      this.micTimeBuf = new Float32Array(2048);
      this.micActive = false;
      this.activeVoices = new Set();
    }

    releaseAll(fadeSec = 0.065) {
      if (!this.ctx || this.activeVoices.size === 0) return;
      const now = this.ctx.currentTime;
      for (const v of this.activeVoices) {
        try {
          const g = v.gain.gain;
          if (v.startTime > now) {
            // Cancel queued lookahead note silently so no stray notes fire after Stop/Pause
            g.cancelScheduledValues(0);
            g.setValueAtTime(0, 0);
            for (const n of v.nodes) {
              try { n.stop(v.startTime + 0.001); } catch (_) {}
            }
          } else {
            // Smooth damper release to exact 0.0 without clipping or clicking
            if (typeof g.cancelAndHoldAtTime === 'function') {
              g.cancelAndHoldAtTime(now);
            } else {
              g.cancelScheduledValues(now);
              g.setValueAtTime(Math.max(0, g.value), now);
            }
            g.linearRampToValueAtTime(0, now + fadeSec);
            const stopAt = now + fadeSec + 0.016;
            for (const n of v.nodes) {
              try { n.stop(stopAt); } catch (_) {}
            }
          }
        } catch (_) {}
      }
      this.activeVoices.clear();
    }

    cancelPending() {
      if (!this.ctx || this.activeVoices.size === 0) return;
      const now = this.ctx.currentTime;
      for (const v of Array.from(this.activeVoices)) {
        if (v.startTime > now) {
          try {
            const g = v.gain.gain;
            const now = this.ctx ? this.ctx.currentTime : 0;
            g.cancelScheduledValues(now);
            g.setValueAtTime(Math.max(0.0001, g.value), now);
            g.linearRampToValueAtTime(0, now + 0.012);
            const stopAt = Math.max(now + 0.015, v.startTime + 0.001);
            for (const n of v.nodes) {
              try { n.stop(stopAt); } catch (_) {}
            }
          } catch (_) {}
          this.activeVoices.delete(v);
        }
      }
    }

    ensureContext() {
      if (!this.ctx) {
        const AC = window.AudioContext || window.webkitAudioContext;
        this.ctx = new AC();
        this.masterGain = this.ctx.createGain();
        this.masterGain.gain.value = 0.78;
        // 28 Hz DC-blocking highpass prevents sub-audible DC clicks on dense polyphonic voice stops
        this.dcBlocker = this.ctx.createBiquadFilter();
        this.dcBlocker.type = 'highpass';
        this.dcBlocker.frequency.value = 28;
        this.dcBlocker.Q.value = 0.707;
        // Smooth soft-knee safety limiter prevents clipping/fuzz on loud chords without squashing musical dynamics (ppp..fff)
        this.compressor = this.ctx.createDynamicsCompressor();
        this.compressor.threshold.value = -6;
        this.compressor.knee.value = 8;
        this.compressor.ratio.value = 8;
        this.compressor.attack.value = 0.004;
        this.compressor.release.value = 0.14;
        this.masterGain.connect(this.dcBlocker);
        this.dcBlocker.connect(this.compressor);
        this.compressor.connect(this.ctx.destination);
      }
      if (this.ctx.state === 'suspended') this.ctx.resume().catch(() => {});
    }

    playMetronome(time, accent = false) {
      this.ensureContext();
      const osc = this.ctx.createOscillator();
      const gain = this.ctx.createGain();
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(accent ? 1320 : 880, time);
      const t0 = Math.max(this.ctx.currentTime + 0.004, time);
      gain.gain.setValueAtTime(0, 0);
      gain.gain.setValueAtTime(0, t0);
      gain.gain.linearRampToValueAtTime(accent ? 0.22 : 0.13, t0 + 0.004);
      gain.gain.exponentialRampToValueAtTime(0.0002, t0 + 0.045);
      gain.gain.linearRampToValueAtTime(0, t0 + 0.052);
      osc.connect(gain).connect(this.masterGain);
      osc.onended = () => { try { osc.disconnect(); gain.disconnect(); } catch (_) {} };
      osc.start(t0);
      osc.stop(t0 + 0.056);
    }

    playNote(midi, durSec, instrument, time, volume = 0.72, opts = {}) {
      this.ensureContext();
      time = Math.max(this.ctx.currentTime + 0.005, time);
      if (window.UrtextSynth && window.UrtextSynth.playNote(this.ctx, this.masterGain, this.activeVoices, { midi, durSec, instrument, time, volume, opts })) {
        return;
      }
      const freq = midiToFreq(midi);
      const chordSize = Math.max(1, opts.chordSize || 1);
      const gate = opts.gate != null ? opts.gate : 0.90;
      const attackScale = opts.attackScale != null ? opts.attackScale : 1.0;
      const brightness = opts.brightness != null ? opts.brightness : 1.0;
      const sustainScale = opts.sustainScale != null ? opts.sustainScale : 1.0;
      const fpDrop = Boolean(opts.fpDrop);

      // Equal-loudness (Fletcher-Munson) register compensation:
      // Strongly lift low bass notes (F#1–B3) that lose energy on phone/laptop speakers, gently tame piercing highs (>E5)
      const lowAmt = midi < 62 ? clamp((62 - midi) / 34, 0, 1) : 0;
      const bassLift = 1 + lowAmt * 1.15;
      const trebleTame = midi > 74 ? 1 - clamp((midi - 74) / 22, 0, 1) * 0.22 : 1.0;
      const chordNorm = 1 / Math.pow(chordSize, 0.28);
      const effVol = clamp(volume * bassLift * trebleTame * chordNorm, 0.03, 1.95);

      // Velocity-coupled spectral brightness: soft dynamics (pp/p) sound rounder & warmer,
      // loud dynamics (f/ff/acc/marc) open upper harmonics and attack presence.
      const dynBright = clamp((0.42 + clamp(volume, 0.07, 1.45) * 0.72) * brightness, 0.34, 1.80);

      // Sounded gate duration respects staccato, detached, legato overlap, tenuto & fermata
      const minDur = gate < 0.55 ? 0.052 : 0.085;
      const safeDur = Math.max(minDur, durSec * gate);

      const gain = this.ctx.createGain();
      // Start strictly at 0.0 so no oscillator can leak a full-scale sample before its scheduled attack
      gain.gain.setValueAtTime(0, 0);
      gain.connect(this.masterGain);

      if (instrument === 'guitar') {
        const osc = this.ctx.createOscillator();
        const flt = this.ctx.createBiquadFilter();
        osc.type = 'sawtooth';
        osc.frequency.setValueAtTime(freq, time);
        flt.type = 'lowpass';
        const fHi = clamp(freq * (midi < 55 ? 6.0 : 4.6) * dynBright, 480, 5600);
        const fLo = clamp(freq * 1.55 * (0.75 + dynBright * 0.25), 320, 2200);
        flt.frequency.setValueAtTime(fHi, time);
        flt.frequency.exponentialRampToValueAtTime(fLo, time + Math.min(safeDur + 0.12, 1.15));

        const peak = effVol * 0.26;
        const sustain = Math.max(0.0002, peak * clamp(0.38 * sustainScale, 0.16, 0.68));
        const endHold = fpDrop
          ? Math.max(0.0002, peak * 0.22)
          : Math.max(0.0002, sustain * (safeDur > 0.7 ? Math.pow(0.58, safeDur - 0.7) : 0.90));
        const atk = clamp(0.008 * attackScale, 0.005, 0.028);
        const rel = opts.releaseSec != null ? opts.releaseSec : 0.13;
        const tMidG = time + Math.min(safeDur - 0.004, Math.min(0.18, Math.max(atk + 0.012, safeDur * 0.48)));
        const tRelEnd = time + safeDur + rel;

        gain.gain.setValueAtTime(0, time);
        gain.gain.linearRampToValueAtTime(peak, time + atk);
        if (tMidG > time + atk + 0.002) gain.gain.exponentialRampToValueAtTime(sustain, tMidG);
        gain.gain.exponentialRampToValueAtTime(endHold, time + safeDur);
        gain.gain.exponentialRampToValueAtTime(0.0002, tRelEnd);
        gain.gain.linearRampToValueAtTime(0, tRelEnd + 0.012);
        osc.connect(flt).connect(gain);
        const voiceRec = { gain, nodes: [osc], startTime: time };
        this.activeVoices.add(voiceRec);
        osc.onended = () => { this.activeVoices.delete(voiceRec); try { osc.disconnect(); flt.disconnect(); gain.disconnect(); } catch (_) {} };
        osc.start(time);
        osc.stop(tRelEnd + 0.018);
      } else if (instrument === 'violin') {
        const osc = this.ctx.createOscillator();
        const body = this.ctx.createOscillator();
        const flt = this.ctx.createBiquadFilter();
        const bodyGain = this.ctx.createGain();
        osc.type = 'sawtooth';
        body.type = 'triangle';
        osc.frequency.setValueAtTime(freq, time);
        body.frequency.setValueAtTime(freq, time);
        flt.type = 'lowpass';
        const bowHi = clamp(freq * 4.2 * dynBright, 700, 4600);
        const bowHold = clamp(bowHi * 0.84, 580, 3800);
        flt.frequency.setValueAtTime(bowHi, time);
        flt.frequency.linearRampToValueAtTime(bowHold, time + Math.min(safeDur, 0.35));
        bodyGain.gain.value = 0.45;

        const peak = effVol * 0.24;
        const sustain = Math.max(0.0002, peak * clamp(0.84 * sustainScale, 0.55, 0.96));
        const holdEnd = fpDrop ? Math.max(0.0002, peak * 0.34) : sustain;
        const atk = clamp(Math.min(0.042, safeDur * 0.26) * attackScale, 0.010, Math.min(0.09, safeDur * 0.42));
        const rel = opts.releaseSec != null ? opts.releaseSec : 0.09;
        const tRelEnd = time + safeDur + rel;

        gain.gain.setValueAtTime(0, time);
        gain.gain.linearRampToValueAtTime(peak, time + atk);
        gain.gain.linearRampToValueAtTime(sustain, time + Math.min(safeDur, atk + 0.08));
        gain.gain.linearRampToValueAtTime(holdEnd, time + safeDur);
        gain.gain.exponentialRampToValueAtTime(0.0002, tRelEnd);
        gain.gain.linearRampToValueAtTime(0, tRelEnd + 0.012);
        osc.connect(flt).connect(gain);
        body.connect(bodyGain).connect(gain);
        const voiceRec = { gain, nodes: [osc, body], startTime: time };
        this.activeVoices.add(voiceRec);
        osc.onended = () => { this.activeVoices.delete(voiceRec); try { osc.disconnect(); body.disconnect(); bodyGain.disconnect(); flt.disconnect(); gain.disconnect(); } catch (_) {} };
        osc.start(time); body.start(time);
        osc.stop(tRelEnd + 0.018); body.stop(tRelEnd + 0.018);
      } else {
        // Piano: warm fundamental + psychoacoustic 2nd/3rd/4th harmonics so deep bass (F#1–C3) projects on any speaker
        const osc = this.ctx.createOscillator();
        const h2 = this.ctx.createOscillator();
        const h3 = this.ctx.createOscillator();
        const h4 = this.ctx.createOscillator();
        const h2Gain = this.ctx.createGain();
        const h3Gain = this.ctx.createGain();
        const h4Gain = this.ctx.createGain();
        const flt = this.ctx.createBiquadFilter();

        osc.type = 'triangle';
        h2.type = 'sine';
        h3.type = 'sine';
        h4.type = 'sine';
        osc.frequency.setValueAtTime(freq, time);
        h2.frequency.setValueAtTime(freq * 2, time);
        h3.frequency.setValueAtTime(freq * 3, time);
        h4.frequency.setValueAtTime(freq * 4, time);

        // Low notes get strong 2nd, 3rd & 4th partials for psychoacoustic bass clarity; louder dynamics open upper sheen
        const lowMix = lowAmt;
        const h2Init = clamp((0.24 + lowMix * 0.52) * (0.76 + dynBright * 0.28), 0.10, 0.85);
        const h3Init = clamp((0.06 + lowMix * 0.34) * (0.65 + dynBright * 0.40), 0.02, 0.52);
        const h4Init = clamp((0.01 + lowMix * 0.20) * (0.60 + dynBright * 0.45), 0.008, 0.30);
        h2Gain.gain.setValueAtTime(h2Init, time);
        h2Gain.gain.exponentialRampToValueAtTime(Math.max(0.04, h2Init * 0.48), time + safeDur + 0.10);
        h3Gain.gain.setValueAtTime(h3Init, time);
        h3Gain.gain.exponentialRampToValueAtTime(Math.max(0.018, h3Init * 0.34), time + Math.min(0.85, safeDur + 0.06));
        h4Gain.gain.setValueAtTime(h4Init, time);
        h4Gain.gain.exponentialRampToValueAtTime(0.008, time + Math.min(0.55, safeDur + 0.04));

        flt.type = 'lowpass';
        flt.frequency.setValueAtTime(clamp(freq * (4.4 + lowMix * 5.2) * dynBright, 860, 6200), time);
        flt.frequency.exponentialRampToValueAtTime(clamp(freq * (2.2 + lowMix * 2.4) * (0.80 + dynBright * 0.20), 480, 2900), time + safeDur + 0.16);

        // Normalize additive harmonic sum so bass partials enrich timbre without overloading the master bus
        const harmNorm = 1 / (1 + h2Init * 0.65 + h3Init * 0.48 + h4Init * 0.35);
        const peak = effVol * 0.30 * harmNorm;
        const sustainRatio = clamp((midi < 60 ? 0.64 : 0.46) * sustainScale, 0.24, 0.82);
        const sustain = Math.max(0.0002, peak * sustainRatio);
        // Long piano notes decay naturally like a real vibrating string instead of freezing flat
        const decayFactor = safeDur > 0.45 ? Math.pow(midi < 60 ? 0.80 : 0.64, safeDur - 0.45) : 0.94;
        const endHold = fpDrop ? Math.max(0.0002, peak * 0.26) : Math.max(0.0002, sustain * decayFactor);
        const atk = clamp(0.009 * attackScale, 0.006, 0.026);
        const rel = opts.releaseSec != null ? opts.releaseSec : Math.min(0.26, 0.12 + lowMix * 0.10);
        const tMidP = time + Math.min(safeDur - 0.004, Math.min(0.16, Math.max(atk + 0.012, safeDur * 0.42)));
        const tRelEnd = time + safeDur + rel;

        gain.gain.setValueAtTime(0, time);
        gain.gain.linearRampToValueAtTime(peak, time + atk);
        if (tMidP > time + atk + 0.002) gain.gain.exponentialRampToValueAtTime(sustain, tMidP);
        gain.gain.exponentialRampToValueAtTime(endHold, time + safeDur);
        gain.gain.exponentialRampToValueAtTime(0.0002, tRelEnd);
        gain.gain.linearRampToValueAtTime(0, tRelEnd + 0.014);

        osc.connect(flt);
        h2.connect(h2Gain).connect(flt);
        h3.connect(h3Gain).connect(flt);
        h4.connect(h4Gain).connect(flt);
        flt.connect(gain);

        const voiceRec = { gain, nodes: [osc, h2, h3, h4], startTime: time };
        this.activeVoices.add(voiceRec);
        osc.onended = () => {
          this.activeVoices.delete(voiceRec);
          try { osc.disconnect(); h2.disconnect(); h3.disconnect(); h4.disconnect(); h2Gain.disconnect(); h3Gain.disconnect(); h4Gain.disconnect(); flt.disconnect(); gain.disconnect(); } catch (_) {}
        };
        osc.start(time); h2.start(time); h3.start(time); h4.start(time);
        const stopT = tRelEnd + 0.022;
        osc.stop(stopT); h2.stop(stopT); h3.stop(stopT); h4.stop(stopT);
      }
    }

    /**
     * Starts a held note that sustains naturally until `.stop(releaseSec)` is called
     * (used by multi-touch & sustained hold on the mini keyboard).
     */
    startSustainedNote(midi, instrument = 'piano', volume = 0.78) {
      this.ensureContext();
      const time = this.ctx.currentTime + 0.004;
      const freq = midiToFreq(midi);
      const bassLift = midi < 60 ? 1 + clamp((60 - midi) / 24, 0, 1) * 0.44 : 1.0;
      const trebleTame = midi > 74 ? 1 - clamp((midi - 74) / 22, 0, 1) * 0.22 : 1.0;
      const effVol = clamp(volume * bassLift * trebleTame, 0.05, 1.35);

      const gain = this.ctx.createGain();
      gain.gain.setValueAtTime(0, 0);
      gain.connect(this.masterGain);
      const oscs = [];
      const allNodes = [gain];

      if (instrument === 'guitar') {
        const osc = this.ctx.createOscillator();
        const flt = this.ctx.createBiquadFilter();
        osc.type = 'sawtooth';
        osc.frequency.setValueAtTime(freq, time);
        flt.type = 'lowpass';
        flt.frequency.setValueAtTime(clamp(freq * (midi < 55 ? 6.0 : 4.6), 520, 4800), time);
        flt.frequency.exponentialRampToValueAtTime(clamp(freq * 1.5, 320, 1800), time + 1.8);
        const peak = effVol * 0.30;
        const hold = Math.max(0.0002, peak * 0.36);
        gain.gain.setValueAtTime(0, time);
        gain.gain.linearRampToValueAtTime(peak, time + 0.007);
        gain.gain.exponentialRampToValueAtTime(hold, time + 0.22);
        gain.gain.exponentialRampToValueAtTime(Math.max(0.0002, hold * 0.35), time + 4.0);
        osc.connect(flt).connect(gain);
        oscs.push(osc);
        allNodes.push(osc, flt);
      } else if (instrument === 'violin') {
        const osc = this.ctx.createOscillator();
        const body = this.ctx.createOscillator();
        const flt = this.ctx.createBiquadFilter();
        const bodyGain = this.ctx.createGain();
        osc.type = 'sawtooth';
        body.type = 'triangle';
        osc.frequency.setValueAtTime(freq, time);
        body.frequency.setValueAtTime(freq, time);
        flt.type = 'lowpass';
        flt.frequency.setValueAtTime(clamp(freq * 4.2, 800, 4200), time);
        bodyGain.gain.value = 0.45;
        const peak = effVol * 0.25;
        const hold = Math.max(0.0002, peak * 0.85);
        gain.gain.setValueAtTime(0, time);
        gain.gain.linearRampToValueAtTime(peak, time + 0.035);
        gain.gain.linearRampToValueAtTime(hold, time + 0.14);
        osc.connect(flt).connect(gain);
        body.connect(bodyGain).connect(gain);
        oscs.push(osc, body);
        allNodes.push(osc, body, flt, bodyGain);
      } else {
        const osc = this.ctx.createOscillator();
        const h2 = this.ctx.createOscillator();
        const h3 = this.ctx.createOscillator();
        const h2Gain = this.ctx.createGain();
        const h3Gain = this.ctx.createGain();
        const flt = this.ctx.createBiquadFilter();
        osc.type = 'triangle'; h2.type = 'sine'; h3.type = 'sine';
        osc.frequency.setValueAtTime(freq, time);
        h2.frequency.setValueAtTime(freq * 2, time);
        h3.frequency.setValueAtTime(freq * 3, time);
        const lowMix = midi < 60 ? clamp((60 - midi) / 24, 0, 1) : 0;
        const h2Init = 0.24 + lowMix * 0.26;
        const h3Init = 0.07 + lowMix * 0.12;
        h2Gain.gain.setValueAtTime(h2Init, time);
        h2Gain.gain.exponentialRampToValueAtTime(0.06 + lowMix * 0.08, time + 2.2);
        h3Gain.gain.setValueAtTime(h3Init, time);
        h3Gain.gain.exponentialRampToValueAtTime(0.012, time + 0.9);
        flt.type = 'lowpass';
        flt.frequency.setValueAtTime(clamp(freq * (4.3 + lowMix * 2.2), 700, 5600), time);
        flt.frequency.exponentialRampToValueAtTime(clamp(freq * (1.9 + lowMix * 1.0), 400, 2400), time + 2.5);
        const harmNorm = 1 / (1 + h2Init * 0.65 + h3Init * 0.48);
        const peak = effVol * 0.31 * harmNorm;
        const hold = Math.max(0.0002, peak * (midi < 60 ? 0.58 : 0.48));
        gain.gain.setValueAtTime(0, time);
        gain.gain.linearRampToValueAtTime(peak, time + 0.008);
        gain.gain.exponentialRampToValueAtTime(hold, time + 0.18);
        // Natural long piano string decay while held
        gain.gain.exponentialRampToValueAtTime(Math.max(0.0002, hold * 0.25), time + 5.5);
        osc.connect(flt);
        h2.connect(h2Gain).connect(flt);
        h3.connect(h3Gain).connect(flt);
        flt.connect(gain);
        oscs.push(osc, h2, h3);
        allNodes.push(osc, h2, h3, h2Gain, h3Gain, flt);
      }

      oscs[0].onended = () => {
        for (const node of allNodes) {
          try { node.disconnect(); } catch (_) {}
        }
      };
      for (const o of oscs) o.start(time);

      let stopped = false;
      const stop = (releaseSec = 0.14) => {
        if (stopped) return;
        stopped = true;
        clearTimeout(safetyTimer);
        const now = Math.max(this.ctx.currentTime, time);
        const rel = Math.max(0.03, releaseSec);
        try {
          const g = gain.gain;
          if (typeof g.cancelAndHoldAtTime === 'function') {
            g.cancelAndHoldAtTime(now);
          } else {
            g.cancelScheduledValues(now);
            g.setValueAtTime(Math.max(0, g.value), now);
          }
          g.linearRampToValueAtTime(0, now + rel);
          const stopAt = now + rel + 0.016;
          for (const o of oscs) {
            try { o.stop(stopAt); } catch (_) {}
          }
        } catch (_) {}
      };
      const safetyTimer = setTimeout(() => stop(0.2), 8000);
      return { stop };
    }

    async toggleMic() {
      if (this.micActive) {
        if (this.micWorkletNode) {
          try { this.micWorkletNode.disconnect(); } catch (_) {}
          this.micWorkletNode = null;
        }
        if (this.micSource) {
          try { this.micSource.disconnect(); } catch (_) {}
          this.micSource = null;
        }
        if (this.micStream) {
          this.micStream.getTracks().forEach(t => t.stop());
          this.micStream = null;
        }
        this.micActive = false;
        return false;
      }
      this.ensureContext();
      this.micStream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false }
      });
      const src = this.ctx.createMediaStreamSource(this.micStream);
      this.micWorkletNode = null;
      // Zero-copy AudioWorklet SAB ring-buffer capture (128-sample render quanta -> 0x1C000)
      if (urtextWasm.ready && this.ctx.audioWorklet) {
        this.micWorkletNode = await urtextWasm.attachAudioWorkletMic(this.ctx, src, './mic_worklet.js');
      }
      if (!this.micWorkletNode) {
        this.micAnalyser = this.ctx.createAnalyser();
        this.micAnalyser.fftSize = 2048;
        src.connect(this.micAnalyser);
      }
      this.micActive = true;
      return true;
    }

    detectMicPitch() {
      if (!this.micActive) return null;
      const sr = this.ctx.sampleRate;

      // Fastest path: zero-copy AudioWorklet SAB -> SIMD128 f32x4 YIN pitch detector
      if (this.micWorkletNode && urtextWasm.ready) {
        return urtextWasm.detectPitchYinFromSab(sr, 0.14);
      }

      if (!this.micAnalyser) return null;
      this.micAnalyser.getFloatTimeDomainData(this.micTimeBuf);

      // Fast path: Rattle WASM SIMD128 YIN pitch detector with parabolic interpolation & 5-frame vibrato median
      if (urtextWasm.ready) {
        return urtextWasm.detectPitchYin(this.micTimeBuf, sr, 0.14);
      }

      const buf = this.micTimeBuf;
      let rms = 0;
      for (let i = 0; i < buf.length; i++) rms += buf[i] * buf[i];
      if (Math.sqrt(rms / buf.length) < 0.015) return null;

      const minLag = Math.floor(sr / 1100);
      const maxLag = Math.min(1000, Math.floor(sr / 75));
      let bestLag = -1, bestVal = 1.0, runningSum = 0;

      for (let lag = 1; lag < maxLag; lag++) {
        let diff = 0;
        for (let i = 0; i < 1024; i++) {
          const d = buf[i] - buf[i + lag];
          diff += d * d;
        }
        runningSum += diff;
        const cmnd = runningSum > 0 ? (diff * lag) / runningSum : 1;
        if (lag >= minLag && cmnd < 0.16 && cmnd < bestVal) {
          bestVal = cmnd; bestLag = lag; break;
        }
      }
      if (bestLag < 0) return null;
      const hz = sr / bestLag;
      const exactMidi = 69 + 12 * Math.log2(hz / 440);
      const midi = Math.round(exactMidi);
      const cents = Math.round((exactMidi - midi) * 100);
      return { hz, midi, cents, inTune: Math.abs(cents) <= 15, conf: 1 - bestVal };
    }
  }

