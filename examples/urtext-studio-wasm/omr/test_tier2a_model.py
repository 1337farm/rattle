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


    def test_stage0_all_5_movable_c_clefs_live_verovio(self) -> None:
        import verovio
        import omr_v2_preprocess as op
        from generate_hierarchical_omr_tree import C_CLEF_LINES, rasterize_verovio_svg

        tk = verovio.toolkit()
        for line_num, expected_name in C_CLEF_LINES:
            mei = f"""<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">
  <meiHead><fileDesc><titleStmt><title>C-Clef L{line_num}</title></titleStmt></fileDesc></meiHead>
  <music><body><mdiv><score>
    <scoreDef meter.count="4" meter.unit="4" key.sig="0">
      <staffGrp><staffDef n="1" lines="5" clef.shape="C" clef.line="{line_num}"/></staffGrp>
    </scoreDef>
    <section><measure n="1"><staff n="1"><layer n="1">
      <note pname="c" oct="4" dur="4"/><note pname="d" oct="4" dur="4"/>
      <note pname="e" oct="4" dur="4"/><note pname="f" oct="4" dur="4"/>
    </layer></staff></measure></section>
  </score></mdiv></body></music>
</mei>"""
            tk.setOptions({"svgBoundingBoxes": False, "svgViewBox": True, "font": "Bravura", "scale": 50, "pageWidth": 1400, "pageHeight": 1000})
            tk.loadData(mei)
            gray = rasterize_verovio_svg(tk.renderToSVG(1), page_w_px=1200, page_h_px=900)
            _, bin_inv, _ = op.preprocess(gray, mode="clean")
            staves, line_h = op.detect_staves(bin_inv, mode="clean")
            no_staff = op.remove_staves(bin_inv, staves, line_h, mode="clean")
            self.assertEqual(op.detect_clef_auto(no_staff, staves[0]), expected_name)

    def test_stage0_pass2_rejects_16th_double_beam_cavities(self) -> None:
        import verovio
        import omr_v2_preprocess as op
        from generate_hierarchical_omr_tree import rasterize_verovio_svg

        mei = """<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">
  <meiHead><fileDesc><titleStmt><title>16th Beam Stress</title></titleStmt></fileDesc></meiHead>
  <music><body><mdiv><score>
    <scoreDef meter.count="4" meter.unit="4" key.sig="0">
      <staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"/></staffGrp>
    </scoreDef>
    <section><measure n="1"><staff n="1"><layer n="1">
      <beam><note pname="c" oct="5" dur="16"/><note pname="d" oct="5" dur="16"/><note pname="e" oct="5" dur="16"/><note pname="f" oct="5" dur="16"/></beam>
      <beam><note pname="g" oct="5" dur="16"/><note pname="f" oct="5" dur="16"/><note pname="e" oct="5" dur="16"/><note pname="d" oct="5" dur="16"/></beam>
      <note pname="c" oct="5" dur="2"/>
    </layer></staff></measure></section>
  </score></mdiv></body></music>
</mei>"""
        tk = verovio.toolkit()
        tk.setOptions({"svgBoundingBoxes": False, "svgViewBox": True, "font": "Bravura", "scale": 50, "pageWidth": 1400, "pageHeight": 1000})
        tk.loadData(mei)
        gray = rasterize_verovio_svg(tk.renderToSVG(1), page_w_px=1200, page_h_px=900)
        _, bin_inv, _ = op.preprocess(gray, mode="clean")
        staves, line_h = op.detect_staves(bin_inv, mode="clean")
        no_staff = op.remove_staves(bin_inv, staves, line_h, mode="clean")
        notes = op.detect_notes(no_staff, staves, clef="treble", mode="clean", key_sig="C", bin_inv=bin_inv)
        hollow = [n for n in notes if not n.filled]
        filled = [n for n in notes if n.filled]
        self.assertEqual(len(filled), 8)
        self.assertEqual(len(hollow), 1)
        self.assertEqual(hollow[0].pitch, "C5")

    def test_wave3_organic_mxl_paper_bank_and_urtext_mixing(self) -> None:
        import json
        import zipfile
        import numpy as np
        import generate_hierarchical_omr_tree as ght

        with tempfile.TemporaryDirectory() as td:
            org_dir = os.path.join(td, "organic")
            os.makedirs(org_dir, exist_ok=True)
            mei_xml, _ = ght.build_procedural_stress_mei("clefs_keys_accidentals", 99)
            mxl_path = os.path.join(org_dir, "sample_cc0.mxl")
            with zipfile.ZipFile(mxl_path, "w") as zf:
                zf.writestr("score.mei", mei_xml)

            urtext_npz = os.path.join(td, "urtext_sample.npz")
            np.savez_compressed(
                urtext_npz,
                X=np.full((4, 64, 48, 2), 180, dtype=np.uint8),
                y=np.array([0, 1, 2, 3], dtype=np.int64),
            )

            out_dir = os.path.join(td, "out")
            fixtures_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures")
            summary = ght.generate_stress_dataset(
                out_dir,
                num_pages_per_bucket=1,
                seed=11,
                emit_npz=True,
                organic_dir=org_dir,
                imslp_textures_dir=fixtures_dir,
                urtext_crops_npz=urtext_npz,
                val_fraction=0.2,
            )
            self.assertEqual(summary["organic_pages_ingested"], 1)
            self.assertGreater(summary["paper_bank_patches"], 0)
            self.assertEqual(summary["urtext_crops_mixed"], 4)
            self.assertTrue(os.path.isfile(summary["audit_path"]))
            with open(summary["audit_path"], "r", encoding="utf-8") as af:
                audit = json.load(af)
            self.assertEqual(audit["license_hygiene"], "PD+CC0+SIL_OFL_1.1+URTEXT_ZERO_STAGE0")
            d = np.load(summary["npz_path"])
            self.assertEqual(len(d["train_idx"]) + len(d["val_idx"]), len(d["X"]))
            self.assertEqual(len(set(d["train_idx"].tolist()) & set(d["val_idx"].tolist())), 0)
            self.assertEqual(int(np.sum(d["origin"] == 2)), 4)


if __name__ == "__main__":
    unittest.main(verbosity=2)
