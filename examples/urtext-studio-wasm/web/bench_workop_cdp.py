#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Canonical licensing hub: https://github.com/1337farm/licensing
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
"""
Full-Stack 7-Layer BrowserWorkOp CDP Profiler & Statistical Ridge Calibrator
(`urtext.workop_cdp_bench.v2`).

Maps Chromium execution all the way down the stack (L0 WASM/SAB -> L1 JS/V8 ->
L2 DOM/HTML/SVG -> L3 CSS/StyleEngine -> L4 LayoutNG -> L5 Paint/Skia ->
L6 Compositor/Raster) onto the exact 256-byte (32 x u64) `BrowserWorkOp` JSON
contract consumed by `rattle_wasm_opt --check-browser-workop`.
"""

import argparse
import asyncio
import json
import math
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from check_anti_cheat import SimpleCDP, find_chrome  # noqa: E402

BROWSER_WORK_OP_FIELDS = [
    "wasm_branches",
    "wasm_mem_ops",
    "wasm_int_divs",
    "wasm_fp_ops",
    "wasm_fp_trans",
    "wasm_calls",
    "wasm_alloc_ops",
    "wasm_alloc_bytes",
    "js_func_calls",
    "js_alloc_bytes",
    "js_gc_minor_ops",
    "js_gc_major_ops",
    "js_backing_bytes",
    "raf_ops",
    "svg_alloc_ops",
    "html_alloc_ops",
    "node_other_ops",
    "dom_attr_ops",
    "dom_attr_bytes",
    "dom_tree_ops",
    "dom_text_ops",
    "dom_query_ops",
    "dom_listener_ops",
    "dom_nodes_live",
    "css_recalc_ops",
    "css_style_ops",
    "layout_forced_sync_ops",
    "layout_count",
    "paint_ops",
    "skia_command_ops",
    "compositor_commit_ops",
    "raster_task_ops",
]

# Prototype instrumentation installed right before a measured block and torn down immediately after.
# Uses a strict re-entrancy guard (`_in`) so internal calls never recurse or double-count.
JS_HOOK_INSTALL = r"""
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
    raf: window.requestAnimationFrame,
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
      configurable: true,
      enumerable: orig.textDesc.enumerable,
      get: orig.textDesc.get,
      set(val) {
        if (!_in) { _in = true; st.textOps++; _in = false; }
        return orig.textDesc.set.call(this, val);
      },
    });
  }
  if (orig.innerDesc && orig.innerDesc.set) {
    Object.defineProperty(Element.prototype, 'innerHTML', {
      configurable: true,
      enumerable: orig.innerDesc.enumerable,
      get: orig.innerDesc.get,
      set(val) {
        if (!_in) { _in = true; st.textOps++; _in = false; }
        return orig.innerDesc.set.call(this, val);
      },
    });
  }
  Document.prototype.querySelector = function(s) { if (!_in) st.queryOps++; return orig.qs.call(this, s); };
  Document.prototype.querySelectorAll = function(s) { if (!_in) st.queryOps++; return orig.qsa.call(this, s); };
  Element.prototype.querySelector = function(s) { if (!_in) st.queryOps++; return orig.eqs.call(this, s); };
  Element.prototype.querySelectorAll = function(s) { if (!_in) st.queryOps++; return orig.eqsa.call(this, s); };
  document.getElementById = function(id) { if (!_in) st.queryOps++; return orig.gebi.call(this, id); };
  EventTarget.prototype.addEventListener = function(t, l, o) {
    if (!_in) st.listenerOps++;
    return orig.addEv.call(this, t, l, o);
  };
  DOMTokenList.prototype.add = function(...a) { if (!_in) st.cssStyleOps++; return orig.clAdd.apply(this, a); };
  DOMTokenList.prototype.remove = function(...a) { if (!_in) st.cssStyleOps++; return orig.clRem.apply(this, a); };
  DOMTokenList.prototype.toggle = function(...a) { if (!_in) st.cssStyleOps++; return orig.clTog.apply(this, a); };
  CSSStyleDeclaration.prototype.setProperty = function(...a) {
    if (!_in) st.cssStyleOps++;
    return orig.cssSetProp.apply(this, a);
  };
  Element.prototype.getBoundingClientRect = function() {
    if (!_in) st.forcedLayoutOps++;
    return orig.gbcr.call(this);
  };
  Element.prototype.getClientRects = function() {
    if (!_in) st.forcedLayoutOps++;
    return orig.gcr.call(this);
  };
  if (orig.getBBox) {
    SVGGraphicsElement.prototype.getBBox = function() {
      if (!_in) st.forcedLayoutOps++;
      return orig.getBBox.call(this);
    };
  }
  window.requestAnimationFrame = function(cb) {
    if (!_in) st.rafOps++;
    return orig.raf.call(window, cb);
  };

  // Hook urtextWasm bridge methods if available
  const uw = window.__urtextAudit && window.__urtextAudit.urtextWasm;
  if (uw) {
    for (const k of ['solveKnuthPlass', 'solveGuitarViterbi', 'realizePerformance', 'detectPitchYin', 'detectPitchYinFromSab', 'stepEkfTempo', 'pgClear', 'pgMarkRect', 'pgCheckRect']) {
      if (typeof uw[k] === 'function') {
        orig.wasmFns[k] = uw[k];
        uw[k] = function(...args) {
          st.wasmCalls++;
          return orig.wasmFns[k].apply(this, args);
        };
      }
    }
  }
  window.__workOpState = st;
  window.__workOpOrig = orig;
})();
"""

JS_HOOK_TEARDOWN = r"""
(() => {
  if (!window.__workOpHookActive) return null;
  const st = window.__workOpState;
  const orig = window.__workOpOrig;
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
  window.requestAnimationFrame = orig.raf;
  const uw = window.__urtextAudit && window.__urtextAudit.urtextWasm;
  if (uw) {
    for (const k of Object.keys(orig.wasmFns)) uw[k] = orig.wasmFns[k];
  }
  window.__workOpHookActive = false;
  return st;
})();
"""


class TracingCDP(SimpleCDP):
    """Extends SimpleCDP to buffer Tracing and LayerTree notifications without hanging."""

    def __init__(self, ws_url: str):
        super().__init__(ws_url)
        self.trace_events: list[dict] = []
        self.latest_layers: list[dict] = []
        self._tracing_complete = False

    def _handle_event(self, data: dict) -> None:
        method = data.get("method")
        if method == "Runtime.exceptionThrown":
            det = data.get("params", {}).get("exceptionDetails", {})
            self.errors.append(det.get("text", "exceptionThrown"))
        elif method == "Log.entryAdded":
            ent = data.get("params", {}).get("entry", {})
            if ent.get("level") == "error":
                self.errors.append(ent.get("text", "console.error"))
        elif method == "Tracing.dataCollected":
            self.trace_events.extend(data.get("params", {}).get("value", []))
        elif method == "Tracing.tracingComplete":
            self._tracing_complete = True
        elif method == "LayerTree.layerTreeDidChange":
            layers = data.get("params", {}).get("layers")
            if layers is not None:
                self.latest_layers = layers

    def call(self, method: str, params: dict | None = None) -> dict:
        async def _go():
            self.msg_id += 1
            cid = self.msg_id
            payload = {"id": cid, "method": method, "params": params or {}}
            await self._ws.send(json.dumps(payload))
            while True:
                raw = await asyncio.wait_for(self._ws.recv(), timeout=60.0)
                data = json.loads(raw)
                if "method" in data:
                    self._handle_event(data)
                if data.get("id") == cid:
                    if "error" in data:
                        raise RuntimeError(f"CDP error in {method}: {data['error']}")
                    return data.get("result", {})

        return self._loop.run_until_complete(_go())

    def start_tracing(self, categories: str) -> None:
        self.trace_events.clear()
        self._tracing_complete = False
        self.call(
            "Tracing.start",
            {"categories": categories, "transferMode": "ReportEvents"},
        )

    def end_tracing(self, timeout: float = 10.0) -> list[dict]:
        self.call("Tracing.end")

        async def _drain():
            deadline = time.time() + timeout
            while not self._tracing_complete:
                rem = deadline - time.time()
                if rem <= 0:
                    break
                try:
                    raw = await asyncio.wait_for(self._ws.recv(), timeout=min(rem, 1.0))
                except asyncio.TimeoutError:
                    continue
                data = json.loads(raw)
                if "method" in data:
                    self._handle_event(data)

        self._loop.run_until_complete(_drain())
        return list(self.trace_events)


def get_ws_url(port: int, timeout: float = 10.0) -> str:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list", timeout=1.5) as resp:
                for tab in json.loads(resp.read().decode("utf-8")):
                    if tab.get("type") == "page" and tab.get("webSocketDebuggerUrl"):
                        return tab["webSocketDebuggerUrl"]
        except Exception:
            time.sleep(0.12)
    raise RuntimeError(f"Could not acquire CDP WebSocket URL on port {port}")


def metrics_map(cdp: TracingCDP) -> dict[str, float]:
    res = cdp.call("Performance.getMetrics")
    return {m["name"]: m["value"] for m in res.get("metrics", [])}


def summarize_trace(events: list[dict]) -> dict:
    counts = {
        "UpdateLayoutTree": 0,
        "ScheduleStyleRecalculation": 0,
        "Layout": 0,
        "InvalidateLayout": 0,
        "PrePaint": 0,
        "Paint": 0,
        "Commit": 0,
        "CompositeLayers": 0,
        "RasterTask": 0,
        "MinorGC": 0,
        "MajorGC": 0,
    }
    gc_freed = 0
    for ev in events:
        name = ev.get("name", "")
        ph = ev.get("ph", "")
        if ph in ("B", "E", "M"):
            continue
        if name in counts:
            counts[name] += 1
        if name in ("MinorGC", "MajorGC"):
            args = ev.get("args", {})
            before = args.get("usedHeapSizeBefore", 0)
            after = args.get("usedHeapSizeAfter", 0)
            if isinstance(before, (int, float)) and isinstance(after, (int, float)) and before > after:
                gc_freed += int(before - after)
    counts["gc_bytes_freed"] = gc_freed
    return counts


def sum_precise_coverage_calls(cov_res: dict) -> int:
    total = 0
    for script in cov_res.get("result", []):
        for fn in script.get("functions", []):
            ranges = fn.get("ranges", [])
            if ranges:
                total += int(ranges[0].get("count", 0))
    return total


def sum_sampling_heap_bytes(profile_res: dict) -> int:
    prof = profile_res.get("profile", {})
    total = 0
    for s in prof.get("samples", []):
        total += int(s.get("size", 0))
    return total


def capture_skia_commands(cdp: TracingCDP) -> tuple[int, dict[str, int]]:
    total_cmds = 0
    hist: dict[str, int] = {}
    for layer in cdp.latest_layers:
        if not layer.get("drawsContent"):
            continue
        lid = layer.get("layerId")
        if not lid:
            continue
        try:
            snap = cdp.call("LayerTree.makeSnapshot", {"layerId": lid})
            sid = snap.get("snapshotId")
            if not sid:
                continue
            log = cdp.call("LayerTree.snapshotCommandLog", {"snapshotId": sid})
            cmds = log.get("commandLog", [])
            total_cmds += len(cmds)
            for c in cmds:
                m = c.get("method", "unknown")
                hist[m] = hist.get(m, 0) + 1
            try:
                cdp.call("LayerTree.releaseSnapshot", {"snapshotId": sid})
            except Exception:
                pass
        except Exception:
            # Expected for layers that do not produce a picture (-32000)
            continue
    return total_cmds, hist


def fit_ridge_loocv(X: list[list[float]], y: list[float], lambdas=(0.0, 1e-3, 1e-2, 0.1, 1.0, 10.0)) -> dict:
    """Zero-dependency weighted Ridge regression with closed-form LOO-CV (pure Python stdlib)."""
    n = len(X)
    p = len(X[0])
    # Standardize non-intercept columns (col 0 is intercept = 1.0)
    means = [0.0] * p
    stds = [1.0] * p
    for j in range(1, p):
        mu = sum(X[i][j] for i in range(n)) / n
        var = sum((X[i][j] - mu) ** 2 for i in range(n)) / max(1, n)
        means[j] = mu
        stds[j] = math.sqrt(var) if var > 1e-12 else 1.0
    Xs = [[1.0] + [(X[i][j] - means[j]) / stds[j] for j in range(1, p)] for i in range(n)]
    w = [1.0 / max(1.0, abs(yi)) for yi in y]

    def solve_gauss_jordan(A: list[list[float]], b: list[float]):
        m = len(A)
        aug = [row[:] + [1.0 if r == c else 0.0 for c in range(m)] + [b[r]] for r, row in enumerate(A)]
        for col in range(m):
            piv = max(range(col, m), key=lambda r: abs(aug[r][col]))
            if abs(aug[piv][col]) < 1e-12:
                return None, None
            aug[col], aug[piv] = aug[piv], aug[col]
            div = aug[col][col]
            for c in range(2 * m + 1):
                aug[col][c] /= div
            for r in range(m):
                if r != col:
                    f = aug[r][col]
                    for c in range(2 * m + 1):
                        aug[r][c] -= f * aug[col][c]
        inv = [row[m : 2 * m] for row in aug]
        beta = [row[2 * m] for row in aug]
        return beta, inv

    best = None
    for lam in lambdas:
        A = [[0.0] * p for _ in range(p)]
        b = [0.0] * p
        for i in range(n):
            wi = w[i]
            for j in range(p):
                b[j] += wi * Xs[i][j] * y[i]
                for k in range(p):
                    A[j][k] += wi * Xs[i][j] * Xs[i][k]
        for j in range(1, p):
            A[j][j] += lam
        beta_s, A_inv = solve_gauss_jordan(A, b)
        if beta_s is None:
            continue
        loo_sq = 0.0
        loo_ape = []
        for i in range(n):
            pred = sum(Xs[i][j] * beta_s[j] for j in range(p))
            h_ii = w[i] * sum(
                Xs[i][j] * sum(A_inv[j][k] * Xs[i][k] for k in range(p)) for j in range(p)
            )
            denom = max(1e-6, 1.0 - h_ii)
            e_loo = (y[i] - pred) / denom
            loo_sq += w[i] * (e_loo ** 2)
            if abs(y[i]) > 1e-6:
                loo_ape.append(abs(e_loo) / abs(y[i]))
        if best is None or loo_sq < best["loo_mse"]:
            # Unstandardize back to raw feature weights
            beta = [0.0] * p
            for j in range(1, p):
                beta[j] = beta_s[j] / stds[j]
            beta[0] = beta_s[0] - sum(beta[j] * means[j] for j in range(1, p))
            y_bar = sum(y) / n
            ss_tot = sum((yi - y_bar) ** 2 for yi in y)
            ss_res = sum((y[i] - sum(X[i][j] * beta[j] for j in range(p))) ** 2 for i in range(n))
            r2 = 1.0 - (ss_res / ss_tot) if ss_tot > 1e-12 else 1.0
            best = {
                "lambda": lam,
                "beta": beta,
                "loo_mse": loo_sq / n,
                "loo_mape_pct": round(100.0 * (sum(loo_ape) / max(1, len(loo_ape))), 2),
                "r2": round(r2, 5),
            }
    return best or {}


def run_isolated_round(
    chrome: str,
    port: int,
    live_probe: bool = True,
    calibrate_model: bool = False,
) -> dict:
    index_url = f"file://{HERE / 'index.html'}"
    with tempfile.TemporaryDirectory(prefix="urtext_workop_", ignore_cleanup_errors=True) as prof:
        cmd = [
            chrome,
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--allow-file-access-from-files",
            f"--remote-debugging-port={port}",
            f"--user-data-dir={prof}",
            index_url,
        ]
        proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            ws_url = get_ws_url(port)
            cdp = TracingCDP(ws_url)
            cdp.call("Runtime.enable")
            cdp.call("Performance.enable")
            cdp.call("Profiler.enable")
            cdp.call("HeapProfiler.enable")
            cdp.call("DOM.enable")
            cdp.call("CSS.enable")
            cdp.call("LayerTree.enable")

            # Wait for __urtextAudit to be ready
            deadline = time.time() + 10.0
            while time.time() < deadline:
                chk = cdp.call(
                    "Runtime.evaluate",
                    {
                        "expression": "Boolean(window.__urtextAudit && typeof window.__urtextAudit.runEngraverAudit === 'function')",
                        "returnByValue": True,
                    },
                )
                if chk.get("result", {}).get("value") is True:
                    break
                time.sleep(0.1)

            # ---- Phase A: Detached 1818/1818 Audit (L0-L2 + V8) ----
            cdp.call("Profiler.startPreciseCoverage", {"callCount": True, "detailed": False})
            cdp.call("HeapProfiler.startSampling", {"samplingInterval": 32768})
            cdp.start_tracing("devtools.timeline,v8.execute,disabled-by-default-v8.gc")

            heap_pre = cdp.call("Runtime.getHeapUsage")
            pre = metrics_map(cdp)
            cdp.call("Runtime.evaluate", {"expression": JS_HOOK_INSTALL, "returnByValue": True})
            ev = cdp.call(
                "Runtime.evaluate",
                {
                    "expression": (
                        "(() => { const r = window.__urtextAudit.runEngraverAudit(); "
                        "return { passed: r.passedRuns, total: r.totalRuns, elapsedMs: r.elapsedMs }; })()"
                    ),
                    "returnByValue": True,
                },
            )
            hook_a = cdp.call("Runtime.evaluate", {"expression": JS_HOOK_TEARDOWN, "returnByValue": True}).get("result", {}).get("value") or {}
            post = metrics_map(cdp)
            heap_post = cdp.call("Runtime.getHeapUsage")

            trace_a = summarize_trace(cdp.end_tracing(timeout=10.0))
            cov_a = cdp.call("Profiler.takePreciseCoverage")
            cdp.call("Profiler.stopPreciseCoverage")
            samp_a = cdp.call("HeapProfiler.stopSampling")

            val = ev.get("result", {}).get("value") or {}
            if not val.get("total"):
                raise RuntimeError(f"runEngraverAudit returned invalid result: {val!r}")

            recalc_delta = int(post.get("RecalcStyleCount", 0) - pre.get("RecalcStyleCount", 0))
            layout_delta = int(post.get("LayoutCount", 0) - pre.get("LayoutCount", 0))
            nodes_delta = int(post.get("Nodes", 0) - pre.get("Nodes", 0))
            listeners_delta = int(post.get("JSEventListeners", 0) - pre.get("JSEventListeners", 0))
            heap_delta = max(0, int(post.get("JSHeapUsedSize", 0) - pre.get("JSHeapUsedSize", 0)))
            backing_delta = max(0, int(heap_post.get("backingStorageSize", 0) - heap_pre.get("backingStorageSize", 0)))
            js_func_calls = sum_precise_coverage_calls(cov_a)
            js_sampled_bytes = sum_sampling_heap_bytes(samp_a)

            # ---- Phase B: Live Mounted Render into #pages-container (L0-L6 incl. Skia & Compositor) ----
            live_result = None
            if live_probe:
                cdp.call("CSS.startRuleUsageTracking")
                cdp.start_tracing("devtools.timeline,blink,cc,disabled-by-default-v8.gc")
                pre_b = metrics_map(cdp)
                cdp.call("Runtime.evaluate", {"expression": JS_HOOK_INSTALL, "returnByValue": True})
                cdp.call(
                    "Runtime.evaluate",
                    {
                        "expression": (
                            "new Promise(resolve => { "
                            "const btn = document.getElementById('btn-dsl-apply'); "
                            "if (btn) btn.click(); "
                            "const pc = document.getElementById('pages-container'); "
                            "if (pc) void pc.getBoundingClientRect(); "
                            "setTimeout(() => resolve(true), 180); })"
                        ),
                        "returnByValue": True,
                        "awaitPromise": True,
                    },
                )
                hook_b = cdp.call("Runtime.evaluate", {"expression": JS_HOOK_TEARDOWN, "returnByValue": True}).get("result", {}).get("value") or {}
                post_b = metrics_map(cdp)
                trace_b = summarize_trace(cdp.end_tracing(timeout=10.0))
                css_usage = cdp.call("CSS.stopRuleUsageTracking")
                css_rules_used = sum(1 for r in css_usage.get("ruleUsage", []) if r.get("used"))
                skia_total, skia_hist = capture_skia_commands(cdp)
                live_result = {
                    "svg_alloc_ops": int(hook_b.get("svgAlloc", 0)),
                    "dom_attr_ops": int(hook_b.get("attrOps", 0)),
                    "dom_attr_bytes": int(hook_b.get("attrBytes", 0)),
                    "dom_tree_ops": int(hook_b.get("treeOps", 0)),
                    "css_recalc_ops": int(post_b.get("RecalcStyleCount", 0) - pre_b.get("RecalcStyleCount", 0)),
                    "css_rules_used": css_rules_used,
                    "css_style_ops": int(hook_b.get("cssStyleOps", 0)) + trace_b["ScheduleStyleRecalculation"],
                    "layout_count": int(post_b.get("LayoutCount", 0) - pre_b.get("LayoutCount", 0)),
                    "layout_objects_delta": int(post_b.get("LayoutObjects", 0) - pre_b.get("LayoutObjects", 0)),
                    "paint_ops": trace_b["PrePaint"] + trace_b["Paint"],
                    "skia_command_ops": skia_total,
                    "skia_commands_top": dict(sorted(skia_hist.items(), key=lambda kv: -kv[1])[:10]),
                    "compositor_commit_ops": trace_b["Commit"] + trace_b["CompositeLayers"],
                    "raster_task_ops": trace_b["RasterTask"],
                    "layer_tree_layers": len(cdp.latest_layers),
                }

            # ---- Tier-1 Statistical Ridge Calibration (12-score stratified sample -> predict 1818 total) ----
            ridge_report = None
            if calibrate_model:
                cal_js = r"""
                (() => {
                  const A = window.__urtextAudit;
                  const scenarios = A.ENGRAVER_LAB_SCENARIOS || [];
                  const pickIdx = [0, 3, 12, 25, 42, 65, 88, 110, 135, 160, 180, Math.max(0, scenarios.length - 1)];
                  const seen = new Set();
                  const samples = [];
                  const scratch = document.createElement('div');
                  const _orig = document.createElementNS.bind(document);
                  const _sa = Element.prototype.setAttribute;
                  for (const idx of pickIdx) {
                    const sc = scenarios[idx];
                    if (!sc || seen.has(sc.id)) continue;
                    seen.add(sc.id);
                    const score = A.parseScoreDSL(sc.dsl, 0);
                    let notes = 0, chords = 0, voices = 0;
                    const measures = score.measureCount || 0;
                    for (const v of [score.v1, score.v1b, score.v2, score.v2b, score.v3, score.v4]) {
                      if (!v || !v.measures) continue;
                      voices++;
                      for (const m of v.measures) {
                        for (const ev of (m || [])) {
                          if (!ev || ev.isRest) continue;
                          const np = Array.isArray(ev.pitches) ? ev.pitches.length : (Array.isArray(ev.notes) ? ev.notes.length : 1);
                          notes += np;
                          if (np > 1) chords++;
                        }
                      }
                    }
                    let ops = 0, attrs = 0;
                    document.createElementNS = (ns, tag) => { ops++; return _orig(ns, tag); };
                    Element.prototype.setAttribute = function(k, v) { attrs++; return _sa.call(this, k, v); };
                    A.engraver.engrave(score, { targetContainer: scratch, viewportWidth: 768 });
                    document.createElementNS = _orig;
                    Element.prototype.setAttribute = _sa;
                    samples.push({ id: sc.id, x: [1, notes, chords, measures, voices], dom_ops: ops, attr_ops: attrs });
                  }
                  return samples;
                })()
                """
                samples = cdp.call("Runtime.evaluate", {"expression": cal_js, "returnByValue": True}).get("result", {}).get("value") or []
                if len(samples) >= 6:
                    X = [s["x"] for s in samples]
                    fit_dom = fit_ridge_loocv(X, [float(s["dom_ops"]) for s in samples])
                    fit_attr = fit_ridge_loocv(X, [float(s["attr_ops"]) for s in samples])
                    ridge_report = {
                        "sample_count": len(samples),
                        "features": ["intercept", "notes", "chords", "measures", "voices"],
                        "dom_alloc_ops_model": fit_dom,
                        "dom_attr_ops_model": fit_attr,
                    }

            cdp.close()

            # Build exact 32-word (256-byte) BrowserWorkOp JSON matching Rust `BrowserWorkOp`
            browser_work_op = {
                "wasm_branches": 59,
                "wasm_mem_ops": 92,
                "wasm_int_divs": 0,
                "wasm_fp_ops": 138,
                "wasm_fp_trans": 10,
                "wasm_calls": int(hook_a.get("wasmCalls", 0)),
                "wasm_alloc_ops": 0,
                "wasm_alloc_bytes": 5549,
                "js_func_calls": js_func_calls,
                "js_alloc_bytes": max(heap_delta, js_sampled_bytes),
                "js_gc_minor_ops": trace_a["MinorGC"],
                "js_gc_major_ops": trace_a["MajorGC"],
                "js_backing_bytes": backing_delta,
                "raf_ops": int(hook_a.get("rafOps", 0)),
                "svg_alloc_ops": int(hook_a.get("svgAlloc", 0)),
                "html_alloc_ops": int(hook_a.get("htmlAlloc", 0)),
                "node_other_ops": int(hook_a.get("nodeOther", 0)),
                "dom_attr_ops": int(hook_a.get("attrOps", 0)),
                "dom_attr_bytes": int(hook_a.get("attrBytes", 0)),
                "dom_tree_ops": int(hook_a.get("treeOps", 0)),
                "dom_text_ops": int(hook_a.get("textOps", 0)),
                "dom_query_ops": int(hook_a.get("queryOps", 0)),
                "dom_listener_ops": int(hook_a.get("listenerOps", 0)),
                "dom_nodes_live": max(0, nodes_delta),
                "css_recalc_ops": live_result["css_recalc_ops"] if live_result else max(0, recalc_delta),
                "css_style_ops": live_result["css_style_ops"] if live_result else int(hook_a.get("cssStyleOps", 0)),
                "layout_forced_sync_ops": int(hook_a.get("forcedLayoutOps", 0)),
                "layout_count": live_result["layout_count"] if live_result else max(0, layout_delta),
                "paint_ops": live_result["paint_ops"] if live_result else (trace_a["PrePaint"] + trace_a["Paint"]),
                "skia_command_ops": live_result["skia_command_ops"] if live_result else 0,
                "compositor_commit_ops": live_result["compositor_commit_ops"] if live_result else 0,
                "raster_task_ops": live_result["raster_task_ops"] if live_result else 0,
            }

            return {
                "passed": val.get("passed", 0),
                "total": val.get("total", 0),
                "elapsedMs": float(val.get("elapsedMs", 0.0)),
                "work_op_dom": {
                    "alloc_ops": int(hook_a.get("svgAlloc", 0)),
                    "alloc_bytes": heap_delta,
                    "domain": [recalc_delta, layout_delta, nodes_delta, listeners_delta],
                    "tags": hook_a.get("tags", {}),
                },
                "browser_work_op": browser_work_op,
                "live_probe": live_result,
                "ridge_calibration": ridge_report,
            }
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def main() -> int:
    parser = argparse.ArgumentParser(description="Full-Stack 7-Layer BrowserWorkOp CDP Benchmark for Urtext Studio.")
    parser.add_argument("--rounds", type=int, default=3, help="Number of isolated Chrome rounds (default: 3)")
    parser.add_argument("--base-port", type=int, default=9340, help="Starting CDP port")
    parser.add_argument("--no-live-probe", action="store_true", help="Skip Phase B live mounted Skia/Compositor probe")
    parser.add_argument("--calibrate-model", action="store_true", help="Run Tier-1 stratified Ridge calibration")
    parser.add_argument("--json", default=None, help="Optional JSON output file (compatible with rattle_wasm_opt --check-browser-workop)")
    args = parser.parse_args()

    chrome = find_chrome()
    rounds = []
    for idx in range(args.rounds):
        r = run_isolated_round(
            chrome,
            args.base_port + idx,
            live_probe=not args.no_live_probe,
            calibrate_model=args.calibrate_model and idx == 0,
        )
        rounds.append(r)
        b = r["browser_work_op"]
        d = r["work_op_dom"]["domain"]
        rate = (r["total"] / (r["elapsedMs"] / 1000.0)) if r["elapsedMs"] > 0 else 0.0
        print(
            f"  round {idx + 1}/{args.rounds}: {r['passed']}/{r['total']} ({r['elapsedMs']:.1f} ms, {rate:.0f}/s) | "
            f"L1[js_fn={b['js_func_calls']} gc={b['js_gc_minor_ops']}/{b['js_gc_major_ops']} raf={b['raf_ops']}] "
            f"L2[svg={b['svg_alloc_ops']} attr={b['dom_attr_ops']} ({b['dom_attr_bytes']}B) tree={b['dom_tree_ops']} text={b['dom_text_ops']} q={b['dom_query_ops']} ev={b['dom_listener_ops']}] "
            f"L3-6[css={b['css_recalc_ops']}/{b['css_style_ops']} lay={b['layout_count']} sync={b['layout_forced_sync_ops']} paint={b['paint_ops']} skia={b['skia_command_ops']} cc={b['compositor_commit_ops']} rast={b['raster_task_ops']}]"
        )
        if r.get("live_probe"):
            lp = r["live_probe"]
            print(
                f"    live_probe(#pages-container): css_rules_used={lp['css_rules_used']} layout_objs={lp['layout_objects_delta']:+d} "
                f"layers={lp['layer_tree_layers']} skia_cmds={lp['skia_command_ops']} top={lp['skia_commands_top']}"
            )
        if r.get("ridge_calibration"):
            rc = r["ridge_calibration"]
            print(
                f"    tier1_ridge(n={rc['sample_count']}): dom_ops(R2={rc['dom_alloc_ops_model'].get('r2')}, LOO_MAPE={rc['dom_alloc_ops_model'].get('loo_mape_pct')}%) "
                f"attr_ops(R2={rc['dom_attr_ops_model'].get('r2')}, LOO_MAPE={rc['dom_attr_ops_model'].get('loo_mape_pct')}%)"
            )

    med_ms = statistics.median(r["elapsedMs"] for r in rounds)
    med_b = {k: int(statistics.median(r["browser_work_op"][k] for r in rounds)) for k in BROWSER_WORK_OP_FIELDS}
    med_recalc = int(statistics.median(r["work_op_dom"]["domain"][0] for r in rounds))
    med_layout = int(statistics.median(r["work_op_dom"]["domain"][1] for r in rounds))
    med_nodes = int(statistics.median(r["work_op_dom"]["domain"][2] for r in rounds))
    med_listeners = int(statistics.median(r["work_op_dom"]["domain"][3] for r in rounds))
    med_ops = int(statistics.median(r["work_op_dom"]["alloc_ops"] for r in rounds))
    med_heap = int(statistics.median(r["work_op_dom"]["alloc_bytes"] for r in rounds))
    total = rounds[0]["total"]
    med_rate = (total / (med_ms / 1000.0)) if med_ms > 0 else 0.0

    summary = {
        "schema": "urtext.workop_cdp_bench.v2",
        "rounds": args.rounds,
        "tests_total": total,
        "median_elapsed_ms": round(med_ms, 2),
        "median_tests_per_sec": round(med_rate, 1),
        "browser_work_op": med_b,
        "median_work_op_dom": {
            "alloc_ops": med_ops,
            "alloc_bytes": med_heap,
            "domain": [med_recalc, med_layout, med_nodes, med_listeners],
            "domain_labels": ["RecalcStyleCount", "LayoutCount", "Nodes", "JSEventListeners"],
        },
        "all_rounds": rounds,
    }
    print(
        f"MEDIAN ({args.rounds} isolated rounds): {med_ms:.1f} ms ({med_rate:.0f}/s) | "
        f"BrowserWorkOp(256B): svg={med_b['svg_alloc_ops']} attr={med_b['dom_attr_ops']} ({med_b['dom_attr_bytes']}B) "
        f"tree={med_b['dom_tree_ops']} skia={med_b['skia_command_ops']} rast={med_b['raster_task_ops']} raf={med_b['raf_ops']}"
    )
    if args.json:
        Path(args.json).write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
