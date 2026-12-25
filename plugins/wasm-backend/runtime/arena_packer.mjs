// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.
// https://github.com/1337farm/licensing

//
// Standalone, zero-dependency Layer B Dynamic Collision-Free WASM Linear Memory
// Arena Packer (mirrors `examples/urtext-studio-wasm/src/wasm_arena_packer_core.rt`):
//
//   [arenaBase .. persistentCursor)    -> Persistent Zone (model weights, static tables)
//   [canaryBase .. canaryBase + 64)    -> 64-byte `0xDEADBEEF` sentinel redzone
//   [transientBase .. transientCursor) -> Per-call Transient Scratch Frame (reset in `finally`)
//
// Invariants enforced:
//   1. Zero hardcoded offset gaps (`transientBase = align16(align16(persistentCursor) + 64)`).
//   2. Single upfront `memory.grow()` outside all loops (BuildOp `mem_grow_loop = 0`).
//   3. All TypedArray/DataView handles materialized strictly AFTER `commitCapacity()`.
//   4. Fail-closed 64-byte canary verification on every frame completion & persistent check.

export const ARENA_SIMD_ALIGN = 16;
export const ARENA_CANARY_WORDS = 16;
export const ARENA_CANARY_BYTES = ARENA_CANARY_WORDS * 4; // 64 bytes
export const ARENA_CANARY_SENTINEL = 0xdeadbeef >>> 0;
export const ARENA_GROW_TAIL_PAD = 4096;

export function alignUp(offset, align = ARENA_SIMD_ALIGN) {
  if (!Number.isSafeInteger(offset) || offset < 0) {
    throw new RangeError(`Arena offset must be a non-negative safe integer, got ${offset}`);
  }
  const a = align < ARENA_SIMD_ALIGN ? ARENA_SIMD_ALIGN : align;
  if (!Number.isSafeInteger(a) || (a & (a - 1)) !== 0) {
    throw new RangeError(`Arena alignment must be a power of two, got ${a}`);
  }
  const rem = offset % a;
  return rem === 0 ? offset : offset + (a - rem);
}

export function align16(offset) {
  return alignUp(offset, ARENA_SIMD_ALIGN);
}

/**
 * Create a dynamic two-zone collision-free linear-memory arena packer over `memory`
 * starting at `align16(rawArenaBase)` (typically `exports.__heap_base.value`).
 *
 * @param {WebAssembly.Memory} memory
 * @param {number} rawArenaBase
 */
export function createLinearArenaPacker(memory, rawArenaBase) {
  if (!Number.isSafeInteger(rawArenaBase) || rawArenaBase < 0) {
    throw new RangeError(`Arena base must be a non-negative safe integer, got ${rawArenaBase}`);
  }
  const arenaBase = align16(rawArenaBase);
  let persistentCursor = arenaBase;
  let canaryBase = arenaBase;
  let transientBase = align16(canaryBase + ARENA_CANARY_BYTES);
  let transientCursor = transientBase;
  let transientHighWater = transientBase;
  let frameActive = false;
  let canaryArmed = false;
  let persistentAllocs = 0;
  let transientFrames = 0;

  // Single upfront growth check (never inside a loop -> BuildOp mem_grow_loop=0).
  function ensureCapacity(totalNeeded) {
    if (totalNeeded > memory.buffer.byteLength) {
      const pages = Math.ceil((totalNeeded - memory.buffer.byteLength) / 65536);
      memory.grow(pages);
    }
  }

  function stampCanary() {
    ensureCapacity(align16(transientBase) + ARENA_GROW_TAIL_PAD);
    const view = new Uint32Array(memory.buffer, canaryBase, ARENA_CANARY_WORDS);
    view.fill(ARENA_CANARY_SENTINEL);
    canaryArmed = true;
  }

  function verifyCanary() {
    if (!canaryArmed) return true;
    if (canaryBase + ARENA_CANARY_BYTES > memory.buffer.byteLength) {
      throw new Error(
        `WASM arena canary range [${canaryBase}, ${canaryBase + ARENA_CANARY_BYTES}) out of bounds`,
      );
    }
    const view = new Uint32Array(memory.buffer, canaryBase, ARENA_CANARY_WORDS);
    for (let i = 0; i < ARENA_CANARY_WORDS; i += 1) {
      if (view[i] !== ARENA_CANARY_SENTINEL) {
        throw new Error(
          `WASM linear-memory arena canary corrupted at word ${i} ` +
          `(offset=${canaryBase + i * 4}, got=0x${(view[i] >>> 0).toString(16)}, expected=0xdeadbeef)`,
        );
      }
    }
    return true;
  }

  return {
    allocPersistent(bytes, align = ARENA_SIMD_ALIGN) {
      if (frameActive) {
        throw new Error("Cannot allocate persistent memory while a transient frame is active");
      }
      if (!Number.isSafeInteger(bytes) || bytes < 0) {
        throw new RangeError(`Persistent allocation size must be a non-negative safe integer, got ${bytes}`);
      }
      const len = bytes;
      const ptr = alignUp(persistentCursor, align);
      const nextP = ptr + len;
      if (!Number.isSafeInteger(nextP)) {
        throw new RangeError(`Persistent allocation overflow at ptr=${ptr}, bytes=${len}`);
      }
      const nextCanary = align16(nextP);
      const nextTransient = align16(nextCanary + ARENA_CANARY_BYTES);
      if (!Number.isSafeInteger(nextTransient)) {
        throw new RangeError(`Persistent arena canary/transient overflow at bytes=${len}`);
      }
      persistentCursor = nextP;
      canaryBase = nextCanary;
      transientBase = nextTransient;
      transientCursor = nextTransient;
      if (transientHighWater < nextTransient) {
        transientHighWater = nextTransient;
      }
      canaryArmed = false;
      persistentAllocs += 1;
      return ptr;
    },

    commitPersistent() {
      if (frameActive) {
        throw new Error("Cannot commit persistent zone while a transient frame is active");
      }
      stampCanary();
      return memory.buffer;
    },

    resetPersistent() {
      if (frameActive) {
        throw new Error("Cannot reset persistent zone while a transient frame is active");
      }
      persistentCursor = arenaBase;
      canaryBase = arenaBase;
      transientBase = align16(canaryBase + ARENA_CANARY_BYTES);
      transientCursor = transientBase;
      persistentAllocs = 0;
      canaryArmed = false;
      if (memory.buffer.byteLength >= transientBase) {
        stampCanary();
      }
    },

    beginFrame() {
      if (frameActive) {
        throw new Error("Reentrant transient frame detected; close prior frame before beginFrame()");
      }
      frameActive = true;
      transientCursor = transientBase;
      let committed = false;

      return {
        alloc(bytes, align = ARENA_SIMD_ALIGN) {
          if (!frameActive) {
            throw new Error("Cannot allocate from a closed transient frame");
          }
          if (committed) {
            throw new Error("Cannot allocate after commitCapacity(); declare all frame buffers before committing");
          }
          if (!Number.isSafeInteger(bytes) || bytes < 0) {
            throw new RangeError(`Transient allocation size must be a non-negative safe integer, got ${bytes}`);
          }
          const len = bytes;
          const ptr = alignUp(transientCursor, align);
          const nextT = ptr + len;
          if (!Number.isSafeInteger(nextT)) {
            throw new RangeError(`Transient allocation overflow at ptr=${ptr}, bytes=${len}`);
          }
          transientCursor = nextT;
          if (transientHighWater < nextT) {
            transientHighWater = nextT;
          }
          return ptr;
        },

        commitCapacity() {
          if (!frameActive) {
            throw new Error("Cannot commitCapacity() on a closed transient frame");
          }
          const needed = align16(Math.max(transientCursor, transientBase)) + ARENA_GROW_TAIL_PAD;
          ensureCapacity(needed);
          if (!canaryArmed) {
            stampCanary();
          } else {
            verifyCanary();
          }
          committed = true;
          return memory.buffer;
        },

        end() {
          if (!frameActive) return;
          let canaryErr = null;
          try {
            if (committed) {
              verifyCanary();
            }
          } catch (err) {
            canaryErr = err;
          } finally {
            transientCursor = transientBase;
            frameActive = false;
            transientFrames += 1;
          }
          if (canaryErr !== null) {
            throw canaryErr;
          }
        },
      };
    },

    verifyCanary,

    getStats() {
      return {
        arenaBase,
        persistentCursor,
        persistentBytes: persistentCursor - arenaBase,
        canaryBase,
        canaryBytes: ARENA_CANARY_BYTES,
        canaryArmed,
        transientBase,
        transientCursor,
        transientHighWater,
        frameActive,
        persistentAllocs,
        transientFrames,
        memoryBytes: memory.buffer.byteLength,
        disjoint:
          arenaBase <= persistentCursor &&
          persistentCursor <= canaryBase &&
          canaryBase + ARENA_CANARY_BYTES <= transientBase &&
          transientBase <= transientCursor,
      };
    },
  };
}
