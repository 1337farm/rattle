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



    def test_unified_clef_c_and_48_class_phase4_taxonomy(self) -> None:
        self.assertEqual(tm.TIER2A_CLASSES[2], "clef_c")
        self.assertEqual(tm.TIER2A_CLASSES[3], "BAD_CROP_BEAM_SLUR")
        self.assertEqual(len(tm.TIER2A_CLASSES_48), 48)
        self.assertIn("augmentation_dot", tm.TIER2A_CLASSES_48)
        self.assertIn("nh_breve", tm.TIER2A_CLASSES_48)
        self.assertIn("time_cut", tm.TIER2A_CLASSES_48)

        # Verify all 5 movable C-clef positions (Soprano L1 -> Baritone L5)
        staff_lines = [100.0, 108.0, 116.0, 124.0, 132.0]  # top=L5, bottom=L1, sp=8.0
        for expected_name, expected_line, y_notch in [
            ("soprano", 1, 132.0),
            ("mezzo", 2, 124.0),
            ("alto", 3, 116.0),
            ("tenor", 4, 108.0),
            ("baritone", 5, 100.0),
        ]:
            name, line_idx, res_sp, ambig = tm.resolve_c_clef_line(y_notch, staff_lines)
            self.assertEqual((name, line_idx, ambig), (expected_name, expected_line, False))
            self.assertAlmostEqual(res_sp, 0.0, places=4)

        # Half-space offset (>0.35 sp) must flag ambiguity for Descend-2 re-query
        _, _, _, ambig_mid = tm.resolve_c_clef_line(112.0, staff_lines)
        self.assertTrue(ambig_mid)

    def test_hierarchical_svg_tree_smoke(self) -> None:
        import generate_hierarchical_omr_tree as ght
        with tempfile.TemporaryDirectory() as td:
            summary = ght.generate_stress_dataset(td, num_pages_per_bucket=1, seed=7, emit_npz=True)
            self.assertEqual(summary["pages_generated"], 6)
            self.assertGreater(summary["total_l2_leaves"], 25)
            self.assertGreaterEqual(summary["total_l1_text_tiles"], 4)
            self.assertGreater(summary["avg_blank_pruned_ratio"], 0.5)
            self.assertEqual(summary["npz_l0_pages"], 6)
            self.assertGreater(summary["npz_l2_crops"], 30)
            import numpy as np
            d = np.load(summary["npz_path"])
            self.assertEqual(d["X"].shape[1:], (64, 48, 2))
            self.assertEqual(d["L0"].shape, (6, 352, 256))
            # Verify ink channel (ch0) and staff-line channel (ch1) both carry non-zero signal
            self.assertGreater(int(d["X"][:, :, :, 0].max()), 100)
            self.assertGreater(int(d["X"][:, :, :, 1].max()), 200)


if __name__ == "__main__":
    unittest.main(verbosity=2)
