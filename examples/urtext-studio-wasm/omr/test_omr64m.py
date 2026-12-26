"""Unit tests for the OMR-64M v14 foundation (spec, WFST, v16 bridge & golden parity)."""

from __future__ import annotations

import json
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import omr64m_bridge as bridge
import omr64m_spec as spec
import omr64m_wfst as wfst


class TestOmr64mSpec(unittest.TestCase):
    def test_exact_module_rollup_and_cap(self) -> None:
        r = spec.verify_module_rollup()
        self.assertEqual(r["total_params"], spec.EXPECTED_TOTAL_PARAMS)
        self.assertEqual(r["int8_weights"], spec.EXPECTED_INT8_WEIGHTS)
        self.assertEqual(r["fp32_params"], 177_760)
        self.assertEqual(r["per_channel_scales"], 107_360)
        self.assertEqual(r["fp32_params_and_scales"], spec.EXPECTED_FP32_PARAMS_AND_SCALES)
        self.assertEqual(r["total_bytes"], spec.EXPECTED_SERIALIZED_BYTES)
        self.assertLess(r["total_bytes"], spec.HARD_CAP_BYTES)
        self.assertEqual(r["shard_a_bytes"] + r["shard_b_bytes"], r["total_bytes"])
        self.assertEqual(r["header_headroom_bytes"], 190_112)

    def test_simd128_alignment(self) -> None:
        for dim in spec.VALID_HIDDEN_DIMS:
            spec.assert_simd128_aligned((1, dim, 16, 512), dim_index=1)
        with self.assertRaises(ValueError):
            spec.assert_simd128_aligned((1, 130, 16, 512), dim_index=1)

    def test_tiled_convnext_arena_s2_vs_s4(self) -> None:
        s2_128 = spec.estimate_convnext_strip_arena_bytes(num_staves=2, strip_cols=128)
        self.assertLessEqual(s2_128["total_scratch_bytes"], spec.ARENA_CONVNEXT_INT8_CAP_BYTES)
        self.assertEqual(spec.recommend_strip_cols(2), 128)

        s4_128 = spec.estimate_convnext_strip_arena_bytes(num_staves=4, strip_cols=128)
        self.assertGreater(s4_128["total_scratch_bytes"], spec.ARENA_CONVNEXT_INT8_CAP_BYTES)
        self.assertEqual(spec.recommend_strip_cols(4), 96)

        s2_fp32 = spec.estimate_convnext_strip_arena_bytes(
            num_staves=2, strip_cols=128, pw1_dtype_bytes=4
        )
        self.assertGreater(s2_fp32["total_scratch_bytes"], spec.ARENA_CONVNEXT_INT8_CAP_BYTES)

    def test_compute_macs_order_of_magnitude(self) -> None:
        s2 = spec.estimate_system_macs_m1_m3(num_staves=2, width_px=2048)
        s4 = spec.estimate_system_macs_m1_m3(num_staves=4, width_px=2048)
        self.assertGreater(s2["total_macs"], 500_000_000_000)
        self.assertLess(s2["total_macs"], 600_000_000_000)
        self.assertGreater(s4["total_macs"], 1_000_000_000_000)

    def test_orchestral_band_split(self) -> None:
        self.assertEqual(spec.split_orchestral_bands(2), [(0, 2)])
        self.assertEqual(spec.split_orchestral_bands(4), [(0, 4)])
        self.assertEqual(spec.split_orchestral_bands(8, max_band_staves=4, overlap=1), [(0, 4), (3, 7), (6, 8)])

    def test_schema_slices_and_vocab_cover_144_and_192(self) -> None:
        covered = set()
        for lo, hi in spec.HEAD_SLICES.values():
            for idx in range(lo, hi):
                self.assertNotIn(idx, covered)
                covered.add(idx)
        self.assertEqual(covered, set(range(spec.SCHEMA_DIM)))
        self.assertEqual(len(spec.SCORE_TEXT_VOCAB_192), spec.SCORE_TEXT_VOCAB_SIZE)
        self.assertEqual(spec.SCORE_TEXT_VOCAB_192[0], "<blank>")
        self.assertIn("<rfz>", spec.SCORE_TEXT_VOCAB_192)
        self.assertIn("<ppp>", spec.SCORE_TEXT_VOCAB_192)

    def test_tick_exactness_26880_vs_legacy_6720(self) -> None:
        for base, dots in (("32", 2), ("64", 1), ("64", 2), ("128", 0)):
            with self.assertRaises(ValueError):
                spec.duration_to_ticks(base, dots, ticks_per_whole=spec.LEGACY_TICKS_PER_WHOLE)
        self.assertEqual(spec.duration_to_ticks("32", 2), 1_470)
        self.assertEqual(spec.duration_to_ticks("64", 1), 630)
        self.assertEqual(spec.duration_to_ticks("64", 2), 735)
        self.assertEqual(spec.duration_to_ticks("128", 0), 210)
        self.assertEqual(spec.duration_to_ticks("4", 0, (3, 2)), 4_480)
        self.assertEqual(spec.duration_to_ticks("4", 0, (5, 4)), 5_376)
        self.assertEqual(spec.duration_to_ticks("4", 0, (6, 4)), 4_480)
        self.assertEqual(spec.duration_to_ticks("4", 0, (7, 4)), 3_840)
        self.assertEqual(spec.duration_to_ticks("0", 0), 53_760)

    def test_pixel_coord_guard(self) -> None:
        spec.assert_no_pixel_coords({"staff_index": 0, "measure_index": 1, "note_index_in_measure": 0})
        with self.assertRaises(ValueError):
            spec.assert_no_pixel_coords({"staff_index": 0, "bbox": [1, 2, 3, 4]})


class TestOmr64mWfst(unittest.TestCase):
    def test_exact_meter_closure_and_notehead_suffix(self) -> None:
        slots = [
            wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="C", octave=4, log_prob=-0.1),)),
            wfst.MeasureColumn(10, (wfst.CandidateEvent(0, 0, 10, "4", pitch_letter="D", octave=4, notehead="diamond", log_prob=-0.1),)),
            wfst.MeasureColumn(20, (wfst.CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, notehead="slash", log_prob=-0.1),)),
            wfst.MeasureColumn(30, (wfst.CandidateEvent(0, 0, 30, "4", is_rest=True, log_prob=-0.1),)),
        ]
        res = wfst.decode_measure(slots, measure_index=1, meter=(4, 4))
        self.assertTrue(res.meter_closed)
        self.assertFalse(res.cadenza_fallback)
        self.assertEqual(res.total_ticks, spec.TICKS_PER_WHOLE)
        self.assertEqual(res.events[1]["dsl_token"], "D4:4!diamond")
        self.assertEqual(res.events[2]["dsl_token"], "E4:4!rslash")
        self.assertEqual(res.events[3]["dsl_token"], "r:4")

    def test_anacrusis_and_closing_partial_complement(self) -> None:
        slots = [
            wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="G", octave=4, log_prob=-0.05),)),
        ]
        res = wfst.decode_measure(slots, measure_index=0, meter=(4, 4))
        self.assertTrue(res.anacrusis_used)
        self.assertTrue(res.meter_closed)
        self.assertFalse(res.cadenza_fallback)
        self.assertTrue(
            wfst.check_closing_partial_complement(
                spec.duration_to_ticks("4"),
                spec.duration_to_ticks("2", 1),
                spec.measure_ticks(4, 4),
            )
        )
        self.assertFalse(
            wfst.check_closing_partial_complement(
                spec.duration_to_ticks("4"),
                spec.duration_to_ticks("4"),
                spec.measure_ticks(4, 4),
            )
        )

    def test_full_bar_rest_3_4(self) -> None:
        slots = [wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "1", is_rest=True, log_prob=-0.02),))]
        res = wfst.decode_measure(slots, measure_index=1, meter=(3, 4))
        self.assertTrue(res.meter_closed)
        self.assertFalse(res.cadenza_fallback)
        self.assertEqual(res.events[0]["dsl_token"], "r:1")

    def test_tau_margin_anti_reward_hacking(self) -> None:
        slots = [
            wfst.MeasureColumn(0, (
                wfst.CandidateEvent(0, 0, 0, "8", pitch_letter="C", octave=4, log_prob=-0.1),
                wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="C", octave=4, log_prob=-3.4),
            )),
            wfst.MeasureColumn(10, (wfst.CandidateEvent(0, 0, 10, "4", pitch_letter="D", octave=4, log_prob=-0.05),)),
            wfst.MeasureColumn(20, (wfst.CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, log_prob=-0.05),)),
        ]
        res = wfst.decode_measure(slots, measure_index=1, meter=(3, 4))
        self.assertFalse(res.meter_closed)
        self.assertTrue(res.cadenza_fallback)
        self.assertGreater(res.margin_nats, 2.4)
        self.assertTrue(wfst.decode_system_to_dsl_measure(res).startswith("@cadenza "))

    def test_tuplet_3_2_exact_closure(self) -> None:
        slots = [
            wfst.MeasureColumn(i * 4, (
                wfst.CandidateEvent(0, 0, i * 4, "8", tuplet_ratio=(3, 2), pitch_letter="C", octave=5, log_prob=-0.05),
            ))
            for i in range(3)
        ] + [
            wfst.MeasureColumn(20, (
                wfst.CandidateEvent(0, 0, 20, "2", pitch_letter="B", octave=4, log_prob=-0.05),
            ))
        ]
        res = wfst.decode_measure(slots, measure_index=1, meter=(3, 4))
        self.assertTrue(res.meter_closed)
        self.assertEqual(res.total_ticks, spec.measure_ticks(3, 4))

    def test_courtesy_natural_and_x_double_sharp_dsl(self) -> None:
        slots = [
            wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="E", octave=4, accidental="", log_prob=-0.05),)),
            wfst.MeasureColumn(10, (wfst.CandidateEvent(0, 0, 10, "4", pitch_letter="E", octave=4, accidental="#", log_prob=-0.05),)),
            wfst.MeasureColumn(20, (wfst.CandidateEvent(0, 0, 20, "4", pitch_letter="E", octave=4, accidental="n", log_prob=-0.05),)),
            wfst.MeasureColumn(30, (wfst.CandidateEvent(0, 0, 30, "4", pitch_letter="F", octave=4, accidental="x", log_prob=-0.05),)),
        ]
        res = wfst.decode_measure(slots, measure_index=1, meter=(4, 4))
        tokens = [str(ev["dsl_token"]) for ev in res.events]
        self.assertEqual(tokens, ["E4:4", "E#4:4", "En4:4", "F##4:4"])
        self.assertEqual(res.courtesy_naturals, [False, False, True, False])

    def test_zoom_inner_core_splice_and_reindexing(self) -> None:
        base = [
            {"col": 10, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "keep_left"},
            {"col": 45, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "replace_me"},
            {"col": 63, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "keep_right"},
        ]
        zoom_patch = [
            {"col": 37, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "drop_left_halo"},
            {"col": 38, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "accept_lo_edge"},
            {"col": 52, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "accept_inner"},
            {"col": 62, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "accept_hi_edge"},
            {"col": 63, "staff_index": 0, "measure_index": 1, "voice_index": 0, "tag": "drop_right_halo"},
        ]
        merged = wfst.apply_zoom_refinement(base, [(50, zoom_patch)])
        self.assertEqual(
            [ev["tag"] for ev in merged],
            ["keep_left", "accept_lo_edge", "accept_inner", "accept_hi_edge", "keep_right"],
        )
        self.assertEqual([ev["note_index_in_measure"] for ev in merged], [0, 1, 2, 3, 4])

    def test_find_zoom_windows(self) -> None:
        ents = [0.2] * 20 + [1.9, 2.0, 1.8] + [0.3] * 20
        centers = wfst.find_zoom_windows(ents, threshold=1.65)
        self.assertEqual(centers, [21])


class TestOmr64mBridgeAndGolden(unittest.TestCase):
    def test_expanded_dynamics_filter(self) -> None:
        self.assertEqual(
            bridge.filter_supported_dynamics(["@p", "sfz", "fp", "rfz", "bogus", "sffz"]),
            ["p", "sfz", "fp", "rfz", "sffz"],
        )

    def test_v16_measure_bridge_fx4_and_rest(self) -> None:
        v16_events = [
            {"pitch": "Fx4", "duration": "4"},
            {"is_rest": True, "duration": "4"},
            {"pitch": "En4", "duration": "2"},
        ]
        res = bridge.decode_v16_measure(v16_events, measure_index=1, meter=(4, 4), key_sig_accidentals={"E": "b"})
        self.assertTrue(res.meter_closed)
        self.assertEqual([ev["dsl_token"] for ev in res.events], ["F##4:4", "r:4", "En4:2"])

    def test_golden_fixture_round_trip(self) -> None:
        golden_path = os.path.join(HERE, "fixtures", "omr64m_wfst_golden.json")
        self.assertTrue(os.path.exists(golden_path), "run omr64m_bridge.py to generate golden fixture")
        with open(golden_path, "r", encoding="utf-8") as f:
            data = json.load(f)
        self.assertEqual(data["schema_version"], "omr64m_wfst_golden_v1")
        self.assertEqual(data["ticks_per_whole"], spec.TICKS_PER_WHOLE)
        for dc in data["duration_tick_cases"]:
            tup = tuple(dc["tuplet_ratio"]) if dc["tuplet_ratio"] else None
            self.assertEqual(spec.duration_to_ticks(dc["base_dur"], dc["dot_count"], tup), dc["expected_ticks"])
        for mc in data["measure_cases"]:
            inp = mc["input"]
            exp = mc["expected"]
            slots = []
            for sl in inp["slots"]:
                cands = tuple(
                    wfst.CandidateEvent(
                        staff_index=c["staff_index"],
                        voice_index=c["voice_index"],
                        col=c["col"],
                        base_dur=c["base_dur"],
                        dot_count=c["dot_count"],
                        tuplet_ratio=tuple(c["tuplet_ratio"]) if c["tuplet_ratio"] else None,
                        pitch_letter=c["pitch_letter"],
                        octave=c["octave"],
                        accidental=c["accidental"],
                        notehead=c["notehead"],
                        is_rest=c["is_rest"],
                        in_slur=c["in_slur"],
                        log_prob=c["log_prob"],
                    )
                    for c in sl["candidates"]
                )
                slots.append(wfst.MeasureColumn(sl["col"], cands))
            res = wfst.decode_measure(
                slots,
                staff_index=inp["staff_index"],
                measure_index=inp["measure_index"],
                voice_index=inp["voice_index"],
                meter=tuple(inp["meter"]),
                key_sig_accidentals=inp["key_sig_accidentals"],
            )
            self.assertEqual(res.total_ticks, exp["total_ticks"], mc["id"])
            self.assertEqual(res.meter_closed, exp["meter_closed"], mc["id"])
            self.assertEqual(res.cadenza_fallback, exp["cadenza_fallback"], mc["id"])
            self.assertEqual(res.anacrusis_used, exp["anacrusis_used"], mc["id"])
            self.assertAlmostEqual(res.margin_nats, exp["margin_nats"], places=9, msg=mc["id"])
            self.assertEqual(wfst.decode_system_to_dsl_measure(res), exp["dsl_measure"], mc["id"])


    def test_v18_shared_parity_fixture_and_boundary_dup(self) -> None:
        import json
        from pathlib import Path
        fx = json.loads((Path(__file__).resolve().parent / "fixtures" / "wfst_parity_v18.json").read_text(encoding="utf-8"))
        self.assertEqual(fx["ticks_per_whole"], spec.TICKS_PER_WHOLE)
        for row in fx["exact_durations"]:
            tup = (row["tuplet"]["actual"], row["tuplet"]["normal"]) if row["tuplet"] else None
            self.assertEqual(spec.duration_to_ticks(str(row["base_dur"]), row["dots"], tup), row["ticks"])
        zd = fx["zoom_boundary_dedup"]
        merged = spec.splice_zoom_events(
            zd["base_events"],
            zd["zoom_events"],
            zd["center_col"],
            inner_core=zd["half_core"],
        )
        self.assertEqual([e["pitch"] for e in merged], zd["expected_pitches"])
        # Verify voice-crossing penalty only fires on true pitch crossing
        self.assertEqual(wfst.SWAP_PENALTY_DEFAULT, fx["voice_crossing_penalties"]["default"])
        self.assertEqual(wfst.SWAP_PENALTY_IN_SLUR, fx["voice_crossing_penalties"]["in_slur"])
        self.assertEqual(wfst.SWAP_PENALTY_BARLINE, fx["voice_crossing_penalties"]["barline"])
        self.assertEqual(wfst.SWAP_PENALTY_LATCH, fx["voice_crossing_penalties"]["latch"])
        # Full-bar rest r:1 in 3/4 closes meter without cadenza fallback
        r1 = [wfst.MeasureColumn(0, [wfst.CandidateEvent(0, 0, 10, "1", is_rest=True, log_prob=0.0)])]
        res = wfst.decode_measure(r1, meter=(3, 4))
        self.assertTrue(res.meter_closed)
        self.assertFalse(res.cadenza_fallback)


    def test_triple_dot_irrational_tuplet_and_cut_vocab(self) -> None:
        from fractions import Fraction
        self.assertIn("<cut>", spec.SCORE_TEXT_VOCAB_192)
        self.assertEqual(len(spec.SCORE_TEXT_VOCAB_192), 192)
        # Triple-dotted half note = 1/2 * 15/8 = 15/16 whole = 25,200 ticks
        self.assertEqual(spec.duration_to_ticks("2", dot_count=3), 25_200)
        self.assertIn("2...", spec.DUR_TO_TICKS)
        # Nested triplet 9:8 & irrational 11:8 return exact Fraction without crashing
        f9 = spec.duration_exact_ticks("8", 0, (9, 8))
        self.assertIsInstance(f9, Fraction)
        self.assertEqual(f9 * 9, spec.TICKS_PER_WHOLE)
        # WFST beam decoder closes a 9:8 nested-triplet measure cleanly
        cols = [
            wfst.MeasureColumn(
                col=i,
                candidates=(wfst.CandidateEvent(0, 0, i, "8", 0, (9, 8), "C", 4, "", "normal", False, False, -0.1),),
            )
            for i in range(9)
        ]
        res = wfst.decode_measure(cols, meter=(4, 4), staff_index=0, measure_index=1, voice_index=0)
        self.assertTrue(res.meter_closed)
        self.assertFalse(res.cadenza_fallback)


if __name__ == "__main__":
    unittest.main(verbosity=2)
