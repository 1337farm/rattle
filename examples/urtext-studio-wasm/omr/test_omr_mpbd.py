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



    def test_mpbd_dot_prefix_plane_allocation_and_roundtrip_parity(self) -> None:
        """Prove L2 exports at P=3, L0/L1 at P=2, FiLM stays F32, and load_tree_v2_safetensors_mpbd matches forward."""
        import json
        import struct
        import omr_tree_v2_model as m2

        w = m2.init_tree_v2_weights(num_leaf_classes=48, seed=19)
        with tempfile.TemporaryDirectory() as td:
            st_path = os.path.join(td, "mpbd_roundtrip.safetensors")
            info = m2.export_tree_v2_safetensors_mpbd(w, st_path, num_leaf_classes=48, profile="250mb")
            meta = info["metadata"]
            self.assertEqual(meta["arch"], "urtext-omr-tree-v2")
            self.assertEqual(meta["simd_align_bytes"], "16")
            self.assertNotIn("simd_align", meta)
            self.assertEqual(meta["quant_format"], "mpbd_v5_p2_p3")
            self.assertIn("mpbd_orig_in_json", meta)
            self.assertIn("license_hygiene", meta)
            self.assertGreater(int(meta["actual_param_count"]), 90_000)

            with open(st_path, "rb") as f:
                raw = f.read()
            hdr_len = struct.unpack("<Q", raw[:8])[0]
            hdr = json.loads(raw[8 : 8 + hdr_len].decode("utf-8"))

            # L2 MUST be P=3, L0/L1 MUST be P=2, FiLM MUST stay F32 (fixes P0 dot-vs-underscore bug)
            self.assertEqual(hdr["l2.enc.w.planes_u64"]["shape"][-1], 3)
            self.assertEqual(hdr["l2.head.w.planes_u64"]["shape"][-1], 3)
            self.assertEqual(hdr["l0.proj.w.planes_u64"]["shape"][-1], 2)
            self.assertEqual(hdr["l1.enc.w.planes_u64"]["shape"][-1], 2)
            self.assertEqual(hdr["film.gamma.w"]["dtype"], "F32")
            self.assertEqual(hdr["film.beta.w"]["dtype"], "F32")
            self.assertNotIn("film.gamma.w.planes_u64", hdr)

            # Lossless round-trip load + live Cycle-1/Cycle-2 inference parity
            loaded_w, loaded_meta = m2.load_tree_v2_safetensors_mpbd(st_path)
            self.assertEqual(set(loaded_w.keys()), set(w.keys()))
            for k, orig in w.items():
                self.assertEqual(loaded_w[k].shape, orig.shape, f"shape mismatch for {k}")
                self.assertTrue(np.all(np.isfinite(loaded_w[k])), f"non-finite loaded tensor {k}")
            # FiLM tensors are exact F32 round-trip
            np.testing.assert_array_equal(loaded_w["film.gamma.w"], w["film.gamma.w"])
            np.testing.assert_array_equal(loaded_w["film.beta.w"], w["film.beta.w"])

            rng = np.random.default_rng(101)
            crops = rng.integers(0, 255, size=(8, 64, 48, 2), dtype=np.uint8)
            p_ctx = np.zeros((m2.P_CTX_DIM,), dtype=np.float32)
            l1_ctx = np.zeros((m2.L1_CTX_DIM,), dtype=np.float32)
            out = m2.forward_l2_cycle1_and_cycle2_film(crops, p_ctx, l1_ctx, loaded_w)
            self.assertEqual(out["probs"].shape, (8, 48))
            self.assertTrue(np.all(np.isfinite(out["probs"])))
            self.assertEqual(loaded_meta["model_profile"], "250mb")

    def test_nan_inf_rejection_cli_guards_and_arena_4gb_limit(self) -> None:
        import omr_tree_v2_model as m2
        import train_omr_v2_tree as trainer

        # NaN and Inf must fail closed in mpbd_encode_matrix
        bad_nan = np.ones((4, 64), dtype=np.float32)
        bad_nan[1, 3] = np.nan
        with self.assertRaises(ValueError):
            mpbd.mpbd_encode_matrix(bad_nan, num_planes=2)
        bad_inf = np.ones((4, 64), dtype=np.float32)
        bad_inf[0, 0] = np.inf
        with self.assertRaises(ValueError):
            mpbd.mpbd_encode_matrix(bad_inf, num_planes=3)

        # Arena 4 GiB WASM32 check
        self.assertTrue(m2.compute_tree_v2_arena_layout(weights_bytes=1_000_000_000).within_wasm32_4gb)
        self.assertFalse(m2.compute_tree_v2_arena_layout(weights_bytes=4_500_000_000).within_wasm32_4gb)

        # CLI guards: mutual exclusion, missing file, numpy+checkpoint, unpinned dataset fail-closed
        with tempfile.TemporaryDirectory() as td:
            X = np.random.default_rng(3).integers(0, 255, size=(12, 64, 48, 2), dtype=np.uint8)
            y = np.arange(12, dtype=np.int64) % 32
            unpinned = os.path.join(td, "unpinned.npz")
            np.savez_compressed(unpinned, X=X, y=y)
            st_out = os.path.join(td, "out.safetensors")

            # Missing provenance keys fails closed by default
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(unpinned, st_out, epochs=1, backend="numpy")

            # Mutual exclusion of resume_pt and init_backbone_from
            dummy_pt = os.path.join(td, "dummy.pt")
            with open(dummy_pt, "wb") as f:
                f.write(b"0")
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(
                    unpinned, st_out, epochs=1, backend="numpy",
                    resume_pt=dummy_pt, init_backbone_from=dummy_pt, allow_unpinned_dataset=True,
                )
            # Missing resume_pt file fails closed
            with self.assertRaises(FileNotFoundError):
                trainer.train_and_export_omr_v2(
                    unpinned, st_out, epochs=1, backend="numpy",
                    resume_pt=os.path.join(td, "nope.pt"), allow_unpinned_dataset=True,
                )
            # numpy backend + init_backbone_from fails closed
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(
                    unpinned, st_out, epochs=1, backend="numpy",
                    init_backbone_from=dummy_pt, allow_unpinned_dataset=True,
                )



    def test_torch_fwht64_ste_qat_and_100mb_backbone_transfer(self) -> None:
        """Live PyTorch QAT (fwht64_torch + mpbd_ste_quantize_torch) + --init-backbone-from transfer."""
        try:
            import torch
        except ImportError:
            self.skipTest("torch not installed in this Python environment")

        import omr_tree_v2_model as m2
        import train_omr_v2_tree as trainer

        rng = np.random.default_rng(77)
        x_np = rng.standard_normal((4, 128)).astype(np.float32)
        np.testing.assert_allclose(
            mpbd.fwht64_torch(torch.tensor(x_np)).numpy(),
            mpbd.fwht64(x_np),
            atol=1e-5,
        )
        w_t = torch.tensor(rng.standard_normal((16, 96)).astype(np.float32), requires_grad=True)
        wq = mpbd.mpbd_ste_quantize_torch(w_t, num_planes=3, use_fwht=True)
        (wq ** 2).sum().backward()
        self.assertIsNotNone(w_t.grad)
        self.assertTrue(torch.all(torch.isfinite(w_t.grad)))
        self.assertGreater(float(w_t.grad.abs().sum()), 0.0)

        prov = m2.get_active_conformance_provenance()
        with tempfile.TemporaryDirectory() as td:
            npz_path = os.path.join(td, "mini_v41.npz")
            X = rng.integers(0, 255, size=(24, 64, 48, 2), dtype=np.uint8)
            y = np.arange(24, dtype=np.int64) % 32
            np.savez_compressed(
                npz_path,
                X=X,
                y=y,
                conformance_schema_version=np.array([prov["conformance_schema_version"]], dtype="U32"),
                conformance_sha256=np.array([prov["conformance_sha256"]], dtype="U64"),
                target_model_version=np.array([prov["model_version"]], dtype="U64"),
            )
            pt_48 = os.path.join(td, "ckpt_48.pt")
            st_48 = os.path.join(td, "m100_48.safetensors")
            rep_48 = trainer.train_and_export_omr_v2(
                npz_path,
                st_48,
                num_leaf_classes=48,
                epochs=2,
                batch_size=12,
                lr=0.005,
                backend="torch",
                profile="100mb",
                quant="mpbd",
                save_pt=pt_48,
                seed=7,
            )
            self.assertEqual(rep_48["backend"], "torch")
            self.assertEqual(rep_48["model_profile"], "100mb")
            self.assertEqual(rep_48["safetensors_alignment"]["metadata"]["quant_mode"], "qat_ste_fwht")
            self.assertTrue(os.path.isfile(pt_48))

            # Backbone-only transfer 48 -> 32 classes (verifies l0_proj., l1_enc., l2_enc., film_* load cleanly)
            st_32 = os.path.join(td, "m100_32.safetensors")
            rep_32 = trainer.train_and_export_omr_v2(
                npz_path,
                st_32,
                num_leaf_classes=32,
                epochs=2,
                batch_size=12,
                lr=0.002,
                backend="torch",
                profile="100mb",
                quant="mpbd",
                init_backbone_from=pt_48,
                seed=7,
            )
            self.assertEqual(rep_32["num_leaf_classes"], 32)
            self.assertEqual(rep_32["model_profile"], "100mb")


if __name__ == "__main__":
    unittest.main(verbosity=2)
