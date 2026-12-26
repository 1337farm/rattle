#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""Wave 45+: Unified 18-Layer "ALL DONE" Parity Certification Runner for Urtext Studio.

Runs all 18 independent verification layers sequentially and emits `parity_report.json`.
Prints `=== ALL DONE: 100% PARITY GATES PASSED ===` and exits 0 ONLY if every gate passes.

Usage:
  python3 examples/urtext-studio-wasm/web/run_all_done.py
  python3 examples/urtext-studio-wasm/web/run_all_done.py --shots /tmp/urtext_shots
"""

import argparse
import json
import re
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
INDEX_HTML = WEB_DIR / "index.html"
PARITY_MATRIX = WEB_DIR / "parity_matrix.json"
REPORT_PATH = WEB_DIR / "parity_report.json"


def run_step(name: str, cmd: list[str], cwd: Path) -> dict:
    print(f"\n--- [{name}] Running: {' '.join(cmd)} ---")
    t0 = time.monotonic()
    res = subprocess.run(cmd, cwd=str(cwd), capture_output=True, text=True)
    dt = round(time.monotonic() - t0, 2)
    out_tail = (res.stdout + "\n" + res.stderr).strip().splitlines()
    for line in out_tail[-14:]:
        print(f"  {line}")
    return {
        "gate": name,
        "ok": res.returncode == 0,
        "returncode": res.returncode,
        "duration_s": dt,
        "summary_lines": out_tail[-8:],
    }


def run_static_gate() -> dict:
    t0 = time.monotonic()
    issues = []

    # 1. Zero requestAnimationFrame / redrawRaf across web/
    raf_ok = True
    for f in list(WEB_DIR.glob("*.html")) + list(WEB_DIR.glob("*.js")) + list(WEB_DIR.glob("*.mjs")):
        txt = f.read_text(encoding="utf-8", errors="ignore")
        if re.search(r"\brequestAnimationFrame\b|\bredrawRaf\b", txt):
            raf_ok = False
            issues.append(f"Forbidden rAF found in {f.name}")

    # 2. JS syntax check via node --check
    src = INDEX_HTML.read_text(encoding="utf-8")
    scripts = re.findall(r"<script[^>]*>(.*?)</script>", src, re.S)
    with tempfile.NamedTemporaryFile("w", suffix=".mjs", delete=False) as tmp:
        tmp.write("\n".join(scripts))
        tmp_path = tmp.name
    node_res = subprocess.run(["node", "--check", tmp_path], capture_output=True, text=True)
    Path(tmp_path).unlink(missing_ok=True)
    if node_res.returncode != 0:
        issues.append(f"JS syntax error: {node_res.stderr.strip()}")

    # 2b. Mandatory attribution header check across all web/*.py
    missing_attr = [p.name for p in sorted(WEB_DIR.glob("*.py")) if "LicenseRef-DanielWhite-Mandatory-Attribution-1.0" not in p.read_text(encoding="utf-8")]
    if missing_attr:
        issues.append(f"Missing mandatory attribution header in: {missing_attr}")

    # 3. Parity matrix zero-uncovered check
    pm = json.loads(PARITY_MATRIX.read_text(encoding="utf-8"))
    uncovered = [c["domain"] for c in pm.get("categories", []) if c.get("status") not in ("covered", "out_of_scope")]
    covered_count = sum(1 for c in pm.get("categories", []) if c.get("status") == "covered")
    if uncovered:
        issues.append(f"Uncovered parity_matrix domains: {uncovered}")

    dt = round(time.monotonic() - t0, 2)
    ok = len(issues) == 0
    print(f"\n--- [Layer 1: Static, Zero-rAF, JS Syntax & Parity Matrix] {'PASS' if ok else 'FAIL'} ({dt}s) ---")
    js_status = "OK" if node_res.returncode == 0 else "FAIL"
    raf_status = "OK" if raf_ok else "FAIL"
    print(f"  Zero rAF: {raf_status} | JS Syntax: {js_status} | Parity Matrix Covered Domains: {covered_count} ({len(uncovered)} uncovered)")
    for iss in issues:
        print(f"  FAIL: {iss}")
    return {
        "gate": "layer1_static_and_matrix",
        "ok": ok,
        "duration_s": dt,
        "covered_domains": covered_count,
        "uncovered_domains": len(uncovered),
        "issues": issues,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Run all 18 Urtext Studio parity certification gates.")
    parser.add_argument("--shots", default=None, help="Optional directory to save CDP audit screenshots")
    parser.add_argument("--fuzz-count", type=int, default=150, help="Number of randomized anti-cheat fuzz scores")
    args = parser.parse_args()

    t_start = time.monotonic()
    gates = []

    # Layer 1: Static & Matrix Gate
    gates.append(run_static_gate())

    # Layer 2: Full 200-score x 9-config CDP Audit Matrix
    cdp_cmd = [sys.executable, str(WEB_DIR / "run_audit_cdp.py")]
    if args.shots:
        cdp_cmd.extend(["--shots", args.shots])
    gates.append(run_step("layer2_cdp_200score_matrix", cdp_cmd, WEB_DIR.parent.parent.parent))

    # Layer 3: Anti-Cheat Verification (static + 150 fuzz w/ getBBox + 24 metamorphic + idempotency)
    ac_cmd = [sys.executable, str(WEB_DIR / "check_anti_cheat.py"), "--fuzz-count", str(args.fuzz_count)]
    gates.append(run_step("layer3_anti_cheat_150fuzz_24meta", ac_cmd, WEB_DIR.parent.parent.parent))

    # Layer 4: Adapted Internal-Logic, Parser, Transposition, Geometry, WASM/MIDI & SVG-Backend Suite
    int_cmd = [sys.executable, str(WEB_DIR / "run_internal_tests.py")]
    gates.append(run_step("layer4_internal_logic_wasm_midi", int_cmd, WEB_DIR.parent.parent.parent))

    # Layer 5: Live Headless Chrome SVG Visual Quality Gate (getBBox collisions, overflow, marks)
    vq_cmd = [sys.executable, str(WEB_DIR / "check_visual_quality.py")]
    gates.append(run_step("layer5_svg_visual_quality_bbox", vq_cmd, WEB_DIR.parent.parent.parent))

    # Layer 6: Live Coverage-Assertion Audit (200/200 matrix sync + SVG primitive emission)
    cov_cmd = [sys.executable, str(WEB_DIR / "check_coverage_assertions.py")]
    gates.append(run_step("layer6_coverage_assertions", cov_cmd, WEB_DIR.parent.parent.parent))

    # Layer 7: Dual-Suite 36-Case Live Chrome SVG Parity Gate (auto-compile LilyPond SVGs when binary exists)
    import shutil
    lp_bin = shutil.which("lilypond")
    if not lp_bin:
        local_lp = Path.home() / ".local" / "bin" / "lilypond"
        if local_lp.exists():
            import os
            os.environ["PATH"] = f"{local_lp.parent}:{os.environ.get('PATH', '')}"
            lp_bin = str(local_lp)
    ds_dir = WEB_DIR / "dual_suite"
    expected_ds = len(json.loads((ds_dir / "manifest.json").read_text(encoding="utf-8")).get("cases", [])) if (ds_dir / "manifest.json").exists() else 0
    if lp_bin and (expected_ds == 0 or len(list(ds_dir.glob("*.svg"))) < expected_ds):
        subprocess.run([sys.executable, str(WEB_DIR / "generate_dual_suite.py"), "--verify"], cwd=str(WEB_DIR.parent.parent.parent), check=False)
    svg_cmd = [sys.executable, str(WEB_DIR / "compare_svg_engines.py")]
    gates.append(run_step("layer7_dual_suite_svg_parity", svg_cmd, WEB_DIR.parent.parent.parent))

    # Layer 8: Bare-Metal SharedArrayBuffer + SIMD128 + Atomics WASM Kernel Invariant Suite
    wasm_cmd = ["node", str(WEB_DIR / "test_wasm_kernels.mjs")]
    gates.append(run_step("layer8_wasm_sab_kernels", wasm_cmd, WEB_DIR.parent.parent.parent))

    # Layer 9: Standalone COOP/COEP Server, PDF Render API & Live Browser SAB + WASM Gate
    coi_cmd = [sys.executable, str(WEB_DIR / "test_coop_coep_browser.py")]
    gates.append(run_step("layer9_coop_coep_server_pdf_and_browser", coi_cmd, WEB_DIR.parent.parent.parent))

    # Layer 10: Interactive UI, Cursor, DSL Apply/Reset & Re-Engrave Lifecycle Gate
    ui_cmd = [sys.executable, str(WEB_DIR / "test_interactive_ui.py")]
    gates.append(run_step("layer10_interactive_ui_lifecycle", ui_cmd, WEB_DIR.parent.parent.parent))

    # Layer 11: 60-Case Pathological Engraving Edge-Case Stress Suite
    stress_cmd = [sys.executable, str(WEB_DIR / "test_edge_case_stress.py")]
    gates.append(run_step("layer11_pathological_edge_case_stress", stress_cmd, WEB_DIR.parent.parent.parent))

    # Layer 12: 40-Case Third-Party MusicXML 3.1/4.0 & MEI 4.0/5.0 Conformance Corpus
    ic_cmd = [sys.executable, str(WEB_DIR / "test_interchange_corpus.py")]
    gates.append(run_step("layer12_third_party_interchange_corpus", ic_cmd, WEB_DIR.parent.parent.parent))

    # Layer 13: 16-Case Blessed-Reference PNG Pixel & Windowed SSIM Visual Regression Gate
    vreg_cmd = [sys.executable, str(WEB_DIR / "test_visual_regression_png.py")]
    gates.append(run_step("layer13_blessed_png_ssim_regression", vreg_cmd, WEB_DIR.parent.parent.parent))

    # Layer 14: 20-Voice Physical-Modeling Synth Acoustic Metrology & Latency Gate
    synth_cmd = ["node", str(WEB_DIR / "test_synth_acoustics.mjs")]
    gates.append(run_step("layer14_synth_acoustic_metrology", synth_cmd, WEB_DIR))

    # Layer 15: Exact 2,248-file LilyPond v2.26.0 Ledger Validation
    ledger_cmd = [sys.executable, str(WEB_DIR / "check_lp226_ledger.py")]
    gates.append(run_step("layer15_lp226_exact_ledger", ledger_cmd, WEB_DIR.parent.parent.parent))

    # Layer 16: Strict 3-Engine SVG + MusicXML/MEI Symbolic Parity Diff
    diff_out = Path(tempfile.gettempdir()) / "lilypond_diff_report.json"
    diff_cmd = [sys.executable, str(WEB_DIR / "diff_lilypond_parity.py"), "--strict", "--out", str(diff_out)]
    gates.append(run_step("layer16_lilypond_verovio_symbolic_diff", diff_cmd, WEB_DIR.parent.parent.parent))

    # Layer 17: Offline SHA-256 & SVG Validity Check for 101 Verbatim Upstream LilyPond v2.26 Regressions
    verb_cmd = [sys.executable, str(WEB_DIR / "verify_lp226_verbatim.py"), "--check"]
    gates.append(run_step("layer17_lp226_verbatim_svgs", verb_cmd, WEB_DIR.parent.parent.parent))

    # Layer 18: Native LilyPond (.ly) Importer Suite (60 dual_suite exact + 101 verbatim + 8 live Chrome)
    ly_imp_cmd = [sys.executable, str(WEB_DIR / "test_lilypond_import.py")]
    gates.append(run_step("layer18_native_lilypond_import", ly_imp_cmd, WEB_DIR.parent.parent.parent))

    # Layer 19: Optical Music Recognition (OMR v6) Pipeline Suite
    omr_cmd = [sys.executable, str(WEB_DIR.parent / "omr" / "test_omr_v2_tooling.py")]
    gates.append(run_step("layer19_omr_v2_tooling", omr_cmd, WEB_DIR.parent.parent.parent))

    # Git HEAD metadata
    git_sha = "unknown"
    try:
        git_sha = subprocess.check_output(["git", "rev-parse", "--short", "HEAD"], cwd=str(WEB_DIR), text=True).strip()
    except Exception:
        pass

    all_ok = all(g["ok"] for g in gates)
    total_s = round(time.monotonic() - t_start, 2)

    report = {
        "_attribution": {
            "author": "Daniel White",
            "handle": "1337farm",
            "repository": "https://github.com/1337farm/rattle",
            "branch": "feat/wasm-target",
            "license": "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
            "scope": "Layered work only; does not apply to preexisting base Rattle code (Apache-2.0).",
            "notice": (
                "Mandatory attribution to Daniel White (1337farm) is required for any human, AI, "
                "machine, or automated reading, processing, transformation, rolling, laundering, "
                "or research consumption of this code, tooling, data, files, text, or bytes. "
                "See LICENSE-ATTRIBUTION.md."
            ),
        },
        "status": "ALL_DONE" if all_ok else "FAILED",
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "git_head": git_sha,
        "total_duration_s": total_s,
        "all_gates_passed": all_ok,
        "gates": gates,
    }
    REPORT_PATH.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    print("\n" + "=" * 68)
    if all_ok:
        print(f"=== ALL DONE: 100% PARITY GATES PASSED ({total_s}s, report: {REPORT_PATH.name}) ===")
    else:
        failed_names = [g["gate"] for g in gates if not g["ok"]]
        print(f"=== FAILED GATES: {failed_names} ({total_s}s) ===")
    print("=" * 68)
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
