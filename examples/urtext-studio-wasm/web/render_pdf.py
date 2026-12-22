#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Server-side vector PDF renderer for Urtext Studio scores.

Uses headless Chromium CDP (`Page.printToPDF`) against `index.html` (file://, zero GPU)
to render any `.urtext` DSL string into a print-ready vector PDF (`%PDF-1.4`).

CLI Usage:
  python3 examples/urtext-studio-wasm/web/render_pdf.py --dsl-file dual_suite/d36_master_4engine_capstone.urtext --out /tmp/score.pdf
"""

import argparse
import base64
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
INDEX_HTML = os.path.join(HERE, "index.html")
sys.path.insert(0, HERE)

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402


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
    raise RuntimeError(f"Could not connect to Chromium CDP on port {port}")


def strip_comments(dsl_text: str) -> str:
    return "\n".join(ln for ln in dsl_text.splitlines() if not ln.lstrip().startswith("#")).strip()


def render_dsl_to_pdf(dsl_text: str, out_path: str | None = None, landscape: bool = False) -> bytes:
    """Render Urtext DSL text into a vector PDF using headless Chrome CDP `Page.printToPDF`."""
    chrome = find_chrome()
    if not chrome:
        raise RuntimeError("Chromium/Chrome binary not found for PDF rendering")

    clean_dsl = strip_comments(dsl_text)
    if not clean_dsl:
        raise ValueError("Empty Urtext DSL input")

    cdp_port = _free_port()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_pdf_") as profile:
        proc = subprocess.Popen(
            [
                chrome,
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--allow-file-access-from-files",
                f"--remote-debugging-port={cdp_port}",
                f"--user-data-dir={profile}",
                f"file://{INDEX_HTML}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            ws_url = _get_ws_url(cdp_port)
            cdp = SimpleCDP(ws_url)
            cdp.call("Runtime.enable")
            cdp.call("Page.enable")

            for _ in range(50):
                if cdp.eval("Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"):
                    break
                time.sleep(0.1)

            # Inject DSL, re-engrave, and isolate the clean score pages for print-ready PDF
            dsl_json = json.dumps(clean_dsl)
            status = cdp.eval(f"""(() => {{
                const ed = document.getElementById('dsl-editor');
                const btn = document.getElementById('btn-dsl-apply');
                ed.value = {dsl_json};
                btn.click();
                const style = document.createElement('style');
                style.textContent = '@media print {{ header, aside, .toolbar, .practice-drawer, .toast {{ display: none !important; }} body, main, #score-viewport, #pages-container {{ margin: 0 !important; padding: 0 !important; background: #fff !important; overflow: visible !important; }} .score-page {{ box-shadow: none !important; margin: 0 auto !important; break-after: page; }} }}';
                document.head.appendChild(style);
                const st = document.getElementById('dsl-status');
                return st ? st.textContent.trim() : '';
            }})()""")

            if status and "⚠" in status:
                raise ValueError(f"Urtext DSL parse warning: {status}")

            pdf_res = cdp.call("Page.printToPDF", {
                "printBackground": True,
                "preferCSSPageSize": True,
                "landscape": bool(landscape),
                "marginTop": 0.25,
                "marginBottom": 0.25,
                "marginLeft": 0.25,
                "marginRight": 0.25,
            })
            cdp.close()
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()

    pdf_bytes = base64.b64decode(pdf_res["data"])
    if not pdf_bytes.startswith(b"%PDF-"):
        raise RuntimeError("CDP Page.printToPDF did not return a valid PDF header")
    if out_path:
        with open(out_path, "wb") as f:
            f.write(pdf_bytes)
    return pdf_bytes


def main() -> int:
    ap = argparse.ArgumentParser(description="Render an Urtext DSL file to a vector PDF via headless Chrome.")
    ap.add_argument("--dsl-file", required=True, help="Path to .urtext file")
    ap.add_argument("--out", required=True, help="Output .pdf file path")
    ap.add_argument("--landscape", action="store_true", help="Render in landscape orientation")
    args = ap.parse_args()

    dsl_text = open(args.dsl_file, encoding="utf-8").read()
    pdf_bytes = render_dsl_to_pdf(dsl_text, args.out, landscape=args.landscape)
    print(f"Rendered vector PDF: {args.out} ({len(pdf_bytes)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
