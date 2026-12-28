// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency browser + Node runner for Urtext Studio OMR v2 MPBD v5.0
// (`urtext_omr_tree_v2_mpbd_v5`) checkpoints on top of `omr_engine.wasm`.
//
// Executes:
//   crop (64x48x2 uint8)
//     -> omr_l2_conv_stem_f32  (768 f32, 144 KiB scratch)
//     -> l2.enc + GELU         (omr_mpbd_matvec_popcnt_f32)
//     -> l2.blk{0..D-1} ResNet (res_scale = 1 / sqrt(D), GELU)
//     -> l2.head               (32 / 48 / 64 leaf logits -> softmax)

export const TIER2A_CLASSES_32 = Object.freeze([
  'clef_treble', 'clef_bass', 'clef_c', 'BAD_CROP_BEAM_SLUR',
  'acc_#', 'acc_b', 'acc_n', 'acc_##',
  'acc_bb', 'nh_solid', 'nh_half', 'nh_whole',
  'rest_1_2', 'rest_4', 'rest_8', 'rest_16_plus',
  'flag_8', 'flag_16', 'flag_32_plus', 'digit_2',
  'digit_3', 'digit_4', 'digit_6', 'digit_8',
  'time_C', 'dyn_p', 'dyn_f', 'dyn_mp_mf',
  'dyn_pp_ff', 'OTHER_SYMBOL', 'NONE_DUST_STAFF', 'TEXT_LYRIC',
]);

export const TIER2A_CLASSES_48 = Object.freeze([
  ...TIER2A_CLASSES_32,
  'augmentation_dot', 'nh_breve', 'time_cut', 'digit_1',
  'digit_5', 'digit_7', 'digit_9', 'digit_12',
  'digit_16', 'rest_breve', 'rest_longa', 'clef_perc',
  'barline_single', 'barline_double', 'repeat_dot', 'orn_trill',
]);

export const TIER2A_CLASSES_64 = Object.freeze([
  ...TIER2A_CLASSES_48,
  'dyn_pp_ppp', 'dyn_ff_fff', 'dyn_sfz_fp',
  'hairpin_cres', 'hairpin_dim', 'hairpin_niente',
  'artic_stacc', 'artic_accent', 'artic_tenuto', 'artic_marcato', 'artic_staccatissimo',
  'cresc_dim_word', 'slur_tie_span', 'beam_group', 'ledger_line_note', 'tuplet_bracket',
]);

export function classNamesForCount(n) {
  if (n === 32) return TIER2A_CLASSES_32;
  if (n === 48) return TIER2A_CLASSES_48;
  if (n === 64) return TIER2A_CLASSES_64;
  return Array.from({ length: n }, (_, i) => `cls_${i}`);
}

function geluInplace(arr) {
  const k = Math.sqrt(2.0 / Math.PI);
  for (let i = 0; i < arr.length; i++) {
    const x = arr[i];
    const inner = k * (x + 0.044715 * x * x * x);
    arr[i] = 0.5 * x * (1.0 + Math.tanh(inner));
  }
}

function softmax(logits) {
  let mx = -Infinity;
  for (let i = 0; i < logits.length; i++) if (logits[i] > mx) mx = logits[i];
  const probs = new Float32Array(logits.length);
  let sum = 0;
  for (let i = 0; i < logits.length; i++) {
    const e = Math.exp(logits[i] - mx);
    probs[i] = e;
    sum += e;
  }
  const inv = sum > 0 ? 1 / sum : 0;
  for (let i = 0; i < probs.length; i++) probs[i] *= inv;
  return probs;
}

export function parseMpbdSafetensors(bytes) {
  const u8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  if (u8.byteLength < 16) throw new Error('Safetensors buffer too short (< 16 B)');
  const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
  const hdrLen = dv.getUint32(0, true) + dv.getUint32(4, true) * 0x100000000;
  if (hdrLen <= 0 || 8 + hdrLen > u8.byteLength || hdrLen > 8 * 1024 * 1024) {
    throw new Error(`Invalid safetensors header length: ${hdrLen}`);
  }
  const dataBase = 8 + hdrLen;
  if (dataBase % 16 !== 0) {
    throw new Error(`Safetensors data_base=${dataBase} is not 16-byte SIMD128 aligned`);
  }
  const hdr = JSON.parse(new TextDecoder('utf-8').decode(u8.subarray(8, dataBase)));
  const meta = (hdr && typeof hdr.__metadata__ === 'object' && hdr.__metadata__) ? hdr.__metadata__ : {};
  const origInMap = meta.mpbd_orig_in_json ? JSON.parse(meta.mpbd_orig_in_json) : {};
  const tensors = new Map();
  for (const [name, info] of Object.entries(hdr)) {
    if (name === '__metadata__' || !info || typeof info !== 'object') continue;
    const [start, end] = info.data_offsets;
    tensors.set(name, {
      name,
      dtype: info.dtype,
      shape: info.shape,
      byteOffset: u8.byteOffset + dataBase + start,
      byteLength: end - start,
      raw: u8.subarray(dataBase + start, dataBase + end),
    });
  }
  return { meta, origInMap, tensors, dataBase };
}

export function createMpbdL2Runner(wasmExports, modelBytes, opts = {}) {
  if (typeof wasmExports.omr_mpbd_matvec_popcnt_f32 !== 'function') {
    throw new Error('omr_engine.wasm missing omr_mpbd_matvec_popcnt_f32 export');
  }
  const numActPlanes = opts.numActPlanes || 8;
  const parsed = parseMpbdSafetensors(modelBytes);
  const { meta, origInMap, tensors } = parsed;
  const useFwht = String(meta.mpbd_fwht || 'true').toLowerCase() !== 'false';
  const numClasses = Number(meta.num_leaf_classes || meta.num_classes || 32);
  const classNames = classNamesForCount(numClasses);

  // Discover depth of L2 residual stack
  let l2Depth = 0;
  while (tensors.has(`l2.blk${l2Depth}.fc1.w.planes_u64`)) l2Depth++;
  const resScale = l2Depth > 0 ? 1.0 / Math.sqrt(l2Depth) : 0.0;

  // Allocate reusable WASM linear memory slab for one linear layer call at a time
  const mem = wasmExports.memory;
  let heapPtr = wasmExports.__heap_base ? (wasmExports.__heap_base.value >>> 0) : mem.buffer.byteLength;
  heapPtr = (heapPtr + 15) & ~15;

  function ensureBytes(endByte) {
    if (endByte > mem.buffer.byteLength) {
      const needPages = Math.ceil((endByte - mem.buffer.byteLength) / 65536);
      mem.grow(needPages);
    }
  }

  function alloc(bytes, align = 16) {
    heapPtr = (heapPtr + (align - 1)) & ~(align - 1);
    const p = heapPtr;
    heapPtr += bytes;
    ensureBytes(heapPtr);
    return p;
  }

  const hasConvStem = tensors.has('l2.stem.0.w') && typeof wasmExports.omr_l2_conv_stem_f32 === 'function';
  const stemPointers = hasConvStem ? {
    w0: alloc(tensors.get('l2.stem.0.w').byteLength, 16),
    b0: alloc(tensors.get('l2.stem.0.b').byteLength, 16),
    w1: alloc(tensors.get('l2.stem.1.w').byteLength, 16),
    b1: alloc(tensors.get('l2.stem.1.b').byteLength, 16),
    w2: alloc(tensors.get('l2.stem.2.w').byteLength, 16),
    b2: alloc(tensors.get('l2.stem.2.b').byteLength, 16),
    crop: alloc(64 * 48 * 2, 16),
    out768: alloc(768 * 4, 16),
    scratch: alloc(wasmExports.omr_l2_conv_stem_scratch_bytes() >>> 0, 16),
    scratchBytes: wasmExports.omr_l2_conv_stem_scratch_bytes() >>> 0,
  } : null;

  if (stemPointers) {
    for (const [k, ptr] of [
      ['l2.stem.0.w', stemPointers.w0], ['l2.stem.0.b', stemPointers.b0],
      ['l2.stem.1.w', stemPointers.w1], ['l2.stem.1.b', stemPointers.b1],
      ['l2.stem.2.w', stemPointers.w2], ['l2.stem.2.b', stemPointers.b2],
    ]) {
      new Uint8Array(mem.buffer, ptr, tensors.get(k).byteLength).set(tensors.get(k).raw);
    }
  }

  // Size reusable layer staging buffers from max matrix dims
  let maxWpBytes = 0, maxWsBytes = 0, maxWoBytes = 0, maxIn = 768, maxOut = numClasses;
  for (const [name, t] of tensors.entries()) {
    if (name.endsWith('.planes_u64') && name.startsWith('l2.')) {
      maxWpBytes = Math.max(maxWpBytes, t.byteLength);
      maxOut = Math.max(maxOut, t.shape[0]);
      maxIn = Math.max(maxIn, t.shape[1] * 64);
    } else if (name.endsWith('.scales') && name.startsWith('l2.')) {
      maxWsBytes = Math.max(maxWsBytes, t.byteLength);
    } else if (name.endsWith('.offsets') && name.startsWith('l2.')) {
      maxWoBytes = Math.max(maxWoBytes, t.byteLength);
    }
  }
  const maxNb = Math.ceil(maxIn / 64);
  const maxScratch = maxNb * 8 + (maxNb * numActPlanes) * 8 + maxNb * 64 * 4 + (maxNb * numActPlanes) * 4 + maxNb * 4;
  const pWp = alloc(maxWpBytes, 16);
  const pWs = alloc(maxWsBytes, 16);
  const pWo = alloc(maxWoBytes, 16);
  const pBias = alloc(maxOut * 4, 16);
  const pX = alloc(maxIn * 4, 16);
  const pOut = alloc(maxOut * 4, 16);
  const pScratch = alloc(maxScratch, 8);

  function runMpbdLinear(prefix, xVec) {
    const tWp = tensors.get(`${prefix}.w.planes_u64`);
    const tWs = tensors.get(`${prefix}.w.scales`);
    const tWo = tensors.get(`${prefix}.w.offsets`);
    const tB = tensors.get(`${prefix}.b`);
    if (!tWp || !tWs || !tWo) throw new Error(`Missing MPBD tensors for layer ${prefix}`);
    const outF = tWp.shape[0];
    const numWPlanes = tWp.shape[2];
    const inF = origInMap[`${prefix}.w`] || xVec.length;

    const u8 = new Uint8Array(mem.buffer);
    u8.set(tWp.raw, pWp);
    u8.set(tWs.raw, pWs);
    u8.set(tWo.raw, pWo);
    if (tB) u8.set(tB.raw, pBias);
    new Float32Array(mem.buffer, pX, xVec.length).set(xVec);

    const rc = wasmExports.omr_mpbd_matvec_popcnt_f32(
      outF, inF, numWPlanes, numActPlanes, useFwht ? 1 : 0,
      pWp, pWs, pWo, tB ? pBias : 0, pX, pOut, pScratch, maxScratch,
    );
    if (rc !== 0) throw new Error(`omr_mpbd_matvec_popcnt_f32(${prefix}) failed rc=${rc}`);
    return new Float32Array(mem.buffer.slice(pOut, pOut + outF * 4));
  }

  function classifyCrop64x48x2(cropU8) {
    if (!stemPointers) throw new Error('Model missing l2.stem.* or WASM missing omr_l2_conv_stem_f32');
    if (cropU8.length !== 64 * 48 * 2) throw new Error(`Expected 6144 uint8 crop, got ${cropU8.length}`);
    new Uint8Array(mem.buffer, stemPointers.crop, 6144).set(cropU8);
    const rc = wasmExports.omr_l2_conv_stem_f32(
      stemPointers.crop,
      stemPointers.w0, stemPointers.b0,
      stemPointers.w1, stemPointers.b1,
      stemPointers.w2, stemPointers.b2,
      stemPointers.scratch,
      stemPointers.out768,
    );
    if (rc !== 0) throw new Error(`omr_l2_conv_stem_f32 failed rc=${rc}`);
    const pooled = new Float32Array(mem.buffer.slice(stemPointers.out768, stemPointers.out768 + 768 * 4));
    let feats = runMpbdLinear('l2.enc', pooled);
    geluInplace(feats);
    for (let i = 0; i < l2Depth; i++) {
      const h = runMpbdLinear(`l2.blk${i}.fc1`, feats);
      geluInplace(h);
      const d = runMpbdLinear(`l2.blk${i}.fc2`, h);
      for (let j = 0; j < feats.length; j++) feats[j] += resScale * d[j];
    }
    const logits = runMpbdLinear('l2.head', feats);
    const probs = softmax(logits);
    let top1 = 0, top2 = 1;
    if (probs[top2] > probs[top1]) { top1 = 1; top2 = 0; }
    for (let i = 2; i < probs.length; i++) {
      if (probs[i] > probs[top1]) { top2 = top1; top1 = i; }
      else if (probs[i] > probs[top2]) { top2 = i; }
    }
    return {
      classId: top1,
      className: classNames[top1] || `cls_${top1}`,
      confidence: probs[top1],
      margin: probs[top1] - probs[top2],
      logits,
      probs,
    };
  }

  // Reserve 64-byte 0xDEADBEEF canary redzone between PersistentZone and TransientFrameZone
  const canaryPtr = alloc(64, 16);
  const canaryView = new Uint32Array(mem.buffer, canaryPtr, 16);
  canaryView.fill(0xDEADBEEF);
  const transientBasePtr = (heapPtr + 15) & ~15;

  function verifyCanary() {
    const view = new Uint32Array(mem.buffer, canaryPtr, 16);
    for (let i = 0; i < 16; i++) {
      if ((view[i] >>> 0) !== 0xDEADBEEF) return false;
    }
    return true;
  }

  return {
    meta,
    l2Depth,
    numClasses,
    classNames,
    hasConvStem,
    wasmExports,
    transientBasePtr,
    verifyCanary,
    classifyCrop64x48x2,
    runMpbdLinear,
  };
}
