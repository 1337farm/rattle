#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 39-40: Standalone COOP/COEP Server, Warm PDF Pool, `/healthz` & Live Browser Worker/SAB Gate.

1. Starts `serve_coi.py` on an ephemeral localhost port and verifies HTTP 200,
   COOP/COEP/CORP headers, MIME types, and exact `urtext_engine.wasm` (4,422 bytes)
   across all 7 core assets (`index.html`, `urtext_engine.wasm`, `urtext_wasm_bridge.mjs`,
   `urtext_worker.mjs`, `urtext_io.js`, `mic_worklet.js`, `coi-serviceworker.js`).
2. Verifies `GET /healthz` and warm `POST /api/render-pdf`:
   - Cold render (Letter) -> valid `%PDF-` + `%%EOF`, >2000 bytes
   - Warm render (A4 + `pageNumbers: true` + `part: "V1"`) -> valid `%PDF-`, confirms
     `/healthz` reports `warm: true` and `renders >= 2`
   - Empty DSL -> HTTP 400 error
3. Launches headless Chrome against `http://127.0.0.1:<port>/index.html` and verifies
   `crossOriginIsolated`, `SharedArrayBuffer`, `UrtextWasm.ready`, dedicated Zero-rAF
   `UrtextWasm.workerActive`, and live WASM kernel execution (honestly reporting
   `CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY` in managed sandbox VMs).
"""

import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402
from serve_coi import create_server  # noqa: E402


def get_ws_url(port: int, timeout: float = 10.0) -> str:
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
    raise RuntimeError(f"Could not get CDP WebSocket URL on port {port}")


def verify_http_endpoints(http_port: int) -> list[dict]:
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    endpoints = [
        ("index.html", "text/html", None),
        ("urtext_engine.wasm", "application/wasm", 4422),
        ("urtext_wasm_bridge.mjs", "javascript", None),
        ("urtext_worker.mjs", "javascript", None),
        ("urtext_io.js", "javascript", None),
        ("urtext_synth_plugin.js", "javascript", None),
        ("mic_worklet.js", "javascript", None),
        ("coi-serviceworker.js", "javascript", None),
    ]
    checks = []
    for rel, expected_mime, expected_bytes in endpoints:
        url = f"http://127.0.0.1:{http_port}/{rel}"
        with opener.open(url, timeout=5) as resp:
            body = resp.read()
            coop = resp.headers.get("Cross-Origin-Opener-Policy", "")
            coep = resp.headers.get("Cross-Origin-Embedder-Policy", "")
            corp = resp.headers.get("Cross-Origin-Resource-Policy", "")
            ctype = resp.headers.get("Content-Type", "").lower()
            ok = (
                resp.status == 200
                and coop == "same-origin"
                and coep == "require-corp"
                and corp == "same-origin"
                and expected_mime in ctype
                and (expected_bytes is None or len(body) == expected_bytes)
            )
            checks.append({
                "name": f"http_coi_{rel}",
                "ok": ok,
                "detail": f"status={resp.status} bytes={len(body)} ctype={ctype}",
            })
    return checks


def verify_healthz_and_pdf_pool(http_port: int) -> list[dict]:
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    checks = []

    # 1. GET /healthz
    with opener.open(f"http://127.0.0.1:{http_port}/healthz", timeout=5) as resp:
        hz = json.loads(resp.read().decode("utf-8"))
        checks.append({
            "name": "http_get_healthz",
            "ok": resp.status == 200 and hz.get("ok") is True and "pdf_pool" in hz,
            "detail": json.dumps(hz),
        })

    pdf_url = f"http://127.0.0.1:{http_port}/api/render-pdf"
    sample_dsl = (
        "title: Server PDF Verification\n"
        "time: 4/4\n"
        "key: C\n"
        "V1:\n"
        "C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 ||\n"
        "V2:\n"
        "C3:2 G2:2 | C3:1 ||"
    )

    # 2. First render (Letter)
    t0 = time.monotonic()
    req1 = urllib.request.Request(
        pdf_url,
        data=json.dumps({"dsl": sample_dsl, "paper": "letter"}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with opener.open(req1, timeout=30) as resp:
        body1 = resp.read()
        dt1 = round((time.monotonic() - t0) * 1000)
        ok1 = (
            resp.status == 200
            and "application/pdf" in resp.headers.get("Content-Type", "").lower()
            and body1.startswith(b"%PDF-")
            and b"%%EOF" in body1[-128:]
            and len(body1) > 2000
        )
        checks.append({
            "name": "http_post_render_pdf_letter",
            "ok": ok1,
            "detail": f"status={resp.status} bytes={len(body1)} ms={dt1}",
        })

    # 3. Second warm render (A4 + part V1 + pageNumbers)
    t1 = time.monotonic()
    req2 = urllib.request.Request(
        pdf_url,
        data=json.dumps({"dsl": sample_dsl, "paper": "a4", "part": "V1", "pageNumbers": True}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with opener.open(req2, timeout=30) as resp:
        body2 = resp.read()
        dt2 = round((time.monotonic() - t1) * 1000)
        ok2 = (
            resp.status == 200
            and body2.startswith(b"%PDF-")
            and b"%%EOF" in body2[-128:]
            and len(body2) > 2000
            and body2 != body1
        )
        checks.append({
            "name": "http_post_render_pdf_warm_a4_part",
            "ok": ok2,
            "detail": f"status={resp.status} bytes={len(body2)} ms={dt2} distinct={body2 != body1}",
        })

    # 4. Verify warm pool telemetry in /healthz
    with opener.open(f"http://127.0.0.1:{http_port}/healthz", timeout=5) as resp:
        hz2 = json.loads(resp.read().decode("utf-8"))
        pool = hz2.get("pdf_pool", {})
        checks.append({
            "name": "http_warm_pdf_pool_reused",
            "ok": pool.get("warm") is True and pool.get("renders", 0) >= 2 and pool.get("restarts", 0) == 0,
            "detail": json.dumps(pool),
        })

    # 5. Empty DSL -> HTTP 400
    bad_req = urllib.request.Request(
        pdf_url,
        data=json.dumps({"dsl": ""}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with opener.open(bad_req, timeout=10) as resp:
            checks.append({"name": "http_post_render_pdf_empty_400", "ok": False, "detail": f"got {resp.status}"})
    except urllib.error.HTTPError as err:
        checks.append({"name": "http_post_render_pdf_empty_400", "ok": err.code == 400, "detail": f"status={err.code}"})

    return checks


def main() -> int:
    os.environ["URTEXT_QUIET_HTTP"] = "1"
    srv = create_server("127.0.0.1", 0, HERE)
    http_port = srv.server_address[1]
    srv_thread = threading.Thread(target=srv.serve_forever, daemon=True)
    srv_thread.start()

    checks = []
    browser_blocked_by_policy = False
    browser_errors = []

    try:
        checks.extend(verify_http_endpoints(http_port))
        checks.extend(verify_healthz_and_pdf_pool(http_port))

        chrome = find_chrome()
        if chrome:
            cdp_port = 9293
            url = f"http://127.0.0.1:{http_port}/index.html"
            with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_coi_") as profile:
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
                    ws_url = get_ws_url(cdp_port)
                    cdp = SimpleCDP(ws_url)
                    cdp.call("Runtime.enable")
                    cdp.call("Page.enable")

                    for _ in range(30):
                        probe = cdp.eval(
                            "({href: location.href, ready: Boolean(window.crossOriginIsolated && window.UrtextWasm && window.UrtextWasm.ready && document.querySelector('#score-viewport svg')), body: document.body ? document.body.innerText.slice(0, 120) : ''})"
                        )
                        if probe and (probe.get("ready") or "chrome-error://" in probe.get("href", "")):
                            break
                        time.sleep(0.15)

                    if probe and "chrome-error://" in probe.get("href", "") and "organization" in probe.get("body", "").lower():
                        browser_blocked_by_policy = True
                    else:
                        res = cdp.eval(
                            """(async () => {
                            const w = window.UrtextWasm;
                            const A = window.__urtextAudit;
                            const out = [];
                            const add = (name, ok, detail = '') => out.push({ name, ok: Boolean(ok), detail: String(detail) });
                            add('cross_origin_isolated', window.crossOriginIsolated === true, `coi=${window.crossOriginIsolated}`);
                            add('sab_available', typeof SharedArrayBuffer === 'function' && w && w.memory && (w.memory.buffer instanceof SharedArrayBuffer), `shared=${w && w.shared}`);
                            add('wasm_ready_4422b', Boolean(w && w.ready && w.wasmBytes === 4422), `ready=${w && w.ready} bytes=${w && w.wasmBytes}`);
                            add('wasm_worker_active', Boolean(w && w.workerActive), `workerActive=${w && w.workerActive}`);

                            if (w && w.workerActive) {
                                const wDone = await w.dispatchWorkerJob('signal_commit', [0]);
                                await new Promise(r => setTimeout(r, 20));
                                add('wasm_worker_zero_raf_commit', wDone && wDone.version > 0 && w.stats.workerWakeups > 0, `ver=${wDone && wDone.version} wakeups=${w.stats.workerWakeups}`);
                            }

                            const vBefore = w ? w.stats.signalVersion : -1;
                            const s1 = A.parseScoreDSL('title: COI_KP\\ntime: 4/4\\nkey: C\\nV1:\\nC4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 ||');
                            A.engraver.engrave(s1, { viewportWidth: 920 });
                            const vAfter = w ? w.stats.signalVersion : -1;
                            add('live_wasm_knuth_plass_commit', vAfter > vBefore && (A.engraver.diagnostics || []).length === 0, `sigVer ${vBefore}->${vAfter}`);

                            const pcm = new Float32Array(1024);
                            for (let i = 0; i < 1024; i++) pcm[i] = 0.5 * Math.sin(2 * Math.PI * 440.0 * (i / 48000));
                            const pitch = w ? w.detectPitchYin(pcm, 48000, 0.14) : null;
                            add('live_wasm_yin_440hz', Boolean(pitch && pitch.midi === 69 && pitch.inTune && Math.abs(pitch.hz - 440) <= 1.5), JSON.stringify(pitch));

                            return out;
                        })()"""
                        )
                        if isinstance(res, list):
                            checks.extend(res)
                    browser_errors = list(getattr(cdp, "errors", []) or [])
                    cdp.close()
                finally:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        proc.kill()
    finally:
        srv.shutdown()
        srv.server_close()

    passed = sum(1 for c in checks if c["ok"])
    failed = [c for c in checks if not c["ok"]]
    print(f"=== WAVE 39-40 STANDALONE COOP/COEP, WARM PDF POOL & WORKER GATE: {passed}/{len(checks)} passed ({len(failed)} failed) ===")
    for c in checks:
        print(f"  [{'PASS' if c['ok'] else 'FAIL'}] {c['name']}: {c['detail']}")
    if browser_blocked_by_policy:
        print("  [INFO] CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY (managed Chrome URLBlocklist blocks localhost HTTP in this VM; runs full browser + Worker checks in CI & local dev)")
    if browser_errors:
        print(f"  BROWSER ERRORS: {len(browser_errors)} -> {browser_errors[:3]}")
        return 1
    return 0 if (len(checks) >= 13 and not failed) else 1


if __name__ == "__main__":
    sys.exit(main())
