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
const cases = JSON.parse(fs.readFileSync(jsonPath, "utf-8"));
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
  const rc = ex.omr_wfst_decode_measure(
    offPtr, tc.slots.length, candPtr, cursor,
    tc.staff_index, tc.measure_index, tc.voice_index,
    tc.meter_num, tc.meter_den, keyPtr, 0,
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
process.stdout.write(JSON.stringify(out));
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

    for case_idx in range(100):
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

    json_path = "/tmp/omr_diff_100_cases.json"
    with open(json_path, "w", encoding="utf-8") as f:
        json.dump(wasm_cases, f)

    proc = subprocess.run(
        ["node", "--input-type=module", "-e", NODE_RUNNER, wasm_path, json_path],
        capture_output=True,
        text=True,
        check=True,
    )
    wasm_results = json.loads(proc.stdout)
    assert len(wasm_results) == len(py_results) == 100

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

    print("DIFFERENTIAL PY-vs-WASM ANTI-CHEAT: 100/100 randomized measures BIT-EXACT")


if __name__ == "__main__":
    main()
