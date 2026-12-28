#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js port of compare_svg_engines.py.
// Automated SVG-vs-SVG structural & geometry parity comparator for dual_suite/.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(HERE, "index.html");
const DEFAULT_DUAL_SUITE = path.join(HERE, "dual_suite");
const DEFAULT_OUT_JSON = path.join(HERE, "svg_parity_diff.json");

function parseSvgMetrics(svgText) {
  const vbMatch = svgText.match(/\bviewBox\s*=\s*["']([^"']*)["']/i);
  const vb = vbMatch ? vbMatch[1].trim() : "";
  const vbParts = vb ? vb.split(/[\s,]+/).filter(Boolean).map(Number) : [];
  const vbW = vbParts.length === 4 ? vbParts[2] : 0.0;
  const vbH = vbParts.length === 4 ? vbParts[3] : 0.0;

  const counts = { path: 0, line: 0, rect: 0, circle: 0, ellipse: 0, text: 0, polygon: 0, g: 0 };
  const tagRx = /<([a-zA-Z0-9_:-]+)(?=[\s/>])/g;
  let m;
  while ((m = tagRx.exec(svgText)) !== null) {
    const raw = m[1];
    const tag = raw.includes(":") ? raw.split(":").pop() : raw;
    if (Object.prototype.hasOwnProperty.call(counts, tag)) counts[tag]++;
  }

  return {
    viewBox: vb,
    viewBox_width: Number(vbW.toFixed(2)),
    viewBox_height: Number(vbH.toFixed(2)),
    aspect_ratio: vbH > 0 ? Number((vbW / vbH).toFixed(4)) : 0.0,
    primitives: counts,
    bytes: Buffer.byteLength(svgText, "utf8"),
  };
}

function stripCommentLines(dslText) {
  return dslText
    .split(/\r?\n/)
    .filter((ln) => !ln.trimStart().startsWith("#"))
    .join("\n")
    .trim();
}

function round4(n) {
  return Number(n.toFixed(4));
}

function parseArgs(argv) {
  const args = {
    dualSuiteDir: DEFAULT_DUAL_SUITE,
    lilypondSvgDir: DEFAULT_DUAL_SUITE,
    verovioSvgDir: path.join(HERE, "verovio_svgs"),
    musescoreSvgDir: null,
    exportUrtextSvgDir: null,
    out: DEFAULT_OUT_JSON,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--dual-suite-dir" && argv[i + 1]) args.dualSuiteDir = argv[++i];
    else if (a === "--lilypond-svg-dir" && argv[i + 1]) args.lilypondSvgDir = argv[++i];
    else if (a === "--verovio-svg-dir" && argv[i + 1]) args.verovioSvgDir = argv[++i];
    else if (a === "--musescore-svg-dir" && argv[i + 1]) args.musescoreSvgDir = argv[++i];
    else if (a === "--export-urtext-svg-dir" && argv[i + 1]) args.exportUrtextSvgDir = argv[++i];
    else if (a === "--out" && argv[i + 1]) args.out = argv[++i];
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const manifestPath = path.join(args.dualSuiteDir, "manifest.json");
  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  const cases = manifest.cases || [];

  if (args.exportUrtextSvgDir) {
    fs.mkdirSync(args.exportUrtextSvgDir, { recursive: true });
  }

  const chrome = findChrome();
  if (!chrome) {
    console.error("ERROR: Chromium/Chrome binary not found");
    process.exit(1);
  }

  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_svg_diff_"));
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
  let errors = 0;
  let comparedWithLp = 0;
  let comparedWithVrv = 0;
  let comparedWithMs = 0;
  const results = [];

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

    for (let i = 0; i < 40; i++) {
      const ready = await cdp.eval(
        "Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"
      );
      if (ready) break;
      await new Promise((r) => setTimeout(r, 150));
    }

    for (const c of cases) {
      const cid = c.id;
      const urPath = path.join(args.dualSuiteDir, c.files.urtext);
      const dsl = stripCommentLines(fs.readFileSync(urPath, "utf8"));
      const dslJson = JSON.stringify(dsl);

      const js = `(() => {
        const ed = document.getElementById('dsl-editor');
        const btn = document.getElementById('btn-dsl-apply');
        ed.value = ${dslJson};
        btn.click();
        const svg = document.querySelector('#score-viewport svg');
        if (!svg) return null;
        const noteHits = Array.from(svg.querySelectorAll('.note-group')).reduce((a, g) => a + ((g.getAttribute('data-midi') || '').split(',').filter(Boolean).length || 1), 0);
        const statusEl = document.getElementById('dsl-status');
        const vb = svg.viewBox && svg.viewBox.baseVal;
        const pageW = vb ? vb.width : 85;
        const pageH = vb ? vb.height : 110;
        const tol = 0.85;
        const overflows = [];
        const textBoxes = [];
        const sctm = svg.getCTM();
        for (const t of svg.querySelectorAll('text')) {
          const txt = (t.textContent || '').trim();
          if (!txt) continue;
          let bb;
          try { bb = t.getBBox(); } catch (e) { continue; }
          if (bb.width <= 0 || bb.height <= 0) continue;
          let x0 = bb.x, y0 = bb.y, x1 = bb.x + bb.width, y1 = bb.y + bb.height;
          const ctm = t.getCTM();
          if (ctm && sctm) {
            const inv = sctm.inverse().multiply(ctm);
            const pts = [[bb.x, bb.y], [bb.x + bb.width, bb.y], [bb.x, bb.y + bb.height], [bb.x + bb.width, bb.y + bb.height]]
              .map(([px, py]) => [inv.a * px + inv.c * py + inv.e, inv.b * px + inv.d * py + inv.f]);
            x0 = Math.min(...pts.map(p => p[0])); x1 = Math.max(...pts.map(p => p[0]));
            y0 = Math.min(...pts.map(p => p[1])); y1 = Math.max(...pts.map(p => p[1]));
          }
          if (x0 < -tol || y0 < -tol || x1 > pageW + tol || y1 > pageH + tol) {
            overflows.push({ txt, x0: +x0.toFixed(2), y0: +y0.toFixed(2), x1: +x1.toFixed(2), y1: +y1.toFixed(2) });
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
        const rawHtml = svg.outerHTML;
        const nonFinite = /\\bNaN\\b|\\bInfinity\\b|undefined/.test(rawHtml);
        return {
          svg: rawHtml,
          note_hits: noteHits,
          status: statusEl ? statusEl.textContent.trim() : '',
          has_viewbox: svg.hasAttribute('viewBox'),
          collisions,
          overflows,
          non_finite: nonFinite
        };
      })()`;

      const payload = await cdp.eval(js);
      if (!payload || !payload.svg) {
        errors++;
        results.push({ id: cid, status: "URTEXT_RENDER_ERROR" });
        continue;
      }

      const urSvg = payload.svg;
      if (args.exportUrtextSvgDir) {
        fs.writeFileSync(path.join(args.exportUrtextSvgDir, `${cid}.svg`), urSvg, "utf8");
      }

      const urMetrics = parseSvgMetrics(urSvg);
      urMetrics.note_hits = payload.note_hits;
      urMetrics.dsl_status = payload.status;
      urMetrics.collisions = (payload.collisions || []).length;
      urMetrics.overflows = (payload.overflows || []).length;
      urMetrics.non_finite = Boolean(payload.non_finite);

      const expectedUrtext = c.expected_urtext_note_hits ?? c.note_count;
      const entry = {
        id: cid,
        title: c.title,
        expected_notes: c.note_count,
        expected_urtext_note_hits: expectedUrtext,
        expected_measures: c.measures,
        urtext: urMetrics,
        urtext_note_delta: payload.note_hits - expectedUrtext,
      };

      // LilyPond SVG
      let lpPath = path.join(args.lilypondSvgDir, `${cid}.svg`);
      if (!fs.existsSync(lpPath)) {
        const alt = path.join(args.lilypondSvgDir, `${cid}-1.svg`);
        if (fs.existsSync(alt)) lpPath = alt;
      }
      if (fs.existsSync(lpPath)) {
        const lpMetrics = parseSvgMetrics(fs.readFileSync(lpPath, "utf8"));
        entry.lilypond = lpMetrics;
        entry.comparison_status = "COMPARED";
        entry.aspect_ratio_delta = round4(urMetrics.aspect_ratio - lpMetrics.aspect_ratio);
        comparedWithLp++;
      } else {
        entry.lilypond = null;
        entry.comparison_status = "LILYPOND_SVG_NOT_PRESENT";
      }

      // Verovio SVG (cached file only; Python verovio module removed)
      const vrvPath = args.verovioSvgDir ? path.join(args.verovioSvgDir, `${cid}.svg`) : "";
      if (vrvPath && fs.existsSync(vrvPath)) {
        const vrvMetrics = parseSvgMetrics(fs.readFileSync(vrvPath, "utf8"));
        entry.verovio = vrvMetrics;
        entry.verovio_status = "COMPARED";
        entry.verovio_aspect_ratio_delta = round4(urMetrics.aspect_ratio - vrvMetrics.aspect_ratio);
        comparedWithVrv++;
      } else {
        entry.verovio = null;
        entry.verovio_status = "VEROVIO_SVG_NOT_PRESENT";
      }

      // MuseScore SVG
      let msPath = args.musescoreSvgDir ? path.join(args.musescoreSvgDir, `${cid}.svg`) : "";
      if (msPath && !fs.existsSync(msPath)) {
        const msAlt = path.join(args.musescoreSvgDir, `${cid}-1.svg`);
        if (fs.existsSync(msAlt)) msPath = msAlt;
      }
      if (msPath && fs.existsSync(msPath)) {
        const msMetrics = parseSvgMetrics(fs.readFileSync(msPath, "utf8"));
        entry.musescore = msMetrics;
        entry.musescore_status = "COMPARED";
        comparedWithMs++;
      } else {
        entry.musescore = null;
        entry.musescore_status = "MUSESCORE_SVG_NOT_PRESENT";
      }

      if (
        entry.urtext_note_delta !== 0 ||
        urMetrics.dsl_status.includes("⚠") ||
        urMetrics.collisions > 0 ||
        urMetrics.overflows > 0 ||
        urMetrics.non_finite
      ) {
        errors++;
        entry.status = "URTEXT_PARITY_MISMATCH";
      }
      results.push(entry);
    }
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }

  const report = {
    _attribution: {
      author: "Daniel White",
      handle: "1337farm",
      repository: "https://github.com/1337farm/rattle",
      license: "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
      canonical_hub: "https://github.com/1337farm/licensing",
    },
    total_cases: cases.length,
    urtext_rendered: cases.length - errors,
    urtext_errors: errors,
    lilypond_compared: comparedWithLp,
    lilypond_missing: cases.length - comparedWithLp,
    verovio_compared: comparedWithVrv,
    verovio_missing: cases.length - comparedWithVrv,
    musescore_compared: comparedWithMs,
    musescore_missing: cases.length - comparedWithMs,
    cases: results,
  };

  fs.writeFileSync(args.out, JSON.stringify(report, null, 2) + "\n", "utf8");
  console.log(`Urtext SVG render: ${report.urtext_rendered}/${report.total_cases} (errors=${errors})`);
  console.log(`LilyPond SVG diff: ${comparedWithLp}/${report.total_cases} compared (${report.lilypond_missing} not present locally)`);
  console.log(`Verovio SVG diff:  ${comparedWithVrv}/${report.total_cases} compared (${report.verovio_missing} not present locally)`);
  console.log(`MuseScore SVG diff:${comparedWithMs}/${report.total_cases} compared (${report.musescore_missing} not present locally)`);
  const reqMissing = [];
  if (process.argv.includes("--require-lilypond") && report.lilypond_missing > 0) reqMissing.push(`lilypond:${report.lilypond_missing}`);
  if (process.argv.includes("--require-verovio") && report.verovio_missing > 0) reqMissing.push(`verovio:${report.verovio_missing}`);
  if (process.argv.includes("--require-musescore") && report.musescore_missing > 0) reqMissing.push(`musescore:${report.musescore_missing}`);
  if (reqMissing.length > 0) {
    console.error(`ERROR: required SVG references missing: ${reqMissing.join(", ")}`);
    process.exit(1);
  }
  console.log(`Wrote ${args.out}`);
  process.exit(errors === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
