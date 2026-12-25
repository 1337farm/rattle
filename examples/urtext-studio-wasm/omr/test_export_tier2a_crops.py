#!/usr/bin/env python3
"""Unit tests for `export_tier2a_crops.py` (`tier2a-manifest-v1` invariants)."""

from __future__ import annotations

import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import export_tier2a_crops as etc  # noqa: E402


class TestExportTier2aCrops(unittest.TestCase):
    def test_canonicalize_accidental_x_to_double_sharp(self) -> None:
        self.assertEqual(etc.canonicalize_accidental_label("x"), "##")
        self.assertEqual(etc.canonicalize_accidental_label("#"), "#")
        self.assertIsNone(etc.canonicalize_accidental_label(None))
        self.assertIsNone(etc.canonicalize_accidental_label(""))

    def test_build_and_validate_manifest_clean(self) -> None:
        omr_result = {
            "staves": [{"staff_space_px": 12.5}],
            "triage": {
                "tier2_note_candidates": [
                    {
                        "staff_index": 0,
                        "measure_index": 1,
                        "note_index_in_measure": 2,
                        "confidence": 0.42,
                        "accidental": "x",
                        "pitch": "f",
                        "duration": "4",
                        "reason": "low_conf",
                    },
                ],
                "tier2_dynamic_candidates": [],
            },
        }
        manifest = etc.build_manifest_from_omr_result(
            omr_result,
            source_image="sample_score.png",
            source_sha256="a" * 64,
            mode="engraved",
            degradation_tag="clean",
        )
        self.assertEqual(manifest["schema_version"], "tier2a-manifest-v1")
        self.assertEqual(manifest["record_count"], 1)
        rec = manifest["records"][0]
        self.assertEqual(rec["triage"]["predicted_accidental"], "##")
        self.assertEqual(rec["label"]["status"], "unlabeled_triage")
        self.assertEqual(etc.validate_manifest(manifest), [])

    def test_validate_manifest_catches_pixel_coords_and_x(self) -> None:
        bad_manifest = {
            "schema_version": "tier2a-manifest-v1",
            "record_count": 1,
            "records": [
                {
                    "crop_id": "dup_1",
                    "label": {"status": "human_review"},
                    "anchor": {
                        "staff_index": 0,
                        "measure_index": 0,
                        "voice_index": 0,
                        "note_index_in_measure": 0,
                        "x": 123,
                        "bbox": [0, 0, 10, 10],
                    },
                    "triage": {
                        "predicted_accidental": "x",
                        "reasons": ["low_conf", "low_conf"],
                    },
                }
            ],
        }
        errors = etc.validate_manifest(bad_manifest)
        joined = "\n".join(errors)
        self.assertIn("human_review", joined)
        self.assertIn("forbidden pixel keys", joined)
        self.assertIn("non-canonical accidental", joined)
        self.assertIn("duplicate triage reasons", joined)


if __name__ == "__main__":
    unittest.main(verbosity=2)
