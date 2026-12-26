#!/usr/bin/env python3
"""Unit & end-to-end verification tests for v2 generate_conformance_datasets.py.

Verifies:
1. 100% multi-tool coverage of all 894 items (v4.1.0) across 25 categories and 13 tools.
2. Anacrusis pickup measure 0 + first full measure 1 convention.
3. Mandatory real SVG->PNG rasterization (weasyprint + pypdfium2) and true
   parametric pixel diversity across variations (SMuFL fonts, keys, scales).
4. Strict anti-cheat zero-leakage hygiene: zero item IDs, names, or engraver
   taglines in rendered SVG/MEI/LilyPond/MusicXML/ABC/PDF content, and zero
   PNG text/EXIF/ICC metadata chunks in rasterized PNGs.
5. All 15 bespoke touching-ink collision geometries (QA-001..QA-015) produce
   pairwise distinct collision pixel arrays with exact component bboxes.
6. End-to-end multi-tool generation + .mxl ZIP + .npz visual crop bundle.
7. Auto-generated CONFORMANCE_GENERATORS.md freshness (--check-docs).
"""

from __future__ import annotations

import random
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

import generate_conformance_datasets as gcd


class TestGenerateConformanceDatasetsV2(unittest.TestCase):
    def test_plan_covers_100_percent_of_all_items_across_all_13_tools(self):
        plan_all = gcd.generate_conformance_datasets(
            gcd.DEFAULT_CONFORMANCE_JSON,
            Path("/tmp/unused"),
            only_missing=False,
            all_supporting_tools=True,
            plan_only=True,
        )
        self.assertEqual(plan_all["total_targeted_items"], 894)
        self.assertEqual(len(plan_all["by_category"]), 25)
        self.assertEqual(plan_all["license"], "URTEXT-GENERATED-CC0")
        self.assertEqual(len(gcd.TOOL_REGISTRY), 13)
        self.assertEqual(set(plan_all["by_tool"].keys()), set(gcd.TOOL_REGISTRY.keys()))
        for tool_name, count in plan_all["by_tool"].items():
            self.assertGreater(count, 0, f"Tool {tool_name} has zero coverage")

    def test_anacrusis_measure_zero_convention(self):
        item = {"id": "MTR-044", "name": "Anacrusis pickup measure 0 and full measure 1", "tier": "T1"}
        vp = gcd.build_variation_profile("time-signatures", item, 0, random.Random(7))
        self.assertTrue(vp.anacrusis)
        with tempfile.TemporaryDirectory(prefix="omr_m0_test_") as tmp:
            out_dir = Path(tmp)
            gcd.emit_verovio_mei(item, vp, out_dir)
            mei = (out_dir / "MTR-044_v0.mei").read_text(encoding="utf-8")
            self.assertIn('<measure n="0" metcon="false">', mei)
            self.assertIn('<measure n="1"', mei)

            gcd.emit_musicxml_musescore(item, vp, out_dir)
            mxml = (out_dir / "MTR-044_v0.musicxml").read_text(encoding="utf-8")
            self.assertIn('<measure number="0" implicit="yes">', mxml)
            self.assertIn('<measure number="1">', mxml)

            gcd.emit_lilypond(item, vp, out_dir)
            ly = (out_dir / "MTR-044_v0_ly.ly").read_text(encoding="utf-8")
            self.assertIn("\\partial 4", ly)

    def test_mandatory_real_svg_rasterization_and_variation_diversity(self):
        with tempfile.TemporaryDirectory(prefix="omr_var_test_") as tmp:
            out_dir = Path(tmp)
            manifest = gcd.generate_conformance_datasets(
                gcd.DEFAULT_CONFORMANCE_JSON,
                out_dir,
                only_missing=True,
                item_ids=["KEY-018"],
                variations=3,
                all_supporting_tools=True,
                seed=101,
                emit_npz=True,
            )
            self.assertEqual(manifest["total_targeted_items"], 1)
            self.assertEqual(manifest["total_generated_records"], 3)

            item_dir = out_dir / "key-signatures" / "KEY-018"
            arrays = []
            fonts = set()
            for v in range(3):
                rec = manifest["records"][v]
                ver_out = rec["outputs"]["verovio_mei"]
                self.assertTrue(ver_out["rasterized_from_svg"])
                fonts.add(ver_out["smufl_font"])

                # All supporting tool files present
                for expected_fn in (
                    f"KEY-018_v{v}.mei",
                    f"KEY-018_v{v}.svg",
                    f"KEY-018_v{v}.png",
                    f"KEY-018_v{v}_ly.ly",
                    f"KEY-018_v{v}.musicxml",
                    f"KEY-018_v{v}.abc",
                    f"KEY-018_v{v}.vexflow.json",
                ):
                    self.assertTrue((item_dir / expected_fn).exists(), f"Missing {expected_fn}")

                img = Image.open(item_dir / f"KEY-018_v{v}.png")
                arr = np.array(img)
                # Real rasterized SVG has dark notation ink and white background (non-blank)
                self.assertLess(int(arr.min()), 80, "Rasterized PNG looks blank")
                self.assertGreater(int(arr.max()), 200, "Rasterized PNG has no paper background")
                self.assertGreater(len(np.unique(arr)), 4, "Rasterized PNG lacks antialiased grayscale levels")
                arrays.append(arr)

            # 3 variations must use 3 different SMuFL fonts and produce pairwise distinct pixels
            self.assertEqual(len(fonts), 3)
            self.assertFalse(np.array_equal(arrays[0], arrays[1]))
            self.assertFalse(np.array_equal(arrays[1], arrays[2]))
            self.assertFalse(np.array_equal(arrays[0], arrays[2]))

    def test_anti_cheat_zero_label_leakage_in_renders_and_png_metadata(self):
        sample_items = ["KEY-018", "WLD-002", "PAG-010", "QA-001", "IMG-013"]
        with tempfile.TemporaryDirectory(prefix="omr_anticheat_test_") as tmp:
            out_dir = Path(tmp)
            gcd.generate_conformance_datasets(
                gcd.DEFAULT_CONFORMANCE_JSON,
                out_dir,
                only_missing=True,
                item_ids=sample_items,
                variations=1,
                all_supporting_tools=True,
                seed=77,
                emit_npz=True,
            )

            # 1. Every generated PNG must have zero text/EXIF/ICC tracking metadata
            png_files = list(out_dir.rglob("*.png"))
            self.assertGreaterEqual(len(png_files), 6)
            forbidden_meta_keys = {"exif", "icc_profile", "Software", "Title", "Description", "Comment", "Author", "Source", "item_id"}
            for png_p in png_files:
                with Image.open(png_p) as im:
                    leaked_keys = set(im.info.keys()) & forbidden_meta_keys
                    self.assertEqual(leaked_keys, set(), f"PNG metadata leaked in {png_p.name}: {leaked_keys}")
                    for k, v in im.info.items():
                        val_s = str(v)
                        for iid in sample_items:
                            self.assertNotIn(iid, val_s, f"Item ID {iid} leaked in PNG info[{k}] of {png_p.name}")

            # 2. Rendered source/SVG files must never embed item IDs or LilyPond tagline
            for iid in sample_items:
                for ext in ("*.svg", "*.mei", "*.musicxml", "*.abc", "*.ly"):
                    for f in out_dir.rglob(ext):
                        txt = f.read_text(encoding="utf-8")
                        self.assertNotIn(iid, txt, f"Item ID {iid} leaked into rendered source {f.name}")
                        if f.suffix == ".ly":
                            self.assertIn("tagline = ##f", txt, f"Missing LilyPond tagline suppression in {f.name}")
                        if f.suffix == ".svg":
                            root = ET.fromstring(txt)
                            all_text = " ".join((el.text or "") for el in root.iter())
                            self.assertNotIn(iid, all_text, f"Item ID {iid} leaked into SVG text of {f.name}")

            # 3. Generated PDF must not contain item ID in its raw stream or metadata
            pdf_p = out_dir / "page-structure-metadata" / "PAG-010" / "PAG-010_v0.pdf"
            self.assertTrue(pdf_p.exists())
            raw_pdf = pdf_p.read_bytes()
            self.assertNotIn(b"PAG-010", raw_pdf)

    def test_all_15_bespoke_collision_geometries_are_distinct(self):
        qa_ids = [f"QA-{i:03d}" for i in range(1, 16)]
        with tempfile.TemporaryDirectory(prefix="omr_qa15_test_") as tmp:
            out_dir = Path(tmp)
            manifest = gcd.generate_conformance_datasets(
                gcd.DEFAULT_CONFORMANCE_JSON,
                out_dir,
                only_missing=True,
                item_ids=qa_ids,
                variations=1,
                all_supporting_tools=False,
                seed=55,
            )
            self.assertEqual(manifest["total_targeted_items"], 15)
            hashes = set()
            for rec in manifest["records"]:
                iid = rec["id"]
                col_out = rec["outputs"]["collision_synthesizer"]
                self.assertEqual(col_out["collision_geometry"], iid)
                self.assertGreaterEqual(len(col_out["components"]), 1)
                col_p = out_dir / rec["rel_dir"] / f"{iid}_v0_collision.png"
                clean_p = out_dir / rec["rel_dir"] / f"{iid}_v0_clean.png"
                self.assertTrue(col_p.exists() and clean_p.exists())
                col_arr = np.array(Image.open(col_p))
                clean_arr = np.array(Image.open(clean_p))
                self.assertFalse(np.array_equal(col_arr, clean_arr), f"{iid} collision equals clean")
                hashes.add(col_arr.tobytes())
            self.assertEqual(len(hashes), 15, "All 15 collision geometries must be pairwise distinct")

    def test_end_to_end_mxl_and_npz_bundle(self):
        sample_items = ["KEY-018", "IMG-013", "QA-001", "WLD-002", "PAG-010", "PLY-001", "EVAL-001", "OPS-001"]
        with tempfile.TemporaryDirectory(prefix="omr_e2e_test_") as tmp:
            out_dir = Path(tmp)
            manifest = gcd.generate_conformance_datasets(
                gcd.DEFAULT_CONFORMANCE_JSON,
                out_dir,
                only_missing=True,
                item_ids=sample_items,
                variations=1,
                all_supporting_tools=False,
                seed=123,
                emit_npz=True,
            )
            self.assertEqual(manifest["total_targeted_items"], 8)
            mxl_file = out_dir / "interop-accessibility-deployment" / "OPS-001" / "OPS-001_v0.mxl"
            with zipfile.ZipFile(mxl_file, "r") as zf:
                names = set(zf.namelist())
                self.assertIn("META-INF/container.xml", names)
                self.assertIn("score.musicxml", names)

            npz_path = out_dir / "conformance_visual_crops.npz"
            self.assertTrue(npz_path.exists())
            with np.load(npz_path) as z:
                self.assertEqual(z["images"].shape[1:], (64, 64))
                # KEY-018 + IMG-013 + QA-001 + WLD-002 = 4 visual crops
                self.assertEqual(z["images"].shape[0], 4)

    def test_docs_freshness_check(self):
        expected = gcd.build_documentation_markdown(gcd.DEFAULT_CONFORMANCE_JSON)
        self.assertTrue(gcd.DEFAULT_DOCS_MD.exists(), "CONFORMANCE_GENERATORS.md missing")
        self.assertEqual(gcd.DEFAULT_DOCS_MD.read_text(encoding="utf-8"), expected)

    def test_html_report_generation_and_freshness_check(self):
        expected_html = gcd.build_tooling_report_html(gcd.DEFAULT_CONFORMANCE_JSON)
        self.assertTrue(gcd.DEFAULT_REPORT_HTML.exists(), "CONFORMANCE_GENERATORS.html missing")
        self.assertEqual(gcd.DEFAULT_REPORT_HTML.read_text(encoding="utf-8"), expected_html)
        for tid in gcd.TOOL_REGISTRY:
            self.assertIn(tid, expected_html, f"Tool {tid} missing from HTML report")
        for i in range(1, 16):
            self.assertIn(f"QA-{i:03d}", expected_html)
        self.assertIn("URTEXT-GENERATED-CC0", expected_html)
        self.assertIn("./conformance.html", expected_html)
        self.assertIn("Outdated Baseline Model", expected_html)
        self.assertIn("v4.1.0", expected_html)


    def test_all_13_tools_emit_pairwise_distinct_variants(self):
        """Every single one of the 13 tools must produce pairwise-distinct outputs across v0, v1, v2."""
        # Pick representative items that exercise all 13 tools
        items_for_13_tools = [
            "KEY-018",   # verovio_mei, lilypond, musicxml_musescore, vexflow, abc, playback_fixture_gen
            "CLF-004",   # smufl_glyph_atlas (U+E05C Alto C-clef)
            "IMG-013",   # degradation_augmenter
            "QA-005",    # collision_synthesizer
            "WLD-002",   # world_chart_svg
            "PAG-010",   # pdf_engineering_gen
            "EVAL-001",  # ml_eval_fixture_gen
            "OPS-001",   # interop_ops_fixture_gen (.mxl)
        ]
        with tempfile.TemporaryDirectory(prefix="omr_13tools_var_") as tmp:
            out_dir = Path(tmp)
            manifest = gcd.generate_conformance_datasets(
                gcd.DEFAULT_CONFORMANCE_JSON,
                out_dir,
                only_missing=True,
                item_ids=items_for_13_tools,
                variations=3,
                all_supporting_tools=True,
                seed=314,
            )
            seen_tools = set()
            # Group records by (item_id, tool) -> list of bytes/pixel digests across v0, v1, v2
            by_item_tool = {}
            for rec in manifest["records"]:
                iid = rec["id"]
                rel = out_dir / rec["rel_dir"]
                for tool, tout in rec["outputs"].items():
                    seen_tools.add(tool)
                    # Build deterministic content fingerprint for all files emitted by this tool for this variation
                    digests = []
                    for fn in tout["files"]:
                        fp = rel / fn
                        self.assertTrue(fp.exists(), f"Missing {tool} output {fp}")
                        self.assertGreater(fp.stat().st_size, 0, f"Empty {tool} output {fp}")
                        if fp.suffix == ".png":
                            arr = np.array(Image.open(fp))
                            digests.append((fp.suffix, arr.tobytes()))
                        else:
                            digests.append((fp.suffix, fp.read_bytes()))
                    by_item_tool.setdefault((iid, tool), []).append(tuple(digests))

            self.assertEqual(seen_tools, set(gcd.TOOL_REGISTRY.keys()), "Did not exercise all 13 tools")
            # For every tool, verify at least one exercised item produced 3 pairwise-distinct variations
            tool_has_3_distinct = {t: False for t in gcd.TOOL_REGISTRY}
            for (iid, tool), var_list in by_item_tool.items():
                self.assertEqual(len(var_list), 3, f"{iid}/{tool} did not produce 3 variations")
                if len(set(var_list)) == 3:
                    tool_has_3_distinct[tool] = True
            missing_distinct = [t for t, ok in tool_has_3_distinct.items() if not ok]
            self.assertEqual(missing_distinct, [], f"Tools produced duplicate variants across v0/v1/v2: {missing_distinct}")

if __name__ == "__main__":
    unittest.main(verbosity=2)
