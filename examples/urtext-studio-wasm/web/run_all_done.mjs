#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Unified "ALL DONE" Parity Certification Runner for Urtext Studio (zero-Python).
// Runs Node.js (.mjs) and pure Rust (omr-tools) verification gates and emits `parity_report.json`.

import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..", "..");
const INDEX_HTML = path.join(__dirname, "index.html");
const PARITY_MATRIX = path.join(__dirname, "parity_matrix.json");
const REPORT_PATH = path.join(__dirname, "parity_report.json");
const OMR_TOOLS_DIR = path.resolve(__dirname, "..", "omr-tools");

function runStep(name, cmd, args, cwd = REPO_ROOT) {
  console.log(`\n--- [${name}] Running: ${cmd} ${args.join(" ")} ---`);
  const t0 = performance.now();
  const res = spawnSync(cmd, args, { cwd, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  const dt = Number(((performance.now() - t0) / 1000).toFixed(2));
  const combined = `${res.stdout || ""}\n${res.stderr || ""}`.trim();
  const lines = combined ? combined.split(/\r?\n/) : [];
  for (const line of lines.slice(-14)) console.log(`  ${line}`);
  return {
    gate: name,
    ok: res.status === 0,
    returncode: res.status ?? 1,
    duration_s: dt,
    summary_lines: lines.slice(-8),
  };
}

function runStaticGate() {
  const t0 = performance.now();
  const issues = [];
  const rafRe = new RegExp("\\b" + "requestAnimation" + "Frame" + "\\b|\\b" + "cancelAnimation" + "Frame" + "\\b|\\b" + "redraw" + "Raf" + "\\b");

  let rafOk = true;
  function scanRafDir(dir) {
    for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) {
        if (ent.name === "node_modules" || ent.name === "dual_suite") continue;
        scanRafDir(full);
      } else if (ent.name.endsWith(".html") || ent.name.endsWith(".js") || ent.name.endsWith(".mjs")) {
        const txt = fs.readFileSync(full, "utf8");
        if (rafRe.test(txt)) {
          rafOk = false;
          issues.push(`Forbidden rAF found in ${path.relative(__dirname, full)}`);
        }
      }
    }
  }
  scanRafDir(__dirname);

  const src = fs.readFileSync(INDEX_HTML, "utf8");
  const scripts = [...src.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  const tmpFile = path.join(os.tmpdir(), `urtext_syntax_${process.pid}.mjs`);
  fs.writeFileSync(tmpFile, scripts.join("\n"), "utf8");
  const nodeRes = spawnSync("node", ["--check", tmpFile], { encoding: "utf8" });
  fs.rmSync(tmpFile, { force: true });
  if (nodeRes.status !== 0) issues.push(`JS syntax error: ${(nodeRes.stderr || "").trim()}`);

  const missingAttr = fs
    .readdirSync(__dirname)
    .filter((n) => n.endsWith(".mjs"))
    .sort()
    .filter((n) => !fs.readFileSync(path.join(__dirname, n), "utf8").includes("LicenseRef-DanielWhite-Mandatory-Attribution-1.0"));
  if (missingAttr.length > 0) issues.push(`Missing mandatory attribution header in: ${JSON.stringify(missingAttr)}`);

  const pm = JSON.parse(fs.readFileSync(PARITY_MATRIX, "utf8"));
  const cats = pm.categories || [];
  const uncovered = cats.filter((c) => c.status !== "covered" && c.status !== "out_of_scope").map((c) => c.domain);
  const coveredCount = cats.filter((c) => c.status === "covered").length;
  if (uncovered.length > 0) issues.push(`Uncovered parity_matrix domains: ${JSON.stringify(uncovered)}`);

  const dt = Number(((performance.now() - t0) / 1000).toFixed(2));
  const ok = issues.length === 0;
  console.log(`\n--- [Layer 1: Static, Zero-rAF, JS Syntax & Parity Matrix] ${ok ? "PASS" : "FAIL"} (${dt}s) ---`);
  console.log(
    `  Zero rAF: ${rafOk ? "OK" : "FAIL"} | JS Syntax: ${nodeRes.status === 0 ? "OK" : "FAIL"} | ` +
      `Parity Matrix Covered Domains: ${coveredCount} (${uncovered.length} uncovered)`
  );
  for (const iss of issues) console.log(`  FAIL: ${iss}`);
  return {
    gate: "layer1_static_and_matrix",
    ok,
    duration_s: dt,
    covered_domains: coveredCount,
    uncovered_domains: uncovered.length,
    issues,
  };
}

function ensureRustBin(name) {
  const outBin = path.join(os.tmpdir(), `urtext_${name}`);
  const srcRs = path.join(OMR_TOOLS_DIR, `${name}.rs`);
  const res = spawnSync("rustc", ["--edition", "2021", "-O", "-D", "warnings", srcRs, "-o", outBin], { stdio: "inherit" });
  if (res.status !== 0) {
    throw new Error(`rustc failed compiling ${name}.rs (exit ${res.status})`);
  }
  return outBin;
}

function main() {
  const argv = process.argv.slice(2);
  let shots = null;
  let fuzzCount = 150;
  let reportOut = path.join(os.tmpdir(), "urtext_parity_report.json");
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--shots" && argv[i + 1]) shots = argv[++i];
    else if (argv[i] === "--fuzz-count" && argv[i + 1]) fuzzCount = Number(argv[++i]);
    else if (argv[i] === "--out" && argv[i + 1]) reportOut = argv[++i];
  }

  const tStart = performance.now();
  const gates = [];

  gates.push(runStaticGate());
  gates.push(runStep("layer1b_html_manifest_sync_and_io", "node", [path.join(__dirname, "test_urtext_io_and_html_sync_anticheat.mjs")]));
  gates.push(runStep("layer1c_wasm_bridge_anticheat", "node", [path.join(__dirname, "test_wasm_bridge_anticheat.mjs")]));
  gates.push(runStep("layer1d_urtext_wasm_live_anticheat", "node", [path.join(__dirname, "test_urtext_wasm_live_anticheat.mjs")]));
  gates.push(runStep("layer1e_parser_anticheat", "node", [path.join(__dirname, "test_parser_anticheat.mjs")]));
  gates.push(runStep("layer1f_pixel_guard_anticheat", "node", [path.join(__dirname, "test_pixel_guard_anticheat.mjs")]));
  gates.push(runStep("layer1g_interchange_anticheat", "node", [path.join(__dirname, "test_interchange_anticheat.mjs")]));
  gates.push(runStep("layer1h_update_poller", "node", [path.join(__dirname, "test_update_poller.mjs")]));

  const cdpArgs = [path.join(__dirname, "run_audit_cdp.mjs")];
  if (shots) cdpArgs.push("--shots", shots);
  gates.push(runStep("layer2_cdp_200score_matrix", "node", cdpArgs));

  gates.push(
    runStep("layer3_anti_cheat_150fuzz_24meta", "node", [
      path.join(__dirname, "check_anti_cheat.mjs"),
      "--fuzz-count",
      String(fuzzCount),
    ])
  );
  gates.push(runStep("layer4_internal_logic_wasm_midi", "node", [path.join(__dirname, "run_internal_tests.mjs")]));
  gates.push(runStep("layer5_svg_visual_quality_bbox", "node", [path.join(__dirname, "check_visual_quality.mjs")]));
  gates.push(runStep("layer6_coverage_assertions", "node", [path.join(__dirname, "check_coverage_assertions.mjs")]));
  gates.push(runStep("layer7_dual_suite_svg_parity", "node", [path.join(__dirname, "compare_svg_engines.mjs")]));
  gates.push(runStep("layer8_wasm_sab_kernels", "node", [path.join(__dirname, "test_wasm_kernels.mjs")]));
  gates.push(runStep("layer9_coop_coep_server_pdf_and_browser", "node", [path.join(__dirname, "test_coop_coep_browser.mjs")]));
  gates.push(runStep("layer10_interactive_ui_lifecycle", "node", [path.join(__dirname, "test_interactive_ui.mjs")]));
  gates.push(runStep("layer11_pathological_edge_case_stress", "node", [path.join(__dirname, "test_edge_case_stress.mjs")]));
  gates.push(runStep("layer12_third_party_interchange_corpus", "node", [path.join(__dirname, "test_interchange_corpus.mjs")]));
  gates.push(runStep("layer13_blessed_png_ssim_regression", "node", [path.join(__dirname, "test_visual_regression_png.mjs")]));
  gates.push(runStep("layer14_synth_acoustic_metrology", "node", [path.join(__dirname, "test_synth_acoustics.mjs")], __dirname));

  const ledgerBin = ensureRustBin("check_lp226_ledger");
  gates.push(runStep("layer15_lp226_exact_ledger", ledgerBin, []));

  const diffOut = path.join(os.tmpdir(), "lilypond_diff_report.json");
  gates.push(
    runStep("layer16_lilypond_verovio_symbolic_diff", "node", [
      path.join(__dirname, "diff_lilypond_parity.mjs"),
      "--strict",
      "--out",
      diffOut,
    ])
  );
  gates.push(runStep("layer17_lp226_verbatim_svgs", "node", [path.join(__dirname, "verify_lp226_verbatim.mjs"), "--check"]));
  gates.push(runStep("layer18_native_lilypond_import", "node", [path.join(__dirname, "test_lilypond_import.mjs")]));

  let gitSha = "unknown";
  try {
    gitSha = execFileSync("git", ["rev-parse", "--short", "HEAD"], { cwd: __dirname, encoding: "utf8" }).trim();
  } catch {
    // ignore
  }

  const allOk = gates.every((g) => g.ok);
  const totalS = Number(((performance.now() - tStart) / 1000).toFixed(2));
  const report = {
    _attribution: {
      author: "Daniel White",
      handle: "1337farm",
      repository: "https://github.com/1337farm/rattle",
      branch: "feat/wasm-target",
      license: "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
      scope: "Layered work only; does not apply to preexisting base Rattle code (Apache-2.0).",
    },
    status: allOk ? "ALL_DONE" : "FAILED",
    timestamp_utc: new Date().toISOString(),
    git_head: gitSha,
    total_duration_s: totalS,
    all_gates_passed: allOk,
    gates,
  };
  fs.writeFileSync(reportOut, JSON.stringify(report, null, 2) + "\n", "utf8");

  console.log("\n" + "=".repeat(68));
  if (allOk) console.log(`=== ALL DONE: 100% PARITY GATES PASSED (${totalS}s, report: ${reportOut}) ===`);
  else {
    const failed = gates.filter((g) => !g.ok).map((g) => g.gate);
    console.log(`=== FAILED GATES: ${JSON.stringify(failed)} (${totalS}s) ===`);
  }
  console.log("=".repeat(68));
  process.exit(allOk ? 0 : 1);
}

main();
