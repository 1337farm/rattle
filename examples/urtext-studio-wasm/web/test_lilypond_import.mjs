#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Zero-dependency Node.js port of test_lilypond_import.py.
// Native LilyPond (.ly/.ily) importer verification suite (Node + live Headless Chrome).

import { spawn } from "node:child_process";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const require = createRequire(import.meta.url);
const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));
const UrtextIO = require(path.join(WEB_DIR, "urtext_io.js"));

function parseHeader(dsl) {
  const h = {};
  for (const l of dsl.split("\n")) {
    const m = /^([a-zA-Z]+):\s*(.*)$/.exec(l.trim());
    if (m && !/^V\d+$/i.test(m[1])) h[m[1].toLowerCase()] = m[2].trim();
  }
  return h;
}

function stripNotes(dsl) {
  return dsl
    .split("\n")
    .filter((l) => !/^(#|title:|composer:|tempo:|time:|key:|clef:|clefs:|parts:|V\d+:|$)/i.test(l.trim()))
    .join(" ")
    .replace(/\|\||\||\s+/g, " ")
    .trim()
    .split(" ")
    .filter((t) => t && !t.startsWith("@"))
    .map((t) => t.replace(/!.*$/, ""))
    .join(" ");
}

function runNodeCorpusTest() {
  const mf = JSON.parse(fs.readFileSync(path.join(WEB_DIR, "dual_suite/manifest.json"), "utf8"));
  let dsOk = 0, dsHeaderDiffs = 0, dsExactPitchDur = 0;
  const dsFails = [];
  for (const c of mf.cases) {
    const ur = fs.readFileSync(path.join(WEB_DIR, "dual_suite", c.files.urtext), "utf8");
    const ly = fs.readFileSync(path.join(WEB_DIR, "dual_suite", c.files.lilypond), "utf8");
    const res = UrtextIO.importLilyPondDetailed(ly);
    const hasMrep = res.dsl.includes("@mrep r:1");
    const expEvents = c.id === "d08_percent_mrep" && hasMrep ? c.expected_urtext_note_hits : c.note_count;
    const ok = res.eventCount === expEvents && res.measureCount === c.measures && res.staves === c.staves;
    if (ok) dsOk++;
    else dsFails.push({ id: c.id, expEvents, gotEvents: res.eventCount, expM: c.measures, gotM: res.measureCount, expS: c.staves, gotS: res.staves });

    const hU = parseHeader(ur), hI = parseHeader(res.dsl);
    for (const k of ["clef", "clefs", "key", "time", "tempo"]) {
      if (hU[k] && hU[k] !== hI[k]) { dsHeaderDiffs++; break; }
    }
    if (stripNotes(ur) === stripNotes(res.dsl)) dsExactPitchDur++;
  }

  const verbDir = path.join(WEB_DIR, "lp226_verbatim");
  const verbFiles = fs.existsSync(verbDir) ? fs.readdirSync(verbDir).filter((f) => f.endsWith(".ly")).sort() : [];
  let vOk = 0, vWithNotes = 0, vErr = 0;
  for (const f of verbFiles) {
    try {
      const ly = fs.readFileSync(path.join(verbDir, f), "utf8");
      const res = UrtextIO.importLilyPondDetailed(ly);
      if (res && res.dsl && res.dsl.includes("V1:")) vOk++;
      if (res.noteCount > 0) vWithNotes++;
    } catch {
      vErr++;
    }
  }

  const regChecks = {
    d31_sixteenth: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(WEB_DIR, "dual_suite/d31_sixteenth_beamed_runs.ly"), "utf8")).dsl.includes("C4:16 D4:16 E4:16 F4:16"),
    d52_sixteenth: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(WEB_DIR, "dual_suite/d52_sixteenth_arpeggio_e_major.ly"), "utf8")).dsl.includes("E4:16 G#4:16 B4:16 E5:16"),
    dur_32_64: (() => {
      const d = UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ c'32 d'64 e'4. f'8.. }").dsl;
      return d.includes("C4:32") && d.includes("D4:64") && d.includes("E4:4.") && d.includes("F4:8..");
    })(),
    chord_16: UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ <c' e' g'>16. }").dsl.includes("[C4,E4,G4]:16."),
    mmr_bars: UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ R1*4 R1*2 }").measureCount === 6,
    mmr_dotted: (() => {
      const r = UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n{ \\time 3/4 R2.*3 R2.*2 }");
      return r.measureCount === 5 && r.restCount === 5;
    })(),
    include_warn: UrtextIO.importLilyPondDetailed("\\version \"2.26.0\"\n\\include \"english.ly\"\n{ c'4 d'4 }").warnings.some((w) => w.includes("include")),
    trunc_5staves: (() => {
      const r = UrtextIO.importLilyPondDetailed("\\score { << \\new Staff { c'4 } \\new Staff { d'4 } \\new Staff { e'4 } \\new Staff { f'4 } \\new Staff { g'4 } >> }");
      return r.staves === 4 && r.warnings.some((w) => w.includes("Truncated")) && !r.dsl.includes("V5:");
    })(),
    key_minor_flat: UrtextIO.importLilyPondDetailed("\\score { { \\key bes \\minor bes4 } }").dsl.includes("key: Bbm"),
    key_major_sharp: UrtextIO.importLilyPondDetailed("\\score { { \\key fis \\major fis'4 } }").dsl.includes("key: F#"),
    clef_alto: UrtextIO.importLilyPondDetailed("\\score { { \\clef alto c'4 } }").dsl.includes("clef: alto"),
    clef_tenor: UrtextIO.importLilyPondDetailed("\\score { { \\clef tenor c'4 } }").dsl.includes("clef: tenor"),
    repeat_percent: (() => {
      const r = UrtextIO.importLilyPondDetailed("\\score { { \\repeat percent 2 { c'4 d'4 } } }");
      return r.noteCount === 2 && r.dsl.includes("@mrep r:1");
    })(),
    repeat_unfold: UrtextIO.importLilyPondDetailed("\\score { { \\repeat unfold 3 { e'8 f'8 } } }").noteCount === 6,
    var_and_chordmode: (() => {
      const r = UrtextIO.importLilyPondDetailed("ch = \\chordmode { c1 d1:m7 }\n\\score { \\new Staff { \\ch } }");
      return r.noteCount >= 2;
    })(),
    diamond_head: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(WEB_DIR, "dual_suite/d06_diamond_harmonics.ly"), "utf8")).dsl.includes("G4:4!diamond B4:4!diamond"),
    square_head: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(WEB_DIR, "dual_suite/d21_square_noteheads_chant.ly"), "utf8")).dsl.includes("C4:4!sq D4:4!sq"),
    trill_ornament: UrtextIO.importLilyPondDetailed(fs.readFileSync(path.join(WEB_DIR, "dual_suite/d32_ornaments_trill_study.ly"), "utf8")).dsl.includes("G4:2!tr"),
    tuplet_3_2: UrtextIO.importLilyPondDetailed("\\score { { \\tuplet 3/2 { c'8 d'8 e'8 } f'4 } }").dsl.includes("@tup:3:2 C4:8 D4:8 E4:8 @tup:end F4:4"),
    times_2_3: UrtextIO.importLilyPondDetailed("\\score { { \\times 2/3 { g'8 a'8 b'8 } c''4 } }").dsl.includes("@tup:3:2 G4:8 A4:8 B4:8 @tup:end C5:4"),
    long_articulations: UrtextIO.importLilyPondDetailed("\\score { { c'4\\staccato d'4\\tenuto e'4\\marcato f'4\\fermata } }").dsl.includes("C4:4!stac D4:4!ten E4:4!marc F4:4!ferm"),
    stacked_articulations_with_tie: UrtextIO.importLilyPondDetailed("\\score { { e'4-.->\\fermata~ e'4 } }").dsl.includes("E4:4!stac!acc!ferm~ E4:4"),
    deep_nested_tuplets_iterative: (() => {
      const deep = "\\tuplet 3/2 { ".repeat(20) + "c'8" + " }".repeat(20);
      const r = UrtextIO.importLilyPondDetailed(`\\score { { ${deep} } }`);
      return r.noteCount === 1 && r.dsl.includes("C4:8");
    })(),
    empty_fallback: (() => {
      const r = UrtextIO.importLilyPondDetailed("% just a comment\n\\version \"2.26.0\"\n");
      return r.dsl.includes("V1:") && r.dsl.includes("r:1") && r.warnings.length > 0;
    })(),
  };
  const regPassed = Object.values(regChecks).filter(Boolean).length;
  const regTotal = Object.keys(regChecks).length;
  const ok =
    dsOk === mf.cases.length &&
    dsHeaderDiffs === 0 &&
    dsExactPitchDur >= 66 &&
    vOk === verbFiles.length &&
    vErr === 0 &&
    vWithNotes >= Math.floor(verbFiles.length * 0.9) &&
    regPassed === regTotal;
  return {
    ok,
    stats: { ds_total: mf.cases.length, ds_ok: dsOk, ds_header_diffs: dsHeaderDiffs, ds_exact_pitch_dur: dsExactPitchDur, ds_fails: dsFails, verb_total: verbFiles.length, verb_ok: vOk, verb_with_notes: vWithNotes, verb_err: vErr, reg_checks: regChecks, reg_passed: regPassed, reg_total: regTotal },
  };
}

async function runBrowserImportTest() {
  const chrome = findChrome();
  if (!chrome) return { ok: false, passed: 0, total: 0, domPassed: 0, domTotal: 4 };
  const listDir = (dir) => fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f.endsWith(".ly")).sort().map((f) => path.join(dir, f)) : [];
  const allFiles = [...listDir(path.join(WEB_DIR, "dual_suite")), ...listDir(path.join(WEB_DIR, "lp226_verbatim"))];
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_ly_imp_"));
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
      `file://${path.join(WEB_DIR, "index.html")}`,
    ],
    { stdio: ["ignore", "pipe", "pipe"] }
  );

  let cdp = null;
  let passed = 0;
  let domPassed = 0;
  const domTotal = 4;
  const fails = [];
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
        "Boolean(window.UrtextIO && window.UrtextIO.importLilyPond && document.getElementById('dsl-editor') && document.querySelector('#score-viewport svg'))"
      );
      if (ready) break;
      await new Promise((r) => setTimeout(r, 150));
    }

    const t0 = Date.now();
    for (const s of allFiles) {
      const lyJson = JSON.stringify(fs.readFileSync(s, "utf8"));
      const out = await cdp.eval(`(() => {
        try {
          const dsl = window.UrtextIO.importLilyPond(${lyJson});
          document.getElementById('dsl-editor').value = dsl;
          document.getElementById('btn-dsl-apply').click();
          const svg = document.querySelector('#score-viewport svg');
          if (!svg) return { ok: false, reason: 'no svg' };
          const html = svg.outerHTML;
          const nonFinite = /\\bNaN\\b|\\bInfinity\\b|undefined/.test(html);
          const status = (document.getElementById('dsl-status') || {}).textContent || '';
          return { ok: !nonFinite && !status.includes('⚠') && html.length > 500, bytes: html.length, status };
        } catch (e) {
          return { ok: false, reason: e.message };
        }
      })()`);
      if (out && out.ok) passed++;
      else fails.push([`${path.basename(path.dirname(s))}/${path.basename(s)}`, out]);
    }
    const dt = ((Date.now() - t0) / 1000).toFixed(2);
    console.log(`Browser LilyPond import+engrave: ${passed}/${allFiles.length} clean (issues=${fails.length}, ${dt}s)`);
    for (const [name, info] of fails.slice(0, 15)) console.log(`  [BROWSER FAIL] ${name}: ${JSON.stringify(info)}`);

    const domCases = [
      ["melody.ly", '\\version "2.26.0"\n\\score { { c\'4 d\'4 e\'4 f\'4 } }', "C4:4 D4:4 E4:4 F4:4"],
      ["fragment.ily", "\\relative c' { g4 a4 b4 c'4 }", "G3:4 A3:4 B3:4 C5:4"],
      ["noext_score", "\\score { { \\clef bass c4 d4 e4 f4 } }", "clef: bass"],
      ["bom_test.ly", "\ufeff\\version \"2.26.0\"\n{ c'16 d'16 e'16 f'16 }", "C4:16 D4:16 E4:16 F4:16"],
    ];
    for (const [fname, content, expectSub] of domCases) {
      const res = await cdp.eval(`(async () => {
        const inp = document.getElementById('file-import-input');
        if (!inp || !inp.accept.includes('.ly') || !inp.accept.includes('.ily')) return { ok: false, reason: 'missing .ly/.ily accept' };
        const dt = new DataTransfer();
        dt.items.add(new File([${JSON.stringify(content)}], ${JSON.stringify(fname)}, { type: 'text/plain' }));
        inp.files = dt.files;
        inp.dispatchEvent(new Event('change', { bubbles: true }));
        await new Promise(r => setTimeout(r, 80));
        const dsl = document.getElementById('dsl-editor').value || '';
        const status = (document.getElementById('dsl-status') || {}).textContent || '';
        const svg = document.querySelector('#score-viewport svg');
        return { ok: Boolean(svg) && dsl.includes(${JSON.stringify(expectSub)}) && !status.includes('⚠'), dsl: dsl.slice(0, 120), status };
      })()`);
      if (res && res.ok) domPassed++;
      else console.log(`  [DOM IMPORT FAIL] ${fname}: ${JSON.stringify(res)}`);
    }
    console.log(`Browser DOM #file-import-input flow: ${domPassed}/${domTotal} passed`);
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }
  return { ok: passed === allFiles.length && domPassed === domTotal, passed, total: allFiles.length, domPassed, domTotal };
}

async function main() {
  const { ok: nodeOk, stats } = runNodeCorpusTest();
  console.log(
    `Node LilyPond import corpus: dual_suite=${stats.ds_ok}/${stats.ds_total} exact ` +
      `(header_diffs=${stats.ds_header_diffs}, exact_pitch_dur=${stats.ds_exact_pitch_dur}/${stats.ds_total}) | ` +
      `lp226_verbatim=${stats.verb_ok}/${stats.verb_total} imported ` +
      `(${stats.verb_with_notes}/${stats.verb_total} with notes, errors=${stats.verb_err}) | ` +
      `edge_cases=${stats.reg_passed}/${stats.reg_total}`
  );
  for (const f of stats.ds_fails.slice(0, 10)) console.log(`  FAIL: ${JSON.stringify(f)}`);
  if (stats.reg_passed !== stats.reg_total) {
    for (const [k, v] of Object.entries(stats.reg_checks)) if (!v) console.log(`  EDGE FAIL: ${k}`);
  }
  const br = await runBrowserImportTest();
  const ok = nodeOk && br.ok;
  console.log(
    `=== LILYPOND NATIVE IMPORT SUITE: ${ok ? "PASS" : "FAIL"} ` +
      `(node=${nodeOk ? "OK" : "FAIL"}, browser=${br.passed}/${br.total}, dom=${br.domPassed}/${br.domTotal}) ===`
  );
  process.exit(ok ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
