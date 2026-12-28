#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// Zero-dependency Node.js port of diff_verbatim_intent.py.
// Semantic / musical-intent diff across all 101 lp226_verbatim/*.ly files.

import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));
const VERBATIM_DIR = path.join(WEB_DIR, "lp226_verbatim");
const OUT_JSON = path.join(WEB_DIR, "lp226_intent_diff.json");
const UrtextIO = require(path.join(WEB_DIR, "urtext_io.js"));

function findMatchingBrace(text, start) {
  let depth = 0;
  for (let i = start; i < text.length; i++) {
    const ch = text[i];
    if (ch === '"') {
      i++;
      while (i < text.length && text[i] !== '"') {
        if (text[i] === "\\") i++;
        i++;
      }
    } else if (ch === "{") depth++;
    else if (ch === "}") {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

function stripLyNonMusic(src) {
  let s = src.replace(/%\{[\s\S]*?%\}/g, " ").replace(/%[^\n]*/g, "");
  for (const kw of ["header", "layout", "paper", "midi"]) {
    while (true) {
      const m = new RegExp(`\\\\${kw}\\s*\\{`).exec(s);
      if (!m) break;
      const bStart = s.indexOf("{", m.index);
      const bEnd = findMatchingBrace(s, bStart);
      if (bEnd === -1) break;
      s = s.slice(0, m.index) + " " + s.slice(bEnd + 1);
    }
  }
  let out = "";
  for (let i = 0; i < s.length; i++) {
    if (s[i] === "#" && s[i + 1] === "(") {
      let depth = 1;
      i += 2;
      while (i < s.length && depth > 0) {
        if (s[i] === '"') {
          i++;
          while (i < s.length && s[i] !== '"') {
            if (s[i] === "\\") i++;
            i++;
          }
        } else if (s[i] === "(") depth++;
        else if (s[i] === ")") depth--;
        i++;
      }
      i--;
      out += " ";
    } else if (s[i] === '"') {
      i++;
      while (i < s.length && s[i] !== '"') {
        if (s[i] === "\\") i++;
        i++;
      }
      out += ' "" ';
    } else {
      out += s[i];
    }
  }
  s = out;
  while (true) {
    const m = /\\markup\s*(?:\\[a-zA-Z-]+\s*)?(?=\{|"")/.exec(s);
    if (!m) break;
    const pos = m.index + m[0].length;
    if (s[pos] === "{") {
      const bEnd = findMatchingBrace(s, pos);
      if (bEnd === -1) break;
      s = s.slice(0, m.index) + " " + s.slice(bEnd + 1);
    } else {
      s = s.slice(0, m.index) + " " + s.slice(pos + 2);
    }
  }
  for (const kw of ["lyricmode", "addlyrics", "lyrics", "figures", "figuremode"]) {
    while (true) {
      const m = new RegExp(`\\\\${kw}\\s*\\{`).exec(s);
      if (!m) break;
      const bStart = s.indexOf("{", m.index);
      const bEnd = findMatchingBrace(s, bStart);
      if (bEnd === -1) break;
      s = s.slice(0, m.index) + " " + s.slice(bEnd + 1);
    }
  }
  return s;
}

const DYN_RE = /\\(ppppp|pppp|ppp|pp|p|mp|mf|f|ff|fff|ffff|fffff|sfz|rfz|fp|sfp|sf|fz|rf|n)(?![a-zA-Z])/;
const HAIRPIN_RE = /\\[<>]/;
const REAL_SLUR_RE = /(?:^|[^\\#\w])[a-g](?:is|es)?[',]*(?:64|32|16|8|4|2|1)?\.{0,2}\s*(?:\\[a-zA-Z]+|[-^_][.!^>\-_])?\s*\(/;
const REAL_TIE_RE = /(?:[a-g](?:is|es)?[',]*|>)(?:64|32|16|8|4|2|1)?\.{0,2}\s*~/;
const TUPLET_RE = /\\(?:tuplet|times)\s+\d+\/\d+/;
const FERMATA_RE = /\\fermata(?![a-zA-Z])/;
const STAC_RE = /(?:-\.|\\staccato(?![a-zA-Z]))/;
const TEN_RE = /(?:[a-g](?:is|es)?[',]*(?:64|32|16|8|4|2|1)?\.{0,2}(?:-[.^_>-])*--|\\tenuto(?![a-zA-Z]))/;
const ACC_RE = /(?:[a-g](?:is|es)?[',]*(?:64|32|16|8|4|2|1)?\.{0,2}(?:-[.^_>-])*->|\\accent(?![a-zA-Z]))/;
const MARC_RE = /(?:-\^|\\marcato(?![a-zA-Z]))/;
const TRILL_RE = /\\trill(?![a-zA-Z])/;

function extractLyIntent(rawLy) {
  const m = stripLyNonMusic(rawLy);
  return {
    dyn: DYN_RE.test(m), hairpin: HAIRPIN_RE.test(m), slur: REAL_SLUR_RE.test(m),
    tie: REAL_TIE_RE.test(m), tuplet: TUPLET_RE.test(m), ferm: FERMATA_RE.test(m),
    stac: STAC_RE.test(m), ten: TEN_RE.test(m), acc: ACC_RE.test(m), marc: MARC_RE.test(m), trill: TRILL_RE.test(m),
  };
}

function extractDslIntent(dsl) {
  const body = dsl.split(/\r?\n/).filter((ln) => !/^(title|subtitle|composer|time|key|clef|tempo|trans|part):/.test(ln.trim())).join("\n");
  return {
    dyn: /@(ppp|pp|p|mp|mf|f|ff|fff|sfz|rfz|fp|sfp|n)(?=\s|$)/.test(body),
    hairpin: /@[<>](?=\s|$)/.test(body),
    slur: body.includes("(") && body.includes(")"),
    tie: /[A-Ga-g][#b]?\d:\d+\.{0,2}(?:![a-z]+)?~|\]\s*:\d+\.{0,2}(?:![a-z]+)?~/.test(body),
    tuplet: body.includes("@tup:"),
    ferm: body.includes("!ferm"),
    stac: body.includes("!stac"),
    ten: body.includes("!ten"),
    acc: body.includes("!acc"),
    marc: body.includes("!marc"),
    trill: body.includes("!tr"),
  };
}

function inspectLpSvg(svgPath) {
  if (!fs.existsSync(svgPath)) return { exists: false };
  const txt = fs.readFileSync(svgPath, "utf8");
  return {
    exists: true,
    bytes: txt.length,
    paths: (txt.match(/<path\b/g) || []).length,
    lines: (txt.match(/<line\b/g) || []).length,
    texts: (txt.match(/<text\b/g) || []).length,
    non_finite: /\b(?:NaN|Infinity|-Infinity)\b/.test(txt),
  };
}

function main() {
  const t0 = Date.now();
  const lyFiles = fs.existsSync(VERBATIM_DIR) ? fs.readdirSync(VERBATIM_DIR).filter((f) => f.endsWith(".ly")).sort() : [];
  if (lyFiles.length === 0) {
    console.error("No lp226_verbatim/*.ly files found");
    process.exit(1);
  }
  const features = ["dyn", "hairpin", "slur", "tie", "tuplet", "ferm", "stac", "ten", "acc", "marc", "trill"];
  const gapCounts = {};
  const featPresent = {};
  const featMatched = {};
  for (const f of features) { featPresent[f] = 0; featMatched[f] = 0; }
  const rows = [];
  let fullIntent = 0, lpSvgOk = 0;

  for (const name of lyFiles) {
    const p = path.join(VERBATIM_DIR, name);
    const stem = path.basename(name, ".ly");
    const raw = fs.readFileSync(p, "utf8");
    const srcIntent = extractLyIntent(raw);
    let imp;
    try {
      const res = UrtextIO.importLilyPondDetailed(raw);
      imp = { ok: true, dsl: res.dsl || "" };
    } catch (e) {
      imp = { ok: false, dsl: "", error: String(e) };
    }
    const dslIntent = extractDslIntent(imp.dsl);
    const directSvg = path.join(VERBATIM_DIR, `${stem}.svg`);
    const svgs = fs.existsSync(directSvg)
      ? [directSvg]
      : fs.readdirSync(VERBATIM_DIR).filter((f) => f.startsWith(`${stem}-`) && f.endsWith(".svg")).sort().map((f) => path.join(VERBATIM_DIR, f));
    const pages = svgs.map(inspectLpSvg);
    const lpValid = pages.length > 0 && pages.every((pg) => pg.exists && !pg.non_finite);
    if (lpValid) lpSvgOk++;

    const missing = [];
    for (const f of features) {
      if (srcIntent[f]) {
        featPresent[f]++;
        if (dslIntent[f]) featMatched[f]++;
        else { missing.push(f); gapCounts[f] = (gapCounts[f] || 0) + 1; }
      }
    }
    if (missing.length === 0 && imp.ok) fullIntent++;
    rows.push({ file: name, import_ok: imp.ok, lp_svg_ok: lpValid, lp_svg_pages: pages.length, missing });
  }

  const elapsed = Number(((Date.now() - t0) / 1000).toFixed(2));
  const report = {
    total_files: lyFiles.length,
    full_intent_matches: fullIntent,
    gap_files: lyFiles.length - fullIntent,
    lp_svg_ok: lpSvgOk,
    feature_rates: Object.fromEntries(features.filter((f) => featPresent[f] > 0).map((f) => [f, { matched: featMatched[f], present: featPresent[f] }])),
    gap_counts: gapCounts,
    gaps: rows.filter((r) => r.missing.length > 0 || !r.import_ok),
    elapsed_s: elapsed,
  };
  fs.writeFileSync(OUT_JSON, JSON.stringify(report, null, 2) + "\n", "utf8");
  console.log(`LP226 VERBATIM INTENT DIFF: ${fullIntent}/${lyFiles.length} full-intent | gaps=${lyFiles.length - fullIntent} | lp_svg_ok=${lpSvgOk}/${lyFiles.length} | ${elapsed}s`);
  for (const f of features) {
    if (featPresent[f] > 0) console.log(`  ${f.padEnd(8)}: ${String(featMatched[f]).padStart(2)}/${String(featPresent[f]).padStart(2)}`);
  }
}

main();
