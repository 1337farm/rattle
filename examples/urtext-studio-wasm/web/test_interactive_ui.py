#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Wave 38 & 42: Layer 10 Interactive UI, Interchange (MusicXML/MEI/MIDI/SVG),
Part Extraction, WYSIWYG Canvas Editing & Undo/Redo Lifecycle Gate.

Runs against `index.html` in live headless Chrome via CDP and verifies:
1. Paper theme switching (`#theme-select`).
2. Zoom slider (`#zoom-slider` 75% -> 135% -> 100%).
3. Live `#dsl-editor` edit + `#btn-dsl-apply` + `beatTimeline` sync.
4. Re-engrave cleanup of active/wait/hit highlight classes (`0` leaked).
5. Preset switching (`#score-select`).
6. MusicXML 4.0 export + import round-trip (`UrtextIO.exportMusicXML` -> `importMusicXML`).
7. MEI 5.0 export + import round-trip (`UrtextIO.exportMEI` -> `importMEI`).
8. Standard MIDI File (`.mid`) export + import round-trip (`MThd` + `MTrk` + `importMIDI`).
9. Standalone SVG export (`UrtextIO.exportSVG`) & Part Extraction (`#part-select` `V2` -> `all`).
10. WYSIWYG SVG note selection + pitch nudge + `#dsl-editor` sync + Undo/Redo exact restore.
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
    raise RuntimeError(f"Could not connect to Chromium CDP on port {port}")


def main() -> int:
    chrome = find_chrome()
    if not chrome:
        print("ERROR: Chromium/Chrome binary not found", file=sys.stderr)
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
                if cdp.eval("Boolean(window.__urtextAudit && window.UrtextIO && document.querySelector('#score-viewport svg .note-group'))"):
                    break
                time.sleep(0.1)

            checks = cdp.eval(r"""(() => {
                const out = [];
                const add = (name, ok, detail = '') => out.push({ name, ok: Boolean(ok), detail: String(detail) });
                const A = window.__urtextAudit;
                const IO = window.UrtextIO;

                // 1. Theme cycle
                const th = document.getElementById('theme-select');
                const themes = ['manuscript', 'slate', 'cream'];
                let thOk = true;
                for (const t of themes) {
                    th.value = t;
                    th.dispatchEvent(new Event('change', { bubbles: true }));
                    if (document.body.getAttribute('data-theme') !== t) thOk = false;
                }
                add('theme_select_cycle_cream_manuscript_slate', thOk, `final=${document.body.getAttribute('data-theme')}`);

                // 2. Zoom slider
                const z = document.getElementById('zoom-slider');
                const zv = document.getElementById('zoom-val');
                z.value = '75'; z.dispatchEvent(new Event('input', { bubbles: true }));
                const z1 = zv.textContent.trim();
                z.value = '135'; z.dispatchEvent(new Event('input', { bubbles: true }));
                const z2 = zv.textContent.trim();
                z.value = '100'; z.dispatchEvent(new Event('input', { bubbles: true }));
                const z3 = zv.textContent.trim();
                add('zoom_slider_75_135_100', z1 === '75%' && z2 === '135%' && z3 === '100%', `${z1}->${z2}->${z3}`);

                // 3. DSL apply + beatTimeline sync
                const ed = document.getElementById('dsl-editor');
                const applyBtn = document.getElementById('btn-dsl-apply');
                const origDsl = ed.value;
                const testDsl = 'title: UI_Lifecycle\ntime: 4/4\nkey: G\nV1:\nG4:4 A4:4 B4:4 C5:4 | D5:2 G4:2 ||\nV2:\nG2:2 D3:2 | G2:1 ||';
                ed.value = testDsl;
                applyBtn.click();
                const hits = document.querySelectorAll('#score-viewport svg .note-group').length;
                const st = (document.getElementById('dsl-status')?.textContent || '').trim();
                add('dsl_apply_and_beat_timeline', hits === 9 && !st.includes('⚠'), `notes=${hits} status=${st}`);

                // 4. Re-engrave clears active/wait/hit classes
                const firstHit = document.querySelector('#score-viewport svg .note-group');
                if (firstHit) firstHit.classList.add('active', 'wait-target', 'hit-ok');
                ed.value = origDsl;
                applyBtn.click();
                const leaked = document.querySelectorAll('#score-viewport svg .note-group.active, #score-viewport svg .note-group.wait-target, #score-viewport svg .note-group.hit-ok').length;
                add('re_engrave_clears_active_wait_hit_classes', leaked === 0, `leaked=${leaked}`);

                // 5. Preset select switch
                const ps = document.getElementById('score-select');
                ps.selectedIndex = Math.min(1, ps.options.length - 1);
                ps.dispatchEvent(new Event('change', { bubbles: true }));
                const afterSwitch = document.querySelectorAll('#score-viewport svg .note-group').length;
                add('preset_select_switch_clean', afterSwitch > 0, `options=${ps.options.length} notes=${afterSwitch}`);

                // Load clean 2-voice score for Wave 38 & 42 checks
                ed.value = testDsl;
                applyBtn.click();
                const parsed = A.parseScoreDSL(testDsl, 0);

                // 6. MusicXML 4.0 export + import round-trip
                const mxml = IO.exportMusicXML(parsed);
                const mxmlDsl = IO.importMusicXML(mxml);
                const mxmlParsed = A.parseScoreDSL(mxmlDsl, 0);
                add('musicxml_4_0_roundtrip', mxml.includes('<score-partwise version="4.0">') && mxmlParsed.measureCount === 2 && mxmlParsed.errors.length === 0, `bytes=${mxml.length} bars=${mxmlParsed.measureCount}`);

                // 7. MEI 5.0 export + import round-trip
                const mei = IO.exportMEI(parsed);
                const meiDsl = IO.importMEI(mei);
                const meiParsed = A.parseScoreDSL(meiDsl, 0);
                add('mei_5_0_roundtrip', mei.includes('meiversion="5.0"') && meiParsed.measureCount === 2 && meiParsed.errors.length === 0, `bytes=${mei.length} bars=${meiParsed.measureCount}`);

                // 8. MIDI (.mid) export + import round-trip
                const midiBytes = IO.exportMIDI(parsed, 96, null);
                const isMThd = midiBytes[0] === 0x4D && midiBytes[1] === 0x54 && midiBytes[2] === 0x68 && midiBytes[3] === 0x64;
                const midiDsl = IO.importMIDI(midiBytes);
                const midiParsed = A.parseScoreDSL(midiDsl, 0);
                add('midi_smf_roundtrip', isMThd && midiBytes.length > 60 && midiParsed.measureCount >= 1 && midiParsed.errors.length === 0, `bytes=${midiBytes.length} bars=${midiParsed.measureCount}`);

                // 9. Standalone SVG export + Part Extraction (#part-select)
                const svgOut = IO.exportSVG(document.getElementById('pages-container'), 'UI_Lifecycle');
                const partSel = document.getElementById('part-select');
                partSel.value = 'V2';
                partSel.dispatchEvent(new Event('change', { bubbles: true }));
                const v2Hits = document.querySelectorAll('#score-viewport svg .note-group').length;
                partSel.value = 'all';
                partSel.dispatchEvent(new Event('change', { bubbles: true }));
                const fullHits = document.querySelectorAll('#score-viewport svg .note-group').length;
                add('svg_export_and_part_extraction', svgOut.startsWith('<?xml') && svgOut.includes('<svg') && v2Hits === 3 && fullHits === 9, `svgBytes=${svgOut.length} v2=${v2Hits} full=${fullHits}`);

                // 10. WYSIWYG note click -> pitch nudge -> Undo/Redo exact restore
                const beforeEditDsl = ed.value;
                const beforeSvgLen = document.querySelector('#score-viewport svg').outerHTML.length;
                const firstNote = document.querySelector('#score-viewport svg .note-group');
                firstNote.dispatchEvent(new MouseEvent('click', { bubbles: true }));
                const edited = A.applyWysiwygEdit({ pitchDelta: 1 });
                const afterEditDsl = ed.value;
                const undone = A.performUndo();
                const afterUndoDsl = ed.value;
                const afterUndoSvgLen = document.querySelector('#score-viewport svg').outerHTML.length;
                const redone = A.performRedo();
                const afterRedoDsl = ed.value;
                add(
                    'wysiwyg_edit_and_undo_redo_exact',
                    edited && afterEditDsl.includes('A4:4') && afterEditDsl !== beforeEditDsl && undone && afterUndoDsl === beforeEditDsl && afterUndoSvgLen === beforeSvgLen && redone && afterRedoDsl === afterEditDsl,
                    `edited=${edited} undoExact=${afterUndoDsl === beforeEditDsl} svgExact=${afterUndoSvgLen === beforeSvgLen} redoExact=${afterRedoDsl === afterEditDsl}`
                );


                // 11. Narrow 390px mobile viewport long-title / subtitle / composer non-overflow check
                const longTitleDsl = 'title: LP/Gould: Long Cross-Barline Phrasing Slur\nsubtitle: Extended phrasing slur over wide melodic leaps & accidentals (slur-broken.ly)\ncomposer: LilyPond / Gould p.111\ntime: 4/4\nkey: A\nV1:\n( A4:4 B4:4 C#5:4 E5:4 | D5:4 C#5:4 B4:4 A4:4 ) | B4:4 C#5:4 A4:2 ||\nV2:\nA2:1 | D3:1 | A2:1 ||';
                const parsedMobile = A.parseScoreDSL(longTitleDsl, 0);
                A.engraver.engrave(parsedMobile, { viewportWidth: 390 });
                const mSvg = document.querySelector('#score-viewport svg');
                const mVb = mSvg && mSvg.viewBox ? mSvg.viewBox.baseVal : { width: 55, height: 110 };
                const mSctm = mSvg ? mSvg.getCTM() : null;
                let mOverflows = 0;
                const mOverflowTxts = [];
                if (mSvg) {
                    for (const t of mSvg.querySelectorAll('text')) {
                        const txt = (t.textContent || '').trim();
                        if (!txt) continue;
                        let bb;
                        try { bb = t.getBBox(); } catch (e) { continue; }
                        if (bb.width <= 0 || bb.height <= 0) continue;
                        let x0 = bb.x, x1 = bb.x + bb.width;
                        const ctm = t.getCTM();
                        if (ctm && mSctm) {
                            const inv = mSctm.inverse().multiply(ctm);
                            const xs = [bb.x, bb.x + bb.width].map(px => inv.a * px + inv.c * bb.y + inv.e);
                            x0 = Math.min(...xs); x1 = Math.max(...xs);
                        }
                        if (x0 < -0.25 || x1 > mVb.width + 0.25) {
                            mOverflows++;
                            mOverflowTxts.push(`${txt.slice(0, 18)}[${x0.toFixed(1)}..${x1.toFixed(1)}/${mVb.width.toFixed(1)}]`);
                        }
                    }
                }
                add('mobile_390px_long_title_no_overflow', Boolean(mSvg) && mOverflows === 0, `vbW=${mVb.width.toFixed(1)} overflows=${mOverflows} ${mOverflowTxts.join(',')}`);

                // 12. Pluggable physical-modeling synth registry + runtime hot-swap
                const S = window.UrtextSynth;
                const builtIns = ['modal-piano', 'violin', 'bassoon', 'karplus-guitar', 'bowed-strings', 'baroque-organ'];
                const rmsVals = [];
                let allFinite = Boolean(S);
                if (S) {
                    for (const pid of builtIns) {
                        const pcm = S.renderPcm(pid, { midi: 69, velocity: 0.8, durSec: 0.35, sampleRate: 22050 });
                        let sumSq = 0;
                        let peak = 0;
                        for (let i = 0; i < pcm.length; i++) {
                            const v = pcm[i];
                            if (!Number.isFinite(v)) allFinite = false;
                            sumSq += v * v;
                            const av = Math.abs(v);
                            if (av > peak) peak = av;
                        }
                        const rms = Math.sqrt(sumSq / Math.max(1, pcm.length));
                        if (!(rms > 0.005 && peak <= 1.0)) allFinite = false;
                        rmsVals.push(`${pid}:${rms.toFixed(3)}`);
                    }
                    // Register a custom plugin at runtime, verify #synth-plugin-select updates & renders
                    S.register({
                        id: 'custom-chime',
                        name: 'Custom Tubular Chime',
                        category: 'percussion',
                        renderVoice({ freq, durSec, sampleRate }) {
                            const n = Math.floor(durSec * sampleRate);
                            const buf = new Float32Array(n);
                            for (let i = 0; i < n; i++) buf[i] = 0.4 * Math.exp(-3 * i / sampleRate) * Math.sin(2 * Math.PI * freq * i / sampleRate);
                            return buf;
                        }
                    });
                    const sSel = document.getElementById('synth-plugin-select');
                    const hasCustomOpt = Boolean(sSel && Array.from(sSel.options).some(o => o.value === 'custom-chime'));
                    S.setActive('custom-chime');
                    const customPcm = S.renderPcm('custom-chime', { midi: 72, durSec: 0.2, sampleRate: 22050 });
                    const customOk = hasCustomOpt && S.getActive() === 'custom-chime' && customPcm.length > 1000 && Number.isFinite(customPcm[100]);
                    S.unregister('custom-chime');
                    add('synth_plugin_registry_and_hot_swap', allFinite && customOk, rmsVals.join(' '));
                } else {
                    add('synth_plugin_registry_and_hot_swap', false, 'UrtextSynth missing');
                }

                // 13. Multi-staff Violin & Bassoon Duo preset + per-part instrument routing
                const presetSel = document.getElementById('score-select');
                presetSel.value = 'violin_bassoon_duo';
                presetSel.dispatchEvent(new Event('change', { bubbles: true }));
                const duoSvg = document.querySelector('#score-viewport svg');
                const partLabels = duoSvg ? Array.from(duoSvg.querySelectorAll('text[data-part-name]')).map(t => t.getAttribute('data-part-name')) : [];
                const staff0Notes = document.querySelectorAll('#score-viewport svg .note-group[data-staff="0"]').length;
                const staff1Notes = document.querySelectorAll('#score-viewport svg .note-group[data-staff="1"]').length;
                const duoParsed = A.parseScoreDSL(document.getElementById('dsl-editor').value, 0);
                const r0 = S ? S.resolveForStaff(duoParsed.meta, 0)?.id : null;
                const r1 = S ? S.resolveForStaff(duoParsed.meta, 1)?.id : null;
                let ovOk = false;
                if (S) {
                    S.setPartOverride(1, 'baroque-organ');
                    ovOk = S.resolveForStaff(duoParsed.meta, 0)?.id === 'violin' && S.resolveForStaff(duoParsed.meta, 1)?.id === 'baroque-organ';
                    S.clearPartOverrides();
                    ovOk = ovOk && S.resolveForStaff(duoParsed.meta, 1)?.id === 'bassoon';
                }
                add(
                    'multi_staff_violin_bassoon_per_part_routing',
                    partLabels.includes('Violin') && partLabels.includes('Bassoon') && staff0Notes > 20 && staff1Notes > 20 && r0 === 'violin' && r1 === 'bassoon' && ovOk,
                    `parts=${partLabels.slice(0,2).join('+')} s0=${staff0Notes} s1=${staff1Notes} routed=${r0}+${r1} ovOk=${ovOk}`
                );

                // 14. Custom themed repertoire dropdown replaces native OS select popup
                const ddBtn = document.getElementById('score-dd-btn');
                const ddMenu = document.getElementById('score-dd-menu');
                ddBtn.click();
                const ddOpened = ddMenu.classList.contains('open') && ddBtn.getAttribute('aria-expanded') === 'true';
                const ddItems = Array.from(ddMenu.querySelectorAll('.urtext-dd-item'));
                const duoItem = ddItems.find(el => el.dataset.value === 'violin_bassoon_duo');
                if (duoItem) duoItem.click();
                const ddClosed = !ddMenu.classList.contains('open') && ddBtn.getAttribute('aria-expanded') === 'false';
                const ddSynced = document.getElementById('score-select').value === 'violin_bassoon_duo';
                add(
                    'custom_repertoire_dropdown_ui',
                    Boolean(ddBtn && ddMenu) && ddOpened && ddItems.length === 7 && Boolean(duoItem) && ddClosed && ddSynced,
                    `items=${ddItems.length} opened=${ddOpened} closed=${ddClosed} synced=${ddSynced}`
                );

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

    passed = sum(1 for c in checks if c["ok"])
    failed = [c for c in checks if not c["ok"]]
    print(f"=== WAVE 38-42 INTERACTIVE UI, INTERCHANGE & WYSIWYG GATE: {passed}/{len(checks)} passed ({len(failed)} failed) ===")
    for c in checks:
        print(f"  [{'PASS' if c['ok'] else 'FAIL'}] {c['name']}: {c['detail']}")
    if browser_errors:
        print(f"  BROWSER ERRORS: {len(browser_errors)} -> {browser_errors[:3]}")
        return 1
    return 0 if (len(checks) == 14 and not failed) else 1


if __name__ == "__main__":
    sys.exit(main())
