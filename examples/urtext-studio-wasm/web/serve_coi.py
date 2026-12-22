#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Standalone COOP/COEP/CORP HTTP server + Server-Side PDF Render API for Urtext Studio.

Serves `examples/urtext-studio-wasm/web/` with strict Cross-Origin Isolation headers so
`window.crossOriginIsolated === true` and `urtext_engine.wasm` boots with SharedArrayBuffer.
Also exposes `POST /api/render-pdf` accepting JSON `{"dsl": "..."}` or raw `.urtext` text
and returning a vector `application/pdf` generated via `render_pdf.py`.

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

from render_pdf import render_dsl_to_pdf  # noqa: E402

mimetypes.add_type("application/wasm", ".wasm")
mimetypes.add_type("text/javascript; charset=utf-8", ".mjs")
mimetypes.add_type("text/javascript; charset=utf-8", ".js")


class COIRequestHandler(http.server.SimpleHTTPRequestHandler):
    """Static file handler + `/api/render-pdf` emitting COOP/COEP/CORP headers."""

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_POST(self):
        if self.path.split("?", 1)[0] != "/api/render-pdf":
            self.send_error(404, "Not Found")
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(max(0, min(length, 512 * 1024))).decode("utf-8")
            ctype = (self.headers.get("Content-Type") or "").lower()
            landscape = False
            if "application/json" in ctype:
                payload = json.loads(raw)
                dsl = payload.get("dsl", "")
                landscape = bool(payload.get("landscape", False))
            else:
                dsl = raw
            pdf_bytes = render_dsl_to_pdf(dsl, landscape=landscape)
            self.send_response(200)
            self.send_header("Content-Type", "application/pdf")
            self.send_header("Content-Disposition", 'attachment; filename="urtext_score.pdf"')
            self.send_header("Content-Length", str(len(pdf_bytes)))
            self.end_headers()
            self.wfile.write(pdf_bytes)
        except ValueError as exc:
            msg = json.dumps({"error": str(exc)}).encode("utf-8")
            self.send_response(400)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(msg)))
            self.end_headers()
            self.wfile.write(msg)
        except Exception as exc:
            msg = json.dumps({"error": str(exc)}).encode("utf-8")
            self.send_response(500)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(msg)))
            self.end_headers()
            self.wfile.write(msg)

    def log_message(self, fmt, *args):
        if os.environ.get("URTEXT_QUIET_HTTP") != "1":
            super().log_message(fmt, *args)


def create_server(host: str = "127.0.0.1", port: int = 8765, directory: str = WEB_DIR) -> http.server.ThreadingHTTPServer:
    handler = functools.partial(COIRequestHandler, directory=directory)
    return http.server.ThreadingHTTPServer((host, port), handler)


def main() -> int:
    ap = argparse.ArgumentParser(description="Serve Urtext Studio with COOP/COEP headers & /api/render-pdf.")
    ap.add_argument("--host", default="127.0.0.1", help="Bind address (use 0.0.0.0 for LAN access)")
    ap.add_argument("--port", type=int, default=8765, help="Port to listen on (0 for ephemeral)")
    args = ap.parse_args()

    srv = create_server(args.host, args.port)
    bound_host, bound_port = srv.server_address[:2]
    print(f"Urtext Studio COOP/COEP + PDF server listening on http://{bound_host}:{bound_port}/index.html", flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        srv.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
