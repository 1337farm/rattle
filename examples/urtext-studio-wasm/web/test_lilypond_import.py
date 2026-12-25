#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""Native LilyPond (.ly/.ily) importer verification suite (Node + live Headless Chrome).

Tests `UrtextIO.importLilyPond` / `importLilyPondDetailed` across:
  1. All 60 `dual_suite/*.ly` files (exact event/measure/staff parity, 0 header diffs,
     and exact pitch+duration parity on non-directive cases).
  2. All 101 `lp226_verbatim/*.ly` unmodified upstream LilyPond v2.26 regression files.
  3. 22 synthetic LilyPond edge-case checks (keys, clefs, chords, 16th/32nd/64th/dotted
     durations, repeats, PianoStaff, variables, chordmode, R*N rests, warnings, fallbacks).
  4. All 161 `.ly` files round-tripped in live Headless Chrome (import -> engrave SVG check:
     0 errors, 0 DSL warnings, 0 NaN/Infinity/undefined).
  5. Live `#file-import-input` DOM ingestion flow (.ly, .ily, extensionless sniff, UTF-8 BOM).
"""

import json
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(WEB_DIR))
from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402


def get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=1.5) as resp:
                for t in json.loads(resp.read().decode("utf-8")):
                    if t.get("type") == "page" and t.get("webSocketDebuggerUrl"):
                        return t["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.15)
    raise RuntimeError(f"Could not connect to CDP port {port}")


def run_node_corpus_test() -> tuple[bool, dict]:
    js = r"""
const fs = require('fs');
const path = require('path');
const webDir = process.argv[1];
const UrtextIO = require(path.join(webDir, 'urtext_io.js'));

function parseHeader(dsl) {
  const h = {};
  for (const l of dsl.split('\n')) {
    const m = /^([a-zA-Z]+):\s*(.*)$/.exec(l.trim());
    if (m && !/^V\d+$/i.test(m[1])) h[m[1].toLowerCase()] = m[2].trim();
  }
  return h;
}
function stripNotes(dsl) {
  return dsl.split('\n')
    .filter(l => !/^(#|title:|composer:|tempo:|time:|key:|clef:|clefs:|parts:|V\d+:|$)/i.test(l.trim()))
    .join(' ').replace(/\|\||\||\s+/g, ' ').trim().split(' ')
    .filter(t => t && !t.startsWith('@'))
    .map(t => t.replace(/!.*$/, '')).join(' ');
}

const mf = JSON.parse(fs.readFileSync(path.join(webDir, 'dual_suite/manifest.json'), 'utf8'));
let dsOk = 0, dsHeaderDiffs = 0, dsExactPitchDur = 0;
const dsFails = [];
for (const c of mf.cases) {
  const ur = fs.readFileSync(path.join(webDir, 'dual_suite', c.files.urtext), 'utf8');
  const ly = fs.readFileSync(path.join(webDir, 'dual_suite', c.files.lilypond), 'utf8');
  const res = UrtextIO.importLilyPondDetailed(ly);
  const hasMrep = res.dsl.includes('@mrep r:1');
  const expEvents = (c.id === 'd08_percent_mrep' && hasMrep) ? c.expected_urtext_note_hits : c.note_count;
  const ok = (res.eventCount === expEvents && res.measureCount === c.measures && res.staves === c.staves);
  if (ok) dsOk++;
  else dsFails.push({ id: c.id, expEvents, gotEvents: res.eventCount, expM: c.measures, gotM: res.measureCount, expS: c.staves, gotS: res.staves });

  const hU = parseHeader(ur), hI = parseHeader(res.dsl);
  for (const k of ['clef', 'clefs', 'key', 'time', 'tempo']) {
    if (hU[k] && hU[k] !== hI[k]) { dsHeaderDiffs++; break; }
  }
  if (stripNotes(ur) === stripNotes(res.dsl)) dsExactPitchDur++;
}

const verbDir = path.join(webDir, 'lp226_verbatim');
const verbFiles = fs.existsSync(verbDir) ? fs.readdirSync(verbDir).filter(f => f.endsWith('.ly')).sort() : [];
let vOk = 0, vWithNotes = 0, vErr = 0;
for (const f of verbFiles) {
  try {
    const ly = fs.readFileSync(path.join(verbDir, f), 'utf8');
    const res = UrtextIO.importLilyPondDetailed(ly);
    if (res && res.dsl && res.dsl.includes('V1:')) vOk++;
    if (res.noteCount > 0) vWithNotes++;
  } catch (e) {
    vErr++;
  }
}

// Synthetic edge-case regression matrix (22 checks)
const regChecks = {
  d31_sixteenth: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(webDir, 'dual_suite/d31_sixteenth_beamed_runs.ly'), 'utf8')).dsl.includes('C4:16 D4:16 E4:16 F4:16'),
  d52_sixteenth: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(webDir, 'dual_suite/d52_sixteenth_arpeggio_e_major.ly'), 'utf8')).dsl.includes('E4:16 G#4:16 B4:16 E5:16'),
  dur_32_64: (() => {
    const d = UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ c'32 d'64 e'4. f'8.. }").dsl;
    return d.includes('C4:32') && d.includes('D4:64') && d.includes('E4:4.') && d.includes('F4:8..');
  })(),
  chord_16: UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ <c' e' g'>16. }").dsl.includes('[C4,E4,G4]:16.'),
  mmr_bars: UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ R1*4 R1*2 }").measureCount === 6,
  mmr_dotted: (() => {
    const r = UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ \\time 3/4 R2.*3 R2.*2 }");
    return r.measureCount === 5 && r.restCount === 5;
  })(),
  include_warn: UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n\\include \"english.ly\"\n{ c'4 d'4 }").warnings.some(w => w.includes('include')),
  trunc_5staves: (() => {
    const r = UrtextIO.importLilyPondDetailed("\\score { << \\new Staff { c'4 } \\new Staff { d'4 } \\new Staff { e'4 } \\new Staff { f'4 } \\new Staff { g'4 } >> }");
    return r.staves === 4 && r.warnings.some(w => w.includes('Truncated')) && !r.dsl.includes('V5:');
  })(),
  key_minor_flat: UrtextIO.importLilyPondDetailed("\\score { { \\key bes \\minor bes4 } }").dsl.includes('key: Bbm'),
  key_major_sharp: UrtextIO.importLilyPondDetailed("\\score { { \\key fis \\major fis'4 } }").dsl.includes('key: F#'),
  clef_alto: UrtextIO.importLilyPondDetailed("\\score { { \\clef alto c'4 } }").dsl.includes('clef: alto'),
  clef_tenor: UrtextIO.importLilyPondDetailed("\\score { { \\clef tenor c'4 } }").dsl.includes('clef: tenor'),
  repeat_percent: (() => {
    const r = UrtextIO.importLilyPondDetailed("\\score { { \\repeat percent 2 { c'4 d'4 } } }");
    return r.noteCount === 2 && r.dsl.includes('@mrep r:1');
  })(),
  repeat_unfold: UrtextIO.importLilyPondDetailed("\\score { { \\repeat unfold 3 { e'8 f'8 } } }").noteCount === 6,
  var_and_chordmode: (() => {
    const r = UrtextIO.importLilyPondDetailed("ch = \\chordmode { c1 d1:m7 }\n\\score { \\new Staff { \\ch } }");
    return r.noteCount >= 2;
  })(),
  diamond_head: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(webDir, 'dual_suite/d06_diamond_harmonics.ly'), 'utf8')).dsl.includes('G4:4!diamond B4:4!diamond'),
  square_head: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(webDir, 'dual_suite/d21_square_noteheads_chant.ly'), 'utf8')).dsl.includes('C4:4!sq D4:4!sq'),
  trill_ornament: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(webDir, 'dual_suite/d32_ornaments_trill_study.ly'), 'utf8')).dsl.includes('G4:2!tr'),
  tuplet_3_2: UrtextIO.importLilyPondDetailed("\\score { { \\tuplet 3/2 { c'8 d'8 e'8 } f'4 } }").dsl.includes('@tup:3:2 C4:8 D4:8 E4:8 @tup:end F4:4'),
  times_2_3: UrtextIO.importLilyPondDetailed("\\score { { \\times 2/3 { g'8 a'8 b'8 } c''4 } }").dsl.includes('@tup:3:2 G4:8 A4:8 B4:8 @tup:end C5:4'),
  long_articulations: UrtextIO.importLilyPondDetailed("\\score { { c'4\\staccato d'4\\tenuto e'4\\marcato f'4\\fermata } }").dsl.includes('C4:4!stac D4:4!ten E4:4!marc F4:4!ferm'),
  stacked_articulations_with_tie: UrtextIO.importLilyPondDetailed("\\score { { e'4-.->\\fermata~ e'4 } }").dsl.includes('E4:4!stac!acc!ferm~ E4:4'),
  deep_nested_tuplets_iterative: (() => {
    const deep = "\\tuplet 3/2 { ".repeat(20) + "c'8" + " }".repeat(20);
    const r = UrtextIO.importLilyPondDetailed(`\\score { { ${deep} } }`);
    return r.noteCount === 1 && r.dsl.includes('C4:8');
  })(),
  empty_fallback: (() => {
    const r = UrtextIO.importLilyPondDetailed("% just a comment\n\\version \"2.26.0\"\n");
    return r.dsl.includes('V1:') && r.dsl.includes('r:1') && r.warnings.length > 0;
  })(),
};
const regPassed = Object.values(regChecks).filter(Boolean).length;
const regTotal = Object.keys(regChecks).length;
const regOk = regPassed === regTotal;

console.log(JSON.stringify({
  ds_total: mf.cases.length,
  ds_ok: dsOk,
  ds_header_diffs: dsHeaderDiffs,
  ds_exact_pitch_dur: dsExactPitchDur,
  ds_fails: dsFails,
  verb_total: verbFiles.length,
  verb_ok: vOk,
  verb_with_notes: vWithNotes,
  verb_err: vErr,
  reg_checks: regChecks,
  reg_passed: regPassed,
  reg_total: regTotal,
  reg_ok: regOk,
}));
"""
    r = subprocess.run(["node", "-e", js, str(WEB_DIR)], capture_output=True, text=True)
    if r.returncode != 0:
        print("NODE ERROR:", r.stderr, file=sys.stderr)
        return False, {}
    data = json.loads(r.stdout.strip().splitlines()[-1])
    ok = (
        data["ds_ok"] == data["ds_total"]
        and data["ds_header_diffs"] == 0
        and data["ds_exact_pitch_dur"] >= 66
        and data["verb_ok"] == data["verb_total"]
        and data["verb_err"] == 0
        and data["verb_with_notes"] >= int(data["verb_total"] * 0.90)
        and data.get("reg_ok", False)
    )
    return ok, data


def run_browser_import_test() -> tuple[bool, int, int, int, int]:
    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chromium not found", file=sys.stderr)
        return False, 0, 0, 0, 0

    all_files = sorted((WEB_DIR / "dual_suite").glob("*.ly")) + sorted((WEB_DIR / "lp226_verbatim").glob("*.ly"))
    if not all_files:
        print("ERROR: No .ly files found", file=sys.stderr)
        return False, 0, 0, 0, 0

    port = 9295
    passed = 0
    dom_passed = 0
    dom_total = 4
    fails = []
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True, prefix="urtext_ly_imp_") as profile:
        proc = subprocess.Popen(
            [
                chrome,
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--allow-file-access-from-files",
                f"--remote-debugging-port={port}",
                f"--user-data-dir={profile}",
                f"file://{WEB_DIR / 'index.html'}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            cdp = SimpleCDP(get_ws_url(port))
            cdp.call("Runtime.enable")
            cdp.call("Page.enable")
            for _ in range(50):
                if cdp.eval("Boolean(window.UrtextIO && window.UrtextIO.importLilyPond && document.getElementById('dsl-editor') && document.querySelector('#score-viewport svg'))"):
                    break
                time.sleep(0.15)

            t0 = time.time()
            for s in all_files:
                ly_json = json.dumps(s.read_text(encoding="utf-8"))
                out = cdp.eval(f"""(() => {{
                    try {{
                        const dsl = window.UrtextIO.importLilyPond({ly_json});
                        document.getElementById('dsl-editor').value = dsl;
                        document.getElementById('btn-dsl-apply').click();
                        const svg = document.querySelector('#score-viewport svg');
                        if (!svg) return {{ ok: false, reason: 'no svg' }};
                        const html = svg.outerHTML;
                        const nonFinite = /\\bNaN\\b|\\bInfinity\\b|undefined/.test(html);
                        const status = (document.getElementById('dsl-status') || {{}}).textContent || '';
                        return {{ ok: !nonFinite && !status.includes('⚠') && html.length > 500, bytes: html.length, status }};
                    }} catch (e) {{
                        return {{ ok: false, reason: e.message }};
                    }}
                }})()""")
                if out and out.get("ok"):
                    passed += 1
                else:
                    fails.append((f"{s.parent.name}/{s.name}", out))
            dt = time.time() - t0
            print(f"Browser LilyPond import+engrave: {passed}/{len(all_files)} clean (issues={len(fails)}, {dt:.2f}s)")
            for name, info in fails[:15]:
                print(f"  [BROWSER FAIL] {name}: {info}")

            # Live DOM #file-import-input tests (.ly, .ily, extensionless sniff, UTF-8 BOM)
            dom_cases = [
                ("melody.ly", '\\version "2.26.0"\n\\score { { c\'4 d\'4 e\'4 f\'4 } }', "C4:4 D4:4 E4:4 F4:4"),
                ("fragment.ily", "\\relative c' { g4 a4 b4 c'4 }", "G3:4 A3:4 B3:4 C5:4"),
                ("noext_score", "\\score { { \\clef bass c4 d4 e4 f4 } }", "clef: bass"),
                ("bom_test.ly", "\ufeff\\version \"2.26.0\"\n{ c'16 d'16 e'16 f'16 }", "C4:16 D4:16 E4:16 F4:16"),
            ]
            for fname, content, expect_sub in dom_cases:
                res = cdp.eval(f"""(async () => {{
                    const inp = document.getElementById('file-import-input');
                    if (!inp || !inp.accept.includes('.ly') || !inp.accept.includes('.ily')) return {{ ok: false, reason: 'missing .ly/.ily accept' }};
                    const dt = new DataTransfer();
                    dt.items.add(new File([{json.dumps(content)}], {json.dumps(fname)}, {{ type: 'text/plain' }}));
                    inp.files = dt.files;
                    inp.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    await new Promise(r => setTimeout(r, 80));
                    const dsl = document.getElementById('dsl-editor').value || '';
                    const status = (document.getElementById('dsl-status') || {{}}).textContent || '';
                    const svg = document.querySelector('#score-viewport svg');
                    return {{ ok: Boolean(svg) && dsl.includes({json.dumps(expect_sub)}) && !status.includes('⚠'), dsl: dsl.slice(0, 120), status }};
                }})()""")
                # SimpleCDP.eval uses awaitPromise=True if supported; fallback check
                if isinstance(res, dict) and res.get("ok"):
                    dom_passed += 1
                else:
                    print(f"  [DOM IMPORT FAIL] {fname}: {res}")
            print(f"Browser DOM #file-import-input flow: {dom_passed}/{dom_total} passed")
            cdp.close()
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
    return (passed == len(all_files) and dom_passed == dom_total), passed, len(all_files), dom_passed, dom_total


def main() -> int:
    node_ok, stats = run_node_corpus_test()
    print(
        f"Node LilyPond import corpus: dual_suite={stats.get('ds_ok')}/{stats.get('ds_total')} exact "
        f"(header_diffs={stats.get('ds_header_diffs')}, exact_pitch_dur={stats.get('ds_exact_pitch_dur')}/{stats.get('ds_total')}) | "
        f"lp226_verbatim={stats.get('verb_ok')}/{stats.get('verb_total')} imported "
        f"({stats.get('verb_with_notes')}/{stats.get('verb_total')} with notes, errors={stats.get('verb_err')}) | "
        f"edge_cases={stats.get('reg_passed')}/{stats.get('reg_total')}"
    )
    for f in stats.get("ds_fails", [])[:10]:
        print(f"  FAIL: {f}")
    if not stats.get("reg_ok", True):
        for k, v in stats.get("reg_checks", {}).items():
            if not v:
                print(f"  EDGE FAIL: {k}")

    br_ok, br_passed, br_total, dom_passed, dom_total = run_browser_import_test()
    ok = node_ok and br_ok
    print(
        f"=== LILYPOND NATIVE IMPORT SUITE: {'PASS' if ok else 'FAIL'} "
        f"(node={'OK' if node_ok else 'FAIL'}, browser={br_passed}/{br_total}, dom={dom_passed}/{dom_total}) ==="
    )
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
