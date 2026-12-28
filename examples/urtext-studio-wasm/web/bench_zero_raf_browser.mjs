// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js Chromium Zero-rAF Benchmark (replacing bench_zero_raf_browser.py).
// Serves COOP/COEP via serve_coi.mjs and measures W2 Atomics.waitAsync commit latency.

import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";
import { createCoiServer } from "./serve_coi.mjs";

const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));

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

async function main() {
  const srv = createCoiServer(WEB_DIR);
  await new Promise((r) => srv.listen(0, "127.0.0.1", r));
  const httpPort = srv.address().port;

  const chrome = findChrome();
  if (!chrome) {
    console.error("ERROR: Chrome/Chromium binary not found");
    srv.close();
    process.exit(1);
  }

  const cdpPort = await freePort();
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_bench_"));
  const url = `http://127.0.0.1:${httpPort}/index.html`;
  const proc = spawn(
    chrome,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-gpu",
      "--disable-dev-shm-usage",
      `--remote-debugging-port=${cdpPort}`,
      `--user-data-dir=${profile}`,
      url,
    ],
    { stdio: "ignore" }
  );

  let cdp = null;
  try {
    const wsUrl = await getWsUrl(cdpPort);
    cdp = new SimpleCDP(wsUrl);
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Page.enable");

    let probe = null;
    for (let i = 0; i < 30; i++) {
      probe = await cdp.eval(
        "({href: location.href, coi: window.crossOriginIsolated, body: document.body ? document.body.innerText.slice(0, 120) : ''})"
      );
      if (probe && (probe.coi || (probe.href || "").includes("chrome-error://"))) break;
      await new Promise((r) => setTimeout(r, 150));
    }

    if (
      probe &&
      (probe.href || "").includes("chrome-error://") &&
      (probe.body || "").toLowerCase().includes("organization")
    ) {
      console.log(
        "BENCH: CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY (run locally or in GitHub Actions CI for Chromium 60/120Hz benchmark)"
      );
      return;
    }

    const bench = await cdp.eval(`(async () => {
      const sab = new SharedArrayBuffer(64);
      const ctrl = new Int32Array(sab);
      const samples = [];
      const N = 200;
      for (let i = 0; i < N; i++) {
        const t0 = performance.now();
        Atomics.store(ctrl, 0, i + 1);
        if (Atomics.compareExchange(ctrl, 8, 0, 1) === 0) Atomics.notify(ctrl, 8, 1);
        const w = Atomics.waitAsync(ctrl, 8, 0);
        if (w.async) await w.value;
        Atomics.store(ctrl, 8, 0);
        samples.push(performance.now() - t0);
      }
      samples.sort((a, b) => a - b);
      const pct = (p) => +samples[Math.min(samples.length - 1, Math.floor(samples.length * p))].toFixed(4);
      return {
        schema_version: "0.0",
        env: "chromium-headless",
        workload: "W2",
        transport: "sab-signal",
        samples_n: N,
        latency_ms: { p50: pct(0.5), p95: pct(0.95), p99: pct(0.99), max: pct(1.0) },
        final_version_match: Atomics.load(ctrl, 0) === N,
      };
    })()`);
    console.log(JSON.stringify(bench, null, 2));
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    srv.close();
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
