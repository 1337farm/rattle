#!/usr/bin/env node
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Node.js + headless Chromium CDP renderer for Urtext Studio itself.
// Loads web/index.html (urtext_engine.wasm + 07_engraver.js), engraves real .urtext
// DSL snippets for all 32 exact Urtext OMR classes (0..31), strips <title>/<desc>
// metadata (zero label leakage), and rasterizes real engraved vector SVGs to
// 48x64 binary P5 PGM crops ready for `render_real_umc1_crops --import-pgm-dir`.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "../web/cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.resolve(HERE, "../web/index.html");

function parseArgs(argv) {
  let inDir = null;
  let outDir = null;
  let svgDir = null;
  let width = 48;
  let height = 64;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--in-dir" && argv[i + 1]) inDir = path.resolve(argv[++i]);
    else if (argv[i] === "--out-dir" && argv[i + 1]) outDir = path.resolve(argv[++i]);
    else if (argv[i] === "--svg-dir" && argv[i + 1]) svgDir = path.resolve(argv[++i]);
    else if (argv[i] === "--width" && argv[i + 1]) width = Number(argv[++i]);
    else if (argv[i] === "--height" && argv[i + 1]) height = Number(argv[++i]);
    else {
      console.error(`unknown arg: ${argv[i]}`);
      process.exit(2);
    }
  }
  if (!inDir || !outDir) {
    console.error("Usage: render_urtext_crops.mjs --in-dir <snippets/urtext_studio> --out-dir <pgms> [--svg-dir <svgs>] [--width 48] [--height 64]");
    process.exit(2);
  }
  return { inDir, outDir, svgDir, width, height };
}

function stripSvgMetadata(svg) {
  return svg
    .replace(/<title[^>]*>[\s\S]*?<\/title>/gi, "")
    .replace(/<desc[^>]*>[\s\S]*?<\/desc>/gi, "");
}

async function main() {
  const { inDir, outDir, svgDir, width, height } = parseArgs(process.argv.slice(2));
  if (!fs.existsSync(INDEX_HTML)) {
    throw new Error(`Missing Urtext Studio app: ${INDEX_HTML}`);
  }
  const files = fs.readdirSync(inDir).filter((f) => f.endsWith(".urtext")).sort();
  if (files.length === 0) {
    throw new Error(`No .urtext files found in ${inDir}`);
  }
  fs.mkdirSync(outDir, { recursive: true });
  if (svgDir) fs.mkdirSync(svgDir, { recursive: true });

  const chrome = findChrome();
  if (!chrome) throw new Error("Chromium/Chrome binary not found");

  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_omr_crops_"));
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
  try {
    const port = await new Promise((resolve, reject) => {
      let buf = "";
      const timer = setTimeout(() => reject(new Error("CDP port timeout")), 15000);
      proc.stderr.on("data", (c) => {
        buf += c.toString("utf8");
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

    cdp = new SimpleCDP(await getWsUrl(port));
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");

    let ready = false;
    for (let i = 0; i < 80; i++) {
      ready = await cdp.eval(
        "Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"
      );
      if (ready) break;
      await new Promise((r) => setTimeout(r, 100));
    }
    if (!ready) throw new Error("Timed out waiting for Urtext Studio SVG viewport");

    let rendered = 0;
    let warnings = 0;
    for (const file of files) {
      const base = file.slice(0, -".urtext".length);
      const clsPrefix = base.slice(0, 3);
      const name = base.slice(4);
      const dsl = fs.readFileSync(path.join(inDir, file), "utf8").trim();

      const res = await cdp.eval(`(async () => {
        const ed = document.getElementById('dsl-editor');
        ed.value = ${JSON.stringify(dsl)};
        document.getElementById('btn-dsl-apply').click();
        const stEl = document.getElementById('dsl-status');
        const status = stEl ? stEl.textContent.trim() : '';
        const svgEl = document.querySelector('#score-viewport svg');
        if (!svgEl) return { ok: false, error: 'no svg rendered', status };

        const clone = svgEl.cloneNode(true);
        clone.querySelectorAll('title, desc').forEach((n) => n.remove());
        if (!clone.getAttribute('xmlns')) clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
        const vb = (clone.getAttribute('viewBox') || '0 0 800 1000').split(/\\s+/).map(Number);
        const svgStr = new XMLSerializer().serializeToString(clone);

        // Rasterize the top-left music system crop via HTML Canvas (zero external binaries)
        const blob = new Blob([svgStr], { type: 'image/svg+xml;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        try {
          const img = new Image();
          await new Promise((resolve, reject) => {
            img.onload = resolve;
            img.onerror = () => reject(new Error('svg image decode failed'));
            img.src = url;
          });
          const canvas = document.createElement('canvas');
          canvas.width = ${width};
          canvas.height = ${height};
          const ctx = canvas.getContext('2d');
          ctx.fillStyle = '#ffffff';
          ctx.fillRect(0, 0, ${width}, ${height});
          // Crop top music region where clef/time/notes sit
          const srcW = Math.min(img.naturalWidth || vb[2] || 220, 220);
          const srcH = Math.min(img.naturalHeight || vb[3] || 180, 180);
          ctx.drawImage(img, 0, 0, srcW, srcH, 0, 0, ${width}, ${height});
          const rgba = ctx.getImageData(0, 0, ${width}, ${height}).data;
          const gray = new Array(${width * height});
          let dark = 0;
          for (let p = 0; p < ${width * height}; p++) {
            const g = Math.round(0.299 * rgba[p*4] + 0.587 * rgba[p*4+1] + 0.114 * rgba[p*4+2]);
            gray[p] = g;
            if (g < 220) dark++;
          }
          return { ok: true, status, svg: svgStr, gray, dark };
        } finally {
          URL.revokeObjectURL(url);
        }
      })()`, true);

      if (!res || !res.ok) {
        throw new Error(`Urtext render failed for ${file}: ${res ? res.error : "empty"}`);
      }
      if (res.status && res.status.includes("⚠")) warnings++;

      const cleanSvg = stripSvgMetadata(res.svg);
      if (svgDir) {
        fs.writeFileSync(path.join(svgDir, `urtext_${base}.svg`), cleanSvg);
      }

      const header = Buffer.from(`P5\n${width} ${height}\n255\n`, "ascii");
      const pixels = Buffer.from(res.gray);
      const pgmPath = path.join(outDir, `${clsPrefix}_urtext_${name}.pgm`);
      fs.writeFileSync(pgmPath, Buffer.concat([header, pixels]));
      rendered++;
    }

    console.log(
      `URTEXT_CROPS_OK rendered=${rendered} warnings=${warnings} size=${width}x${height} out_dir=${outDir}`
    );
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try {
      fs.rmSync(profile, { recursive: true, force: true });
    } catch {}
  }
}

main().catch((e) => {
  console.error(`FAIL: ${e.message || e}`);
  process.exit(1);
});
