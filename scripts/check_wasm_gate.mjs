#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Reusable, application-agnostic WASM toolchain gate (zero npm deps, Node 18+/22+ ESM).
// Validates WebAssembly compilation, binary byte cap, linear memory page cap
// (exported or declared), and optional RSAB v1 ("rattle_sab_layout") custom section
// header, slot alignment, non-overlap, slot count, and packed byte size invariants.
//
// Usage:
//   node scripts/check_wasm_gate.mjs --wasm path/to/mod.wasm [--wasm other.wasm ...] \
//     [--max-bytes N] [--max-pages N] [--require-rsab] \
//     [--expected-sab-bytes N] [--expected-slots N]

import assert from 'node:assert/strict';
import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';

const WASM_PAGE_BYTES = 65_536;
const RSAB_SECTION_NAME = 'rattle_sab_layout';
const RSAB_ELEM_SIZES = [1, 1, 2, 2, 4, 4, 4, 8];

// Minimal valid modules probing SIMD128 (i8x16.splat) and Relaxed-SIMD (f32x4.relaxed_madd).
const SIMD128_PROBE = new Uint8Array([
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
  0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7b,
  0x03, 0x02, 0x01, 0x00,
  0x0a, 0x08, 0x01, 0x06, 0x00, 0x41, 0x00, 0xfd, 0x0f, 0x0b,
]);

const RELAXED_SIMD_PROBE = new Uint8Array([
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
  0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7b,
  0x03, 0x02, 0x01, 0x00,
  0x0a, 0x0f, 0x01, 0x0d, 0x00,
  0x41, 0x00, 0xfd, 0x0f,
  0x41, 0x00, 0xfd, 0x0f,
  0x41, 0x00, 0xfd, 0x0f,
  0xfd, 0x85, 0x02, 0x0b,
]);

function printUsage() {
  console.log(`Usage: node scripts/check_wasm_gate.mjs --wasm <path> [--wasm <path> ...]
  --wasm <path>              Path to a .wasm artifact (repeatable)
  --max-bytes <N>            Maximum allowed binary size in bytes
  --max-pages <N>            Maximum allowed initial linear memory pages (64 KiB each)
  --require-rsab             Require exactly one "rattle_sab_layout" (RSAB v1) custom section
  --expected-sab-bytes <N>   Assert RSAB v1 packed byte size equals N (implies --require-rsab)
  --expected-slots <N>       Assert RSAB v1 slot count equals N (implies --require-rsab)
  -h, --help                 Show this help`);
}

function parsePositiveInt(flag, value) {
  if (value === undefined || value === null || value === '') {
    throw new Error(`Missing integer value for ${flag}`);
  }
  const n = Number(value);
  if (!Number.isInteger(n) || n < 0) {
    throw new Error(`Invalid non-negative integer for ${flag}: ${value}`);
  }
  return n;
}

function parseArgs(argv) {
  const opts = {
    wasms: [],
    maxBytes: null,
    maxPages: null,
    requireRsab: false,
    expectedSabBytes: null,
    expectedSlots: null,
  };

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '-h' || arg === '--help') {
      printUsage();
      process.exit(0);
    } else if (arg === '--wasm') {
      if (!argv[i + 1]) throw new Error('Missing path for --wasm');
      opts.wasms.push(path.resolve(argv[++i]));
    } else if (arg.startsWith('--wasm=')) {
      opts.wasms.push(path.resolve(arg.slice('--wasm='.length)));
    } else if (arg === '--max-bytes') {
      opts.maxBytes = parsePositiveInt('--max-bytes', argv[++i]);
    } else if (arg.startsWith('--max-bytes=')) {
      opts.maxBytes = parsePositiveInt('--max-bytes', arg.slice('--max-bytes='.length));
    } else if (arg === '--max-pages') {
      opts.maxPages = parsePositiveInt('--max-pages', argv[++i]);
    } else if (arg.startsWith('--max-pages=')) {
      opts.maxPages = parsePositiveInt('--max-pages', arg.slice('--max-pages='.length));
    } else if (arg === '--require-rsab') {
      opts.requireRsab = true;
    } else if (arg === '--expected-sab-bytes') {
      opts.expectedSabBytes = parsePositiveInt('--expected-sab-bytes', argv[++i]);
      opts.requireRsab = true;
    } else if (arg.startsWith('--expected-sab-bytes=')) {
      opts.expectedSabBytes = parsePositiveInt('--expected-sab-bytes', arg.slice('--expected-sab-bytes='.length));
      opts.requireRsab = true;
    } else if (arg === '--expected-slots') {
      opts.expectedSlots = parsePositiveInt('--expected-slots', argv[++i]);
      opts.requireRsab = true;
    } else if (arg.startsWith('--expected-slots=')) {
      opts.expectedSlots = parsePositiveInt('--expected-slots', arg.slice('--expected-slots='.length));
      opts.requireRsab = true;
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }

  if (opts.wasms.length === 0) {
    throw new Error('At least one --wasm <path> argument is required');
  }
  return opts;
}

function readUleb128(bytes, offset) {
  let result = 0;
  let shift = 0;
  let pos = offset;
  while (pos < bytes.length) {
    const byte = bytes[pos++];
    result += (byte & 0x7f) * (2 ** shift);
    if ((byte & 0x80) === 0) return { value: result, next: pos };
    shift += 7;
    if (shift > 63) throw new Error(`LEB128 overflow at offset ${offset}`);
  }
  throw new Error(`Truncated LEB128 at offset ${offset}`);
}

// Reads initial memory page count declared in WASM Memory section (id=5).
// Returns null if no memory section is present.
function readDeclaredMemoryPages(bytes) {
  if (bytes.length < 8) return null;
  let pos = 8;
  while (pos < bytes.length) {
    const sectionId = bytes[pos++];
    const lenInfo = readUleb128(bytes, pos);
    pos = lenInfo.next;
    const sectionEnd = pos + lenInfo.value;
    if (sectionEnd > bytes.length) {
      throw new Error(`Truncated WASM section ${sectionId}`);
    }
    if (sectionId === 5) {
      const countInfo = readUleb128(bytes, pos);
      let p = countInfo.next;
      if (countInfo.value === 0) return null;
      let totalPages = 0;
      for (let i = 0; i < countInfo.value; i++) {
        const flagsInfo = readUleb128(bytes, p);
        p = flagsInfo.next;
        const minInfo = readUleb128(bytes, p);
        p = minInfo.next;
        const hasMax = (flagsInfo.value & 0x01) !== 0;
        if (hasMax) {
          const maxInfo = readUleb128(bytes, p);
          p = maxInfo.next;
        }
        totalPages += minInfo.value;
      }
      return totalPages;
    }
    pos = sectionEnd;
  }
  return null;
}

// Reads exported memory pages via instantiation when module has no imports.
async function readExportedMemoryPages(mod) {
  const imports = WebAssembly.Module.imports(mod);
  if (imports.length > 0) return null;
  const inst = await WebAssembly.instantiate(mod);
  const exports = inst.exports;
  if (exports.memory instanceof WebAssembly.Memory) {
    return exports.memory.buffer.byteLength / WASM_PAGE_BYTES;
  }
  for (const val of Object.values(exports)) {
    if (val instanceof WebAssembly.Memory) {
      return val.buffer.byteLength / WASM_PAGE_BYTES;
    }
  }
  return null;
}

function validateRsab(mod, label, { expectedSabBytes, expectedSlots }) {
  const sections = WebAssembly.Module.customSections(mod, RSAB_SECTION_NAME);
  assert.equal(
    sections.length,
    1,
    `${label}: expected exactly 1 "${RSAB_SECTION_NAME}" custom section, found ${sections.length}`,
  );
  const dv = new DataView(sections[0]);
  assert.ok(dv.byteLength >= 8, `${label}: RSAB header truncated (${dv.byteLength} B)`);

  const magic = String.fromCharCode(dv.getUint8(0), dv.getUint8(1), dv.getUint8(2), dv.getUint8(3));
  assert.equal(magic, 'RSAB', `${label}: invalid RSAB magic "${magic}" (expected "RSAB")`);

  const version = dv.getUint16(4, true);
  assert.equal(version, 1, `${label}: unsupported RSAB version ${version} (expected 1)`);

  const slotCount = dv.getUint16(6, true);
  const expectedSectionLen = 8 + slotCount * 16;
  assert.equal(
    dv.byteLength,
    expectedSectionLen,
    `${label}: RSAB byteLength ${dv.byteLength} != expected ${expectedSectionLen} for ${slotCount} slots`,
  );

  if (expectedSlots !== null) {
    assert.equal(slotCount, expectedSlots, `${label}: RSAB slotCount ${slotCount} != expected ${expectedSlots}`);
  }

  const ranges = [];
  let maxEnd = 0;
  for (let i = 0; i < slotCount; i++) {
    const p = 8 + i * 16;
    const off = dv.getUint32(p + 4, true);
    const len = dv.getUint32(p + 8, true);
    const typeCode = dv.getUint8(p + 12);
    const elemSize = RSAB_ELEM_SIZES[typeCode];
    assert.ok(
      elemSize !== undefined && elemSize > 0,
      `${label}: RSAB slot ${i} has invalid element type code ${typeCode}`,
    );
    assert.ok(
      off % elemSize === 0,
      `${label}: RSAB slot ${i} offset ${off} is not aligned to ${elemSize} B`,
    );
    const end = off + len * elemSize;
    if (end > maxEnd) maxEnd = end;
    ranges.push({ index: i, off, end });
  }

  ranges.sort((a, b) => a.off - b.off || a.end - b.end);
  for (let i = 1; i < ranges.length; i++) {
    assert.ok(
      ranges[i].off >= ranges[i - 1].end,
      `${label}: RSAB slot overlap between slot ${ranges[i - 1].index} [${ranges[i - 1].off}, ${ranges[i - 1].end}) and slot ${ranges[i].index} [${ranges[i].off}, ${ranges[i].end})`,
    );
  }

  if (expectedSabBytes !== null) {
    assert.equal(
      maxEnd,
      expectedSabBytes,
      `${label}: RSAB packed size ${maxEnd} B != expected ${expectedSabBytes} B`,
    );
  }

  return { version, slotCount, packedBytes: maxEnd };
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const hasSimd128 = WebAssembly.validate(SIMD128_PROBE);
  const hasRelaxedSimd = WebAssembly.validate(RELAXED_SIMD_PROBE);

  console.log('=== WASM Gate ===');
  console.log(`Runtime: Node ${process.version} | SIMD128=${hasSimd128} | RelaxedSIMD=${hasRelaxedSimd}`);

  for (const wasmPath of opts.wasms) {
    const label = path.basename(wasmPath);
    assert.ok(fs.existsSync(wasmPath), `Missing WASM artifact: ${wasmPath}`);

    const bytes = await fsp.readFile(wasmPath);
    if (opts.maxBytes !== null) {
      assert.ok(
        bytes.length <= opts.maxBytes,
        `${label}: size ${bytes.length} B exceeds --max-bytes ${opts.maxBytes} B`,
      );
    }

    assert.ok(WebAssembly.validate(bytes), `${label}: failed WebAssembly.validate()`);
    const mod = await WebAssembly.compile(bytes);

    const declaredPages = readDeclaredMemoryPages(bytes);
    const exportedPages = await readExportedMemoryPages(mod);
    const pages = exportedPages !== null ? exportedPages : declaredPages;
    const pageSource = exportedPages !== null ? 'exported' : (declaredPages !== null ? 'declared' : 'none');

    if (opts.maxPages !== null) {
      assert.ok(pages !== null, `${label}: --max-pages specified but module has no exported or declared memory`);
      assert.ok(
        pages <= opts.maxPages,
        `${label}: linear memory ${pages} pages (${pages * 64} KB, ${pageSource}) exceeds --max-pages ${opts.maxPages} pages`,
      );
    }

    let rsabSummary = 'RSAB=skipped';
    if (opts.requireRsab) {
      const rsab = validateRsab(mod, label, opts);
      rsabSummary = `RSAB v${rsab.version} (${rsab.slotCount} slots, ${rsab.packedBytes} B)`;
    }

    const sizePart = opts.maxBytes !== null
      ? `${bytes.length.toLocaleString()} B (cap ${opts.maxBytes.toLocaleString()} B)`
      : `${bytes.length.toLocaleString()} B`;
    const memPart = pages !== null
      ? (opts.maxPages !== null
        ? `${pages} pages / ${pages * 64} KB [${pageSource}] (cap ${opts.maxPages} pages)`
        : `${pages} pages / ${pages * 64} KB [${pageSource}]`)
      : 'no memory';

    console.log(`  [PASS] ${label}: ${sizePart} | ${memPart} | ${rsabSummary}`);
  }

  console.log('=== WASM Gate: PASS ===');
}

main().catch((err) => {
  console.error(`[FAIL] ${err.message}`);
  process.exit(1);
});
