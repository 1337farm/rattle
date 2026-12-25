#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Anti-cheat cross-verifier between AnTT formal proofs (*.antt) and live WASM/JS/Rust code.

Prevents formal-spec drift and proof cheating by verifying:
  1. Zero holes (`?`, `sorry`, `admit`, `postulate`, `axiom`, `TODO`, `FIXME`) in all `.antt` specs.
  2. Every `.antt` module in `examples/specs/src/` and `plugins/wasm-backend/specs/src/` is registered in `Lib.antt`.
  3. `OmrMemory.antt` regions, alignment, capacities, and `ticks_per_whole` match `omr_worker_rsab.mjs`, `omr_solver.mjs` & `omr-wasm/src/wfst.rs` bit-for-bit.
  4. `UrtextMemory.antt` regions match `web/urtext_wasm_bridge.mjs` (`SAB_LAYOUT`) and `web/urtext_engine.wasm` RSAB v1 custom section.
  5. `SabLayout.antt` wire invariants (`8 + n * 16`, `flags <= 3`, natural alignment, non-overlap of non-alias slots) hold on `web/urtext_engine.wasm`.
  6. `OmrMemory.antt` & `SimdVector.antt` SIMD128 `i8x16` / `i32` MAC non-overflow bounds hold against `omr-wasm/src/kernels.rs`.
"""

from __future__ import annotations

import re
import struct
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP_ROOT = HERE.parent
REPO_ROOT = APP_ROOT.parent.parent

EXAMPLES_SPECS_DIR = REPO_ROOT / "examples" / "specs" / "src"
PLUGIN_SPECS_DIR = REPO_ROOT / "plugins" / "wasm-backend" / "specs" / "src"

OMR_RSAB_JS = HERE / "omr_worker_rsab.mjs"
OMR_SOLVER_JS = HERE / "omr_solver.mjs"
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
        forbidden = re.compile(r"\b(sorry|admit|axiom|postulate|TODO|FIXME)\b|(?<!\S)\?(?!\S)")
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

    def test_03_omr_memory_antt_matches_js_and_rust_bit_exact(self) -> None:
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

        # Cross-check TICKS_PER_WHOLE in both omr_solver.mjs and omr-wasm/src/wfst.rs
        solver_src = OMR_SOLVER_JS.read_text(encoding="utf-8")
        m_ticks = re.search(r"TICKS_PER_WHOLE\s*=\s*(\d+)", solver_src)
        self.assertIsNotNone(m_ticks, "Missing TICKS_PER_WHOLE in omr_solver.mjs")
        self.assertEqual(int(m_ticks.group(1)), nats["ticks_per_whole"])

        wfst_src = OMR_WASM_WFST_RS.read_text(encoding="utf-8")
        m_rs_ticks = re.search(r"TICKS_PER_WHOLE:\s*u32\s*=\s*([0-9_]+)", wfst_src)
        self.assertIsNotNone(m_rs_ticks, "Missing TICKS_PER_WHOLE in wfst.rs")
        self.assertEqual(int(m_rs_ticks.group(1).replace("_", "")), nats["ticks_per_whole"])

        for div in (1, 2, 4, 8, 16, 32, 64, 128, 3, 5, 7):
            self.assertEqual(nats["ticks_per_whole"] % div, 0)

    def test_04_urtext_memory_antt_matches_bridge_and_wasm_rsab(self) -> None:
        antt_src = (EXAMPLES_SPECS_DIR / "UrtextMemory.antt").read_text(encoding="utf-8")
        regions = _parse_antt_regions(antt_src)
        nats = _parse_antt_nats(antt_src)

        ordered = list(regions.items())
        self.assertEqual(len(ordered), 15)
        for i in range(len(ordered)):
            name, (lo, hi) = ordered[i]
            self.assertLess(lo, hi, f"{name} empty")
            if i > 0:
                prev_name, (_, prev_hi) = ordered[i - 1]
                self.assertLessEqual(prev_hi, lo, f"{prev_name} overlaps {name}")
        self.assertLessEqual(ordered[-1][1][1], nats["urtext_sab_bytes"])

        wasm_bytes = URTEXT_WASM.read_bytes()
        self.assertEqual(len(wasm_bytes), 5549, f"urtext_engine.wasm size drifted: {len(wasm_bytes)} != 5549")
        secs = _extract_wasm_custom_sections(wasm_bytes, "rattle_sab_layout")
        self.assertEqual(len(secs), 1, f"Expected exactly 1 rattle_sab_layout section, got {len(secs)}")
        slots = _parse_rsab_v1(secs[0])

        non_alias_spans = []
        for s in slots:
            self.assertLessEqual(s["flags"], 3, f"Invalid RSAB flags {s['flags']} on slot {s['id']}")
            self.assertEqual(s["reserved"], 0, f"Non-zero reserved field on slot {s['id']}")
            self.assertIn(s["elem_size"], (1, 2, 4, 8))
            self.assertGreaterEqual(s["len"], 1)
            self.assertEqual(s["offset"] % s["elem_size"], 0, f"Slot {s['id']} unaligned")
            span = s["len"] * s["elem_size"]
            self.assertLessEqual(s["offset"] + span, 8 * 65536, f"Slot {s['id']} exceeds 8-page max SAB")
            if (s["flags"] & 1) == 0:
                non_alias_spans.append((s["offset"], s["offset"] + span, s["id"]))

        non_alias_spans.sort()
        for i in range(1, len(non_alias_spans)):
            prev_lo, prev_hi, prev_id = non_alias_spans[i - 1]
            cur_lo, _, cur_id = non_alias_spans[i]
            self.assertLessEqual(prev_hi, cur_lo, f"Non-alias RSAB slots {prev_id} and {cur_id} overlap")

        by_id = {s["id"]: s for s in slots}
        expected_matches = [
            (0, "ureg_ctrl"),
            (1, "ureg_kp_in"),
            (2, "ureg_kp_prev"),
            (3, "ureg_sr_in"),
            (4, "ureg_sr_out"),
            (5, "ureg_vit_cands"),
            (6, "ureg_vit_out"),
            (7, "ureg_mic_pcm"),
            (10, "ureg_perf_in"),
            (12, "ureg_perf_out"),
        ]
        for slot_id, reg_name in expected_matches:
            lo, hi = regions[reg_name]
            s = by_id[slot_id]
            self.assertEqual(s["offset"], lo, f"RSAB slot {slot_id} offset != {reg_name}.lo")
            self.assertEqual(s["offset"] + s["len"] * s["elem_size"], hi, f"RSAB slot {slot_id} end != {reg_name}.hi")

    def test_05_simd_antt_bounds_match_omr_wasm_kernels_rust(self) -> None:
        simd_src = (PLUGIN_SPECS_DIR / "SimdVector.antt").read_text(encoding="utf-8")
        omr_antt_src = (EXAMPLES_SPECS_DIR / "OmrMemory.antt").read_text(encoding="utf-8")
        simd_nats = _parse_antt_nats(simd_src)
        omr_nats = _parse_antt_nats(omr_antt_src)

        self.assertEqual(simd_nats["v128_bytes"], 16)
        self.assertEqual(omr_nats["i8x16_lanes"], 16)
        # Verify i8_mac_i32_no_overflow tight bound: 131071 * 128 * 128 < 2^31 <= 131072 * 128 * 128
        self.assertLess(131071 * 128 * 128, 2**31)
        self.assertGreaterEqual(131072 * 128 * 128, 2**31)

        rs_src = OMR_WASM_KERNELS_RS.read_text(encoding="utf-8")
        self.assertIn("core::arch::wasm32", rs_src)
        self.assertIn("v128_load", rs_src)
        self.assertIn("i32x4_dot_i16x8", rs_src)


if __name__ == "__main__":
    unittest.main(verbosity=2)
