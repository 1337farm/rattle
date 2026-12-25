// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Adversarial & NaN-poisoning anti-cheat suite for `web/src/js/06_pixel_guard.js` (`PagePixelGuard`).

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const JS_DIR = path.join(HERE, "src", "js");

async function loadPixelGuard() {
  const preamble = (await fsp
    .readFile(path.join(JS_DIR, "00_preamble.js"), "utf8"))
    .replace(/^import\s+.*?;\s*\n/, "")
    .replace(/\(\(\)\s*=>\s*\{/, "");
  const constants = await fsp.readFile(path.join(JS_DIR, "01_constants.js"), "utf8");
  const pixelGuard = await fsp.readFile(path.join(JS_DIR, "06_pixel_guard.js"), "utf8");

  const code = `
    'use strict';
    const urtextWasm = { ready: false };
    ${preamble}
    ${constants}
    ${pixelGuard}
    globalThis.__PG_EXPORTS__ = { PagePixelGuard, PG_LAYER };
  `;
  const sandbox = {
    console,
    Math,
    Number,
    String,
    Array,
    Object,
    Map,
    Set,
    RegExp,
    Uint16Array,
    Float32Array,
    Int32Array,
    isFinite,
    isNaN,
    document: { createElementNS: () => ({ setAttribute() {}, appendChild() {} }) },
  };
  sandbox.globalThis = sandbox;
  vm.runInNewContext(code, sandbox, { filename: "pixel_guard_bundle.js" });
  return sandbox.__PG_EXPORTS__;
}

const { PagePixelGuard } = await loadPixelGuard();

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log(`PASS: ${name}`);
}

test("1. textOutlineBox safely handles non-string inputs (numbers, null, undefined, objects) and non-finite coords", () => {
  for (const val of [123, 0, null, undefined, "", "♩ = 108", "Allegretto", { toString: () => "mf" }]) {
    const box = PagePixelGuard.textOutlineBox(val, 10, 20, 1.5, "start", false);
    for (const k of ["x0", "y0", "x1", "y1", "ascent", "descent", "w"]) {
      assert.ok(Number.isFinite(box[k]), `textOutlineBox(${String(val)}) produced non-finite ${k}=${box[k]}`);
    }
    assert.ok(box.x0 <= box.x1 && box.y0 <= box.y1, "textOutlineBox produced inverted box");
  }
  const badCoord = PagePixelGuard.textOutlineBox("A", NaN, Infinity, -5, "middle", true);
  assert.ok(Number.isFinite(badCoord.x0) && Number.isFinite(badCoord.y0) && badCoord.w >= 0);
});

test("2. addEllipse, addSegment, and addSlurRibbon reject NaN/Infinity/negative dimensions without poisoning outlines", () => {
  const pg = new PagePixelGuard(80, 100, 4);
  pg.addEllipse(5, 5, NaN, 2, "note");
  pg.addEllipse(5, 5, 2, Infinity, "note");
  pg.addEllipse(5, 5, -1, 2, "note");
  pg.addSegment(1, 1, 5, 1, NaN, "stem");
  pg.addSegment(1, 1, 5, 1, -0.5, "stem");
  pg.addSlurRibbon({ x: NaN, y: 5 }, { x: 2, y: 3 }, { x: 4, y: 3 }, { x: 6, y: 5 }, 1);
  pg.addSlurRibbon(null, { x: 2, y: 3 }, { x: 4, y: 3 }, { x: 6, y: 5 }, 1);
  pg.addSlurRibbon({ x: 1, y: 5 }, { x: 2, y: 3 }, { x: 4, y: 3 }, { x: 6, y: 5 }, NaN);

  assert.equal(pg.outlines.length, 0, `Invalid primitives poisoned outlines (count=${pg.outlines.length})`);
});

test("3. 200-trial randomized fuzzer: all outlines stay finite & ordered, resolveTextY always finite", () => {
  const pg = new PagePixelGuard(100, 120, 4);
  const rng = mulberry32(0xDEAD1337);
  const maybeBad = (v) => (rng() < 0.15 ? (rng() < 0.5 ? NaN : Infinity) : v);

  for (let i = 0; i < 200; i++) {
    const mode = i % 4;
    if (mode === 0) {
      pg.addRect(maybeBad(rng() * 90), maybeBad(rng() * 110), maybeBad(rng() * 90), maybeBad(rng() * 110), "note");
    } else if (mode === 1) {
      pg.addEllipse(maybeBad(rng() * 90), maybeBad(rng() * 110), maybeBad(rng() * 3), maybeBad(rng() * 3), "note");
    } else if (mode === 2) {
      pg.addSegment(maybeBad(rng() * 90), maybeBad(rng() * 110), maybeBad(rng() * 90), maybeBad(rng() * 110), maybeBad(0.15), "stem");
    } else {
      const x = rng() * 60;
      const y = 20 + rng() * 80;
      pg.addSlurRibbon(
        { x: maybeBad(x), y },
        { x: x + 4, y: y - 2 },
        { x: x + 8, y: y - 2 },
        { x: x + 12, y },
        1
      );
    }
  }

  assert.ok(pg.outlines.length > 50, "Expected valid outlines to be recorded");
  for (const b of pg.outlines) {
    assert.ok(
      Number.isFinite(b.x0) && Number.isFinite(b.y0) && Number.isFinite(b.x1) && Number.isFinite(b.y1),
      `Non-finite outline leaked: ${JSON.stringify(b)}`
    );
    assert.ok(b.x0 <= b.x1 && b.y0 <= b.y1, `Inverted outline leaked: ${JSON.stringify(b)}`);
  }

  for (let i = 0; i < 20; i++) {
    const res = pg.resolveTextY(i % 2 === 0 ? "mf" : i, 10 + i * 3, 40, 1.5, "middle", true, {
      dir: i % 2 === 0 ? -1 : 1,
      minY: 5,
      maxY: 115,
    });
    assert.ok(Number.isFinite(res.y), `resolveTextY produced non-finite y=${res.y}`);
    assert.ok(Number.isFinite(res.residualOverlaps) && res.residualOverlaps >= 0);
  }
});

console.log(`ALL ${passed} PIXEL GUARD ANTI-CHEAT TESTS PASSED`);
