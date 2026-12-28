// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js Live Headless Chrome SVG Visual Quality Gate.
// Replaces examples/urtext-studio-wasm/web/check_visual_quality.py.

import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));

const VISUAL_SCENARIOS = [
  ["w23_piano_trio_groups", { brackets: "[data-sub-bracket], [data-orch-bracket]" }],
  ["w23_quartet_subbracket", { brackets: "[data-sub-bracket], [data-orch-bracket]" }],
  ["w23_bach_4voice_fugue_v2b", {}],
  ["w23_piccolo_treble8va", { clef: "[data-clef='treble8va']" }],
  ["w23_contrabass_8vb", { clef: "[data-clef='bass8vb']" }],
  ["w23_soprano_c_clef", { clef: "[data-clef='soprano']" }],
  ["w23_ottava_15ma_15mb", { ottava: "[data-ottava]" }],
  ["w23_wavy_glissando", { gliss: "[data-gliss-style='wavy']" }],
  ["w23_percent_measure_repeat", { mrep: "[data-measure-repeat]" }],
  ["w23_176score_master_capstone", { ottava: "[data-ottava]", gliss: "[data-gliss-style='wavy']", mrep: "[data-measure-repeat]" }],
  ["w25_mezzo_c_clef", { clef: "[data-clef='mezzo']" }],
  ["w25_baritone_clef", { clef: "[data-clef='baritone']" }],
  ["w25_two_bar_mrep2", { mrep2: "[data-measure-repeat='2']" }],
  ["w25_diamond_harmonics", { diamond: "[data-notehead='diamond']" }],
  ["w25_square_noteheads", { square: "[data-notehead='square']" }],
  ["w25_sostenuto_una_corda", {}],
  ["w25_full_c_clef_family", { clef_s: "[data-clef='soprano']", clef_m: "[data-clef='mezzo']", clef_a: "[data-clef='alto']", clef_t: "[data-clef='tenor']" }],
  ["w25_184_master_capstone", { clef_m: "[data-clef='mezzo']", clef_b: "[data-clef='baritone']", mrep2: "[data-measure-repeat='2']", diamond: "[data-notehead='diamond']", square: "[data-notehead='square']", ottava: "[data-ottava]", gliss: "[data-gliss-style='wavy']" }],
  ["w27_piccolo_15mb_duo", { clef_8va: "[data-clef='treble8va']", clef_8vb: "[data-clef='bass8vb']", ottava: "[data-ottava]" }],
  ["w27_baritone_4voice_fugue", { clef_b: "[data-clef='baritone']" }],
  ["w27_treble8va_mrep_etude", { clef_8va: "[data-clef='treble8va']", mrep: "[data-measure-repeat]", diamond: "[data-notehead='diamond']" }],
  ["w27_bass8vb_mrep2_study", { clef_8vb: "[data-clef='bass8vb']", mrep2: "[data-measure-repeat='2']", square: "[data-notehead='square']" }],
  ["w27_v2b_15mb_keyboard", { ottava: "[data-ottava]", mrep: "[data-measure-repeat]", mrep2: "[data-measure-repeat='2']" }],
  ["w27_190_master_capstone", { clef_8va: "[data-clef='treble8va']", clef_b: "[data-clef='baritone']", clef_8vb: "[data-clef='bass8vb']", ottava: "[data-ottava]", mrep: "[data-measure-repeat]", mrep2: "[data-measure-repeat='2']", diamond: "[data-notehead='diamond']", square: "[data-notehead='square']" }],
  ["w28_perc_mallet_pictograms", { mallet: "[data-mallet]" }],
  ["w28_perc_changeover_box", { change: "[data-perc-change]", mallet: "[data-mallet]" }],
  ["w28_vocal_3verse_hymn", { v1: "[data-lyric-verse='1']", v2: "[data-lyric-verse='2']", v3: "[data-lyric-verse='3']" }],
  ["w28_vocal_elision_italian", { elision: "[data-vocal-elision='1']", v2: "[data-lyric-verse='2']" }],
  ["w28_aleatoric_frame_box", { box: "[data-aleatoric-box='1']" }],
  ["w28_196_master_capstone", { mallet: "[data-mallet]", change: "[data-perc-change]", v3: "[data-lyric-verse='3']", elision: "[data-vocal-elision='1']", box: "[data-aleatoric-box='1']" }],
  ["w29_ch10_nested_tuplets", { ntup: "[data-nested-tuplet='5:4']" }],
  ["w29_ch14_harp_reflow_enh", { henh: "[data-harp-enh]" }],
  ["w29_ch19_divisi_transpose", { divisi: "[data-divisi]", trans: "[data-trans-part]" }],
  ["w29_ch20_time_bracket_vs", { tbr: "[data-time-bracket='5s']", vs: "[data-page-turn='VS']", divisi: "[data-divisi]" }],
  ["w30_lp226_articulations", { rtie: "[data-articulation='rtie']", arpUp: "[data-articulation='arpUp']", arpDown: "[data-articulation='arpDown']", snap: "[data-articulation='snap']", sferm: "[data-articulation='sferm']", lferm: "[data-articulation='lferm']" }],
];

function freePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.listen(0, "127.0.0.1", () => {
      const { port } = srv.address();
      srv.close(() => resolve(port));
    });
    srv.on("error", reject);
  });
}

async function waitForScenario(cdp, query, timeoutMs = 8000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const ok = await cdp.eval(
      `!window.__vqOldPage && location.search === ${JSON.stringify("?" + query)} && Boolean(window.__urtextAudit && document.querySelectorAll('#score-viewport svg').length > 0)`
    );
    if (ok) return true;
    await new Promise((r) => setTimeout(r, 80));
  }
  return false;
}

async function inspectSvg(cdp, requiredSelectors) {
  return cdp.eval(`(() => {
    const svg = document.querySelector('#score-viewport svg');
    if (!svg) return { ok: false, error: 'no svg rendered' };
    const vb = svg.viewBox && svg.viewBox.baseVal;
    const pageW = vb ? vb.width : 85;
    const pageH = vb ? vb.height : 110;
    const tol = 0.85;

    const overflows = [];
    const textBoxes = [];
    for (const t of svg.querySelectorAll('text')) {
      const txt = (t.textContent || '').trim();
      if (!txt) continue;
      let bb;
      try { bb = t.getBBox(); } catch { continue; }
      if (bb.width <= 0 || bb.height <= 0) continue;
      const ctm = t.getCTM();
      const sctm = svg.getCTM();
      let x0 = bb.x, y0 = bb.y, x1 = bb.x + bb.width, y1 = bb.y + bb.height;
      if (ctm && sctm) {
        const inv = sctm.inverse().multiply(ctm);
        const pts = [
          [bb.x, bb.y], [bb.x + bb.width, bb.y],
          [bb.x, bb.y + bb.height], [bb.x + bb.width, bb.y + bb.height],
        ].map(([px, py]) => [
          inv.a * px + inv.c * py + inv.e,
          inv.b * px + inv.d * py + inv.f,
        ]);
        x0 = Math.min(...pts.map(p => p[0]));
        x1 = Math.max(...pts.map(p => p[0]));
        y0 = Math.min(...pts.map(p => p[1]));
        y1 = Math.max(...pts.map(p => p[1]));
      }
      if (x0 < -tol || y0 < -tol || x1 > pageW + tol || y1 > pageH + tol) {
        overflows.push({ txt, x0: +x0.toFixed(2), y0: +y0.toFixed(2), x1: +x1.toFixed(2), y1: +y1.toFixed(2), pageW, pageH });
      }
      textBoxes.push({ txt, x0, y0, x1, y1 });
    }

    const collisions = [];
    for (let i = 0; i < textBoxes.length; i++) {
      const a = textBoxes[i];
      const ah = a.y1 - a.y0;
      const ay0 = a.y0 + ah * 0.20, ay1 = a.y1 - ah * 0.16;
      for (let j = i + 1; j < textBoxes.length; j++) {
        const b = textBoxes[j];
        const bh = b.y1 - b.y0;
        const by0 = b.y0 + bh * 0.20, by1 = b.y1 - bh * 0.16;
        if (/^\\d+$/.test(a.txt) && /^\\d+$/.test(b.txt)) {
          const axc = (a.x0 + a.x1) * 0.5, bxc = (b.x0 + b.x1) * 0.5;
          const ayc = (a.y0 + a.y1) * 0.5, byc = (b.y0 + b.y1) * 0.5;
          if (Math.abs(axc - bxc) < 0.25 && Math.abs(ayc - byc) >= 1.5) continue;
        }
        const ox = Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0);
        const oy = Math.min(ay1, by1) - Math.max(ay0, by0);
        if (ox > 0.25 && oy > 0.25) {
          collisions.push({ a: a.txt, b: b.txt, ox: +ox.toFixed(2), oy: +oy.toFixed(2) });
        }
      }
    }

    const selectorChecks = {};
    const reqs = ${JSON.stringify(requiredSelectors)};
    for (const [k, q] of Object.entries(reqs)) {
      const els = [...svg.querySelectorAll(q)];
      let nonZero = 0;
      for (const e of els) {
        try {
          const bb = e.getBBox();
          if (bb.width > 0 || bb.height > 0) nonZero++;
        } catch {}
      }
      selectorChecks[k] = { count: els.length, nonZero };
    }
    return { ok: true, textCount: textBoxes.length, overflows, collisions, selectorChecks };
  })()`);
}

async function main() {
  const chrome = findChrome();
  if (!chrome) {
    console.error("ERROR: Chrome/Chromium binary not found");
    process.exit(1);
  }
  const baseUri = pathToFileURL(path.join(WEB_DIR, "index.html")).href;
  const dbgPort = await freePort();
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_vq_"));
  const proc = spawn(
    chrome,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--disable-gpu",
      "--allow-file-access-from-files",
      "--disable-web-security",
      "--no-first-run",
      "--no-default-browser-check",
      `--remote-debugging-port=${dbgPort}`,
      `--user-data-dir=${profile}`,
      "--window-size=1280,1024",
      baseUri,
    ],
    { stdio: "ignore" }
  );

  let cdp = null;
  const failures = [];
  let count = 0;
  try {
    const wsUrl = await getWsUrl(dbgPort);
    cdp = new SimpleCDP(wsUrl);
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");
    await new Promise((r) => setTimeout(r, 500));

    const runAll = process.argv.includes("--all");
    let scenarios = VISUAL_SCENARIOS;
    if (runAll) {
      const reqMap = new Map(VISUAL_SCENARIOS);
      const html = fs.readFileSync(path.join(WEB_DIR, "index.html"), "utf8");
      const matches = [...html.matchAll(/id:\s*'([a-z0-9_]+)'[\s\S]*?dsl:\s*`/g)];
      scenarios = matches.map((m) => [m[1], reqMap.get(m[1]) || {}]);
    }
    count = scenarios.length;

    for (const [sid, reqs] of scenarios) {
      const query = `scenario=${sid}`;
      await cdp.eval("window.__vqOldPage = true;");
      await cdp.call("Page.navigate", { url: `${baseUri}?${query}` });
      if (!(await waitForScenario(cdp, query))) {
        failures.push(`${sid}: timed out waiting for SVG render`);
        continue;
      }
      const res = await inspectSvg(cdp, reqs);
      if (!res || !res.ok) {
        failures.push(`${sid}: ${res?.error || "eval failed"}`);
        continue;
      }
      if (res.overflows.length) {
        failures.push(`${sid}: ${res.overflows.length} overflow(s): ${JSON.stringify(res.overflows.slice(0, 3))}`);
      }
      if (res.collisions.length) {
        failures.push(`${sid}: ${res.collisions.length} collision(s): ${JSON.stringify(res.collisions.slice(0, 3))}`);
      }
      for (const [k, v] of Object.entries(res.selectorChecks)) {
        if (v.nonZero < 1) {
          failures.push(`${sid}: selector '${k}' (${reqs[k]}) has 0 non-zero bboxes (count=${v.count})`);
        }
      }
      if (!runAll || res.overflows.length || res.collisions.length) {
        console.log(
          `  [VQ] ${sid}: text=${res.textCount} collisions=${res.collisions.length} overflows=${res.overflows.length}`
        );
      }
    }

    if (cdp.errors.length) {
      failures.push(`BROWSER_ERRORS: ${cdp.errors.length} -> ${JSON.stringify(cdp.errors.slice(0, 5))}`);
    } else {
      console.log("  [VQ] Browser errors: 0");
    }
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }

  if (failures.length) {
    console.error("\nVISUAL QUALITY GATE FAILED:");
    for (const f of failures) console.error("  -", f);
    process.exit(1);
  }
  console.log(`\nVISUAL QUALITY GATE (Node): ALL CHECKS PASSED (${count}/${count} scenarios)`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
