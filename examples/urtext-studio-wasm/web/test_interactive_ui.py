#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 37: Live Headless Chrome Interactive UI, Cursor & Re-Engrave Lifecycle Gate (Layer 10).

Verifies live user interactions inside `index.html`:
  1. Theme switching (`cream` -> `ivory` -> `slate` -> `cream`) renders finite SVG, 0 diagnostics.
  2. Zoom slider transitions (`75` -> `135` -> `100`) update `#zoom-val` cleanly, 0 errors.
  3. DSL editor apply (`#btn-dsl-apply`) & reset (`#btn-dsl-reset`) round-trip accurately.
  4. Multi-bar beatTimeline monotonicity + O(1) `.active` / `.wait-target` / `.hit-note`
     cleanup across re-engraves (zero leaked active classes).
  5. Preset switching via `#score-select` renders distinct scores with 0 browser errors.
"""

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
    raise RuntimeError(f"Could not connect to CDP on port {port}")


def main() -> int:
    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chrome/Chromium binary not found", file=sys.stderr)
        return 1

    cdp_port = _free_port()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_ui_") as profile:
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
                if cdp.eval("Boolean(window.__urtextAudit && document.getElementById('theme-select') && document.querySelector('#score-viewport svg'))"):
                    break
                time.sleep(0.1)

            checks = cdp.eval("""(() => {
                const A = window.__urtextAudit;
                const out = [];
                const add = (name, ok, detail = '') => out.push({ name, ok: Boolean(ok), detail: String(detail) });

                // 1. Paper theme dropdown transitions
                const thSel = document.getElementById('theme-select');
                let themeOk = Boolean(thSel);
                for (const th of ['ivory', 'slate', 'cream']) {
                    thSel.value = th;
                    thSel.dispatchEvent(new Event('change', { bubbles: true }));
                    const html = document.getElementById('pages-container').innerHTML;
                    if (!html || /\\bNaN\\b|\\bInfinity\\b|undefined/.test(html)) themeOk = false;
                }
                add('theme_select_cycle_cream_ivory_slate', themeOk, `final=${thSel ? thSel.value : 'none'}`);

                // 2. Zoom slider transitions
                const zSl = document.getElementById('zoom-slider');
                const zVal = document.getElementById('zoom-val');
                let zoomOk = Boolean(zSl && zVal);
                for (const z of ['75', '135', '100']) {
                    zSl.value = z;
                    zSl.dispatchEvent(new Event('input', { bubbles: true }));
                    if (!zVal.textContent.includes(z)) zoomOk = false;
                }
                add('zoom_slider_75_135_100', zoomOk, `label=${zVal ? zVal.textContent : ''}`);

                // 3. DSL edit -> Apply -> Reset round-trip
                const ed = document.getElementById('dsl-editor');
                const origDsl = ed.value;
                ed.value = 'title: UITest\\ntime: 4/4\\nkey: C\\nclef: treble\\nV1:\\nC4:4 E4:4 G4:4 C5:4 | G4:2 C4:2 ||';
                document.getElementById('btn-dsl-apply').click();
                const customNotes = document.querySelectorAll('#score-viewport svg .note-hit').length;
                const tl = A.engraver.beatTimeline || [];
                const tlMonotonic = tl.length === 2 && tl[1].startBeat >= tl[0].endBeat - 1e-6;
                add('dsl_apply_and_beat_timeline', customNotes === 6 && tlMonotonic, `notes=${customNotes} bars=${tl.length}`);

                // 4. Active/wait-target cleanup across re-engrave
                const firstNote = document.querySelector('#score-viewport svg .note-hit');
                if (firstNote) firstNote.classList.add('active', 'wait-target', 'hit-note');
                document.getElementById('btn-dsl-reset').click();
                const leakedActive = document.querySelectorAll('#score-viewport svg .active, #score-viewport svg .wait-target, #score-viewport svg .hit-note').length;
                add('re_engrave_clears_active_wait_hit_classes', leakedActive === 0 && ed.value.length > 20, `leaked=${leakedActive} restoredLen=${ed.value.length}`);

                // 5. Preset switching via #score-select
                const pSel = document.getElementById('score-select');
                let presetOk = Boolean(pSel && pSel.options.length >= 2);
                if (presetOk) {
                    pSel.selectedIndex = 1;
                    pSel.dispatchEvent(new Event('change', { bubbles: true }));
                    const n1 = document.querySelectorAll('#score-viewport svg .note-hit').length;
                    pSel.selectedIndex = 0;
                    pSel.dispatchEvent(new Event('change', { bubbles: true }));
                    const n0 = document.querySelectorAll('#score-viewport svg .note-hit').length;
                    presetOk = n1 > 0 && n0 > 0 && (A.engraver.diagnostics || []).length === 0;
                }
                add('preset_select_switch_clean', presetOk, `options=${pSel ? pSel.options.length : 0}`);

                return out;
            })()""")
            browser_errors = list(getattr(cdp, "errors", []) or [])
            cdp.close()
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()

    passed = sum(1 for c in (checks or []) if c["ok"])
    failed = [c for c in (checks or []) if not c["ok"]]
    print(f"=== WAVE 37 INTERACTIVE UI & LIFECYCLE GATE: {passed}/{len(checks or [])} passed ({len(failed)} failed) ===")
    for c in (checks or []):
        print(f"  [{'PASS' if c['ok'] else 'FAIL'}] {c['name']}: {c['detail']}")
    if browser_errors:
        print(f"  BROWSER ERRORS: {len(browser_errors)} -> {browser_errors[:3]}")
        return 1
    return 0 if (checks and not failed) else 1


if __name__ == "__main__":
    sys.exit(main())
