#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""Wave 24: Live Headless Chrome SVG Visual Quality Gate for Urtext Studio.

Verifies via live SVG `getBBox()` in headless Chrome:
  1. Zero text-on-text collisions across target Wave 23 & key multi-system scenarios.
  2. Zero out-of-page SVG overflow beyond viewBox bounds.
  3. Non-zero bounding boxes on brackets, repeats, glissando, and ottava markings.
  4. Zero browser console/runtime errors.
"""

import json
import re
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(WEB_DIR))

from check_anti_cheat import SimpleCDP, find_chrome, start_server  # noqa: E402

VISUAL_SCENARIOS = [
    ("w23_piano_trio_groups", {"brackets": "[data-sub-bracket], [data-orch-bracket]"}),
    ("w23_quartet_subbracket", {"brackets": "[data-sub-bracket], [data-orch-bracket]"}),
    ("w23_bach_4voice_fugue_v2b", {}),
    ("w23_piccolo_treble8va", {"clef": "[data-clef='treble8va']"}),
    ("w23_contrabass_8vb", {"clef": "[data-clef='bass8vb']"}),
    ("w23_soprano_c_clef", {"clef": "[data-clef='soprano']"}),
    ("w23_ottava_15ma_15mb", {"ottava": "[data-ottava]"}),
    ("w23_wavy_glissando", {"gliss": "[data-gliss-style='wavy']"}),
    ("w23_percent_measure_repeat", {"mrep": "[data-measure-repeat]"}),
    ("w23_176score_master_capstone", {"ottava": "[data-ottava]", "gliss": "[data-gliss-style='wavy']", "mrep": "[data-measure-repeat]"}),
    ("w25_mezzo_c_clef", {"clef": "[data-clef='mezzo']"}),
    ("w25_baritone_clef", {"clef": "[data-clef='baritone']"}),
    ("w25_two_bar_mrep2", {"mrep2": "[data-measure-repeat='2']"}),
    ("w25_diamond_harmonics", {"diamond": "[data-notehead='diamond']"}),
    ("w25_square_noteheads", {"square": "[data-notehead='square']"}),
    ("w25_sostenuto_una_corda", {}),
    ("w25_full_c_clef_family", {"clef_s": "[data-clef='soprano']", "clef_m": "[data-clef='mezzo']", "clef_a": "[data-clef='alto']", "clef_t": "[data-clef='tenor']"}),
    ("w25_184_master_capstone", {"clef_m": "[data-clef='mezzo']", "clef_b": "[data-clef='baritone']", "mrep2": "[data-measure-repeat='2']", "diamond": "[data-notehead='diamond']", "square": "[data-notehead='square']", "ottava": "[data-ottava]", "gliss": "[data-gliss-style='wavy']"}),
    ("w27_piccolo_15mb_duo", {"clef_8va": "[data-clef='treble8va']", "clef_8vb": "[data-clef='bass8vb']", "ottava": "[data-ottava]"}),
    ("w27_baritone_4voice_fugue", {"clef_b": "[data-clef='baritone']"}),
    ("w27_treble8va_mrep_etude", {"clef_8va": "[data-clef='treble8va']", "mrep": "[data-measure-repeat]", "diamond": "[data-notehead='diamond']"}),
    ("w27_bass8vb_mrep2_study", {"clef_8vb": "[data-clef='bass8vb']", "mrep2": "[data-measure-repeat='2']", "square": "[data-notehead='square']"}),
    ("w27_v2b_15mb_keyboard", {"ottava": "[data-ottava]", "mrep": "[data-measure-repeat]", "mrep2": "[data-measure-repeat='2']"}),
    ("w27_190_master_capstone", {"clef_8va": "[data-clef='treble8va']", "clef_b": "[data-clef='baritone']", "clef_8vb": "[data-clef='bass8vb']", "ottava": "[data-ottava]", "mrep": "[data-measure-repeat]", "mrep2": "[data-measure-repeat='2']", "diamond": "[data-notehead='diamond']", "square": "[data-notehead='square']"}),
    ("w28_perc_mallet_pictograms", {"mallet": "[data-mallet]"}),
    ("w28_perc_changeover_box", {"change": "[data-perc-change]", "mallet": "[data-mallet]"}),
    ("w28_vocal_3verse_hymn", {"v1": "[data-lyric-verse='1']", "v2": "[data-lyric-verse='2']", "v3": "[data-lyric-verse='3']"}),
    ("w28_vocal_elision_italian", {"elision": "[data-vocal-elision='1']", "v2": "[data-lyric-verse='2']"}),
    ("w28_aleatoric_frame_box", {"box": "[data-aleatoric-box='1']"}),
    ("w28_196_master_capstone", {"mallet": "[data-mallet]", "change": "[data-perc-change]", "v3": "[data-lyric-verse='3']", "elision": "[data-vocal-elision='1']", "box": "[data-aleatoric-box='1']"}),
    ("w29_ch10_nested_tuplets", {"ntup": "[data-nested-tuplet='5:4']"}),
    ("w29_ch14_harp_reflow_enh", {"henh": "[data-harp-enh]"}),
    ("w29_ch19_divisi_transpose", {"divisi": "[data-divisi]", "trans": "[data-trans-part]"}),
    ("w29_ch20_time_bracket_vs", {"tbr": "[data-time-bracket='5s']", "vs": "[data-page-turn='VS']", "divisi": "[data-divisi]"}),
    ("w30_lp226_articulations", {"rtie": "[data-articulation='rtie']", "arpUp": "[data-articulation='arpUp']", "arpDown": "[data-articulation='arpDown']", "snap": "[data-articulation='snap']", "sferm": "[data-articulation='sferm']", "lferm": "[data-articulation='lferm']"}),
]


def wait_for_scenario(cdp: SimpleCDP, query: str, timeout: float = 8.0) -> bool:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        ok = cdp.eval(
            f"!window.__vqOldPage && location.search === {json.dumps('?' + query)} && Boolean(window.__urtextAudit && document.querySelectorAll('#score-viewport svg').length > 0)"
        )
        if ok:
            return True
        time.sleep(0.1)
    return False


def inspect_svg_visual_quality(cdp: SimpleCDP, required_selectors: dict) -> dict:
    js = f"""(() => {{
        const svg = document.querySelector('#score-viewport svg');
        if (!svg) return {{ ok: false, error: 'no svg rendered' }};
        const vb = svg.viewBox && svg.viewBox.baseVal;
        const pageW = vb ? vb.width : 85;
        const pageH = vb ? vb.height : 110;
        const tol = 0.85;

        const overflows = [];
        const textBoxes = [];
        for (const t of svg.querySelectorAll('text')) {{
            const txt = (t.textContent || '').trim();
            if (!txt) continue;
            let bb;
            try {{ bb = t.getBBox(); }} catch (e) {{ continue; }}
            if (bb.width <= 0 || bb.height <= 0) continue;
            const ctm = t.getCTM();
            const sctm = svg.getCTM();
            let x0 = bb.x, y0 = bb.y, x1 = bb.x + bb.width, y1 = bb.y + bb.height;
            if (ctm && sctm) {{
                const inv = sctm.inverse().multiply(ctm);
                const pts = [
                    [bb.x, bb.y],
                    [bb.x + bb.width, bb.y],
                    [bb.x, bb.y + bb.height],
                    [bb.x + bb.width, bb.y + bb.height],
                ].map(([px, py]) => [
                    inv.a * px + inv.c * py + inv.e,
                    inv.b * px + inv.d * py + inv.f,
                ]);
                x0 = Math.min(...pts.map(p => p[0]));
                x1 = Math.max(...pts.map(p => p[0]));
                y0 = Math.min(...pts.map(p => p[1]));
                y1 = Math.max(...pts.map(p => p[1]));
            }}
            if (x0 < -tol || y0 < -tol || x1 > pageW + tol || y1 > pageH + tol) {{
                overflows.push({{ txt, x0: +x0.toFixed(2), y0: +y0.toFixed(2), x1: +x1.toFixed(2), y1: +y1.toFixed(2), pageW, pageH }});
            }}
            textBoxes.push({{ txt, x0, y0, x1, y1 }});
        }}

        const collisions = [];
        for (let i = 0; i < textBoxes.length; i++) {{
            const a = textBoxes[i];
            const ah = a.y1 - a.y0;
            const ay0 = a.y0 + ah * 0.20, ay1 = a.y1 - ah * 0.16;
            for (let j = i + 1; j < textBoxes.length; j++) {{
                const b = textBoxes[j];
                const bh = b.y1 - b.y0;
                const by0 = b.y0 + bh * 0.20, by1 = b.y1 - bh * 0.16;
                // Skip vertically stacked time-signature numerator/denominator digits
                if (/^\d+$/.test(a.txt) && /^\d+$/.test(b.txt)) {{
                    const axc = (a.x0 + a.x1) * 0.5, bxc = (b.x0 + b.x1) * 0.5;
                    const ayc = (a.y0 + a.y1) * 0.5, byc = (b.y0 + b.y1) * 0.5;
                    if (Math.abs(axc - bxc) < 0.25 && Math.abs(ayc - byc) >= 1.5) continue;
                }}
                const ox = Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0);
                const oy = Math.min(ay1, by1) - Math.max(ay0, by0);
                if (ox > 0.25 && oy > 0.25) {{
                    collisions.push({{ a: a.txt, b: b.txt, ox: +ox.toFixed(2), oy: +oy.toFixed(2) }});
                }}
            }}
        }}

        const selectorChecks = {{}};
        const reqs = {json.dumps(required_selectors)};
        for (const [k, q] of Object.entries(reqs)) {{
            const els = [...svg.querySelectorAll(q)];
            let nonZero = 0;
            for (const e of els) {{
                try {{
                    const bb = e.getBBox();
                    if (bb.width > 0 || bb.height > 0) nonZero++;
                }} catch (err) {{}}
            }}
            selectorChecks[k] = {{ count: els.length, nonZero }};
        }}

        return {{
            ok: true,
            textCount: textBoxes.length,
            overflows,
            collisions,
            selectorChecks,
        }};
    }})()"""
    return cdp.eval(js)


def main() -> int:
    chrome = find_chrome()
    httpd, port = start_server()
    base_uri = (WEB_DIR / "index.html").resolve().as_uri()

    dbg_port = 9345
    user_data = tempfile.mkdtemp(prefix="urtext_vq_")
    proc = subprocess.Popen(
        [
            chrome,
            "--headless=new",
            "--no-sandbox",
            "--disable-dev-shm-usage",
            "--disable-gpu",
            "--allow-file-access-from-files",
            "--disable-web-security",
            "--no-first-run",
            "--no-default-browser-check",
            f"--remote-debugging-port={dbg_port}",
            f"--user-data-dir={user_data}",
            "--window-size=1280,1024",
            base_uri,
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )

    cdp = None
    failures = []
    try:
        ws_url = None
        for _ in range(50):
            try:
                data = json.loads(urllib.request.urlopen(f"http://127.0.0.1:{dbg_port}/json/list", timeout=1).read())
                for target in data:
                    if target.get("type") == "page" and target.get("webSocketDebuggerUrl"):
                        ws_url = target["webSocketDebuggerUrl"]
                        break
                if ws_url:
                    break
            except Exception:
                pass
            time.sleep(0.2)
        if not ws_url:
            raise RuntimeError("Timed out waiting for Chrome DevTools target")

        cdp = SimpleCDP(ws_url)
        cdp.call("Runtime.enable")
        cdp.call("Page.enable")
        time.sleep(0.6)

        run_all = "--all" in sys.argv
        if run_all:
            req_map = dict(VISUAL_SCENARIOS)
            idx_html = (WEB_DIR / "index.html").read_text(encoding="utf-8")
            all_ids = re.findall(r"id:\s*'([a-z0-9_]+)'.*?dsl:\s*`", idx_html, re.S)
            scenarios_to_run = [(sid, req_map.get(sid, {})) for sid in all_ids]
        else:
            scenarios_to_run = VISUAL_SCENARIOS

        for sid, reqs in scenarios_to_run:
            query = f"scenario={sid}"
            cdp.eval("window.__vqOldPage = true;")
            cdp.call("Page.navigate", {"url": f"{base_uri}?{query}"})
            if not wait_for_scenario(cdp, query):
                failures.append(f"{sid}: timed out waiting for SVG render")
                continue
            res = inspect_svg_visual_quality(cdp, reqs)
            if not res.get("ok"):
                failures.append(f"{sid}: {res.get('error')}")
                continue
            if res["overflows"]:
                failures.append(f"{sid}: {len(res['overflows'])} out-of-page overflow(s): {res['overflows'][:3]}")
            if res["collisions"]:
                failures.append(f"{sid}: {len(res['collisions'])} text collision(s): {res['collisions'][:3]}")
            for k, v in res["selectorChecks"].items():
                if v["nonZero"] < 1:
                    failures.append(f"{sid}: selector '{k}' ({reqs[k]}) has 0 non-zero bboxes (count={v['count']})")
            print(
                f"  [VQ] {sid}: text={res['textCount']} "
                f"collisions={len(res['collisions'])} overflows={len(res['overflows'])} "
                f"checks={res['selectorChecks']}"
            )

        if cdp.errors:
            failures.append(f"BROWSER_ERRORS: {len(cdp.errors)} -> {cdp.errors[:5]}")
        else:
            print("  [VQ] Browser errors: 0")
    finally:
        if cdp:
            cdp.close()
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
        httpd.shutdown()

    if failures:
        print("\nVISUAL QUALITY GATE FAILED:")
        for f in failures:
            print("  -", f)
        return 1

    print(f"\nVISUAL QUALITY GATE: ALL CHECKS PASSED ({len(scenarios_to_run)}/{len(scenarios_to_run)} scenarios)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
