#!/usr/bin/env python3
"""Unit tests for Wave 22B Tier-2a INT8 model & safetensors exporter."""

from __future__ import annotations

import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import tier2a_model as tm  # noqa: E402
import train_tier2a as tt  # noqa: E402


class TestTier2aModel(unittest.TestCase):
    def test_taxonomy_and_split_discipline(self) -> None:
        self.assertEqual(len(tm.TIER2A_CLASSES), 32)
        self.assertIn("acc_##", tm.TIER2A_CLASSES)
        self.assertNotIn("acc_x", tm.TIER2A_CLASSES)
        self.assertIn("NONE_DUST_STAFF", tm.TIER2A_CLASSES)
        self.assertIn("TEXT_LYRIC", tm.TIER2A_CLASSES)

        groups = [(f"Composer{i}", "EditionA") for i in range(20)]
        splits = tt.split_by_composer_edition(groups)
        self.assertEqual(set(splits.values()), {"train", "val", "test"})

    def test_smoke_train_and_16b_aligned_safetensors_export(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            out_path = os.path.join(td, "tier2a_smoke.safetensors")
            res = tt.run_smoke_train_and_export(out_path, n_samples=32, seed=7)
            self.assertLess(res["loss_end"], res["loss_start"])
            v = res["verify"]
            self.assertGreaterEqual(v["total_bytes"], 1_000_000)
            self.assertLessEqual(v["total_bytes"], 5_000_000)
            self.assertEqual(v["data_base"] % 16, 0)
            self.assertGreater(v["i8_tensors"], 20)


if __name__ == "__main__":
    unittest.main(verbosity=2)
