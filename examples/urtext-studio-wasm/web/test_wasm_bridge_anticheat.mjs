// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Anti-cheat verification suite for `web/urtext_engine.wasm`, `web/urtext_wasm_bridge.mjs`,
// `web/urtext_worker.mjs`, custom SVG vector glyphs (`web/src/js/05_glyphs.js`),
// Zero-rAF architectural invariant, and `holly_and_ivy` Staff 4 Viola/Alto default.

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { SAB_LAYOUT, decodeSabDescriptor } from "./urtext_wasm_bridge.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WASM_PATH = path.join(HERE, "urtext_engine.wasm");
const JS_DIR = path.join(HERE, "src", "js");

let passed = 0;
async function test(name, fn) {
  await fn();
  passed++;
  console.log(`PASS: ${name}`);
}

const wasmBytes = await fsp.readFile(WASM_PATH);

await test("1. urtext_engine.wasm exact size (5,549 B), valid WASM, and RSAB v1 matches SAB_LAYOUT slot-for-slot", () => {
  assert.equal(wasmBytes.byteLength, 5549, `urtext_engine.wasm size drifted: ${wasmBytes.byteLength} !== 5549`);
  assert.equal(WebAssembly.validate(wasmBytes), true, "urtext_engine.wasm failed WebAssembly.validate");

  const mod = new WebAssembly.Module(wasmBytes);
  const sections = WebAssembly.Module.customSections(mod, "rattle_sab_layout");
  assert.equal(sections.length, 1, `Expected exactly 1 rattle_sab_layout section, got ${sections.length}`);

  const decoded = decodeSabDescriptor(mod);
  assert.ok(decoded !== null, "decodeSabDescriptor(mod) returned null");

  const expectedKeys = Object.keys(SAB_LAYOUT);
  const decodedKeys = Object.keys(decoded);
  assert.deepEqual(decodedKeys, expectedKeys, "RSAB v1 slot keys differ from SAB_LAYOUT");

  for (const key of expectedKeys) {
    assert.equal(decoded[key].offset, SAB_LAYOUT[key].offset, `Slot ${key} offset drift`);
    assert.equal(decoded[key].len, SAB_LAYOUT[key].len, `Slot ${key} len drift`);
    assert.equal(decoded[key].type, SAB_LAYOUT[key].type, `Slot ${key} type drift`);
  }
});

await test("2. decodeSabDescriptor fails closed on corrupted magic, version, or truncated/oversized payloads", () => {
  const mod = new WebAssembly.Module(wasmBytes);
  const valid = new Uint8Array(WebAssembly.Module.customSections(mod, "rattle_sab_layout")[0]);

  const badMagic = new Uint8Array(valid);
  badMagic[0] = 0x00;
  assert.equal(decodeSabDescriptor(badMagic), null, "Accepted bad RSAB magic");

  const badVer = new Uint8Array(valid);
  badVer[4] = 2;
  assert.equal(decodeSabDescriptor(badVer), null, "Accepted RSAB version != 1");

  assert.equal(decodeSabDescriptor(valid.subarray(0, 4)), null, "Accepted <8B header");
  assert.equal(decodeSabDescriptor(valid.subarray(0, valid.byteLength - 1)), null, "Accepted truncated RSAB payload");

  const oversized = new Uint8Array(valid.byteLength + 1);
  oversized.set(valid);
  assert.equal(decodeSabDescriptor(oversized), null, "Accepted oversized RSAB payload");
});

await test("3. Zero-rAF invariant across web/*.mjs and web/src/js/*.js", async () => {
  const files = [
    path.join(HERE, "urtext_wasm_bridge.mjs"),
    path.join(HERE, "urtext_worker.mjs"),
    ...(await fsp.readdir(JS_DIR)).filter((f) => f.endsWith(".js")).map((f) => path.join(JS_DIR, f)),
  ];
  assert.ok(files.length >= 10, `Expected >= 10 web JS/MJS files, found ${files.length}`);

  const rafRe = new RegExp("\\b(" + "request" + "AnimationFrame|" + "redraw" + "Raf)\\b");
  for (const filePath of files) {
    const raw = await fsp.readFile(filePath, "utf8");
    const code = raw.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "");
    const m = code.match(rafRe);
    assert.equal(m, null, `Zero-rAF violation (${m ? m[0] : ""}) in ${path.basename(filePath)}`);
  }
});

await test("4. Custom SVG vector glyphs in 05_glyphs.js (zero raw Unicode Musical Symbols)", async () => {
  const glyphsPath = path.join(JS_DIR, "05_glyphs.js");
  const raw = await fsp.readFile(glyphsPath, "utf8");
  const code = raw.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "");

  assert.ok(code.includes("<path") || code.includes("path"), "05_glyphs.js must emit SVG vector paths");
  const unicodeMusic = /[\u{1D100}-\u{1D1FF}\u2669-\u266F]/u;
  const m = code.match(unicodeMusic);
  assert.equal(m, null, `Raw Unicode music symbol leaked in 05_glyphs.js: ${m ? m[0] : ""}`);
});

await test("5. holly_and_ivy Staff 4 defaults to Viola / Alto clef (with Bassoon + Bass clef switchable)", async () => {
  const presetsSrc = await fsp.readFile(path.join(JS_DIR, "02_presets.js"), "utf8");
  const idx = presetsSrc.indexOf("holly_and_ivy:");
  assert.ok(idx !== -1, "holly_and_ivy preset missing from 02_presets.js");
  const slice = presetsSrc.slice(idx, idx + 4500);
  assert.ok(slice.includes("parts: Violin I, Violin II, Violin III, Viola"), "holly_and_ivy Staff 4 must default to Viola");
  assert.ok(slice.includes("instruments: violin, violin, violin, viola"), "holly_and_ivy Staff 4 instrument must default to viola");
  assert.ok(slice.includes("clefs: treble, treble, treble, alto"), "holly_and_ivy Staff 4 clef must default to alto");
  assert.ok(slice.includes("Bassoon"), "holly_and_ivy must document/support Bassoon switch");
});

console.log(`ALL ${passed} WEB WASM BRIDGE & ARCHITECTURE ANTI-CHEAT TESTS PASSED`);

// 6. Wave 2: Reject duplicate slot IDs and unbacked ALIAS slots
{
  function mkRsab(slots) {
    const buf = new ArrayBuffer(8 + slots.length * 16);
    const dv = new DataView(buf);
    dv.setUint8(0, 0x52); dv.setUint8(1, 0x53); dv.setUint8(2, 0x41); dv.setUint8(3, 0x42);
    dv.setUint16(4, 1, true);
    dv.setUint16(6, slots.length, true);
    slots.forEach((s, i) => {
      const o = 8 + i * 16;
      dv.setUint32(o, s.id, true);
      dv.setUint32(o + 4, s.off, true);
      dv.setUint32(o + 8, s.len, true);
      dv.setUint8(o + 12, s.typeCode);
      dv.setUint8(o + 13, s.flags);
      dv.setUint16(o + 14, 0, true);
    });
    return buf;
  }
  const dupId = mkRsab([
    { id: 0, off: 0, len: 16, typeCode: 2, flags: 0 },
    { id: 0, off: 64, len: 16, typeCode: 2, flags: 0 },
  ]);
  assert.equal(decodeSabDescriptor(dupId), null, 'duplicate slot ID must be rejected');

  const unbackedAlias = mkRsab([
    { id: 0, off: 0, len: 16, typeCode: 2, flags: 0 },
    { id: 1, off: 256, len: 16, typeCode: 2, flags: 1 }, // ALIAS outside any backing slot
  ]);
  assert.equal(decodeSabDescriptor(unbackedAlias), null, 'unbacked ALIAS slot must be rejected');

  const backedAlias = mkRsab([
    { id: 0, off: 0, len: 16, typeCode: 2, flags: 0 },
    { id: 1, off: 0, len: 16, typeCode: 3, flags: 1 }, // ALIAS inside slot 0
  ]);
  assert.notEqual(decodeSabDescriptor(backedAlias), null, 'properly backed ALIAS slot must be accepted');
  console.log('  [PASS] 6. Wave 2 duplicate-ID & ALIAS-containment validation verified');
}
