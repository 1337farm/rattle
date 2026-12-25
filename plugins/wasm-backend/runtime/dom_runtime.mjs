// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, zero-dependency Rattle WebAssembly DOM & SharedArrayBuffer Runtime.
// Works identically in browsers (DOM + COOP/COEP SharedArrayBuffer) and headless Node.js CI,
// and supports both `wasm32` (Number) and `wasm64` (BigInt) linear-memory pointers.

const decoder = new TextDecoder("utf-8");

/** Dense 0..=3 DOM ring opcodes matching `plugins/wasm-backend/src/dom.rt`. */
export const DOM_OP = Object.freeze({
  SET_TEXT: 0,
  SET_ATTR: 1,
  SET_STYLE_F64: 2,
  APPEND_CHILD: 3,
});

/**
 * Default SharedArrayBuffer control-block layout (byte offsets relative to `ctrlOffset`),
 * matching `SabRingLayout` in `plugins/wasm-backend/src/dom.rt`.
 * Callers can override any offset via the `layout` constructor or method argument.
 */
export const DEFAULT_SAB_LAYOUT = Object.freeze({
  offGlobalVersion: 0x04,
  offDirtyL0Summary: 0x0c,
  offRingWriteIdx: 0x10,
  offRingReadIdx: 0x14,
  offSignalState: 0x20,
  domRingEntryBytes: 16,
});

/** Lightweight headless DOM implementation for Node.js V8 end-to-end verification. */
export class HeadlessDocument {
  constructor() {
    this.root = this.createElement("main");
  }
  createElement(tag) {
    return {
      tagName: tag.toUpperCase(),
      textContent: "",
      attributes: Object.create(null),
      style: Object.create(null),
      children: [],
      setAttribute(k, v) {
        this.attributes[k] = v;
      },
      appendChild(child) {
        this.children.push(child);
        return child;
      },
      remove() {},
    };
  }
}

export class RattleDomRuntime {
  constructor(doc, rootEl, memory, layout = DEFAULT_SAB_LAYOUT) {
    this.doc = doc;
    this.memory = memory;
    this.layout = { ...DEFAULT_SAB_LAYOUT, ...layout };
    this.handles = [rootEl]; // handle 0 = mounted root container
    this.freeHandles = [];
    this.flushedBatches = 0;
    this.signalWakes = 0;
  }

  /** Allocates a DOM handle, recycling released slots to prevent unbounded growth. */
  allocHandle(el) {
    if (this.freeHandles.length > 0) {
      const idx = this.freeHandles.pop();
      this.handles[idx] = el;
      return idx;
    }
    this.handles.push(el);
    return this.handles.length - 1;
  }

  /** Releases a DOM handle (never handle 0) and optionally removes it from the DOM. */
  releaseHandle(handle, removeFromDom = false) {
    if (handle <= 0 || handle >= this.handles.length) return false;
    const el = this.handles[handle];
    if (!el) return false;
    if (removeFromDom && typeof el.remove === "function") el.remove();
    this.handles[handle] = null;
    this.freeHandles.push(handle);
    return true;
  }

  /** Reads a UTF-8 slice directly from linear memory (supports wasm32 Number & wasm64 BigInt ptrs). */
  readUtf8(ptr, len) {
    const bytePtr = Number(ptr);
    const byteLen = Number(len);
    if (
      !Number.isSafeInteger(bytePtr) ||
      !Number.isSafeInteger(byteLen) ||
      byteLen <= 0 ||
      bytePtr < 0 ||
      bytePtr + byteLen > this.memory.buffer.byteLength
    ) {
      return "";
    }
    const view = new Uint8Array(this.memory.buffer, bytePtr, byteLen);
    // TextDecoder requires a non-shared copy in browsers when backed by SharedArrayBuffer.
    const copy = new Uint8Array(byteLen);
    copy.set(view);
    return decoder.decode(copy);
  }

  /** Section 2 `dom.*` and `env.memory` import object passed to `WebAssembly.Instance`. */
  imports(extraImports = {}) {
    const entryBytes = this.layout.domRingEntryBytes || 16;
    return {
      ...extraImports,
      env: {
        ...(extraImports.env || {}),
        memory: this.memory,
      },
      dom: {
        create_element: (tagPtr, tagLen) => {
          const tag = this.readUtf8(tagPtr, tagLen);
          const el = this.doc.createElement(tag);
          return this.allocHandle(el);
        },
        set_text_utf8: (handle, ptr, len) => {
          const el = this.handles[handle];
          if (el) el.textContent = this.readUtf8(ptr, len);
        },
        set_attr_utf8: (handle, kPtr, kLen, vPtr, vLen) => {
          const el = this.handles[handle];
          if (el) el.setAttribute(this.readUtf8(kPtr, kLen), this.readUtf8(vPtr, vLen));
        },
        append_child: (parentHandle, childHandle) => {
          const parent = this.handles[parentHandle];
          const child = this.handles[childHandle];
          if (parent && child) parent.appendChild(child);
        },
        flush_ring: (ringPtr, count) => {
          // Drain packed 16-byte binary DOM ring entries: [op:u32, handle:u32, arg2:u32, arg3:u32]
          const basePtr = Number(ringPtr);
          const rawCount = Number(count);
          const requested = Number.isSafeInteger(rawCount) && rawCount > 0 ? rawCount : 0;
          const bufLen = this.memory.buffer.byteLength;
          if (requested === 0 || !Number.isSafeInteger(basePtr) || basePtr < 0 || basePtr >= bufLen) {
            this.flushedBatches++;
            return 0;
          }
          const maxEntries = Math.floor((bufLen - basePtr) / entryBytes);
          const safeCount = Math.min(requested, maxEntries);
          const dv = new DataView(this.memory.buffer, basePtr, safeCount * entryBytes);
          const memDv = new DataView(this.memory.buffer);
          let applied = 0;
          for (let i = 0; i < safeCount; i++) {
            const base = i * entryBytes;
            const op = dv.getUint32(base, true);
            const handle = dv.getUint32(base + 4, true);
            const arg2 = dv.getUint32(base + 8, true);
            const arg3 = dv.getUint32(base + 12, true);
            const el = this.handles[handle];
            if (!el) continue;

            if (op === DOM_OP.SET_TEXT) {
              el.textContent = this.readUtf8(arg2, arg3);
              applied++;
            } else if (op === DOM_OP.SET_ATTR) {
              const kLen = (arg3 >>> 16) & 0xffff;
              const vLen = arg3 & 0xffff;
              const key = this.readUtf8(arg2, kLen);
              const val = this.readUtf8(arg2 + kLen, vLen);
              el.setAttribute(key, val);
              applied++;
            } else if (op === DOM_OP.SET_STYLE_F64) {
              const propLen = (arg3 >>> 16) & 0xffff;
              const valPtr = arg3 & 0xffff;
              if (propLen > 0 && valPtr > 0 && valPtr + 8 <= bufLen) {
                const prop = this.readUtf8(arg2, propLen);
                const num = memDv.getFloat64(valPtr, true);
                if (el.style) el.style[prop] = String(num);
                applied++;
              } else {
                const pair = this.readUtf8(arg2, arg3);
                const colon = pair.indexOf(":");
                if (colon > 0 && el.style) {
                  el.style[pair.slice(0, colon).trim()] = pair.slice(colon + 1).trim();
                  applied++;
                }
              }
            } else if (op === DOM_OP.APPEND_CHILD) {
              const child = this.handles[arg2];
              if (child) {
                el.appendChild(child);
                applied++;
              }
            }
          }
          this.flushedBatches++;
          return applied;
        },
      },
    };
  }

  /**
   * Arms the Edge-Triggered Atomic SAB Signal (`Atomics.waitAsync` on `offSignalState`)
   * with zero `requestAnimationFrame` polling. Resolves when a worker commits & notifies.
   */
  async awaitSignal(ctrlOffset = 0x0000, layoutOverride = null) {
    const lay = layoutOverride ? { ...this.layout, ...layoutOverride } : this.layout;
    const sigWord = lay.offSignalState >>> 2;
    const verWord = lay.offGlobalVersion >>> 2;
    const l0Word = lay.offDirtyL0Summary >>> 2;
    const neededWords = Math.max(sigWord, verWord, l0Word) + 1;
    if (
      !Number.isSafeInteger(ctrlOffset) ||
      ctrlOffset < 0 ||
      (ctrlOffset & 3) !== 0 ||
      ctrlOffset + neededWords * 4 > this.memory.buffer.byteLength
    ) {
      throw new RangeError(`awaitSignal ctrlOffset ${ctrlOffset} invalid or out of bounds`);
    }
    const ctrl = new Int32Array(this.memory.buffer, ctrlOffset, neededWords);
    const wait = Atomics.waitAsync(ctrl, sigWord, 0);
    if (wait.async) {
      await wait.value;
    }
    Atomics.exchange(ctrl, sigWord, 0);
    this.signalWakes++;
    return {
      version: Atomics.load(ctrl, verWord),
      dirtyL0: Atomics.load(ctrl, l0Word),
    };
  }
}

/**
 * Convenience bootstrapper for any Rattle WASM + DOM module.
 * Instantiates `bytes` against a shared `WebAssembly.Memory` and returns `{ instance, runtime, memory }`.
 */
export async function instantiateRattleWasm(bytes, {
  doc = new HeadlessDocument(),
  rootEl = doc.root,
  memory = new WebAssembly.Memory({ initial: 4, maximum: 16, shared: true }),
  layout = DEFAULT_SAB_LAYOUT,
  extraImports = {},
} = {}) {
  const runtime = new RattleDomRuntime(doc, rootEl, memory, layout);
  const { instance } = await WebAssembly.instantiate(bytes, runtime.imports(extraImports));
  return { instance, runtime, memory };
}
