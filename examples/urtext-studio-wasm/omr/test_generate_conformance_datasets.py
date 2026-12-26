#!/usr/bin/env python3
"""Unit & end-to-end verification tests for generate_conformance_datasets.py."""

from __future__ import annotations

import json
import tempfile
import unittest
import zipfile
from pathlib import Path

import numpy as np

import generate_conformance_datasets as gcd


class TestGenerateConformanceDatasets(unittest.TestCase):
    def test_plan_covers_100_percent_of_all_825_items_and_25_categories(self):
        plan_all = gcd.generate_conformance_datasets(
            gcd.DEFAULT_CONFORMANCE_JSON,
            Path("/tmp/unused"),
            only_missing=False,
            plan_only=True,
        )
        self.assertEqual(plan_all["total_targeted_items"], 825)
        self.assertEqual(len(plan_all["by_category"]), 25)
        self.assertEqual(plan_all["license"], "URTEXT-GENERATED-CC0")
        self.assertEqual(
            set(plan_all["by_generator"].keys()),
            {
                "verovio_mei",
                "degradation_augmenter",
                "collision_synthesizer",
                "world_chart_svg",
                "pdf_engineering_gen",
                "playback_fixture_gen",
                "ml_eval_fixture_gen",
                "interop_ops_fixture_gen",
            },
        )

    def test_anacrusis_measure_zero_convention_in_mei(self):
        import random

        mei, params = gcd.build_mei_document(
            "time-signatures",
            {"id": "MTR-044", "name": "Anacrusis pickup measure 0 and full measure 1"},
            random.Random(7),
        )
        self.assertTrue(params["anacrusis"])
        self.assertIn('<measure n="0" metcon="false">', mei)
        self.assertIn('<measure n="1"', mei)

    def test_end_to_end_generation_across_all_8_generators_and_npz(self):
        # Pick 1 representative missing item from each of the 8 generator classes
        sample_items = [
            "KEY-018",   # verovio_mei (transposing Bb Clarinet)
            "IMG-013",   # degradation_augmenter (reverse bleed-through)
            "QA-001",    # collision_synthesizer (touching stem+accidental)
            "WLD-002",   # world_chart_svg (Chinese Gongche)
            "PAG-010",   # pdf_engineering_gen (catalog/opus PDF)
            "PLY-001",   # playback_fixture_gen (swing ratio)
            "EVAL-001",  # ml_eval_fixture_gen (FID/KID domain gap)
            "OPS-001",   # interop_ops_fixture_gen (.mxl ZIP container)
        ]
        with tempfile.TemporaryDirectory(prefix="omr_conf_test_") as tmp:
            out_dir = Path(tmp)
            manifest = gcd.generate_conformance_datasets(
                gcd.DEFAULT_CONFORMANCE_JSON,
                out_dir,
                only_missing=True,
                item_ids=sample_items,
                samples_per_item=1,
                seed=123,
                emit_npz=True,
            )
            self.assertEqual(manifest["total_targeted_items"], 8)
            self.assertEqual(manifest["total_generated_samples"], 8)
            self.assertEqual(len(manifest["by_generator"]), 8)

            # Verify every file exists on disk and license is strictly URTEXT-GENERATED-CC0
            for rec in manifest["records"]:
                self.assertEqual(rec["license"], "URTEXT-GENERATED-CC0")
                for fn in rec["files"]:
                    fp = out_dir / rec["rel_dir"] / fn
                    self.assertTrue(fp.exists(), f"Missing generated file: {fp}")
                    self.assertGreater(fp.stat().st_size, 0, f"Empty generated file: {fp}")

            # Verify .mxl ZIP container integrity
            mxl_file = out_dir / "interop-accessibility-deployment" / "OPS-001" / "OPS-001_s0.mxl"
            with zipfile.ZipFile(mxl_file, "r") as zf:
                names = set(zf.namelist())
                self.assertIn("META-INF/container.xml", names)
                self.assertIn("score.musicxml", names)

            # Verify .npz bundle integrity
            npz_path = out_dir / "conformance_visual_crops.npz"
            self.assertTrue(npz_path.exists())
            with np.load(npz_path) as z:
                self.assertEqual(z["images"].shape[1:], (64, 64))
                self.assertGreaterEqual(z["images"].shape[0], 3)


if __name__ == "__main__":
    unittest.main(verbosity=2)
