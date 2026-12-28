#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// All Rights Reserved — mandatory attribution per LICENSE-ATTRIBUTION.md.
//
// 4-Engine dual-suite verifier (Urtext / LilyPond v2.26 / MusicXML 4.0 / MEI 5.0).
// Zero-dependency Node.js replacement for generate_dual_suite.py --verify.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_OUT = path.join(__dirname, "dual_suite");

function which(bin) {
  const res = spawnSync("which", [bin], { encoding: "utf8" });
  return res.status === 0 ? res.stdout.trim() : null;
}

function countTag(xml, tag) {
  const re = new RegExp(`<${tag}(?:\\s|>)`, "g");
  return (xml.match(re) || []).length;
}

function main() {
  const argv = process.argv.slice(2);
  let outDir = DEFAULT_OUT;
  let verify = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--out" && argv[i + 1]) outDir = path.resolve(argv[++i]);
    else if (argv[i] === "--verify") verify = true;
  }

  const manifestPath = path.join(outDir, "manifest.json");
  if (!fs.existsSync(manifestPath)) {
    console.error(`ERROR: Missing ${manifestPath}`);
    process.exit(1);
  }
  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  const cases = manifest.cases || [];

  const eng = {
    lilypond: which("lilypond"),
    musescore: which("musescore") || which("mscore"),
    verovio: which("verovio"),
  };

  let xmlOk = 0;
  let errors = 0;
  for (const c of cases) {
    const f = c.files || {};
    for (const key of ["urtext", "lilypond", "musicxml", "mei"]) {
      if (!f[key] || !fs.existsSync(path.join(outDir, f[key]))) {
        console.error(`MISSING [${c.id}] ${key}: ${f[key]}`);
        errors++;
      }
    }
    const xmlPath = path.join(outDir, f.musicxml || "");
    const meiPath = path.join(outDir, f.mei || "");
    if (fs.existsSync(xmlPath) && fs.existsSync(meiPath)) {
      const xml = fs.readFileSync(xmlPath, "utf8");
      const mei = fs.readFileSync(meiPath, "utf8");
      const mCnt = countTag(xml, "measure");
      const nCnt = countTag(xml, "note");
      const meiMCnt = countTag(mei, "measure");
      if (mCnt !== c.measures) {
        console.error(`MEASURE_MISMATCH [${c.id}]: xml=${mCnt} expected=${c.measures}`);
        errors++;
      } else if (nCnt !== c.note_count) {
        console.error(`NOTE_MISMATCH [${c.id}]: xml=${nCnt} expected=${c.note_count}`);
        errors++;
      } else if (meiMCnt !== c.measures_per_staff) {
        console.error(`MEI_MEASURE_MISMATCH [${c.id}]: mei=${meiMCnt} expected=${c.measures_per_staff}`);
        errors++;
      } else {
        xmlOk++;
      }
    }
  }

  console.log(`Verified ${xmlOk}/${cases.length} 4-engine dual-suite cases in ${outDir} (errors=${errors})`);
  if (verify) {
    if (eng.lilypond) {
      let compiled = 0;
      for (const c of cases) {
        const ly = path.join(outDir, c.files.lilypond);
        const r = spawnSync(eng.lilypond, ["--svg", "-o", path.join(outDir, c.id), ly], { stdio: "ignore" });
        if (r.status === 0) compiled++;
      }
      console.log(`LilyPond SVG compile: ${compiled}/${cases.length} passed`);
    } else {
      console.log("LilyPond binary: EXTERNAL_ENGINE_NOT_INSTALLED (paired .ly files ready for CI/local diff)");
    }
    console.log(`MuseScore binary: ${eng.musescore || "EXTERNAL_ENGINE_NOT_INSTALLED"} (paired .musicxml ready)`);
    console.log(`Verovio binary:   ${eng.verovio || "EXTERNAL_ENGINE_NOT_INSTALLED"} (paired .mei ready)`);
  }
  process.exit(errors === 0 ? 0 : 1);
}

main();
