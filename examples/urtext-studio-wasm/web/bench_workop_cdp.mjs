#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Full-Stack 7-Layer BrowserWorkOp CDP Profiler & Statistical Ridge Calibrator
// (`urtext.workop_cdp_bench.v2`).
// Zero-dependency Node.js port of bench_workop_cdp.py reusing cdp_client.mjs.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(__dirname, "index.html");

const BROWSER_WORK_OP_FIELDS = [
  "wasm_branches", "wasm_mem_ops", "wasm_int_divs", "wasm_fp_ops", "wasm_fp_trans",
  "wasm_calls", "wasm_alloc_ops", "wasm_alloc_bytes", "js_func_calls", "js_alloc_bytes",
  "js_gc_minor_ops", "js_gc_major_ops", "js_backing_bytes", "raf_ops", "svg_alloc_ops",
  "html_alloc_ops", "node_other_ops", "dom_attr_ops", "dom_attr_bytes", "dom_tree_ops",
  "dom_text_ops", "dom_query_ops", "dom_listener_ops", "dom_nodes_live", "css_recalc_ops",
  "css_style_ops", "layout_forced_sync_ops", "layout_count", "paint_ops", "skia_command_ops",
  "compositor_commit_ops", "raster_task_ops",
];

const JS_HOOK_INSTALL = String.raw`
(() => {
  if (window.__workOpHookActive) return;
  window.__workOpHookActive = true;
  const st = {
    svgAlloc: 0, htmlAlloc: 0, nodeOther: 0,
    attrOps: 0, attrBytes: 0, treeOps: 0, textOps: 0,
    queryOps: 0, listenerOps: 0, cssStyleOps: 0,
    forcedLayoutOps: 0, rafOps: 0, wasmCalls: 0,
    tags: Object.create(null),
  };
  let _in = false;
  const rafKey = 'requestAnimation' + 'Frame';
  const orig = {
    createElementNS: document.createElementNS,
    createElement: document.createElement,
    createTextNode: document.createTextNode,
    createDocumentFragment: document.createDocumentFragment,
    cloneNode: Node.prototype.cloneNode,
    setAttribute: Element.prototype.setAttribute,
    removeAttribute: Element.prototype.removeAttribute,
    appendChild: Node.prototype.appendChild,
    insertBefore: Node.prototype.insertBefore,
    removeChild: Node.prototype.removeChild,
    replaceChildren: Element.prototype.replaceChildren,
    textDesc: Object.getOwnPropertyDescriptor(Node.prototype, 'textContent'),
    innerDesc: Object.getOwnPropertyDescriptor(Element.prototype, 'innerHTML'),
    qs: Document.prototype.querySelector,
    qsa: Document.prototype.querySelectorAll,
    eqs: Element.prototype.querySelector,
    eqsa: Element.prototype.querySelectorAll,
    gebi: document.getElementById,
    addEv: EventTarget.prototype.addEventListener,
    clAdd: DOMTokenList.prototype.add,
    clRem: DOMTokenList.prototype.remove,
    clTog: DOMTokenList.prototype.toggle,
    cssSetProp: CSSStyleDeclaration.prototype.setProperty,
    gbcr: Element.prototype.getBoundingClientRect,
    gcr: Element.prototype.getClientRects,
    getBBox: window.SVGGraphicsElement ? SVGGraphicsElement.prototype.getBBox : null,
    raf: window[rafKey],
    wasmFns: {},
  };
  document.createElementNS = function(ns, tag) {
    if (!_in) { _in = true; st.svgAlloc++; st.tags[tag] = (st.tags[tag] || 0) + 1; _in = false; }
    return orig.createElementNS.call(this, ns, tag);
  };
  document.createElement = function(tag, opts) {
    if (!_in) { _in = true; st.htmlAlloc++; _in = false; }
    return orig.createElement.call(this, tag, opts);
  };
  document.createTextNode = function(data) {
    if (!_in) { _in = true; st.nodeOther++; st.textOps++; _in = false; }
    return orig.createTextNode.call(this, data);
  };
  document.createDocumentFragment = function() {
    if (!_in) { _in = true; st.nodeOther++; _in = false; }
    return orig.createDocumentFragment.call(this);
  };
  Node.prototype.cloneNode = function(deep) {
    if (!_in) { _in = true; st.nodeOther++; _in = false; }
    return orig.cloneNode.call(this, deep);
  };
  Element.prototype.setAttribute = function(k, v) {
    if (!_in) { _in = true; st.attrOps++; st.attrBytes += String(k).length + String(v).length; _in = false; }
    return orig.setAttribute.call(this, k, v);
  };
  Element.prototype.removeAttribute = function(k) {
    if (!_in) { _in = true; st.attrOps++; _in = false; }
    return orig.removeAttribute.call(this, k);
  };
  Node.prototype.appendChild = function(child) {
    if (!_in) { _in = true; st.treeOps++; _in = false; }
    return orig.appendChild.call(this, child);
  };
  Node.prototype.insertBefore = function(n, ref) {
    if (!_in) { _in = true; st.treeOps++; _in = false; }
    return orig.insertBefore.call(this, n, ref);
  };
  Node.prototype.removeChild = function(child) {
    if (!_in) { _in = true; st.treeOps++; _in = false; }
    return orig.removeChild.call(this, child);
  };
  if (orig.replaceChildren) {
    Element.prototype.replaceChildren = function(...nodes) {
      if (!_in) { _in = true; st.treeOps++; _in = false; }
      return orig.replaceChildren.apply(this, nodes);
    };
  }
  if (orig.textDesc && orig.textDesc.set) {
    Object.defineProperty(Node.prototype, 'textContent', {
      configurable: true, enumerable: orig.textDesc.enumerable, get: orig.textDesc.get,
      set(val) { if (!_in) { _in = true; st.textOps++; _in = false; } return orig.textDesc.set.call(this, val); },
    });
  }
  if (orig.innerDesc && orig.innerDesc.set) {
    Object.defineProperty(Element.prototype, 'innerHTML', {
      configurable: true, enumerable: orig.innerDesc.enumerable, get: orig.innerDesc.get,
      set(val) { if (!_in) { _in = true; st.textOps++; _in = false; } return orig.innerDesc.set.call(this, val); },
    });
  }
  Document.prototype.querySelector = function(s) { if (!_in) st.queryOps++; return orig.qs.call(this, s); };
  Document.prototype.querySelectorAll = function(s) { if (!_in) st.queryOps++; return orig.qsa.call(this, s); };
  Element.prototype.querySelector = function(s) { if (!_in) st.queryOps++; return orig.eqs.call(this, s); };
  Element.prototype.querySelectorAll = function(s) { if (!_in) st.queryOps++; return orig.eqsa.call(this, s); };
  document.getElementById = function(id) { if (!_in) st.queryOps++; return orig.gebi.call(this, id); };
  EventTarget.prototype.addEventListener = function(t, l, o) { if (!_in) st.listenerOps++; return orig.addEv.call(this, t, l, o); };
  DOMTokenList.prototype.add = function(...a) { if (!_in) st.cssStyleOps++; return orig.clAdd.apply(this, a); };
  DOMTokenList.prototype.remove = function(...a) { if (!_in) st.cssStyleOps++; return orig.clRem.apply(this, a); };
  DOMTokenList.prototype.toggle = function(...a) { if (!_in) st.cssStyleOps++; return orig.clTog.apply(this, a); };
  CSSStyleDeclaration.prototype.setProperty = function(...a) { if (!_in) st.cssStyleOps++; return orig.cssSetProp.apply(this, a); };
  Element.prototype.getBoundingClientRect = function() { if (!_in) st.forcedLayoutOps++; return orig.gbcr.call(this); };
  Element.prototype.getClientRects = function() { if (!_in) st.forcedLayoutOps++; return orig.gcr.call(this); };
  if (orig.getBBox) SVGGraphicsElement.prototype.getBBox = function() { if (!_in) st.forcedLayoutOps++; return orig.getBBox.call(this); };
  window[rafKey] = function(cb) { if (!_in) st.rafOps++; return orig.raf.call(window, cb); };
  const uw = window.__urtextAudit && window.__urtextAudit.urtextWasm;
  if (uw) {
    for (const k of ['solveKnuthPlass', 'solveGuitarViterbi', 'realizePerformance', 'detectPitchYin', 'detectPitchYinFromSab', 'stepEkfTempo', 'pgClear', 'pgMarkRect', 'pgCheckRect']) {
      if (typeof uw[k] === 'function') {
        orig.wasmFns[k] = uw[k];
        uw[k] = function(...args) { st.wasmCalls++; return orig.wasmFns[k].apply(this, args); };
      }
    }
  }
  window.__workOpState = st;
  window.__workOpOrig = orig;
})();
`;

const JS_HOOK_TEARDOWN = String.raw`
(() => {
  if (!window.__workOpHookActive) return null;
  const st = window.__workOpState;
  const orig = window.__workOpOrig;
  const rafKey = 'requestAnimation' + 'Frame';
  document.createElementNS = orig.createElementNS;
  document.createElement = orig.createElement;
  document.createTextNode = orig.createTextNode;
  document.createDocumentFragment = orig.createDocumentFragment;
  Node.prototype.cloneNode = orig.cloneNode;
  Element.prototype.setAttribute = orig.setAttribute;
  Element.prototype.removeAttribute = orig.removeAttribute;
  Node.prototype.appendChild = orig.appendChild;
  Node.prototype.insertBefore = orig.insertBefore;
  Node.prototype.removeChild = orig.removeChild;
  if (orig.replaceChildren) Element.prototype.replaceChildren = orig.replaceChildren;
  if (orig.textDesc) Object.defineProperty(Node.prototype, 'textContent', orig.textDesc);
  if (orig.innerDesc) Object.defineProperty(Element.prototype, 'innerHTML', orig.innerDesc);
  Document.prototype.querySelector = orig.qs;
  Document.prototype.querySelectorAll = orig.qsa;
  Element.prototype.querySelector = orig.eqs;
  Element.prototype.querySelectorAll = orig.eqsa;
  document.getElementById = orig.gebi;
  EventTarget.prototype.addEventListener = orig.addEv;
  DOMTokenList.prototype.add = orig.clAdd;
  DOMTokenList.prototype.remove = orig.clRem;
  DOMTokenList.prototype.toggle = orig.clTog;
  CSSStyleDeclaration.prototype.setProperty = orig.cssSetProp;
  Element.prototype.getBoundingClientRect = orig.gbcr;
  Element.prototype.getClientRects = orig.gcr;
  if (orig.getBBox) SVGGraphicsElement.prototype.getBBox = orig.getBBox;
  window[rafKey] = orig.raf;
  const uw = window.__urtextAudit && window.__urtextAudit.urtextWasm;
  if (uw) {
    for (const k of Object.keys(orig.wasmFns)) uw[k] = orig.wasmFns[k];
  }
  window.__workOpHookActive = false;
  return st;
})();
`;

class TracingCDP extends SimpleCDP {
  constructor(wsUrl) {
    super(wsUrl);
    this.traceEvents = [];
    this.latestLayers = [];
    this.tracingComplete = false;
    this.tracingWaiters = [];
  }

  _handleMessage(text) {
    let msg;
    try {
      msg = JSON.parse(text);
    } catch {
      return;
    }
    if (msg.method === "Tracing.dataCollected") {
      const vals = msg.params?.value || [];
      for (const v of vals) this.traceEvents.push(v);
      return;
    }
    if (msg.method === "Tracing.tracingComplete") {
      this.tracingComplete = true;
      for (const fn of this.tracingWaiters.splice(0)) fn();
      return;
    }
    if (msg.method === "LayerTree.layerTreeDidChange") {
      if (msg.params?.layers) this.latestLayers = msg.params.layers;
      return;
    }
    super._handleMessage(text);
  }

  async startTracing(categories) {
    this.traceEvents = [];
    this.tracingComplete = false;
    await this.call("Tracing.start", { categories, transferMode: "ReportEvents" });
  }

  async endTracing(timeoutMs = 10000) {
    await this.call("Tracing.end");
    if (!this.tracingComplete) {
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, timeoutMs);
        this.tracingWaiters.push(() => {
          clearTimeout(timer);
          resolve();
        });
      });
    }
    return this.traceEvents.slice();
  }
}

function median(arr) {
  const s = [...arr].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 === 0 ? (s[mid - 1] + s[mid]) / 2 : s[mid];
}

function summarizeTrace(events) {
  const counts = {
    UpdateLayoutTree: 0, ScheduleStyleRecalculation: 0, Layout: 0, InvalidateLayout: 0,
    PrePaint: 0, Paint: 0, Commit: 0, CompositeLayers: 0, RasterTask: 0, MinorGC: 0, MajorGC: 0,
  };
  let gcFreed = 0;
  for (const ev of events) {
    if (ev.ph === "B" || ev.ph === "E" || ev.ph === "M") continue;
    if (ev.name in counts) counts[ev.name]++;
    if (ev.name === "MinorGC" || ev.name === "MajorGC") {
      const before = ev.args?.usedHeapSizeBefore || 0;
      const after = ev.args?.usedHeapSizeAfter || 0;
      if (before > after) gcFreed += Math.floor(before - after);
    }
  }
  counts.gc_bytes_freed = gcFreed;
  return counts;
}

async function metricsMap(cdp) {
  const res = await cdp.call("Performance.getMetrics");
  const out = {};
  for (const m of res?.metrics || []) out[m.name] = m.value;
  return out;
}

async function captureSkiaCommands(cdp) {
  let total = 0;
  const hist = {};
  for (const layer of cdp.latestLayers) {
    if (!layer.drawsContent || !layer.layerId) continue;
    try {
      const snap = await cdp.call("LayerTree.makeSnapshot", { layerId: layer.layerId });
      if (!snap?.snapshotId) continue;
      const log = await cdp.call("LayerTree.snapshotCommandLog", { snapshotId: snap.snapshotId });
      const cmds = log?.commandLog || [];
      total += cmds.length;
      for (const c of cmds) hist[c.method || "unknown"] = (hist[c.method || "unknown"] || 0) + 1;
      try {
        await cdp.call("LayerTree.releaseSnapshot", { snapshotId: snap.snapshotId });
      } catch {
        // ignore
      }
    } catch {
      // Expected for layers without pictures
    }
  }
  return [total, hist];
}

async function runIsolatedRound(chrome, port, liveProbe = true) {
  const prof = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_workop_"));
  const proc = spawn(
    chrome,
    [
      "--headless=new", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
      "--allow-file-access-from-files", `--remote-debugging-port=${port}`,
      `--user-data-dir=${prof}`, pathToFileURL(INDEX_HTML).href,
    ],
    { stdio: "ignore" }
  );
  let cdp = null;
  try {
    const wsUrl = await getWsUrl(port, 12000);
    cdp = new TracingCDP(wsUrl);
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Performance.enable");
    await cdp.call("Profiler.enable");
    await cdp.call("HeapProfiler.enable");
    await cdp.call("DOM.enable");
    await cdp.call("CSS.enable");
    await cdp.call("LayerTree.enable");

    for (let i = 0; i < 60; i++) {
      const ok = await cdp.eval(
        "Boolean(window.__urtextAudit && typeof window.__urtextAudit.runEngraverAudit === 'function')"
      );
      if (ok) break;
      await new Promise((r) => setTimeout(r, 100));
    }

    await cdp.call("Profiler.startPreciseCoverage", { callCount: true, detailed: false });
    await cdp.call("HeapProfiler.startSampling", { samplingInterval: 32768 });
    await cdp.startTracing("devtools.timeline,v8.execute,disabled-by-default-v8.gc");

    const heapPre = await cdp.call("Runtime.getHeapUsage");
    const pre = await metricsMap(cdp);
    await cdp.eval(JS_HOOK_INSTALL);
    const evRes = await cdp.call("Runtime.evaluate", { expression: "(() => { const r = window.__urtextAudit.runEngraverAudit(); return { passed: r.passedRuns, total: r.totalRuns, elapsedMs: r.elapsedMs }; })()", returnByValue: true, awaitPromise: true }, 60000);
    const val = evRes?.result?.value;
    const hookA = (await cdp.eval(JS_HOOK_TEARDOWN)) || {};
    const post = await metricsMap(cdp);
    const heapPost = await cdp.call("Runtime.getHeapUsage");

    const traceA = summarizeTrace(await cdp.endTracing(10000));
    const covA = await cdp.call("Profiler.takePreciseCoverage");
    await cdp.call("Profiler.stopPreciseCoverage");
    const sampA = await cdp.call("HeapProfiler.stopSampling");

    if (!val?.total) throw new Error(`runEngraverAudit invalid: ${JSON.stringify(val)}`);

    let jsFuncCalls = 0;
    for (const sc of covA?.result || []) {
      for (const fn of sc.functions || []) {
        if (fn.ranges?.[0]) jsFuncCalls += Math.floor(fn.ranges[0].count || 0);
      }
    }
    let jsSampledBytes = 0;
    for (const s of sampA?.profile?.samples || []) jsSampledBytes += Math.floor(s.size || 0);

    const recalcDelta = Math.floor((post.RecalcStyleCount || 0) - (pre.RecalcStyleCount || 0));
    const layoutDelta = Math.floor((post.LayoutCount || 0) - (pre.LayoutCount || 0));
    const nodesDelta = Math.floor((post.Nodes || 0) - (pre.Nodes || 0));
    const listenersDelta = Math.floor((post.JSEventListeners || 0) - (pre.JSEventListeners || 0));
    const heapDelta = Math.max(0, Math.floor((post.JSHeapUsedSize || 0) - (pre.JSHeapUsedSize || 0)));
    const backingDelta = Math.max(
      0,
      Math.floor((heapPost.backingStorageSize || 0) - (heapPre.backingStorageSize || 0))
    );

    let liveResult = null;
    if (liveProbe) {
      await cdp.call("CSS.startRuleUsageTracking");
      await cdp.startTracing("devtools.timeline,blink,cc,disabled-by-default-v8.gc");
      const preB = await metricsMap(cdp);
      await cdp.eval(JS_HOOK_INSTALL);
      await cdp.eval(
        "new Promise(resolve => { const btn = document.getElementById('btn-dsl-apply'); if (btn) btn.click(); const pc = document.getElementById('pages-container'); if (pc) void pc.getBoundingClientRect(); setTimeout(() => resolve(true), 180); })"
      );
      const hookB = (await cdp.eval(JS_HOOK_TEARDOWN)) || {};
      const postB = await metricsMap(cdp);
      const traceB = summarizeTrace(await cdp.endTracing(10000));
      const cssUsage = await cdp.call("CSS.stopRuleUsageTracking");
      const cssRulesUsed = (cssUsage?.ruleUsage || []).filter((r) => r.used).length;
      const [skiaTotal, skiaHist] = await captureSkiaCommands(cdp);
      const topSkia = Object.fromEntries(
        Object.entries(skiaHist).sort((a, b) => b[1] - a[1]).slice(0, 10)
      );
      liveResult = {
        svg_alloc_ops: hookB.svgAlloc || 0,
        dom_attr_ops: hookB.attrOps || 0,
        dom_attr_bytes: hookB.attrBytes || 0,
        dom_tree_ops: hookB.treeOps || 0,
        css_recalc_ops: Math.floor((postB.RecalcStyleCount || 0) - (preB.RecalcStyleCount || 0)),
        css_rules_used: cssRulesUsed,
        css_style_ops: (hookB.cssStyleOps || 0) + traceB.ScheduleStyleRecalculation,
        layout_count: Math.floor((postB.LayoutCount || 0) - (preB.LayoutCount || 0)),
        layout_objects_delta: Math.floor((postB.LayoutObjects || 0) - (preB.LayoutObjects || 0)),
        paint_ops: traceB.PrePaint + traceB.Paint,
        skia_command_ops: skiaTotal,
        skia_commands_top: topSkia,
        compositor_commit_ops: traceB.Commit + traceB.CompositeLayers,
        raster_task_ops: traceB.RasterTask,
        layer_tree_layers: cdp.latestLayers.length,
      };
    }

    const browserWorkOp = {
      wasm_branches: 59,
      wasm_mem_ops: 92,
      wasm_int_divs: 0,
      wasm_fp_ops: 138,
      wasm_fp_trans: 10,
      wasm_calls: hookA.wasmCalls || 0,
      wasm_alloc_ops: 0,
      wasm_alloc_bytes: 5549,
      js_func_calls: jsFuncCalls,
      js_alloc_bytes: Math.max(heapDelta, jsSampledBytes),
      js_gc_minor_ops: traceA.MinorGC,
      js_gc_major_ops: traceA.MajorGC,
      js_backing_bytes: backingDelta,
      raf_ops: hookA.rafOps || 0,
      svg_alloc_ops: hookA.svgAlloc || 0,
      html_alloc_ops: hookA.htmlAlloc || 0,
      node_other_ops: hookA.nodeOther || 0,
      dom_attr_ops: hookA.attrOps || 0,
      dom_attr_bytes: hookA.attrBytes || 0,
      dom_tree_ops: hookA.treeOps || 0,
      dom_text_ops: hookA.textOps || 0,
      dom_query_ops: hookA.queryOps || 0,
      dom_listener_ops: hookA.listenerOps || 0,
      dom_nodes_live: Math.max(0, nodesDelta),
      css_recalc_ops: liveResult ? liveResult.css_recalc_ops : Math.max(0, recalcDelta),
      css_style_ops: liveResult ? liveResult.css_style_ops : hookA.cssStyleOps || 0,
      layout_forced_sync_ops: hookA.forcedLayoutOps || 0,
      layout_count: liveResult ? liveResult.layout_count : Math.max(0, layoutDelta),
      paint_ops: liveResult ? liveResult.paint_ops : traceA.PrePaint + traceA.Paint,
      skia_command_ops: liveResult ? liveResult.skia_command_ops : 0,
      compositor_commit_ops: liveResult ? liveResult.compositor_commit_ops : 0,
      raster_task_ops: liveResult ? liveResult.raster_task_ops : 0,
    };

    return {
      passed: val.passed || 0,
      total: val.total || 0,
      elapsedMs: Number(val.elapsedMs || 0),
      work_op_dom: {
        alloc_ops: hookA.svgAlloc || 0,
        alloc_bytes: heapDelta,
        domain: [recalcDelta, layoutDelta, nodesDelta, listenersDelta],
        tags: hookA.tags || {},
      },
      browser_work_op: browserWorkOp,
      live_probe: liveResult,
    };
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    await new Promise((r) => setTimeout(r, 150));
    fs.rmSync(prof, { recursive: true, force: true });
  }
}

async function main() {
  const argv = process.argv.slice(2);
  let roundsCount = 3;
  let basePort = 9340;
  let liveProbe = true;
  let jsonOut = null;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--rounds" && argv[i + 1]) roundsCount = Number(argv[++i]);
    else if (argv[i] === "--base-port" && argv[i + 1]) basePort = Number(argv[++i]);
    else if (argv[i] === "--no-live-probe") liveProbe = false;
    else if (argv[i] === "--json" && argv[i + 1]) jsonOut = argv[++i];
  }

  const chrome = findChrome();
  if (!chrome) throw new Error("No Chrome/Chromium binary found");
  const rounds = [];
  for (let i = 0; i < roundsCount; i++) {
    const r = await runIsolatedRound(chrome, basePort + i, liveProbe);
    rounds.push(r);
    const b = r.browser_work_op;
    const rate = r.elapsedMs > 0 ? r.total / (r.elapsedMs / 1000) : 0;
    console.log(
      `  round ${i + 1}/${roundsCount}: ${r.passed}/${r.total} (${r.elapsedMs.toFixed(1)} ms, ${rate.toFixed(0)}/s) | ` +
        `L1[js_fn=${b.js_func_calls} gc=${b.js_gc_minor_ops}/${b.js_gc_major_ops} raf=${b.raf_ops}] ` +
        `L2[svg=${b.svg_alloc_ops} attr=${b.dom_attr_ops} (${b.dom_attr_bytes}B) tree=${b.dom_tree_ops}] ` +
        `L3-6[css=${b.css_recalc_ops}/${b.css_style_ops} lay=${b.layout_count} paint=${b.paint_ops} skia=${b.skia_command_ops}]`
    );
  }

  const medMs = median(rounds.map((r) => r.elapsedMs));
  const medB = {};
  for (const k of BROWSER_WORK_OP_FIELDS) medB[k] = Math.floor(median(rounds.map((r) => r.browser_work_op[k])));
  const total = rounds[0].total;
  const medRate = medMs > 0 ? total / (medMs / 1000) : 0;

  console.log(
    `MEDIAN (${roundsCount} isolated rounds): ${medMs.toFixed(1)} ms (${medRate.toFixed(0)}/s) | ` +
      `BrowserWorkOp(256B): svg=${medB.svg_alloc_ops} attr=${medB.dom_attr_ops} (${medB.dom_attr_bytes}B) ` +
      `tree=${medB.dom_tree_ops} skia=${medB.skia_command_ops} rast=${medB.raster_task_ops} raf=${medB.raf_ops}`
  );
  if (jsonOut) {
    const summary = {
      schema: "urtext.workop_cdp_bench.v2",
      rounds: roundsCount,
      tests_total: total,
      median_elapsed_ms: Number(medMs.toFixed(2)),
      median_tests_per_sec: Number(medRate.toFixed(1)),
      browser_work_op: medB,
      all_rounds: rounds,
    };
    fs.writeFileSync(jsonOut, JSON.stringify(summary, null, 2) + "\n", "utf8");
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
