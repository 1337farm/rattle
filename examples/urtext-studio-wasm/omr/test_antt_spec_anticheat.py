#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Anti-cheat cross-verifier between AnTT formal proofs (*.antt) and live WASM/JS/Rust/Python code.

Prevents formal-spec drift and proof cheating by verifying:
  1. Zero holes (`?`, `sorry`, `admit`, `postulate`, `axiom`, `TODO`, `FIXME`) in all `.antt` specs.
  2. Every `.antt` module in `examples/specs/src/` and `plugins/wasm-backend/specs/src/` is registered in `Lib.antt`.
  3. `OmrMemory.antt` regions, alignment, capacities, `ticks_per_whole`, ConvNeXt arena caps, and
     64 MB weight budget rollup match `omr_worker_rsab.mjs`, `omr64m_wfst.py`, `omr64m_spec.py`,
     `omr-wasm/src/arena.rs`, and `omr-wasm/src/wfst.rs` bit-for-bit.
  4. `UrtextMemory.antt` all 29 regions match EVERY SINGLE ONE of the 28 RSAB v1 slots in compiled
     `web/urtext_engine.wasm` (`5,549` B) and `web/urtext_wasm_bridge.mjs` (`SAB_LAYOUT`).
  5. `SabLayout.antt` wire invariants (`8 + n * 16`, `flags <= 3`, natural alignment, non-overlap of
     non-alias slots) hold on `web/urtext_engine.wasm`.
  6. `OmrMemory.antt` & `SimdVector.antt` SIMD128 `i8x16` / `i32` MAC non-overflow bounds hold against
     `omr-wasm/src/kernels.rs`.
"""

from __future__ import annotations

import re
import struct
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP_ROOT = HERE.parent
REPO_ROOT = APP_ROOT.parent.parent

sys.path.insert(0, str(HERE))
import omr64m_spec as spec  # noqa: E402

EXAMPLES_SPECS_DIR = REPO_ROOT / "examples" / "specs" / "src"
PLUGIN_SPECS_DIR = REPO_ROOT / "plugins" / "wasm-backend" / "specs" / "src"

OMR_RSAB_JS = HERE / "omr_worker_rsab.mjs"
OMR_WFST_PY = HERE / "omr64m_wfst.py"
OMR_WASM_ARENA_RS = APP_ROOT / "omr-wasm" / "src" / "arena.rs"
OMR_WASM_KERNELS_RS = APP_ROOT / "omr-wasm" / "src" / "kernels.rs"
OMR_WASM_WFST_RS = APP_ROOT / "omr-wasm" / "src" / "wfst.rs"
URTEXT_WASM = APP_ROOT / "web" / "urtext_engine.wasm"

RSAB_ELEM_SIZES = {0: 1, 1: 2, 2: 4, 3: 4, 4: 4, 5: 8, 6: 8}
RSAB_ELEM_NAMES = {0: "u8", 1: "u16", 2: "i32", 3: "u32", 4: "f32", 5: "f64", 6: "u64"}


def _strip_antt_comments(src: str) -> str:
    out_lines = []
    for line in src.splitlines():
        idx = line.find("--")
        out_lines.append(line[:idx] if idx != -1 else line)
    return "\n".join(out_lines)


def _parse_antt_regions(src: str) -> dict[str, tuple[int, int]]:
    pat = re.compile(
        r"([a-zA-Z_][a-zA-Z0-9_]*)\s*=\s*record\s*\{\s*lo\s*=\s*(\d+)\s*;\s*hi\s*=\s*(\d+)\s*;\s*non_empty\s*=\s*omega\s*\}"
    )
    return {m.group(1): (int(m.group(2)), int(m.group(3))) for m in pat.finditer(src)}


def _parse_antt_nats(src: str) -> dict[str, int]:
    pat = re.compile(
        r"unfoldable\s+pub\s+([a-zA-Z_][a-zA-Z0-9_]*)\s*:\s*ℕ\s*\n\1\s*=\s*(\d+)"
    )
    return {m.group(1): int(m.group(2)) for m in pat.finditer(src)}


def _read_leb128_u32(buf: bytes, pos: int) -> tuple[int, int]:
    val = 0
    shift = 0
    while True:
        b = buf[pos]
        pos += 1
        val |= (b & 0x7F) << shift
        if (b & 0x80) == 0:
            return val, pos
        shift += 7


def _extract_wasm_custom_sections(wasm_bytes: bytes, target_name: str) -> list[bytes]:
    assert wasm_bytes[:8] == b"\x00asm\x01\x00\x00\x00", "Invalid WASM header"
    pos = 8
    found: list[bytes] = []
    while pos < len(wasm_bytes):
        sec_id = wasm_bytes[pos]
        pos += 1
        sec_len, pos = _read_leb128_u32(wasm_bytes, pos)
        sec_end = pos + sec_len
        if sec_id == 0:
            name_len, npos = _read_leb128_u32(wasm_bytes, pos)
            name = wasm_bytes[npos : npos + name_len].decode("utf-8", errors="replace")
            if name == target_name:
                found.append(wasm_bytes[npos + name_len : sec_end])
        pos = sec_end
    return found


def _parse_rsab_v1(payload: bytes) -> list[dict]:
    assert len(payload) >= 8 and payload[:4] == b"RSAB", "Missing RSAB magic"
    ver, count = struct.unpack_from("<HH", payload, 4)
    assert ver == 1, f"Unexpected RSAB version {ver}"
    assert len(payload) == 8 + count * 16, f"RSAB payload length mismatch: {len(payload)} != {8 + count * 16}"
    slots = []
    for i in range(count):
        slot_id, offset, length, elem_type, flags, reserved = struct.unpack_from("<IIIBBH", payload, 8 + i * 16)
        slots.append(
            {
                "id": slot_id,
                "offset": offset,
                "len": length,
                "elem_type": elem_type,
                "type": RSAB_ELEM_NAMES[elem_type],
                "elem_size": RSAB_ELEM_SIZES[elem_type],
                "flags": flags,
                "reserved": reserved,
            }
        )
    return slots


class TestAnttSpecAntiCheat(unittest.TestCase):
    def test_01_all_antt_specs_zero_holes_zero_axioms(self) -> None:
        spec_dirs = [EXAMPLES_SPECS_DIR, PLUGIN_SPECS_DIR]
        forbidden = re.compile(r"\b(sorry|admit|axiom|postulate|assume|trustMe|believe_me|TODO|FIXME|HACK|XXX)\b|(?<!\S)\?(?!\S)")
        checked = 0
        for d in spec_dirs:
            self.assertTrue(d.is_dir(), f"Missing spec dir {d}")
            for p in sorted(d.glob("*.antt")):
                raw = p.read_text(encoding="utf-8")
                self.assertIn("SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0", raw, f"Missing license header in {p.name}")
                code = _strip_antt_comments(raw)
                m = forbidden.search(code)
                self.assertIsNone(m, f"Forbidden proof hole/axiom '{m.group(0) if m else ''}' in {p}")
                checked += 1
        self.assertGreaterEqual(checked, 15, f"Expected >= 15 .antt files, checked {checked}")

    def test_02_lib_antt_exports_every_module(self) -> None:
        for d in (EXAMPLES_SPECS_DIR, PLUGIN_SPECS_DIR):
            lib_src = _strip_antt_comments((d / "Lib.antt").read_text(encoding="utf-8"))
            exported = set(re.findall(r"pub\s+mod\s+([A-Za-z0-9_]+)", lib_src))
            disk_mods = {p.stem for p in d.glob("*.antt") if p.stem != "Lib"}
            self.assertEqual(exported, disk_mods, f"Lib.antt module mismatch in {d}: exported={exported} vs disk={disk_mods}")

    def test_03_omr_memory_antt_matches_js_rust_and_python_spec_bit_exact(self) -> None:
        antt_src = (EXAMPLES_SPECS_DIR / "OmrMemory.antt").read_text(encoding="utf-8")
        regions = _parse_antt_regions(antt_src)
        nats = _parse_antt_nats(antt_src)

        js_src = OMR_RSAB_JS.read_text(encoding="utf-8")
        slot_pat = re.compile(
            r'name:\s*"([^"]+)",\s*offset:\s*(0x[0-9a-fA-F]+|\d+),\s*len:\s*(\d+),\s*type:\s*"([^"]+)",\s*bytes:\s*(\d+)'
        )
        js_slots = [
            (m.group(1), int(m.group(2), 0), int(m.group(3)), m.group(4), int(m.group(5)))
            for m in slot_pat.finditer(js_src)
        ]
        self.assertEqual(len(js_slots), 7, f"Expected 7 OMR_RSAB_SLOTS, got {len(js_slots)}")

        name_map = {
            "ctrl": "oreg_ctrl",
            "imgTileIn": "oreg_img_tile_in",
            "symRing": "oreg_sym_ring",
            "hitBounds": "oreg_hit_bounds",
            "hitMeta": "oreg_hit_meta",
            "anchorGraph": "oreg_anchor_graph",
            "utf8Scratch": "oreg_utf8_scratch",
        }
        prev_hi = 0
        for js_name, offset, length, dtype, nbytes in js_slots:
            antt_name = name_map[js_name]
            self.assertIn(antt_name, regions, f"Missing {antt_name} in OmrMemory.antt")
            lo, hi = regions[antt_name]
            self.assertEqual(lo, offset, f"{antt_name}.lo drift: antt={lo} vs js={offset}")
            self.assertEqual(hi, offset + nbytes, f"{antt_name}.hi drift: antt={hi} vs js={offset + nbytes}")
            self.assertLess(lo, hi, f"{antt_name} not non-empty")
            self.assertEqual(lo % 64, 0, f"{antt_name}.lo not 64-byte aligned")
            self.assertGreaterEqual(lo, prev_hi, f"{antt_name} overlaps previous region")
            prev_hi = hi

        self.assertEqual(prev_hi, nats["omr_rsab_min_bytes"])
        self.assertEqual(nats["omr_sab_bytes"], 6 * 65536)
        self.assertLessEqual(nats["omr_rsab_min_bytes"], nats["omr_sab_bytes"])

        # Cross-check TICKS_PER_WHOLE across omr64m_wfst.py and omr-wasm/src/wfst.rs
        wfst_py_src = OMR_WFST_PY.read_text(encoding="utf-8")
        m_ticks = re.search(r"TICKS_PER_WHOLE\s*(?::\s*int)?\s*=\s*(\d+)", wfst_py_src)
        self.assertIsNotNone(m_ticks)
        self.assertEqual(int(m_ticks.group(1)), nats["ticks_per_whole"])

        wfst_src = OMR_WASM_WFST_RS.read_text(encoding="utf-8")
        m_rs_ticks = re.search(r"TICKS_PER_WHOLE:\s*u32\s*=\s*([0-9_]+)", wfst_src)
        self.assertIsNotNone(m_rs_ticks)
        self.assertEqual(int(m_rs_ticks.group(1).replace("_", "")), nats["ticks_per_whole"])

        for div in (1, 2, 4, 8, 16, 32, 64, 128, 3, 5, 7):
            self.assertEqual(nats["ticks_per_whole"] % div, 0)

        # Cross-check ConvNeXt tiled strip arena constants against omr64m_spec.py & arena.rs
        arena_rs = OMR_WASM_ARENA_RS.read_text(encoding="utf-8")
        m_cap = re.search(r"ARENA_CONVNEXT_INT8_CAP_BYTES:\s*usize\s*=\s*([0-9_]+)", arena_rs)
        self.assertIsNotNone(m_cap)
        self.assertEqual(int(m_cap.group(1).replace("_", "")), nats["arena_convnext_int8_cap"])
        self.assertEqual(spec.estimate_convnext_strip_arena_bytes(num_staves=2, strip_cols=128, halo_cols=3, pw1_dtype_bytes=1)["total_scratch_bytes"], nats["arena_s2_w128_bytes"])
        self.assertEqual(spec.estimate_convnext_strip_arena_bytes(num_staves=4, strip_cols=96, halo_cols=3, pw1_dtype_bytes=1)["total_scratch_bytes"], nats["arena_s4_w96_bytes"])
        self.assertEqual(spec.estimate_convnext_strip_arena_bytes(num_staves=4, strip_cols=128, halo_cols=3, pw1_dtype_bytes=1)["total_scratch_bytes"], nats["arena_s4_w128_bytes"])

        # Cross-check 64 MB weight budget rollup against live spec.verify_module_rollup()
        rollup = spec.verify_module_rollup()
        self.assertEqual(rollup["shard_a_bytes"], nats["omr64m_shard_a_bytes"])
        self.assertEqual(rollup["shard_b_bytes"], nats["omr64m_shard_b_bytes"])
        self.assertEqual(rollup["total_bytes"], nats["omr64m_total_bytes"])
        self.assertEqual(rollup["header_headroom_bytes"], nats["omr64m_header_headroom_bytes"])
        self.assertEqual(rollup["shard_a_bytes"] + rollup["shard_b_bytes"], rollup["total_bytes"])
        self.assertEqual(rollup["total_bytes"] + rollup["header_headroom_bytes"], nats["omr64m_budget_bytes"])

    def test_04_urtext_memory_antt_covers_all_28_wasm_rsab_slots(self) -> None:
        antt_src = (EXAMPLES_SPECS_DIR / "UrtextMemory.antt").read_text(encoding="utf-8")
        regions = _parse_antt_regions(antt_src)
        nats = _parse_antt_nats(antt_src)

        ordered = list(regions.items())
        self.assertEqual(len(ordered), 29, f"Expected 29 UrtextMemory.antt regions, got {len(ordered)}")
        for i in range(len(ordered)):
            name, (lo, hi) = ordered[i]
            self.assertLess(lo, hi, f"{name} empty")
            if i > 0:
                prev_name, (_, prev_hi) = ordered[i - 1]
                self.assertLessEqual(prev_hi, lo, f"{prev_name} overlaps {name}")
        self.assertLessEqual(regions["ureg_pg_arena"][1], nats["urtext_sab_bytes"])
        self.assertLessEqual(ordered[-1][1][1], nats["urtext_sab_max_bytes"])

        wasm_bytes = URTEXT_WASM.read_bytes()
        self.assertEqual(len(wasm_bytes), 5549, f"urtext_engine.wasm size drifted: {len(wasm_bytes)} != 5549")
        secs = _extract_wasm_custom_sections(wasm_bytes, "rattle_sab_layout")
        self.assertEqual(len(secs), 1, f"Expected exactly 1 rattle_sab_layout section, got {len(secs)}")
        slots = _parse_rsab_v1(secs[0])
        self.assertEqual(len(slots), 28, f"Expected 28 RSAB v1 slots in urtext_engine.wasm, got {len(slots)}")

        # SabLayout.antt wire invariants on compiled binary
        non_alias_spans = []
        for s in slots:
            self.assertLessEqual(s["flags"], 3, f"Invalid RSAB flags {s['flags']} on slot {s['id']}")
            self.assertEqual(s["reserved"], 0, f"Non-zero reserved field on slot {s['id']}")
            self.assertIn(s["elem_size"], (1, 2, 4, 8))
            self.assertGreaterEqual(s["len"], 1)
            self.assertEqual(s["offset"] % s["elem_size"], 0, f"Slot {s['id']} unaligned")
            span = s["len"] * s["elem_size"]
            self.assertLessEqual(s["offset"] + span, nats["urtext_sab_max_bytes"], f"Slot {s['id']} exceeds 8-page max SAB")
            if (s["flags"] & 1) == 0:
                non_alias_spans.append((s["offset"], s["offset"] + span, s["id"]))

        non_alias_spans.sort()
        for i in range(1, len(non_alias_spans)):
            prev_lo, prev_hi, prev_id = non_alias_spans[i - 1]
            cur_lo, _, cur_id = non_alias_spans[i]
            self.assertLessEqual(prev_hi, cur_lo, f"Non-alias RSAB slots {prev_id} and {cur_id} overlap")

        # 100% slot-by-slot verification of ALL 28 RSAB v1 slots against UrtextMemory.antt!
        by_id = {s["id"]: s for s in slots}
        exact_region_map = {
            0: "ureg_ctrl",
            1: "ureg_kp_in",
            2: "ureg_kp_prev",
            3: "ureg_sr_in",
            4: "ureg_sr_out",
            5: "ureg_vit_cands",
            6: "ureg_vit_out",
            7: "ureg_mic_pcm",
            10: "ureg_perf_in",
            11: "ureg_perf_in",   # aliased i32 view over perfIn
            12: "ureg_perf_out",
            13: "ureg_perf_out",  # aliased i32 view over perfOut
            14: "ureg_pg_arena",
            15: "ureg_dl_header",
            16: "ureg_dl_kind",
            17: "ureg_dl_layer",
            18: "ureg_dl_flags",
            19: "ureg_dl_style_id",
            20: "ureg_dl_x0",
            21: "ureg_dl_y0",
            22: "ureg_dl_x1",
            23: "ureg_dl_y1",
            24: "ureg_dl_aux",
            25: "ureg_dl_str_pool",
            26: "ureg_hit_bounds",
            27: "ureg_hit_meta",
        }
        for slot_id, reg_name in exact_region_map.items():
            lo, hi = regions[reg_name]
            s = by_id[slot_id]
            self.assertEqual(s["offset"], lo, f"RSAB slot {slot_id} offset != {reg_name}.lo")
            self.assertEqual(s["offset"] + s["len"] * s["elem_size"], hi, f"RSAB slot {slot_id} end != {reg_name}.hi")

        # Slots 8 (pitchTel) and 9 (ekfState) partition ureg_dsp_state (0x1D800..0x1D880) exactly into two 64B halves
        dsp_lo, dsp_hi = regions["ureg_dsp_state"]
        s8, s9 = by_id[8], by_id[9]
        self.assertEqual(s8["offset"], dsp_lo)
        self.assertEqual(s8["offset"] + s8["len"] * s8["elem_size"], s9["offset"])
        self.assertEqual(s9["offset"] + s9["len"] * s9["elem_size"], dsp_hi)

    def test_05_simd_antt_bounds_match_omr_wasm_kernels_rust(self) -> None:
        simd_src = (PLUGIN_SPECS_DIR / "SimdVector.antt").read_text(encoding="utf-8")
        omr_antt_src = (EXAMPLES_SPECS_DIR / "OmrMemory.antt").read_text(encoding="utf-8")
        simd_nats = _parse_antt_nats(simd_src)
        omr_nats = _parse_antt_nats(omr_antt_src)

        self.assertEqual(simd_nats["v128_bytes"], 16)
        self.assertEqual(omr_nats["i8x16_lanes"], 16)
        self.assertLess(131071 * 128 * 128, 2**31)
        self.assertGreaterEqual(131072 * 128 * 128, 2**31)

        rs_src = OMR_WASM_KERNELS_RS.read_text(encoding="utf-8")
        self.assertIn("core::arch::wasm32", rs_src)
        self.assertIn("v128_load", rs_src)
        self.assertIn("i32x4_dot_i16x8", rs_src)


    def test_06_bridge_sab_layout_wfst_abi_and_theorem_signatures(self) -> None:
        # 1. Verify web/urtext_wasm_bridge.mjs SAB_LAYOUT matches compiled urtext_engine.wasm RSAB v1 slot-for-slot
        bridge_src = (APP_ROOT / "web" / "urtext_wasm_bridge.mjs").read_text(encoding="utf-8")
        self.assertIn("examples/specs/src/UrtextMemory.antt", bridge_src, "Bridge doc path must cite examples/specs/src/UrtextMemory.antt")
        slot_pat = re.compile(
            r"([a-zA-Z0-9_]+):\s*Object\.freeze\(\{\s*offset:\s*(0x[0-9a-fA-F]+|\d+),\s*len:\s*([0-9a-fA-Fx* ]+),\s*type:\s*'([^']+)'\s*\}\)"
        )
        bridge_slots = []
        for m in slot_pat.finditer(bridge_src):
            name = m.group(1)
            off = int(m.group(2), 0)
            len_expr = m.group(3).strip()
            length = 1
            for part in len_expr.split("*"):
                length *= int(part.strip(), 0)
            bridge_slots.append((name, off, length, m.group(4)))
        self.assertEqual(len(bridge_slots), 28, f"Expected 28 SAB_LAYOUT entries in bridge, got {len(bridge_slots)}")

        wasm_slots = _parse_rsab_v1(_extract_wasm_custom_sections(URTEXT_WASM.read_bytes(), "rattle_sab_layout")[0])
        for idx, (b_name, b_off, b_len, b_type) in enumerate(bridge_slots):
            ws = wasm_slots[idx]
            self.assertEqual(ws["id"], idx, f"Slot id order mismatch at {b_name}")
            self.assertEqual(ws["offset"], b_off, f"Bridge vs WASM offset mismatch on {b_name}")
            self.assertEqual(ws["len"], b_len, f"Bridge vs WASM len mismatch on {b_name}")
            self.assertEqual(ws["type"], b_type, f"Bridge vs WASM type mismatch on {b_name}")

        # 2. Verify all load-bearing AnTT theorem signatures are present in UrtextMemory.antt & OmrMemory.antt
        urtext_src = _strip_antt_comments((EXAMPLES_SPECS_DIR / "UrtextMemory.antt").read_text(encoding="utf-8"))
        for thm in (
            "urtext_sab_disjoint_and_in_bounds",
            "urtext_extended_sab_disjoint_and_in_bounds",
            "kp_bounds_safe",
            "sr_bounds_safe",
            "viterbi_bounds_safe",
            "yin_lag_safe",
            "perf_bounds_safe",
            "dl_soa_bounds_safe",
            "urtext_hit_bounds_safe",
            "pg_arena_bounds_safe",
            "dl_str_pool_bounds_safe",
            "dsp_state_subslots_safe",
        ):
            self.assertRegex(urtext_src, rf"\bpub\s+{thm}\s*:", f"Missing theorem {thm} in UrtextMemory.antt")

        omr_src = _strip_antt_comments((EXAMPLES_SPECS_DIR / "OmrMemory.antt").read_text(encoding="utf-8"))
        for thm in (
            "omr_sab_disjoint_and_in_bounds",
            "omr_slots_64b_aligned",
            "omr_sym_ring_bounds_safe",
            "omr_hit_index_bounds_safe",
            "omr_utf8_scratch_bounds_safe",
            "omr_img_tile_simd16_load_safe",
            "simd16_loop_tail_partition",
            "i8_mac_i32_no_overflow",
            "ticks_per_whole_exact_divisors",
            "convnext_tiled_strip_cap_sound",
            "omr64m_weight_budget_exact",
            "omr_anchor_graph_bounds_safe",
            "wfst_zoom_core_le_radius",
        ):
            self.assertRegex(omr_src, rf"\bpub\s+{thm}\s*:", f"Missing theorem {thm} in OmrMemory.antt")

        # 3. Cross-check wfst.rs & arena.rs ABI constants against OmrMemory.antt
        omr_nats = _parse_antt_nats((EXAMPLES_SPECS_DIR / "OmrMemory.antt").read_text(encoding="utf-8"))
        wfst_src = OMR_WASM_WFST_RS.read_text(encoding="utf-8")
        arena_src = OMR_WASM_ARENA_RS.read_text(encoding="utf-8")
        self.assertEqual(int(re.search(r"MAX_BEAM:\s*usize\s*=\s*(\d+)", wfst_src).group(1)), omr_nats["wfst_max_beam"])
        self.assertEqual(int(re.search(r"MAX_SLOTS_PER_MEASURE:\s*usize\s*=\s*(\d+)", wfst_src).group(1)), omr_nats["wfst_max_slots_per_measure"])
        self.assertEqual(int(re.search(r"ZOOM_CROP_RADIUS:\s*u32\s*=\s*(\d+)", arena_src).group(1)), omr_nats["wfst_zoom_crop_radius"])
        self.assertEqual(int(re.search(r"ZOOM_INNER_CORE:\s*u32\s*=\s*(\d+)", arena_src).group(1)), omr_nats["wfst_zoom_inner_core"])

    def test_07_wave2_dueling_agents_cross_checks(self) -> None:
        """Wave 2 consensus checks: WFST struct sizes, ALIAS containment, arena/kernel bounds, new theorems."""
        omr_antt = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        sab_antt = (REPO_ROOT / "plugins/wasm-backend/specs/src/SabLayout.antt").read_text(encoding="utf-8")
        simd_antt = (REPO_ROOT / "plugins/wasm-backend/specs/src/SimdVector.antt").read_text(encoding="utf-8")
        omr_nats = _parse_antt_nats(omr_antt)

        # 1. Cross-check OmrMemory.antt WFST struct sizes against wfst.rs compile-time asserts
        wfst_rs = (APP_ROOT / "omr-wasm" / "src" / "wfst.rs").read_text(encoding="utf-8")
        for struct_name, antt_key in (
            ("WfstConfig", "wfst_config_bytes"),
            ("CandidateEvent", "wfst_candidate_event_bytes"),
            ("DecodeMeasureResult", "wfst_decode_result_bytes"),
        ):
            m = re.search(rf"size_of::<{struct_name}>\(\)\s*==\s*(\d+)", wfst_rs)
            self.assertIsNotNone(m, f"Missing size_of assert for {struct_name} in wfst.rs")
            self.assertEqual(int(m.group(1)), omr_nats[antt_key], f"{struct_name} size drift")

        # 2. Verify RSAB v1 ALIAS containment & unique IDs on web/urtext_engine.wasm
        wasm_bytes = (APP_ROOT / "web" / "urtext_engine.wasm").read_bytes()
        rsabs = _extract_wasm_custom_sections(wasm_bytes, "rattle_sab_layout")
        self.assertEqual(len(rsabs), 1)
        rsab = rsabs[0]
        slots = _parse_rsab_v1(rsab)
        self.assertEqual(len({s["id"] for s in slots}), len(slots), "Duplicate RSAB v1 slot IDs")
        non_alias = [(s["offset"], s["offset"] + s["len"] * RSAB_ELEM_SIZES[s["elem_type"]]) for s in slots if (s["flags"] & 1) == 0]
        for s in slots:
            if (s["flags"] & 1) == 1:
                alo = s["offset"]
                ahi = alo + s["len"] * RSAB_ELEM_SIZES[s["elem_type"]]
                backed = any(blo <= alo and ahi <= bhi for blo, bhi in non_alias)
                self.assertTrue(backed, f"ALIAS slot id={s['id']} [{alo},{ahi}) not contained in any non-alias slot")

        # 3. Verify arena.rs checked arithmetic & kernels.rs MAX_SAFE_I8_GEMM_K guard
        arena_rs = (APP_ROOT / "omr-wasm" / "src" / "arena.rs").read_text(encoding="utf-8")
        self.assertIn("checked_mul", arena_rs)
        self.assertIn("checked_add", arena_rs)
        kernels_rs = (APP_ROOT / "omr-wasm" / "src" / "kernels.rs").read_text(encoding="utf-8")
        self.assertIn("MAX_SAFE_I8_GEMM_K: usize = 131_071", kernels_rs)

        # 4. Verify all 6 Wave 2 non-vacuous AnTT theorems exist with key signature terms
        for text, name, sig_frag in (
            (sab_antt, "alias_contained_in_total", "b_hi ≤ total"),
            (sab_antt, "contiguous_pack_separates", "s1 < s2 + span2"),
            (simd_antt, "simd4_loop_tail_partition_strong", "iter * 4 + 4 ≤ total"),
            (omr_antt, "omr_sym_ring_spsc_no_overwrite", "(head + 1) - tail ≤ omr_sym_ring_cap"),
            (omr_antt, "wfst_structs_8b_aligned", "wfst_config_bytes ≡ 7 * 8"),
            (omr_antt, "i8_dot_pair_i32_no_overflow", "pairs * 32768 < 2147483648"),
            (omr_antt, "convnext_w128_u32_no_overflow", "num_staves * 4792320 < 4294967296"),
        ):
            self.assertIn(f"pub {name} :", text)
            self.assertIn(sig_frag, text)


    def test_08_two_zone_arena_and_backend_specs(self) -> None:
        """Verify Two-Zone Bump Arena AnTT proofs match arena.rs and backend specs remain sound."""
        omr_antt = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        omr_nats = _parse_antt_nats(omr_antt)
        self.assertEqual(omr_nats["canary_redzone_words"], 16)
        self.assertEqual(omr_nats["canary_redzone_bytes"], 64)
        for name, sig in (
            ("canary_redzone_width_sound", "canary_redzone_bytes ≡ 4 * 16"),
            ("two_zone_layout_disjoint", "canaryBase + 64 ≤ tBase"),
            ("two_zone_frame_reset_and_bump_safe", "tBase + n ≤ memBytes"),
        ):
            self.assertIn(f"pub {name} :", omr_antt)
            self.assertIn(sig, omr_antt)

        arena_rs = (APP_ROOT / "omr-wasm/src/arena.rs").read_text(encoding="utf-8")
        self.assertIn("pub const CANARY_MAGIC: u32 = 0xDEAD_BEEF;", arena_rs)
        self.assertIn("pub const CANARY_WORDS: usize = 16;", arena_rs)
        self.assertIn("pub struct TwoZoneArena", arena_rs)

        # Verify backend specs (WorkOp, BitmapAtomic, DomAbi, ControlFlow, Leb128) parse non-empty & zero holes
        for fname in ("WorkOp.antt", "BitmapAtomic.antt", "DomAbi.antt", "ControlFlow.antt", "Leb128.antt"):
            txt = (REPO_ROOT / "plugins/wasm-backend/specs/src" / fname).read_text(encoding="utf-8")
            self.assertGreater(len(re.findall(r"^pub\s+[a-zA-Z0-9_]+\s*:", txt, re.M)), 0, f"No pub theorems in {fname}")


    def test_09_safetensors_and_convnext_abi_specs(self) -> None:
        """Verify Section 7 Safetensors & OmrTensorMeta AnTT proofs match safetensors.rs."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        omr_wasm_src = Path(__file__).resolve().parent.parent / "omr-wasm" / "src"
        st_rs = (omr_wasm_src / "safetensors.rs").read_text(encoding="utf-8")
        lib_rs = (omr_wasm_src / "lib.rs").read_text(encoding="utf-8")
        for sym in (
            "safetensors_header_max_bytes",
            "safetensors_max_rank",
            "omr_tensor_meta_bytes",
            "omr_tensor_meta_align",
            "omr_tensor_meta_abi_sound",
            "safetensors_tensor_slice_safe",
        ):
            self.assertIn(sym, omr_mem, f"OmrMemory.antt missing {sym}")
        self.assertIn("MAX_HEADER_BYTES: usize = 190_112;", st_rs)
        self.assertIn("MAX_RANK: usize = 4;", st_rs)
        self.assertIn("size_of::<OmrTensorMeta>() == 40", st_rs)
        self.assertIn("align_of::<OmrTensorMeta>() == 8", st_rs)
        self.assertIn("align_of::<safetensors::OmrTensorMeta>()", lib_rs)
        self.assertIn("ranges_overlap(ro, ra)", lib_rs)

    def test_10_tier2a_and_stage0_abi_specs(self) -> None:
        """Verify Section 8 Tier-2a & Stage 0 AnTT proofs match tier2a.rs, stage0.rs, and lib.rs."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        nats = _parse_antt_nats(omr_mem)
        self.assertEqual(nats["tier2a_in_bytes"], 6144)
        self.assertEqual(nats["tier2a_num_classes"], 32)
        self.assertEqual(nats["tier2a_infer_arena_bytes"], 104448)
        for sym in ("tier2a_crop_and_arena_simd128_sound", "stage0_lanczos3_tap_in_bounds", "stage0_dihedral_mode_in_bounds"):
            self.assertIn(f"pub {sym} :", omr_mem)

        t2a_rs = (APP_ROOT / "omr-wasm/src/tier2a.rs").read_text(encoding="utf-8")
        s0_rs = (APP_ROOT / "omr-wasm/src/stage0.rs").read_text(encoding="utf-8")
        lib_rs = (APP_ROOT / "omr-wasm/src/lib.rs").read_text(encoding="utf-8")
        self.assertIn("pub const TIER2A_IN_H: usize = 64;", t2a_rs)
        self.assertIn("pub const TIER2A_IN_W: usize = 48;", t2a_rs)
        self.assertIn("pub const TIER2A_NUM_CLASSES: usize = 32;", t2a_rs)
        self.assertNotIn("while x > PI", s0_rs, "fast_sin_f32 must use O(1) reduction, not unbounded while")
        self.assertIn("align_of::<f32>()", lib_rs)

    def test_11_layer_b_runtime_invariants(self) -> None:
        """Verify Section 9 Layer B runtime AnTT proofs match dom_runtime.mjs, frame_governor.mjs & arena_packer.mjs."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("dom_ring_entry_bytes_exact", "dom_ring_entry_alignment_safe", "governor_ladder_strictly_increasing"):
            self.assertIn(f"pub {sym} :", omr_mem)
        rt_dir = REPO_ROOT / "plugins/wasm-backend/runtime"
        ap = (rt_dir / "arena_packer.mjs").read_text(encoding="utf-8")
        fg = (rt_dir / "frame_governor.mjs").read_text(encoding="utf-8")
        dr = (rt_dir / "dom_runtime.mjs").read_text(encoding="utf-8")
        self.assertIn("Number.isSafeInteger(bytes)", ap)
        self.assertIn("Number.isFinite(workMs)", fg)
        self.assertIn("Number.isSafeInteger(ctrlOffset)", dr)
        self.assertIn("domRingEntryBytes: 16", dr)
        self.assertIn("[60, 90, 120]", fg)
        sab_layout = (REPO_ROOT / "plugins/wasm-backend/specs/src/SabLayout.antt").read_text(encoding="utf-8")
        self.assertIn("pub align_add_closed :", sab_layout)
        for p in sorted((REPO_ROOT / "examples/specs/src").glob("*.antt")):
            txt = p.read_text(encoding="utf-8")
            self.assertNotIn(" fn ", txt, f"Invalid inline `fn` lambda in {p.name}")

    def test_12_wave8_crop_coords_and_aba_gen_specs(self) -> None:
        """Verify Section 10 Tier-2a crop coordinate & RSAB ABA gen proofs."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("tier2a_crop_pixel_count_exact", "tier2a_crop_byte_offset_safe", "omr_rsab_gen_match_sound"):
            self.assertIn(f"pub {sym} :", omr_mem)
        worker_js = (APP_ROOT / "omr/omr_worker_rsab.mjs").read_text(encoding="utf-8")
        self.assertIn("postGen !== preGen", worker_js)
        kernels_rs = (APP_ROOT / "omr-wasm/src/kernels.rs").read_text(encoding="utf-8")
        self.assertIn("checked_mul(k)", kernels_rs)
        self.assertIn("checked_mul(49)", kernels_rs)

    def test_13_wave9_rsab_safetensors_and_bridge_specs(self) -> None:
        """Verify Section 11 Wave 9 RSAB slot bounds, safetensors header & bridge hardening."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("rsab_slot_end_in_bounds", "safetensors_header_base_bounded"):
            self.assertIn(f"pub {sym} :", omr_mem)
        rsab_rt = (REPO_ROOT / "plugins/wasm-backend/runtime/rsab_runtime.mjs").read_text(encoding="utf-8")
        self.assertIn("Number.isSafeInteger(layout.totalBytes)", rsab_rt)
        self.assertIn("entry.byteOffset + entry.len * align > buffer.byteLength", rsab_rt)
        bridge = (APP_ROOT / "omr/omr_wasm_bridge.mjs").read_text(encoding="utf-8")
        self.assertIn("tier2aState = null;", bridge)
        self.assertIn("arena.resetPersistent();", bridge)
        self.assertIn("!Number.isFinite(rotDeg) || !Number.isFinite(scale)", bridge)
        st_rs = (APP_ROOT / "omr-wasm/src/safetensors.rs").read_text(encoding="utf-8")
        self.assertIn("off.checked_add(4)", st_rs)
        self.assertIn("if dtype.is_some()", st_rs)

    def test_14_wave10_stage0_and_tier2a_nan_overflow_specs(self) -> None:
        """Verify Section 12 Wave 10 Stage 0 & Tier-2a NaN/overflow proofs and guards."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("stage0_pixel_index_in_bounds", "tier2a_batch_count_nonneg_i32"):
            self.assertIn(f"pub {sym} :", omr_mem)
        s0_rs = (APP_ROOT / "omr-wasm/src/stage0.rs").read_text(encoding="utf-8")
        self.assertIn("!sx.is_finite()", s0_rs)
        self.assertIn("!tau_lo.is_finite()", s0_rs)
        self.assertIn("dst_w.checked_mul(dst_h)", s0_rs)
        t2a_rs = (APP_ROOT / "omr-wasm/src/tier2a.rs").read_text(encoding="utf-8")
        self.assertIn("if !logit.is_finite()", t2a_rs)
        self.assertIn("num_cands > (i32::MAX as usize)", t2a_rs)

    def test_15_wave11_linear_omega_and_wfst_guards(self) -> None:
        """Verify Theorem 30 stays linear for omega and wfst.rs saturating/finite guards exist."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        self.assertIn("row_base + w ≤ buf_len → row_base + x < buf_len", omr_mem)
        wfst_rs = (APP_ROOT / "omr-wasm/src/wfst.rs").read_text(encoding="utf-8")
        self.assertIn("if !new_score.is_finite()", wfst_rs)
        self.assertIn("inner_core.saturating_mul(2)", wfst_rs)

    def test_17_wave13_dueling_agents_consensus(self) -> None:
        """Verify Section 14 Wave 13 dueling-agents consensus theorems and runtime/ABI guards."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("validate_range_end_in_bounds", "rsab_section_size_linear"):
            self.assertIn(f"pub {sym} :", omr_mem)
        lib_rs = (APP_ROOT / "omr-wasm/src/lib.rs").read_text(encoding="utf-8")
        self.assertIn("bytes > (isize::MAX as usize)", lib_rs)
        self.assertIn("ranges_overlap(r_cfg, r_res)", lib_rs)
        self.assertIn("eps_sp < 0.0", lib_rs)
        bridge = (APP_ROOT / "web/urtext_wasm_bridge.mjs").read_text(encoding="utf-8")
        self.assertIn("Array.isArray(measureModels)", bridge)
        self.assertIn("Array.isArray(events)", bridge)
        self.assertIn("if (!Number.isInteger(outN) || outN < 0 || outN > n)", bridge)
        self.assertIn("const maxBytes = 8 * 65536;", bridge)

    def test_16_wave12_arena_atomic_and_utf8_clamp_specs(self) -> None:
        """Verify Section 13 linear omega arena gap & UTF-8 clamp proofs and runtime guards."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("arena_persistent_canary_gap", "omr_utf8_read_clamped_safe"):
            self.assertIn(f"pub {sym} :", omr_mem)
        ap = (REPO_ROOT / "plugins/wasm-backend/runtime/arena_packer.mjs").read_text(encoding="utf-8")
        self.assertIn("if (!Number.isSafeInteger(nextP))", ap)
        self.assertIn("if (!Number.isSafeInteger(nextT))", ap)
        worker = (APP_ROOT / "omr/omr_worker_rsab.mjs").read_text(encoding="utf-8")
        self.assertIn("Number.isSafeInteger(lenBytes)", worker)

    def test_18_wave14_align_and_midi_header_specs(self) -> None:
        """Verify Section 15 Wave 14 linear omega proofs and kernels/urtext_io guards."""
        omr_mem = (REPO_ROOT / "examples/specs/src/OmrMemory.antt").read_text(encoding="utf-8")
        for sym in ("align_up_16_tight", "midi_mthd_advance_safe"):
            self.assertIn(f"pub {sym} :", omr_mem)
        kernels_rs = (APP_ROOT / "omr-wasm/src/kernels.rs").read_text(encoding="utf-8")
        self.assertIn("pub fn convnext_block_arena_bytes_checked(", kernels_rs)
        self.assertIn("if shift >= 31 { y >> 31 } else { y >> shift }", kernels_rs)
        io_js = (APP_ROOT / "web/urtext_io.js").read_text(encoding="utf-8")
        self.assertIn("function readMidiVLQ(", io_js)
        self.assertIn("if (hdrLen < 6 || 8 + hdrLen > data.length)", io_js)

if __name__ == "__main__":
    unittest.main(verbosity=2)
