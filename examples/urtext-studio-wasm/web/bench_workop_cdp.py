#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 95: Clock-Free Deterministic WorkOp CDP Benchmark & Isolated-Process Runner.

Launches fresh headless Chrome processes against `file://.../index.html` with
`--allow-file-access-from-files`, collects clock-free integer counters from CDP
`Performance.getMetrics()` before and after `runEngraverAudit()`, and maps them
directly into the shared 96-byte `WorkOp` schema (`vectrafw-tesseraslice` &
`1337farm/rattle` convention):
  - `alloc_bytes`: max(0, JSHeapUsedSize delta)
  - `domain[0]`: RecalcStyleCount delta
  - `domain[1]`: LayoutCount delta
  - `domain[2]`: Nodes delta
  - `domain[3]`: JSEventListeners delta
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402


def get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=1.5) as resp:
                for tab in json.loads(resp.read().decode("utf-8")):
                    if tab.get("type") == "page" and tab.get("webSocketDebuggerUrl"):
                        return tab["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.12)
    raise RuntimeError(f"Could not acquire CDP WebSocket URL on port {port}")


def metrics_map(cdp: SimpleCDP) -> dict[str, float]:
    res = cdp.call("Performance.getMetrics")
    return {m["name"]: m["value"] for m in res.get("metrics", [])}


def run_isolated_round(chrome: str, port: int) -> dict:
    index_url = f"file://{HERE / 'index.html'}"
    with tempfile.TemporaryDirectory(prefix="urtext_workop_", ignore_cleanup_errors=True) as prof:
        cmd = [
            chrome,
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--allow-file-access-from-files",
            f"--remote-debugging-port={port}",
            f"--user-data-dir={prof}",
            index_url,
        ]
        proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            ws_url = get_ws_url(port)
            cdp = SimpleCDP(ws_url)
            cdp.call("Runtime.enable")
            cdp.call("Performance.enable")

            # Wait for runEngraverAudit to be defined
            deadline = time.time() + 10.0
            while time.time() < deadline:
                chk = cdp.call(
                    "Runtime.evaluate",
                    {"expression": "Boolean(window.__urtextAudit && typeof window.__urtextAudit.runEngraverAudit === 'function')", "returnByValue": True},
                )
                if chk.get("result", {}).get("value") is True:
                    break
                time.sleep(0.1)

            pre = metrics_map(cdp)
            ev = cdp.call(
                "Runtime.evaluate",
                {
                    "expression": (
                        "(() => { "
                        "const _orig = document.createElementNS.bind(document); "
                        "const _tags = Object.create(null); let _ops = 0; "
                        "document.createElementNS = (ns, tag) => { _ops++; _tags[tag] = (_tags[tag] || 0) + 1; return _orig(ns, tag); }; "
                        "const r = window.__urtextAudit.runEngraverAudit(); "
                        "document.createElementNS = _orig; "
                        "return { passed: r.passedRuns, total: r.totalRuns, elapsedMs: r.elapsedMs, domAllocOps: _ops, domTags: _tags }; })()"
                    ),
                    "returnByValue": True,
                },
            )
            post = metrics_map(cdp)
            val = ev.get("result", {}).get("value") or {}
            cdp.close()

            recalc_delta = int(post.get("RecalcStyleCount", 0) - pre.get("RecalcStyleCount", 0))
            layout_delta = int(post.get("LayoutCount", 0) - pre.get("LayoutCount", 0))
            nodes_delta = int(post.get("Nodes", 0) - pre.get("Nodes", 0))
            listeners_delta = int(post.get("JSEventListeners", 0) - pre.get("JSEventListeners", 0))
            heap_delta = max(0, int(post.get("JSHeapUsedSize", 0) - pre.get("JSHeapUsedSize", 0)))

            if not val.get("total"):
                raise RuntimeError(f"runEngraverAudit returned invalid result: {val!r}")
            return {
                "passed": val.get("passed", 0),
                "total": val.get("total", 0),
                "elapsedMs": float(val.get("elapsedMs", 0.0)),
                "work_op_dom": {
                    "alloc_ops": int(val.get("domAllocOps", 0)),
                    "alloc_bytes": heap_delta,
                    "domain": [recalc_delta, layout_delta, nodes_delta, listeners_delta],
                    "tags": val.get("domTags", {}),
                },
                "raw_post": {
                    "RecalcStyleCount": int(post.get("RecalcStyleCount", 0)),
                    "LayoutCount": int(post.get("LayoutCount", 0)),
                    "Nodes": int(post.get("Nodes", 0)),
                    "JSEventListeners": int(post.get("JSEventListeners", 0)),
                },
            }
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def main() -> int:
    parser = argparse.ArgumentParser(description="Isolated-process CDP WorkOp benchmark for Urtext Studio.")
    parser.add_argument("--rounds", type=int, default=3, help="Number of isolated Chrome rounds (default: 3)")
    parser.add_argument("--base-port", type=int, default=9340, help="Starting CDP port")
    parser.add_argument("--json", default=None, help="Optional JSON output file")
    args = parser.parse_args()

    chrome = find_chrome()
    rounds = []
    for idx in range(args.rounds):
        r = run_isolated_round(chrome, args.base_port + idx)
        rounds.append(r)
        d = r["work_op_dom"]["domain"]
        rate = (r["total"] / (r["elapsedMs"] / 1000.0)) if r["elapsedMs"] > 0 else 0.0
        print(
            f"  round {idx + 1}/{args.rounds}: {r['passed']}/{r['total']} "
            f"({r['elapsedMs']:.1f} ms, {rate:.0f}/s) | "
            f"WorkOp.dom[ops={r['work_op_dom']['alloc_ops']} recalc={d[0]} layout={d[1]} nodes={d[2]:+d} listeners={d[3]:+d}] "
            f"heap_delta={r['work_op_dom']['alloc_bytes']} B"
        )

    med_ms = statistics.median(r["elapsedMs"] for r in rounds)
    med_recalc = int(statistics.median(r["work_op_dom"]["domain"][0] for r in rounds))
    med_layout = int(statistics.median(r["work_op_dom"]["domain"][1] for r in rounds))
    med_nodes = int(statistics.median(r["work_op_dom"]["domain"][2] for r in rounds))
    med_listeners = int(statistics.median(r["work_op_dom"]["domain"][3] for r in rounds))
    med_ops = int(statistics.median(r["work_op_dom"]["alloc_ops"] for r in rounds))
    med_heap = int(statistics.median(r["work_op_dom"]["alloc_bytes"] for r in rounds))
    total = rounds[0]["total"]
    med_rate = (total / (med_ms / 1000.0)) if med_ms > 0 else 0.0

    summary = {
        "schema": "urtext.workop_cdp_bench.v1",
        "rounds": args.rounds,
        "tests_total": total,
        "median_elapsed_ms": round(med_ms, 2),
        "median_tests_per_sec": round(med_rate, 1),
        "median_work_op_dom": {
            "alloc_ops": med_ops,
            "alloc_bytes": med_heap,
            "domain": [med_recalc, med_layout, med_nodes, med_listeners],
            "domain_labels": ["RecalcStyleCount", "LayoutCount", "Nodes", "JSEventListeners"],
        },
        "all_rounds": rounds,
    }
    print(
        f"MEDIAN ({args.rounds} isolated rounds): {med_ms:.1f} ms ({med_rate:.0f}/s) | "
        f"WorkOp.dom[ops={med_ops} recalc={med_recalc} layout={med_layout} nodes={med_nodes:+d} listeners={med_listeners:+d}] "
        f"heap_delta={med_heap} B"
    )
    if args.json:
        Path(args.json).write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
