// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
//
// Zero-dependency Node COOP/COEP/CORP static server replacing serve_coi.py.
// Ensures window.crossOriginIsolated === true for urtext_engine.wasm + SharedArrayBuffer.
//
// Usage:
//   node examples/urtext-studio-wasm/web/serve_coi.mjs [--host 127.0.0.1] [--port 8765]

import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));
const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".txt": "text/plain; charset=utf-8",
  ".woff2": "font/woff2",
};

function parseArgs(argv) {
  let host = "127.0.0.1";
  let port = 8765;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--host" && argv[i + 1]) host = argv[++i];
    else if (argv[i] === "--port" && argv[i + 1]) port = Number(argv[++i]);
  }
  return { host, port };
}

function setCoiHeaders(res) {
  res.setHeader("Cross-Origin-Opener-Policy", "same-origin");
  res.setHeader("Cross-Origin-Embedder-Policy", "require-corp");
  res.setHeader("Cross-Origin-Resource-Policy", "same-origin");
  res.setHeader("Cache-Control", "no-store");
}

export function createCoiServer(rootDir = WEB_DIR) {
  const safeRoot = path.resolve(rootDir);
  return http.createServer((req, res) => {
    setCoiHeaders(res);
    const reqUrl = (req.url || "/").split("?", 1)[0];
    if (reqUrl === "/healthz") {
      const body = JSON.stringify({ ok: true, service: "urtext-studio-coi-node", runtime: "node" });
      res.writeHead(200, { "Content-Type": "application/json; charset=utf-8", "Content-Length": Buffer.byteLength(body) });
      res.end(body);
      return;
    }
    if (req.method !== "GET" && req.method !== "HEAD") {
      res.writeHead(405, { "Content-Type": "text/plain; charset=utf-8" });
      res.end("Method Not Allowed");
      return;
    }
    let rel = decodeURIComponent(reqUrl);
    if (rel === "/") rel = "/index.html";
    const resolved = path.resolve(safeRoot, "." + rel);
    if (!resolved.startsWith(safeRoot + path.sep) && resolved !== safeRoot) {
      res.writeHead(403, { "Content-Type": "text/plain; charset=utf-8" });
      res.end("Forbidden");
      return;
    }
    fs.stat(resolved, (err, stat) => {
      if (err || !stat.isFile()) {
        res.writeHead(404, { "Content-Type": "text/plain; charset=utf-8" });
        res.end("Not Found");
        return;
      }
      const ext = path.extname(resolved).toLowerCase();
      res.writeHead(200, {
        "Content-Type": MIME[ext] || "application/octet-stream",
        "Content-Length": stat.size,
      });
      if (req.method === "HEAD") {
        res.end();
        return;
      }
      fs.createReadStream(resolved).pipe(res);
    });
  });
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { host, port } = parseArgs(process.argv.slice(2));
  const server = createCoiServer(WEB_DIR);
  server.listen(port, host, () => {
    const addr = server.address();
    const boundPort = typeof addr === "object" && addr ? addr.port : port;
    console.log(`Urtext Studio COOP/COEP server (Node) listening on http://${host}:${boundPort}/index.html`);
  });
}
