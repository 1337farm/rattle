// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, zero-dependency Rattle RSAB v1 SharedArrayBuffer layout runtime.
// Matches `verifier-rust/src/wasm_opt/sab_layout.rs` wire format:
//   - Header (8 bytes, little-endian): magic "RSAB", version: u16 = 1, entry_count: u16
//   - Entries (16 bytes each, little-endian):
//       (id: u32, byte_offset: u32, len: u32, elem_type: u8, flags: u8, reserved: u16)
//   - Embedded as WASM custom section "rattle_sab_layout".
// Works identically in browsers (COOP/COEP SharedArrayBuffer & ArrayBuffer) and Node.js 18+/22+.

export const SAB_SECTION_NAME = "rattle_sab_layout";
export const RSAB_VERSION = 1;
export const SAB_FLAG_ALIAS = 0x01;
export const SAB_FLAG_ATOMIC = 0x02;
export const SAB_FLAGS_KNOWN_MASK = SAB_FLAG_ALIAS | SAB_FLAG_ATOMIC;

const RSAB_HEADER_BYTES = 8;
const RSAB_ENTRY_BYTES = 16;
const MAX_U32 = 0xffffffff;

/** Dense 0..7 element type table matching `SabElemType` in `sab_layout.rs`. */
export const ELEM_TYPES = Object.freeze([
  Object.freeze({ tag: 0, name: "u8", byteSize: 1, TypedArray: Uint8Array }),
  Object.freeze({ tag: 1, name: "i8", byteSize: 1, TypedArray: Int8Array }),
  Object.freeze({ tag: 2, name: "u16", byteSize: 2, TypedArray: Uint16Array }),
  Object.freeze({ tag: 3, name: "i16", byteSize: 2, TypedArray: Int16Array }),
  Object.freeze({ tag: 4, name: "u32", byteSize: 4, TypedArray: Uint32Array }),
  Object.freeze({ tag: 5, name: "i32", byteSize: 4, TypedArray: Int32Array }),
  Object.freeze({ tag: 6, name: "f32", byteSize: 4, TypedArray: Float32Array }),
  Object.freeze({ tag: 7, name: "f64", byteSize: 8, TypedArray: Float64Array }),
]);

function toDataView(bytes) {
  if (bytes instanceof DataView) {
    return bytes;
  }
  if (ArrayBuffer.isView(bytes)) {
    return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }
  if (
    bytes instanceof ArrayBuffer ||
    (typeof SharedArrayBuffer !== "undefined" && bytes instanceof SharedArrayBuffer)
  ) {
    return new DataView(bytes);
  }
  throw new TypeError("RSAB payload must be an ArrayBuffer, SharedArrayBuffer, or ArrayBufferView");
}

/**
 * Decode and validate an RSAB v1 binary payload.
 * Enforces magic "RSAB", version 1, exact byte length, unique slot IDs, `len >= 1`,
 * known `elem_type` (0..7), known `flags` (0x03 mask), `reserved === 0`, natural
 * alignment, optional `maxBytes` upper bound, and non-overlap for non-ALIAS slots.
 *
 * @param {ArrayBuffer | SharedArrayBuffer | ArrayBufferView} bytes
 * @param {number | null} [maxBytes=null]
 * @returns {{ version: number, totalBytes: number, entries: Array<object>, byId: Map<number, object> }}
 */
export function decodeRsabPayload(bytes, maxBytes = null) {
  const dv = toDataView(bytes);
  if (maxBytes !== null && maxBytes !== undefined) {
    if (!Number.isInteger(maxBytes) || maxBytes < 0 || maxBytes > MAX_U32) {
      throw new RangeError(`RSAB maxBytes must be a u32 integer, got ${maxBytes}`);
    }
  }

  if (dv.byteLength < RSAB_HEADER_BYTES) {
    throw new Error(`RSAB payload truncated (< ${RSAB_HEADER_BYTES} B header)`);
  }

  // "RSAB" = 0x52, 0x53, 0x41, 0x42
  if (
    dv.getUint8(0) !== 0x52 ||
    dv.getUint8(1) !== 0x53 ||
    dv.getUint8(2) !== 0x41 ||
    dv.getUint8(3) !== 0x42
  ) {
    throw new Error("invalid RSAB magic");
  }

  const version = dv.getUint16(4, true);
  if (version !== RSAB_VERSION) {
    throw new Error(`unsupported RSAB version ${version}`);
  }

  const count = dv.getUint16(6, true);
  const expected = RSAB_HEADER_BYTES + count * RSAB_ENTRY_BYTES;
  if (dv.byteLength !== expected) {
    throw new Error(
      `RSAB payload length ${dv.byteLength} != expected ${expected} for ${count} entries`,
    );
  }

  const seenIds = new Set();
  const ranges = [];
  const entries = [];
  const byId = new Map();
  let totalBytes = 0;

  for (let i = 0; i < count; i++) {
    const p = RSAB_HEADER_BYTES + i * RSAB_ENTRY_BYTES;
    const id = dv.getUint32(p, true);
    const byteOffset = dv.getUint32(p + 4, true);
    const len = dv.getUint32(p + 8, true);
    const elemTypeTag = dv.getUint8(p + 12);
    const flags = dv.getUint8(p + 13);
    const reserved = dv.getUint16(p + 14, true);

    if (seenIds.has(id)) {
      throw new Error(`duplicate RSAB slot id ${id}`);
    }
    seenIds.add(id);

    if (len === 0) {
      throw new Error(`RSAB slot ${id} len must be >= 1`);
    }

    const elemSpec = ELEM_TYPES[elemTypeTag];
    if (!elemSpec) {
      throw new Error(`unknown RSAB elem_type tag ${elemTypeTag}`);
    }

    const unknownFlags = flags & ~SAB_FLAGS_KNOWN_MASK;
    if (unknownFlags !== 0) {
      throw new Error(
        `RSAB slot ${id} has unknown flag bits 0x${unknownFlags.toString(16).padStart(2, "0")}`,
      );
    }

    if (reserved !== 0) {
      throw new Error(`RSAB slot ${id} has non-zero reserved field ${reserved}`);
    }

    const align = elemSpec.byteSize;
    if (byteOffset % align !== 0) {
      throw new Error(`RSAB slot ${id} offset ${byteOffset} misaligned for ${align}-byte elem`);
    }

    const byteLength = len * align;
    if (byteLength > MAX_U32) {
      throw new Error(`RSAB slot ${id} size overflow`);
    }
    const end = byteOffset + byteLength;
    if (end > MAX_U32) {
      throw new Error(`RSAB slot ${id} end overflow`);
    }

    if (maxBytes !== null && maxBytes !== undefined && end > maxBytes) {
      throw new Error(`RSAB slot ${id} end ${end} exceeds maxBytes ${maxBytes}`);
    }

    if (end > totalBytes) {
      totalBytes = end;
    }

    const isAlias = (flags & SAB_FLAG_ALIAS) !== 0;
    const isAtomic = (flags & SAB_FLAG_ATOMIC) !== 0;
    if (!isAlias) {
      ranges.push([byteOffset, end, id]);
    }

    const entry = Object.freeze({
      id,
      byteOffset,
      len,
      elemType: elemSpec.name,
      elemTypeTag,
      elemSize: align,
      TypedArray: elemSpec.TypedArray,
      byteLength,
      flags,
      reserved,
      alias: isAlias,
      atomic: isAtomic,
    });
    entries.push(entry);
    byId.set(id, entry);
  }

  ranges.sort((a, b) => a[0] - b[0]);
  for (let i = 1; i < ranges.length; i++) {
    if (ranges[i][0] < ranges[i - 1][1]) {
      throw new Error(`RSAB slot ${ranges[i][2]} overlaps slot ${ranges[i - 1][2]}`);
    }
  }

  return { version, totalBytes, entries, byId };
}

/**
 * Extract and validate the single `"rattle_sab_layout"` custom section from a compiled `WebAssembly.Module`.
 *
 * @param {WebAssembly.Module} wasmModule
 * @param {number | null} [maxBytes=null]
 * @returns {{ version: number, totalBytes: number, entries: Array<object>, byId: Map<number, object> }}
 */
export function readRsabFromModule(wasmModule, maxBytes = null) {
  const sections = WebAssembly.Module.customSections(wasmModule, SAB_SECTION_NAME);
  if (sections.length !== 1) {
    throw new Error(
      `expected exactly 1 "${SAB_SECTION_NAME}" custom section, found ${sections.length}`,
    );
  }
  return decodeRsabPayload(sections[0], maxBytes);
}

/**
 * Bind TypedArray views over `buffer` (`ArrayBuffer` or `SharedArrayBuffer`) using a decoded RSAB layout.
 *
 * @param {ArrayBuffer | SharedArrayBuffer} buffer
 * @param {{ version: number, totalBytes: number, entries: Array<object>, byId: Map<number, object> }} layout
 * @param {{ expectedBytes?: number }} [options={}]
 * @returns {{ buffer: ArrayBuffer | SharedArrayBuffer, layout: object, totalBytes: number, views: Map<number, ArrayBufferView>, getSlot: (id: number) => ArrayBufferView }}
 */
export function bindRsabViews(buffer, layout, { expectedBytes } = {}) {
  if (!buffer || typeof buffer.byteLength !== "number") {
    throw new TypeError("RSAB buffer must be an ArrayBuffer or SharedArrayBuffer");
  }
  if (
    !layout ||
    !Array.isArray(layout.entries) ||
    !Number.isSafeInteger(layout.totalBytes) ||
    layout.totalBytes < 0
  ) {
    throw new TypeError("RSAB layout must be a descriptor returned by decodeRsabPayload");
  }
  if (expectedBytes !== undefined && expectedBytes !== null) {
    if (!Number.isSafeInteger(expectedBytes) || expectedBytes < 0) {
      throw new RangeError(`RSAB expectedBytes must be a non-negative safe integer, got ${expectedBytes}`);
    }
    if (buffer.byteLength !== expectedBytes) {
      throw new Error(
        `RSAB buffer byteLength ${buffer.byteLength} != expectedBytes ${expectedBytes}`,
      );
    }
  }
  if (buffer.byteLength < layout.totalBytes) {
    throw new Error(
      `RSAB buffer byteLength ${buffer.byteLength} < layout.totalBytes ${layout.totalBytes}`,
    );
  }

  const views = new Map();
  for (const entry of layout.entries) {
    const align = entry && Number.isSafeInteger(entry.elemSize) && entry.elemSize > 0
      ? entry.elemSize
      : 0;
    if (
      align === 0 ||
      !Number.isSafeInteger(entry.byteOffset) ||
      entry.byteOffset < 0 ||
      entry.byteOffset % align !== 0 ||
      !Number.isSafeInteger(entry.len) ||
      entry.len < 1 ||
      entry.byteOffset + entry.len * align > buffer.byteLength
    ) {
      throw new RangeError(`RSAB slot ${entry?.id} out of bounds or misaligned for buffer`);
    }
    const view = new entry.TypedArray(buffer, entry.byteOffset, entry.len);
    views.set(entry.id, view);
  }

  return {
    buffer,
    layout,
    totalBytes: layout.totalBytes,
    views,
    getSlot(id) {
      const view = views.get(id);
      if (!view) {
        throw new Error(`RSAB slot id ${id} not found`);
      }
      return view;
    },
  };
}
