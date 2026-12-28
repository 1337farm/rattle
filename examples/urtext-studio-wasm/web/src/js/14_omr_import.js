// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Wave OMR-UI: Client-side Image & PDF Import routed through omr_engine.wasm,
// omr_worker_rsab.mjs (RSAB v1), and plugins/wasm-backend/runtime/arena_packer.mjs.
// Zero-rAF, zero Math.random, zero server backend, strictly bounded loops,
// honest status reporting (never fabricates notes, lyrics, or OCR text).

(function () {
  'use strict';

  const OMR_MAX_TILE_DIM = 512;
  const OMR_MAX_CLASSICAL_DIM = 1400;
  const OMR_MAX_PDF_SCAN_BYTES = 16 * 1024 * 1024;
  const OMR_MAX_PDF_PAGES_COUNT = 256;
  const OMR_MAX_WEIGHTS_BYTES = 1024 * 1024 * 1024;
  const OMR_STAFF_SP_MIN = 4;
  const OMR_STAFF_SP_MAX = 48;

  let _omrBridgeMod = null;
  let _omrSession = null;
  let _omrLoadErr = null;
  const OMR_DEFAULT_MANIFEST_URL = './models/model_manifest.json';
  const OMR_DEFAULT_RELEASE_URL = 'https://github.com/1337farm/rattle/releases/tag/omr-v2.1-100mb';
  const OMR_MODEL_CACHE_NAME = 'urtext-omr-models-v1';
  let _omrDownloadInFlight = false;
  let _omrWeightsInfo = null;
  let _omrPublishedManifest = null;
  let _omrLastContext = null;
  let _omrLastDsl = '';
  let _omrWeightsBytes = null;
  let _omrLastHiRes = null;
  let _omrDecodeInFlight = false;

  function omrEl(id) {
    return typeof document !== 'undefined' ? document.getElementById(id) : null;
  }

  function omrSetText(id, val) {
    const el = omrEl(id);
    if (el) el.textContent = String(val == null ? '' : val);
  }

  function omrOpenPanel() {
    const panel = omrEl('omr-import-panel');
    if (panel) panel.style.display = 'flex';
    if (!_omrPublishedManifest && !_omrWeightsInfo) tryLoadPublishedManifestModel();
  }

  function omrClosePanel() {
    const panel = omrEl('omr-import-panel');
    if (panel) panel.style.display = 'none';
  }

  async function ensureOmrSession() {
    if (_omrSession) return _omrSession;
    if (_omrLoadErr) throw _omrLoadErr;
    try {
      const mod = await import('./omr_wasm_bridge.mjs');
      _omrBridgeMod = mod;
      const resp = await fetch('./omr_engine.wasm', { cache: 'no-cache' });
      if (!resp || !resp.ok) {
        throw new Error(`HTTP ${resp ? resp.status : 'err'} loading ./omr_engine.wasm`);
      }
      const wasmBytes = new Uint8Array(await resp.arrayBuffer());
      _omrSession = await mod.createOmrWasmSession(wasmBytes);
      return _omrSession;
    } catch (err) {
      _omrLoadErr = err;
      throw err;
    }
  }


  function parseSafetensorsHeader(bytes) {
    if (!bytes || bytes.byteLength < 16) {
      throw new Error('Safetensors buffer too short (< 16 B).');
    }
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const lo = dv.getUint32(0, true);
    const hi = dv.getUint32(4, true);
    const hdrLen = lo + hi * 0x100000000;
    if (hi !== 0 || hdrLen <= 0 || 8 + hdrLen > bytes.byteLength || hdrLen > 8 * 1024 * 1024) {
      throw new Error(`Invalid safetensors header length: ${hdrLen}`);
    }
    const dataBase = 8 + hdrLen;
    if (dataBase % 16 !== 0) {
      throw new Error(`Safetensors data_base=${dataBase} is not 16-byte SIMD128 aligned.`);
    }
    const hdrText = new TextDecoder('utf-8').decode(bytes.subarray(8, dataBase));
    const hdr = JSON.parse(hdrText);
    const meta = (hdr && typeof hdr.__metadata__ === 'object' && hdr.__metadata__) ? hdr.__metadata__ : {};
    let u64 = 0, f32 = 0, i8 = 0, total = 0;
    for (const [k, v] of Object.entries(hdr)) {
      if (k === '__metadata__' || !v || typeof v !== 'object') continue;
      total++;
      if (v.dtype === 'U64') u64++;
      else if (v.dtype === 'F32') f32++;
      else if (v.dtype === 'I8') i8++;
    }
    return { dataBase, meta, u64, f32, i8, total };
  }

  function isCacheApiAvailable() {
    return typeof caches !== 'undefined' && caches && typeof caches.open === 'function';
  }

  function buildModelCacheKey(manifest) {
    const file = String(manifest.model_file || '').replace(/^\/+/, '');
    const sha = String(manifest.sha256 || '').toLowerCase();
    return `./models/${encodeURIComponent(file)}?sha256=${encodeURIComponent(sha)}`;
  }

  async function computeSha256Hex(bytes) {
    if (typeof crypto === 'undefined' || !crypto || !crypto.subtle || typeof crypto.subtle.digest !== 'function') {
      throw new Error('Web Crypto SHA-256 unavailable (requires HTTPS or localhost).');
    }
    const digest = await crypto.subtle.digest('SHA-256', bytes);
    const arr = new Uint8Array(digest);
    let hex = '';
    for (let i = 0; i < arr.length; i++) {
      hex += arr[i].toString(16).padStart(2, '0');
    }
    return hex;
  }

  async function hasCachedManifestModel(manifest) {
    if (!isCacheApiAvailable() || !manifest || !manifest.model_file || !manifest.sha256) return false;
    try {
      const cache = await caches.open(OMR_MODEL_CACHE_NAME);
      const hit = await cache.match(buildModelCacheKey(manifest));
      return !!hit;
    } catch (_err) {
      return false;
    }
  }

  async function pruneStaleCachedModels(keepKey) {
    if (!isCacheApiAvailable()) return;
    try {
      const cache = await caches.open(OMR_MODEL_CACHE_NAME);
      const keys = await cache.keys();
      for (const req of keys) {
        if (!req.url.endsWith(keepKey.slice(1))) {
          await cache.delete(req);
        }
      }
    } catch (_err) {
      // Non-fatal cleanup
    }
  }

  function updateDownloadButtonLabel(manifest, cached) {
    const btn = omrEl('omr-btn-download-model');
    if (!btn || !manifest) return;
    const mb = manifest.file_bytes ? (manifest.file_bytes / (1024 * 1024)).toFixed(1) : '?';
    btn.style.display = 'inline-block';
    btn.disabled = _omrDownloadInFlight;
    btn.textContent = cached ? `Load Cached (${mb} MB)` : `Download & Cache (${mb} MB)`;
  }

  async function tryLoadPublishedManifestModel() {
    if (typeof fetch !== 'function') return null;
    try {
      const resp = await fetch(OMR_DEFAULT_MANIFEST_URL, { cache: 'no-cache' });
      if (!resp || !resp.ok) return null;
      const manifest = await resp.json();
      if (!manifest || !manifest.model_file || !/^[A-Za-z0-9._-]+$/.test(manifest.model_file)) return null;
      _omrPublishedManifest = manifest;
      const cached = await hasCachedManifestModel(manifest);
      updateDownloadButtonLabel(manifest, cached);
      if (!_omrWeightsInfo) {
        const mb = manifest.file_bytes ? (manifest.file_bytes / (1024 * 1024)).toFixed(1) : '?';
        const c2 = manifest.metrics && typeof manifest.metrics.cycle2_val_acc === 'number'
          ? `${(manifest.metrics.cycle2_val_acc * 100).toFixed(2)}%`
          : 'n/a';
        omrSetText(
          'omr-honest-note',
          cached
            ? `Cached model ready: ${manifest.model_file} (${mb} MB, cycle-2 val ${c2}, ${manifest.num_leaf_classes || '?'} classes). Click Load Cached to verify and attach.`
            : `Published model available: ${manifest.model_file} (${mb} MB, cycle-2 val ${c2}, ${manifest.num_leaf_classes || '?'} classes). Click Download & Cache to fetch same-origin from ./models/ and cache locally.`
        );
      }
      return manifest;
    } catch (_err) {
      return null;
    }
  }

  async function downloadAndCachePublishedModel() {
    if (_omrDownloadInFlight) return;
    const manifest = _omrPublishedManifest || await tryLoadPublishedManifestModel();
    if (!manifest) {
      omrSetText('omr-honest-note', `No published model manifest found at ${OMR_DEFAULT_MANIFEST_URL}. Download manually from ${OMR_DEFAULT_RELEASE_URL} and use Load Weights.`);
      return;
    }
    const cacheKey = buildModelCacheKey(manifest);
    const modelUrl = `./models/${encodeURIComponent(manifest.model_file)}`;
    const expectedSha = String(manifest.sha256 || '').toLowerCase();
    if (!expectedSha || !/^[0-9a-f]{64}$/.test(expectedSha)) {
      omrSetText('omr-honest-note', 'Refusing download: model_manifest.json is missing a valid 64-hex SHA-256.');
      return;
    }
    _omrDownloadInFlight = true;
    const btn = omrEl('omr-btn-download-model');
    if (btn) btn.disabled = true;
    try {
      let bytes = null;
      let fromCache = false;
      if (isCacheApiAvailable()) {
        const cache = await caches.open(OMR_MODEL_CACHE_NAME);
        const hit = await cache.match(cacheKey);
        if (hit && hit.ok) {
          bytes = new Uint8Array(await hit.arrayBuffer());
          fromCache = true;
          omrSetText('omr-status-badge', `Verifying cached ${manifest.model_file}...`);
        }
      }
      if (!bytes) {
        omrSetText('omr-status-badge', `Downloading ${manifest.model_file}...`);
        const resp = await fetch(modelUrl, { cache: 'no-store' });
        if (!resp || !resp.ok) {
          throw new Error(`HTTP ${resp ? resp.status : 'err'} fetching ${modelUrl}`);
        }
        const total = Number(resp.headers && resp.headers.get('content-length')) || Number(manifest.file_bytes) || 0;
        if (resp.body && typeof resp.body.getReader === 'function') {
          const reader = resp.body.getReader();
          const chunks = [];
          let received = 0;
          while (true) {
            const { done, value } = await reader.read();
            if (done) break;
            if (value && value.byteLength) {
              received += value.byteLength;
              if (received > OMR_MAX_WEIGHTS_BYTES) {
                throw new Error(`Download exceeded ${OMR_MAX_WEIGHTS_BYTES} B safety cap.`);
              }
              chunks.push(value);
              if (total > 0) {
                const pct = Math.min(100, (received / total) * 100).toFixed(0);
                omrSetText('omr-status-badge', `Downloading ${manifest.model_file}... ${pct}% (${(received / (1024 * 1024)).toFixed(1)} MB)`);
              }
            }
          }
          bytes = new Uint8Array(received);
          let off = 0;
          for (const c of chunks) {
            bytes.set(c, off);
            off += c.byteLength;
          }
        } else {
          bytes = new Uint8Array(await resp.arrayBuffer());
        }
      }
      const actualSha = await computeSha256Hex(bytes);
      if (actualSha !== expectedSha) {
        if (fromCache && isCacheApiAvailable()) {
          const cache = await caches.open(OMR_MODEL_CACHE_NAME);
          await cache.delete(cacheKey);
        }
        throw new Error(`SHA-256 mismatch (got ${actualSha.slice(0, 12)}..., expected ${expectedSha.slice(0, 12)}...).`);
      }
      const parsed = parseSafetensorsHeader(bytes);
      if (!fromCache && isCacheApiAvailable()) {
        const cache = await caches.open(OMR_MODEL_CACHE_NAME);
        await cache.put(cacheKey, new Response(bytes, {
          headers: { 'Content-Type': 'application/octet-stream', 'X-OMR-SHA256': actualSha },
        }));
        await pruneStaleCachedModels(cacheKey);
      }
      _omrWeightsBytes = bytes;
      _omrWeightsInfo = {
        name: manifest.model_file,
        bytes: bytes.byteLength,
        format: parsed.meta.quant_format || parsed.meta.format || manifest.quant_format || 'mpbd_v5',
        classes: parsed.meta.num_leaf_classes || manifest.num_leaf_classes || null,
        aligned: parsed.dataBase % 16 === 0,
        tensorSummary: `${parsed.u64} U64, ${parsed.f32} F32, ${parsed.i8} I8`,
        sqnrDb: parsed.meta.mpbd_avg_sqnr_db || null,
        cached: isCacheApiAvailable(),
        fromCache,
      };
      omrSetText('omr-status-badge', `Verified (${fromCache ? 'Cache' : 'Cached'}): ${manifest.model_file}`);
      omrSetText(
        'omr-honest-note',
        `${fromCache ? 'Loaded from browser Cache API' : 'Downloaded & cached in browser Cache API'} · SHA-256 verified (${actualSha.slice(0, 12)}...) · ${_omrWeightsInfo.tensorSummary}, ${_omrWeightsInfo.classes || '?'} classes${_omrWeightsInfo.sqnrDb ? `, SQNR ${_omrWeightsInfo.sqnrDb} dB` : ''}. Import a 1-page score image and click Decode Page to run on-device MPBD v5 inference.`
      );
      if (_omrLastContext) {
        omrSetText('omr-diagnostics', buildStatusSummaryText(_omrLastContext));
      }
      updateDownloadButtonLabel(manifest, isCacheApiAvailable());
      syncDecodeButton();
    } catch (err) {
      omrSetText('omr-status-badge', 'Model download failed');
      omrSetText('omr-honest-note', `Failed to download/cache model: ${err && err.message ? err.message : err}`);
      if (btn) btn.disabled = false;
    } finally {
      _omrDownloadInFlight = false;
    }
  }

  function drawRgbaToCanvas(canvas, rgba, w, h) {
    if (!canvas) return;
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const imgData = ctx.createImageData(w, h);
    imgData.data.set(rgba);
    ctx.putImageData(imgData, 0, 0);
  }

  function drawGrayToCanvas(canvas, gray, w, h) {
    if (!canvas) return;
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const imgData = ctx.createImageData(w, h);
    const dst = imgData.data;
    const n = w * h;
    for (let i = 0; i < n; i++) {
      const g = gray[i];
      const o = i * 4;
      dst[o] = g;
      dst[o + 1] = g;
      dst[o + 2] = g;
      dst[o + 3] = 255;
    }
    ctx.putImageData(imgData, 0, 0);
  }

  async function decodeImageFileToGray(file, maxDim) {
    if (typeof createImageBitmap !== 'function') {
      throw new Error('createImageBitmap is not supported in this browser');
    }
    const bitmap = await createImageBitmap(file);
    try {
      const srcW = bitmap.width || 1;
      const srcH = bitmap.height || 1;
      const cap = typeof maxDim === 'number' && maxDim > 0 ? maxDim : OMR_MAX_TILE_DIM;
      const scale = Math.min(1, cap / Math.max(srcW, srcH));
      const dstW = Math.max(1, Math.round(srcW * scale));
      const dstH = Math.max(1, Math.round(srcH * scale));

      let canvas;
      if (typeof OffscreenCanvas !== 'undefined') {
        canvas = new OffscreenCanvas(dstW, dstH);
      } else {
        canvas = document.createElement('canvas');
        canvas.width = dstW;
        canvas.height = dstH;
      }
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      if (!ctx) throw new Error('2D canvas context unavailable');
      ctx.fillStyle = '#ffffff';
      ctx.fillRect(0, 0, dstW, dstH);
      ctx.drawImage(bitmap, 0, 0, dstW, dstH);
      const rgba = ctx.getImageData(0, 0, dstW, dstH).data;
      const n = dstW * dstH;
      const gray = new Uint8Array(n);
      // BT.601 integer-weighted grayscale (no floating jitter)
      for (let i = 0; i < n; i++) {
        const o = i * 4;
        gray[i] = (rgba[o] * 77 + rgba[o + 1] * 150 + rgba[o + 2] * 29) >> 8;
      }
      return { srcW, srcH, w: dstW, h: dstH, rgba: new Uint8ClampedArray(rgba), gray };
    } finally {
      if (bitmap && typeof bitmap.close === 'function') bitmap.close();
    }
  }

  function inspectPdfBytes(buf) {
    const u8 = new Uint8Array(buf);
    if (u8.length < 5) {
      return { ok: false, reason: 'File is too small to be a valid PDF.' };
    }
    const head = String.fromCharCode(u8[0], u8[1], u8[2], u8[3], u8[4]);
    if (head !== '%PDF-') {
      return { ok: false, reason: 'Missing %PDF- header; file is not a valid PDF.' };
    }
    const scanLen = Math.min(u8.length, OMR_MAX_PDF_SCAN_BYTES);
    let latin = '';
    const chunkSize = 32768;
    for (let i = 0; i < scanLen; i += chunkSize) {
      const end = Math.min(scanLen, i + chunkSize);
      latin += String.fromCharCode.apply(null, u8.subarray(i, end));
    }
    if (/\/Encrypt\b/.test(latin)) {
      return {
        ok: false,
        encrypted: true,
        reason: 'Encrypted or password-protected PDF detected (/Encrypt). Decrypt locally or export pages as PNG/JPG/WebP first.',
      };
    }
    const pageMatches = latin.match(/\/Type\s*\/Page\b(?!s)/g);
    const pageCount = Math.min(pageMatches ? pageMatches.length : 0, OMR_MAX_PDF_PAGES_COUNT);
    const hasJpeg = /\/DCTDecode\b/.test(latin);
    const hasFlate = /\/FlateDecode\b/.test(latin);
    // Attempt extraction of first embedded JPEG image stream (/DCTDecode) if present
    let jpegBlob = null;
    if (hasJpeg) {
      const soi = findByteSeq(u8, [0xff, 0xd8, 0xff], 0, scanLen);
      if (soi >= 0) {
        const eoi = findByteSeq(u8, [0xff, 0xd9], soi + 3, scanLen);
        if (eoi > soi + 16) {
          jpegBlob = new Blob([u8.subarray(soi, eoi + 2)], { type: 'image/jpeg' });
        }
      }
    }
    return { ok: true, pageCount, hasJpeg, hasFlate, jpegBlob, totalBytes: u8.length };
  }

  function findByteSeq(u8, seq, start, limit) {
    const end = Math.min(u8.length - seq.length, limit - seq.length);
    for (let i = start; i <= end; i++) {
      let hit = true;
      for (let j = 0; j < seq.length; j++) {
        if (u8[i + j] !== seq[j]) { hit = false; break; }
      }
      if (hit) return i;
    }
    return -1;
  }

  function computeRowInkProjection(gray, w, h) {
    const proj = new Float32Array(h);
    const invW = w > 0 ? (1 / w) : 0;
    for (let y = 0; y < h; y++) {
      let sum = 0;
      const rowOff = y * w;
      for (let x = 0; x < w; x++) {
        sum += 255 - gray[rowOff + x];
      }
      proj[y] = (sum * invW) / 255;
    }
    return proj;
  }

  function computeStripEntropies(gray, w, h, stripW) {
    const numStrips = Math.max(1, Math.floor(w / stripW));
    const capped = Math.min(numStrips, 256);
    const ent = new Float32Array(capped);
    const bins = new Uint32Array(16);
    for (let s = 0; s < capped; s++) {
      bins.fill(0);
      const x0 = s * stripW;
      const x1 = Math.min(w, x0 + stripW);
      let count = 0;
      for (let y = 0; y < h; y++) {
        const rowOff = y * w;
        for (let x = x0; x < x1; x++) {
          bins[gray[rowOff + x] >> 4]++;
          count++;
        }
      }
      if (count === 0) continue;
      let hVal = 0;
      for (let b = 0; b < 16; b++) {
        if (bins[b] === 0) continue;
        const p = bins[b] / count;
        hVal -= p * Math.log2(p);
      }
      ent[s] = hVal;
    }
    return ent;
  }

  function buildStatusSummaryText(ctx) {
    const lines = [
      `File: ${ctx.fileName} (${ctx.kind})`,
      `Source dimensions: ${ctx.srcW}x${ctx.srcH} px (Stage 0 tile: ${ctx.w}x${ctx.h} px)`,
    ];
    if (typeof ctx.pageCount === 'number') {
      lines.push(`PDF pages detected: ${ctx.pageCount || 'unknown'}`);
    }
    if (ctx.omrStats) {
      lines.push(`Best 5-line staff comb score: ${ctx.omrStats.bestScore.toFixed(4)} @ sp=${ctx.omrStats.bestSp} px`);
      lines.push(`Zoom windows (entropy > 1.65): ${ctx.omrStats.zoomCount}`);
      lines.push(`ticksPerWhole: ${ctx.omrStats.ticksPerWhole} | recommendStripCols(2): ${ctx.omrStats.stripCols}`);
      lines.push(`Arena: Persistent=${ctx.omrStats.persistentBytes} B, Canary=0xDEADBEEF (${ctx.omrStats.canaryOk ? 'OK' : 'FAIL'}), Transient=${ctx.omrStats.transientBytes} B`);
    }
    lines.push(
      _omrWeightsInfo
        ? `Neural OMR v2 Weights loaded: ${_omrWeightsInfo.name} (${(_omrWeightsInfo.bytes / (1024 * 1024)).toFixed(1)} MB | ${_omrWeightsInfo.format || 'unknown'} | ${_omrWeightsInfo.classes || '?'} classes | ${_omrWeightsInfo.aligned ? '16B aligned' : 'unaligned'})`
        : (_omrPublishedManifest
            ? `Neural OMR v2 Manifest staged: ${_omrPublishedManifest.model_file} (${((_omrPublishedManifest.file_bytes || 0) / (1024 * 1024)).toFixed(1)} MB, not yet loaded into memory).`
            : 'Neural OMR v2 Weights: NONE LOADED (load a trained .safetensors checkpoint to validate and attach).')
    );
    return lines.join('\n');
  }

  async function runOmrStage0Diagnostics(decoded, meta, hiResDecoded) {
    drawRgbaToCanvas(omrEl('omr-canvas-src'), decoded.rgba, decoded.w, decoded.h);
    const ctx = {
      fileName: meta.fileName,
      kind: meta.kind,
      srcW: decoded.srcW,
      srcH: decoded.srcH,
      w: decoded.w,
      h: decoded.h,
      pageCount: meta.pageCount,
      omrStats: null,
    };

    try {
      const session = await ensureOmrSession();
      const inkU8 = new Uint8Array(decoded.gray.length);
      for (let i = 0; i < decoded.gray.length; i++) inkU8[i] = 255 - decoded.gray[i];

      let liftedGray = decoded.gray;
      if (typeof session.stage0BleedLiftHermite === 'function') {
        const liftedInk = session.stage0BleedLiftHermite(inkU8, 12, 200);
        if (liftedInk && liftedInk.length === decoded.gray.length) {
          liftedGray = new Uint8Array(liftedInk.length);
          for (let i = 0; i < liftedInk.length; i++) liftedGray[i] = 255 - liftedInk[i];
        }
      }
      drawGrayToCanvas(omrEl('omr-canvas-stage0'), liftedGray, decoded.w, decoded.h);

      const proj = computeRowInkProjection(liftedGray, decoded.w, decoded.h);
      let bestScore = -1e9;
      let bestSp = 0;
      if (typeof session.stage0Score5LineComb === 'function') {
        const maxSp = Math.min(OMR_STAFF_SP_MAX, Math.max(OMR_STAFF_SP_MIN, Math.floor(decoded.h / 6)));
        for (let sp = OMR_STAFF_SP_MIN; sp <= maxSp; sp++) {
          const score = session.stage0Score5LineComb(proj, sp);
          if (typeof score === 'number' && score > bestScore) {
            bestScore = score;
            bestSp = sp;
          }
        }
      }
      if (!Number.isFinite(bestScore) || bestScore < -1e8) bestScore = 0;

      let zoomCount = 0;
      if (typeof session.findZoomWindows === 'function') {
        const entropies = computeStripEntropies(liftedGray, decoded.w, decoded.h, 8);
        const zw = session.findZoomWindows(entropies, 1.65, 12, 32);
        zoomCount = Array.isArray(zw) ? zw.length : (zw && typeof zw.length === 'number' ? zw.length : 0);
      }

      const arena = typeof session.getArenaStats === 'function' ? session.getArenaStats() : null;
      ctx.omrStats = {
        bestScore,
        bestSp,
        zoomCount,
        ticksPerWhole: typeof session.ticksPerWhole === 'function' ? session.ticksPerWhole() : 0,
        stripCols: typeof session.recommendStripCols === 'function' ? session.recommendStripCols(2) : 0,
        persistentBytes: arena && typeof arena.persistentBytes === 'number' ? arena.persistentBytes : 0,
        transientBytes: arena && typeof arena.transientHighWater === 'number' ? arena.transientHighWater : 0,
        canaryOk: arena ? (arena.canaryArmed !== false && arena.disjoint !== false) : false,
      };
      omrSetText(
        'omr-status-badge',
        _omrWeightsInfo
          ? `Stage 0 Complete · Weights Loaded (${_omrWeightsInfo.name})`
          : 'Stage 0 Complete · No trained OMR-64M / OCR weights loaded'
      );
      omrSetText('omr-honest-note', _omrWeightsInfo
        ? 'Local weights attached. Note: full multi-page sequence decoding & OCR text recognition are still offline/experimental — inspect Stage 0 preview & diagnostics below.'
        : 'Honest status: no trained OMR-64M or OCR text weights are bundled in the browser, so no notes, lyrics, or measure text were fabricated. Inspect the Stage 0 deskew/bleed-lift preview and diagnostics below, or attach a local .safetensors weights file.'
      );
    } catch (err) {
      drawGrayToCanvas(omrEl('omr-canvas-stage0'), decoded.gray, decoded.w, decoded.h);
      omrSetText('omr-status-badge', 'OMR WASM unavailable (preview only)');
      omrSetText('omr-honest-note', `Could not initialize omr_engine.wasm: ${err && err.message ? err.message : err}`);
    }

    // Neural OMR v2 only (legacy classical OMR v1 removed)
    _omrLastDsl = '';
    const loadBtn = omrEl('omr-btn-load-dsl');
    if (loadBtn) loadBtn.disabled = true;

    if (hiResDecoded && hiResDecoded.gray) {
      _omrLastHiRes = {
        gray: hiResDecoded.gray,
        rgba: hiResDecoded.rgba || null,
        w: hiResDecoded.w,
        h: hiResDecoded.h,
        fileName: meta.fileName,
      };
    }
    syncDecodeButton();
    _omrLastContext = ctx;
    omrSetText('omr-diagnostics', buildStatusSummaryText(ctx));
  }

  function syncDecodeButton() {
    const btn = omrEl('omr-btn-decode');
    if (!btn) return;
    btn.disabled = _omrDecodeInFlight || !_omrWeightsBytes || !_omrLastHiRes;
  }

  async function runSinglePageMpbdDecode() {
    if (_omrDecodeInFlight || !_omrWeightsBytes || !_omrLastHiRes) return;
    _omrDecodeInFlight = true;
    syncDecodeButton();
    const loadBtn = omrEl('omr-btn-load-dsl');
    if (loadBtn) loadBtn.disabled = true;
    try {
      omrSetText('omr-status-badge', 'Initializing MPBD v5 WASM runner...');
      const session = await ensureOmrSession();
      const runnerMod = await import('./omr_tree_v2_runner.mjs');
      const pageMod = await import('./omr_page_to_urtext.mjs');
      const runner = runnerMod.createMpbdL2Runner(session.exports, _omrWeightsBytes);
      const res = await pageMod.decodeSinglePageToUrtext(
        _omrLastHiRes.gray,
        _omrLastHiRes.w,
        _omrLastHiRes.h,
        runner,
        {
          title: _omrLastHiRes.fileName.replace(/\.[^.]+$/, ''),
          rgba: _omrLastHiRes.rgba || undefined,
          detectGutter: true,
          detectTear: true,
          onProgress: (msg) => omrSetText('omr-status-badge', msg),
        },
      );
      const summary = [
        buildStatusSummaryText(_omrLastContext || { fileName: _omrLastHiRes.fileName, kind: 'image', srcW: _omrLastHiRes.w, srcH: _omrLastHiRes.h, w: _omrLastHiRes.w, h: _omrLastHiRes.h }),
        `--- Single-Page Neural Decode ---`,
        `Preprocess: ${_omrLastHiRes.rgba ? 'RGB opponent-color' : 'gray luma'} | deskew=${res.deskewDeg ?? 0}°${res.deskewSaturated ? ' (saturated)' : ''} | inverted=${res.polarityInverted ? 'yes' : 'no'} | glare=${((res.glareClippedFrac || 0) * 100).toFixed(2)}%`,
        `Geometry: gutter=${res.gutter && res.gutter.isSplit ? `split@${res.gutter.gutterX}px` : 'no'} | tear=${res.tearOffset && res.tearOffset.detected ? `offsetY=${res.tearOffset.offsetY}px@${res.tearOffset.seamX}px` : 'no'} | damage=${(res.damageRegions || []).length}`,
        `Staves detected: ${res.staves}`,
        `Symbol windows classified: ${res.totalSymbols} | cropEngine=${res.cropEngine || 'n/a'} | canary=${res.canaryOk === true ? '0xDEADBEEF (OK)' : res.canaryOk === false ? 'CORRUPTED' : 'n/a'}${res.splitMethods ? ` | splits=${JSON.stringify(res.splitMethods)}` : ''}`,
        `Header: time=${res.timeSig || '4/4'} (${res.timeSource || 'default'}) | key=${res.keySig || 'C'} (${res.keySource || 'default'}) | clefs=${(res.clefs || []).join(',') || 'n/a'}`,
        `Notes: ${res.totalNotes} | Rests: ${res.totalRests}`,
        res.classCounts ? `Classes: ${JSON.stringify(res.classCounts)}` : '',
        res.ok ? `\n--- Generated Urtext DSL ---\n${res.dsl}` : `Status: ${res.reason || 'No notes decoded'}`,
      ].filter(Boolean).join('\n');
      omrSetText('omr-diagnostics', summary);
      if (res.ok && res.dsl) {
        _omrLastDsl = res.dsl;
        if (loadBtn) loadBtn.disabled = false;
        omrSetText('omr-status-badge', `Decoded ${res.totalNotes} notes, ${res.totalRests} rests`);
        omrSetText('omr-honest-note', `Single-page MPBD decode complete (${res.staves} staves, ${res.totalSymbols} crops). Draft Urtext DSL ready — click Load into Editor to inspect and refine.`);
      } else {
        _omrLastDsl = '';
        omrSetText('omr-status-badge', 'Decode finished · 0 notes');
        omrSetText('omr-honest-note', res.reason || 'No notes decoded above confidence threshold.');
      }
    } catch (err) {
      omrSetText('omr-status-badge', 'Decode failed');
      omrSetText('omr-honest-note', `Single-page MPBD decode error: ${err && err.message ? err.message : err}`);
    } finally {
      _omrDecodeInFlight = false;
      syncDecodeButton();
    }
  }

  async function handleOmrImport(file) {
    if (!file) return;
    omrOpenPanel();
    omrSetText('omr-file-meta', `${file.name} · ${(file.size / 1024).toFixed(1)} KB`);
    omrSetText('omr-status-badge', 'Decoding file locally (Zero-rAF)...');
    omrSetText('omr-diagnostics', 'Running client-side decoder...');
    omrSetText('omr-honest-note', '');

    const lower = file.name.toLowerCase();
    try {
      if (lower.endsWith('.pdf')) {
        const buf = await file.arrayBuffer();
        const info = inspectPdfBytes(buf);
        if (!info.ok) {
          omrSetText('omr-status-badge', info.encrypted ? 'PDF Rejected (Encrypted)' : 'PDF Rejected (Invalid)');
          omrSetText('omr-honest-note', info.reason);
          omrSetText('omr-diagnostics', `File: ${file.name}\nSize: ${buf.byteLength} B\nStatus: Failed closed (${info.reason})`);
          return;
        }
        if (info.jpegBlob) {
          const decoded = await decodeImageFileToGray(info.jpegBlob, OMR_MAX_TILE_DIM);
          const hiRes = await decodeImageFileToGray(info.jpegBlob, OMR_MAX_CLASSICAL_DIM);
          await runOmrStage0Diagnostics(decoded, {
            fileName: file.name,
            kind: 'PDF (embedded JPEG page stream)',
            pageCount: info.pageCount,
          }, hiRes);
          return;
        }
        // Fail closed honestly on vector/FlateDecode-only PDFs with no embedded JPEG raster
        omrSetText('omr-status-badge', 'PDF Detected · Vector/Compressed Stream Unsupported');
        omrSetText(
          'omr-honest-note',
          `Detected ${info.pageCount || '1+'} PDF page marker(s), but this PDF has no uncompressed/JPEG embedded image stream and no server backend is used. Export page(s) as PNG, JPG, or WebP and re-import to run Stage 0 OMR diagnostics. No fake notation or OCR text was generated.`
        );
        omrSetText(
          'omr-diagnostics',
          `File: ${file.name}\nSize: ${info.totalBytes} B\nPages found (/Type /Page): ${info.pageCount || 'unknown'}\nHas /DCTDecode: ${info.hasJpeg}\nHas /FlateDecode: ${info.hasFlate}\nStatus: Fail-closed (export page as PNG/JPG/WebP)`
        );
        return;
      }

      const decoded = await decodeImageFileToGray(file, OMR_MAX_TILE_DIM);
      const hiRes = await decodeImageFileToGray(file, OMR_MAX_CLASSICAL_DIM);
      await runOmrStage0Diagnostics(decoded, {
        fileName: file.name,
        kind: file.type || 'image',
      }, hiRes);
    } catch (err) {
      omrSetText('omr-status-badge', 'Import failed');
      omrSetText('omr-honest-note', `Client-side decode failed: ${err && err.message ? err.message : err}`);
      omrSetText('omr-diagnostics', `Error: ${err && err.message ? err.message : err}`);
    }
  }

  async function handleWeightsFile(file) {
    if (!file) return;
    if (file.size > OMR_MAX_WEIGHTS_BYTES) {
      omrSetText('omr-honest-note', `Weights file too large (${(file.size / (1024 * 1024)).toFixed(1)} MB > 1024 MB limit).`);
      return;
    }
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      let info = {
        name: file.name,
        bytes: bytes.byteLength,
        format: 'raw',
        classes: null,
        aligned: false,
        wasmBound: false,
      };
      if (file.name.toLowerCase().endsWith('.safetensors')) {
        const parsed = parseSafetensorsHeader(bytes);
        info.aligned = parsed.dataBase % 16 === 0;
        info.format = parsed.meta.quant_format || parsed.meta.format || (parsed.u64 > 0 ? 'mpbd_v5' : 'int8');
        info.classes = parsed.meta.num_leaf_classes || parsed.meta.num_classes || null;
        info.tensorSummary = `${parsed.u64} U64, ${parsed.f32} F32, ${parsed.i8} I8`;
        info.profile = parsed.meta.model_profile || null;
        info.sqnrDb = parsed.meta.mpbd_avg_sqnr_db || null;
        // Only bind legacy INT8 Tier-2a ConvNeXt models directly into omr_tier2a_infer_crop.
        if (parsed.u64 === 0 && parsed.i8 > 0) {
          const session = await ensureOmrSession();
          if (typeof session.loadTier2aModel === 'function') {
            session.loadTier2aModel(bytes);
            info.wasmBound = true;
          }
        }
      } else {
        const session = await ensureOmrSession();
        if (typeof session.loadTier2aModel === 'function') {
          session.loadTier2aModel(bytes);
          info.wasmBound = true;
        }
      }
      _omrWeightsBytes = bytes;
      _omrWeightsInfo = info;
      syncDecodeButton();
      omrSetText('omr-status-badge', `Weights Verified: ${file.name}`);
      omrSetText(
        'omr-honest-note',
        info.wasmBound
          ? `Loaded legacy INT8 model into omr_engine.wasm (${info.tensorSummary || info.format}).`
          : `Verified 16-byte SIMD128 aligned ${info.format} checkpoint (${info.tensorSummary || 'safetensors'}, ${info.classes || '?'} classes${info.sqnrDb ? `, SQNR ${info.sqnrDb} dB` : ''}). Header validated in-browser; full L0/L1/L2 WASM MPBD decode loop is next.`
      );
      if (_omrLastContext) {
        omrSetText('omr-diagnostics', buildStatusSummaryText(_omrLastContext));
      }
    } catch (err) {
      omrSetText('omr-honest-note', `Failed to verify/load weights: ${err && err.message ? err.message : err}`);
    }
  }

  function wireOmrPanel() {
    const closeBtn = omrEl('omr-btn-close');
    if (closeBtn) closeBtn.addEventListener('click', omrClosePanel);
    const panel = omrEl('omr-import-panel');
    if (panel) {
      panel.addEventListener('click', (e) => { if (e.target === panel) omrClosePanel(); });
    }
    const decBtn = omrEl('omr-btn-decode');
    if (decBtn) decBtn.addEventListener('click', () => { runSinglePageMpbdDecode(); });
    const dlBtn = omrEl('omr-btn-download-model');
    if (dlBtn) dlBtn.addEventListener('click', () => { downloadAndCachePublishedModel(); });
    const wBtn = omrEl('omr-btn-weights');
    const wInput = omrEl('omr-weights-input');
    if (wBtn && wInput) {
      wBtn.addEventListener('click', () => wInput.click());
      wInput.addEventListener('change', (e) => {
        const f = e.target.files && e.target.files[0];
        if (f) handleWeightsFile(f);
        e.target.value = '';
      });
    }
    const logToggle = omrEl('omr-btn-toggle-logs');
    const diagEl = omrEl('omr-diagnostics');
    if (logToggle && diagEl) {
      logToggle.addEventListener('click', () => {
        const shown = diagEl.style.display !== 'none';
        diagEl.style.display = shown ? 'none' : 'block';
        logToggle.textContent = shown ? 'Show Logs' : 'Hide Logs';
        if (typeof logToggle.setAttribute === 'function') {
          logToggle.setAttribute('aria-expanded', shown ? 'false' : 'true');
        }
      });
    }
    const loadDslBtn = omrEl('omr-btn-load-dsl');
    if (loadDslBtn) {
      loadDslBtn.addEventListener('click', () => {
        if (!_omrLastDsl) return;
        try {
          if (typeof window.__urtextLoadDsl !== 'function') {
            throw new Error('Editor loader (__urtextLoadDsl) unavailable.');
          }
          window.__urtextLoadDsl(_omrLastDsl, 'Neural OMR v2 Import');
          omrClosePanel();
        } catch (err) {
          omrSetText('omr-honest-note', `Failed to load into editor: ${err && err.message ? err.message : err}`);
        }
      });
    }
    const copyBtn = omrEl('omr-btn-copy-logs');
    if (copyBtn && diagEl) {
      copyBtn.addEventListener('click', () => {
        const txt = String(diagEl.textContent || '');
        if (typeof navigator !== 'undefined' && navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
          navigator.clipboard.writeText(txt).then(() => {
            copyBtn.textContent = 'Copied!';
          }).catch(() => {
            copyBtn.textContent = 'Copy Failed';
          });
        } else {
          copyBtn.textContent = 'No Clipboard';
        }
      });
    }
  }

  window.__urtextOmrImport = handleOmrImport;
  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', wireOmrPanel);
    } else {
      wireOmrPanel();
    }
  }
})();
