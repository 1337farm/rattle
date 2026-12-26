#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Comprehensive end-to-end test suite for Urtext Studio OMR v2 Wave 4 tooling:
  - fetch_openscore_cc0.py (license gate, ZIP extraction, SHA-256 manifest verification)
  - omr_tree_v2_model.py (L0/L1/L2 + Cycle-2 FiLM + Two-Zone Arena budget + INT8 safetensors)
  - train_omr_v2_tree.py (end-to-end multi-source training, OOF audit, PTQ SNR, safetensors export)
  - omr_v2_fullpage_runner.py (Stage-0 + Tree-Routed + 5-line C-clef + WFST -> Urtext DSL)
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
import zipfile

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import fetch_openscore_cc0 as foc
import generate_hierarchical_omr_tree as ght
import omr_tree_v2_model as m2
import omr_v2_fullpage_runner as runner
import train_omr_v2_tree as trainer


class TestOmrV2Tooling(unittest.TestCase):
    def test_cc0_license_hygiene_and_offline_zip_manifest(self) -> None:
        # Allowed training licenses pass
        for lic in ("CC0-1.0", "PD", "SIL-OFL-1.1", "CC-BY-4.0", "URTEXT"):
            foc.validate_training_license(lic)
        # Barred licenses must raise ValueError
        for barred in ("CC-BY-SA-4.0", "CC-BY-NC-4.0", "CC-BY-NC-SA-4.0", "GPL-3.0"):
            with self.assertRaises(ValueError):
                foc.validate_training_license(barred)

        with tempfile.TemporaryDirectory() as td:
            zpath = os.path.join(td, "mock_openscore.zip")
            mei_xml, _ = ght.build_procedural_stress_mei("rhythm_dots_tuplets", 101)
            with zipfile.ZipFile(zpath, "w") as zf:
                zf.writestr("Lieder-main/scores/s01.mei", mei_xml)
                zf.writestr("Lieder-main/META-INF/container.xml", "<container/>")
                zf.writestr("Lieder-main/README.md", "CC0")

            out_dir = os.path.join(td, "extracted")
            recs = foc.extract_scores_from_zip(
                zpath, out_dir, corpus_id="openscore_lieder", license_spdx="CC0-1.0"
            )
            self.assertEqual(len(recs), 1)
            foc.write_corpus_manifest(out_dir, recs, corpora=["openscore_lieder"])
            ver = foc.verify_corpus_manifest(out_dir)
            self.assertEqual(ver["verified_scores"], 1)
            self.assertEqual(ver["license_audit"], "PASS")

    def test_tree_v2_arena_layout_cycle2_film_and_safetensors(self) -> None:
        for num_cls in (32, 48):
            arena = m2.compute_tree_v2_arena_layout(num_leaf_classes=num_cls)
            self.assertTrue(arena.within_6mb_transient_budget)
            self.assertEqual(arena.canary_bytes, 64)
            self.assertEqual(arena.canary_sentinel, 0xDEADBEEF)
            self.assertEqual(arena.canary_offset % 16, 0)
            self.assertEqual(arena.transient_base % 16, 0)

            w = m2.init_tree_v2_weights(num_leaf_classes=num_cls, seed=7)
            l0_page = np.full((m2.L0_INPUT_H, m2.L0_INPUT_W), 255, dtype=np.uint8)
            l0_page[40:120, 30:220] = 30
            p_ctx, blank_ratio = m2.forward_l0_root(l0_page, w)
            self.assertEqual(p_ctx.shape, (m2.P_CTX_DIM,))
            self.assertGreater(blank_ratio, 0.5)

            tile = np.full((64, 64), 255, dtype=np.uint8)
            route, l1_ctx, ocr_logits = m2.forward_l1_tile_route(tile, w)
            self.assertIn(route, ("music", "text_lyric", "blank"))
            self.assertEqual(l1_ctx.shape, (m2.L1_CTX_DIM,))
            self.assertEqual(ocr_logits.shape, (192,))

            crops = np.random.default_rng(3).integers(0, 255, size=(20, 64, 48, 2), dtype=np.uint8)
            out = m2.forward_l2_cycle1_and_cycle2_film(crops, p_ctx, l1_ctx, w, tau_margin=0.99, max_requery_fraction=0.10)
            self.assertEqual(out["probs"].shape, (20, num_cls))
            self.assertLessEqual(len(out["requeried_indices"]), 2)

            with tempfile.TemporaryDirectory() as td:
                st_path = os.path.join(td, f"tree_v2_c{num_cls}.safetensors")
                info = m2.export_tree_v2_safetensors_i8(w, st_path, num_leaf_classes=num_cls)
                self.assertEqual(info["data_base"] % 16, 0)
                self.assertGreater(info["i8_tensors"], 0)

    def test_end_to_end_train_audit_and_export_numpy_backend(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            ds_dir = os.path.join(td, "ds")
            summary = ght.generate_stress_dataset(ds_dir, num_pages_per_bucket=1, seed=13, emit_npz=True)
            out_st = os.path.join(td, "omr_tree_v2_i8.safetensors")
            rep_path = os.path.join(td, "train_report.json")
            rep = trainer.train_and_export_omr_v2(
                summary["npz_path"],
                out_st,
                report_json=rep_path,
                num_leaf_classes=32,
                epochs=8,
                batch_size=32,
                backend="numpy",
                seed=13,
            )
            self.assertTrue(os.path.isfile(out_st))
            self.assertTrue(os.path.isfile(rep_path))
            self.assertEqual(rep["backend"], "numpy")
            self.assertLess(rep["metrics"]["train_final_loss"], rep["metrics"]["train_init_loss"])
            self.assertGreater(rep["ptq_quantization_snr"]["mean_snr_db"], 30.0)
            self.assertTrue(rep["wasm_arena_within_6mb"] if "wasm_arena_within_6mb" in rep else rep["wasm_arena_budget"]["within_6mb_transient_budget"])

    def test_fullpage_runner_live_verovio_tenor_clef_to_urtext(self) -> None:
        import verovio

        mei = """<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">
  <meiHead><fileDesc><titleStmt><title>Tenor Clef E2E</title></titleStmt></fileDesc></meiHead>
  <music><body><mdiv><score>
    <scoreDef meter.count="4" meter.unit="4" key.sig="0">
      <staffGrp><staffDef n="1" lines="5" clef.shape="C" clef.line="4"/></staffGrp>
    </scoreDef>
    <section><measure n="1"><staff n="1"><layer n="1">
      <note pname="c" oct="4" dur="4"/><note pname="d" oct="4" dur="4"/>
      <note pname="e" oct="4" dur="4"/><note pname="f" oct="4" dur="4"/>
    </layer></staff></measure></section>
  </score></mdiv></body></music>
</mei>"""
        tk = verovio.toolkit()
        tk.setOptions({"svgBoundingBoxes": False, "svgViewBox": True, "font": "Bravura", "scale": 50, "pageWidth": 1400, "pageHeight": 1000})
        tk.loadData(mei)
        gray = ght.rasterize_verovio_svg(tk.renderToSVG(1), page_w_px=1200, page_h_px=900)
        res = runner.run_omr_v2_on_gray(gray, mode="clean", meter=(4, 4), key_sig="C")
        self.assertEqual(res["staves_detected"], 1)
        self.assertEqual(res["staff_clefs"], ["tenor"])
        self.assertGreaterEqual(res["notes_detected"], 4)
        self.assertTrue(res["wasm_arena_within_6mb"])
        self.assertIn("clef tenor", res["urtext"])
        self.assertIn("m.1", res["urtext"])
        # Zero raw pixel coordinates leaked into Urtext DSL
        self.assertNotIn("px", res["urtext"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
