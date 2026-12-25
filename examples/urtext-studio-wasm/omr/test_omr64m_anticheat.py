#!/usr/bin/env python3
"""Adversarial & metamorphic anti-cheat test suite for OMR-64M & Tier-2a pipeline.

Properties tested (zero mocks, pure seeded determinism):
1. 200-measure randomized WFST fuzzing: tick conservation, zero pixel-coord leaks,
   strict schema invariants, and clean exception-free decoding.
2. Metamorphic candidate permutation invariance (reordering hypotheses inside a
   slot with distinct log_probs cannot alter the chosen Viterbi path).
3. Monotonic tau anti-reward-hacking (lowering tau_nats can never force a bad
   meter snap that a higher tau_nats rejected).
4. Zoom inner-core boundary immunity (injecting arbitrary halo noise outside
   [center-inner, center+inner] changes 0 output events) & double-splice
   idempotency.
5. Cross-barline accidental isolation (alterations in measure m never bleed into m+1).
6. Tier-2a exporter anti-self-labeling guard (never copies CV predictions into
   ground-truth labels, strictly deduplicates floods, hash sensitivity).
7. Static Zero-rAF & `web/urtext_engine.wasm` immutability checks.
"""

from __future__ import annotations

import os
import random
import re
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import export_tier2a_crops as ex
import omr64m_bridge as bridge
import omr64m_spec as spec
import omr64m_wfst as wfst


class TestOmr64mAntiCheatFuzz(unittest.TestCase):
    def test_200_seeded_random_measures_invariants(self) -> None:
        rng = random.Random(20261225)
        meters = [(2, 4), (3, 4), (4, 4), (6, 8), (7, 8), (5, 4), (9, 8), (12, 8)]
        durs = [("1", 0, None), ("2", 0, None), ("4", 0, None), ("8", 0, None),
                ("16", 0, None), ("32", 2, None), ("64", 1, None), ("64", 2, None),
                ("128", 0, None), ("4", 0, (3, 2)), ("4", 0, (5, 4)), ("4", 0, (7, 4))]
        letters = ["C", "D", "E", "F", "G", "A", "B"]
        accs = ["", "#", "b", "n", "##", "x", "bb"]
        heads = ["normal", "diamond", "xhead", "slash", "tri", "sq"]

        for m_idx in range(200):
            meter = rng.choice(meters)
            n_slots = rng.randint(1, 8)
            slots = []
            for s in range(n_slots):
                k = rng.randint(1, 4)
                cands = []
                for c in range(k):
                    base_dur, dots, tup = rng.choice(durs)
                    cands.append(
                        wfst.CandidateEvent(
                            staff_index=rng.randint(0, 3),
                            voice_index=rng.randint(0, 3),
                            col=s * 12,
                            base_dur=base_dur,
                            dot_count=dots,
                            tuplet_ratio=tup,
                            pitch_letter=rng.choice(letters),
                            octave=rng.randint(2, 6),
                            accidental=rng.choice(accs),
                            notehead=rng.choice(heads),
                            is_rest=(rng.random() < 0.2),
                            in_slur=(rng.random() < 0.3),
                            log_prob=-rng.uniform(0.01, 4.0),
                        )
                    )
                slots.append(wfst.MeasureColumn(s * 12, tuple(cands)))

            res = wfst.decode_measure(
                slots,
                staff_index=0,
                measure_index=m_idx % 4,
                voice_index=0,
                meter=meter,
            )
            # Tick conservation
            self.assertEqual(sum(int(e["ticks"]) for e in res.events), res.total_ticks)
            # Contiguous rest-safe note indices
            self.assertEqual([e["note_index_in_measure"] for e in res.events], list(range(len(res.events))))
            # Zero pixel-coord leakage in event dicts and emitted DSL
            for e in res.events:
                spec.assert_no_pixel_coords(e)
            dsl = wfst.decode_system_to_dsl_measure(res)
            self.assertIsNone(spec.PIXEL_LEAK_RE.search(dsl), f"pixel leak in DSL: {dsl}")
            # Never emits raw 'x' double-sharp after canonicalization
            for e in res.events:
                tok = str(e["dsl_token"])
                self.assertNotIn("x", tok.replace("!xhead", ""), f"uncanonicalized x in {tok}")
            # Exact meter closed iff ticks match, r:1, or m0 anacrusis
            if res.cadenza_fallback:
                self.assertFalse(res.meter_closed)
                self.assertTrue(dsl.startswith("@cadenza "))

    def test_metamorphic_candidate_permutation_invariance(self) -> None:
        rng = random.Random(13372026)
        for trial in range(40):
            base_slots = []
            perm_slots = []
            for s in range(4):
                # Distinct log_probs guarantee unique argmax path
                cands = [
                    wfst.CandidateEvent(0, 0, s * 10, "4", pitch_letter="C", octave=4, log_prob=-0.1 - s * 0.01),
                    wfst.CandidateEvent(0, 0, s * 10, "8", pitch_letter="D", octave=4, log_prob=-0.5 - s * 0.02),
                    wfst.CandidateEvent(0, 0, s * 10, "2", pitch_letter="E", octave=4, log_prob=-1.2 - s * 0.03),
                ]
                shuffled = list(cands)
                rng.shuffle(shuffled)
                base_slots.append(wfst.MeasureColumn(s * 10, tuple(cands)))
                perm_slots.append(wfst.MeasureColumn(s * 10, tuple(shuffled)))
            r1 = wfst.decode_measure(base_slots, measure_index=1, meter=(4, 4))
            r2 = wfst.decode_measure(perm_slots, measure_index=1, meter=(4, 4))
            self.assertEqual(r1.total_ticks, r2.total_ticks, f"trial {trial}")
            self.assertEqual(r1.meter_closed, r2.meter_closed, f"trial {trial}")
            self.assertEqual(wfst.decode_system_to_dsl_measure(r1), wfst.decode_system_to_dsl_measure(r2), f"trial {trial}")

    def test_monotonic_tau_anti_reward_hacking(self) -> None:
        slots = [
            wfst.MeasureColumn(0, (
                wfst.CandidateEvent(0, 0, 0, "8", pitch_letter="C", octave=4, log_prob=-0.1),
                wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="C", octave=4, log_prob=-2.6),
            )),
            wfst.MeasureColumn(10, (wfst.CandidateEvent(0, 0, 10, "4", pitch_letter="D", octave=4, log_prob=-0.05),)),
            wfst.MeasureColumn(20, (wfst.CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, log_prob=-0.05),)),
        ]
        # Margin is 2.5 nats: strict tau=1.0 -> cadenza, tau=2.4 -> cadenza, tau=3.0 -> snaps
        r_low = wfst.decode_measure(slots, measure_index=1, meter=(3, 4), config=wfst.WfstConfig(tau_nats=1.0))
        r_mid = wfst.decode_measure(slots, measure_index=1, meter=(3, 4), config=wfst.WfstConfig(tau_nats=2.4))
        r_hi = wfst.decode_measure(slots, measure_index=1, meter=(3, 4), config=wfst.WfstConfig(tau_nats=3.0))
        self.assertTrue(r_low.cadenza_fallback)
        self.assertTrue(r_mid.cadenza_fallback)
        self.assertTrue(r_hi.meter_closed)
        self.assertFalse(r_hi.cadenza_fallback)

    def test_zoom_halo_immunity_and_idempotency(self) -> None:
        base = [
            {"col": 5, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "b0"},
            {"col": 49, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "old"},
            {"col": 80, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "b1"},
        ]
        clean_patch = [
            {"col": 46, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "z0"},
            {"col": 54, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "z1"},
        ]
        noisy_patch = clean_patch + [
            {"col": 34, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "halo_l"},
            {"col": 37, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "halo_l2"},
            {"col": 63, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "halo_r"},
            {"col": 66, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "halo_r2"},
        ]
        m_clean = wfst.apply_zoom_refinement(base, [(50, clean_patch)])
        m_noisy = wfst.apply_zoom_refinement(base, [(50, noisy_patch)])
        self.assertEqual(m_clean, m_noisy)
        # Double-splice idempotency
        m_twice = wfst.apply_zoom_refinement(m_clean, [(50, clean_patch)])
        self.assertEqual(m_clean, m_twice)
        self.assertEqual([e["note_index_in_measure"] for e in m_twice], [0, 1, 2, 3])

    def test_cross_barline_accidental_reset(self) -> None:
        m1 = wfst.decode_measure(
            [wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "1", pitch_letter="F", octave=4, accidental="#"),))],
            measure_index=1,
            meter=(4, 4),
        )
        m2 = wfst.decode_measure(
            [wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "1", pitch_letter="F", octave=4, accidental=""),))],
            measure_index=2,
            meter=(4, 4),
        )
        self.assertEqual(m1.effective_accidentals, ["#"])
        self.assertEqual(m2.effective_accidentals, [""])

    def test_tier2a_exporter_never_self_labels_and_dedups_flood(self) -> None:
        note_flood = [
            {
                "staff_index": 0,
                "measure_index": 1,
                "note_index_in_measure": i % 3,
                "reason": rng_reason,
                "confidence": 0.99,  # Even high conf must NEVER auto-label GT
                "pitch": "Fx4",
                "accidental": "x",
            }
            for i, rng_reason in enumerate(["low_note_conf", "rare_double_accidental", "low_note_conf"] * 10)
        ]
        m1 = ex.build_manifest_from_omr_result(
            {"staves": [{"staff_space_px": 12.0}], "triage": {"tier2_note_candidates": note_flood}},
            source_image="a.png",
            source_sha256="hash_a",
        )
        m2 = ex.build_manifest_from_omr_result(
            {"staves": [{"staff_space_px": 12.0}], "triage": {"tier2_note_candidates": note_flood}},
            source_image="b.png",
            source_sha256="hash_b",
        )
        self.assertEqual(m1["record_count"], 3)
        keys = [r["training_artifact"]["dedup_key"] for r in m1["records"]]
        self.assertEqual(len(keys), len(set(keys)))
        for r in m1["records"]:
            self.assertEqual(r["label"]["status"], "unlabeled_triage")
            self.assertIsNone(r["label"]["class_name"])
            self.assertIsNone(r["label"]["ground_truth_source"])
            self.assertEqual(r["triage"]["predicted_accidental"], "##")
            spec.assert_no_pixel_coords(r["anchor"])
        # Hash sensitivity across distinct source files
        self.assertNotEqual(m1["records"][0]["crop_id"], m2["records"][0]["crop_id"])

    def test_v16_bridge_rejects_invalid_pitch_and_pixel_leak(self) -> None:
        with self.assertRaises(ValueError):
            bridge.parse_pitch_parts("Z99")
        with self.assertRaises(ValueError):
            spec.assert_no_pixel_coords({"x_px": 42})

    def test_zero_raf_and_urtext_engine_untouched(self) -> None:
        root = os.path.dirname(HERE)
        for sub in ("omr", "omr-wasm"):
            d = os.path.join(root, sub)
            for name in os.listdir(d):
                if name.endswith(".mjs"):
                    if name.endswith("_anticheat.mjs"):
                        continue
                    with open(os.path.join(d, name), "r", encoding="utf-8") as f:
                        txt = f.read()
                    stripped = re.sub(r"/\*.*?\*/|//[^\n]*", "", txt, flags=re.S)
                    self.assertIsNone(
                        re.search(r"\b(requestAnimationFrame|redrawRaf)\b", stripped),
                        f"forbidden rAF reference in {sub}/{name}",
                    )
        eng = os.path.join(root, "web", "urtext_engine.wasm")
        self.assertEqual(os.path.getsize(eng), 5549, "web/urtext_engine.wasm size changed!")


    def test_spec_markdown_matches_live_python_rollup_no_doc_drift(self) -> None:
        spec_md_path = os.path.join(HERE, "OMR_64M_SPEC.md")
        with open(spec_md_path, "r", encoding="utf-8") as f:
            md = f.read()
        tot = spec.verify_module_rollup()
        self.assertIn(f"{tot['total_params']:,}", md, "OMR_64M_SPEC.md drifted from live total_params")
        self.assertIn(f"{tot['total_bytes']:,}", md, "OMR_64M_SPEC.md drifted from live total_bytes")
        self.assertIn(f"{tot['header_headroom_bytes']:,}", md, "OMR_64M_SPEC.md drifted from live headroom_bytes")

    def test_zero_math_random_in_omr_js_runtime(self) -> None:
        for fname in ("omr_solver.mjs", "omr_worker_rsab.mjs"):
            with open(os.path.join(HERE, fname), "r", encoding="utf-8") as f:
                txt = f.read()
            stripped = re.sub(r"/\*.*?\*/|//[^\n]*", "", txt, flags=re.S)
            self.assertIsNone(re.search(r"\bMath\.random\b", stripped), f"non-deterministic Math.random in {fname}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
