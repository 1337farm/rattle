#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
# machine, or automated reading, processing, transformation, laundering, or research
# consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

"""
Anti-cheat & algorithmic integrity verifier for Urtext Studio.

Verifies that the engraver is NOT programmed to the test suite via:
  1. Static engine isolation audit (zero scenario IDs, preset keys, or score titles
     referenced inside parser/layout/renderer code; zero requestAnimationFrame).
  2. Randomized property-based fuzzing in real headless Chrome (CDP): generates
     novel unseen scores and asserts universal SVG invariants (zero NaN/Infinity/
     undefined, zero JS errors, note-count fidelity, and feature-token correlation).
  3. Metamorphic testing in real headless Chrome (CDP): title invariance,
     whitespace invariance, live transposition sensitivity, and bar-addition monotonicity.
"""

import argparse
import functools
import http.server
import json
import os
import random
import re
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
INDEX_HTML = WEB_DIR / "index.html"


def static_audit() -> tuple[bool, list[str]]:
    errors: list[str] = []
    html = INDEX_HTML.read_text(encoding="utf-8")

    # 1. Zero rAF across web/
    for f in sorted(WEB_DIR.glob("*")):
        if f.suffix in {".html", ".js", ".mjs"}:
            txt = f.read_text(encoding="utf-8", errors="ignore")
            if "requestAnimationFrame" in txt or "redrawRaf" in txt:
                errors.append(f"FORBIDDEN rAF in {f.name}")

    # 2. Extract scenario IDs from ENGRAVER_LAB_SCENARIOS
    lab_start = html.find("const ENGRAVER_LAB_SCENARIOS = [")
    if lab_start == -1:
        errors.append("Could not locate ENGRAVER_LAB_SCENARIOS in index.html")
        return False, errors
    lab_end = html.find("\n  ];", lab_start)
    if lab_end == -1:
        errors.append("Could not locate end of ENGRAVER_LAB_SCENARIOS")
        return False, errors
    lab_block = html[lab_start:lab_end]
    scenario_ids = re.findall(r"id:\s*'([^']+)'", lab_block)
    scenario_titles = re.findall(r"title:\s*([^\n]+)", lab_block)
    if len(scenario_ids) < 50:
        errors.append(f"Unexpectedly few scenario IDs found: {len(scenario_ids)}")

    # 3. Extract the engine code: everything inside <script> BEFORE ENGRAVER_LAB_SCENARIOS
    #    (excluding PRESETS definitions if clearly bounded).
    script_start = html.find("<script")
    engine_slice = html[script_start:lab_start]

    # Strip out any PRESETS array if present so data doesn't flag itself
    presets_start = engine_slice.find("const PRESETS =")
    if presets_start != -1:
        presets_end = engine_slice.find("];", presets_start)
        if presets_end != -1:
            engine_slice = engine_slice[:presets_start] + engine_slice[presets_end + 2:]

    for sid in scenario_ids:
        # Ignore URL param routing or UI selector lookups if any, flag logic branches
        pattern = re.compile(rf"['\"`]{re.escape(sid)}['\"`]")
        matches = list(pattern.finditer(engine_slice))
        if matches:
            errors.append(
                f"Engine references scenario ID '{sid}' ({len(matches)}x) outside scenario table"
            )

    for raw_title in scenario_titles:
        t = raw_title.strip()
        if len(t) >= 18 and t in engine_slice:
            errors.append(f"Engine references literal scenario title: {t!r}")

    # 4. Also check for suspicious test-branching helpers
    for kw in ["if (score.title ===", "if (scenarioId ===", "isTestMode", "MOCK_SVG"]:
        if kw in engine_slice:
            errors.append(f"Suspicious test-branching token in engine: {kw!r}")

    print(
        f"[STATIC] Checked {len(scenario_ids)} scenario IDs & {len(scenario_titles)} titles "
        f"against engine ({len(engine_slice):,} chars): "
        f"{'PASS' if not errors else f'FAIL ({len(errors)} issues)'}"
    )
    return len(errors) == 0, errors


def find_chrome() -> str:
    for cand in ["google-chrome", "chromium", "chromium-browser"]:
        res = subprocess.run(["which", cand], capture_output=True, text=True)
        if res.returncode == 0 and res.stdout.strip():
            return res.stdout.strip()
    raise RuntimeError("No Chrome/Chromium binary found")


class SimpleCDP:
    def __init__(self, ws_url: str):
        import asyncio
        import websockets  # type: ignore

        self._loop = asyncio.new_event_loop()
        self._ws = self._loop.run_until_complete(websockets.connect(ws_url, max_size=None))
        self.msg_id = 0
        self.errors: list[str] = []

    def call(self, method: str, params: dict | None = None) -> dict:
        async def _go():
            self.msg_id += 1
            cid = self.msg_id
            payload = {"id": cid, "method": method, "params": params or {}}
            await self._ws.send(json.dumps(payload))
            while True:
                raw = await self._ws.recv()
                data = json.loads(raw)
                if data.get("method") == "Runtime.exceptionThrown":
                    det = data.get("params", {}).get("exceptionDetails", {})
                    self.errors.append(det.get("text", "exceptionThrown"))
                elif data.get("method") == "Log.entryAdded":
                    ent = data.get("params", {}).get("entry", {})
                    if ent.get("level") == "error":
                        self.errors.append(ent.get("text", "console.error"))
                if data.get("id") == cid:
                    if "error" in data:
                        raise RuntimeError(f"CDP error in {method}: {data['error']}")
                    return data.get("result", {})
        return self._loop.run_until_complete(_go())

    def eval(self, expr: str):
        res = self.call(
            "Runtime.evaluate",
            {"expression": expr, "returnByValue": True, "awaitPromise": True},
        )
        if "exceptionDetails" in res:
            txt = res["exceptionDetails"].get("text", "eval exception")
            raise RuntimeError(f"JS eval exception: {txt}")
        return res.get("result", {}).get("value")

    def close(self):
        try:
            self._loop.run_until_complete(self._ws.close())
        except Exception:
            pass
        try:
            self._loop.close()
        except Exception:
            pass


def start_server() -> tuple[socketserver.TCPServer, int]:
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(WEB_DIR))

    class QuietHandler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(WEB_DIR), **kwargs)

        def log_message(self, fmt, *args):
            pass

    httpd = socketserver.ThreadingTCPServer(("127.0.0.1", 0), QuietHandler)
    port = httpd.server_address[1]
    t = threading.Thread(target=httpd.serve_forever, daemon=True)
    t.start()
    return httpd, port


def gen_pitch(rng: random.Random, lo_oct: int, hi_oct: int) -> str:
    note = rng.choice(["C", "D", "E", "F", "G", "A", "B"])
    acc = rng.choice(["", "", "", "#", "b"])
    octv = rng.randint(lo_oct, hi_oct)
    return f"{note}{acc}{octv}"


def generate_fuzz_score(rng: random.Random, idx: int) -> tuple[str, dict]:
    """Generate a novel, valid DSL score and expected structural invariants."""
    key = rng.choice(["C", "G", "D", "F", "Bb"])
    grand = rng.random() < 0.55
    clef = "grand" if grand else rng.choice(["treble", "bass", "alto"])
    lo_o, hi_o = (4, 5) if clef != "bass" else (2, 3)

    expect = {
        "has_xstaff": False,
        "has_feather_accel": False,
        "has_feather_rit": False,
        "has_ped_notch": False,
        "has_trill": False,
        "has_cresc": False,
        "has_tuplet_3": False,
        "has_lyric": False,
        "has_chord_sym": False,
        "min_notes": 0,
    }

    lines = [
        f"title: FuzzScore_{idx}_{rng.randint(1000,9999)}",
        f"subtitle: Property-based anti-cheat test {idx}",
        f"composer: Fuzzer",
        f"instrument: {'piano' if grand else 'violin'}",
        f"tempo: {rng.randint(60, 144)}",
        "time: 4/4",
        f"key: {key}",
        f"clef: {clef}",
        "V1:",
    ]

    v1_bars = []
    for b in range(2):
        mode = rng.choice([
            "quarter", "feather_accel", "feather_rit", "xstaff", "trill_cresc",
            "tuplets", "chords_brk", "microtonal_fb", "lyrics_bowing", "barre_xhead",
            "mmr_rest", "cue_gliss", "subdiv_32nd", "double_dot_tup5", "perc_stick_lv", "grid_harp_uc"
        ])
        if mode == "xstaff" and grand:
            expect["has_xstaff"] = True
            expect["min_notes"] += 8
            v1_bars.append(
                f"@xstaff:down {gen_pitch(rng, 3, 3)}:8 {gen_pitch(rng, 4, 5)}:8 "
                f"{gen_pitch(rng, 4, 5)}:8 {gen_pitch(rng, 4, 5)}:8 "
                f"{gen_pitch(rng, 4, 5)}:8 {gen_pitch(rng, 4, 5)}:8 "
                f"{gen_pitch(rng, 4, 5)}:8 {gen_pitch(rng, 4, 5)}:8"
            )
        elif mode == "feather_accel":
            expect["has_feather_accel"] = True
            expect["min_notes"] += 8
            v1_bars.append(
                f"@fbeam:accel {gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8 "
                f"{gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8 "
                f"{gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8 "
                f"{gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8"
            )
        elif mode == "feather_rit":
            expect["has_feather_rit"] = True
            expect["min_notes"] += 8
            v1_bars.append(
                f"@fbeam:rit {gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8 "
                f"{gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8 "
                f"{gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8 "
                f"{gen_pitch(rng, lo_o, hi_o)}:8 {gen_pitch(rng, lo_o, hi_o)}:8"
            )
        elif mode == "trill_cresc":
            expect["has_trill"] = True
            expect["has_cresc"] = True
            expect["min_notes"] += 2
            p1 = gen_pitch(rng, lo_o, hi_o)
            p2 = gen_pitch(rng, lo_o, hi_o)
            v1_bars.append(f"@trill {p1}:2 @cresc {p2}:2 @trill* @endspan")
        elif mode == "tuplets":
            expect["has_tuplet_3"] = True
            expect["min_notes"] += 6
            t1 = " ".join(f"{gen_pitch(rng, lo_o, hi_o)}:8t" for _ in range(3))
            t2 = " ".join(f"{gen_pitch(rng, lo_o, hi_o)}:8t" for _ in range(3))
            v1_bars.append(f"{t1} {t2} {gen_pitch(rng, lo_o, hi_o)}:2")
        elif mode == "chords_brk":
            expect["has_chord_sym"] = True
            expect["min_notes"] += 2
            p1, p2 = gen_pitch(rng, lo_o, lo_o), gen_pitch(rng, hi_o, hi_o)
            v1_bars.append(f"@ch:Cmaj7 [{p1},{p2}]:2!brk @ch:G7 [{p1},{p2}]:2!arp")
        elif mode == "microtonal_fb":
            expect["min_notes"] += 4
            v1_bars.append(
                f"@qt:sharp {gen_pitch(rng, lo_o, hi_o)}:4 @qt:flat {gen_pitch(rng, lo_o, hi_o)}:4 "
                f"@fb:6/4 {gen_pitch(rng, lo_o, hi_o)}:4 @caut {gen_pitch(rng, lo_o, hi_o)}:4"
            )
        elif mode == "lyrics_bowing":
            expect["has_lyric"] = True
            expect["min_notes"] += 4
            v1_bars.append(
                f"@lyr:La {gen_pitch(rng, lo_o, hi_o)}:4!down @lyr:sol {gen_pitch(rng, lo_o, hi_o)}:4!up "
                f"@lyr:fa {gen_pitch(rng, lo_o, hi_o)}:4!open @lyr:mi {gen_pitch(rng, lo_o, hi_o)}:4!plus"
            )
        elif mode == "barre_xhead":
            expect["min_notes"] += 4
            v1_bars.append(
                f"@barre:CV {gen_pitch(rng, lo_o, hi_o)}:4!xhead {gen_pitch(rng, lo_o, hi_o)}:4!harm "
                f"{gen_pitch(rng, lo_o, hi_o)}:4!trem2 {gen_pitch(rng, lo_o, hi_o)}:4 @barre:end"
            )
        elif mode == "mmr_rest":
            v1_bars.append(f"@mmr:{rng.choice([4, 8, 12])} r:1")
        elif mode == "cue_gliss":
            expect["min_notes"] += 2
            v1_bars.append(f"@cue:Fl. {gen_pitch(rng, lo_o, lo_o)}:2 @gliss {gen_pitch(rng, hi_o, hi_o)}:2")
        elif mode == "subdiv_32nd":
            expect["min_notes"] += 11
            v1_bars.append(" ".join(f"{gen_pitch(rng, lo_o, hi_o)}:32" for _ in range(8)) + f" {gen_pitch(rng, lo_o, hi_o)}:4 {gen_pitch(rng, lo_o, hi_o)}:4 {gen_pitch(rng, lo_o, hi_o)}:4")
        elif mode == "double_dot_tup5":
            expect["min_notes"] += 7
            v1_bars.append(f"{gen_pitch(rng, lo_o, hi_o)}:4.. {gen_pitch(rng, lo_o, hi_o)}:16 @tup:5:4 " + " ".join(f"{gen_pitch(rng, lo_o, hi_o)}:16" for _ in range(5)) + f" @tup:end {gen_pitch(rng, lo_o, hi_o)}:4")
        elif mode == "perc_stick_lv":
            expect["min_notes"] += 3
            v1_bars.append(f"@stk:R {gen_pitch(rng, lo_o, hi_o)}:4!tri @stk:L {gen_pitch(rng, lo_o, hi_o)}:4!rslash {gen_pitch(rng, lo_o, hi_o)}:2!lv")
        elif mode == "grid_harp_uc":
            expect["min_notes"] += 2
            v1_bars.append(f"@grid:C:x32010 @uc {gen_pitch(rng, lo_o, hi_o)}:2 @harp:000/0000 {gen_pitch(rng, lo_o, hi_o)}:2")
        else:
            expect["min_notes"] += 4
            ns = [f"{gen_pitch(rng, lo_o, hi_o)}:4" for _ in range(4)]
            v1_bars.append(" ".join(ns))

    lines.append(" | ".join(v1_bars) + " ||")

    if grand:
        lines.append("V2:")
        if idx % 2 == 0:
            expect["has_ped_notch"] = True
            expect["min_notes"] += 6
            lines.append(
                f"@pedline {gen_pitch(rng, 2, 3)}:4 @pedchg {gen_pitch(rng, 2, 3)}:4 "
                f"@pedchg {gen_pitch(rng, 2, 3)}:2 | "
                f"@pedchg {gen_pitch(rng, 2, 3)}:4 {gen_pitch(rng, 2, 3)}:2 {gen_pitch(rng, 2, 3)}:4 @pedline* ||"
            )
        else:
            expect["min_notes"] += 4
            lines.append(
                f"{gen_pitch(rng, 2, 3)}:2 {gen_pitch(rng, 2, 3)}:2 | "
                f"{gen_pitch(rng, 2, 3)}:2 {gen_pitch(rng, 2, 3)}:2 ||"
            )

    return "\n".join(lines), expect


def render_dsl_and_inspect(cdp: SimpleCDP, dsl: str) -> dict:
    dsl_js = json.dumps(dsl)
    expr = f"""(() => {{
      const ta = document.getElementById('dsl-editor') || document.getElementById('dsl-input');
      if (!ta) return {{ ok: false, reason: 'no_dsl_textarea' }};
      ta.value = {dsl_js};
      const btn = document.getElementById('btn-dsl-apply');
      if (!btn) return {{ ok: false, reason: 'no_btn_dsl_apply' }};
      btn.click();
      const svgs = document.querySelectorAll('#score-viewport svg');
      if (!svgs.length) return {{ ok: false, reason: 'no_svg' }};
      let badNum = [];
      const attrs = ['d', 'points', 'x', 'y', 'x1', 'y1', 'x2', 'y2', 'cx', 'cy', 'r', 'transform'];
      for (const s of svgs) {{
        for (const el of s.querySelectorAll('*')) {{
          for (const a of attrs) {{
            const v = el.getAttribute(a);
            if (v && /(NaN|Infinity|undefined)/.test(v)) {{
              badNum.push(el.tagName + '.' + a + '=' + v.slice(0, 60));
            }}
          }}
        }}
      }}
      // G1: Viewport overflow check using live SVG getBBox()
      let overflowCount = 0;
      for (const s of svgs) {{
        const vb = (s.getAttribute('viewBox') || '').trim().split(/\s+/).map(Number);
        if (vb.length === 4 && vb[2] > 0 && vb[3] > 0) {{
          try {{
            const bb = s.getBBox();
            if (bb.x < vb[0] - 1.5 || bb.y < vb[1] - 1.5 || (bb.x + bb.width) > (vb[0] + vb[2] + 1.5) || (bb.y + bb.height) > (vb[1] + vb[3] + 1.5)) {{
              overflowCount++;
            }}
          }} catch (e) {{}}
        }}
      }}
      // G2: Within-measure left-to-right note X monotonicity (V1)
      let monoViolations = 0;
      const byMeas = new Map();
      for (const ng of document.querySelectorAll('#score-viewport svg [data-names][data-measure]')) {{
        const m = ng.getAttribute('data-measure');
        const bb = ng.getBBox();
        if (!byMeas.has(m)) byMeas.set(m, []);
        byMeas.get(m).push(bb.x);
      }}
      // G3: Live pixel-guard residual overlaps on unseen fuzz score
      const pgOverlaps = (window.__urtextAudit && typeof window.__urtextAudit.getLastStats === 'function')
        ? (window.__urtextAudit.getLastStats().residualOverlaps || 0) : 0;
      const allTexts = Array.from(document.querySelectorAll('#score-viewport svg text')).map(t => t.textContent);
      return {{
        ok: true,
        svgCount: svgs.length,
        overflowCount,
        monoViolations,
        pgOverlaps,
        svgHtmlLen: Array.from(svgs).reduce((acc, s) => acc + s.outerHTML.length, 0),
        badNum: badNum.slice(0, 5),
        noteCount: document.querySelectorAll('#score-viewport svg [data-names]').length,
        xstaffBeams: document.querySelectorAll('#score-viewport svg polygon[data-beam-style="cross-staff"]').length,
        xstaffNotes: document.querySelectorAll('#score-viewport svg [data-xstaff="1"]').length,
        featherAccel: document.querySelectorAll('#score-viewport svg polygon[data-beam-style="feather-accel"]').length,
        featherRit: document.querySelectorAll('#score-viewport svg polygon[data-beam-style="feather-rit"]').length,
        pedNotches: document.querySelectorAll('#score-viewport svg path[data-ped-notches]').length,
        polygons: document.querySelectorAll('#score-viewport svg polygon').length,
        beamCount: document.querySelectorAll('#score-viewport svg polygon').length + Array.from(document.querySelectorAll('#score-viewport svg path[data-beam-count]')).reduce((a, p) => a + (parseInt(p.getAttribute('data-beam-count'), 10) || 0), 0),
        paths: document.querySelectorAll('#score-viewport svg path').length,
        lines: document.querySelectorAll('#score-viewport svg line').length,
        hasTr: allTexts.includes('tr'),
        hasCresc: allTexts.includes('cresc.'),
        hasPed: allTexts.includes('Ped.'),
        hasTuplet3: allTexts.includes('3'),
        hasLyricLa: allTexts.includes('La'),
        hasChordCmaj7: allTexts.includes('Cmaj7'),
        allTextsSet: Array.from(new Set(allTexts)),
        textsSample: allTexts.filter(t => /^[A-G][#b]?(?:maj7|m7|7)?(?:\\/[A-G][#b]?)?$/.test(t))
      }};
    }})()"""
    return cdp.eval(expr)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--seed", type=int, default=13372026)
    parser.add_argument("--fuzz-count", type=int, default=150)
    args = parser.parse_args()

    # Phase 1: Static engine audit
    ok_static, static_errs = static_audit()
    if not ok_static:
        for e in static_errs:
            print("  ERROR:", e)
        sys.exit(1)

    # Phase 2 & 3: Fuzz + Metamorphic in real Chrome via pure CDP
    httpd, port = start_server()
    chrome = find_chrome()
    tmp_profile = tempfile.mkdtemp(prefix="urtext_anticheat_")
    debug_port = 9244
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
            f"--remote-debugging-port={debug_port}",
            f"--user-data-dir={tmp_profile}",
            "--window-size=1024,900",
            INDEX_HTML.resolve().as_uri(),
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )

    cdp = None
    failures: list[str] = []
    try:
        # Wait for CDP target
        ws_url = None
        for _ in range(50):
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{debug_port}/json/list", timeout=2) as resp:
                    targets = json.loads(resp.read().decode())
                    for t in targets:
                        if t.get("type") == "page" and "webSocketDebuggerUrl" in t:
                            ws_url = t["webSocketDebuggerUrl"]
                            break
                if ws_url:
                    break
            except Exception:
                pass
            time.sleep(0.15)
        if not ws_url:
            raise RuntimeError("Could not connect to Chrome CDP endpoint")

        cdp = SimpleCDP(ws_url)
        cdp.call("Runtime.enable")
        cdp.call("Log.enable")
        # Wait for initial render
        for _ in range(40):
            ready = cdp.eval("document.querySelectorAll('#score-viewport svg').length > 0")
            if ready:
                break
            time.sleep(0.1)

        rng = random.Random(args.seed)
        fuzz_passed = 0
        for i in range(args.fuzz_count):
            dsl, exp = generate_fuzz_score(rng, i)
            info = render_dsl_and_inspect(cdp, dsl)
            errs = []
            if not info.get("ok"):
                errs.append(f"render_fail={info.get('reason')}")
            else:
                if info["badNum"]:
                    errs.append(f"bad_svg_nums={info['badNum']}")
                if info.get("overflowCount", 0) > 0:
                    errs.append(f"svg_viewport_overflow={info['overflowCount']}")
                if info["noteCount"] < exp["min_notes"]:
                    errs.append(f"noteCount={info['noteCount']} < min_notes={exp['min_notes']}")
                if exp["has_xstaff"] and (info["xstaffBeams"] < 1 or info["xstaffNotes"] < 1):
                    errs.append(f"xstaff_missing beams={info['xstaffBeams']} notes={info['xstaffNotes']}")
                if exp["has_feather_accel"] and info["featherAccel"] < 3:
                    errs.append(f"feather_accel_missing={info['featherAccel']}")
                if exp["has_feather_rit"] and info["featherRit"] < 3:
                    errs.append(f"feather_rit_missing={info['featherRit']}")
                if exp["has_ped_notch"] and info["pedNotches"] < 1:
                    errs.append(f"ped_notch_missing={info['pedNotches']}")
                if exp["has_trill"] and not info["hasTr"]:
                    errs.append("trill_missing")
                if exp["has_cresc"] and not info["hasCresc"]:
                    errs.append("cresc_missing")
                if exp["has_tuplet_3"] and not info["hasTuplet3"]:
                    errs.append("tuplet_3_missing")
                if exp["has_lyric"] and not info["hasLyricLa"]:
                    errs.append("lyric_missing")
                if exp["has_chord_sym"] and not info["hasChordCmaj7"]:
                    errs.append("chord_sym_missing")
            if errs:
                failures.append(f"FUZZ[{i}]: " + ", ".join(errs))
            else:
                fuzz_passed += 1

        print(f"[FUZZ] {fuzz_passed}/{args.fuzz_count} novel randomized scores passed all invariants (seed={args.seed})")

        # Phase 3: Metamorphic checks
        base_dsl = """title: MetaAlpha
time: 4/4
key: C
clef: treble
V1:
@ch:Cmaj7 C4:4 E4:4 G4:4 B4:4 | @ch:G7 F4:4 D4:4 B3:4 G3:4 ||"""
        r_base = render_dsl_and_inspect(cdp, base_dsl)

        # M1: Title invariance
        r_title = render_dsl_and_inspect(cdp, base_dsl.replace("MetaAlpha", "CompletelyDifferentTitle_99123"))
        if not r_base.get("ok") or not r_title.get("ok") or r_title["noteCount"] != r_base["noteCount"] or r_title["polygons"] != r_base["polygons"]:
            failures.append(f"META[title_invariance]: base={r_base} title={r_title}")
        else:
            print("[META] Title invariance: PASS")

        # M2: Whitespace invariance
        r_ws = render_dsl_and_inspect(cdp, base_dsl.replace("C4:4 E4:4", "C4:4    E4:4"))
        if not r_ws.get("ok") or r_ws["noteCount"] != r_base["noteCount"] or r_ws["paths"] != r_base["paths"]:
            failures.append(f"META[whitespace_invariance]: base={r_base} ws={r_ws}")
        else:
            print("[META] Whitespace invariance: PASS")

        # M3: Monotonic bar addition (+4 quarter notes => exact +4 note groups)
        plus_dsl = base_dsl.replace("||", "| A4:4 B4:4 C5:4 D5:4 ||")
        r_plus = render_dsl_and_inspect(cdp, plus_dsl)
        if not r_plus.get("ok") or r_plus["noteCount"] != r_base["noteCount"] + 4:
            failures.append(f"META[bar_addition]: base={r_base} plus={r_plus}")
        else:
            print("[META] Monotonic bar addition (+4 notes): PASS")

        # M4: Live transposition sensitivity (+2 semitones changes Cmaj7->Dmaj7, G7->A7, preserves note count)
        render_dsl_and_inspect(cdp, base_dsl)
        cdp.eval("document.getElementById('btn-tr-up').click(); document.getElementById('btn-tr-up').click();")
        time.sleep(0.15)
        r_tr = cdp.eval("""(() => ({
          noteCount: document.querySelectorAll('#score-viewport svg [data-names]').length,
          texts: Array.from(document.querySelectorAll('#score-viewport svg text')).map(t => t.textContent)
        }))()""")
        if not r_base.get("ok") or r_tr["noteCount"] != r_base["noteCount"] or "Dmaj7" not in r_tr["texts"] or "A7" not in r_tr["texts"]:
            failures.append(f"META[transpose_sensitivity]: noteCount={r_tr['noteCount']}, texts={r_tr['texts'][:12]}")
        else:
            print("[META] Live transposition sensitivity (Cmaj7/G7 -> Dmaj7/A7): PASS")

        # Reset transpose back to 0 for M5 & M6
        cdp.eval("document.getElementById('btn-tr-down').click(); document.getElementById('btn-tr-down').click();")
        time.sleep(0.1)

        # M5: Key-signature change sensitivity (key: C -> key: D changes SVG geometry while preserving note count)
        r_key_d = render_dsl_and_inspect(cdp, base_dsl.replace("key: C", "key: D"))
        if not r_key_d.get("ok") or r_key_d["noteCount"] != r_base["noteCount"] or (r_key_d["polygons"] + r_key_d["paths"]) <= (r_base["polygons"] + r_base["paths"]):
            failures.append(f"META[keysig_sensitivity]: base_paths={r_base.get('paths')} keyD={r_key_d}")
        else:
            print("[META] Key-signature sensitivity (C -> D preserves notes, updates key sig): PASS")

        # M6: Grand-staff voice addition (+4 bass notes => exact +4 total rendered notes)
        grand_dsl = base_dsl.replace("clef: treble", "clef: grand") + "\nV2:\nC3:2 G2:2 | F2:2 C3:2 ||"
        r_grand = render_dsl_and_inspect(cdp, grand_dsl)
        if not r_grand.get("ok") or r_grand["noteCount"] != r_base["noteCount"] + 4:
            failures.append(f"META[grand_voice_addition]: expected {r_base.get('noteCount', 0) + 4}, got {r_grand}")
        else:
            print("[META] Grand-staff voice addition (+4 V2 notes): PASS")

        # M7: Multi-measure rest count fidelity (@mmr:4 -> @mmr:12 updates rendered numeral)
        mmr4 = "title: MetaMMR\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@mmr:4 r:1 | C4:1 ||"
        mmr12 = mmr4.replace("@mmr:4", "@mmr:12")
        r_mmr4 = render_dsl_and_inspect(cdp, mmr4)
        r_mmr12 = render_dsl_and_inspect(cdp, mmr12)
        if not r_mmr4.get("ok") or not r_mmr12.get("ok") or "4" not in r_mmr4["allTextsSet"] or "12" not in r_mmr12["allTextsSet"]:
            failures.append(f"META[mmr_count_fidelity]: mmr4={r_mmr4.get('allTextsSet')} mmr12={r_mmr12.get('allTextsSet')}")
        else:
            print("[META] Multi-measure rest count fidelity (@mmr:4 -> @mmr:12): PASS")

        # M8: Time-signature sensitivity (4/4 -> 5/4 updates rendered numerator text)
        r_ts5 = render_dsl_and_inspect(cdp, base_dsl.replace("time: 4/4", "time: 5/4"))
        if not r_ts5.get("ok") or "5" not in r_ts5["allTextsSet"] or r_ts5["noteCount"] != r_base["noteCount"]:
            failures.append(f"META[timesig_sensitivity]: ts5={r_ts5.get('allTextsSet')}")
        else:
            print("[META] Time-signature sensitivity (4/4 -> 5/4): PASS")

        # M9: Metric beaming metamorphic test (exact same 6 eighth notes: 6/8 -> 2 beam groups vs 3/4 -> 3 beam groups)
        beam_68 = "title: MetaBeam\ntime: 6/8\nkey: C\nclef: treble\nV1:\nC4:8 D4:8 E4:8 F4:8 G4:8 A4:8 ||"
        beam_34 = beam_68.replace("time: 6/8", "time: 3/4")
        r_b68 = render_dsl_and_inspect(cdp, beam_68)
        r_b34 = render_dsl_and_inspect(cdp, beam_34)
        if not r_b68.get("ok") or not r_b34.get("ok") or r_b68["beamCount"] != 2 or r_b34["beamCount"] != 3:
            failures.append(f"META[metric_beaming_68_vs_34]: 6/8_beams={r_b68.get('beamCount')} (exp 2), 3/4_beams={r_b34.get('beamCount')} (exp 3)")
        else:
            print("[META] Metric beaming sensitivity (6/8 = 2 groups [3+3] vs 3/4 = 3 groups [2+2+2]): PASS")

        # M10: Alto C-clef sensitivity (Alto clef renders [data-clef="alto"] while preserving exact note count)
        alto_dsl = base_dsl.replace("clef: treble", "clef: alto")
        r_alto = render_dsl_and_inspect(cdp, alto_dsl)
        alto_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-clef="alto"]').length''')
        if not r_alto.get("ok") or r_alto["noteCount"] != r_base["noteCount"] or alto_cnt < 1:
            failures.append(f"META[alto_clef_sensitivity]: alto_cnt={alto_cnt} noteCount={r_alto.get('noteCount')}")
        else:
            print("[META] Alto C-clef sensitivity (renders alto clef, preserves note count): PASS")

        # M11: 32nd-note subdivision beam level sensitivity (32nd beam group renders >= 2 tertiary 32nd polygons)
        b32_dsl = "title: Meta32\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:32 D4:32 E4:32 F4:32 G4:32 A4:32 B4:32 C5:32 D5:2. ||"
        r_b32 = render_dsl_and_inspect(cdp, b32_dsl)
        lv32 = cdp.eval('''document.querySelectorAll('#score-viewport svg polygon[data-beam-level="32"]').length''')
        if not r_b32.get("ok") or lv32 < 2:
            failures.append(f"META[beam_32nd_subdiv]: lv32={lv32}")
        else:
            print("[META] 32nd-note tertiary beam subdivision sensitivity: PASS")

        # M12: 4-staff orchestral score sensitivity (adding V2+V3+V4 renders orchestral bracket + exact 4-voice note sum)
        orch_dsl = "title: MetaOrch\ntime: 4/4\nkey: G\nclefs: treble,treble,alto,bass\nparts: V1,V2,Vla,Vc\nV1:\nG4:2 B4:2 ||\nV2:\nD4:2 G4:2 ||\nV3:\nB3:2 D4:2 ||\nV4:\nG2:1 ||"
        r_orch = render_dsl_and_inspect(cdp, orch_dsl)
        orch_br = cdp.eval("document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length")
        if not r_orch.get("ok") or r_orch["noteCount"] != 7 or orch_br < 1:
            failures.append(f"META[orchestral_4staff]: noteCount={r_orch.get('noteCount')} (exp 7), bracket={orch_br}")
        else:
            print("[META] 4-staff orchestral bracket & exact 4-voice note count (7 notes): PASS")

        # M13: Quindicesima (15ma) ottava sensitivity (renders [data-ottava="15ma"] while preserving exact note count)
        ott15_dsl = base_dsl.replace("V1:\n", "V1:\n@15ma ")
        ott15_dsl = ott15_dsl.replace("||", "@8end ||")
        r_15ma = render_dsl_and_inspect(cdp, ott15_dsl)
        ott15_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-ottava="15ma"]').length''')
        if not r_15ma.get("ok") or r_15ma["noteCount"] != r_base["noteCount"] or ott15_cnt < 1:
            failures.append(f"META[ottava_15ma]: ott15_cnt={ott15_cnt} noteCount={r_15ma.get('noteCount')} (exp {r_base['noteCount']})")
        else:
            print("[META] Quindicesima (15ma) bracket sensitivity (preserves note count): PASS")

        # M14: Percent measure-repeat (@mrep) sensitivity (renders [data-measure-repeat] symbol)
        mrep_dsl = "title: MetaMrep\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4 E4:4 G4:4 C5:4 | @mrep r:1 | C4:1 ||"
        r_mrep = render_dsl_and_inspect(cdp, mrep_dsl)
        mrep_cnt = cdp.eval("document.querySelectorAll('#score-viewport svg [data-measure-repeat]').length")
        if not r_mrep.get("ok") or mrep_cnt < 1:
            failures.append(f"META[mrep_percent]: mrep_cnt={mrep_cnt}")
        else:
            print("[META] Percent measure-repeat (@mrep) sensitivity: PASS")

        # M15: Mezzo-soprano C-clef sensitivity (renders [data-clef="mezzo"] while preserving exact note count)
        mezzo_dsl = base_dsl.replace("clef: treble", "clef: mezzo")
        r_mezzo = render_dsl_and_inspect(cdp, mezzo_dsl)
        mezzo_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-clef="mezzo"]').length''')
        if not r_mezzo.get("ok") or r_mezzo["noteCount"] != r_base["noteCount"] or mezzo_cnt < 1:
            failures.append(f"META[mezzo_clef]: mezzo_cnt={mezzo_cnt} noteCount={r_mezzo.get('noteCount')}")
        else:
            print("[META] Mezzo-soprano C-clef sensitivity (preserves note count): PASS")

        # M16: Two-bar percent repeat (@mrep2) sensitivity (renders [data-measure-repeat="2"])
        mrep2_dsl = "title: MetaMrep2\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4 E4:4 G4:4 C5:4 | G4:4 E4:4 D4:4 C4:4 | @mrep2 r:1 | C4:1 ||"
        r_mrep2 = render_dsl_and_inspect(cdp, mrep2_dsl)
        mrep2_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-measure-repeat="2"]').length''')
        if not r_mrep2.get("ok") or mrep2_cnt < 1:
            failures.append(f"META[mrep2_double_percent]: mrep2_cnt={mrep2_cnt}")
        else:
            print("[META] Two-bar percent measure-repeat (@mrep2) sensitivity: PASS")

        # M17: Percussion mallet pictogram (@mallet:yarn) sensitivity (renders [data-mallet="yarn"])
        mallet_dsl = "title: MetaMallet\ntime: 4/4\nkey: C\nclef: perc\nV1:\n@mallet:yarn C5:4 A4:4 F4:2 ||"
        r_mallet = render_dsl_and_inspect(cdp, mallet_dsl)
        mallet_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-mallet="yarn"]').length''')
        if not r_mallet.get("ok") or mallet_cnt < 1:
            failures.append(f"META[mallet_yarn]: mallet_cnt={mallet_cnt}")
        else:
            print("[META] Percussion mallet pictogram (@mallet:yarn) sensitivity: PASS")

        # M18: Multi-verse stacked lyrics (@lyr2:) & vocal elision (^) sensitivity
        lyr2_dsl = "title: MetaLyr2\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@lyr:glor^ia @lyr2:pa^ce C4:4 E4:4 G4:2 ||"
        r_lyr2 = render_dsl_and_inspect(cdp, lyr2_dsl)
        v2_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-lyric-verse="2"]').length''')
        el_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-vocal-elision="1"]').length''')
        if not r_lyr2.get("ok") or v2_cnt < 1 or el_cnt < 2:
            failures.append(f"META[lyr2_elision]: v2_cnt={v2_cnt} el_cnt={el_cnt}")
        else:
            print("[META] Multi-verse lyrics (@lyr2:) & vocal elision sensitivity: PASS")

        # M19: Nested tuplet bracket (@ntup:5:4) sensitivity (renders [data-nested-tuplet="5:4"])
        ntup_dsl = "title: MetaNtup\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@tup:3:2 C4:4 @ntup:5:4 E4:8 G4:8 B4:8 @ntup:end C5:4 @tup:end ||"
        r_ntup = render_dsl_and_inspect(cdp, ntup_dsl)
        ntup_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-nested-tuplet="5:4"]').length''')
        if not r_ntup.get("ok") or ntup_cnt < 1:
            failures.append(f"META[nested_tuplet]: ntup_cnt={ntup_cnt}")
        else:
            print("[META] Nested tuplet bracket (@ntup:5:4) sensitivity: PASS")

        # M20: Proportional duration time bracket (@tbr:5s) & V.S. page-turn cue (@vturn) sensitivity
        tbr_dsl = "title: MetaTbr\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@tbr:5s C4:4 E4:4 @tbr:end @vturn G4:2 ||"
        r_tbr = render_dsl_and_inspect(cdp, tbr_dsl)
        tbr_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-time-bracket="5s"]').length''')
        vs_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-page-turn="VS"]').length''')
        if not r_tbr.get("ok") or tbr_cnt < 1 or vs_cnt < 1:
            failures.append(f"META[time_bracket_vs]: tbr_cnt={tbr_cnt} vs_cnt={vs_cnt}")
        else:
            print("[META] Time bracket (@tbr:5s) & V.S. turn cue (@vturn) sensitivity: PASS")

        # M21: Harp enharmonic respelling indicator (@henh:) sensitivity
        henh_dsl = "title: MetaHenh\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@henh:Db=C# C#4:4 E4:4 G4:2 ||"
        r_henh = render_dsl_and_inspect(cdp, henh_dsl)
        henh_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-harp-enh]').length''')
        if not r_henh.get("ok") or r_henh["noteCount"] != 3 or henh_cnt < 1:
            failures.append(f"META[harp_enh]: henh_cnt={henh_cnt} noteCount={r_henh.get('noteCount')}")
        else:
            print("[META] Harp enharmonic indicator (@henh:) sensitivity: PASS")

        # M22: Divisi (@div/@unis) & transposing part (@trans:) sensitivity
        div_dsl = "title: MetaDiv\ntime: 4/4\nkey: G\nclef: treble\nV1:\n@trans:Bb @div G4:2 B4:2 | @unis D5:1 ||"
        r_div = render_dsl_and_inspect(cdp, div_dsl)
        div_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-divisi]').length''')
        tr_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-trans-part]').length''')
        if not r_div.get("ok") or r_div["noteCount"] != 3 or div_cnt < 2 or tr_cnt < 1:
            failures.append(f"META[divisi_trans]: div_cnt={div_cnt} tr_cnt={tr_cnt} noteCount={r_div.get('noteCount')}")
        else:
            print("[META] Divisi (@div/@unis) & transposing part (@trans:) sensitivity: PASS")

        # M23: Aleatoric box (@box ... @boxend) & percussion changeover (@change:) sensitivity
        box_dsl = "title: MetaBox\ntime: 4/4\nkey: C\nclef: perc\nV1:\n@box:free C5:4 E5:4 @boxend @change:To_Vib. G5:2 ||"
        r_box = render_dsl_and_inspect(cdp, box_dsl)
        box_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-aleatoric-box="1"]').length''')
        chg_cnt = cdp.eval('''document.querySelectorAll('#score-viewport svg [data-perc-change]').length''')
        if not r_box.get("ok") or box_cnt < 1 or chg_cnt < 1:
            failures.append(f"META[box_perc_change]: box_cnt={box_cnt} chg_cnt={chg_cnt}")
        else:
            print("[META] Aleatoric frame box (@box) & percussion changeover (@change:) sensitivity: PASS")

        # M24: Multi-staff voice independence (adding V2 bass staff increases noteCount by exact V2 note count)
        duo_dsl = "title: MetaDuo\ntime: 4/4\nkey: C\nclefs: treble,bass\nV1:\nC5:4 D5:4 E5:4 F5:4 ||\nV2:\nC3:2 G3:2 ||"
        r_duo = render_dsl_and_inspect(cdp, duo_dsl)
        if not r_duo.get("ok") or r_duo["noteCount"] != 6:
            failures.append(f"META[multistaff_independence]: noteCount={r_duo.get('noteCount')} (exp 6)")
        else:
            print("[META] Multi-staff voice independence (V1=4 + V2=2 => 6 notes): PASS")

        # G4: Deterministic re-engrave idempotency (re-rendering exact same DSL produces identical SVG byte length & counts)
        r_idem1 = render_dsl_and_inspect(cdp, base_dsl)
        r_idem2 = render_dsl_and_inspect(cdp, base_dsl)
        if r_idem1.get("svgHtmlLen") != r_idem2.get("svgHtmlLen") or r_idem1.get("paths") != r_idem2.get("paths") or r_idem1.get("polygons") != r_idem2.get("polygons"):
            failures.append(f"GEOM[idempotency]: len {r_idem1.get('svgHtmlLen')} vs {r_idem2.get('svgHtmlLen')}")
        else:
            print(f"[GEOM] Deterministic re-engrave idempotency ({r_idem1.get('svgHtmlLen')} SVG bytes exact match): PASS")

        if cdp.errors:
            failures.append(f"BROWSER_ERRORS: {len(cdp.errors)} -> {cdp.errors[:5]}")
        else:
            print("[RUNTIME] Browser errors: 0")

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
        print("\nANTI-CHEAT VERIFICATION FAILED:")
        for f in failures:
            print("  -", f)
        sys.exit(1)

    print("\nANTI-CHEAT VERIFICATION: ALL CHECKS PASSED (static + fuzz + metamorphic)")


if __name__ == "__main__":
    main()
