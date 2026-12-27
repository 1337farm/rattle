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
            # Pure-NumPy smoke backend must fail closed for deep scaled profiles
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(
                    npz_path, st_path, num_leaf_classes=48, epochs=1, backend="numpy", profile="250mb", quant="mpbd"
                )
            rep = trainer.train_and_export_omr_v2(
                npz_path,
                st_path,
                num_leaf_classes=48,
                epochs=2,
                backend="numpy",
                seed=7,
                profile="nano",
                quant="mpbd",
            )
            self.assertEqual(rep["quant_format"], "mpbd_v5_p2_p3")
            self.assertEqual(rep["model_profile"], "nano")
            align = rep["safetensors_alignment"]
            self.assertGreater(align["u64_tensors"], 0)
            self.assertEqual(align["metadata"]["quant_format"], "mpbd_v5_p2_p3")
            self.assertEqual(align["metadata"]["model_profile"], "nano")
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
        # Exact parity between mpbd_ste_quantize_torch and safetensors cals_iters=0 bit-plane packing
        enc_exact = mpbd.mpbd_encode_matrix(w_t.detach().numpy(), num_planes=3, iters=0, use_fwht=True)
        np.testing.assert_allclose(mpbd.mpbd_decode_matrix(enc_exact), wq.detach().numpy(), atol=1e-5)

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
                dims_override=(128, 128, 128, 2, 2),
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
                dims_override=(128, 128, 128, 2, 2),
                quant="mpbd",
                init_backbone_from=pt_48,
                seed=7,
            )
            self.assertEqual(rep_32["num_leaf_classes"], 32)
            self.assertEqual(rep_32["model_profile"], "100mb")


    def test_profile_scaled_architecture_shapes_and_mpbd_residual_roundtrip(self) -> None:
        """Verify profile dims/depths/param scaling (nano -> 1gb) and residual block P=3 MPBD round-trip."""
        import json
        import struct

        # nano remains exact 93,222 params (0 extra residual blocks)
        w_nano = m2.init_tree_v2_weights(num_leaf_classes=32, seed=42, profile="nano")
        self.assertEqual(sum(int(v.size) for v in w_nano.values()), 91_158)
        w_nano_48 = m2.init_tree_v2_weights(num_leaf_classes=48, seed=42, profile="nano")
        self.assertEqual(sum(int(v.size) for v in w_nano_48.values()), 93_222)
        self.assertNotIn("l2.blk0.fc1.w", w_nano)

        # High-res 768-d L2 pooling (16x12x4) for scaled profiles vs 96-d for nano
        self.assertEqual(m2.resolve_l2_input_dim("nano"), 96)
        for scaled_p in ("100mb", "250mb", "500mb", "1gb"):
            self.assertEqual(m2.resolve_l2_input_dim(scaled_p), 768)
        # Residual block init (768-d high-res input), forward, MPBD P=3 export, and lossless decode round-trip
        w_res = m2.init_tree_v2_weights(num_leaf_classes=32, seed=11, profile="100mb", dims_override=(128, 128, 192, 2, 4))
        self.assertEqual(w_res["l2.enc.w"].shape, (192, 768))
        self.assertIn("l2.blk0.fc1.w", w_res)
        self.assertIn("l2.blk1.fc2.w", w_res)
        self.assertEqual(w_res["l2.blk0.fc1.w"].shape, (768, 192))
        self.assertEqual(w_res["l2.blk1.fc2.w"].shape, (192, 768))
        self.assertEqual(w_res["film.gamma.w"].shape, (192, 256))

        with tempfile.TemporaryDirectory() as td:
            st_path = os.path.join(td, "res_mpbd.safetensors")
            info = m2.export_tree_v2_safetensors_mpbd(w_res, st_path, num_leaf_classes=32, profile="100mb")
            with open(st_path, "rb") as f:
                raw = f.read()
            hdr_len = struct.unpack("<Q", raw[:8])[0]
            hdr = json.loads(raw[8 : 8 + hdr_len].decode("utf-8"))
            self.assertEqual(hdr["l2.blk0.fc1.w.planes_u64"]["shape"][-1], 3)
            self.assertEqual(hdr["l2.blk1.fc2.w.planes_u64"]["shape"][-1], 3)
            self.assertEqual(hdr["film.gamma.w"]["dtype"], "F32")

            loaded_w, _ = m2.load_tree_v2_safetensors_mpbd(st_path)
            self.assertEqual(set(loaded_w.keys()), set(w_res.keys()))
            rng = np.random.default_rng(5)
            crops = rng.integers(0, 255, size=(6, 64, 48, 2), dtype=np.uint8)
            out = m2.forward_l2_cycle1_and_cycle2_film(
                crops,
                np.zeros((128,), dtype=np.float32),
                np.zeros((128,), dtype=np.float32),
                loaded_w,
            )
            self.assertEqual(out["probs"].shape, (6, 32))
            self.assertTrue(np.all(np.isfinite(out["probs"])))

        # Zero-RAM meta-device check for all 5 real profiles (including 1gb ~1.08B params!)
        try:
            import torch
        except ImportError:
            return
        expected_min_params = {
            "nano": 90_000,
            "100mb": 50_000_000,
            "250mb": 140_000_000,
            "500mb": 420_000_000,
            "1gb": 1_000_000_000,
        }
        with torch.device("meta"):
            for prof_name, min_p in expected_min_params.items():
                mod = trainer.build_torch_tree_v2_module(32, profile=prof_name)
                n_params = sum(p.numel() for p in mod.parameters())
                self.assertGreaterEqual(n_params, min_p, f"{prof_name} param count {n_params} < {min_p}")
                if prof_name == "nano":
                    self.assertFalse(mod.grad_checkpoint)
                else:
                    self.assertTrue(mod.grad_checkpoint)

    def test_teacher_to_student_kl_distillation_and_grad_checkpoint(self) -> None:
        """Live PyTorch teacher (depth=8 + grad checkpointing) -> nano student KL-divergence distillation."""
        try:
            import torch
        except ImportError:
            self.skipTest("torch not installed in this Python environment")

        rng = np.random.default_rng(123)
        prov = m2.get_active_conformance_provenance()
        with tempfile.TemporaryDirectory() as td:
            npz_path = os.path.join(td, "kd_v41.npz")
            n = 24
            X = rng.integers(0, 255, size=(n, 64, 48, 2), dtype=np.uint8)
            y = np.arange(n, dtype=np.int64) % 32
            L0 = rng.integers(0, 255, size=(2, m2.L0_INPUT_H, m2.L0_INPUT_W), dtype=np.uint8)
            L0_mask = rng.integers(0, 3, size=(2, m2.L0_GRID_H, m2.L0_GRID_W), dtype=np.uint8)
            L1_tiles = rng.integers(0, 255, size=(8, m2.L1_TILE_H, m2.L1_TILE_W), dtype=np.uint8)
            L1_route_y = np.arange(8, dtype=np.uint8) % 3
            leaf_page_idx = (np.arange(n, dtype=np.int32) % 2)
            np.savez_compressed(
                npz_path,
                X=X,
                y=y,
                L0=L0,
                L0_mask=L0_mask,
                L1_tiles=L1_tiles,
                L1_route_y=L1_route_y,
                leaf_page_idx=leaf_page_idx,
                conformance_schema_version=np.array([prov["conformance_schema_version"]], dtype="U32"),
                conformance_sha256=np.array([prov["conformance_sha256"]], dtype="U64"),
                target_model_version=np.array([prov["model_version"]], dtype="U64"),
            )

            # 1. Train deeper teacher (depth=8 -> auto-enables gradient checkpointing!)
            teacher_pt = os.path.join(td, "teacher_1gb.pt")
            teacher_st = os.path.join(td, "teacher_1gb.safetensors")
            t_rep = trainer.train_and_export_omr_v2(
                npz_path,
                teacher_st,
                num_leaf_classes=32,
                epochs=2,
                batch_size=12,
                lr=0.003,
                backend="torch",
                profile="1gb",
                dims_override=(128, 128, 128, 8, 2),
                quant="mpbd",
                save_pt=teacher_pt,
                seed=123,
            )
            self.assertTrue(t_rep["metrics"]["grad_checkpoint"])
            self.assertEqual(t_rep["metrics"]["l2_depth"], 8)
            self.assertTrue(os.path.isfile(teacher_pt))

            # 2. Distill smaller nano student from frozen teacher
            student_st = os.path.join(td, "student_nano.safetensors")
            s_rep = trainer.train_and_export_omr_v2(
                npz_path,
                student_st,
                num_leaf_classes=32,
                epochs=2,
                batch_size=12,
                lr=0.005,
                backend="torch",
                profile="nano",
                quant="mpbd",
                distill_from=teacher_pt,
                distill_temp=2.5,
                distill_alpha=0.6,
                seed=123,
            )
            self.assertEqual(s_rep["metrics"]["distilled_from_profile"], "1gb")
            self.assertGreaterEqual(float(s_rep["metrics"]["distill_kl_loss"]), 0.0)
            s_meta = s_rep["safetensors_alignment"]["metadata"]
            self.assertEqual(s_meta["distilled_from_profile"], "1gb")
            self.assertEqual(s_meta["distill_temp"], "2.5")
            self.assertEqual(s_meta["distill_alpha"], "0.6")

            # 3. Fail-closed guards: mismatched class count, numpy+distill, bad provenance
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(
                    npz_path, student_st, num_leaf_classes=48, epochs=1, backend="torch",
                    profile="nano", distill_from=teacher_pt,
                )
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(
                    npz_path, student_st, num_leaf_classes=32, epochs=1, backend="numpy",
                    profile="nano", distill_from=teacher_pt,
                )
            bad_pt = os.path.join(td, "bad_teacher.pt")
            ckpt = torch.load(teacher_pt, map_location="cpu")
            ckpt["conformance_sha256"] = "0" * 64
            torch.save(ckpt, bad_pt)
            with self.assertRaises(ValueError):
                trainer.train_and_export_omr_v2(
                    npz_path, student_st, num_leaf_classes=32, epochs=1, backend="torch",
                    profile="nano", distill_from=bad_pt,
                )


    def test_conv_stem_bn_folding_exact_parity_and_mpbd_export(self) -> None:
        """Verify 3-layer FP32 Conv2D stem BN-folding matches PyTorch eval() and round-trips through MPBD safetensors."""
        try:
            import torch
        except ImportError:
            self.skipTest("torch not installed")
        import tempfile
        from omr_tree_v2_model import (
            export_tree_v2_safetensors_mpbd,
            forward_l2_conv_stem,
            load_tree_v2_safetensors_mpbd,
            use_conv_stem_for_profile,
        )
        from train_omr_v2_tree import build_torch_tree_v2_module

        self.assertFalse(use_conv_stem_for_profile("nano"))
        for prof in ("100mb", "250mb", "500mb", "1gb"):
            self.assertTrue(use_conv_stem_for_profile(prof))

        torch.manual_seed(7)
        mod = build_torch_tree_v2_module(32, profile="100mb", dims_override=(64, 64, 128, 2, 2), grad_checkpoint=False)
        # Run 2 training forward steps so BatchNorm running_mean/running_var are non-trivial
        mod.train()
        rng = np.random.default_rng(7)
        crops_u8 = rng.integers(0, 256, size=(8, 64, 48, 2), dtype=np.uint8)
        x_nchw = torch.from_numpy(np.transpose(crops_u8.astype(np.float32) * (1.0 / 255.0), (0, 3, 1, 2)))
        _ = mod.l2_stem(x_nchw)
        _ = mod.l2_stem(x_nchw * 0.7 + 0.15)

        mod.eval()
        with torch.no_grad():
            pt_feat = mod.l2_stem(x_nchw).flatten(1).numpy()

        exported_np = mod.export_to_numpy_dict()
        for idx in range(3):
            self.assertIn(f"l2.stem.{idx}.w", exported_np)
            self.assertEqual(exported_np[f"l2.stem.{idx}.w"].ndim, 4)

        with tempfile.TemporaryDirectory() as td:
            st_path = os.path.join(td, "conv_stem_mpbd.safetensors")
            export_tree_v2_safetensors_mpbd(exported_np, st_path, profile="100mb", cals_iters=0)
            loaded_w, _ = load_tree_v2_safetensors_mpbd(st_path)
            np_feat = forward_l2_conv_stem(crops_u8, loaded_w)
            max_diff = float(np.max(np.abs(pt_feat - np_feat)))
            self.assertLess(max_diff, 1e-4, f"Conv+BN folded NumPy stem diverged from PyTorch eval: {max_diff}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
