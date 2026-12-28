#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
//
// Zero-dependency Node.js port of verify_lp226_verbatim.py.
// Offline SHA-256 & SVG validity verifier for 101 verbatim upstream LilyPond v2.26 SVGs.

import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const WEB_DIR = path.dirname(fileURLToPath(import.meta.url));
const MANIFEST_PATH = path.join(WEB_DIR, "lp226_manifest.json");
const LEDGER_PATH = path.join(WEB_DIR, "lp226_ledger.json");
const VERBATIM_DIR = path.join(WEB_DIR, "lp226_verbatim");
const REPORT_PATH = path.join(WEB_DIR, "lp226_verbatim_svg_report.json");
const USER_AGENT = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)";

const VERBATIM_COHORT = [
  "accidental-cautionary.ly", "accidental-clef-change.ly", "arpeggio-collision.ly", "articulation-snappizzicato.ly",
  "beam-auto.ly", "beam-beat-grouping.ly", "breathing-sign.ly", "chord-changes.ly", "chord-dots.ly",
  "clef-change-at-end.ly", "clef-ottava.ly", "clefs.ly", "cue-clef-transposition.ly", "dot-column-note-collision.ly",
  "dot-column-rest-collision.ly", "dynamics-glyphs.ly", "dynamics-line.ly", "fermata-rest-position.ly",
  "figured-bass-alteration.ly", "fingering-adjacent-note-chord.ly", "grace-bar-line.ly", "hairpin-to-barline.ly",
  "key-clefs.ly", "ottava.ly", "rest-collision.ly", "slur-clef.ly", "tie-single.ly", "tuplet-beam.ly",
  "accidental-collision.ly", "accidental-double.ly", "accidental-ledger.ly", "accidental-octave.ly",
  "accidental-placement.ly", "accidental-quarter.ly", "accidental-single-double.ly", "accidental.ly",
  "arpeggio.ly", "beam-center-slope.ly", "beam-concave.ly", "beam-cross-staff.ly", "beam-feather.ly",
  "beam-rest.ly", "chord-name-major7.ly", "chord-name-minor.ly", "chord-tremolo.ly", "cue-clef.ly",
  "fingering.ly", "glissando.ly", "clef-transposition-placement.ly", "collision-merge-differently-headed.ly",
  "figured-bass-durations.ly", "figured-bass.ly", "glissando-accidental.ly", "glissando-no-break.ly",
  "grace-beam.ly", "grace-multiple.ly", "harp-pedals.ly", "instrument-name.ly", "key-signature-cancellation.ly",
  "key-signature-left-edge.ly", "key-signature-space.ly", "laissez-vibrer-chords.ly", "lyric-combine.ly",
  "multi-measure-rest-center.ly", "multi-measure-rest-reminder.ly", "multi-measure-rest-standard.ly",
  "multi-measure-rest.ly", "note-head-chord.ly", "note-head-harmonic-whole.ly", "note-head-harmonic.ly",
  "note-head-style.ly", "ottava-broken.ly", "pedal-bracket.ly", "pedal-end.ly", "pedal-ped.ly",
  "rehearsal-mark-align.ly", "rehearsal-mark-letter.ly", "rehearsal-mark-number.ly", "repeat-ds-al-coda.ly",
  "repeat-percent.ly", "repeat-segno-in-volta-end.ly", "repeat-tie.ly", "repeat-volta.ly",
  "rest-note-collision.ly", "rest-polyphonic.ly", "rest.ly", "rhythmic-staff.ly", "script-collision.ly",
  "slur-grace.ly", "stem-direction.ly", "stem-tremolo.ly", "system-start-bracket.ly", "tie-chord.ly",
  "time-signature-c.ly", "time-signature-midmeasure.ly", "trill-spanner-auto-stop.ly", "trill-spanner.ly",
  "tuplet-bracket-avoid-scripts.ly", "tuplet-bracket-direction.ly", "tuplet-nest.ly", "volta-multi-staff.ly",
];

function sha256Bytes(buf) {
  return crypto.createHash("sha256").update(buf).digest("hex");
}

function parseSvgMetrics(svgText) {
  const vbMatch = svgText.match(/\bviewBox\s*=\s*["']([^"']*)["']/i);
  const vb = vbMatch ? vbMatch[1].trim() : "";
  const parts = vb ? vb.split(/[\s,]+/).filter(Boolean).map(Number) : [];
  const vbW = parts.length === 4 ? parts[2] : 0.0;
  const vbH = parts.length === 4 ? parts[3] : 0.0;
  const counts = { path: 0, line: 0, rect: 0, circle: 0, ellipse: 0, text: 0, polygon: 0, g: 0 };
  const tagRx = /<([a-zA-Z0-9_:-]+)(?=[\s/>])/g;
  let m;
  while ((m = tagRx.exec(svgText)) !== null) {
    const raw = m[1];
    const tag = raw.includes(":") ? raw.split(":").pop() : raw;
    if (Object.prototype.hasOwnProperty.call(counts, tag)) counts[tag]++;
  }
  const totalDraw = counts.path + counts.line + counts.rect + counts.circle + counts.ellipse + counts.text + counts.polygon;
  return {
    viewBox: vb,
    viewBox_width: Number(vbW.toFixed(2)),
    viewBox_height: Number(vbH.toFixed(2)),
    aspect_ratio: vbH > 0 ? Number((vbW / vbH).toFixed(4)) : 0.0,
    primitives: counts,
    draw_primitives: totalDraw,
    bytes: Buffer.byteLength(svgText, "utf8"),
  };
}

function findLilypond() {
  for (const dir of (process.env.PATH || "").split(path.delimiter)) {
    const p = path.join(dir, "lilypond");
    if (fs.existsSync(p)) return p;
  }
  const localLp = path.join(os.homedir(), ".local", "bin", "lilypond");
  return fs.existsSync(localLp) ? localLp : null;
}

function checkOffline() {
  if (!fs.existsSync(REPORT_PATH)) {
    console.error(`ERROR: Missing ${path.basename(REPORT_PATH)}; run --fetch-and-compile first.`);
    return 1;
  }
  const report = JSON.parse(fs.readFileSync(REPORT_PATH, "utf8"));
  const entries = report.entries || [];
  if (entries.length === 0) {
    console.error("ERROR: Verbatim report has 0 entries.");
    return 1;
  }
  const errors = [];
  let okCount = 0;
  for (const rec of entries) {
    const name = rec.file;
    if (!rec.compile_ok) { errors.push(`${name}: compile_ok is False`); continue; }
    const lyPath = path.join(VERBATIM_DIR, name);
    const svgPath = path.join(VERBATIM_DIR, rec.svg_file);
    if (!fs.existsSync(lyPath)) { errors.push(`${name}: missing .ly file`); continue; }
    if (!fs.existsSync(svgPath)) { errors.push(`${name}: missing .svg file ${rec.svg_file}`); continue; }
    if (sha256Bytes(fs.readFileSync(lyPath)) !== rec.ly_sha256) { errors.push(`${name}: .ly SHA-256 mismatch`); continue; }
    const svgBytes = fs.readFileSync(svgPath);
    if (sha256Bytes(svgBytes) !== rec.svg_sha256) { errors.push(`${name}: .svg SHA-256 mismatch`); continue; }
    const metrics = parseSvgMetrics(svgBytes.toString("utf8"));
    if (metrics.draw_primitives <= 0 || !metrics.viewBox) { errors.push(`${name}: empty/invalid SVG metrics`); continue; }
    okCount++;
  }
  console.log(`=== LP226 VERBATIM SVG CHECK: ${okCount}/${entries.length} passed (${errors.length} errors) ===`);
  for (const e of errors.slice(0, 15)) console.log(`  FAIL: ${e}`);
  return errors.length === 0 ? 0 : 1;
}

async function fetchAndCompile(promoteLedger) {
  const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8"));
  const ledger = JSON.parse(fs.readFileSync(LEDGER_PATH, "utf8"));
  const commit = manifest.upstream_commit;
  const subtree = manifest.subtree;
  const lpBin = findLilypond();
  if (!lpBin) {
    console.error("ERROR: lilypond binary not found on PATH or ~/.local/bin/lilypond");
    return 1;
  }
  const lpVer = execFileSync(lpBin, ["--version"], { encoding: "utf8" }).split(/\r?\n/)[0].trim();
  fs.mkdirSync(VERBATIM_DIR, { recursive: true });
  const records = [];
  let okCount = 0;
  for (const name of VERBATIM_COHORT) {
    const entry = ledger.entries?.[name];
    if (!entry || entry.status !== "mapped") {
      console.log(`SKIP ${name}: not status=mapped in ledger`);
      continue;
    }
    const url = `https://raw.githubusercontent.com/lilypond/lilypond/${commit}/${subtree}/${name}`;
    const lyPath = path.join(VERBATIM_DIR, name);
    let lyBytes;
    if (!fs.existsSync(lyPath)) {
      const resp = await fetch(url, { headers: { "User-Agent": USER_AGENT }, signal: AbortSignal.timeout(20000) });
      if (!resp.ok) throw new Error(`HTTP ${resp.status} fetching ${url}`);
      lyBytes = Buffer.from(await resp.arrayBuffer());
      fs.writeFileSync(lyPath, lyBytes);
    } else {
      lyBytes = fs.readFileSync(lyPath);
    }
    const stem = path.basename(name, ".ly");
    const outPrefix = path.join(VERBATIM_DIR, stem);
    let svgPath = path.join(VERBATIM_DIR, `${stem}.svg`);
    if (!fs.existsSync(svgPath) && fs.existsSync(path.join(VERBATIM_DIR, `${stem}-1.svg`))) {
      svgPath = path.join(VERBATIM_DIR, `${stem}-1.svg`);
    }
    let rc = 0;
    let errTail = [];
    if (!fs.existsSync(svgPath)) {
      try {
        execFileSync(lpBin, ["--svg", "-o", outPrefix, lyPath], { encoding: "utf8", timeout: 30000, stdio: "pipe" });
      } catch (err) {
        rc = err.status || 1;
        errTail = String(err.stderr || err.stdout || err.message).trim().split(/\r?\n/).slice(-3);
      }
      svgPath = path.join(VERBATIM_DIR, `${stem}.svg`);
      if (!fs.existsSync(svgPath) && fs.existsSync(path.join(VERBATIM_DIR, `${stem}-1.svg`))) {
        svgPath = path.join(VERBATIM_DIR, `${stem}-1.svg`);
      }
    }
    const compileOk = rc === 0 && fs.existsSync(svgPath);
    const rec = {
      file: name,
      upstream_url: url,
      ly_sha256: sha256Bytes(lyBytes),
      ly_bytes: lyBytes.length,
      urtext_tests: entry.tests || [],
      compile_ok: compileOk,
      lilypond_returncode: rc,
    };
    if (compileOk) {
      const svgBytes = fs.readFileSync(svgPath);
      const metrics = parseSvgMetrics(svgBytes.toString("utf8"));
      rec.svg_file = path.basename(svgPath);
      rec.svg_sha256 = sha256Bytes(svgBytes);
      rec.svg_metrics = metrics;
      okCount++;
      console.log(`  [OK]   ${name.padEnd(36)} -> ${rec.svg_file} (${metrics.bytes}B, prims=${metrics.draw_primitives})`);
    } else {
      rec.error_tail = errTail;
      console.log(`  [FAIL] ${name.padEnd(36)} rc=${rc} ${JSON.stringify(errTail)}`);
    }
    records.push(rec);
  }
  const report = {
    _attribution: {
      author: "Daniel White",
      handle: "1337farm",
      repository: "https://github.com/1337farm/rattle",
      license: "LicenseRef-DanielWhite-Mandatory-Attribution-1.0",
      canonical_hub: "https://github.com/1337farm/licensing",
    },
    timestamp_utc: new Date().toISOString(),
    upstream_commit: commit,
    upstream_branch: manifest.upstream_branch,
    lilypond_version: lpVer,
    total_cohort: records.length,
    compiled_ok: okCount,
    entries: records,
  };
  fs.writeFileSync(REPORT_PATH, JSON.stringify(report, null, 2) + "\n", "utf8");
  console.log(`\nVerbatim LilyPond v2.26 SVG compile: ${okCount}/${records.length} passed -> ${path.basename(REPORT_PATH)}`);
  if (promoteLedger) {
    const verified = new Set(records.filter((r) => r.compile_ok).map((r) => r.file));
    for (const [k, v] of Object.entries(ledger.entries)) {
      v.verified_svg = verified.has(k) && v.status === "mapped";
    }
    ledger.counts.verified_svg = Object.values(ledger.entries).filter((v) => v.verified_svg).length;
    fs.writeFileSync(LEDGER_PATH, JSON.stringify(ledger, null, 2) + "\n", "utf8");
    console.log(`Promoted lp226_ledger.json counts.verified_svg = ${ledger.counts.verified_svg}`);
  }
  return okCount === records.length && records.length > 0 ? 0 : 1;
}

const args = process.argv.slice(2);
if (args.includes("--fetch-and-compile")) {
  fetchAndCompile(args.includes("--promote-ledger")).then((c) => process.exit(c)).catch((e) => {
    console.error(e);
    process.exit(1);
  });
} else if (args.includes("--check")) {
  process.exit(checkOffline());
} else {
  console.error("Usage: verify_lp226_verbatim.mjs --check | --fetch-and-compile [--promote-ledger]");
  process.exit(1);
}
