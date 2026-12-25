// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone unit tests for `plugins/wasm-backend/runtime/rsab_runtime.mjs`
// (100% self-contained, zero external repo dependencies in CI).

import test from "node:test";
import assert from "node:assert/strict";
import {
  SAB_SECTION_NAME,
  RSAB_VERSION,
  SAB_FLAG_ALIAS,
  SAB_FLAG_ATOMIC,
  SAB_FLAGS_KNOWN_MASK,
  ELEM_TYPES,
  decodeRsabPayload,
  readRsabFromModule,
  bindRsabViews,
} from "./rsab_runtime.mjs";

const encoder = new TextEncoder();

function encodeUleb32(n) {
  const out = [];
  let v = n >>> 0;
  do {
    let b = v & 0x7f;
    v >>>= 7;
    if (v !== 0) b |= 0x80;
    out.push(b);
  } while (v !== 0);
  return out;
}

function encodeRsab(entries, { magic = "RSAB", version = RSAB_VERSION } = {}) {
  const buf = new ArrayBuffer(8 + entries.length * 16);
  const dv = new DataView(buf);
  for (let i = 0; i < 4; i++) {
    dv.setUint8(i, magic.charCodeAt(i));
  }
  dv.setUint16(4, version, true);
  dv.setUint16(6, entries.length, true);
  entries.forEach((e, i) => {
    const p = 8 + i * 16;
    dv.setUint32(p, e.id, true);
    dv.setUint32(p + 4, e.byteOffset, true);
    dv.setUint32(p + 8, e.len, true);
    dv.setUint8(p + 12, e.elemType);
    dv.setUint8(p + 13, e.flags ?? 0);
    dv.setUint16(p + 14, e.reserved ?? 0, true);
  });
  return new Uint8Array(buf);
}

function buildWasmWithCustomSections(sections) {
  const bytes = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
  for (const { name, payload } of sections) {
    const nameBytes = Array.from(encoder.encode(name));
    const body = [...encodeUleb32(nameBytes.length), ...nameBytes, ...payload];
    bytes.push(0x00, ...encodeUleb32(body.length), ...body);
  }
  return new Uint8Array(bytes);
}

test("RSAB v1 constants and ELEM_TYPES table match canonical wire spec", () => {
  assert.equal(SAB_SECTION_NAME, "rattle_sab_layout");
  assert.equal(RSAB_VERSION, 1);
  assert.equal(SAB_FLAG_ALIAS, 0x01);
  assert.equal(SAB_FLAG_ATOMIC, 0x02);
  assert.equal(SAB_FLAGS_KNOWN_MASK, 0x03);
  assert.equal(ELEM_TYPES.length, 8);
  assert.deepEqual(
    ELEM_TYPES.map((t) => [t.tag, t.name, t.byteSize]),
    [
      [0, "u8", 1],
      [1, "i8", 1],
      [2, "u16", 2],
      [3, "i16", 2],
      [4, "u32", 4],
      [5, "i32", 4],
      [6, "f32", 4],
      [7, "f64", 8],
    ],
  );
});

test("decodeRsabPayload and bindRsabViews handle all 8 element types, ALIAS, and ATOMIC flags", () => {
  const entries = [
    { id: 1, byteOffset: 0, len: 2, elemType: 7, flags: 0 }, // f64[2] => [0, 16)
    { id: 2, byteOffset: 16, len: 2, elemType: 6, flags: 0 }, // f32[2] => [16, 24)
    { id: 3, byteOffset: 24, len: 1, elemType: 5, flags: SAB_FLAG_ATOMIC }, // i32[1] => [24, 28)
    { id: 4, byteOffset: 28, len: 1, elemType: 4, flags: 0 }, // u32[1] => [28, 32)
    { id: 5, byteOffset: 32, len: 2, elemType: 3, flags: 0 }, // i16[2] => [32, 36)
    { id: 6, byteOffset: 36, len: 2, elemType: 2, flags: 0 }, // u16[2] => [36, 40)
    { id: 7, byteOffset: 40, len: 2, elemType: 1, flags: 0 }, // i8[2]  => [40, 42)
    { id: 8, byteOffset: 42, len: 2, elemType: 0, flags: 0 }, // u8[2]  => [42, 44)
    { id: 9, byteOffset: 16, len: 2, elemType: 5, flags: SAB_FLAG_ALIAS }, // i32[2] aliasing slot 2
  ];
  const payload = encodeRsab(entries);
  const layout = decodeRsabPayload(payload, 44);
  assert.equal(layout.version, 1);
  assert.equal(layout.totalBytes, 44);
  assert.equal(layout.entries.length, 9);
  assert.equal(layout.byId.get(3).atomic, true);
  assert.equal(layout.byId.get(9).alias, true);

  const sab = new SharedArrayBuffer(44);
  const bound = bindRsabViews(sab, layout, { expectedBytes: 44 });
  assert.equal(bound.totalBytes, 44);
  assert.equal(bound.views.size, 9);

  assert.ok(bound.getSlot(1) instanceof Float64Array);
  assert.ok(bound.getSlot(2) instanceof Float32Array);
  assert.ok(bound.getSlot(3) instanceof Int32Array);
  assert.ok(bound.getSlot(4) instanceof Uint32Array);
  assert.ok(bound.getSlot(5) instanceof Int16Array);
  assert.ok(bound.getSlot(6) instanceof Uint16Array);
  assert.ok(bound.getSlot(7) instanceof Int8Array);
  assert.ok(bound.getSlot(8) instanceof Uint8Array);
  assert.ok(bound.getSlot(9) instanceof Int32Array);

  // Verify ALIAS shares backing bytes and ATOMIC works with Atomics
  bound.getSlot(2)[0] = 1.0;
  assert.equal(bound.getSlot(9)[0], 0x3f800000);
  Atomics.store(bound.getSlot(3), 0, 123);
  assert.equal(Atomics.load(bound.getSlot(3), 0), 123);

  assert.throws(() => bound.getSlot(999), /not found/);
  assert.throws(() => bindRsabViews(new ArrayBuffer(32), layout), /< layout\.totalBytes/);
  assert.throws(() => bindRsabViews(sab, layout, { expectedBytes: 48 }), /expectedBytes/);
});

test("readRsabFromModule parses valid custom section and rejects missing or duplicate sections", async () => {
  const payload = encodeRsab([
    { id: 10, byteOffset: 0, len: 4, elemType: 6, flags: 0 },
    { id: 20, byteOffset: 16, len: 1, elemType: 5, flags: SAB_FLAG_ATOMIC },
  ]);

  const validWasm = buildWasmWithCustomSections([{ name: SAB_SECTION_NAME, payload }]);
  const mod = await WebAssembly.compile(validWasm);
  const layout = readRsabFromModule(mod, 20);
  assert.equal(layout.totalBytes, 20);
  assert.equal(layout.entries.length, 2);

  const missingWasm = buildWasmWithCustomSections([{ name: "other_section", payload: [1, 2, 3] }]);
  const missingMod = await WebAssembly.compile(missingWasm);
  assert.throws(() => readRsabFromModule(missingMod), /expected exactly 1/);

  const dupWasm = buildWasmWithCustomSections([
    { name: SAB_SECTION_NAME, payload },
    { name: SAB_SECTION_NAME, payload },
  ]);
  const dupMod = await WebAssembly.compile(dupWasm);
  assert.throws(() => readRsabFromModule(dupMod), /expected exactly 1/);
});

test("decodeRsabPayload rejects all malformed RSAB v1 payloads", () => {
  // Truncated header
  assert.throws(() => decodeRsabPayload(new Uint8Array(7)), /truncated/);

  // Bad magic
  assert.throws(() => decodeRsabPayload(encodeRsab([], { magic: "NOPE" })), /magic/);

  // Bad version
  assert.throws(() => decodeRsabPayload(encodeRsab([], { version: 2 })), /version/);

  // Length mismatch
  const validOne = encodeRsab([{ id: 1, byteOffset: 0, len: 1, elemType: 4 }]);
  assert.throws(() => decodeRsabPayload(validOne.subarray(0, validOne.length - 1)), /length/);

  // Duplicate slot ID
  assert.throws(
    () =>
      decodeRsabPayload(
        encodeRsab([
          { id: 7, byteOffset: 0, len: 1, elemType: 5 },
          { id: 7, byteOffset: 4, len: 1, elemType: 5 },
        ]),
      ),
    /duplicate/,
  );

  // len === 0
  assert.throws(
    () => decodeRsabPayload(encodeRsab([{ id: 1, byteOffset: 0, len: 0, elemType: 5 }])),
    /len must be >= 1/,
  );

  // Unknown elem_type tag
  assert.throws(
    () => decodeRsabPayload(encodeRsab([{ id: 1, byteOffset: 0, len: 1, elemType: 8 }])),
    /elem_type/,
  );

  // Unknown flags (0x04)
  assert.throws(
    () =>
      decodeRsabPayload(encodeRsab([{ id: 1, byteOffset: 0, len: 1, elemType: 5, flags: 0x04 }])),
    /unknown flag/,
  );

  // Non-zero reserved
  assert.throws(
    () =>
      decodeRsabPayload(
        encodeRsab([{ id: 1, byteOffset: 0, len: 1, elemType: 5, reserved: 1 }]),
      ),
    /reserved/,
  );

  // Misalignment
  assert.throws(
    () => decodeRsabPayload(encodeRsab([{ id: 1, byteOffset: 2, len: 1, elemType: 5 }])),
    /misaligned/,
  );

  // Overlap without ALIAS
  assert.throws(
    () =>
      decodeRsabPayload(
        encodeRsab([
          { id: 1, byteOffset: 0, len: 4, elemType: 6, flags: 0 },
          { id: 2, byteOffset: 8, len: 4, elemType: 5, flags: 0 },
        ]),
      ),
    /overlaps/,
  );

  // maxBytes overflow
  assert.throws(
    () => decodeRsabPayload(encodeRsab([{ id: 1, byteOffset: 0, len: 4, elemType: 6 }]), 12),
    /maxBytes/,
  );
});

test("bindRsabViews rejects NaN/negative layout totalBytes, bad expectedBytes, and tampered entries", () => {
  const sab = new SharedArrayBuffer(64);
  const validEntry = {
    id: 1,
    byteOffset: 0,
    len: 4,
    elemSize: 4,
    TypedArray: Float32Array,
  };
  // NaN / negative totalBytes must not bypass byteLength < totalBytes
  assert.throws(() => bindRsabViews(sab, { totalBytes: NaN, entries: [validEntry] }), /RSAB layout/);
  assert.throws(() => bindRsabViews(sab, { totalBytes: -1, entries: [validEntry] }), /RSAB layout/);
  assert.throws(() => bindRsabViews(sab, { totalBytes: 16, entries: [validEntry] }, { expectedBytes: NaN }), /expectedBytes/);
  assert.throws(() => bindRsabViews(sab, { totalBytes: 16, entries: [validEntry] }, { expectedBytes: -8 }), /expectedBytes/);
  // Tampered entry out-of-bounds or misaligned
  assert.throws(
    () => bindRsabViews(sab, { totalBytes: 16, entries: [{ ...validEntry, byteOffset: 60, len: 4 }] }),
    /out of bounds or misaligned/,
  );
  assert.throws(
    () => bindRsabViews(sab, { totalBytes: 16, entries: [{ ...validEntry, byteOffset: 2, len: 4 }] }),
    /out of bounds or misaligned/,
  );
  assert.throws(
    () => bindRsabViews(sab, { totalBytes: 16, entries: [{ ...validEntry, byteOffset: -4, len: 4 }] }),
    /out of bounds or misaligned/,
  );
});
