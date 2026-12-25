#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 39: Server-side Vector PDF Renderer & Warm Chromium CDP Pool for Urtext Studio.

Supports:
  - Persistent warm Chromium CDP session (`WarmPdfRenderer` / `PdfRenderPool`) with
    automatic crash recovery, bounded concurrency, and <250ms warm renders.
  - Paper sizes (`letter`, `a4`), `landscape`, custom `margins`, `part` extraction,
    and optional `page_numbers` footer.

CLI Usage:
  python3 examples/urtext-studio-wasm/web/render_pdf.py \
    --dsl-file dual_suite/d36_master_4engine_capstone.urtext \
    --out /tmp/score.pdf --paper a4
"""

import argparse
import base64
import json
import os
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
INDEX_HTML = os.path.join(HERE, "index.html")
sys.path.insert(0, HERE)

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402

PAPER_SIZES = {
    "letter": (8.5, 11.0),
    "a4": (8.27, 11.69),
}

PRINT_STYLE_CSS = (
    "@media print { header, aside, .topbar, .quickstrip, .toolbar, .practice-drawer, .toast "
    "{ display: none !important; } "
    "body, main, #app, .workspace, #score-viewport, #pages-container "
    "{ margin: 0 !important; padding: 0 !important; background: #fff !important; overflow: visible !important; } "
    ".score-page { box-shadow: none !important; margin: 0 auto !important; break-after: page; } }"
)


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _get_ws_url(port: int, timeout: float = 12.0) -> str:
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


def filter_dsl_part(dsl_text: str, part_id: str | None) -> str:
    if not part_id or part_id.lower() == "all":
        return dsl_text
    target = part_id.upper().replace("B", "b")
    voice_idx_map = {"V1": 0, "V2": 1, "V3": 2, "V4": 3}
    target_idx = voice_idx_map.get(target)
    out = []
    cur_voice = None
    for ln in dsl_text.splitlines():
        m = re.match(r"^\s*(V1b|V1|V2b|V2|V3|V4)\s*:(.*)$", ln, re.I)
        if m:
            cur_voice = m.group(1).upper().replace("B", "b")
            if cur_voice == target:
                out.append(f"V1:{m.group(2)}")
            continue
        if cur_voice is None:
            if target_idx is not None:
                mp = re.match(r"^(\s*parts\s*:\s*)(.+)$", ln, re.I)
                if mp:
                    items = [x.strip() for x in mp.group(2).split(",")]
                    if target_idx < len(items) and items[target_idx]:
                        out.append(f"{mp.group(1)}{items[target_idx]}")
                        continue
                mc = re.match(r"^\s*clefs\s*:\s*(.+)$", ln, re.I)
                if mc:
                    items = [x.strip() for x in mc.group(1).split(",")]
                    if target_idx < len(items) and items[target_idx]:
                        out.append(f"clef: {items[target_idx]}")
                        continue
                if re.match(r"^\s*voices\s*:", ln, re.I):
                    continue
            out.append(ln)
        elif cur_voice == target:
            out.append(ln)
    return "\n".join(out)


class WarmPdfRenderer:
    """Single persistent headless Chromium CDP session with automatic recovery."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._proc: subprocess.Popen | None = None
        self._profile: tempfile.TemporaryDirectory | None = None
        self._cdp: SimpleCDP | None = None
        self.renders = 0
        self.restarts = 0

    def _start_locked(self) -> None:
        self._close_locked()
        chrome = find_chrome()
        if not chrome:
            raise RuntimeError("Chromium/Chrome binary not found for PDF rendering")
        cdp_port = _free_port()
        self._profile = tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_pdf_warm_")
        self._proc = subprocess.Popen(
            [
                chrome,
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--allow-file-access-from-files",
                f"--remote-debugging-port={cdp_port}",
                f"--user-data-dir={self._profile.name}",
                f"file://{INDEX_HTML}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        ws_url = _get_ws_url(cdp_port)
        self._cdp = SimpleCDP(ws_url)
        self._cdp.call("Runtime.enable")
        self._cdp.call("Page.enable")
        for _ in range(60):
            if self._cdp.eval("Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"):
                break
            time.sleep(0.1)
        # Inject print stylesheet once
        css_json = json.dumps(PRINT_STYLE_CSS)
        self._cdp.eval(f"""(() => {{
            if (!document.getElementById('urtext-print-css')) {{
                const st = document.createElement('style');
                st.id = 'urtext-print-css';
                st.textContent = {css_json};
                document.head.appendChild(st);
            }}
        }})()""")

    def _ensure_alive_locked(self) -> None:
        if self._proc is None or self._proc.poll() is not None or self._cdp is None:
            if self.renders > 0:
                self.restarts += 1
            self._start_locked()

    def _close_locked(self) -> None:
        if self._cdp is not None:
            try:
                self._cdp.close()
            except Exception:
                pass
            self._cdp = None
        if self._proc is not None:
            try:
                self._proc.terminate()
                self._proc.wait(timeout=3)
            except Exception:
                try:
                    self._proc.kill()
                except Exception:
                    pass
            self._proc = None
        if self._profile is not None:
            try:
                self._profile.cleanup()
            except Exception:
                pass
            self._profile = None

    def close(self) -> None:
        with self._lock:
            self._close_locked()

    def stats(self) -> dict:
        with self._lock:
            alive = self._proc is not None and self._proc.poll() is None and self._cdp is not None
            return {"warm": alive, "renders": self.renders, "restarts": self.restarts}

    def render(
        self,
        dsl_text: str,
        *,
        paper: str = "letter",
        landscape: bool = False,
        margins: dict | None = None,
        part: str | None = None,
        page_numbers: bool = False,
        fit_one_page: bool = False,
        clef_overrides: dict | None = None,
        part_overrides: dict | None = None,
    ) -> bytes:
        clean_dsl = strip_comments(filter_dsl_part(dsl_text, part))
        if not clean_dsl:
            raise ValueError("Empty Urtext DSL input")

        paper_key = (paper or "letter").lower()
        if paper_key not in PAPER_SIZES:
            raise ValueError(f"Unsupported paper size: {paper} (expected letter or a4)")
        paper_w, paper_h = PAPER_SIZES[paper_key]
        m = margins or {}
        mt = float(m.get("top", 0.25))
        mb = float(m.get("bottom", 0.35 if page_numbers else 0.25))
        ml = float(m.get("left", 0.25))
        mr = float(m.get("right", 0.25))

        with self._lock:
            for attempt in range(2):
                try:
                    self._ensure_alive_locked()
                    if fit_one_page:
                        self._cdp.call("Emulation.setDeviceMetricsOverride", {
                            "width": 1520 if landscape else 980,
                            "height": 960 if landscape else 1280,
                            "deviceScaleFactor": 1,
                            "mobile": False,
                        })
                    orient_css = (
                        "@page { size: letter landscape; margin: 0.35in; } @media print { #pages-container .paper-sheet, #pages-container svg { max-width: 10.2in !important; max-height: 7.5in !important; } }"
                        if landscape else
                        "@page { size: letter portrait; margin: 0.22in; } @media print { #pages-container .paper-sheet, #pages-container svg { max-width: 7.8in !important; max-height: 10.2in !important; } }"
                    )
                    orient_js = json.dumps(orient_css)
                    self._cdp.eval(f"""(() => {{
                        window.__urtextFitOnePage = {'true' if fit_one_page else 'false'};
                        window.__urtextFitLandscape = {'true' if landscape else 'false'};
                        let s = document.getElementById('urtext-print-orient-style');
                        if (!s) {{ s = document.createElement('style'); s.id = 'urtext-print-orient-style'; document.head.appendChild(s); }}
                        s.textContent = {orient_js};
                    }})()""")
                    dsl_json = json.dumps(clean_dsl)
                    status = self._cdp.eval(f"""(() => {{
                        const ed = document.getElementById('dsl-editor');
                        const btn = document.getElementById('btn-dsl-apply');
                        ed.value = {dsl_json};
                        btn.click();
                        const st = document.getElementById('dsl-status');
                        return st ? st.textContent.trim() : '';
                    }})()""")
                    if status and "⚠" in status:
                        raise ValueError(f"Urtext DSL parse warning: {status}")

                    allowed_clefs = {
                        "treble", "alto", "tenor", "bass",
                        "treble8vb", "bass8vb", "soprano", "mezzo", "baritone",
                    }
                    safe_ov = {
                        str(k): str(v)
                        for k, v in (clef_overrides or {}).items()
                        if str(k).isdigit() and str(v) in allowed_clefs
                    }
                    safe_parts = {
                        str(k): str(v)[:40]
                        for k, v in (part_overrides or {}).items()
                        if str(k).isdigit() and str(v).strip()
                    }
                    ov_json = json.dumps(safe_ov)
                    pv_json = json.dumps(safe_parts)
                    self._cdp.eval(f"""(() => {{
                        const staffSel = document.getElementById('clef-staff-select');
                        const clefSel = document.getElementById('clef-select');
                        const instSel = document.getElementById('part-inst-select');
                        if (!staffSel || !clefSel) return;
                        const ov = {ov_json};
                        const pv = {pv_json};
                        for (const opt of Array.from(staffSel.options)) {{
                            staffSel.value = opt.value;
                            staffSel.dispatchEvent(new Event('change'));
                            const target = Object.prototype.hasOwnProperty.call(ov, opt.value) ? ov[opt.value] : 'default';
                            if (clefSel.value !== target) {{
                                clefSel.value = target;
                                clefSel.dispatchEvent(new Event('change'));
                            }}
                            if (instSel) {{
                                const rawTarget = Object.prototype.hasOwnProperty.call(pv, opt.value) ? String(pv[opt.value]) : 'default';
                                const matchOpt = Array.from(instSel.options).find(o => o.value.toLowerCase() === rawTarget.toLowerCase());
                                const pTarget = matchOpt ? matchOpt.value : null;
                                if (pTarget !== null && instSel.value !== pTarget) {{
                                    instSel.value = pTarget;
                                    instSel.dispatchEvent(new Event('change'));
                                }}
                            }}
                        }}
                    }})()""")

                    pdf_params = {
                        "printBackground": True,
                        "preferCSSPageSize": True,
                        "paperWidth": paper_h if landscape else paper_w,
                        "paperHeight": paper_w if landscape else paper_h,
                        "landscape": bool(landscape),
                        "marginTop": mt,
                        "marginBottom": mb,
                        "marginLeft": ml,
                        "marginRight": mr,
                    }
                    if page_numbers:
                        pdf_params["displayHeaderFooter"] = True
                        pdf_params["headerTemplate"] = "<span></span>"
                        pdf_params["footerTemplate"] = (
                            '<div style="font-size:9px;width:100%;text-align:center;color:#555;">'
                            '<span class="pageNumber"></span> / <span class="totalPages"></span></div>'
                        )
                    pdf_res = self._cdp.call("Page.printToPDF", pdf_params)
                    pdf_bytes = base64.b64decode(pdf_res["data"])
                    if not pdf_bytes.startswith(b"%PDF-"):
                        raise RuntimeError("CDP Page.printToPDF did not return a valid PDF header")
                    self.renders += 1
                    return pdf_bytes
                except ValueError:
                    raise
                except Exception:
                    self._close_locked()
                    if attempt == 1:
                        raise
            raise RuntimeError("PDF render failed")


class PdfRenderPool:
    """Bounded warm Chromium renderer pool for HTTP serving."""

    def __init__(self, max_concurrency: int = 2) -> None:
        self._sem = threading.BoundedSemaphore(max(1, max_concurrency))
        self._renderer = WarmPdfRenderer()
        self.max_concurrency = max(1, max_concurrency)

    def render(self, dsl_text: str, **kwargs) -> bytes:
        acquired = self._sem.acquire(timeout=20.0)
        if not acquired:
            raise TimeoutError("PDF render queue saturated")
        try:
            return self._renderer.render(dsl_text, **kwargs)
        finally:
            self._sem.release()

    def stats(self) -> dict:
        st = self._renderer.stats()
        st["max_concurrency"] = self.max_concurrency
        return st

    def close(self) -> None:
        self._renderer.close()


def render_dsl_to_pdf(
    dsl_text: str,
    out_path: str | None = None,
    landscape: bool = False,
    paper: str = "letter",
    margins: dict | None = None,
    part: str | None = None,
    page_numbers: bool = False,
) -> bytes:
    """One-shot CLI helper: render Urtext DSL text into a vector PDF."""
    renderer = WarmPdfRenderer()
    try:
        pdf_bytes = renderer.render(
            dsl_text,
            paper=paper,
            landscape=landscape,
            margins=margins,
            part=part,
            page_numbers=page_numbers,
        )
    finally:
        renderer.close()
    if out_path:
        with open(out_path, "wb") as f:
            f.write(pdf_bytes)
    return pdf_bytes


def main() -> int:
    ap = argparse.ArgumentParser(description="Render an Urtext DSL file to a vector PDF via headless Chrome.")
    ap.add_argument("--dsl-file", required=True, help="Path to .urtext file")
    ap.add_argument("--out", required=True, help="Output .pdf file path")
    ap.add_argument("--paper", default="letter", choices=["letter", "a4"], help="Paper size")
    ap.add_argument("--landscape", action="store_true", help="Render in landscape orientation")
    ap.add_argument("--part", default=None, help="Optional single voice/part ID (e.g. V1, V2)")
    ap.add_argument("--page-numbers", action="store_true", help="Include footer page numbers")
    args = ap.parse_args()

    with open(args.dsl_file, encoding="utf-8") as f:
        dsl_text = f.read()
    pdf_bytes = render_dsl_to_pdf(
        dsl_text,
        args.out,
        landscape=args.landscape,
        paper=args.paper,
        part=args.part,
        page_numbers=args.page_numbers,
    )
    print(f"Rendered vector PDF: {args.out} ({len(pdf_bytes)} bytes, paper={args.paper})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
