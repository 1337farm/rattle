  /* =========================================================================
     SECTION 4: VITERBI DYNAMIC-PROGRAMMING GUITAR AUTO-FRETTING
     ========================================================================= */
  const GUITAR_STRINGS = [64, 59, 55, 50, 45, 40];

  function solveGuitarFretting(measures, capo = 0) {
    const events = [];
    for (const m of measures) {
      for (const ev of m) {
        if (!ev.isRest && ev.pitches.length > 0) events.push(ev);
      }
    }
    if (events.length === 0) return;

    function getCandidates(pitches) {
      if (pitches.length === 1) {
        const midi = pitches[0].midi;
        const cands = [];
        for (let s = 0; s < 6; s++) {
          const fret = midi - (GUITAR_STRINGS[s] + capo);
          if (fret >= 0 && fret <= 15) cands.push([{ s, fret, midi }]);
        }
        return cands.length ? cands : [[{ s: 0, fret: Math.max(0, midi - 64 - capo), midi }]];
      }
      const results = [];
      const stack = [{ idx: 0, usedMask: 0, cur: [] }];
      while (stack.length > 0 && results.length < 12) {
        const { idx, usedMask, cur } = stack.pop();
        if (idx === pitches.length) {
          results.push(cur);
          continue;
        }
        const midi = pitches[idx].midi;
        for (let s = 0; s <= 5; s++) {
          if (usedMask & (1 << s)) continue;
          const fret = midi - (GUITAR_STRINGS[s] + capo);
          if (fret >= 0 && fret <= 14) {
            stack.push({
              idx: idx + 1,
              usedMask: usedMask | (1 << s),
              cur: cur.concat({ s, fret, midi }),
            });
          }
        }
      }
      if (results.length === 0) {
        return [pitches.map((p, i) => {
          const s = clamp(5 - i, 0, 5);
          return { s, fret: Math.max(0, p.midi - (GUITAR_STRINGS[s] + capo)), midi: p.midi };
        })];
      }
      return results;
    }

    const avgFret = (cand) => {
      const nz = cand.filter(c => c.fret > 0);
      return nz.length ? nz.reduce((a, c) => a + c.fret, 0) / nz.length : 0;
    };
    const spanCost = (cand) => {
      const nz = cand.filter(c => c.fret > 0).map(c => c.fret);
      if (nz.length <= 1) return 0;
      const spn = Math.max(...nz) - Math.min(...nz);
      return spn > 4 ? 36 + spn * 5 : spn * 1.3;
    };

    const allCands = events.map(ev => getCandidates(ev.pitches));
    const localCost = (c) => avgFret(c) * 0.6 + spanCost(c) + (c.some(x => x.fret === 0) ? -0.35 : 0);

    // Fast path: formally proved Rattle WASM SAB Viterbi solver
    const wasmChosen = urtextWasm.solveGuitarViterbi(allCands, avgFret, localCost);
    if (wasmChosen) {
      for (let i = 0; i < events.length; i++) {
        const idx = clamp(wasmChosen[i], 0, allCands[i].length - 1);
        events[i].tabFrets = allCands[i][idx];
      }
      return;
    }

    const dpCost = [], dpPrev = [];
    for (let i = 0; i < events.length; i++) {
      const cands = allCands[i];
      dpCost[i] = new Float64Array(cands.length);
      dpPrev[i] = new Int32Array(cands.length);
      for (let j = 0; j < cands.length; j++) {
        const c = cands[j];
        const af = avgFret(c);
        const local = localCost(c);
        if (i === 0) {
          dpCost[i][j] = local;
          dpPrev[i][j] = -1;
        } else {
          let best = Infinity, bestK = 0;
          const prev = allCands[i - 1];
          for (let k = 0; k < prev.length; k++) {
            const rawCost = dpCost[i - 1][k] + local + Math.abs(af - avgFret(prev[k])) * 1.35;
            const cost = Number.isFinite(rawCost) ? rawCost : 1e9;
            if (cost < best) { best = cost; bestK = k; }
          }
          dpCost[i][j] = best;
          dpPrev[i][j] = bestK;
        }
      }
    }
    let bestIdx = 0;
    const last = events.length - 1;
    for (let j = 1; j < dpCost[last].length; j++) {
      if (dpCost[last][j] < dpCost[last][bestIdx]) bestIdx = j;
    }
    for (let i = last; i >= 0; i--) {
      events[i].tabFrets = allCands[i][bestIdx];
      bestIdx = dpPrev[i][bestIdx];
    }
  }

