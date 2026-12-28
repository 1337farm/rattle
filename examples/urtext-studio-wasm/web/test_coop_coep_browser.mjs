#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Zero-dependency Node.js port of test_coop_coep_browser.py.
// Verifies serve_coi.mjs COOP/COEP/CORP headers, MIME types, exact WASM size,
// /healthz endpoint, and optional headless Chromium SharedArrayBuffer/Worker check.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SERVE_MJS = path.join(HERE, "serve_coi.mjs");

async function waitForServer(port, timeoutMs = 8000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const r = await fetch(`http://127.0.0.1:${port}/healthz`);
      if (r.ok) return true;
    } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  return false;
}

async function verifyHttpEndpoints(httpPort) {
  const endpoints = [
    ["index.html", "text/html", null],
    ["urtext_engine.wasm", "application/wasm", 5549],
    ["urtext_wasm_bridge.mjs", "javascript", null],
    ["urtext_worker.mjs", "javascript", null],
    ["urtext_io.js", "javascript", null],
    ["urtext_synth_plugin.js", "javascript", null],
    ["mic_worklet.js", "javascript", null],
    ["coi-serviceworker.js", "javascript", null],
  ];
  const checks = [];
  for (const [rel, expectedMime, expectedBytes] of endpoints) {
    const resp = await fetch(`http://127.0.0.1:${httpPort}/${rel}`);
    const body = Buffer.from(await resp.arrayBuffer());
    const coop = resp.headers.get("cross-origin-opener-policy") || "";
    const coep = resp.headers.get("cross-origin-embedder-policy") || "";
    const corp = resp.headers.get("cross-origin-resource-policy") || "";
    const ctype = (resp.headers.get("content-type") || "").toLowerCase();
    const ok =
      resp.status === 200 &&
      coop === "same-origin" &&
      coep === "require-corp" &&
      corp === "same-origin" &&
      ctype.includes(expectedMime) &&
      (expectedBytes === null || body.length === expectedBytes);
    checks.push({
      name: `http_coi_${rel}`,
      ok,
      detail: `status=${resp.status} bytes=${body.length} ctype=${ctype}`,
    });
  }
  const hzResp = await fetch(`http://127.0.0.1:${httpPort}/healthz`);
  const hz = await hzResp.json();
  checks.push({
    name: "http_get_healthz",
    ok: hzResp.status === 200 && hz.ok === true,
    detail: JSON.stringify(hz),
  });
  return checks;
}

async function main() {
  const httpPort = 18000 + Math.floor(Math.random() * 10000);
  const srv = spawn(process.execPath, [SERVE_MJS, "--host", "127.0.0.1", "--port", String(httpPort)], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  const checks = [];
  let browserBlockedByPolicy = false;
  let browserErrors = [];

  try {
    const up = await waitForServer(httpPort);
    if (!up) throw new Error("serve_coi.mjs did not come up on /healthz");

    checks.push(...(await verifyHttpEndpoints(httpPort)));

    const chrome = findChrome();
    if (chrome) {
      const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_coi_"));
      const proc = spawn(
        chrome,
        [
          "--headless=new",
          "--no-sandbox",
          "--disable-gpu",
          "--disable-dev-shm-usage",
          "--remote-debugging-port=0",
          `--user-data-dir=${profile}`,
          `http://127.0.0.1:${httpPort}/index.html`,
        ],
        { stdio: ["ignore", "pipe", "pipe"] }
      );
      let cdp = null;
      try {
        const cdpPort = await new Promise((resolve, reject) => {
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

        const wsUrl = await getWsUrl(cdpPort);
        cdp = new SimpleCDP(wsUrl);
        await cdp.connect();
        await cdp.call("Runtime.enable");
        await cdp.call("Page.enable");

        let probe = null;
        for (let i = 0; i < 25; i++) {
          probe = await cdp.eval(
            "({href: location.href, ready: Boolean(window.crossOriginIsolated && window.UrtextWasm && window.UrtextWasm.ready && document.querySelector('#score-viewport svg')), body: document.body ? document.body.innerText.slice(0, 120) : ''})"
          );
          if (probe && (probe.ready || probe.href.includes("chrome-error://"))) break;
          await new Promise((r) => setTimeout(r, 150));
        }

        const expectedWasmBytes = fs.statSync(path.join(WEB_DIR, "urtext_engine.wasm")).size;
        const allowPolicySkip = process.argv.includes("--allow-policy-skip");
        if (probe && probe.href.includes("chrome-error://") && probe.body.toLowerCase().includes("organization")) {
          browserBlockedByPolicy = true;
          if (!allowPolicySkip) {
            checks.push({ name: "browser_policy_block", ok: false, detail: "chrome-error:// blocked by organization policy (pass --allow-policy-skip for managed VMs)" });
          }
        } else if (probe && probe.ready) {
          const res = await cdp.eval(`(async () => {
            const w = window.UrtextWasm;
            const out = [];
            const add = (name, ok, detail = '') => out.push({ name, ok: Boolean(ok), detail: String(detail) });
            add('cross_origin_isolated', window.crossOriginIsolated === true, 'coi=' + window.crossOriginIsolated);
            add('sab_available', typeof SharedArrayBuffer === 'function' && w && w.memory && (w.memory.buffer instanceof SharedArrayBuffer), 'shared=' + (w && w.shared));
            add('wasm_ready_size_match', Boolean(w && w.ready && w.wasmBytes === ${expectedWasmBytes}), 'ready=' + (w && w.ready) + ' bytes=' + (w && w.wasmBytes) + ' expected=${expectedWasmBytes}');
            add('wasm_worker_active', Boolean(w && w.workerActive), 'workerActive=' + (w && w.workerActive));
            return out;
          })()`);
          if (Array.isArray(res)) {
            checks.push(...res);
          } else {
            checks.push({ name: "probe_eval_result", ok: false, detail: "expected array from CDP eval" });
          }
        } else {
          checks.push({
            name: "page_ready",
            ok: false,
            detail: probe ? `href=${probe.href} ready=${probe.ready}` : "probe=null (timeout)",
          });
        }
        browserErrors = [...cdp.errors];
      } finally {
        if (cdp) cdp.close();
        proc.kill("SIGTERM");
        try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
      }
    }
  } finally {
    srv.kill("SIGTERM");
  }

  const passed = checks.filter((c) => c.ok).length;
  const failed = checks.filter((c) => !c.ok);
  console.log(`=== WAVE 39-40 STANDALONE COOP/COEP & WORKER GATE: ${passed}/${checks.length} passed (${failed.length} failed) ===`);
  for (const c of checks) {
    console.log(`  [${c.ok ? "PASS" : "FAIL"}] ${c.name}: ${c.detail}`);
  }
  if (browserBlockedByPolicy) {
    console.log("  [INFO] CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY (managed Chrome URLBlocklist blocks localhost HTTP in this VM)");
  }
  if (checks.length === 0 && !browserBlockedByPolicy) {
    console.log("  [FAIL] no_checks_executed");
    process.exit(1);
  }
  if (browserErrors.length > 0) {
    console.log(`  BROWSER ERRORS: ${browserErrors.length} -> ${browserErrors.slice(0, 3)}`);
    process.exit(1);
  }
  process.exit(failed.length === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
