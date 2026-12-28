#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Zero-dependency Node.js port of render_pdf.py.
// Renders an Urtext DSL file to a vector PDF via headless Chromium CDP.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(HERE, "index.html");
const PAPER_SIZES = { letter: [8.5, 11.0], a4: [8.27, 11.69] };

const PRINT_STYLE_CSS =
  "@media print { header, aside, .topbar, .quickstrip, .toolbar, .practice-drawer, .toast { display: none !important; } " +
  "body, main, #app, .workspace, #score-viewport, #pages-container { margin: 0 !important; padding: 0 !important; background: #fff !important; overflow: visible !important; } " +
  ".score-page { box-shadow: none !important; margin: 0 auto !important; break-after: page; } }";

function stripComments(dsl) {
  return dsl.split(/\r?\n/).filter((ln) => !ln.trimStart().startsWith("#")).join("\n").trim();
}

function filterDslPart(dslText, partId) {
  if (!partId || partId.toLowerCase() === "all") return dslText;
  const target = partId.toUpperCase().replace("B", "b");
  const idxMap = { V1: 0, V2: 1, V3: 2, V4: 3 };
  const targetIdx = Object.prototype.hasOwnProperty.call(idxMap, target) ? idxMap[target] : null;
  const out = [];
  let curVoice = null;
  for (const ln of dslText.split(/\r?\n/)) {
    const m = ln.match(/^\s*(V1b|V1|V2b|V2|V3|V4)\s*:(.*)$/i);
    if (m) {
      curVoice = m[1].toUpperCase().replace("B", "b");
      if (curVoice === target) out.push(`V1:${m[2]}`);
      continue;
    }
    if (curVoice === null) {
      if (targetIdx !== null) {
        const mp = ln.match(/^(\s*parts\s*:\s*)(.+)$/i);
        if (mp) {
          const items = mp[2].split(",").map((x) => x.trim());
          if (targetIdx < items.length && items[targetIdx]) { out.push(`${mp[1]}${items[targetIdx]}`); continue; }
        }
        const mc = ln.match(/^\s*clefs\s*:\s*(.+)$/i);
        if (mc) {
          const items = mc[1].split(",").map((x) => x.trim());
          if (targetIdx < items.length && items[targetIdx]) { out.push(`clef: ${items[targetIdx]}`); continue; }
        }
        if (/^\s*voices\s*:/i.test(ln)) continue;
      }
      out.push(ln);
    } else if (curVoice === target) {
      out.push(ln);
    }
  }
  return out.join("\n");
}

export async function renderDslToPdf(dslText, { outPath = null, paper = "letter", landscape = false, part = null, pageNumbers = false } = {}) {
  const cleanDsl = stripComments(filterDslPart(dslText, part));
  if (!cleanDsl) throw new Error("Empty Urtext DSL input");
  const pKey = String(paper || "letter").toLowerCase();
  if (!PAPER_SIZES[pKey]) throw new Error(`Unsupported paper size: ${paper}`);
  const [paperW, paperH] = PAPER_SIZES[pKey];
  const chrome = findChrome();
  if (!chrome) throw new Error("Chromium/Chrome binary not found");

  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_pdf_"));
  const proc = spawn(chrome, ["--headless=new", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage", "--allow-file-access-from-files", "--remote-debugging-port=0", `--user-data-dir=${profile}`, `file://${INDEX_HTML}`], { stdio: ["ignore", "pipe", "pipe"] });
  let cdp = null;
  try {
    const port = await new Promise((resolve, reject) => {
      let buf = "";
      const timer = setTimeout(() => reject(new Error("CDP port not found")), 12000);
      proc.stderr.on("data", (c) => {
        buf += c.toString("utf8");
        const m = buf.match(/ws:\/\/127\.0\.0\.1:(\d+)\//);
        if (m) { clearTimeout(timer); resolve(Number(m[1])); }
      });
      proc.on("exit", (code) => { clearTimeout(timer); reject(new Error(`Chrome exited (${code})`)); });
    });
    cdp = new SimpleCDP(await getWsUrl(port));
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");
    for (let i = 0; i < 60; i++) {
      if (await cdp.eval("Boolean(document.getElementById('dsl-editor') && document.getElementById('btn-dsl-apply') && document.querySelector('#score-viewport svg'))")) break;
      await new Promise((r) => setTimeout(r, 100));
    }
    await cdp.eval(`(() => { if (!document.getElementById('urtext-print-css')) { const st = document.createElement('style'); st.id = 'urtext-print-css'; st.textContent = ${JSON.stringify(PRINT_STYLE_CSS)}; document.head.appendChild(st); } })()`);
    const status = await cdp.eval(`(() => { const ed = document.getElementById('dsl-editor'); ed.value = ${JSON.stringify(cleanDsl)}; document.getElementById('btn-dsl-apply').click(); const st = document.getElementById('dsl-status'); return st ? st.textContent.trim() : ''; })()`);
    if (status && status.includes("⚠")) throw new Error(`Urtext DSL parse warning: ${status}`);
    const pdfParams = {
      printBackground: true,
      preferCSSPageSize: true,
      paperWidth: landscape ? paperH : paperW,
      paperHeight: landscape ? paperW : paperH,
      landscape: Boolean(landscape),
      marginTop: 0.25,
      marginBottom: pageNumbers ? 0.35 : 0.25,
      marginLeft: 0.25,
      marginRight: 0.25,
    };
    if (pageNumbers) {
      pdfParams.displayHeaderFooter = true;
      pdfParams.headerTemplate = "<span></span>";
      pdfParams.footerTemplate = '<div style="font-size:9px;width:100%;text-align:center;color:#555;"><span class="pageNumber"></span> / <span class="totalPages"></span></div>';
    }
    const res = await cdp.call("Page.printToPDF", pdfParams, 30000);
    const pdfBytes = Buffer.from(res.data, "base64");
    if (!pdfBytes.subarray(0, 5).equals(Buffer.from("%PDF-"))) throw new Error("Invalid PDF header");
    if (outPath) fs.writeFileSync(outPath, pdfBytes);
    return pdfBytes;
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const argv = process.argv.slice(2);
  let dslFile = null, outPath = null, paper = "letter", landscape = false, part = null, pageNumbers = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--dsl-file" && argv[i + 1]) dslFile = argv[++i];
    else if (argv[i] === "--out" && argv[i + 1]) outPath = argv[++i];
    else if (argv[i] === "--paper" && argv[i + 1]) paper = argv[++i];
    else if (argv[i] === "--landscape") landscape = true;
    else if (argv[i] === "--part" && argv[i + 1]) part = argv[++i];
    else if (argv[i] === "--page-numbers") pageNumbers = true;
  }
  if (!dslFile || !outPath) {
    console.error("Usage: render_pdf.mjs --dsl-file <path> --out <path> [--paper letter|a4] [--landscape] [--part V1] [--page-numbers]");
    process.exit(1);
  }
  const dsl = fs.readFileSync(dslFile, "utf8");
  renderDslToPdf(dsl, { outPath, paper, landscape, part, pageNumbers })
    .then((b) => console.log(`Rendered vector PDF: ${outPath} (${b.length} bytes, paper=${paper})`))
    .catch((e) => { console.error(e); process.exit(1); });
}
