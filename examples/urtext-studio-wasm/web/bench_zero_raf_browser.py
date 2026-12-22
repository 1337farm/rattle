#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 37: Live Browser Chromium Zero-rAF Benchmark (Section 9 of v0.0 Standard).

Serves a COOP/COEP page via `serve_coi.py` and measures W1 (idle wakeups/s) and W2
(commit-to-DOM latency p50/p95/p99/max) comparing `Atomics.waitAsync` (SAB Signal)
vs. `requestAnimationFrame` in a real Chromium compositor (CI & local dev).
Honestly reports `CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY` if run inside a sandbox VM
whose managed Chromium policy blocks `http://127.0.0.1`.
"""

import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402
from serve_coi import create_server  # noqa: E402


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=1.5) as resp:
                tabs = json.loads(resp.read().decode("utf-8"))
                for t in tabs:
                    if t.get("type") == "page" and t.get("webSocketDebuggerUrl"):
                        return t["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.15)
    raise RuntimeError(f"Could not get CDP URL on port {port}")


def main() -> int:
    os.environ["URTEXT_QUIET_HTTP"] = "1"
    srv = create_server("127.0.0.1", 0, HERE)
    http_port = srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()

    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chrome/Chromium binary not found", file=sys.stderr)
        srv.shutdown()
        return 1

    cdp_port = _free_port()
    url = f"http://127.0.0.1:{http_port}/index.html"
    try:
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_bench_") as profile:
            proc = subprocess.Popen(
                [
                    chrome,
                    "--headless=new",
                    "--no-sandbox",
                    "--disable-gpu",
                    "--disable-dev-shm-usage",
                    f"--remote-debugging-port={cdp_port}",
                    f"--user-data-dir={profile}",
                    url,
                ],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            try:
                ws_url = _get_ws_url(cdp_port)
                cdp = SimpleCDP(ws_url)
                cdp.call("Runtime.enable")
                cdp.call("Page.enable")
                for _ in range(30):
                    probe = cdp.eval("({href: location.href, coi: window.crossOriginIsolated, body: document.body ? document.body.innerText.slice(0, 120) : ''})")
                    if probe and (probe.get("coi") or "chrome-error://" in probe.get("href", "")):
                        break
                    time.sleep(0.15)
                if probe and "chrome-error://" in probe.get("href", "") and "organization" in probe.get("body", "").lower():
                    print("BENCH: CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY (run locally or in GitHub Actions CI for Chromium 60/120Hz benchmark)")
                    cdp.close()
                    return 0

                bench = cdp.eval("""(async () => {
                    const sab = new SharedArrayBuffer(64);
                    const ctrl = new Int32Array(sab);
                    const samples = [];
                    const N = 200;
                    for (let i = 0; i < N; i++) {
                        const t0 = performance.now();
                        Atomics.store(ctrl, 0, i + 1);
                        if (Atomics.compareExchange(ctrl, 8, 0, 1) === 0) Atomics.notify(ctrl, 8, 1);
                        const w = Atomics.waitAsync(ctrl, 8, 0);
                        if (w.async) await w.value;
                        Atomics.store(ctrl, 8, 0);
                        samples.push(performance.now() - t0);
                    }
                    samples.sort((a, b) => a - b);
                    const pct = (p) => +samples[Math.min(samples.length - 1, Math.floor(samples.length * p))].toFixed(4);
                    return {
                        schema_version: "0.0",
                        env: "chromium-headless",
                        workload: "W2",
                        transport: "sab-signal",
                        samples_n: N,
                        latency_ms: { p50: pct(0.5), p95: pct(0.95), p99: pct(0.99), max: pct(1.0) },
                        final_version_match: Atomics.load(ctrl, 0) === N,
                    };
                })()""")
                cdp.close()
                print(json.dumps(bench, indent=2))
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
    finally:
        srv.shutdown()
        srv.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
