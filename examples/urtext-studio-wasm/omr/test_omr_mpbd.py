"""Unit & parity tests for Multi-Plane Binary Decomposition (MPBD v5.0) in OMR v2.1."""
from __future__ import annotations

import os
import sys
import tempfile
import unittest
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import omr_mpbd as mpbd
import omr_tree_v2_model as m2
import train_omr_v2_tree as trainer


class TestOmrMpbdV5(unittest.TestCase):
    def test_fwht64_exact_self_inverse_and_outlier_dispersion(self) -> None:
        rng = np.random.default_rng(1337)
        x = rng.standard_normal((4, 128)).astype(np.float32)
        # Inject a 30x outlier channel
        x[:, 7] = 30.0
        y = mpbd.fwht64(x)
        # Energy preservation (Parseval)
        np.testing.assert_allclose(np.sum(x ** 2, axis=-1), np.sum(y ** 2, axis=-1), rtol=1e-4)
        # Outlier dispersion: max magnitude drops sharply across the 64-elem block
        self.assertLess(float(np.max(np.abs(y[:, :64]))), float(np.max(np.abs(x[:, :64]))) * 0.4)
        # Exact self-inverse
        x_back = mpbd.fwht64(y)
        np.testing.assert_allclose(x_back, x, atol=1e-4)

    def test_ternary_equivalence_and_sqnr_hierarchy(self) -> None:
        # Section 4.1 exact ternary reconstruction {-gamma, 0, +gamma} from two {0,1} planes
        st = mpbd.mpbd_ternary_equivalence_check(gamma=2.5)
        self.assertEqual(st["00"], -2.5)
        self.assertEqual(st["01"], 0.0)
        self.assertEqual(st["10"], 0.0)
        self.assertEqual(st["11"], 2.5)

        rng = np.random.default_rng(42)
        w = rng.standard_normal((32, 128)).astype(np.float32)
        e1 = mpbd.mpbd_encode_matrix(w, num_planes=1, iters=5)
        e2 = mpbd.mpbd_encode_matrix(w, num_planes=2, iters=6)
        e3 = mpbd.mpbd_encode_matrix(w, num_planes=3, iters=6)
        # Strictly improving SQNR: P=1 < P=2 (< ~14 dB) < P=3 (~19+ dB)
        self.assertGreater(e2.sqnr_db, e1.sqnr_db + 5.0)
        self.assertGreater(e2.sqnr_db, 9.5)
        self.assertGreater(e3.sqnr_db, e2.sqnr_db + 4.0)
        self.assertGreater(e3.sqnr_db, 15.0)
        self.assertLess(e3.rel_mse, 0.035)

    def test_and_popcnt_matvec_matches_decoded_matmul(self) -> None:
        rng = np.random.default_rng(99)
        w = rng.standard_normal((16, 128)).astype(np.float32)
        x = rng.standard_normal((128,)).astype(np.float32)
        x[13] = 18.0  # outlier channel
        enc = mpbd.mpbd_encode_matrix(w, num_planes=3, iters=6, use_fwht=True)
        y_pop = mpbd.mpbd_matvec_popcnt(enc, x, num_act_planes=8)
        w_dec = mpbd.mpbd_decode_matrix(enc)
        y_ref = w_dec @ x
        np.testing.assert_allclose(y_pop, y_ref, atol=0.15, rtol=0.05)

    def test_named_model_profiles_100mb_250mb_500mb_1gb(self) -> None:
        expected = {
            "100mb": (100_000_000, 2),
            "250mb": (250_000_000, 4),
            "500mb": (500_000_000, 8),
            "1gb": (1_000_000_000, 16),
        }
        for name, (budget, shards) in expected.items():
            p = mpbd.get_model_profile(name)
            self.assertEqual(p.disk_budget_bytes, budget)
            self.assertEqual(p.shard_count, shards)
            self.assertEqual(p.l0_planes, 2)
            self.assertEqual(p.l1_planes, 2)
            self.assertEqual(p.l2_planes, 3)
            self.assertGreater(p.target_params_mpbd_mixed, p.target_params_int8 * 2)

    def test_mpbd_safetensors_export_and_train_e2e(self) -> None:
        rng = np.random.default_rng(7)
        with tempfile.TemporaryDirectory() as td:
            npz_path = os.path.join(td, "smoke.npz")
            st_path = os.path.join(td, "omr_v2_mpbd.safetensors")
            prov = m2.get_active_conformance_provenance()
            n = 24
            X = rng.integers(0, 255, size=(n, 64, 48, 2), dtype=np.uint8)
            y = np.arange(n, dtype=np.int64) % 48
            np.savez_compressed(
                npz_path,
                X=X,
                y=y,
                conformance_schema_version=np.array([prov["conformance_schema_version"]], dtype="U32"),
                conformance_sha256=np.array([prov["conformance_sha256"]], dtype="U64"),
                target_model_version=np.array([prov["model_version"]], dtype="U64"),
            )
            rep = trainer.train_and_export_omr_v2(
                npz_path,
                st_path,
                num_leaf_classes=48,
                epochs=2,
                backend="numpy",
                seed=7,
                profile="250mb",
                quant="mpbd",
            )
            self.assertEqual(rep["quant_format"], "mpbd_v5_p2_p3")
            self.assertEqual(rep["model_profile"], "250mb")
            align = rep["safetensors_alignment"]
            self.assertGreater(align["u64_tensors"], 0)
            self.assertEqual(align["metadata"]["quant_format"], "mpbd_v5_p2_p3")
            self.assertEqual(align["metadata"]["model_profile"], "250mb")
            self.assertEqual(align["metadata"]["conformance_schema_version"], prov["conformance_schema_version"])
            self.assertEqual(align["metadata"]["conformance_sha256"], prov["conformance_sha256"])
            self.assertGreater(align["mpbd_avg_sqnr_db"], 10.0)

            # Outdated dataset schema must fail closed
            bad_npz = os.path.join(td, "stale.npz")
            np.savez_compressed(
                bad_npz,
                X=X,
                y=y,
                conformance_schema_version=np.array(["3.0.0-outdated"], dtype="U32"),
            )
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(bad_npz, st_path, num_leaf_classes=48, epochs=1, backend="numpy")


if __name__ == "__main__":
    unittest.main(verbosity=2)
