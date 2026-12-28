#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Canonical licensing hub: https://github.com/1337farm/licensing
//
// Zero-dependency Node.js port of diff_lilypond_parity.py.
// Compare and diff Urtext Studio SVGs against GNU LilyPond v2.26 (and cached Verovio SVGs)
// plus symbolic MusicXML 4.0 / MEI 5.0 parity checks.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));
const DUAL_SUITE_DIR = path.join(WEB_DIR, "dual_suite");
const MANIFEST_PATH = path.join(DUAL_SUITE_DIR, "manifest.json");
const COMPARE_SCRIPT = path.join(WEB_DIR, "compare_svg_engines.mjs");
const PRIMITIVE_TAGS = ["path", "line", "rect", "circle", "ellipse", "text", "polygon"];

const CLEF_EXPECT = {
  treble: ["G", "2"],
  bass: ["F", "4"],
  alto: ["C", "3"],
  tenor: ["C", "4"],
  mezzo: ["C", "2"],
  baritone: ["C", "5"],
};
const KEY_FIFTHS_EXPECT = { C: 0, G: 1, D: 2, A: 3, E: 4, F: -1, Bb: -2, Eb: -3 };

function parseSvgMetrics(svgPath) {
  if (!fs.existsSync(svgPath)) return null;
  const raw = fs.readFileSync(svgPath, "utf8");
  if (!raw.includes("<svg")) return { error: "xml_parse_error", bytes: raw.length };
  const vbMatch = raw.match(/\bviewBox\s*=\s*["']([^"']*)["']/i);
  const nums = vbMatch ? vbMatch[1].trim().split(/[\s,]+/).filter(Boolean).map(Number) : [];
  let w = 0, h = 0;
  if (nums.length === 4 && nums[3] > 0) {
    w = nums[2];
    h = nums[3];
  } else {
    const wm = raw.match(/\bwidth\s*=\s*["']([^"']*)["']/i);
    const hm = raw.match(/\bheight\s*=\s*["']([^"']*)["']/i);
    w = wm ? Number(wm[1].replace(/[^0-9.]/g, "")) || 0 : 0;
    h = hm ? Number(hm[1].replace(/[^0-9.]/g, "")) || 0 : 0;
  }
  const ar = h > 0 ? Number((w / h).toFixed(4)) : 0.0;
  const counts = {};
  for (const t of PRIMITIVE_TAGS) counts[t] = 0;
  const rx = /<([a-zA-Z0-9_:-]+)(?=[\s/>])/g;
  let m;
  while ((m = rx.exec(raw)) !== null) {
    const tag = m[1].includes(":") ? m[1].split(":").pop() : m[1];
    if (Object.prototype.hasOwnProperty.call(counts, tag)) counts[tag]++;
  }
  return {
    bytes: raw.length,
    viewBox_w: Number(w.toFixed(2)),
    viewBox_h: Number(h.toFixed(2)),
    aspect_ratio: ar,
    primitives: counts,
    total_primitives: Object.values(counts).reduce((a, b) => a + b, 0),
  };
}

function meiKeysigToFifths(ks) {
  if (!ks) return null;
  if (ks === "0") return 0;
  if (ks.endsWith("s") && /^\d+$/.test(ks.slice(0, -1))) return Number(ks.slice(0, -1));
  if (ks.endsWith("f") && /^\d+$/.test(ks.slice(0, -1))) return -Number(ks.slice(0, -1));
  return null;
}

function firstTagText(xml, tag) {
  const m = xml.match(new RegExp(`<${tag}(?:\\s[^>]*)?>([^<]*)</${tag}>`));
  return m ? m[1].trim() : null;
}

function checkSymbolicParity(c) {
  const mxmlPath = path.join(DUAL_SUITE_DIR, c.files.musicxml);
  const meiPath = path.join(DUAL_SUITE_DIR, c.files.mei);
  const expClef = CLEF_EXPECT[c.clef] || null;
  const expFifths = Object.prototype.hasOwnProperty.call(KEY_FIFTHS_EXPECT, c.key) ? KEY_FIFTHS_EXPECT[c.key] : null;
  const expTime = c.time || "";
  const res = {
    expected_measures: c.measures,
    expected_measures_per_staff: c.measures_per_staff,
    expected_notes: c.note_count,
    expected_clef: expClef,
    expected_fifths: expFifths,
    expected_time: expTime,
    musicxml_ok: false,
    mei_ok: false,
  };
  if (fs.existsSync(mxmlPath)) {
    const xml = fs.readFileSync(mxmlPath, "utf8");
    const mxmlM = (xml.match(/<measure\b/g) || []).length;
    const mxmlN = (xml.match(/<note\b/g) || []).length;
    const clefBlock = xml.match(/<clef\b[^>]*>([\s\S]*?)<\/clef>/);
    const mxmlClef = clefBlock ? [firstTagText(clefBlock[1], "sign"), firstTagText(clefBlock[1], "line")] : null;
    const fifthsTxt = firstTagText(xml, "fifths");
    const mxmlFifths = fifthsTxt !== null ? Number(fifthsTxt) : null;
    const beats = firstTagText(xml, "beats");
    const btype = firstTagText(xml, "beat-type");
    const mxmlTime = beats && btype ? `${beats}/${btype}` : null;
    Object.assign(res, { musicxml_measures: mxmlM, musicxml_notes: mxmlN, musicxml_clef: mxmlClef, musicxml_fifths: mxmlFifths, musicxml_time: mxmlTime });
    res.musicxml_ok =
      mxmlM === c.measures &&
      mxmlN === c.note_count &&
      (!expClef || (mxmlClef && mxmlClef[0] === expClef[0] && mxmlClef[1] === expClef[1])) &&
      (expFifths === null || mxmlFifths === expFifths) &&
      (!expTime || mxmlTime === expTime);
  }
  if (fs.existsSync(meiPath)) {
    const mei = fs.readFileSync(meiPath, "utf8");
    const meiM = (mei.match(/<measure\b/g) || []).length;
    const sd = mei.match(/<staffDef\b([^>]*)>/);
    const attr = (name) => {
      if (!sd) return null;
      const m = sd[1].match(new RegExp(`${name}="([^"]*)"`));
      return m ? m[1] : null;
    };
    const meiClef = sd ? [attr("clef.shape"), attr("clef.line")] : null;
    const meiFifths = sd ? meiKeysigToFifths(attr("keysig")) : null;
    const mc = attr("meter.count"), mu = attr("meter.unit");
    const meiTime = mc && mu ? `${mc}/${mu}` : null;
    Object.assign(res, { mei_measures: meiM, mei_clef: meiClef, mei_fifths: meiFifths, mei_time: meiTime });
    res.mei_ok =
      meiM === c.measures_per_staff &&
      (!expClef || (meiClef && meiClef[0] === expClef[0] && meiClef[1] === expClef[1])) &&
      (expFifths === null || meiFifths === expFifths) &&
      (!expTime || meiTime === expTime);
  }
  return res;
}

function main() {
  const argv = process.argv.slice(2);
  let onlyCase = null;
  let outPath = "/tmp/lilypond_diff_report.json";
  let maxArDelta = 1.5;
  let verbose = false;
  let strict = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--case" && argv[i + 1]) onlyCase = argv[++i];
    else if (argv[i] === "--out" && argv[i + 1]) outPath = argv[++i];
    else if (argv[i] === "--max-ar-delta" && argv[i + 1]) maxArDelta = Number(argv[++i]);
    else if (argv[i] === "--verbose") verbose = true;
    else if (argv[i] === "--strict") strict = true;
  }

  const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8"));
  let cases = manifest.cases || [];
  if (onlyCase) {
    cases = cases.filter((c) => c.id === onlyCase);
    if (cases.length === 0) {
      console.error(`ERROR: case '${onlyCase}' not found in ${MANIFEST_PATH}`);
      process.exit(2);
    }
  }

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_lp_diff_"));
  const urDir = path.join(tmpDir, "urtext");
  const diffJson = path.join(tmpDir, "svg_parity_diff.json");
  const rows = [];
  let warnings = 0, errors = 0, symbolicOkCount = 0;

  try {
    execFileSync(
      process.execPath,
      [
        COMPARE_SCRIPT,
        "--dual-suite-dir", DUAL_SUITE_DIR,
        "--lilypond-svg-dir", DUAL_SUITE_DIR,
        "--export-urtext-svg-dir", urDir,
        "--out", diffJson,
      ],
      { stdio: "pipe" }
    );

    for (const c of cases) {
      const cid = c.id;
      const ur = parseSvgMetrics(path.join(urDir, `${cid}.svg`));
      const lp = parseSvgMetrics(path.join(DUAL_SUITE_DIR, `${cid}.svg`));
      const vrv = parseSvgMetrics(path.join(WEB_DIR, "verovio_svgs", `${cid}.svg`));
      const sym = checkSymbolicParity(c);
      if (sym.musicxml_ok && sym.mei_ok) symbolicOkCount++;

      let status, arDelta = null, primDelta = null;
      if (!ur || ur.error) { status = "ERROR_URTEXT"; errors++; }
      else if (!sym.musicxml_ok || !sym.mei_ok) { status = "ERROR_SYMBOLIC"; errors++; }
      else if (!lp || lp.error) { status = "MISSING_LILYPOND"; warnings++; }
      else {
        arDelta = Number(Math.abs(ur.aspect_ratio - lp.aspect_ratio).toFixed(3));
        primDelta = ur.total_primitives - lp.total_primitives;
        if (arDelta > maxArDelta) { status = "WARN_AR_DELTA"; warnings++; }
        else status = "PASS";
      }
      rows.push({ id: cid, status, symbolic: sym, urtext: ur, lilypond: lp, verovio: vrv, ar_delta_vs_lilypond: arDelta, primitive_delta_vs_lilypond: primDelta });
    }
  } finally {
    try { fs.rmSync(tmpDir, { recursive: true, force: true }); } catch {}
  }

  const report = {
    cases_total: rows.length,
    passed: rows.filter((r) => r.status === "PASS").length,
    symbolic_ok: symbolicOkCount,
    warnings,
    errors,
    cases: rows,
  };
  fs.writeFileSync(outPath, JSON.stringify(report, null, 2) + "\n", "utf8");
  console.log(`=== URTEXT vs LILYPOND v2.26 DIFF (${rows.length} cases) ===`);
  console.log(`Symbolic MusicXML+MEI: ${symbolicOkCount}/${rows.length}`);
  if (verbose) {
    for (const r of rows) {
      console.log(`  ${r.id.padEnd(34)} ${r.status.padEnd(15)} ar_diff=${r.ar_delta_vs_lilypond ?? "n/a"}`);
    }
  }
  console.log(`Summary: passed=${report.passed} symbolic_ok=${symbolicOkCount}/${rows.length} warnings=${warnings} errors=${errors} -> ${outPath}`);
  if (errors > 0 || (strict && warnings > 0)) process.exit(1);
}

main();
