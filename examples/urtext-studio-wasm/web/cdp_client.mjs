// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js Chrome DevTools Protocol (CDP) client (RFC 6455 WebSocket).
// Replaces Python `SimpleCDP` / `websockets` across Urtext Studio verification scripts.

import crypto from "node:crypto";
import fs from "node:fs";
import net from "node:net";

export function findChrome() {
  const candidates = [
    process.env.CHROME_BIN,
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/google-chrome",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  ].filter(Boolean);
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  return null;
}

export async function getWsUrl(port, timeoutMs = 10000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const resp = await fetch(`http://127.0.0.1:${port}/json/list`);
      if (resp.ok) {
        const tabs = await resp.json();
        const page = tabs.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
        if (page) return page.webSocketDebuggerUrl;
      }
    } catch {
      // retry until Chrome starts listening
    }
    await new Promise((r) => setTimeout(r, 120));
  }
  throw new Error(`Timed out waiting for CDP WebSocket URL on port ${port}`);
}

export class SimpleCDP {
  constructor(wsUrl) {
    this.wsUrl = wsUrl;
    this.socket = null;
    this.buf = Buffer.alloc(0);
    this.nextId = 1;
    this.pending = new Map();
    this.errors = [];
    this.fragChunks = [];
  }

  async connect() {
    const u = new URL(this.wsUrl);
    const key = crypto.randomBytes(16).toString("base64");
    await new Promise((resolve, reject) => {
      const sock = net.createConnection(
        { host: u.hostname, port: Number(u.port || 80) },
        () => {
          sock.write(
            `GET ${u.pathname}${u.search} HTTP/1.1\r\n` +
              `Host: ${u.host}\r\n` +
              `Upgrade: websocket\r\n` +
              `Connection: Upgrade\r\n` +
              `Sec-WebSocket-Key: ${key}\r\n` +
              `Sec-WebSocket-Version: 13\r\n\r\n`
          );
        }
      );
      let handshaken = false;
      let hsBuf = Buffer.alloc(0);
      sock.on("data", (chunk) => {
        if (!handshaken) {
          hsBuf = Buffer.concat([hsBuf, chunk]);
          const idx = hsBuf.indexOf("\r\n\r\n");
          if (idx !== -1) {
            handshaken = true;
            this.socket = sock;
            const header = hsBuf.subarray(0, idx).toString("latin1");
            if (!header.includes("101")) {
              reject(new Error(`WebSocket upgrade failed: ${header.split("\r\n")[0]}`));
              return;
            }
            const rest = hsBuf.subarray(idx + 4);
            if (rest.length > 0) this._onData(rest);
            resolve();
          }
          return;
        }
        this._onData(chunk);
      });
      sock.on("error", (err) => {
        if (!handshaken) reject(err);
      });
      sock.on("close", () => {
        for (const [, p] of this.pending) p.reject(new Error("CDP socket closed"));
        this.pending.clear();
      });
    });
  }

  _sendFrame(opcode, payload) {
    const data = Buffer.isBuffer(payload) ? payload : Buffer.from(payload, "utf8");
    const mask = crypto.randomBytes(4);
    let header;
    if (data.length < 126) {
      header = Buffer.alloc(2);
      header[0] = 0x80 | opcode;
      header[1] = 0x80 | data.length;
    } else if (data.length < 65536) {
      header = Buffer.alloc(4);
      header[0] = 0x80 | opcode;
      header[1] = 0x80 | 126;
      header.writeUInt16BE(data.length, 2);
    } else {
      header = Buffer.alloc(10);
      header[0] = 0x80 | opcode;
      header[1] = 0x80 | 127;
      header.writeBigUInt64BE(BigInt(data.length), 2);
    }
    const masked = Buffer.alloc(data.length);
    for (let i = 0; i < data.length; i++) masked[i] = data[i] ^ mask[i & 3];
    this.socket.write(Buffer.concat([header, mask, masked]));
  }

  _onData(chunk) {
    this.buf = Buffer.concat([this.buf, chunk]);
    while (this.buf.length >= 2) {
      const b0 = this.buf[0];
      const b1 = this.buf[1];
      const fin = (b0 & 0x80) !== 0;
      const opcode = b0 & 0x0f;
      const masked = (b1 & 0x80) !== 0;
      let len = b1 & 0x7f;
      let offset = 2;
      if (len === 126) {
        if (this.buf.length < 4) return;
        len = this.buf.readUInt16BE(2);
        offset = 4;
      } else if (len === 127) {
        if (this.buf.length < 10) return;
        len = Number(this.buf.readBigUInt64BE(2));
        offset = 10;
      }
      if (masked) offset += 4;
      if (this.buf.length < offset + len) return;
      let payload = this.buf.subarray(offset, offset + len);
      if (masked) {
        const m = this.buf.subarray(offset - 4, offset);
        const out = Buffer.alloc(len);
        for (let i = 0; i < len; i++) out[i] = payload[i] ^ m[i & 3];
        payload = out;
      }
      this.buf = this.buf.subarray(offset + len);
      if (opcode === 0x09) {
        this._sendFrame(0x0a, payload);
        continue;
      }
      if (opcode === 0x08) {
        this.close();
        return;
      }
      if (opcode === 0x01 || opcode === 0x00) {
        this.fragChunks.push(payload);
        if (fin) {
          const text = Buffer.concat(this.fragChunks).toString("utf8");
          this.fragChunks = [];
          this._handleMessage(text);
        }
      }
    }
  }

  _handleMessage(text) {
    let msg;
    try {
      msg = JSON.parse(text);
    } catch {
      return;
    }
    if (msg.id && this.pending.has(msg.id)) {
      const p = this.pending.get(msg.id);
      this.pending.delete(msg.id);
      if (msg.error) p.reject(new Error(JSON.stringify(msg.error)));
      else p.resolve(msg.result);
      return;
    }
    if (msg.method === "Runtime.exceptionThrown") {
      const d = msg.params?.exceptionDetails;
      this.errors.push(d?.exception?.description || d?.text || "Runtime exception");
    } else if (msg.method === "Runtime.consoleAPICalled" && msg.params?.type === "error") {
      const txt = (msg.params.args || []).map((a) => a.value ?? a.description ?? "").join(" ");
      this.errors.push(`console.error: ${txt}`);
    }
  }

  call(method, params = {}, timeoutMs = 15000) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP timeout on ${method}`));
      }, timeoutMs);
      this.pending.set(id, {
        resolve: (v) => {
          clearTimeout(timer);
          resolve(v);
        },
        reject: (e) => {
          clearTimeout(timer);
          reject(e);
        },
      });
      this._sendFrame(0x01, JSON.stringify({ id, method, params }));
    });
  }

  async eval(expression, awaitPromise = true) {
    const res = await this.call("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise,
    });
    if (res?.exceptionDetails) {
      this.errors.push(
        res.exceptionDetails.exception?.description ||
          res.exceptionDetails.text ||
          "eval exception"
      );
      return undefined;
    }
    return res?.result?.value;
  }

  close() {
    if (this.socket) {
      try {
        this.socket.destroy();
      } catch {
        // ignore
      }
      this.socket = null;
    }
  }
}
