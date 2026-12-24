#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 39: Standalone COOP/COEP/CORP HTTP Server + Warm Server-Side PDF Render API.

Serves `examples/urtext-studio-wasm/web/` with strict Cross-Origin Isolation headers so
`window.crossOriginIsolated === true` and `urtext_engine.wasm` boots with SharedArrayBuffer.
Exposes:
  - `GET /healthz` -> JSON health & warm PDF pool stats
  - `POST /api/render-pdf` -> vector `application/pdf` via persistent `PdfRenderPool`
    accepting JSON `{"dsl", "paper": "letter"|"a4", "landscape", "margins", "part", "pageNumbers"}`
    or raw `text/plain` `.urtext`.

Usage:
  python3 examples/urtext-studio-wasm/web/serve_coi.py
  python3 examples/urtext-studio-wasm/web/serve_coi.py --host 0.0.0.0 --port 8765
"""

import argparse
import functools
import http.server
import json
import mimetypes
import os
import sys

WEB_DIR = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, WEB_DIR)

from render_pdf import PdfRenderPool  # noqa: E402

MAX_PAYLOAD_BYTES = 512 * 1024

mimetypes.add_type("application/wasm", ".wasm")
mimetypes.add_type("text/javascript; charset=utf-8", ".mjs")
mimetypes.add_type("text/javascript; charset=utf-8", ".js")


class COIRequestHandler(http.server.SimpleHTTPRequestHandler):
    """Static file handler + `/healthz` + `/api/render-pdf` with COOP/COEP/CORP headers."""

    def __init__(self, *args, pdf_pool: PdfRenderPool | None = None, **kwargs):
        self.pdf_pool = pdf_pool
        super().__init__(*args, **kwargs)

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def _send_json(self, code: int, obj: dict) -> None:
        msg = json.dumps(obj).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(msg)))
        self.end_headers()
        self.wfile.write(msg)

    def do_GET(self):
        if self.path.split("?", 1)[0] == "/healthz":
            pool_stats = self.pdf_pool.stats() if self.pdf_pool else {"warm": False}
            self._send_json(200, {"ok": True, "service": "urtext-studio-coi", "pdf_pool": pool_stats})
            return
        super().do_GET()

    def do_POST(self):
        if self.path.split("?", 1)[0] != "/api/render-pdf":
            self.send_error(404, "Not Found")
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if length > MAX_PAYLOAD_BYTES:
                self._send_json(413, {"error": f"Payload exceeds {MAX_PAYLOAD_BYTES} bytes"})
                return
            raw = self.rfile.read(max(0, length)).decode("utf-8")
            ctype = (self.headers.get("Content-Type") or "").lower()
            opts = {
                "paper": "letter",
                "landscape": False,
                "margins": None,
                "part": None,
                "page_numbers": False,
                "fit_one_page": False,
                "clef_overrides": None,
                "part_overrides": None,
            }
            if "application/json" in ctype:
                payload = json.loads(raw)
                dsl = payload.get("dsl", "")
                opts["paper"] = payload.get("paper", "letter")
                opts["landscape"] = bool(payload.get("landscape", False))
                opts["margins"] = payload.get("margins")
                opts["part"] = payload.get("part")
                opts["page_numbers"] = bool(payload.get("pageNumbers", payload.get("page_numbers", False)))
                opts["fit_one_page"] = bool(payload.get("fitOnePage", payload.get("fit_one_page", False)))
                raw_clefs = payload.get("clefOverrides", payload.get("clef_overrides"))
                if isinstance(raw_clefs, dict):
                    opts["clef_overrides"] = raw_clefs
                raw_parts = payload.get("partOverrides", payload.get("part_overrides"))
                if isinstance(raw_parts, dict):
                    opts["part_overrides"] = raw_parts
            else:
                dsl = raw
            pdf_bytes = self.pdf_pool.render(dsl, **opts)
            self.send_response(200)
            self.send_header("Content-Type", "application/pdf")
            self.send_header("Content-Disposition", 'attachment; filename="urtext_score.pdf"')
            self.send_header("Content-Length", str(len(pdf_bytes)))
            self.end_headers()
            self.wfile.write(pdf_bytes)
        except ValueError as exc:
            self._send_json(400, {"error": str(exc)})
        except TimeoutError as exc:
            self._send_json(503, {"error": str(exc)})
        except Exception as exc:
            self._send_json(500, {"error": str(exc)})

    def log_message(self, fmt, *args):
        if os.environ.get("URTEXT_QUIET_HTTP") != "1":
            super().log_message(fmt, *args)


class COIServer(http.server.ThreadingHTTPServer):
    """ThreadingHTTPServer that cleanly tears down the warm Chromium PDF pool on close."""

    def __init__(self, server_address, handler_cls, pdf_pool: PdfRenderPool):
        self.pdf_pool = pdf_pool
        super().__init__(server_address, handler_cls)

    def server_close(self):
        try:
            self.pdf_pool.close()
        finally:
            super().server_close()


def create_server(
    host: str = "127.0.0.1",
    port: int = 8765,
    directory: str = WEB_DIR,
    max_pdf_concurrency: int = 2,
) -> COIServer:
    pdf_pool = PdfRenderPool(max_concurrency=max_pdf_concurrency)
    handler = functools.partial(COIRequestHandler, directory=directory, pdf_pool=pdf_pool)
    return COIServer((host, port), handler, pdf_pool)


def main() -> int:
    ap = argparse.ArgumentParser(description="Serve Urtext Studio with COOP/COEP headers & warm /api/render-pdf.")
    ap.add_argument("--host", default="127.0.0.1", help="Bind address (use 0.0.0.0 for LAN access)")
    ap.add_argument("--port", type=int, default=8765, help="Port to listen on (0 for ephemeral)")
    ap.add_argument("--max-pdf-concurrency", type=int, default=2, help="Max queued concurrent PDF renders")
    args = ap.parse_args()

    srv = create_server(args.host, args.port, max_pdf_concurrency=args.max_pdf_concurrency)
    bound_host, bound_port = srv.server_address[:2]
    print(f"Urtext Studio COOP/COEP + Warm PDF server listening on http://{bound_host}:{bound_port}/index.html", flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
