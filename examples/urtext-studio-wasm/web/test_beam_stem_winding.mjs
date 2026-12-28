#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js port of test_beam_stem_winding.py.
// Guards against opposing CW/CCW quad winding inside batched <path data-beam-count>.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(HERE, "index.html");

const TEST_DSL = `title: Beam Winding Regression
time: 4/4
key: C
clef: treble

V1:
(C4:8 D4:8) (E4:8 F4:8) (G4:16 A4:16 G4:16 F4:16) (E4:8 D4:8) |
(E5:8 D5:8) (C5:8 B4:8) (F5:16 E5:16 D5:16 C5:16) (B4:8 C5:8) ||
`;

const QUAD_RE =
  /M\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s*L\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s*L\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s*L\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s*Z/g;

function signedCross(pts) {
  const [x0, y0] = pts[0];
  const [x1, y1] = pts[1];
  const [x2, y2] = pts[2];
  return (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
}

async function main() {
  const chrome = findChrome();
  if (!chrome) {
    console.error("ERROR: Chromium/Chrome not found");
    process.exit(1);
  }
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_beam_"));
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
  let passed = 0;
  let failed = 0;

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
        "Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply'))"
      );
      if (ready) break;
      await new Promise((r) => setTimeout(r, 120));
    }

    const paths = await cdp.eval(`(() => {
      const ed = document.getElementById('dsl-editor');
      ed.value = ${JSON.stringify(TEST_DSL)};
      document.getElementById('btn-dsl-apply').click();
      return Array.from(document.querySelectorAll('#pages-container svg path[data-beam-count], #score-viewport svg path[data-beam-count]'))
        .map(p => ({
          fillRule: p.getAttribute('fill-rule') || 'nonzero',
          beamCount: parseInt(p.getAttribute('data-beam-count') || '0', 10),
          d: p.getAttribute('d') || ''
        }));
    })()`);

    if (!paths || paths.length === 0) {
      console.log("  [FAIL] svg_beam_stem_winding_invariant: No batched path[data-beam-count] elements found");
      failed++;
    } else {
      let totalQuads = 0;
      let posQuads = 0;
      let negQuads = 0;
      let beamTotal = 0;
      for (const p of paths) {
        beamTotal += p.beamCount;
        let m;
        QUAD_RE.lastIndex = 0;
        while ((m = QUAD_RE.exec(p.d)) !== null) {
          const vals = m.slice(1).map(Number);
          const pts = [[vals[0], vals[1]], [vals[2], vals[3]], [vals[4], vals[5]], [vals[6], vals[7]]];
          const c = signedCross(pts);
          totalQuads++;
          if (c > 1e-6) posQuads++;
          else if (c < -1e-6) negQuads++;
        }
      }
      if (beamTotal < 4 || totalQuads < 10) {
        console.log(`  [FAIL] svg_beam_stem_winding_invariant: Unexpectedly few beams/quads (beams=${beamTotal}, quads=${totalQuads})`);
        failed++;
      } else if (posQuads > 0 && negQuads > 0) {
        console.log(`  [FAIL] svg_beam_stem_winding_invariant: Mixed winding signs: pos=${posQuads}, neg=${negQuads}`);
        failed++;
      } else {
        console.log(`  [PASS] svg_beam_stem_winding_invariant: beams=${beamTotal} quads=${totalQuads} pos=${posQuads} neg=${negQuads}`);
        passed++;
      }
    }
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }

  console.log(`=== BEAM/STEM WINDING REGRESSION TEST: ${passed}/${passed + failed} passed (${failed} failed) ===`);
  process.exit(failed === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
