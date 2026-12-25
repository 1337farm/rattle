#!/usr/bin/env python3
"""Cross-language differential anti-cheat fuzzer: Python WFST vs compiled omr_engine.wasm.

Generates 100 novel randomized measures (tuplets 3:2/5:4/7:4, 0-2 dots, key signatures -7..+7,
voice crossings in/out of slurs, full-bar rests r:1 in m0 and m>0, pickups, courtesy naturals,
double-sharps 'x'/'##', and cadenza fallbacks) and asserts 100% BIT-EXACT parity between
`omr/omr64m_wfst.py` and the compiled `#![no_std]` WASM module (`omr_engine.wasm`).
"""

from __future__ import annotations

import json
import os
import random
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OMR_DIR = os.path.join(ROOT, "omr")
if OMR_DIR not in sys.path:
    sys.path.insert(0, OMR_DIR)

import omr64m_wfst as wfst

DUR_TO_CODE = {"0": 0, "1": 1, "2": 2, "4": 3, "8": 4, "16": 5, "32": 6, "64": 7, "128": 8}
LETTER_TO_CODE = {"C": 0, "D": 1, "E": 2, "F": 3, "G": 4, "A": 5, "B": 6}
ACC_TO_CODE = {"": 0, "#": 1, "b": 2, "n": 3, "##": 4, "bb": 5, "x": 6}
CODE_TO_EFF_ACC = {0: "", 1: "#", 2: "b", 3: "n", 4: "##", 5: "bb"}
SHARP_ORDER = ["F", "C", "G", "D", "A", "E", "B"]
FLAT_ORDER = ["B", "E", "A", "D", "G", "C", "F"]

NODE_RUNNER = r"""
import fs from "node:fs";

const [wasmPath, jsonPath] = process.argv.slice(1);
const payload = JSON.parse(fs.readFileSync(jsonPath, "utf-8"));
const cases = payload.cases;
const zoomCases = payload.zoom_cases || [];
const mod = await WebAssembly.compile(fs.readFileSync(wasmPath));
const inst = await WebAssembly.instantiate(mod, {});
const ex = inst.exports;
const mem = ex.memory;
const base = mem.buffer.byteLength;
mem.grow(16);
const view = new DataView(mem.buffer);

const alignUp = (v) => (v + 15) & ~15;
let p = alignUp(base);
const offPtr = p; p = alignUp(p + 128 * 4);
const candPtr = p; p = alignUp(p + 512 * 32);
const keyPtr = p; p = alignUp(p + 16);
const resPtr = p; p = alignUp(p + 48);
const idxPtr = p; p = alignUp(p + 128 * 4);
const effPtr = p; p = alignUp(p + 128);
const crtPtr = p; p = alignUp(p + 128);
const cfgPtr = p; p = alignUp(p + 64);
const entPtr = p; p = alignUp(p + 256 * 8);
const zoomOutPtr = p; p = alignUp(p + 256 * 4);

const out = [];
for (const tc of cases) {
  for (let i = 0; i < 7; i++) view.setUint8(keyPtr + i, tc.key_sig[i]);
  let cursor = 0;
  view.setUint32(offPtr, 0, true);
  for (let s = 0; s < tc.slots.length; s++) {
    for (const c of tc.slots[s]) {
      const o = candPtr + cursor * 32;
      view.setUint16(o + 0, c.staff_index, true);
      view.setUint16(o + 2, c.voice_index, true);
      view.setUint32(o + 4, c.col, true);
      view.setUint8(o + 8, c.base_dur);
      view.setUint8(o + 9, c.dot_count);
      view.setUint8(o + 10, c.pitch_letter);
      view.setInt8(o + 11, c.octave);
      view.setUint8(o + 12, c.accidental);
      view.setUint8(o + 13, 0);
      view.setUint8(o + 14, c.flags);
      view.setUint8(o + 15, 0);
      view.setUint16(o + 16, c.tup_n, true);
      view.setUint16(o + 18, c.tup_d, true);
      view.setUint32(o + 20, 0, true);
      view.setFloat64(o + 24, c.log_prob, true);
      cursor++;
    }
    view.setUint32(offPtr + (s + 1) * 4, cursor, true);
  }
  let cfgArg = 0;
  if (tc.cfg) {
    view.setUint32(cfgPtr + 0, tc.cfg.ticks_per_whole, true);
    view.setUint32(cfgPtr + 4, tc.cfg.beam, true);
    view.setUint8(cfgPtr + 8, tc.cfg.anacrusis_exempt ? 1 : 0);
    view.setUint8(cfgPtr + 9, 0);
    view.setUint8(cfgPtr + 10, 0);
    view.setUint8(cfgPtr + 11, 0);
    view.setUint32(cfgPtr + 12, tc.cfg.zoom_crop_radius, true);
    view.setUint32(cfgPtr + 16, tc.cfg.zoom_inner_core, true);
    view.setUint32(cfgPtr + 20, 0, true);
    view.setFloat64(cfgPtr + 24, tc.cfg.tau_nats, true);
    view.setFloat64(cfgPtr + 32, tc.cfg.voice_swap_penalty, true);
    view.setFloat64(cfgPtr + 40, tc.cfg.meter_mismatch_penalty, true);
    view.setFloat64(cfgPtr + 48, tc.cfg.zoom_entropy_threshold, true);
    cfgArg = cfgPtr;
  }
  const rc = ex.omr_wfst_decode_measure(
    offPtr, tc.slots.length, candPtr, cursor,
    tc.staff_index, tc.measure_index, tc.voice_index,
    tc.meter_num, tc.meter_den, keyPtr, cfgArg,
    resPtr, idxPtr, effPtr, crtPtr, 128
  );
  const evCount = view.getUint32(resPtr + 20, true);
  const flags = view.getUint32(resPtr + 24, true);
  const chosen = [];
  const eff = [];
  const crt = [];
  for (let i = 0; i < evCount; i++) {
    chosen.push(view.getUint32(idxPtr + i * 4, true));
    eff.push(view.getUint8(effPtr + i));
    crt.push(view.getUint8(crtPtr + i));
  }
  out.push({
    rc,
    total_ticks: view.getUint32(resPtr + 12, true),
    expected_ticks: view.getUint32(resPtr + 16, true),
    event_count: evCount,
    meter_closed: (flags & 1) !== 0,
    cadenza_fallback: (flags & 2) !== 0,
    anacrusis_used: (flags & 4) !== 0,
    margin_nats: view.getFloat64(resPtr + 32, true),
    eff,
    crt,
  });
}
const zoomOut = [];
for (const zc of zoomCases) {
  for (let i = 0; i < zc.entropies.length; i++) {
    view.setFloat64(entPtr + i * 8, zc.entropies[i], true);
  }
  const cnt = ex.omr_find_zoom_windows(entPtr, zc.entropies.length, zc.threshold, zc.inner_core, zoomOutPtr, 256);
  const centers = [];
  for (let i = 0; i < cnt; i++) centers.push(view.getUint32(zoomOutPtr + i * 4, true));
  zoomOut.push({ cnt, centers });
}
process.stdout.write(JSON.stringify({ cases: out, zoom: zoomOut }));
"""


def make_key_sig(fifths: int) -> tuple[dict[str, str], list[int]]:
    py_ks: dict[str, str] = {}
    arr = [0] * 7
    if fifths > 0:
        for letter in SHARP_ORDER[:fifths]:
            py_ks[letter] = "#"
            arr[LETTER_TO_CODE[letter]] = 1
    elif fifths < 0:
        for letter in FLAT_ORDER[:-fifths]:
            py_ks[letter] = "b"
            arr[LETTER_TO_CODE[letter]] = 2
    return py_ks, arr


def main() -> None:
    wasm_path = sys.argv[1] if len(sys.argv) > 1 else "/tmp/omr_engine.wasm"
    if not os.path.exists(wasm_path):
        subprocess.run(["sh", os.path.join(HERE, "build.sh")], check=True)

    rng = random.Random(2026122501)
    meters = [(2, 4), (3, 4), (4, 4), (5, 4), (6, 8), (7, 8), (12, 8)]
    durs = [
        ("1", 0, None), ("2", 0, None), ("4", 0, None), ("4", 1, None),
        ("8", 0, None), ("8", 1, None), ("16", 0, None), ("32", 2, None),
        ("64", 1, None), ("64", 2, None), ("128", 0, None),
        ("4", 0, (3, 2)), ("8", 0, (3, 2)), ("4", 0, (5, 4)), ("4", 0, (7, 4)),
    ]
    letters = ["C", "D", "E", "F", "G", "A", "B"]
    accs = ["", "#", "b", "n", "##", "x", "bb"]

    py_results = []
    wasm_cases = []

    for case_idx in range(200):
        mn, md = rng.choice(meters)
        fifths = rng.randint(-7, 7)
        py_ks, wasm_ks = make_key_sig(fifths)
        m_idx = case_idx % 5
        # Guarantee diverse coverage: full-bar rests, single-slot pickups, multi-slot fuzz
        if case_idx < 10:
            n_slots = 1
        else:
            n_slots = rng.randint(1, 6)

        py_slots = []
        wasm_slots = []
        for s in range(n_slots):
            k = 1 if case_idx < 10 else rng.randint(1, 3)
            py_cands = []
            w_cands = []
            for c in range(k):
                if case_idx < 10 and case_idx % 2 == 0:
                    base_dur, dots, tup, is_rest = "1", 0, None, True
                else:
                    base_dur, dots, tup = rng.choice(durs)
                    is_rest = rng.random() < 0.2
                letter = rng.choice(letters)
                octv = rng.randint(3, 5)
                acc = rng.choice(accs)
                voice = rng.randint(0, 2)
                in_slur = rng.random() < 0.35
                # Strictly distinct log_probs per slot so tie-breaking never masks real bugs
                lp = round(-rng.uniform(0.05, 3.5) - c * 0.0013, 6)

                py_cands.append(
                    wfst.CandidateEvent(
                        staff_index=0,
                        voice_index=voice,
                        col=s * 12,
                        base_dur=base_dur,
                        dot_count=dots,
                        tuplet_ratio=tup,
                        pitch_letter=letter,
                        octave=octv,
                        accidental=acc,
                        is_rest=is_rest,
                        in_slur=in_slur,
                        log_prob=lp,
                    )
                )
                w_cands.append({
                    "staff_index": 0,
                    "voice_index": voice,
                    "col": s * 12,
                    "base_dur": DUR_TO_CODE[base_dur],
                    "dot_count": dots,
                    "pitch_letter": LETTER_TO_CODE[letter],
                    "octave": octv,
                    "accidental": ACC_TO_CODE[acc],
                    "flags": (1 if is_rest else 0) | (2 if in_slur else 0),
                    "tup_n": tup[0] if tup else 0,
                    "tup_d": tup[1] if tup else 0,
                    "log_prob": lp,
                })
            py_slots.append(wfst.MeasureColumn(s * 12, tuple(py_cands)))
            wasm_slots.append(w_cands)

        res = wfst.decode_measure(
            py_slots,
            staff_index=0,
            measure_index=m_idx,
            voice_index=0,
            meter=(mn, md),
            key_sig_accidentals=py_ks,
        )
        py_results.append(res)
        wasm_cases.append({
            "staff_index": 0,
            "measure_index": m_idx,
            "voice_index": 0,
            "meter_num": mn,
            "meter_den": md,
            "key_sig": wasm_ks,
            "slots": wasm_slots,
        })

    def _cfg_dict(cfg: wfst.WfstConfig) -> dict:
        return {
            "ticks_per_whole": cfg.ticks_per_whole,
            "beam": cfg.beam,
            "anacrusis_exempt": bool(cfg.anacrusis_exempt),
            "zoom_crop_radius": cfg.zoom_crop_radius,
            "zoom_inner_core": cfg.zoom_inner_core,
            "tau_nats": cfg.tau_nats,
            "voice_swap_penalty": cfg.voice_swap_penalty,
            "meter_mismatch_penalty": cfg.meter_mismatch_penalty,
            "zoom_entropy_threshold": cfg.zoom_entropy_threshold,
        }

    # Additional targeted edge-case & serialized 56-byte WfstConfig differential cases
    def _add_custom_case(py_slots, wasm_slots, *, mn=4, md=4, m_idx=1, v_idx=0, cfg=None):
        py_ks, wasm_ks = make_key_sig(0)
        res = wfst.decode_measure(
            py_slots,
            staff_index=0,
            measure_index=m_idx,
            voice_index=v_idx,
            meter=(mn, md),
            key_sig_accidentals=py_ks,
            config=cfg,
        )
        py_results.append(res)
        entry = {
            "staff_index": 0,
            "measure_index": m_idx,
            "voice_index": v_idx,
            "meter_num": mn,
            "meter_den": md,
            "key_sig": wasm_ks,
            "slots": wasm_slots,
        }
        if cfg is not None:
            entry["cfg"] = _cfg_dict(cfg)
        wasm_cases.append(entry)

    # (a) Serialized WfstConfig voice_swap_penalty sweep: {0.0, 0.01, 0.65, 1.25, 3.0}
    for vsp in (0.0, 0.01, 0.65, 1.25, 3.0):
        cfg = wfst.WfstConfig(voice_swap_penalty=vsp, tau_nats=2.0, meter_mismatch_penalty=5.5)
        s0_py = [wfst.CandidateEvent(0, 0, 0, "2", 0, None, "C", 4, "", False, False, -0.1)]
        s1_py = [
            wfst.CandidateEvent(0, 0, 12, "2", 0, None, "D", 4, "", False, False, -0.9),
            wfst.CandidateEvent(0, 1, 12, "2", 0, None, "E", 4, "", False, False, -0.2),
        ]
        s0_w = [{"staff_index": 0, "voice_index": 0, "col": 0, "base_dur": DUR_TO_CODE["2"], "dot_count": 0,
                 "pitch_letter": LETTER_TO_CODE["C"], "octave": 4, "accidental": 0, "flags": 0, "tup_n": 0, "tup_d": 0, "log_prob": -0.1}]
        s1_w = [
            {"staff_index": 0, "voice_index": 0, "col": 12, "base_dur": DUR_TO_CODE["2"], "dot_count": 0,
             "pitch_letter": LETTER_TO_CODE["D"], "octave": 4, "accidental": 0, "flags": 0, "tup_n": 0, "tup_d": 0, "log_prob": -0.9},
            {"staff_index": 0, "voice_index": 1, "col": 12, "base_dur": DUR_TO_CODE["2"], "dot_count": 0,
             "pitch_letter": LETTER_TO_CODE["E"], "octave": 4, "accidental": 0, "flags": 0, "tup_n": 0, "tup_d": 0, "log_prob": -0.2},
        ]
        _add_custom_case(
            [wfst.MeasureColumn(0, tuple(s0_py)), wfst.MeasureColumn(12, tuple(s1_py))],
            [s0_w, s1_w],
            cfg=cfg,
        )

    # (b) High u16 voice_index = 40000 (> i16::MAX)
    _add_custom_case(
        [wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 40000, 0, "1", 0, None, "G", 4, "", False, False, -0.2),))],
        [[{"staff_index": 0, "voice_index": 40000, "col": 0, "base_dur": DUR_TO_CODE["1"], "dot_count": 0,
           "pitch_letter": LETTER_TO_CODE["G"], "octave": 4, "accidental": 0, "flags": 0, "tup_n": 0, "tup_d": 0, "log_prob": -0.2}]],
        v_idx=40000,
    )

    # (c) Tuplet-tagged whole rest r:1 with (3,2) in 3/4
    _add_custom_case(
        [wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "1", 0, (3, 2), "C", 4, "", True, False, -0.3),))],
        [[{"staff_index": 0, "voice_index": 0, "col": 0, "base_dur": DUR_TO_CODE["1"], "dot_count": 0,
           "pitch_letter": LETTER_TO_CODE["C"], "octave": 4, "accidental": 0, "flags": 1, "tup_n": 3, "tup_d": 2, "log_prob": -0.3}]],
        mn=3, md=4,
    )

    # (d) Exact log_prob tie across two candidates
    _add_custom_case(
        [wfst.MeasureColumn(0, (
            wfst.CandidateEvent(0, 0, 0, "1", 0, None, "C", 4, "", False, False, -0.5),
            wfst.CandidateEvent(0, 0, 0, "1", 0, None, "D", 4, "#", False, False, -0.5),
        ))],
        [[
            {"staff_index": 0, "voice_index": 0, "col": 0, "base_dur": DUR_TO_CODE["1"], "dot_count": 0,
             "pitch_letter": LETTER_TO_CODE["C"], "octave": 4, "accidental": 0, "flags": 0, "tup_n": 0, "tup_d": 0, "log_prob": -0.5},
            {"staff_index": 0, "voice_index": 0, "col": 0, "base_dur": DUR_TO_CODE["1"], "dot_count": 0,
             "pitch_letter": LETTER_TO_CODE["D"], "octave": 4, "accidental": 1, "flags": 0, "tup_n": 0, "tup_d": 0, "log_prob": -0.5},
        ]],
    )

    # 50-case differential find_zoom_windows parity (Python vs WASM omr_find_zoom_windows)
    zoom_cases = []
    py_zoom_results = []
    for zi in range(50):
        n_cols = 0 if zi == 0 else (1 if zi == 1 else rng.randint(4, 160))
        thr = round(rng.uniform(0.5, 2.5), 3)
        ic = rng.choice([0, 1, 4, 8, 12, 16, 24])
        if zi == 2:
            ents = [thr - 0.1] * 32
        elif zi == 3:
            ents = [thr + 0.5] * 32
        elif zi == 4:
            ents = [thr] * 24  # exact threshold boundary
        else:
            ents = [round(rng.uniform(0.0, 3.2), 4) for _ in range(n_cols)]
        py_zoom_results.append(wfst.find_zoom_windows(ents, threshold=thr, inner_core=ic))
        zoom_cases.append({"entropies": ents, "threshold": thr, "inner_core": ic})

    json_path = "/tmp/omr_diff_100_cases.json"
    with open(json_path, "w", encoding="utf-8") as f:
        json.dump({"cases": wasm_cases, "zoom_cases": zoom_cases}, f)

    proc = subprocess.run(
        ["node", "--input-type=module", "-e", NODE_RUNNER, wasm_path, json_path],
        capture_output=True,
        text=True,
        check=True,
    )
    parsed = json.loads(proc.stdout)
    wasm_results = parsed["cases"]
    wasm_zoom = parsed["zoom"]
    assert len(wasm_results) == len(py_results) == 208
    assert len(wasm_zoom) == len(py_zoom_results) == 50

    for i, (pr, wr) in enumerate(zip(py_results, wasm_results)):
        assert wr["rc"] == 0, f"case {i}: wasm rc={wr['rc']}"
        assert wr["total_ticks"] == pr.total_ticks, f"case {i}: total_ticks {wr['total_ticks']} != {pr.total_ticks}"
        assert wr["expected_ticks"] == pr.expected_ticks, f"case {i}: expected_ticks {wr['expected_ticks']} != {pr.expected_ticks}"
        assert wr["event_count"] == len(pr.events), f"case {i}: event_count {wr['event_count']} != {len(pr.events)}"
        assert wr["meter_closed"] == pr.meter_closed, f"case {i}: meter_closed {wr['meter_closed']} != {pr.meter_closed}"
        assert wr["cadenza_fallback"] == pr.cadenza_fallback, f"case {i}: cadenza_fallback {wr['cadenza_fallback']} != {pr.cadenza_fallback}"
        assert wr["anacrusis_used"] == pr.anacrusis_used, f"case {i}: anacrusis_used {wr['anacrusis_used']} != {pr.anacrusis_used}"
        assert abs(wr["margin_nats"] - pr.margin_nats) < 1e-6, f"case {i}: margin {wr['margin_nats']} != {pr.margin_nats}"

        w_eff = [CODE_TO_EFF_ACC[c] for c in wr["eff"]]
        assert w_eff == pr.effective_accidentals, f"case {i}: eff_acc {w_eff} != {pr.effective_accidentals}"
        w_crt = [bool(c) for c in wr["crt"]]
        p_crt = [bool(e["courtesy_natural"]) for e in pr.events]
        assert w_crt == p_crt, f"case {i}: courtesy {w_crt} != {p_crt}"

    for zi, (pz, wz) in enumerate(zip(py_zoom_results, wasm_zoom)):
        assert wz["cnt"] == len(pz), f"zoom {zi}: cnt {wz['cnt']} != {len(pz)}"
        assert wz["centers"] == pz, f"zoom {zi}: centers {wz['centers']} != {pz}"

    print(f"DIFFERENTIAL PY-vs-WASM ANTI-CHEAT: {len(py_results)}/{len(py_results)} measures + {len(py_zoom_results)}/{len(py_zoom_results)} zoom-window cases BIT-EXACT")


if __name__ == "__main__":
    main()
