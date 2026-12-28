#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js port of check_coverage_assertions.py.
// Objective coverage-assertion verifier for Urtext Studio scenarios.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(HERE, "index.html");
const PARITY_MATRIX = path.join(HERE, "parity_matrix.json");

const FEATURE_PATTERNS = [
  ["groups", /\bgroups:/i],
  ["voice_v1b", /\bV1b:/i],
  ["voice_v2b", /\bV2b:/i],
  ["voice_v3", /\bV3:/i],
  ["voice_v4", /\bV4:/i],
  ["clef_treble8va", /\btreble8va\b/i],
  ["clef_bass8vb", /\bbass8vb\b/i],
  ["clef_soprano", /\bsoprano\b/i],
  ["clef_mezzo", /\bmezzo\b/i],
  ["clef_baritone", /\bbaritone\b/i],
  ["clef_alto", /\balto\b/i],
  ["clef_tenor", /\btenor\b/i],
  ["ottava_15ma", /@?15ma\b/i],
  ["ottava_15mb", /@?15mb\b/i],
  ["ottava_8va", /@8va\b/i],
  ["ottava_8vb", /@8vb\b/i],
  ["wavy_gliss", /@wgliss\b/i],
  ["gliss", /@gliss\b/i],
  ["mrep2", /@mrep2\b/i],
  ["mrep", /@mrep\b/i],
  ["head_diamond", /!diamond\b/i],
  ["head_square", /!sq\b/i],
  ["mmr", /@mmr\b/i],
  ["harp_salzedo", /harp|salzedo|@hped/i],
  ["perc_kit", /perc|kit|drum/i],
  ["ornaments", /@tr|@mord|@turn/i],
  ["dynamics", /@(?:ppp|pp|p|mp|mf|f|ff|fff|sfz|fp)\b/i],
];

const LIVE_ASSERTIONS = [
  ["clef_treble8va", "w23_piccolo_treble8va", "!!document.querySelector(\"#score-viewport svg [data-clef='treble8va']\")", "treble8va clef SVG"],
  ["clef_bass8vb", "w23_contrabass_8vb", "!!document.querySelector(\"#score-viewport svg [data-clef='bass8vb']\")", "bass8vb clef SVG"],
  ["clef_soprano", "w23_soprano_c_clef", "!!document.querySelector(\"#score-viewport svg [data-clef='soprano']\")", "soprano C-clef SVG"],
  ["clef_mezzo", "w25_mezzo_c_clef", "!!document.querySelector(\"#score-viewport svg [data-clef='mezzo']\")", "mezzo C-clef SVG"],
  ["clef_baritone", "w25_baritone_clef", "!!document.querySelector(\"#score-viewport svg [data-clef='baritone']\")", "baritone clef SVG"],
  ["clef_alto", "w25_full_c_clef_family", "!!document.querySelector(\"#score-viewport svg [data-clef='alto']\")", "alto C-clef SVG"],
  ["clef_tenor", "w25_full_c_clef_family", "!!document.querySelector(\"#score-viewport svg [data-clef='tenor']\")", "tenor C-clef SVG"],
  ["ottava_15ma", "w23_ottava_15ma_15mb", "document.querySelectorAll(\"#score-viewport svg [data-ottava]\").length >= 1", "15ma/15mb ottava bracket"],
  ["wavy_gliss", "w23_wavy_glissando", "document.querySelectorAll(\"#score-viewport svg [data-gliss-style='wavy']\").length >= 1", "wavy glissando path"],
  ["mrep", "w23_percent_measure_repeat", "document.querySelectorAll(\"#score-viewport svg [data-measure-repeat]\").length >= 1", "percent measure repeat"],
  ["mrep2", "w25_two_bar_mrep2", "document.querySelectorAll(\"#score-viewport svg [data-measure-repeat='2']\").length >= 1", "two-bar repeat"],
  ["head_diamond", "w25_diamond_harmonics", "document.querySelectorAll(\"#score-viewport svg [data-notehead='diamond']\").length >= 1", "diamond noteheads"],
  ["head_square", "w25_square_noteheads", "document.querySelectorAll(\"#score-viewport svg [data-notehead='square']\").length >= 1", "square noteheads"],
  ["voice_v2b", "w23_bach_4voice_fugue_v2b", "document.querySelectorAll('#score-viewport svg .note-group').length >= 10", "4-voice grand-staff polyphony"],
  ["groups", "w23_piano_trio_groups", "document.querySelectorAll(\"#score-viewport svg [data-sub-bracket], #score-viewport svg [data-orch-bracket]\").length >= 1", "system bracket/brace"],
  ["perc_mallet", "w28_perc_mallet_pictograms", "document.querySelectorAll(\"#score-viewport svg [data-mallet]\").length >= 5", "5 percussion mallet pictograms"],
  ["perc_change", "w28_perc_changeover_box", "document.querySelectorAll(\"#score-viewport svg [data-perc-change]\").length >= 2", "boxed percussion changeover"],
  ["lyric_3verse", "w28_vocal_3verse_hymn", "document.querySelectorAll(\"#score-viewport svg [data-lyric-verse='3']\").length >= 1", "3-verse stacked vocal lyrics"],
  ["vocal_elision", "w28_vocal_elision_italian", "document.querySelectorAll(\"#score-viewport svg [data-vocal-elision='1']\").length >= 2", "vocal elision tie arc"],
  ["aleatoric_box", "w28_aleatoric_frame_box", "document.querySelectorAll(\"#score-viewport svg [data-aleatoric-box='1']\").length >= 1", "Ch.20 aleatoric frame box"],
  ["nested_tuplet", "w29_ch10_nested_tuplets", "document.querySelectorAll(\"#score-viewport svg [data-nested-tuplet='5:4']\").length >= 1", "Ch.10 nested tuplet bracket"],
  ["harp_enh", "w29_ch14_harp_reflow_enh", "document.querySelectorAll(\"#score-viewport svg [data-harp-enh]\").length >= 1", "Ch.14 harp enharmonic indicator"],
  ["divisi_trans", "w29_ch19_divisi_transpose", "document.querySelectorAll(\"#score-viewport svg [data-divisi]\").length >= 1 && document.querySelectorAll(\"#score-viewport svg [data-trans-part]\").length >= 2", "Ch.19 divisi & transposing part badges"],
  ["time_bracket_vs", "w29_ch20_time_bracket_vs", "document.querySelectorAll(\"#score-viewport svg [data-time-bracket='5s']\").length >= 1 && document.querySelectorAll(\"#score-viewport svg [data-page-turn='VS']\").length >= 1", "Ch.20 time bracket & V.S. turn cue"],
  ["lp226_articulations", "w30_lp226_articulations", "['rtie','arpUp','arpDown','snap','sferm','lferm'].every(a => document.querySelectorAll(`#score-viewport svg [data-articulation='${a}']`).length >= 1)", "Wave 30 LilyPond v2.26 articulations (rtie/arpUp/arpDown/snap/sferm/lferm)"],
];

function parseScenarios() {
  const html = fs.readFileSync(INDEX_HTML, "utf8");
  const out = [];
  const pat = /id:\s*'([a-z0-9_]+)'[\s\S]*?dsl:\s*`([\s\S]*?)`/g;
  let m;
  while ((m = pat.exec(html)) !== null) {
    out.push([m[1], m[2]]);
  }
  return out;
}

function parseArgs(argv) {
  let jsonOut = null;
  let skipBrowser = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--json" && argv[i + 1]) jsonOut = argv[++i];
    else if (argv[i] === "--skip-browser") skipBrowser = true;
  }
  return { jsonOut, skipBrowser };
}

async function runLiveChecks(scenariosById) {
  const chrome = findChrome();
  if (!chrome) return { ok: false, results: [{ error: "Chrome/Chromium not found" }], errors: 0 };

  const tmpProfile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_cov_"));
  const flags = [
    "--headless=new",
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--disable-gpu",
    "--allow-file-access-from-files",
    "--disable-web-security",
    "--remote-debugging-port=0",
    `--user-data-dir=${tmpProfile}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--window-size=1280,1024",
    "about:blank",
  ];
  const proc = spawn(chrome, flags, { stdio: ["ignore", "pipe", "pipe"] });
  let cdp = null;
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

    const fileUrl = `file://${INDEX_HTML}`;
    const results = [];
    const bySc = new Map();
    for (const [feat, sid, expr, desc] of LIVE_ASSERTIONS) {
      if (!bySc.has(sid)) bySc.set(sid, []);
      bySc.get(sid).push([feat, expr, desc]);
    }

    for (const [sid, checks] of bySc.entries()) {
      if (!scenariosById.has(sid)) {
        for (const [feat, , desc] of checks) {
          results.push({ feature: feat, scenario: sid, desc, pass: false, detail: "missing scenario" });
        }
        continue;
      }
      await cdp.eval("window.__covOld = 1;");
      const query = `scenario=${sid}`;
      await cdp.call("Page.navigate", { url: `${fileUrl}?${query}` });
      const t0 = Date.now();
      let ready = false;
      while (Date.now() - t0 < 8000) {
        const ok = await cdp.eval(
          `!window.__covOld && location.search === ${JSON.stringify("?" + query)} && Boolean(document.querySelectorAll('#score-viewport svg').length > 0)`
        );
        if (ok === true) {
          ready = true;
          break;
        }
        await new Promise((r) => setTimeout(r, 80));
      }
      if (!ready) {
        for (const [feat, , desc] of checks) {
          results.push({ feature: feat, scenario: sid, desc, pass: false, detail: "render timeout" });
        }
        continue;
      }
      for (const [feat, expr, desc] of checks) {
        const res = await cdp.eval(`(() => { try { return Boolean(${expr}); } catch (e) { return 'ERR:' + e.message; } })()`);
        results.push({ feature: feat, scenario: sid, desc, pass: res === true, detail: String(res) });
      }
    }

    const browserErrors = cdp.errors.length;
    return { ok: results.every((r) => r.pass) && browserErrors === 0, results, errors: browserErrors };
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(tmpProfile, { recursive: true, force: true }); } catch {}
  }
}

async function main() {
  const { jsonOut, skipBrowser } = parseArgs(process.argv.slice(2));
  const scenarios = parseScenarios();
  const scenariosById = new Map(scenarios);
  const pm = JSON.parse(fs.readFileSync(PARITY_MATRIX, "utf8"));

  const tracked = new Set();
  for (const cat of pm.categories || []) {
    for (const t of cat.tests || []) {
      if (!t.includes(" ")) tracked.add(t);
    }
  }

  const dangling = [...tracked].filter((x) => !scenariosById.has(x)).sort();
  const untracked = [...scenariosById.keys()].filter((x) => !tracked.has(x)).sort();

  const featureCounts = {};
  const sparseFeatures = [];
  for (const [name, rx] of FEATURE_PATTERNS) {
    const ids = scenarios.filter(([, dsl]) => rx.test(dsl)).map(([sid]) => sid);
    featureCounts[name] = { count: ids.length, sample_ids: ids.slice(0, 5) };
    if (ids.length < 3) sparseFeatures.push({ feature: name, count: ids.length });
  }

  let liveOk = true;
  let liveResults = [];
  let browserErrors = 0;
  if (!skipBrowser) {
    const live = await runLiveChecks(scenariosById);
    liveOk = live.ok;
    liveResults = live.results;
    browserErrors = live.errors;
  }

  const overallPass = dangling.length === 0 && untracked.length === 0 && liveOk && browserErrors === 0;
  const report = {
    _attribution: {
      author: "Daniel White",
      handle: "1337farm",
      repository: "https://github.com/1337farm/rattle",
      branch: "feat/wasm-target",
      license: "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
      canonical_hub: "https://github.com/1337farm/licensing",
    },
    scenarios_total: scenarios.length,
    matrix_tracked: tracked.size,
    dangling_refs: dangling,
    untracked_scenarios: untracked,
    feature_counts: featureCounts,
    sparse_features_lt3: sparseFeatures,
    live_assertions_run: liveResults.length,
    live_assertions_passed: liveResults.filter((r) => r.pass).length,
    live_assertions: liveResults,
    browser_errors: browserErrors,
    status: overallPass ? "PASS" : "FAIL",
  };

  console.log("=== URTEXT STUDIO COVERAGE-ASSERTION AUDIT ===");
  console.log(`Scenarios: ${scenarios.length} | Tracked: ${tracked.size} | Dangling: ${dangling.length} | Untracked: ${untracked.length}`);
  console.log(`Sparse features (<3 scenarios): ${sparseFeatures.length}`);
  for (const sf of sparseFeatures) {
    console.log(`  [SPARSE] ${sf.feature}: ${sf.count} scenario(s)`);
  }
  if (!skipBrowser) {
    console.log(`Live SVG assertions: ${report.live_assertions_passed}/${report.live_assertions_run} passed | Browser errors: ${browserErrors}`);
    for (const r of liveResults) {
      console.log(`  [${r.pass ? "PASS" : "FAIL"}] ${r.feature} (${r.scenario}): ${r.desc} -> ${r.detail}`);
    }
  }
  if (jsonOut) {
    fs.writeFileSync(jsonOut, JSON.stringify(report, null, 2) + "\n", "utf8");
    console.log(`Wrote report: ${jsonOut}`);
  }
  process.exit(overallPass ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
