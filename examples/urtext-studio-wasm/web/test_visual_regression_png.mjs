#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Wave 45 (Layer 13): Blessed-Reference PNG Pixel & SSIM Visual Regression Gate.
// Zero-dependency Node.js port of test_visual_regression_png.py using node:zlib & cdp_client.mjs.

import { spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import zlib from "node:zlib";

import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(__dirname, "index.html");
const BASELINES_DIR = path.join(__dirname, "visual_baselines");
const DIFFS_DIR = path.join(BASELINES_DIR, "diffs");
const MANIFEST_PATH = path.join(BASELINES_DIR, "manifest.json");

const SSIM_THRESHOLD = 0.995;
const MAX_DIFF_PIXEL_PCT = 0.65;

const BENCHMARK_SCORES = [
  ["v01_grand_staff_c", "title: V01 Grand Staff\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | B4:4 G4:4 E4:4 C4:4 ||\nV2:\nC3:2 G2:2 | C3:1 ||"],
  ["v02_4staff_quartet", "title: V02 String Quartet\ntime: 4/4\nkey: G\nclefs: treble,treble,alto,bass\nV1:\nG5:4 F#5:4 E5:4 D5:4 | G5:1 ||\nV2:\nB4:4 A4:4 G4:4 F#4:4 | B4:1 ||\nV3:\nD4:4 D4:4 C4:4 C4:4 | D4:1 ||\nV4:\nG2:2 C3:2 | G2:1 ||"],
  ["v03_satb_3verse_lyrics", "title: V03 3-Verse Lyrics\ntime: 4/4\nkey: F\nV1:\n@lyr:Al- @lyr2:Glo- @lyr3:Sing F4:4 @lyr:le- @lyr2:ri- @lyr3:a A4:4 @lyr:lu- @lyr2:a @lyr3:new C5:4 @lyr:ia @lyr2:now @lyr3:song A4:4 | F4:1 ||\nV2:\nF3:2 C3:2 | F3:1 ||"],
  ["v04_guitar_tab_both", "title: V04 Guitar TAB\ninstrument: guitar\nclef: treble8vb\ntime: 4/4\nkey: E\nV1:\nE3:4 G#3:4 B3:4 E4:4 | [E3,B3,E4,G#4]:2 E3:2 ||"],
  ["v05_percussion_mallets", "title: V05 Perc Mallets\ntime: 4/4\nkey: C\nV1:\n@mallet:yarn C4:4 @mallet:rubber D4:4 @mallet:wood E4:4 @mallet:felt F4:4 | @change:Vib G4:2 @mallet:brass C5:2 ||"],
  ["v06_nested_tuplet", "title: V06 Nested Tuplet\ntime: 4/4\nkey: C\nV1:\n@ntup:5:4 C4:8 D4:8 E4:8 F4:8 G4:8 | A4:4 B4:4 C5:2 ||"],
  ["v07_harp_enharmonic", "title: V07 Harp Enharmonic\ntime: 4/4\nkey: C\nV1:\n@henh:D#4=Eb4 D#4:4 Eb4:4 G4:4 B4:4 | C5:2 G4:2 ||"],
  ["v08_chord_clusters", "title: V08 Chord Clusters\ntime: 4/4\nkey: C\nV1:\n[C4,D#4,F#4,G#4,B4]:2 [Db4,E4,G4,Bb4,C5]:2 | [C4,E4,G4,B4,D5]:1 ||"],
  ["v09_mid_clef_key_time", "title: V09 Mid Changes\ntime: 4/4\nkey: C\nV1:\nC4:4 E4:4 G4:4 C5:4 | @clef:bass @key:Bb @time:3/4 Bb2:4 D3:4 F3:4 ||"],
  ["v10_repeats_voltas", "title: V10 Repeats Voltas\ntime: 4/4\nkey: C\nV1:\n|: C4:4 D4:4 E4:4 F4:4 | @volta:1 G4:2 E4:2 :| @volta:2 G4:2 C5:2 ||"],
  ["v11_dynamics_hairpins", "title: V11 Dynamics\ntime: 4/4\nkey: C\nV1:\n@pp C4:4 @< D4:4 E4:4 F4:4 | @ff G4:4 @> F4:4 E4:4 @p C4:4 ||"],
  ["v12_aleatoric_tbr_vs", "title: V12 Contemporary\ntime: 4/4\nkey: C\nV1:\n@box C4:4 E4:4 G4:4 B4:4 | @tbr:6s D5:2 F5:2 @vturn ||"],
  ["v13_diamond_square_heads", "title: V13 Special Heads\ntime: 4/4\nkey: C\nV1:\nC4:4!diamond E4:4!diamond G4:4!sq B4:4!sq | C5:2!diamond G4:2!sq ||"],
  ["v14_16th_beams_slurs", "title: V14 Beams+Slurs\ntime: 4/4\nkey: D\nV1:\n( D4:16 E4:16 F#4:16 G4:16 ) ( A4:16 B4:16 C#5:16 D5:16 ) A4:4 F#4:4 | D4:1 ||"],
  ["v15_jazz_chords_swing", "title: V15 Jazz Chords\ntime: 4/4\nkey: F\nV1:\n@ch:Fmaj7 F4:4 A4:4 C5:4 E5:4 | @ch:Gm7 G4:4 Bb4:4 @ch:C7b9 C5:4 Db5:4 ||"],
  ["v16_capstone_compound", "title: V16 Capstone\ntime: 4/4\nkey: G\nV1:\n@reh:A @mf ( G4:8 A4:8 B4:8 C5:8 ) @< D5:4!acc [E5,G5]:4 | @ff @8va G5:4!diamond F#5:4!sq @> E5:4 D5:4 | @8va:end @p G4:2!ferm r:4 ||\nV2:\n@ped G2:2 D3:2 | @ped:up C3:2 D3:2 | G2:1 ||"],
];

function paethPredictor(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

function decodePngRgb(buf) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  if (buf.length < 8 || !buf.subarray(0, 8).equals(sig)) throw new Error("Invalid PNG signature");
  let pos = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idatChunks = [];
  while (pos + 8 <= buf.length) {
    const len = buf.readUInt32BE(pos);
    const type = buf.subarray(pos + 4, pos + 8).toString("ascii");
    const data = buf.subarray(pos + 8, pos + 8 + len);
    pos += 12 + len;
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
    } else if (type === "IDAT") {
      idatChunks.push(data);
    } else if (type === "IEND") {
      break;
    }
  }
  if (bitDepth !== 8 || (colorType !== 2 && colorType !== 6 && colorType !== 0 && colorType !== 4)) {
    throw new Error(`Unsupported PNG format: bitDepth=${bitDepth} colorType=${colorType}`);
  }
  const bpp = colorType === 6 ? 4 : colorType === 2 ? 3 : colorType === 4 ? 2 : 1;
  const raw = zlib.inflateSync(Buffer.concat(idatChunks));
  const stride = width * bpp;
  const recon = Buffer.alloc(height * stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const rowStart = y * (stride + 1) + 1;
    const outStart = y * stride;
    for (let x = 0; x < stride; x++) {
      const byte = raw[rowStart + x];
      const a = x >= bpp ? recon[outStart + x - bpp] : 0;
      const b = y > 0 ? recon[outStart - stride + x] : 0;
      const c = x >= bpp && y > 0 ? recon[outStart - stride + x - bpp] : 0;
      let val = byte;
      if (filter === 1) val = (byte + a) & 0xff;
      else if (filter === 2) val = (byte + b) & 0xff;
      else if (filter === 3) val = (byte + ((a + b) >> 1)) & 0xff;
      else if (filter === 4) val = (byte + paethPredictor(a, b, c)) & 0xff;
      recon[outStart + x] = val;
    }
  }
  const rgb = new Uint8Array(width * height * 3);
  for (let i = 0; i < width * height; i++) {
    if (colorType === 2 || colorType === 6) {
      rgb[i * 3] = recon[i * bpp];
      rgb[i * 3 + 1] = recon[i * bpp + 1];
      rgb[i * 3 + 2] = recon[i * bpp + 2];
    } else {
      const g = recon[i * bpp];
      rgb[i * 3] = g;
      rgb[i * 3 + 1] = g;
      rgb[i * 3 + 2] = g;
    }
  }
  return { width, height, rgb };
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const typeBuf = Buffer.from(type, "ascii");
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([lenBuf, typeBuf, data, crcBuf]);
}

function encodePngRgb(width, height, rgb) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2; // RGB
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  const stride = width * 3;
  const scanlines = Buffer.alloc(height * (stride + 1));
  for (let y = 0; y < height; y++) {
    scanlines[y * (stride + 1)] = 0;
    scanlines.set(rgb.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
  }
  const idat = zlib.deflateSync(scanlines);
  return Buffer.concat([sig, pngChunk("IHDR", ihdr), pngChunk("IDAT", idat), pngChunk("IEND", Buffer.alloc(0))]);
}

function resizeRgbNearest(src, dstW, dstH) {
  if (src.width === dstW && src.height === dstH) return src;
  const rgb = new Uint8Array(dstW * dstH * 3);
  for (let y = 0; y < dstH; y++) {
    const sy = Math.min(src.height - 1, Math.floor((y * src.height) / dstH));
    for (let x = 0; x < dstW; x++) {
      const sx = Math.min(src.width - 1, Math.floor((x * src.width) / dstW));
      const si = (sy * src.width + sx) * 3;
      const di = (y * dstW + x) * 3;
      rgb[di] = src.rgb[si];
      rgb[di + 1] = src.rgb[si + 1];
      rgb[di + 2] = src.rgb[si + 2];
    }
  }
  return { width: dstW, height: dstH, rgb };
}

function computeSsimAndDiff(imgA, imgB) {
  const b = resizeRgbNearest(imgB, imgA.width, imgA.height);
  const w = imgA.width;
  const h = imgA.height;
  const n = w * h;
  const diffMask = new Uint8Array(n);
  let diffCount = 0;
  const ya = new Float64Array(n);
  const yb = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const p = i * 3;
    const ar = imgA.rgb[p];
    const ag = imgA.rgb[p + 1];
    const ab = imgA.rgb[p + 2];
    const br = b.rgb[p];
    const bg = b.rgb[p + 1];
    const bb = b.rgb[p + 2];
    const md = Math.max(Math.abs(ar - br), Math.abs(ag - bg), Math.abs(ab - bb));
    if (md > 8) {
      diffMask[i] = 1;
      diffCount++;
    }
    ya[i] = 0.299 * ar + 0.587 * ag + 0.114 * ab;
    yb[i] = 0.299 * br + 0.587 * bg + 0.114 * bb;
  }
  const diffPct = (diffCount / n) * 100.0;

  const bh = Math.floor(h / 16);
  const bw = Math.floor(w / 16);
  const c1 = (0.01 * 255.0) ** 2;
  const c2 = (0.03 * 255.0) ** 2;
  let ssimSum = 0;
  let blockCount = 0;
  for (let by = 0; by < bh; by++) {
    for (let bx = 0; bx < bw; bx++) {
      let sumA = 0;
      let sumB = 0;
      for (let dy = 0; dy < 16; dy++) {
        const row = (by * 16 + dy) * w + bx * 16;
        for (let dx = 0; dx < 16; dx++) {
          sumA += ya[row + dx];
          sumB += yb[row + dx];
        }
      }
      const muA = sumA / 256;
      const muB = sumB / 256;
      let varA = 0;
      let varB = 0;
      let cov = 0;
      for (let dy = 0; dy < 16; dy++) {
        const row = (by * 16 + dy) * w + bx * 16;
        for (let dx = 0; dx < 16; dx++) {
          const da = ya[row + dx] - muA;
          const db = yb[row + dx] - muB;
          varA += da * da;
          varB += db * db;
          cov += da * db;
        }
      }
      varA /= 256;
      varB /= 256;
      cov /= 256;
      const ssim = ((2 * muA * muB + c1) * (2 * cov + c2)) / ((muA * muA + muB * muB + c1) * (varA + varB + c2));
      ssimSum += ssim;
      blockCount++;
    }
  }
  return { ssim: blockCount > 0 ? ssimSum / blockCount : 1, diffPct, diffMask, b };
}

async function captureBenchmarkPngs() {
  const chrome = findChrome();
  if (!chrome) throw new Error("Chromium/Chrome binary not found");
  const cdpPort = 9300 + Math.floor(Math.random() * 500);
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_vreg_"));
  const proc = spawn(
    chrome,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-gpu",
      "--disable-dev-shm-usage",
      "--allow-file-access-from-files",
      "--window-size=1024,1280",
      `--remote-debugging-port=${cdpPort}`,
      `--user-data-dir=${profile}`,
      pathToFileURL(INDEX_HTML).href,
    ],
    { stdio: "ignore" }
  );

  let cdp = null;
  const out = new Map();
  try {
    const wsUrl = await getWsUrl(cdpPort, 12000);
    cdp = new SimpleCDP(wsUrl);
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");
    await cdp.call("Emulation.setDeviceMetricsOverride", {
      width: 1024,
      height: 1280,
      deviceScaleFactor: 1,
      mobile: false,
    });

    for (let i = 0; i < 60; i++) {
      const ok = await cdp.eval(
        "Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))"
      );
      if (ok) break;
      await new Promise((r) => setTimeout(r, 100));
    }

    for (const [cid, dsl] of BENCHMARK_SCORES) {
      const dslJson = JSON.stringify(dsl);
      const clip = await cdp.eval(`(() => {
        const ed = document.getElementById('dsl-editor');
        const btn = document.getElementById('btn-dsl-apply');
        ed.value = ${dslJson};
        btn.click();
        const page = document.querySelector('#score-viewport .score-page') || document.querySelector('#score-viewport svg');
        if (!page) return null;
        const r = page.getBoundingClientRect();
        return { x: Math.max(0, r.x), y: Math.max(0, r.y), width: Math.min(960, r.width), height: Math.min(720, r.height), scale: 1 };
      })()`);
      if (!clip || clip.width <= 0 || clip.height <= 0) throw new Error(`Empty clip rect for ${cid}`);
      const shot = await cdp.call("Page.captureScreenshot", { format: "png", clip });
      out.set(cid, Buffer.from(shot.data, "base64"));
    }
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    await new Promise((r) => setTimeout(r, 150));
    fs.rmSync(profile, { recursive: true, force: true });
  }
  return out;
}

async function main() {
  const bless = process.argv.includes("--bless");
  fs.mkdirSync(BASELINES_DIR, { recursive: true });
  const livePngs = await captureBenchmarkPngs();

  if (bless) {
    const manifest = { count: livePngs.size, entries: {} };
    for (const [cid, pngBytes] of livePngs) {
      fs.writeFileSync(path.join(BASELINES_DIR, `${cid}.png`), pngBytes);
      const img = decodePngRgb(pngBytes);
      manifest.entries[cid] = {
        sha256: crypto.createHash("sha256").update(pngBytes).digest("hex"),
        bytes: pngBytes.length,
        width: img.width,
        height: img.height,
      };
    }
    fs.writeFileSync(MANIFEST_PATH, JSON.stringify(manifest, null, 2) + "\n", "utf8");
    console.log(`=== BLESSED ${livePngs.size} VISUAL REGRESSION PNG BASELINES -> ${BASELINES_DIR} ===`);
    return;
  }

  if (!fs.existsSync(MANIFEST_PATH)) {
    console.error(`ERROR: No blessed baselines found at ${MANIFEST_PATH}. Run with --bless first.`);
    process.exit(1);
  }

  let passed = 0;
  const failed = [];
  for (const [cid, liveBytes] of livePngs) {
    const basePath = path.join(BASELINES_DIR, `${cid}.png`);
    if (!fs.existsSync(basePath)) {
      failed.push([cid, "MISSING_BASELINE"]);
      continue;
    }
    const baseImg = decodePngRgb(fs.readFileSync(basePath));
    const liveImg = decodePngRgb(liveBytes);
    const { ssim, diffPct, diffMask, b } = computeSsimAndDiff(baseImg, liveImg);
    const ok = ssim >= SSIM_THRESHOLD && diffPct <= MAX_DIFF_PIXEL_PCT;
    if (ok) {
      passed++;
    } else {
      fs.mkdirSync(DIFFS_DIR, { recursive: true });
      const vis = new Uint8Array(b.rgb);
      for (let i = 0; i < diffMask.length; i++) {
        if (diffMask[i]) {
          vis[i * 3] = 255;
          vis[i * 3 + 1] = 0;
          vis[i * 3 + 2] = 0;
        }
      }
      fs.writeFileSync(path.join(DIFFS_DIR, `${cid}_diff.png`), encodePngRgb(b.width, b.height, vis));
      failed.push([cid, `ssim=${ssim.toFixed(5)} diff_pct=${diffPct.toFixed(3)}%`]);
    }
  }

  console.log(`=== WAVE 45 BLESSED PNG PIXEL/SSIM VISUAL REGRESSION GATE: ${passed}/${livePngs.size} passed (${failed.length} failed) ===`);
  for (const [cid, detail] of failed) console.log(`  [FAIL] ${cid}: ${detail}`);
  process.exit(failed.length === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
