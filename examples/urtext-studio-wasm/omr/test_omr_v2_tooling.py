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
                num_leaf_classes=64,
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


    def test_generated_only_multihead_supervision_and_trainer(self) -> None:
        from generate_hierarchical_omr_tree import encode_score_text_tokens, generate_stress_dataset
        from omr64m_spec import SCORE_TEXT_VOCAB_192
        from omr_tree_v2_model import verify_tree_v2_safetensors_alignment
        from train_omr_v2_tree import train_and_export_omr_v2

        # 1. Verify SCORE_TEXT_VOCAB_192 CTC token encoder (never emits blank=0 in targets)
        t_al, n_al = encode_score_text_tokens("Allegro")
        self.assertEqual(n_al, 1)
        self.assertEqual(SCORE_TEXT_VOCAB_192[int(t_al[0])], "<allegro>")
        t_cut, n_cut = encode_score_text_tokens("<cut>")
        self.assertEqual(n_cut, 1)
        self.assertEqual(SCORE_TEXT_VOCAB_192[int(t_cut[0])], "<cut>")
        t_phr, n_phr = encode_score_text_tokens("dolce mf")
        self.assertGreaterEqual(n_phr, 2)
        self.assertTrue(all(1 <= int(t_phr[i]) < 192 for i in range(n_phr)))

        # 2. Generate 1 page/bucket generated-only NPZ with L0_mask + L1_tiles + L1_ctc + leaf_page_idx
        with tempfile.TemporaryDirectory() as td:
            summary = generate_stress_dataset(td, num_pages_per_bucket=1, emit_npz=True, seed=77)
            npz_path = summary["npz_path"]
            z = np.load(npz_path)
            for key in ("X", "y", "L0", "L0_mask", "leaf_page_idx", "L1_tiles", "L1_route_y", "L1_ctc_targets", "L1_ctc_lengths", "L1_page_idx"):
                self.assertIn(key, z.files)
            self.assertEqual(z["L0_mask"].shape[1:], (44, 32))
            self.assertEqual(len(z["leaf_page_idx"]), len(z["X"]))
            self.assertGreater(len(z["L1_tiles"]), 0)
            self.assertGreater(int(np.sum(z["L1_ctc_lengths"] > 0)), 0)
            # Validate CTC target IDs are non-blank and within SCORE_TEXT_VOCAB_192
            for i in range(len(z["L1_ctc_lengths"])):
                ln = int(z["L1_ctc_lengths"][i])
                for j in range(ln):
                    tid = int(z["L1_ctc_targets"][i, j])
                    self.assertGreaterEqual(tid, 1)
                    self.assertLess(tid, 192)

            # 3. Train multi-head OMR v2 model and verify INT8 .safetensors alignment + arena budget
            out_st = os.path.join(td, "omr_v2_multihead_i8.safetensors")
            rep = train_and_export_omr_v2(npz_path, out_st, epochs=4, backend="numpy", seed=77)
            self.assertEqual(rep["training_corpus_policy"], "generated_only_zero_real_scores")
            self.assertGreater(rep["metrics"]["l0_mask_acc"], 0.5)
            self.assertGreater(rep["metrics"]["l1_route_acc"], 0.4)
            self.assertIn("cycle2_val_acc", rep["metrics"])
            self.assertTrue(rep["wasm_arena_budget"]["within_6mb_transient_budget"])
            align = verify_tree_v2_safetensors_alignment(out_st)
            self.assertEqual(align["data_base"] % 16, 0)


    def test_lilypond_procedural_generator_and_svg_extractor(self) -> None:
        from generate_hierarchical_omr_tree import (
            STRESS_BUCKETS,
            build_l0_grid_mask,
            extract_l1_supervised_tiles,
            extract_l2_leaf_crops,
        )
        from generate_lilypond_omr_tree import (
            LILYPOND_C_CLEF_NAMES,
            build_procedural_lilypond_source,
            extract_lilypond_svg_boxes,
        )

        # 1. All 6 stress buckets + all 5 C-clef lines generate valid Scheme-tagged LilyPond source
        clefs_seen = set()
        for b in STRESS_BUCKETS:
            for s in range(5):
                ly_src, meta = build_procedural_lilypond_source(b, 100 + s)
                self.assertIn("output-attributes", ly_src)
                self.assertIn("urtext-notehead-attrs", ly_src)
                if b == "clefs_keys_accidentals":
                    clefs_seen.add((meta["c_clef_line"], meta["c_clef_name"]))
        self.assertEqual(clefs_seen, set(LILYPOND_C_CLEF_NAMES))

        # 2. Verify exact SVG bbox + 5-line staff + L0/L1/L2 extraction on LilyPond-structured SVG
        sample_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 140">
          <g transform="translate(10, 40)" data-urtext-cls="staff">
            <line x1="0" y1="0" x2="80" y2="0"/>
            <line x1="0" y1="2" x2="80" y2="2"/>
            <line x1="0" y1="4" x2="80" y2="4"/>
            <line x1="0" y1="6" x2="80" y2="6"/>
            <line x1="0" y1="8" x2="80" y2="8"/>
          </g>
          <g transform="translate(15, 44)" data-urtext-cls="clef_c">
            <path d="M0 0 L2 0 L2 4 L0 4 Z"/>
          </g>
          <g transform="translate(30, 44)" data-urtext-cls="nh_half">
            <path d="M0 0 L2 0 L2 2 L0 2 Z"/>
          </g>
          <g transform="translate(45, 42)" data-urtext-cls="acc_##">
            <path d="M0 0 L2 0 L2 2 L0 2 Z"/>
          </g>
          <g transform="translate(30, 56)" data-urtext-cls="TEXT_LYRIC" data-urtext-text="Allegro">
            <text>Allegro</text>
          </g>
        </svg>"""
        page_size, boxes, staff_lines = extract_lilypond_svg_boxes(sample_svg)
        self.assertEqual(page_size, (100.0, 140.0))
        self.assertEqual(len(staff_lines), 1)
        self.assertEqual(staff_lines[0], [40.0, 42.0, 44.0, 46.0, 48.0])
        ucls_found = {b.meta["urtext_cls"] for b in boxes if b.meta and "urtext_cls" in b.meta}
        self.assertEqual(ucls_found, {"clef_c", "nh_half", "acc_##", "TEXT_LYRIC"})

        # Verify seamless L0 + L1 CTC + L2 leaf extraction
        import random
        gray = np.full((700, 500), 255, dtype=np.uint8)
        gray[200:245, 50:450] = 20
        l0_mask = build_l0_grid_mask(page_size, boxes)
        self.assertEqual(l0_mask.shape, (44, 32))
        self.assertTrue(np.any(l0_mask == 0))
        self.assertTrue(np.any(l0_mask == 1))
        l1_t, l1_r, l1_ct, l1_cl = extract_l1_supervised_tiles(gray, page_size, boxes, random.Random(1))
        self.assertGreaterEqual(int(np.sum(l1_r == 1)), 1)
        self.assertGreaterEqual(int(np.sum(l1_cl > 0)), 1)
        X, y = extract_l2_leaf_crops(gray, page_size, boxes, staff_lines, random.Random(1))
        self.assertGreaterEqual(len(X), 3)


    def test_smufl_ofl_font_catalog_and_license_guard(self):
        from fetch_smufl_ofl_fonts import (
            SMUFL_OFL_FONT_CATALOG,
            SmuflFontSpec,
            fetch_smufl_ofl_fonts,
            validate_font_license,
        )

        self.assertGreaterEqual(len(SMUFL_OFL_FONT_CATALOG), 8)
        dry = fetch_smufl_ofl_fonts("/tmp/unused_smufl_dry", dry_run=True)
        self.assertTrue(dry["dry_run"])
        names = {f["name"] for f in dry["fonts"]}
        for expected in ("Leland", "Gootville", "Petaluma", "MuseJazz", "FinaleMaestro", "FinaleBroadway", "Sebastian", "GoldenAge"):
            self.assertIn(expected, names)
        for f in dry["fonts"]:
            self.assertEqual(f["license"], "SIL-OFL-1.1")

        bad_spec = SmuflFontSpec(
            name="BadFont", style="test", license="CC-BY-SA-4.0",
            font_filename="Bad.otf", font_url="https://example.com/Bad.otf",
            metadata_filename="Bad.json", metadata_url="https://example.com/Bad.json",
            license_url="https://example.com/LIC",
        )
        with self.assertRaises(ValueError):
            validate_font_license(bad_spec)

    def test_abc_procedural_source_and_svg_box_extraction(self):
        from generate_abc_omr_tree import build_procedural_abc_source, extract_abc_svg_boxes
        from generate_hierarchical_omr_tree import STRESS_BUCKETS

        seen_lines = set()
        for b in STRESS_BUCKETS:
            for s in range(1, 12):
                abc, meta = build_procedural_abc_source(b, s)
                self.assertIn("X:1", abc)
                self.assertIn("K:", abc)
                seen_lines.add(meta["c_clef_line"])
        self.assertEqual(seen_lines, {1, 2, 3, 4, 5})

        synth_svg = """<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 800 1000">
          <path d="M 40 100 h 700 M 40 108 h 700 M 40 116 h 700 M 40 124 h 700 M 40 132 h 700"/>
          <g transform="translate(0,0)">
            <use xlink:href="#cclef" x="65" y="116"/>
            <use xlink:href="#sh0" x="105" y="108"/>
            <use xlink:href="#hd" x="140" y="116"/>
            <use xlink:href="#r4" x="190" y="116"/>
            <text x="140" y="158">mf</text>
          </g>
        </svg>"""
        page_size, boxes, staff_lines = extract_abc_svg_boxes(synth_svg)
        self.assertEqual(page_size, (800.0, 1000.0))
        self.assertEqual(len(staff_lines), 1)
        classes = {b.cls for b in boxes}
        self.assertTrue({"clef", "accid", "note", "rest", "dynam", "staff"}.issubset(classes))

    def test_vexflow_and_musescore_svg_box_extraction(self):
        from generate_vexflow_omr_tree import extract_vexflow_svg_boxes
        from generate_musescore_omr_tree import build_procedural_musicxml_source, extract_musescore_svg_boxes
        from generate_hierarchical_omr_tree import STRESS_BUCKETS

        vf_svg = """<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1400">
          <path d="M 40 100 L 940 100"/><path d="M 40 110 L 940 110"/><path d="M 40 120 L 940 120"/>
          <path d="M 40 130 L 940 130"/><path d="M 40 140 L 940 140"/>
          <g class="vf-clef"><path d="M 60 95 L 80 145"/></g>
          <g class="vf-stavenote"><path d="M 130 115 L 145 125"/></g>
          <g class="vf-accidental"><path d="M 115 112 L 125 128"/></g>
        </svg>"""
        ps, bxs, sls = extract_vexflow_svg_boxes(vf_svg)
        self.assertEqual(ps, (1000.0, 1400.0))
        self.assertEqual(len(sls), 1)
        self.assertTrue({"clef", "note", "accid", "staff"}.issubset({b.cls for b in bxs}))

        for b in STRESS_BUCKETS:
            xml, meta = build_procedural_musicxml_source(b, 42)
            self.assertIn("<score-partwise", xml)
            self.assertIn(meta["c_clef_line"], (1, 2, 3, 4, 5))

        ms_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1400">
          <polyline class="StaffLines" points="50,100 950,100"/>
          <polyline class="StaffLines" points="50,110 950,110"/>
          <polyline class="StaffLines" points="50,120 950,120"/>
          <polyline class="StaffLines" points="50,130 950,130"/>
          <polyline class="StaffLines" points="50,140 950,140"/>
          <path class="Clef" d="M 60 95 L 82 145"/>
          <path class="Note" d="M 140 115 L 154 125"/>
          <path class="Accidental" d="M 122 110 L 134 130"/>
        </svg>"""
        ps2, bxs2, sls2 = extract_musescore_svg_boxes(ms_svg)
        self.assertEqual(ps2, (1000.0, 1400.0))
        self.assertEqual(len(sls2), 1)
        self.assertTrue({"clef", "note", "accid", "staff"}.issubset({b.cls for b in bxs2}))

    def test_handwritten_and_vintage_plate_degradations(self):
        import random
        import numpy as np
        from generate_hierarchical_omr_tree import composite_paper_and_degrade

        page = np.full((256, 256), 255, dtype=np.uint8)
        page[100:102, 20:236] = 15
        page[110:112, 20:236] = 15
        seen_tags = set()
        for s in range(60):
            img, tag = composite_paper_and_degrade(page, random.Random(s))
            self.assertEqual(img.shape, (256, 256))
            self.assertEqual(img.dtype, np.uint8)
            seen_tags.add(tag)
        self.assertIn("handwritten_ink", seen_tags)
        self.assertIn("vintage_plate", seen_tags)

    def test_auto_hardware_launcher_probe_and_smolfile(self):
        import subprocess
        omr_dir = os.path.dirname(os.path.abspath(__file__))
        smolfile = os.path.join(omr_dir, "Smolfile")
        launcher = os.path.join(omr_dir, "run_omr_v2_auto.sh")
        self.assertTrue(os.path.isfile(smolfile))
        self.assertTrue(os.path.isfile(launcher))
        proc = subprocess.run(["/bin/bash", launcher, "--probe"], capture_output=True, text=True, check=True)
        self.assertIn("Host OS / Arch", proc.stdout)
        self.assertIn("Optimal Accelerator", proc.stdout)
        self.assertIn("Data-Gen Strategy", proc.stdout)
        self.assertIn("Training Strategy", proc.stdout)

    def test_audit_regression_non_verovio_svg_rasterize_and_11_degradations(self):
        import random
        import numpy as np
        from generate_hierarchical_omr_tree import composite_paper_and_degrade, rasterize_verovio_svg

        # Non-Verovio SVG (e.g. LilyPond/ABC/VexFlow) must preserve its real viewBox (not overwrite with 14000x18000)
        non_verovio_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 500">
          <rect x="40" y="100" width="320" height="30" fill="#000000"/>
          <rect x="40" y="250" width="320" height="30" fill="#000000"/>
        </svg>"""
        img = rasterize_verovio_svg(non_verovio_svg, page_w_px=200, page_h_px=250)
        self.assertEqual(img.shape, (250, 200))
        dark_ratio = float(np.mean(img < 80))
        # Two 320x30 bars inside 400x500 = 9.6% ink area; if viewBox were overwritten to 14000x18000 it would be < 0.05%!
        self.assertGreater(dark_ratio, 0.05, f"Non-Verovio SVG viewBox was corrupted! dark_ratio={dark_ratio:.4f}")

        # Verify all 11 optical/scan/handwritten/camera degradation modes trigger cleanly
        seen_tags = set()
        for s in range(180):
            out, tag = composite_paper_and_degrade(img, random.Random(s))
            self.assertEqual(out.shape, img.shape)
            self.assertEqual(out.dtype, np.uint8)
            seen_tags.add(tag)
        expected_11 = {
            "clean", "blurry", "ink_spread_fade", "lighting_bleed", "low_res_jpeg",
            "handwritten_ink", "vintage_plate", "reverse_bleed_through",
            "uneven_lamp_vignette", "photocopy_high_contrast", "compound_aged_phone",
        }
        self.assertEqual(expected_11, seen_tags)

    def test_audit_regression_smolfile_and_launcher_integrity(self):
        omr_dir = os.path.dirname(os.path.abspath(__file__))
        with open(os.path.join(omr_dir, "Smolfile"), "r", encoding="utf-8") as f:
            sf = f.read()
        self.assertIn("net = true", sf)
        self.assertNotIn("network =", sf)
        self.assertNotIn("\nname =", sf)
        with open(os.path.join(omr_dir, "run_omr_v2_auto.sh"), "r", encoding="utf-8") as f:
            sh = f.read()
        self.assertIn("--mem ", sh)
        self.assertNotIn("--memory ", sh)
        self.assertIn("weasyprint", sh)
        self.assertIn("opencv-python-headless", sh)

    def test_wave14_consensus_anti_poisoning_and_trainer_parity(self):
        from generate_lilypond_omr_tree import build_procedural_lilypond_source
        from generate_abc_omr_tree import extract_abc_svg_boxes
        from generate_vexflow_omr_tree import extract_vexflow_svg_boxes
        from generate_hierarchical_omr_tree import SvgBox, extract_l2_leaf_crops
        from tier2a_model import TIER2A_CLASSES_64
        import numpy as np, random

        # 1. LilyPond uses Scheme urtext-timesig-attrs callback (never hardcoded time_C)
        ly, _ = build_procedural_lilypond_source("extreme_meter_changes", 42)
        self.assertIn("urtext-timesig-attrs", ly)
        self.assertIn("markup->string", ly)

        # 2. ABC filters out title header leakage
        abc_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 1000">
          <text x="100" y="40">Urtext Procedural rhythm_dots_tuplets</text>
          <text x="100" y="200">mf</text>
        </svg>"""
        _, bxs, _ = extract_abc_svg_boxes(abc_svg)
        texts = [b.text for b in bxs if b.text]
        self.assertNotIn("Urtext Procedural rhythm_dots_tuplets", texts)
        self.assertIn("mf", texts)

        # 3. VexFlow preserves exact data-urtext-cls tags (bass/C clef, whole/half note, rest_8)
        vf_svg = """<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1400">
          <g class="vf-clef" data-urtext-cls="clef_bass"><path d="M 60 95 L 80 145"/></g>
          <g class="vf-stavenote" data-urtext-cls="nh_whole"><path d="M 130 115 L 145 125"/></g>
          <g class="vf-stavenote" data-urtext-cls="rest_8"><path d="M 180 115 L 195 125"/></g>
        </svg>"""
        _, vbxs, _ = extract_vexflow_svg_boxes(vf_svg)
        urtext_tags = {b.meta.get("urtext_cls") for b in vbxs if b.meta}
        self.assertEqual(urtext_tags, {"clef_bass", "nh_whole", "rest_8"})

        # 4. Dynamics & ornaments map cleanly into dyn_* and OTHER_SYMBOL in extract_l2_leaf_crops
        blank_page = np.full((300, 300), 255, dtype=np.uint8)
        test_boxes = [
            SvgBox(cls="dynam", elem_id="t1", x=50, y=50, w=20, h=15, text="p"),
            SvgBox(cls="dynam", elem_id="t2", x=90, y=50, w=20, h=15, text="f"),
            SvgBox(cls="dynam", elem_id="t3", x=130, y=50, w=24, h=15, text="mf"),
            SvgBox(cls="dynam", elem_id="t4", x=170, y=50, w=28, h=15, text="sfz"),
            SvgBox(cls="fermata", elem_id="t5", x=210, y=50, w=20, h=15, smufl_code="E4C0"),
        ]
        _, ly_y = extract_l2_leaf_crops(blank_page, (300.0, 300.0), test_boxes, [[100, 108, 116, 124, 132]], random.Random(7))
        mapped_names = {TIER2A_CLASSES_64[int(c)] for c in ly_y.tolist()}
        self.assertTrue({"dyn_p", "dyn_f", "dyn_mp_mf", "dyn_sfz_fp", "OTHER_SYMBOL"}.issubset(mapped_names))

        # 5. train_omr_v2_tree uses CTC-16 & GELU parity & zero per-batch tgt_lens[k].item()
        omr_dir = os.path.dirname(os.path.abspath(__file__))
        with open(os.path.join(omr_dir, "train_omr_v2_tree.py"), "r", encoding="utf-8") as f:
            tsrc = f.read()
        self.assertIn("ctc_steps = 16", tsrc)
        self.assertIn("def _gelu_np", tsrc)
        self.assertNotIn("tgt_lens[k].item()", tsrc)


    def test_conformance_dynamics_and_hairpins_end_to_end(self) -> None:
        """Executable parity gate for ART-006 / ART-015: hairpins + dynamics across MEI, SVG, L0, L2."""
        from generate_hierarchical_omr_tree import (
            SvgBox,
            build_l0_grid_mask,
            build_procedural_stress_mei,
            extract_l2_leaf_crops,
            extract_svg_boxes,
        )
        import random
        from tier2a_model import TIER2A_CLASSES_64

        # 1. Confirm ART-006 in OMR_CONFORMANCE.json is tracked as training_gen=implemented
        omr_dir = os.path.dirname(os.path.abspath(__file__))
        with open(os.path.join(omr_dir, "OMR_CONFORMANCE.json"), "r", encoding="utf-8") as f:
            conf = json.load(f)
        art006 = None
        for cat in conf.get("categories", []):
            for item in cat.get("items", []):
                if item.get("id") == "ART-006":
                    art006 = item
                    break
        self.assertIsNotNone(art006, "ART-006 missing from OMR_CONFORMANCE.json")
        self.assertEqual(art006.get("training_gen"), "implemented")

        # 2. MEI generator emits both cres and dim hairpins (plus niente on seed % 4 == 0)
        mei, meta = build_procedural_stress_mei("ornaments_dynamics", 40)
        self.assertIn('<hairpin staff="1" tstamp="1" tstamp2="0m+2.8" form="cres" niente="true"/>', mei)
        self.assertIn('<hairpin staff="1" tstamp="3" tstamp2="0m+4.8" form="dim"/>', mei)
        self.assertIn("<dynam ", mei)
        self.assertTrue(meta.get("has_hairpins"))
        self.assertTrue(meta.get("has_niente_hairpin"))
        self.assertEqual(meta.get("hairpins"), ["cres", "dim"])

        # 3. SVG extractor captures hairpin bounding boxes
        svg = """<svg viewBox="0 0 400 200">
          <g class="definition-scale" viewBox="0 0 400 200">
            <g class="hairpin bounding-box" id="hp1"><rect x="40" y="120" width="90" height="16"/></g>
          </g>
        </svg>"""
        _, boxes, _ = extract_svg_boxes(svg)
        hp_boxes = [b for b in boxes if b.cls == "hairpin"]
        self.assertGreaterEqual(len(hp_boxes), 1, "extract_svg_boxes dropped hairpin bounding box")

        # 4. L0 mask marks hairpin cells non-blank (0 = staff_music, never 2 = blank_bg)
        mask = build_l0_grid_mask((400.0, 200.0), [SvgBox(cls="hairpin", elem_id="hp1", x=40, y=120, w=90, h=16)])
        self.assertTrue(bool(np.any(mask == 0)), "L0 mask failed to preserve hairpin region")

        # 5. L2 extractor retains hairpin crops under dedicated v2.2 64-class labels
        blank_page = np.full((300, 300), 255, dtype=np.uint8)
        _, ly_y = extract_l2_leaf_crops(
            blank_page,
            (300.0, 300.0),
            [
                SvgBox(cls="hairpin", elem_id="hp_cres", x=50, y=120, w=80, h=16),
                SvgBox(cls="hairpin", elem_id="hp_dim", x=50, y=140, w=80, h=16, text="dim"),
                SvgBox(cls="hairpin", elem_id="hp_niente", x=50, y=160, w=80, h=16, text="niente"),
            ],
            [[60, 68, 76, 84, 92]],
            random.Random(11),
        )
        mapped_hp = {TIER2A_CLASSES_64[int(c)] for c in ly_y.tolist()}
        self.assertTrue({"hairpin_cres", "hairpin_dim", "hairpin_niente"}.issubset(mapped_hp))


    def test_conformance_audit_guardian_passes_and_catches_cheats(self) -> None:
        """Verify audit_conformance_guardian passes all 20 live probes and flags rubber-stamps/drops."""
        import tempfile
        from audit_conformance_guardian import (
            audit_conformance_json,
            audit_dataset_npz,
            main as guardian_main,
            run_live_training_probes,
        )

        # 1. All live training generator probes pass
        probe_rep = run_live_training_probes()
        self.assertEqual(probe_rep["probes_passed"], probe_rep["probes_total"])
        self.assertEqual(probe_rep["failures"], [])

        # 2. Guardian flags rubber-stamped gap items when --strict-json is enabled
        fake_conf = {
            "schema_version": "4.1.0",
            "categories": [{
                "id": "demo",
                "items": [
                    {"id": "X-001", "status": "gap", "training_gen": "implemented"},
                    {"id": "X-002", "status": "implemented", "training_gen": "implemented"},
                ],
            }],
        }
        jrep = audit_conformance_json(fake_conf)
        self.assertEqual(jrep["rubber_stamped_gap_count"], 1)
        self.assertEqual(jrep["rubber_stamped_gap_sample"], ["X-001"])
        self.assertEqual(guardian_main(["--strict-json"]), 1)

        # 3. NPZ census gate catches silently dropped required classes
        with tempfile.TemporaryDirectory() as td:
            bad_npz = os.path.join(td, "bad.npz")
            np.savez(
                bad_npz,
                y_tr=np.zeros((10,), dtype=np.int64),
                L0=np.zeros((1, 44, 32), dtype=np.uint8),
                L0_mask=np.zeros((1, 44, 32), dtype=np.uint8),
                L1_tiles=np.zeros((1, 64, 64), dtype=np.uint8),
                L1_route_y=np.zeros((1,), dtype=np.int64),
                L1_ctc_targets=np.zeros((1, 16), dtype=np.uint16),
                L1_ctc_lengths=np.zeros((1,), dtype=np.int32),
            )
            npz_rep = audit_dataset_npz(bad_npz, min_per_class=1)
            self.assertFalse(npz_rep["ok"])
            self.assertTrue(any("dyn_p" in f for f in npz_rep["failures"]))

if __name__ == "__main__":
    unittest.main(verbosity=2)
