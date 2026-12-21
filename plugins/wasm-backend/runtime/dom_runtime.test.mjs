// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone unit tests for `plugins/wasm-backend/runtime/dom_runtime.mjs`
// (zero dependency on any example app or compiled showcase binary).

import test from "node:test";
import assert from "node:assert/strict";
import {
  DOM_OP,
  DEFAULT_SAB_LAYOUT,
  HeadlessDocument,
  RattleDomRuntime,
} from "./dom_runtime.mjs";

const encoder = new TextEncoder();

function writeUtf8(memory, ptr, str) {
  const bytes = encoder.encode(str);
  new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
  return bytes.length;
}

test("DOM handle allocation, recycling, and wasm32/wasm64 BigInt pointer imports", () => {
  const doc = new HeadlessDocument();
  const mem = new WebAssembly.Memory({ initial: 1, maximum: 2, shared: true });
  const rt = new RattleDomRuntime(doc, doc.root, mem);
  const { dom } = rt.imports();

  const tagLen = writeUtf8(mem, 0x100, "section");
  // Test BigInt (wasm64) pointer coercion directly
  const h1 = dom.create_element(0x100n, tagLen);
  assert.equal(h1, 1);

  const txtLen = writeUtf8(mem, 0x120, "hello-rattle");
  dom.set_text_utf8(h1, 0x120n, txtLen);
  dom.append_child(0, h1);
  assert.equal(doc.root.children.length, 1);
  assert.equal(doc.root.children[0].tagName, "SECTION");
  assert.equal(doc.root.children[0].textContent, "hello-rattle");

  // Handle 0 cannot be released; released handle 1 is recycled
  assert.equal(rt.releaseHandle(0), false);
  assert.equal(rt.releaseHandle(h1), true);
  const h2 = dom.create_element(0x100, tagLen);
  assert.equal(h2, 1);
});

test("flush_ring applies all 4 DOM_OP opcodes and clamps out-of-bounds counts safely", () => {
  const doc = new HeadlessDocument();
  const mem = new WebAssembly.Memory({ initial: 1, maximum: 2, shared: true });
  const rt = new RattleDomRuntime(doc, doc.root, mem);
  const { dom } = rt.imports();

  const divLen = writeUtf8(mem, 0x080, "div");
  const child = dom.create_element(0x080, divLen);

  // String payloads
  const textPtr = 0x100;
  const textLen = writeUtf8(mem, textPtr, "ring-text");
  const kvPtr = 0x140;
  const kLen = writeUtf8(mem, kvPtr, "data-id");
  const vLen = writeUtf8(mem, kvPtr + kLen, "42");
  const propPtr = 0x180;
  const propLen = writeUtf8(mem, propPtr, "opacity");
  const f64Ptr = 0x200;
  new DataView(mem.buffer).setFloat64(f64Ptr, 0.75, true);

  // Pack 4 x 16-byte ring entries at 0x400
  const ringPtr = 0x400;
  const dv = new DataView(mem.buffer, ringPtr, 4 * 16);
  const writeEntry = (idx, op, handle, a2, a3) => {
    const o = idx * 16;
    dv.setUint32(o, op, true);
    dv.setUint32(o + 4, handle, true);
    dv.setUint32(o + 8, a2, true);
    dv.setUint32(o + 12, a3, true);
  };
  writeEntry(0, DOM_OP.SET_TEXT, child, textPtr, textLen);
  writeEntry(1, DOM_OP.SET_ATTR, child, kvPtr, (kLen << 16) | vLen);
  writeEntry(2, DOM_OP.SET_STYLE_F64, child, propPtr, (propLen << 16) | f64Ptr);
  writeEntry(3, DOM_OP.APPEND_CHILD, 0, child, 0);

  const applied = dom.flush_ring(ringPtr, 4);
  assert.equal(applied, 4);
  assert.equal(rt.flushedBatches, 1);
  assert.equal(doc.root.children.length, 1);
  assert.equal(doc.root.children[0].textContent, "ring-text");
  assert.equal(doc.root.children[0].attributes["data-id"], "42");
  assert.equal(doc.root.children[0].style.opacity, "0.75");

  // Out-of-bounds ring pointer returns 0 without throwing
  assert.equal(dom.flush_ring(mem.buffer.byteLength + 64, 10), 0);
});

test("awaitSignal honors custom parameterized SabRingLayout offsets", async () => {
  const doc = new HeadlessDocument();
  const mem = new WebAssembly.Memory({ initial: 1, maximum: 2, shared: true });
  const customLayout = {
    ...DEFAULT_SAB_LAYOUT,
    offGlobalVersion: 0x08,
    offDirtyL0Summary: 0x10,
    offSignalState: 0x30,
  };
  const rt = new RattleDomRuntime(doc, doc.root, mem, customLayout);

  const ctrlBase = 0x200;
  const ctrl = new Int32Array(mem.buffer, ctrlBase, 16);
  const wakeP = rt.awaitSignal(ctrlBase);

  // Simulate worker committing version=7, dirtyL0=0x55, pulsing custom signal word (0x30 >> 2 = 12)
  Atomics.store(ctrl, 0x08 >>> 2, 7);
  Atomics.store(ctrl, 0x10 >>> 2, 0x55);
  Atomics.store(ctrl, 0x30 >>> 2, 1);
  Atomics.notify(ctrl, 0x30 >>> 2, 1);

  const res = await wakeP;
  assert.deepEqual(res, { version: 7, dirtyL0: 0x55 });
  assert.equal(rt.signalWakes, 1);
  assert.equal(Atomics.load(ctrl, 0x30 >>> 2), 0); // reset to 0 after wake
});
