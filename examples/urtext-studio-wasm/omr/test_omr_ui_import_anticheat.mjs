#!/usr/bin/env node
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Anti-cheat & functional test suite for examples/urtext-studio-wasm/web/src/js/14_omr_import.js:
// - Static Zero-rAF, zero Math.random, zero innerHTML, zero /api/ server calls
// - Exact arena_packer.mjs getStats() key contract (transientHighWater, canaryArmed, disjoint)
// - PDF validation (/Encrypt fail-closed, invalid header, Flate-only fail-closed)
// - Honest OCR/OMR weights status (never fabricates notes/lyrics/text)
// - 256 MB weights cap enforcement

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const MOD_PATH = path.join(__dirname, '..', 'web', 'src', 'js', '14_omr_import.js');
const HTML_PATH = path.join(__dirname, '..', 'web', 'index.html');
const SRC = fs.readFileSync(MOD_PATH, 'utf8');
const HTML = fs.readFileSync(HTML_PATH, 'utf8');

function runCheck(name, fn) {
  return Promise.resolve().then(fn).then(() => {
    console.log(`  [PASS] ${name}`);
  });
}

function makeFakeDom() {
  const els = new Map();
  const makeEl = (id) => ({
    id,
    textContent: '',
    style: {},
    width: 0,
    height: 0,
    listeners: {},
    addEventListener(ev, fn) { this.listeners[ev] = fn; },
    getContext() { return null; },
    click() {},
  });
  for (const id of [
    'omr-import-panel', 'omr-file-meta', 'omr-status-badge',
    'omr-honest-note', 'omr-diagnostics', 'omr-canvas-src',
    'omr-canvas-stage0', 'omr-btn-close', 'omr-btn-weights',
    'omr-weights-input', 'omr-btn-toggle-logs', 'omr-btn-copy-logs',
  ]) {
    els.set(id, makeEl(id));
  }
  return {
    els,
    document: {
      readyState: 'complete',
      getElementById: (id) => els.get(id) || null,
      addEventListener: () => {},
      createElement: () => makeEl('dyn'),
    },
  };
}

function loadModule() {
  const dom = makeFakeDom();
  const sandbox = {
    window: {},
    document: dom.document,
    console,
    Blob,
    Uint8Array,
    Uint8ClampedArray,
    Uint32Array,
    Float32Array,
    Math,
    Number,
    String,
    Array,
    Promise,
    Error,
  };
  sandbox.window.document = dom.document;
  vm.createContext(sandbox);
  vm.runInContext(SRC, sandbox, { filename: '14_omr_import.js' });
  return { api: sandbox.window.__urtextOmrImport, els: dom.els };
}

function makeFile(name, bytes, type = 'application/octet-stream') {
  const u8 = bytes instanceof Uint8Array ? bytes : Buffer.from(bytes, 'latin1');
  return {
    name,
    type,
    size: u8.byteLength,
    async arrayBuffer() {
      return u8.buffer.slice(u8.byteOffset, u8.byteOffset + u8.byteLength);
    },
  };
}

async function main() {
  await runCheck('static_zero_raf_zero_random_zero_innerhtml_zero_api', () => {
    const code = SRC.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
    assert.ok(!/requestAnimationFrame/.test(code), 'must not call requestAnimationFrame');
    assert.ok(!/setInterval/.test(code), 'must not call setInterval');
    assert.ok(!/Math\.random/.test(code), 'must not call Math.random');
    assert.ok(!/\.innerHTML\b/.test(code), 'must not assign innerHTML (use textContent)');
    assert.ok(!/\/api\//.test(code), 'must not call any backend /api/ endpoint');
  });

  await runCheck('static_arena_packer_keys_and_honesty_contract', () => {
    assert.ok(SRC.includes('arena.transientHighWater'), 'must read arena.transientHighWater');
    assert.ok(SRC.includes('arena.canaryArmed'), 'must check arena.canaryArmed');
    assert.ok(SRC.includes('arena.disjoint'), 'must check arena.disjoint');
    assert.ok(!SRC.includes('arena.transientBytes'), 'must not use nonexistent arena.transientBytes');
    assert.ok(!SRC.includes('arena.canaryOk'), 'must not use nonexistent arena.canaryOk');
    assert.ok(SRC.includes('No trained OMR-64M / OCR weights loaded'), 'must keep honest weights badge');
    assert.ok(HTML.includes('id="omr-import-panel"'), 'web/index.html must include #omr-import-panel');
    assert.ok(HTML.includes('.png,.jpg,.jpeg,.webp,.pdf'), 'file input must accept images and PDFs');
  });

  await runCheck('pdf_invalid_header_fails_closed', async () => {
    const { api, els } = loadModule();
    await api(makeFile('fake.pdf', 'not a pdf at all'));
    assert.equal(els.get('omr-status-badge').textContent, 'PDF Rejected (Invalid)');
    assert.ok(els.get('omr-honest-note').textContent.includes('%PDF-'));
    assert.equal(els.get('omr-import-panel').style.display, 'flex');
  });

  await runCheck('pdf_encrypted_fails_closed', async () => {
    const { api, els } = loadModule();
    await api(makeFile('locked.pdf', '%PDF-1.7\n1 0 obj << /Encrypt 2 0 R >> endobj\n'));
    assert.equal(els.get('omr-status-badge').textContent, 'PDF Rejected (Encrypted)');
    assert.ok(/encrypted/i.test(els.get('omr-honest-note').textContent));
    assert.ok(els.get('omr-diagnostics').textContent.includes('Failed closed'));
  });

  await runCheck('pdf_vector_flate_only_fails_closed_honestly', async () => {
    const { api, els } = loadModule();
    const pdf = '%PDF-1.4\n1 0 obj << /Type /Pages /Count 2 >> endobj\n2 0 obj << /Type /Page /Filter /FlateDecode >> endobj\n3 0 obj << /Type /Page /Filter /FlateDecode >> endobj\n';
    await api(makeFile('vector.pdf', pdf));
    assert.equal(els.get('omr-status-badge').textContent, 'PDF Detected · Vector/Compressed Stream Unsupported');
    assert.ok(els.get('omr-honest-note').textContent.includes('No fake notation or OCR text was generated'));
    assert.ok(els.get('omr-diagnostics').textContent.includes('Pages found (/Type /Page): 2'));
    assert.ok(els.get('omr-diagnostics').textContent.includes('Has /DCTDecode: false'));
  });

  await runCheck('weights_oversize_rejected_cleanly', async () => {
    const { els } = loadModule();
    const input = els.get('omr-weights-input');
    assert.ok(typeof input.listeners.change === 'function', 'weights input change listener must be wired');
    await input.listeners.change({
      target: {
        files: [{ name: 'huge.safetensors', size: 1025 * 1024 * 1024 }],
        value: 'huge.safetensors',
      },
    });
    assert.ok(els.get('omr-honest-note').textContent.includes('1024 MB limit'));
  });

  console.log('OMR UI IMPORT ANTI-CHEAT: 6/6 passed');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
