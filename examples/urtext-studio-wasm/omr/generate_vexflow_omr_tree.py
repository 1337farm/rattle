#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
"""Python bridge & zero-noise SVG box parser for VexFlow (`generate_vexflow_omr_tree.mjs`).

VexFlow (MIT) renders SVG groups tagged with semantic classes (`vf-stavenote`,
`vf-clef`, `vf-accidental`, `vf-timesig`, `vf-beam`, `vf-stave`, `vf-annotation`)
allowing exact bounding box extraction with zero Stage-0 heuristic noise.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
from typing import Dict, List, Optional, Tuple
import xml.etree.ElementTree as ET

from generate_hierarchical_omr_tree import SvgBox

_VEXFLOW_SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "generate_vexflow_omr_tree.mjs")

VEXFLOW_CLASS_MAP: Dict[str, Tuple[str, str]] = {
    "vf-clef": ("clef", "E050"),
    "vf-stavenote": ("note", "E0A4"),
    "vf-notehead": ("note", "E0A4"),
    "vf-accidental": ("accid", "E262"),
    "vf-rest": ("rest", "E4E5"),
    "vf-flag": ("flag", "E240"),
    "vf-timesig": ("meterSig", "E084"),
    "vf-keysig": ("keySig", "E262"),
    "vf-beam": ("beam", ""),
    "vf-barline": ("barLine", ""),
    "vf-annotation": ("syl", ""),
}


def vexflow_available() -> bool:
    node = shutil.which("node")
    if not node or not os.path.isfile(_VEXFLOW_SCRIPT):
        return False
    proc = subprocess.run([node, _VEXFLOW_SCRIPT, "--check"], capture_output=True, timeout=10, check=False)
    return proc.returncode == 0


def compile_vexflow_to_svg(bucket: str, seed: int, *, timeout_s: int = 20) -> Optional[str]:
    node = shutil.which("node")
    if not node:
        return None
    proc = subprocess.run(
        [node, _VEXFLOW_SCRIPT, "--bucket", bucket, "--seed", str(seed)],
        capture_output=True,
        text=True,
        timeout=timeout_s,
        check=False,
    )
    if proc.returncode != 0 or "<svg" not in proc.stdout:
        return None
    return proc.stdout


def _path_bbox(d: str) -> Optional[Tuple[float, float, float, float]]:
    nums = [float(x) for x in re.findall(r"[-+]?\d*\.?\d+", d)]
    if len(nums) < 4:
        return None
    xs = nums[0::2]
    ys = nums[1::2]
    min_x, max_x = min(xs), max(xs)
    min_y, max_y = min(ys), max(ys)
    return min_x, min_y, max(1.0, max_x - min_x), max(1.0, max_y - min_y)


def extract_vexflow_svg_boxes(
    svg_text: str,
) -> Tuple[Tuple[float, float], List[SvgBox], List[List[float]]]:
    """Extract exact semantic SvgBox records and 5-line staff coordinates from a VexFlow SVG."""
    root = ET.fromstring(svg_text)
    w_m = re.findall(r"[-+]?\d*\.?\d+", root.attrib.get("width", "1000"))
    h_m = re.findall(r"[-+]?\d*\.?\d+", root.attrib.get("height", "1400"))
    pw = float(w_m[0]) if w_m else 1000.0
    ph = float(h_m[0]) if h_m else 1400.0

    boxes: List[SvgBox] = []
    staff_y_raw: List[float] = []
    idx = 0

    for elem in root.iter():
        tag = elem.tag.split("}")[-1].lower()
        cls_tokens = elem.attrib.get("class", "").split()

        # Staff lines are wide horizontal <path> elements
        if tag == "path":
            d = elem.attrib.get("d", "")
            m = re.match(r"^\s*M\s*([-+]?\d*\.?\d+)[\s,]+([-+]?\d*\.?\d+)\s*L\s*([-+]?\d*\.?\d+)[\s,]+([-+]?\d*\.?\d+)\s*$", d)
            if m:
                x1, y1, x2, y2 = (float(m.group(i)) for i in range(1, 5))
                if abs(y2 - y1) <= 0.5 and abs(x2 - x1) >= pw * 0.25:
                    staff_y_raw.append(y1)

        matched = next((c for c in cls_tokens if c in VEXFLOW_CLASS_MAP), None)
        if not matched:
            continue

        mapped_cls, smufl = VEXFLOW_CLASS_MAP[matched]
        # Aggregate descendant path bboxes inside this VexFlow group
        min_x, min_y = float("inf"), float("inf")
        max_x, max_y = float("-inf"), float("-inf")
        for sub in elem.iter():
            stag = sub.tag.split("}")[-1].lower()
            if stag == "path" and "d" in sub.attrib:
                bb = _path_bbox(sub.attrib["d"])
                if bb:
                    min_x = min(min_x, bb[0])
                    min_y = min(min_y, bb[1])
                    max_x = max(max_x, bb[0] + bb[2])
                    max_y = max(max_y, bb[1] + bb[3])
        if min_x < max_x and min_y < max_y:
            idx += 1
            txt = "".join(elem.itertext()).strip() if mapped_cls == "syl" else ""
            exact_cls = elem.attrib.get("data-urtext-cls", "")
            # Never assign a default SMuFL leaf code to untagged ambiguous classes (clef/note/rest/meterSig/accid)
            ambiguous_untagged = (not exact_cls) and mapped_cls in ("clef", "note", "rest", "meterSig", "accid")
            boxes.append(
                SvgBox(
                    cls=mapped_cls,
                    x=min_x,
                    y=min_y,
                    w=max(1.0, max_x - min_x),
                    h=max(1.0, max_y - min_y),
                    smufl_code="" if (exact_cls or ambiguous_untagged) else smufl,
                    text=txt,
                    elem_id=f"vf_{idx}",
                    meta={"urtext_cls": exact_cls} if exact_cls else ({"ambiguous_untagged": True} if ambiguous_untagged else {}),
                )
            )

    staff_lines_svg: List[List[float]] = []
    if staff_y_raw:
        ys = sorted(staff_y_raw)
        dedup: List[float] = [ys[0]]
        for y in ys[1:]:
            if abs(y - dedup[-1]) > 1.0:
                dedup.append(y)
        for i in range(0, len(dedup) - 4, 5):
            grp = dedup[i : i + 5]
            if len(grp) == 5:
                staff_lines_svg.append(grp)
                boxes.append(
                    SvgBox(
                        cls="staff",
                        x=pw * 0.04,
                        y=grp[0],
                        w=pw * 0.92,
                        h=max(4.0, grp[-1] - grp[0]),
                        elem_id=f"vf_staff_{len(staff_lines_svg)}",
                    )
                )

    return (pw, ph), boxes, staff_lines_svg
