#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

/**
 * Zero-dependency headless Chrome runner for Urtext Studio's self-diagnosing engraver audit
 * and visual screenshot regression checks.
 *
 * Usage:
 *   node examples/urtext-studio-wasm/web/run_audit_chrome.mjs
 *   node examples/urtext-studio-wasm/web/run_audit_chrome.mjs --screenshots /tmp/urtext_shots
 */
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
};

const chromeBin = process.env.CHROME_BIN || ['google-chrome', 'chromium', 'chromium-browser'].find((b) => {
  try { execFileSync('which', [b], { stdio: 'ignore' }); return true; } catch { return false; }
});
if (!chromeBin) {
  console.error('No Chrome/Chromium binary found. Set CHROME_BIN to your browser path.');
  process.exit(1);
}

const args = process.argv.slice(2);
const shotIdx = args.indexOf('--screenshots');
const shotDir = shotIdx >= 0 ? args[shotIdx + 1] : null;

const server = http.createServer((req, res) => {
  const urlPath = (req.url || '/').split('?')[0];
  const rel = urlPath === '/' ? 'index.html' : urlPath.replace(/^\/+/, '');
  const full = path.join(__dirname, rel);
  if (!full.startsWith(__dirname) || !fs.existsSync(full)) {
    res.writeHead(404);
    res.end('Not found');
    return;
  }
  const ext = path.extname(full);
  res.writeHead(200, {
    'Content-Type': MIME[ext] || 'application/octet-stream',
    'Cross-Origin-Opener-Policy': 'same-origin',
    'Cross-Origin-Embedder-Policy': 'require-corp',
  });
  fs.createReadStream(full).pipe(res);
});

await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const { port } = server.address();
const baseUrl = `http://127.0.0.1:${port}/index.html`;

try {
  const commonFlags = ['--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage'];
  const dom = execFileSync(chromeBin, [
    ...commonFlags,
    '--virtual-time-budget=5000',
    '--dump-dom',
    `${baseUrl}?audit=1`,
  ], { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });

  const match = dom.match(/<pre id="audit-json-output"[^>]*>([\s\S]*?)<\/pre>/);
  if (!match || !match[1].trim()) {
    console.error('Audit output not found in rendered DOM.');
    process.exitCode = 1;
  } else {
    const raw = match[1].replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&').replace(/&quot;/g, '"');
    const report = JSON.parse(raw);
    console.log(`Urtext Engraver Chrome Audit: ${report.passedRuns}/${report.totalRuns} passed (${report.failedRuns} failed)`);
    for (const r of report.results.filter((x) => !x.ok)) {
      console.log(`  FAIL ${r.id} @${r.width}px tr=${r.transpose}: ${r.issues.map((i) => `p.${i.page} [${i.code}] ${i.label}`).join('; ')}`);
    }
    if (report.failedRuns > 0) process.exitCode = 1;
  }

  if (shotDir) {
    fs.mkdirSync(shotDir, { recursive: true });
    const shots = [
      { name: 'mozart_p1_cream.png', q: 'preset=mozart_k545&page=0&theme=cream', w: 960, h: 1100 },
      { name: 'moonlight_p2_m7_cream.png', q: 'preset=beethoven_moonlight&page=1&theme=cream', w: 960, h: 1100 },
      { name: 'moonlight_p1_slate.png', q: 'preset=beethoven_moonlight&page=0&theme=slate', w: 960, h: 1100 },
      { name: 'lab_triplet_slur.png', q: 'scenario=slanted_triplet_slur&hitboxes=1', w: 960, h: 900 },
      { name: 'lab_poly_ledger_artic.png', q: 'scenario=poly_ledger_artic&hitboxes=1', w: 960, h: 900 },
    ];
    for (const s of shots) {
      const outPath = path.join(shotDir, s.name);
      execFileSync(chromeBin, [
        ...commonFlags,
        `--window-size=${s.w},${s.h}`,
        '--virtual-time-budget=3000',
        `--screenshot=${outPath}`,
        `${baseUrl}?${s.q}`,
      ], { stdio: 'ignore' });
      console.log(`Saved screenshot: ${outPath}`);
    }
  }
} finally {
  server.close();
}
