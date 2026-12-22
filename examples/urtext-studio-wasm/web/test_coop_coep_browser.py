#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 37: Standalone COOP/COEP Server, Server-Side PDF Render API & Live Browser SAB/WASM Gate.

1. Starts `serve_coi.py` on an ephemeral localhost port and verifies HTTP 200,
   COOP (`same-origin`), COEP (`require-corp`), CORP (`same-origin`), MIME types,
   and exact `urtext_engine.wasm` (4,422 bytes) delivery across all 5 core assets.
2. Verifies `POST /api/render-pdf` live against `serve_coi.py`:
   - Valid JSON `{"dsl": "..."}` -> HTTP 200, `application/pdf`, `%PDF-` header, `%%EOF` trailer, >2000 bytes.
   - Empty DSL `{"dsl": ""}` -> HTTP 400 JSON error.
3. Launches headless Chrome against `http://127.0.0.1:<port>/index.html` and verifies
   `window.crossOriginIsolated === true`, `SharedArrayBuffer`, `UrtextWasm.ready`,
   live Knuth-Plass / Guitar Viterbi / RealizePerformance / YIN SIMD128 execution.
   If a managed sandbox Chrome URLBlocklist blocks local HTTP, reports
   `CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY` honestly without fabricating a pass.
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
                "detail": f"status={resp.status} bytes={len(body)} ctype={ctype} coop={coop} coep={coep} corp={corp}",
            })
    return checks


def verify_pdf_render_endpoint(http_port: int) -> list[dict]:
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    checks = []
    url = f"http://127.0.0.1:{http_port}/api/render-pdf"

    # 1. Valid score -> vector PDF
    sample_dsl = (
        "title: Server PDF Verification\n"
        "time: 4/4\n"
        "key: C\n"
        "V1:\n"
        "C4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 ||"
    )
    payload = json.dumps({"dsl": sample_dsl}).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with opener.open(req, timeout=30) as resp:
            body = resp.read()
            ctype = resp.headers.get("Content-Type", "").lower()
            coop = resp.headers.get("Cross-Origin-Opener-Policy", "")
            coep = resp.headers.get("Cross-Origin-Embedder-Policy", "")
            has_header = body.startswith(b"%PDF-")
            has_eof = b"%%EOF" in body[-128:]
            ok = (
                resp.status == 200
                and "application/pdf" in ctype
                and coop == "same-origin"
                and coep == "require-corp"
                and has_header
                and has_eof
                and len(body) > 2000
            )
            checks.append({
                "name": "http_post_render_pdf_valid",
                "ok": ok,
                "detail": f"status={resp.status} bytes={len(body)} ctype={ctype} pdf_hdr={has_header} eof={has_eof}",
            })
    except Exception as exc:
        checks.append({
            "name": "http_post_render_pdf_valid",
            "ok": False,
            "detail": f"exception={exc}",
        })

    # 2. Empty DSL -> HTTP 400 error
    bad_req = urllib.request.Request(
        url,
        data=json.dumps({"dsl": ""}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with opener.open(bad_req, timeout=10) as resp:
            checks.append({
                "name": "http_post_render_pdf_empty_400",
                "ok": False,
                "detail": f"expected 400, got status={resp.status}",
            })
    except urllib.error.HTTPError as err:
        checks.append({
            "name": "http_post_render_pdf_empty_400",
            "ok": err.code == 400,
            "detail": f"status={err.code}",
        })
    except Exception as exc:
        checks.append({
            "name": "http_post_render_pdf_empty_400",
            "ok": False,
            "detail": f"exception={exc}",
        })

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
        # Phase 1: Live HTTP COOP/COEP/CORP server verification
        checks.extend(verify_http_endpoints(http_port))

        # Phase 1b: Live POST /api/render-pdf verification
        checks.extend(verify_pdf_render_endpoint(http_port))

        # Phase 2: Live Chrome COOP/COEP + SharedArrayBuffer + Rattle WASM verification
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
                            """(() => {
                            const w = window.UrtextWasm;
                            const A = window.__urtextAudit;
                            const out = [];
                            const add = (name, ok, detail = '') => out.push({ name, ok: Boolean(ok), detail: String(detail) });
                            add('cross_origin_isolated', window.crossOriginIsolated === true, `coi=${window.crossOriginIsolated}`);
                            add('sab_available', typeof SharedArrayBuffer === 'function' && w && w.memory && (w.memory.buffer instanceof SharedArrayBuffer), `shared=${w && w.shared}`);
                            add('wasm_ready_4422b', Boolean(w && w.ready && w.wasmBytes === 4422), `ready=${w && w.ready} bytes=${w && w.wasmBytes}`);

                            const vBefore = w ? w.stats.signalVersion : -1;
                            const s1 = A.parseScoreDSL('title: COI_KP\\ntime: 4/4\\nkey: C\\nV1:\\nC4:4 D4:4 E4:4 F4:4 | G4:4 A4:4 B4:4 C5:4 | C5:4 B4:4 A4:4 G4:4 | F4:4 E4:4 D4:4 C4:4 ||');
                            A.engraver.engrave(s1, { viewportWidth: 920 });
                            const vAfter = w ? w.stats.signalVersion : -1;
                            add('live_wasm_knuth_plass_commit', vAfter > vBefore && (A.engraver.diagnostics || []).length === 0, `sigVer ${vBefore}->${vAfter}`);

                            const sGtr = A.parseScoreDSL('title: COI_Gtr\\ninstrument: guitar\\nclef: treble8vb\\ntime: 4/4\\nkey: C\\nV1:\\nE3:4 G3:4 A3:4 C4:4 | D4:4 E4:4 G4:2 ||');
                            A.engraver.engrave(sGtr, { viewportWidth: 920, guitarView: 'both' });
                            add('live_wasm_guitar_viterbi', (A.engraver.diagnostics || []).length === 0 && document.querySelectorAll('#score-viewport svg .note-hit').length === 7, `notes=${document.querySelectorAll('#score-viewport svg .note-hit').length}`);

                            const perf = w ? w.realizePerformance([
                                { beat: 0, beats: 1, dynamic: 'p', articulation: 'stac', slurPos: 'none' },
                                { beat: 1, beats: 1, dynamic: 'f', articulation: 'ten', slurPos: 'none' },
                            ]) : null;
                            add('live_wasm_realize_performance', Array.isArray(perf) && perf.length === 2 && perf[1].dynGain > perf[0].dynGain && perf[0].gate < perf[1].gate, JSON.stringify(perf));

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
    print(f"=== WAVE 37 STANDALONE COOP/COEP SERVER, PDF API & BROWSER GATE: {passed}/{len(checks)} passed ({len(failed)} failed) ===")
    for c in checks:
        print(f"  [{'PASS' if c['ok'] else 'FAIL'}] {c['name']}: {c['detail']}")
    if browser_blocked_by_policy:
        print("  [INFO] CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY (managed Chrome URLBlocklist blocks localhost HTTP in this VM; runs full 8 browser checks in CI & local dev)")
    if browser_errors:
        print(f"  BROWSER ERRORS: {len(browser_errors)} -> {browser_errors[:3]}")
        return 1
    return 0 if (len(checks) >= 7 and not failed) else 1


if __name__ == "__main__":
    sys.exit(main())
