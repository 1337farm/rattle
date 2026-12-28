#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Zero-dependency Node.js port of test_interactive_ui.py.
// Layer 10 Interactive UI, Interchange (MusicXML/MEI/MIDI/SVG), Part Extraction,
// WYSIWYG Canvas Editing & Undo/Redo Lifecycle Gate.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(HERE, "index.html");

async function main() {
  const chrome = findChrome();
  if (!chrome) {
    console.error("ERROR: Chromium/Chrome binary not found");
    process.exit(1);
  }
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_ui_"));
  const proc = spawn(
    chrome,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-gpu",
      "--disable-dev-shm-usage",
      "--allow-file-access-from-files",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      `file://${INDEX_HTML}`,
    ],
    { stdio: ["ignore", "pipe", "pipe"] }
  );

  let cdp = null;
  let checks = [];
  let browserErrors = [];
  try {
    const port = await new Promise((resolve, reject) => {
      let buf = "";
      const timer = setTimeout(() => reject(new Error("CDP port not found")), 10000);
      proc.stderr.on("data", (chunk) => {
        buf += chunk.toString("utf8");
        const m = buf.match(/ws:\/\/127\.0\.0\.1:(\d+)\//);
        if (m) {
          clearTimeout(timer);
          resolve(Number(m[1]));
        }
      });
      proc.on("exit", (code) => {
        clearTimeout(timer);
        reject(new Error(`Chrome exited early (${code})`));
      });
    });

    const wsUrl = await getWsUrl(port);
    cdp = new SimpleCDP(wsUrl);
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");

    for (let i = 0; i < 50; i++) {
      const ready = await cdp.eval(
        "Boolean(window.__urtextAudit && window.UrtextIO && document.querySelector('#score-viewport svg .note-group'))"
      );
      if (ready) break;
      await new Promise((r) => setTimeout(r, 100));
    }

    checks = (await cdp.eval(String.raw`(() => {
      const out = [];
      const add = (name, ok, detail = '') => out.push({ name, ok: Boolean(ok), detail: String(detail) });
      const A = window.__urtextAudit;
      const IO = window.UrtextIO;

      const th = document.getElementById('theme-select');
      const themes = ['manuscript', 'slate', 'cream'];
      let thOk = true;
      for (const t of themes) {
        th.value = t;
        th.dispatchEvent(new Event('change', { bubbles: true }));
        if (document.body.getAttribute('data-theme') !== t) thOk = false;
      }
      add('theme_select_cycle_cream_manuscript_slate', thOk, 'final=' + document.body.getAttribute('data-theme'));

      const z = document.getElementById('zoom-slider');
      const zv = document.getElementById('zoom-val');
      z.value = '75'; z.dispatchEvent(new Event('input', { bubbles: true }));
      const z1 = zv.textContent.trim();
      z.value = '135'; z.dispatchEvent(new Event('input', { bubbles: true }));
      const z2 = zv.textContent.trim();
      z.value = '100'; z.dispatchEvent(new Event('input', { bubbles: true }));
      const z3 = zv.textContent.trim();
      add('zoom_slider_75_135_100', z1 === '75%' && z2 === '135%' && z3 === '100%', z1 + '->' + z2 + '->' + z3);

      const ed = document.getElementById('dsl-editor');
      const applyBtn = document.getElementById('btn-dsl-apply');
      const origDsl = ed.value;
      const testDsl = 'title: UI_Lifecycle\ntime: 4/4\nkey: G\nV1:\nG4:4 A4:4 B4:4 C5:4 | D5:2 G4:2 ||\nV2:\nG2:2 D3:2 | G2:1 ||';
      ed.value = testDsl;
      applyBtn.click();
      const hits = document.querySelectorAll('#score-viewport svg .note-group').length;
      const st = (document.getElementById('dsl-status')?.textContent || '').trim();
      add('dsl_apply_and_beat_timeline', hits === 9 && !st.includes('⚠'), 'notes=' + hits + ' status=' + st);

      const firstHit = document.querySelector('#score-viewport svg .note-group');
      if (firstHit) firstHit.classList.add('active', 'wait-target', 'hit-ok');
      ed.value = origDsl;
      applyBtn.click();
      const leaked = document.querySelectorAll('#score-viewport svg .note-group.active, #score-viewport svg .note-group.wait-target, #score-viewport svg .note-group.hit-ok').length;
      add('re_engrave_clears_active_wait_hit_classes', leaked === 0, 'leaked=' + leaked);

      const ps = document.getElementById('score-select');
      ps.selectedIndex = Math.min(1, ps.options.length - 1);
      ps.dispatchEvent(new Event('change', { bubbles: true }));
      const afterSwitch = document.querySelectorAll('#score-viewport svg .note-group').length;
      add('preset_select_switch_clean', afterSwitch > 0, 'options=' + ps.options.length + ' notes=' + afterSwitch);

      ed.value = testDsl;
      applyBtn.click();
      const parsed = A.parseScoreDSL(testDsl, 0);

      const mxml = IO.exportMusicXML(parsed);
      const mxmlDsl = IO.importMusicXML(mxml);
      const mxmlParsed = A.parseScoreDSL(mxmlDsl, 0);
      add('musicxml_4_0_roundtrip', mxml.includes('<score-partwise version="4.0">') && mxmlParsed.measureCount === 2 && mxmlParsed.errors.length === 0, 'bytes=' + mxml.length + ' bars=' + mxmlParsed.measureCount);

      const mei = IO.exportMEI(parsed);
      const meiDsl = IO.importMEI(mei);
      const meiParsed = A.parseScoreDSL(meiDsl, 0);
      add('mei_5_0_roundtrip', mei.includes('meiversion="5.0"') && meiParsed.measureCount === 2 && meiParsed.errors.length === 0, 'bytes=' + mei.length + ' bars=' + meiParsed.measureCount);

      const midiBytes = IO.exportMIDI(parsed, 96, null);
      const isMThd = midiBytes[0] === 0x4D && midiBytes[1] === 0x54 && midiBytes[2] === 0x68 && midiBytes[3] === 0x64;
      const midiDsl = IO.importMIDI(midiBytes);
      const midiParsed = A.parseScoreDSL(midiDsl, 0);
      add('midi_smf_roundtrip', isMThd && midiBytes.length > 60 && midiParsed.measureCount >= 1 && midiParsed.errors.length === 0, 'bytes=' + midiBytes.length + ' bars=' + midiParsed.measureCount);

      const svgOut = IO.exportSVG(document.getElementById('pages-container'), 'UI_Lifecycle');
      const partSel = document.getElementById('part-select');
      partSel.value = 'V2';
      partSel.dispatchEvent(new Event('change', { bubbles: true }));
      const v2Hits = document.querySelectorAll('#score-viewport svg .note-group').length;
      partSel.value = 'all';
      partSel.dispatchEvent(new Event('change', { bubbles: true }));
      const fullHits = document.querySelectorAll('#score-viewport svg .note-group').length;
      add('svg_export_and_part_extraction', svgOut.startsWith('<?xml') && svgOut.includes('<svg') && v2Hits === 3 && fullHits === 9, 'svgBytes=' + svgOut.length + ' v2=' + v2Hits + ' full=' + fullHits);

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
        'edited=' + edited + ' undoExact=' + (afterUndoDsl === beforeEditDsl) + ' svgExact=' + (afterUndoSvgLen === beforeSvgLen) + ' redoExact=' + (afterRedoDsl === afterEditDsl)
      );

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
            mOverflowTxts.push(txt.slice(0, 18) + '[' + x0.toFixed(1) + '..' + x1.toFixed(1) + '/' + mVb.width.toFixed(1) + ']');
          }
        }
      }
      add('mobile_390px_long_title_no_overflow', Boolean(mSvg) && mOverflows === 0, 'vbW=' + mVb.width.toFixed(1) + ' overflows=' + mOverflows + ' ' + mOverflowTxts.join(','));

      const S = window.UrtextSynth;
      const builtIns = ['modal-piano', 'violin', 'bassoon', 'karplus-guitar', 'bowed-strings', 'baroque-organ'];
      const rmsVals = [];
      let allFinite = Boolean(S);
      if (S) {
        for (const pid of builtIns) {
          const pcm = S.renderPcm(pid, { midi: 69, velocity: 0.8, durSec: 0.35, sampleRate: 22050 });
          let sumSq = 0, peak = 0;
          for (let i = 0; i < pcm.length; i++) {
            const v = pcm[i];
            if (!Number.isFinite(v)) allFinite = false;
            sumSq += v * v;
            const av = Math.abs(v);
            if (av > peak) peak = av;
          }
          const rms = Math.sqrt(sumSq / Math.max(1, pcm.length));
          if (!(rms > 0.005 && peak <= 1.0)) allFinite = false;
          rmsVals.push(pid + ':' + rms.toFixed(3));
        }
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
        'parts=' + partLabels.slice(0,2).join('+') + ' s0=' + staff0Notes + ' s1=' + staff1Notes + ' routed=' + r0 + '+' + r1 + ' ovOk=' + ovOk
      );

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
        'items=' + ddItems.length + ' opened=' + ddOpened + ' closed=' + ddClosed + ' synced=' + ddSynced
      );

      return out;
    })()`)) || [];
    browserErrors = [...cdp.errors];
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }

  const passed = checks.filter((c) => c.ok).length;
  const failed = checks.filter((c) => !c.ok);
  console.log(`=== WAVE 38-42 INTERACTIVE UI, INTERCHANGE & WYSIWYG GATE: ${passed}/${checks.length} passed (${failed.length} failed) ===`);
  for (const c of checks) {
    console.log(`  [${c.ok ? "PASS" : "FAIL"}] ${c.name}: ${c.detail}`);
  }
  if (browserErrors.length > 0) {
    console.log(`  BROWSER ERRORS: ${browserErrors.length} -> ${browserErrors.slice(0, 3)}`);
    process.exit(1);
  }
  process.exit(checks.length === 14 && failed.length === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
