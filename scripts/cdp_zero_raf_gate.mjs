#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Reusable, application-agnostic headless Chrome/Chromium CDP Zero-rAF gate.
// Serves --dir with COOP/COEP headers on ephemeral 127.0.0.1:0, launches headless
// Chromium via raw node:net RFC 6455 WebSocket CDP client (zero npm deps, Node 18+/22+ ESM),
// instruments requestAnimationFrame, checks Performance.getMetrics deltas and zero errors.
// Automatically falls back to file:// (--allow-file-access-from-files) on
// net::ERR_BLOCKED_BY_ADMINISTRATOR unless --no-file-fallback is passed.
//
// Usage:
//   node scripts/cdp_zero_raf_gate.mjs --dir <web_root> [--entry index.html] \
//     [--idle-ms 800] [--max-raf 0] [--max-heap-mb 64] \
//     [--max-recalc-delta 5] [--max-layout-delta 5] [--allow-file-fallback]

import { spawn } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import fsp from 'node:fs/promises';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';

const WS_GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11';

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.htm': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.gif': 'image/gif',
  '.ico': 'image/x-icon',
  '.wav': 'audio/wav',
  '.mp3': 'audio/mpeg',
  '.ogg': 'audio/ogg',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.txt': 'text/plain; charset=utf-8',
  '.map': 'application/json; charset=utf-8',
};

function printUsage() {
  console.log(`Usage: node scripts/cdp_zero_raf_gate.mjs --dir <web_root> [options]
  --dir <web_root>         Directory to serve and load (required)
  --entry <file>           Entry HTML file relative to --dir (default: index.html)
  --idle-ms <ms>           Idle measurement window in milliseconds (default: 800)
  --max-raf <N>            Maximum idle requestAnimationFrame calls (default: 0)
  --max-heap-mb <MB>       Maximum JSHeapUsedSize in MiB (default: 64)
  --max-recalc-delta <N>   Maximum RecalcStyleCount delta during idle (default: 5)
  --max-layout-delta <N>   Maximum LayoutCount delta during idle (default: 5)
  --timeout-ms <ms>        CDP command/event timeout in ms (default: 10000)
  --allow-file-fallback    Fall back to file:// on ERR_BLOCKED_BY_ADMINISTRATOR (default: true)
  --no-file-fallback       Disable file:// fallback on ERR_BLOCKED_BY_ADMINISTRATOR
  --strict-favicon         Fail on favicon.ico 404 log errors
  -h, --help               Show this help`);
}

function parseNumber(flag, value, { min = 0, integer = false } = {}) {
  const n = Number(value);
  if (!Number.isFinite(n) || n < min || (integer && !Number.isInteger(n))) {
    throw new Error(`Invalid value for ${flag}: ${value}`);
  }
  return n;
}

function parseArgs(argv) {
  const opts = {
    dir: null,
    entry: 'index.html',
    idleMs: 800,
    maxRaf: 0,
    maxHeapMb: 64,
    maxRecalcDelta: 5,
    maxLayoutDelta: 5,
    timeoutMs: Number(process.env.CDP_TIMEOUT_MS || 10_000),
    allowFileFallback: true,
    allowFavicon404: process.env.ALLOW_FAVICON_404 !== '0',
  };

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '-h' || a === '--help') {
      printUsage();
      process.exit(0);
    } else if (a === '--dir') {
      if (!argv[i + 1]) throw new Error('Missing path for --dir');
      opts.dir = path.resolve(argv[++i]);
    } else if (a.startsWith('--dir=')) {
      opts.dir = path.resolve(a.slice('--dir='.length));
    } else if (a === '--entry') {
      if (!argv[i + 1]) throw new Error('Missing file for --entry');
      opts.entry = argv[++i];
    } else if (a.startsWith('--entry=')) {
      opts.entry = a.slice('--entry='.length);
    } else if (a === '--idle-ms') {
      opts.idleMs = parseNumber('--idle-ms', argv[++i], { min: 0, integer: true });
    } else if (a.startsWith('--idle-ms=')) {
      opts.idleMs = parseNumber('--idle-ms', a.slice('--idle-ms='.length), { min: 0, integer: true });
    } else if (a === '--max-raf') {
      opts.maxRaf = parseNumber('--max-raf', argv[++i], { min: 0, integer: true });
    } else if (a.startsWith('--max-raf=')) {
      opts.maxRaf = parseNumber('--max-raf', a.slice('--max-raf='.length), { min: 0, integer: true });
    } else if (a === '--max-heap-mb') {
      opts.maxHeapMb = parseNumber('--max-heap-mb', argv[++i], { min: 0 });
    } else if (a.startsWith('--max-heap-mb=')) {
      opts.maxHeapMb = parseNumber('--max-heap-mb', a.slice('--max-heap-mb='.length), { min: 0 });
    } else if (a === '--max-recalc-delta') {
      opts.maxRecalcDelta = parseNumber('--max-recalc-delta', argv[++i], { min: 0, integer: true });
    } else if (a.startsWith('--max-recalc-delta=')) {
      opts.maxRecalcDelta = parseNumber('--max-recalc-delta', a.slice('--max-recalc-delta='.length), { min: 0, integer: true });
    } else if (a === '--max-layout-delta') {
      opts.maxLayoutDelta = parseNumber('--max-layout-delta', argv[++i], { min: 0, integer: true });
    } else if (a.startsWith('--max-layout-delta=')) {
      opts.maxLayoutDelta = parseNumber('--max-layout-delta', a.slice('--max-layout-delta='.length), { min: 0, integer: true });
    } else if (a === '--timeout-ms') {
      opts.timeoutMs = parseNumber('--timeout-ms', argv[++i], { min: 100, integer: true });
    } else if (a.startsWith('--timeout-ms=')) {
      opts.timeoutMs = parseNumber('--timeout-ms', a.slice('--timeout-ms='.length), { min: 100, integer: true });
    } else if (a === '--allow-file-fallback') {
      opts.allowFileFallback = true;
    } else if (a === '--no-file-fallback') {
      opts.allowFileFallback = false;
    } else if (a === '--strict-favicon') {
      opts.allowFavicon404 = false;
    } else {
      throw new Error(`Unknown argument: ${a}`);
    }
  }

  if (!opts.dir) {
    throw new Error('--dir <web_root> is required');
  }
  return opts;
}

function assert(cond, message) {
  if (!cond) throw new Error(`ASSERTION FAILED: ${message}`);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function findChromeBinary() {
  const candidates = [
    process.env.CHROME_BIN,
    '/usr/bin/chromium',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome-stable',
  ].filter(Boolean);
  for (const bin of candidates) {
    if (fs.existsSync(bin)) return bin;
  }
  throw new Error(`No Chromium/Chrome binary found. Checked: ${candidates.join(', ')}`);
}

function isSandboxBlockedError(text) {
  return /CHROME_HTTP_BLOCKED_BY_SANDBOX_POLICY|ERR_BLOCKED_BY_ADMINISTRATOR|ERR_ACCESS_DENIED|No usable sandbox|Operation not permitted|chrome_crashpad_handler|EACCES|EPERM/i.test(
    String(text || ''),
  );
}

class MinimalWebSocket {
  constructor(url) {
    const parsed = new URL(url);
    if (parsed.protocol !== 'ws:') throw new Error(`Only ws:// supported, got: ${url}`);
    this.host = parsed.hostname;
    this.port = Number(parsed.port || 80);
    this.path = `${parsed.pathname}${parsed.search}`;
    this.socket = null;
    this.buffer = Buffer.alloc(0);
    this.fragments = [];
    this.fragmentOpcode = 0;
    this.closed = false;
    this.onMessage = () => {};
    this.onClose = () => {};
    this.onError = () => {};
  }

  connect(timeoutMs = 10_000) {
    return new Promise((resolve, reject) => {
      let settled = false;
      const key = crypto.randomBytes(16).toString('base64');
      const expectedAccept = crypto.createHash('sha1').update(key + WS_GUID).digest('base64');
      const timer = setTimeout(() => {
        if (!settled) {
          settled = true;
          this.close();
          reject(new Error(`WebSocket handshake timed out after ${timeoutMs}ms`));
        }
      }, timeoutMs);

      const socket = net.createConnection({ host: this.host, port: this.port });
      this.socket = socket;
      let headerBuf = Buffer.alloc(0);
      let upgraded = false;

      const onHandshakeData = (chunk) => {
        headerBuf = Buffer.concat([headerBuf, chunk]);
        const marker = headerBuf.indexOf('\r\n\r\n');
        if (marker === -1) return;
        const headerText = headerBuf.subarray(0, marker).toString('utf8');
        const leftover = headerBuf.subarray(marker + 4);
        socket.off('data', onHandshakeData);

        const statusLine = headerText.split('\r\n')[0] || '';
        if (!/\s101\b/.test(statusLine)) {
          clearTimeout(timer);
          settled = true;
          this.close();
          return reject(new Error(`WebSocket upgrade failed: ${statusLine}`));
        }
        const acceptMatch = headerText.match(/sec-websocket-accept:\s*([^\r\n]+)/i);
        const actualAccept = acceptMatch ? acceptMatch[1].trim() : '';
        if (actualAccept !== expectedAccept) {
          clearTimeout(timer);
          settled = true;
          this.close();
          return reject(new Error(`Invalid Sec-WebSocket-Accept: ${actualAccept}`));
        }

        upgraded = true;
        clearTimeout(timer);
        socket.on('data', (d) => this._handleData(d));
        if (leftover.length > 0) this._handleData(leftover);
        settled = true;
        resolve();
      };

      socket.on('connect', () => {
        socket.write([
          `GET ${this.path} HTTP/1.1`,
          `Host: ${this.host}:${this.port}`,
          'Upgrade: websocket',
          'Connection: Upgrade',
          `Sec-WebSocket-Key: ${key}`,
          'Sec-WebSocket-Version: 13',
          '',
          '',
        ].join('\r\n'));
      });
      socket.on('data', onHandshakeData);
      socket.on('error', (err) => {
        clearTimeout(timer);
        if (!settled) {
          settled = true;
          reject(err);
        } else {
          this.onError(err);
        }
      });
      socket.on('close', () => {
        clearTimeout(timer);
        this.closed = true;
        if (!upgraded && !settled) {
          settled = true;
          reject(new Error('WebSocket closed before upgrade'));
        }
        this.onClose();
      });
    });
  }

  _sendFrame(opcode, payloadBuf) {
    if (this.closed || !this.socket) return;
    const payload = Buffer.isBuffer(payloadBuf) ? payloadBuf : Buffer.from(payloadBuf);
    const len = payload.length;
    let header;
    if (len < 126) {
      header = Buffer.alloc(2);
      header[1] = 0x80 | len;
    } else if (len < 65_536) {
      header = Buffer.alloc(4);
      header[1] = 0x80 | 126;
      header.writeUInt16BE(len, 2);
    } else {
      header = Buffer.alloc(10);
      header[1] = 0x80 | 127;
      header.writeBigUInt64BE(BigInt(len), 2);
    }
    header[0] = 0x80 | (opcode & 0x0f);
    const mask = crypto.randomBytes(4);
    const masked = Buffer.allocUnsafe(len);
    for (let i = 0; i < len; i++) masked[i] = payload[i] ^ mask[i & 3];
    this.socket.write(Buffer.concat([header, mask, masked]));
  }

  sendText(text) {
    this._sendFrame(0x1, Buffer.from(text, 'utf8'));
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    try {
      if (this.socket && !this.socket.destroyed) {
        this._sendFrame(0x8, Buffer.alloc(0));
        this.socket.end();
        this.socket.destroy();
      }
    } catch {}
  }

  _handleData(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    while (this.buffer.length >= 2) {
      const b0 = this.buffer[0];
      const b1 = this.buffer[1];
      const fin = (b0 & 0x80) !== 0;
      const opcode = b0 & 0x0f;
      const masked = (b1 & 0x80) !== 0;
      let payloadLen = b1 & 0x7f;
      let offset = 2;
      if (payloadLen === 126) {
        if (this.buffer.length < 4) return;
        payloadLen = this.buffer.readUInt16BE(2);
        offset = 4;
      } else if (payloadLen === 127) {
        if (this.buffer.length < 10) return;
        payloadLen = Number(this.buffer.readBigUInt64BE(2));
        offset = 10;
      }
      const maskLen = masked ? 4 : 0;
      if (this.buffer.length < offset + maskLen + payloadLen) return;
      let payload = this.buffer.subarray(offset + maskLen, offset + maskLen + payloadLen);
      if (masked) {
        const mask = this.buffer.subarray(offset, offset + 4);
        const unmasked = Buffer.allocUnsafe(payloadLen);
        for (let i = 0; i < payloadLen; i++) unmasked[i] = payload[i] ^ mask[i & 3];
        payload = unmasked;
      } else {
        payload = Buffer.from(payload);
      }
      this.buffer = this.buffer.subarray(offset + maskLen + payloadLen);

      if (opcode === 0x8) {
        this.close();
        return;
      }
      if (opcode === 0x9) {
        this._sendFrame(0xa, payload);
        continue;
      }
      if (opcode === 0xa) continue;

      if (opcode === 0x0) {
        this.fragments.push(payload);
        if (fin) {
          const full = Buffer.concat(this.fragments);
          const fullOp = this.fragmentOpcode;
          this.fragments = [];
          this.fragmentOpcode = 0;
          if (fullOp === 0x1) this.onMessage(full.toString('utf8'));
        }
      } else if (fin) {
        if (opcode === 0x1) this.onMessage(payload.toString('utf8'));
      } else {
        this.fragmentOpcode = opcode;
        this.fragments = [payload];
      }
    }
  }
}

class CdpClient {
  constructor(wsUrl, timeoutMs) {
    this.ws = new MinimalWebSocket(wsUrl);
    this.timeoutMs = timeoutMs;
    this.nextId = 1;
    this.pending = new Map();
    this.listeners = new Map();
  }

  async connect() {
    this.ws.onMessage = (raw) => {
      let msg;
      try {
        msg = JSON.parse(raw);
      } catch {
        return;
      }
      if (typeof msg.id === 'number') {
        const entry = this.pending.get(msg.id);
        if (!entry) return;
        clearTimeout(entry.timer);
        this.pending.delete(msg.id);
        if (msg.error) entry.reject(new Error(`CDP ${entry.method}: ${msg.error.message}`));
        else entry.resolve(msg.result);
      } else if (msg.method) {
        const key = msg.sessionId ? `${msg.sessionId}:${msg.method}` : msg.method;
        for (const fn of this.listeners.get(key) || []) fn(msg.params || {});
      }
    };
    this.ws.onClose = () => {
      for (const entry of this.pending.values()) {
        clearTimeout(entry.timer);
        entry.reject(new Error(`CDP closed awaiting ${entry.method}`));
      }
      this.pending.clear();
    };
    await this.ws.connect(this.timeoutMs);
  }

  on(method, fn, sessionId = null) {
    const key = sessionId ? `${sessionId}:${method}` : method;
    if (!this.listeners.has(key)) this.listeners.set(key, []);
    this.listeners.get(key).push(fn);
  }

  waitForEvent(method, sessionId = null, timeoutMs = this.timeoutMs) {
    return new Promise((resolve, reject) => {
      const key = sessionId ? `${sessionId}:${method}` : method;
      const timer = setTimeout(() => {
        this.listeners.set(key, (this.listeners.get(key) || []).filter((f) => f !== handler));
        reject(new Error(`Timed out waiting for CDP event ${method}`));
      }, timeoutMs);
      const handler = (params) => {
        clearTimeout(timer);
        this.listeners.set(key, (this.listeners.get(key) || []).filter((f) => f !== handler));
        resolve(params);
      };
      this.on(method, handler, sessionId);
    });
  }

  send(method, params = {}, sessionId = null, timeoutMs = this.timeoutMs) {
    return new Promise((resolve, reject) => {
      const id = this.nextId++;
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP timeout after ${timeoutMs}ms: ${method}`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer, method });
      const payload = { id, method, params };
      if (sessionId) payload.sessionId = sessionId;
      this.ws.sendText(JSON.stringify(payload));
    });
  }

  async eval(expression, sessionId, { awaitPromise = true } = {}) {
    const res = await this.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise }, sessionId);
    if (res.exceptionDetails) {
      const desc = res.exceptionDetails.exception?.description || res.exceptionDetails.text || 'Eval exception';
      throw new Error(`Runtime.evaluate exception: ${desc}`);
    }
    return res.result?.value;
  }

  close() {
    this.ws.close();
  }
}

function startCoopCoepServer(webRoot, entry) {
  return new Promise((resolve, reject) => {
    const rootPrefix = webRoot.endsWith(path.sep) ? webRoot : webRoot + path.sep;
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
      let relPath = decodeURIComponent(reqUrl.pathname);
      if (relPath === '/' || relPath === '') relPath = `/${entry}`;
      const target = path.resolve(webRoot, `.${relPath}`);
      if (target !== webRoot && !target.startsWith(rootPrefix)) {
        res.writeHead(403, { 'Content-Type': 'text/plain; charset=utf-8' });
        res.end('Forbidden');
        return;
      }
      fs.stat(target, (statErr, stats) => {
        if (statErr || !stats.isFile()) {
          res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
          res.end('Not found');
          return;
        }
        const ext = path.extname(target).toLowerCase();
        res.writeHead(200, {
          'Content-Type': MIME_TYPES[ext] || 'application/octet-stream',
          'Cross-Origin-Opener-Policy': 'same-origin',
          'Cross-Origin-Embedder-Policy': 'require-corp',
          'Cross-Origin-Resource-Policy': 'same-origin',
          'Cache-Control': 'no-store',
        });
        fs.createReadStream(target).pipe(res);
      });
    });

    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

function launchChrome(chromeBin, profileDir, allowFileAccess) {
  const flags = [
    '--headless=new',
    '--no-sandbox',
    '--disable-setuid-sandbox',
    '--disable-gpu',
    '--disable-dev-shm-usage',
    '--disable-software-rasterizer',
    '--disable-extensions',
    '--disable-background-networking',
    '--disable-background-timer-throttling',
    '--disable-renderer-backgrounding',
    '--disable-backgrounding-occluded-windows',
    ...(allowFileAccess ? ['--allow-file-access-from-files'] : []),
    '--mute-audio',
    '--no-first-run',
    '--no-default-browser-check',
    '--remote-debugging-port=0',
    `--user-data-dir=${profileDir}`,
    'about:blank',
  ];
  return new Promise((resolve, reject) => {
    const proc = spawn(chromeBin, flags, { stdio: ['ignore', 'pipe', 'pipe'] });
    let settled = false;
    let stderr = '';
    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        proc.kill('SIGKILL');
        const tag = isSandboxBlockedError(stderr) ? '[SANDBOX_POLICY] ' : '';
        reject(new Error(`${tag}Timed out waiting for DevTools WebSocket URL.\n${stderr.slice(0, 800)}`));
      }
    }, 10_000);
    proc.stderr.on('data', (c) => {
      if (settled) return;
      stderr += c.toString('utf8');
      const m = stderr.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (m) {
        settled = true;
        clearTimeout(timer);
        resolve({ proc, wsUrl: m[1] });
      }
    });
    proc.on('error', (err) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        reject(err);
      }
    });
    proc.on('exit', (code, sig) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        const tag = isSandboxBlockedError(stderr) ? '[SANDBOX_POLICY] ' : '';
        reject(new Error(`${tag}Chrome exited early (code=${code}, sig=${sig}).\n${stderr.slice(0, 800)}`));
      }
    });
  });
}

function metricsToMap(list = []) {
  const out = {};
  for (const m of list) out[m.name] = m.value;
  return out;
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const entryPath = path.resolve(opts.dir, opts.entry);
  assert(fs.existsSync(opts.dir) && (await fsp.stat(opts.dir)).isDirectory(), `Web root directory not found: ${opts.dir}`);
  assert(fs.existsSync(entryPath) && (await fsp.stat(entryPath)).isFile(), `Entry HTML not found: ${entryPath}`);

  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), 'rattle-cdp-'));
  let httpServer = null;
  let chromeProc = null;
  let cdp = null;
  const exceptions = [];
  const consoleErrors = [];
  const logErrors = [];

  try {
    const chromeBin = findChromeBinary();
    const { server, port } = await startCoopCoepServer(opts.dir, opts.entry);
    httpServer = server;
    const appUrl = `http://127.0.0.1:${port}/${opts.entry.replace(/^\/+/, '')}`;

    console.log('=== Headless Chromium CDP Zero-rAF Gate ===');
    console.log(`Target: ${opts.dir} (${opts.entry}) | idle=${opts.idleMs}ms | maxRaf=${opts.maxRaf}`);

    const launched = await launchChrome(chromeBin, profileDir, opts.allowFileFallback);
    chromeProc = launched.proc;

    cdp = new CdpClient(launched.wsUrl, opts.timeoutMs);
    await cdp.connect();

    const { targetId } = await cdp.send('Target.createTarget', { url: 'about:blank' });
    const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true });

    await Promise.all([
      cdp.send('Page.enable', {}, sessionId),
      cdp.send('Runtime.enable', {}, sessionId),
      cdp.send('Log.enable', {}, sessionId),
      cdp.send('Performance.enable', {}, sessionId),
    ]);

    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `(() => {
        let c = 0;
        const orig = window.requestAnimationFrame.bind(window);
        window.__cdpRafCount = () => c;
        window.__cdpRafReset = () => { c = 0; };
        window.requestAnimationFrame = (cb) => { c++; return orig(cb); };
      })();`,
    }, sessionId);

    cdp.on('Runtime.exceptionThrown', (p) => {
      exceptions.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text || 'exception');
    }, sessionId);
    cdp.on('Runtime.consoleAPICalled', (p) => {
      if (p.type === 'error') {
        consoleErrors.push((p.args || []).map((a) => a.value ?? a.description ?? '').join(' '));
      }
    }, sessionId);
    cdp.on('Log.entryAdded', (p) => {
      const e = p.entry || {};
      if (e.level === 'error') {
        if (opts.allowFavicon404 && /favicon\.ico/i.test(e.url || e.text || '')) return;
        logErrors.push(`${e.source || 'log'}: ${e.text} (${e.url || ''})`);
      }
    }, sessionId);

    let fileMode = false;
    let loadPromise = cdp.waitForEvent('Page.loadEventFired', sessionId, opts.timeoutMs);
    let navRes = await cdp.send('Page.navigate', { url: appUrl }, sessionId);
    if (navRes.errorText && /ERR_BLOCKED_BY_ADMINISTRATOR/i.test(navRes.errorText) && opts.allowFileFallback) {
      fileMode = true;
      console.log('  [INFO] net::ERR_BLOCKED_BY_ADMINISTRATOR — falling back to file:// (--allow-file-access-from-files)');
      loadPromise.catch(() => {});
      loadPromise = cdp.waitForEvent('Page.loadEventFired', sessionId, opts.timeoutMs);
      navRes = await cdp.send('Page.navigate', { url: `file://${entryPath}` }, sessionId);
    }
    if (navRes.errorText) {
      const tag = isSandboxBlockedError(navRes.errorText) ? '[SANDBOX_POLICY] ' : '';
      throw new Error(`${tag}Navigation failed: ${navRes.errorText}`);
    }
    await loadPromise;
    await sleep(250);

    if (!fileMode) {
      const iso = await cdp.eval(
        `({ coi: window.crossOriginIsolated, sab: typeof SharedArrayBuffer === 'function' })`,
        sessionId,
      );
      assert(iso.coi === true, `Expected crossOriginIsolated=true, got ${iso.coi}`);
      assert(iso.sab === true, 'SharedArrayBuffer must be available under COOP/COEP');
      console.log('  [PASS] Cross-Origin Isolation (COOP/COEP) & SharedArrayBuffer active');
    } else {
      console.log('  [INFO] Running under file:// fallback (COOP/COEP header check skipped)');
    }

    await cdp.eval('window.__cdpRafReset();', sessionId);
    const mBefore = metricsToMap((await cdp.send('Performance.getMetrics', {}, sessionId)).metrics);
    await sleep(opts.idleMs);
    const mAfter = metricsToMap((await cdp.send('Performance.getMetrics', {}, sessionId)).metrics);
    const rafCalls = await cdp.eval('window.__cdpRafCount()', sessionId);

    const dStyle = (mAfter.RecalcStyleCount || 0) - (mBefore.RecalcStyleCount || 0);
    const dLayout = (mAfter.LayoutCount || 0) - (mBefore.LayoutCount || 0);
    const nodes = mAfter.Nodes ?? 0;
    const heapMb = (mAfter.JSHeapUsedSize || 0) / (1024 * 1024);

    assert(rafCalls <= opts.maxRaf, `Idle rAF calls ${rafCalls} exceeds --max-raf ${opts.maxRaf}`);
    assert(dStyle <= opts.maxRecalcDelta, `RecalcStyleCount delta ${dStyle} exceeds --max-recalc-delta ${opts.maxRecalcDelta}`);
    assert(dLayout <= opts.maxLayoutDelta, `LayoutCount delta ${dLayout} exceeds --max-layout-delta ${opts.maxLayoutDelta}`);
    assert(heapMb <= opts.maxHeapMb, `JSHeapUsedSize ${heapMb.toFixed(2)} MB exceeds --max-heap-mb ${opts.maxHeapMb} MB`);

    console.log(
      `  [PASS] Zero-rAF idle (${opts.idleMs}ms, mode=${fileMode ? 'file' : 'http'}): ` +
      `rafCalls=${rafCalls} (<= ${opts.maxRaf}) | RecalcStyleDelta=${dStyle} (<= ${opts.maxRecalcDelta}) | ` +
      `LayoutDelta=${dLayout} (<= ${opts.maxLayoutDelta}) | Nodes=${nodes} | ` +
      `JSHeap=${heapMb.toFixed(2)} MB (<= ${opts.maxHeapMb} MB)`,
    );

    assert(exceptions.length === 0, `Uncaught exceptions (${exceptions.length}): ${exceptions.join('; ')}`);
    assert(consoleErrors.length === 0, `Console errors (${consoleErrors.length}): ${consoleErrors.join('; ')}`);
    assert(logErrors.length === 0, `Browser log errors (${logErrors.length}): ${logErrors.join('; ')}`);
    console.log('  [PASS] Zero uncaught exceptions, zero console errors, zero log errors');
    console.log('=== CDP Zero-rAF Gate: PASS ===');
  } finally {
    if (cdp) cdp.close();
    if (chromeProc && !chromeProc.killed) chromeProc.kill('SIGKILL');
    if (httpServer) httpServer.close();
    try {
      fs.rmSync(profileDir, { recursive: true, force: true });
    } catch {}
  }
}

main().catch((err) => {
  console.error(`[FAIL] ${err.message}`);
  process.exit(1);
});
