"""Unit tests for the OMR-64M v14 foundation (omr64m_spec.py & omr64m_wfst.py)."""

from __future__ import annotations

import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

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

        # Agent B catch: S=4 at 128 cols exceeds 16 MB (19.17 MB INT8)
        s4_128 = spec.estimate_convnext_strip_arena_bytes(num_staves=4, strip_cols=128)
        self.assertGreater(s4_128["total_scratch_bytes"], spec.ARENA_CONVNEXT_INT8_CAP_BYTES)
        self.assertLessEqual(spec.recommend_strip_cols(4), 96)

        # FP32 pw1 breaches 16 MB even at S=2
        s2_fp32 = spec.estimate_convnext_strip_arena_bytes(
            num_staves=2, strip_cols=128, pw1_dtype_bytes=4
        )
        self.assertGreater(s2_fp32["total_scratch_bytes"], spec.ARENA_CONVNEXT_INT8_CAP_BYTES)

    def test_compute_macs_order_of_magnitude(self) -> None:
        s2 = spec.estimate_system_macs_m1_m3(num_staves=2, width_px=2048)
        s4 = spec.estimate_system_macs_m1_m3(num_staves=4, width_px=2048)
        # Expect ~535 GMACs for S=2 and >1 TMAC for S=4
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
        # Legacy 6,720 fails 32.., 64., 64.., and 128
        for base, dots in (("32", 2), ("64", 1), ("64", 2), ("128", 0)):
            with self.assertRaises(ValueError):
                spec.duration_to_ticks(base, dots, ticks_per_whole=spec.LEGACY_TICKS_PER_WHOLE)
        # 26,880 is exact for all of them + 3:2, 5:4, 6:4, 7:4 tuplets
        self.assertEqual(spec.duration_to_ticks("32", 2), 1_470)
        self.assertEqual(spec.duration_to_ticks("64", 1), 630)
        self.assertEqual(spec.duration_to_ticks("64", 2), 735)
        self.assertEqual(spec.duration_to_ticks("128", 0), 210)
        self.assertEqual(spec.duration_to_ticks("4", 0, (3, 2)), 4_480)
        self.assertEqual(spec.duration_to_ticks("4", 0, (5, 4)), 5_376)
        self.assertEqual(spec.duration_to_ticks("4", 0, (6, 4)), 4_480)
        self.assertEqual(spec.duration_to_ticks("4", 0, (7, 4)), 3_840)
        self.assertEqual(spec.duration_to_ticks("0", 0), 53_760)  # breve = '0'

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

    def test_anacrusis_exempt_measure_zero(self) -> None:
        slots = [
            wfst.MeasureColumn(0, (wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="G", octave=4, log_prob=-0.05),)),
        ]
        res = wfst.decode_measure(slots, measure_index=0, meter=(4, 4))
        self.assertTrue(res.anacrusis_used)
        self.assertTrue(res.meter_closed)
        self.assertFalse(res.cadenza_fallback)

    def test_tau_margin_anti_reward_hacking(self) -> None:
        # Unconstrained picks 8th+4+4 (wrong meter, score=-0.2); exact 4+4+4 costs -3.5 (margin 3.3 > 2.4)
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

    def test_in_measure_accidental_propagation_and_cancel(self) -> None:
        events = [
            wfst.CandidateEvent(0, 0, 0, "4", pitch_letter="F", octave=4, accidental="#"),
            wfst.CandidateEvent(0, 0, 10, "4", pitch_letter="F", octave=4, accidental=""),
            wfst.CandidateEvent(0, 0, 20, "4", pitch_letter="F", octave=4, accidental="n"),
            wfst.CandidateEvent(0, 0, 30, "4", pitch_letter="F", octave=4, accidental=""),
        ]
        self.assertEqual(
            wfst.resolve_measure_accidentals(events),
            ["#", "#", "", ""],
        )

    def test_zoom_inner_core_splice_drops_boundary_duplicates(self) -> None:
        base = [
            {"col": 10, "voice_index": 0, "tag": "keep_left"},
            {"col": 45, "voice_index": 0, "tag": "replace_me"},
            {"col": 63, "voice_index": 0, "tag": "keep_right"},
        ]
        zoom_patch = [
            {"col": 35, "voice_index": 0, "tag": "drop_left_halo"},   # < 50 - 12 = 38
            {"col": 48, "voice_index": 0, "tag": "accept_inner_1"},   # in [38, 62]
            {"col": 52, "voice_index": 0, "tag": "accept_inner_2"},   # in [38, 62]
            {"col": 64, "voice_index": 0, "tag": "drop_right_halo"},  # > 50 + 12 = 62
        ]
        merged = wfst.apply_zoom_refinement(base, [(50, zoom_patch)])
        tags = [ev["tag"] for ev in merged]
        self.assertEqual(tags, ["keep_left", "accept_inner_1", "accept_inner_2", "keep_right"])

    def test_find_zoom_windows(self) -> None:
        ents = [0.2] * 20 + [1.9, 2.0, 1.8] + [0.3] * 20
        centers = wfst.find_zoom_windows(ents, threshold=1.65)
        self.assertEqual(centers, [21])


if __name__ == "__main__":
    unittest.main(verbosity=2)
