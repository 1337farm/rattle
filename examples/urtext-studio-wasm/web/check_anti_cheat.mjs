#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Canonical licensing hub: https://github.com/1337farm/licensing
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Anti-cheat & algorithmic integrity verifier for Urtext Studio.
// Zero-dependency Node.js port of check_anti_cheat.py reusing cdp_client.mjs.

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { SimpleCDP, findChrome, getWsUrl } from "./cdp_client.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const INDEX_HTML = path.join(__dirname, "index.html");

function makeRng(seed) {
  let state = seed >>> 0;
  return {
    random() {
      state = (state + 0x6d2b79f5) >>> 0;
      let t = Math.imul(state ^ (state >>> 15), 1 | state);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    },
    randint(lo, hi) {
      return lo + Math.floor(this.random() * (hi - lo + 1));
    },
    choice(arr) {
      return arr[Math.floor(this.random() * arr.length)];
    },
  };
}

function escapeRegExp(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function staticAudit() {
  const errors = [];
  const html = fs.readFileSync(INDEX_HTML, "utf8");

  for (const name of fs.readdirSync(__dirname).sort()) {
    if (name.endsWith(".html") || name.endsWith(".js") || name.endsWith(".mjs")) {
      const txt = fs.readFileSync(path.join(__dirname, name), "utf8");
      if (txt.includes("requestAnimation" + "Frame") || txt.includes("redraw" + "Raf")) {
        errors.push(`FORBIDDEN rAF in ${name}`);
      }
    }
  }

  const labStart = html.indexOf("const ENGRAVER_LAB_SCENARIOS = [");
  if (labStart === -1) {
    errors.push("Could not locate ENGRAVER_LAB_SCENARIOS in index.html");
    return [false, errors];
  }
  const labEnd = html.indexOf("\n  ];", labStart);
  if (labEnd === -1) {
    errors.push("Could not locate end of ENGRAVER_LAB_SCENARIOS");
    return [false, errors];
  }
  const labBlock = html.slice(labStart, labEnd);
  const scenarioIds = [...labBlock.matchAll(/id:\s*'([^']+)'/g)].map((m) => m[1]);
  const scenarioTitles = [...labBlock.matchAll(/title:\s*([^\n]+)/g)].map((m) => m[1]);
  if (scenarioIds.length < 50) {
    errors.push(`Unexpectedly few scenario IDs found: ${scenarioIds.length}`);
  }

  const scriptStart = html.indexOf("<script");
  let engineSlice = html.slice(scriptStart, labStart);
  const presetsStart = engineSlice.indexOf("const PRESETS =");
  if (presetsStart !== -1) {
    const presetsEnd = engineSlice.indexOf("];", presetsStart);
    if (presetsEnd !== -1) {
      engineSlice = engineSlice.slice(0, presetsStart) + engineSlice.slice(presetsEnd + 2);
    }
  }

  for (const sid of scenarioIds) {
    const pat = new RegExp(`['"\`]${escapeRegExp(sid)}['"\`]`, "g");
    const matches = engineSlice.match(pat);
    if (matches && matches.length > 0) {
      errors.push(`Engine references scenario ID '${sid}' (${matches.length}x) outside scenario table`);
    }
  }

  for (const rawTitle of scenarioTitles) {
    const t = rawTitle.trim();
    if (t.length >= 18 && engineSlice.includes(t)) {
      errors.push(`Engine references literal scenario title: ${JSON.stringify(t)}`);
    }
  }

  for (const kw of ["if (score.title ===", "if (scenarioId ===", "isTestMode", "MOCK_SVG"]) {
    if (engineSlice.includes(kw)) {
      errors.push(`Suspicious test-branching token in engine: ${JSON.stringify(kw)}`);
    }
  }

  console.log(
    `[STATIC] Checked ${scenarioIds.length} scenario IDs & ${scenarioTitles.length} titles ` +
      `against engine (${engineSlice.length.toLocaleString("en-US")} chars): ` +
      `${errors.length === 0 ? "PASS" : `FAIL (${errors.length} issues)`}`
  );
  return [errors.length === 0, errors];
}

function genPitch(rng, loOct, hiOct) {
  const note = rng.choice(["C", "D", "E", "F", "G", "A", "B"]);
  const acc = rng.choice(["", "", "", "#", "b"]);
  const octv = rng.randint(loOct, hiOct);
  return `${note}${acc}${octv}`;
}

function generateFuzzScore(rng, idx) {
  const key = rng.choice(["C", "G", "D", "F", "Bb"]);
  const grand = rng.random() < 0.55;
  const clef = grand ? "grand" : rng.choice(["treble", "bass", "alto"]);
  const [loO, hiO] = clef !== "bass" ? [4, 5] : [2, 3];

  const expect = {
    has_xstaff: false,
    has_feather_accel: false,
    has_feather_rit: false,
    has_ped_notch: false,
    has_trill: false,
    has_cresc: false,
    has_tuplet_3: false,
    has_lyric: false,
    has_chord_sym: false,
    min_notes: 0,
  };

  const lines = [
    `title: FuzzScore_${idx}_${rng.randint(1000, 9999)}`,
    `subtitle: Property-based anti-cheat test ${idx}`,
    "composer: Fuzzer",
    `instrument: ${grand ? "piano" : "violin"}`,
    `tempo: ${rng.randint(60, 144)}`,
    "time: 4/4",
    `key: ${key}`,
    `clef: ${clef}`,
    "V1:",
  ];

  const modes = [
    "quarter", "feather_accel", "feather_rit", "xstaff", "trill_cresc",
    "tuplets", "chords_brk", "microtonal_fb", "lyrics_bowing", "barre_xhead",
    "mmr_rest", "cue_gliss", "subdiv_32nd", "double_dot_tup5", "perc_stick_lv", "grid_harp_uc",
  ];
  const v1Bars = [];
  for (let b = 0; b < 2; b++) {
    const mode = rng.choice(modes);
    if (mode === "xstaff" && grand) {
      expect.has_xstaff = true;
      expect.min_notes += 8;
      v1Bars.push(
        `@xstaff:down ${genPitch(rng, 3, 3)}:8 ` +
          Array.from({ length: 7 }, () => `${genPitch(rng, 4, 5)}:8`).join(" ")
      );
    } else if (mode === "feather_accel") {
      expect.has_feather_accel = true;
      expect.min_notes += 8;
      v1Bars.push("@fbeam:accel " + Array.from({ length: 8 }, () => `${genPitch(rng, loO, hiO)}:8`).join(" "));
    } else if (mode === "feather_rit") {
      expect.has_feather_rit = true;
      expect.min_notes += 8;
      v1Bars.push("@fbeam:rit " + Array.from({ length: 8 }, () => `${genPitch(rng, loO, hiO)}:8`).join(" "));
    } else if (mode === "trill_cresc") {
      expect.has_trill = true;
      expect.has_cresc = true;
      expect.min_notes += 2;
      v1Bars.push(`@trill ${genPitch(rng, loO, hiO)}:2 @cresc ${genPitch(rng, loO, hiO)}:2 @trill* @endspan`);
    } else if (mode === "tuplets") {
      expect.has_tuplet_3 = true;
      expect.min_notes += 6;
      const t1 = Array.from({ length: 3 }, () => `${genPitch(rng, loO, hiO)}:8t`).join(" ");
      const t2 = Array.from({ length: 3 }, () => `${genPitch(rng, loO, hiO)}:8t`).join(" ");
      v1Bars.push(`${t1} ${t2} ${genPitch(rng, loO, hiO)}:2`);
    } else if (mode === "chords_brk") {
      expect.has_chord_sym = true;
      expect.min_notes += 2;
      const p1 = genPitch(rng, loO, loO);
      const p2 = genPitch(rng, hiO, hiO);
      v1Bars.push(`@ch:Cmaj7 [${p1},${p2}]:2!brk @ch:G7 [${p1},${p2}]:2!arp`);
    } else if (mode === "microtonal_fb") {
      expect.min_notes += 4;
      v1Bars.push(
        `@qt:sharp ${genPitch(rng, loO, hiO)}:4 @qt:flat ${genPitch(rng, loO, hiO)}:4 ` +
          `@fb:6/4 ${genPitch(rng, loO, hiO)}:4 @caut ${genPitch(rng, loO, hiO)}:4`
      );
    } else if (mode === "lyrics_bowing") {
      expect.has_lyric = true;
      expect.min_notes += 4;
      v1Bars.push(
        `@lyr:La ${genPitch(rng, loO, hiO)}:4!down @lyr:sol ${genPitch(rng, loO, hiO)}:4!up ` +
          `@lyr:fa ${genPitch(rng, loO, hiO)}:4!open @lyr:mi ${genPitch(rng, loO, hiO)}:4!plus`
      );
    } else if (mode === "barre_xhead") {
      expect.min_notes += 4;
      v1Bars.push(
        `@barre:CV ${genPitch(rng, loO, hiO)}:4!xhead ${genPitch(rng, loO, hiO)}:4!harm ` +
          `${genPitch(rng, loO, hiO)}:4!trem2 ${genPitch(rng, loO, hiO)}:4 @barre:end`
      );
    } else if (mode === "mmr_rest") {
      v1Bars.push(`@mmr:${rng.choice([4, 8, 12])} r:1`);
    } else if (mode === "cue_gliss") {
      expect.min_notes += 2;
      v1Bars.push(`@cue:Fl. ${genPitch(rng, loO, loO)}:2 @gliss ${genPitch(rng, hiO, hiO)}:2`);
    } else if (mode === "subdiv_32nd") {
      expect.min_notes += 11;
      v1Bars.push(
        Array.from({ length: 8 }, () => `${genPitch(rng, loO, hiO)}:32`).join(" ") +
          ` ${genPitch(rng, loO, hiO)}:4 ${genPitch(rng, loO, hiO)}:4 ${genPitch(rng, loO, hiO)}:4`
      );
    } else if (mode === "double_dot_tup5") {
      expect.min_notes += 7;
      v1Bars.push(
        `${genPitch(rng, loO, hiO)}:4.. ${genPitch(rng, loO, hiO)}:16 @tup:5:4 ` +
          Array.from({ length: 5 }, () => `${genPitch(rng, loO, hiO)}:16`).join(" ") +
          ` @tup:end ${genPitch(rng, loO, hiO)}:4`
      );
    } else if (mode === "perc_stick_lv") {
      expect.min_notes += 3;
      v1Bars.push(
        `@stk:R ${genPitch(rng, loO, hiO)}:4!tri @stk:L ${genPitch(rng, loO, hiO)}:4!rslash ${genPitch(rng, loO, hiO)}:2!lv`
      );
    } else if (mode === "grid_harp_uc") {
      expect.min_notes += 2;
      v1Bars.push(`@grid:C:x32010 @uc ${genPitch(rng, loO, hiO)}:2 @harp:000/0000 ${genPitch(rng, loO, hiO)}:2`);
    } else {
      expect.min_notes += 4;
      v1Bars.push(Array.from({ length: 4 }, () => `${genPitch(rng, loO, hiO)}:4`).join(" "));
    }
  }

  lines.push(v1Bars.join(" | ") + " ||");

  if (grand) {
    lines.push("V2:");
    if (idx % 2 === 0) {
      expect.has_ped_notch = true;
      expect.min_notes += 6;
      lines.push(
        `@pedline ${genPitch(rng, 2, 3)}:4 @pedchg ${genPitch(rng, 2, 3)}:4 ${genPitch(rng, 2, 3)}:2 | ` +
          `@pedchg ${genPitch(rng, 2, 3)}:4 ${genPitch(rng, 2, 3)}:2 ${genPitch(rng, 2, 3)}:4 @pedline* ||`
      );
    } else {
      expect.min_notes += 4;
      lines.push(
        `${genPitch(rng, 2, 3)}:2 ${genPitch(rng, 2, 3)}:2 | ${genPitch(rng, 2, 3)}:2 ${genPitch(rng, 2, 3)}:2 ||`
      );
    }
  }

  return [lines.join("\n"), expect];
}

async function renderDslAndInspect(cdp, dsl) {
  const dslJs = JSON.stringify(dsl);
  const expr = `(() => {
    const ta = document.getElementById('dsl-editor') || document.getElementById('dsl-input');
    if (!ta) return { ok: false, reason: 'no_dsl_textarea' };
    ta.value = ${dslJs};
    const btn = document.getElementById('btn-dsl-apply');
    if (!btn) return { ok: false, reason: 'no_btn_dsl_apply' };
    btn.click();
    const svgs = document.querySelectorAll('#score-viewport svg');
    if (!svgs.length) return { ok: false, reason: 'no_svg' };
    const badNum = [];
    const attrs = ['d', 'points', 'x', 'y', 'x1', 'y1', 'x2', 'y2', 'cx', 'cy', 'r', 'transform'];
    for (const s of svgs) {
      for (const el of s.querySelectorAll('*')) {
        for (const a of attrs) {
          const v = el.getAttribute(a);
          if (v && /(NaN|Infinity|undefined)/.test(v)) {
            badNum.push(el.tagName + '.' + a + '=' + v.slice(0, 60));
          }
        }
      }
    }
    let overflowCount = 0;
    for (const s of svgs) {
      const vb = (s.getAttribute('viewBox') || '').trim().split(/\\s+/).map(Number);
      if (vb.length === 4 && vb[2] > 0 && vb[3] > 0) {
        try {
          const bb = s.getBBox();
          if (bb.x < vb[0] - 1.5 || bb.y < vb[1] - 1.5 || (bb.x + bb.width) > (vb[0] + vb[2] + 1.5) || (bb.y + bb.height) > (vb[1] + vb[3] + 1.5)) {
            overflowCount++;
          }
        } catch (e) {}
      }
    }
    const allTexts = Array.from(document.querySelectorAll('#score-viewport svg text')).map(t => t.textContent);
    return {
      ok: true,
      svgCount: svgs.length,
      overflowCount,
      svgHtmlLen: Array.from(svgs).reduce((acc, s) => acc + s.outerHTML.length, 0),
      badNum: badNum.slice(0, 5),
      noteCount: document.querySelectorAll('#score-viewport svg [data-names]').length,
      xstaffBeams: document.querySelectorAll('#score-viewport svg polygon[data-beam-style="cross-staff"]').length,
      xstaffNotes: document.querySelectorAll('#score-viewport svg [data-xstaff="1"]').length,
      featherAccel: document.querySelectorAll('#score-viewport svg polygon[data-beam-style="feather-accel"]').length,
      featherRit: document.querySelectorAll('#score-viewport svg polygon[data-beam-style="feather-rit"]').length,
      pedNotches: document.querySelectorAll('#score-viewport svg path[data-ped-notches]').length,
      polygons: document.querySelectorAll('#score-viewport svg polygon').length,
      beamCount: document.querySelectorAll('#score-viewport svg polygon').length + Array.from(document.querySelectorAll('#score-viewport svg path[data-beam-count]')).reduce((a, p) => a + (parseInt(p.getAttribute('data-beam-count'), 10) || 0), 0),
      paths: document.querySelectorAll('#score-viewport svg path').length,
      lines: document.querySelectorAll('#score-viewport svg line').length,
      hasTr: allTexts.includes('tr'),
      hasCresc: allTexts.includes('cresc.'),
      hasPed: allTexts.includes('Ped.'),
      hasTuplet3: allTexts.includes('3'),
      hasLyricLa: allTexts.includes('La'),
      hasChordCmaj7: allTexts.includes('Cmaj7'),
      allTextsSet: Array.from(new Set(allTexts)),
    };
  })()`;
  return cdp.eval(expr);
}

function parseArgs(argv) {
  let seed = 13372026;
  let fuzzCount = 150;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--seed" && argv[i + 1]) seed = Number(argv[++i]);
    else if (argv[i] === "--fuzz-count" && argv[i + 1]) fuzzCount = Number(argv[++i]);
  }
  return { seed, fuzzCount };
}

async function main() {
  const { seed, fuzzCount } = parseArgs(process.argv.slice(2));
  const [okStatic, staticErrs] = staticAudit();
  if (!okStatic) {
    for (const e of staticErrs) console.log("  ERROR:", e);
    process.exit(1);
  }

  const chrome = findChrome();
  if (!chrome) throw new Error("No Chrome/Chromium binary found");
  const tmpProfile = fs.mkdtempSync(path.join(os.tmpdir(), "urtext_anticheat_"));
  const debugPort = 9300 + Math.floor(Math.random() * 500);
  const proc = spawn(
    chrome,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--disable-gpu",
      "--allow-file-access-from-files",
      "--disable-web-security",
      "--no-first-run",
      "--no-default-browser-check",
      `--remote-debugging-port=${debugPort}`,
      `--user-data-dir=${tmpProfile}`,
      "--window-size=1024,900",
      pathToFileURL(INDEX_HTML).href,
    ],
    { stdio: "ignore" }
  );

  let cdp = null;
  const failures = [];
  try {
    const wsUrl = await getWsUrl(debugPort, 12000);
    cdp = new SimpleCDP(wsUrl);
    await cdp.connect();
    await cdp.call("Runtime.enable");
    await cdp.call("Log.enable");

    for (let i = 0; i < 60; i++) {
      const ready = await cdp.eval("document.querySelectorAll('#score-viewport svg').length > 0");
      if (ready) break;
      await new Promise((r) => setTimeout(r, 100));
    }

    const rng = makeRng(seed);
    let fuzzPassed = 0;
    for (let i = 0; i < fuzzCount; i++) {
      const [dsl, exp] = generateFuzzScore(rng, i);
      const info = await renderDslAndInspect(cdp, dsl);
      const errs = [];
      if (!info || !info.ok) {
        errs.push(`render_fail=${info?.reason}`);
      } else {
        if (info.badNum.length) errs.push(`bad_svg_nums=${JSON.stringify(info.badNum)}`);
        if ((info.overflowCount || 0) > 0) errs.push(`svg_viewport_overflow=${info.overflowCount}`);
        if (info.noteCount < exp.min_notes) errs.push(`noteCount=${info.noteCount} < min_notes=${exp.min_notes}`);
        if (exp.has_xstaff && (info.xstaffBeams < 1 || info.xstaffNotes < 1)) {
          errs.push(`xstaff_missing beams=${info.xstaffBeams} notes=${info.xstaffNotes}`);
        }
        if (exp.has_feather_accel && info.featherAccel < 3) errs.push(`feather_accel_missing=${info.featherAccel}`);
        if (exp.has_feather_rit && info.featherRit < 3) errs.push(`feather_rit_missing=${info.featherRit}`);
        if (exp.has_ped_notch && info.pedNotches < 1) errs.push(`ped_notch_missing=${info.pedNotches}`);
        if (exp.has_trill && !info.hasTr) errs.push("trill_missing");
        if (exp.has_cresc && !info.hasCresc) errs.push("cresc_missing");
        if (exp.has_tuplet_3 && !info.hasTuplet3) errs.push("tuplet_3_missing");
        if (exp.has_lyric && !info.hasLyricLa) errs.push("lyric_missing");
        if (exp.has_chord_sym && !info.hasChordCmaj7) errs.push("chord_sym_missing");
      }
      if (errs.length) failures.push(`FUZZ[${i}]: ` + errs.join(", "));
      else fuzzPassed++;
    }
    console.log(`[FUZZ] ${fuzzPassed}/${fuzzCount} novel randomized scores passed all invariants (seed=${seed})`);

    // Phase 3: Metamorphic checks
    const baseDsl = "title: MetaAlpha\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@ch:Cmaj7 C4:4 E4:4 G4:4 B4:4 | @ch:G7 F4:4 D4:4 B3:4 G3:4 ||";
    const rBase = await renderDslAndInspect(cdp, baseDsl);

    const rTitle = await renderDslAndInspect(cdp, baseDsl.replace("MetaAlpha", "CompletelyDifferentTitle_99123"));
    if (!rBase?.ok || !rTitle?.ok || rTitle.noteCount !== rBase.noteCount || rTitle.polygons !== rBase.polygons) {
      failures.push("META[title_invariance]");
    } else console.log("[META] Title invariance: PASS");

    const rWs = await renderDslAndInspect(cdp, baseDsl.replace("C4:4 E4:4", "C4:4    E4:4"));
    if (!rWs?.ok || rWs.noteCount !== rBase.noteCount || rWs.paths !== rBase.paths) {
      failures.push("META[whitespace_invariance]");
    } else console.log("[META] Whitespace invariance: PASS");

    const rPlus = await renderDslAndInspect(cdp, baseDsl.replace("||", "| A4:4 B4:4 C5:4 D5:4 ||"));
    if (!rPlus?.ok || rPlus.noteCount !== rBase.noteCount + 4) {
      failures.push("META[bar_addition]");
    } else console.log("[META] Monotonic bar addition (+4 notes): PASS");

    await renderDslAndInspect(cdp, baseDsl);
    await cdp.eval("document.getElementById('btn-tr-up').click(); document.getElementById('btn-tr-up').click();");
    await new Promise((r) => setTimeout(r, 150));
    const rTr = await cdp.eval(`(() => ({
      noteCount: document.querySelectorAll('#score-viewport svg [data-names]').length,
      texts: Array.from(document.querySelectorAll('#score-viewport svg text')).map(t => t.textContent)
    }))()`);
    if (!rBase?.ok || rTr.noteCount !== rBase.noteCount || !rTr.texts.includes("Dmaj7") || !rTr.texts.includes("A7")) {
      failures.push(`META[transpose_sensitivity]: noteCount=${rTr.noteCount}`);
    } else console.log("[META] Live transposition sensitivity (Cmaj7/G7 -> Dmaj7/A7): PASS");

    await cdp.eval("document.getElementById('btn-tr-down').click(); document.getElementById('btn-tr-down').click();");
    await new Promise((r) => setTimeout(r, 100));

    const rKeyD = await renderDslAndInspect(cdp, baseDsl.replace("key: C", "key: D"));
    if (!rKeyD?.ok || rKeyD.noteCount !== rBase.noteCount || rKeyD.polygons + rKeyD.paths <= rBase.polygons + rBase.paths) {
      failures.push("META[keysig_sensitivity]");
    } else console.log("[META] Key-signature sensitivity (C -> D preserves notes, updates key sig): PASS");

    const rGrand = await renderDslAndInspect(
      cdp,
      baseDsl.replace("clef: treble", "clef: grand") + "\nV2:\nC3:2 G2:2 | F2:2 C3:2 ||"
    );
    if (!rGrand?.ok || rGrand.noteCount !== rBase.noteCount + 4) {
      failures.push("META[grand_voice_addition]");
    } else console.log("[META] Grand-staff voice addition (+4 V2 notes): PASS");

    const mmr4 = "title: MetaMMR\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@mmr:4 r:1 | C4:1 ||";
    const rMmr4 = await renderDslAndInspect(cdp, mmr4);
    const rMmr12 = await renderDslAndInspect(cdp, mmr4.replace("@mmr:4", "@mmr:12"));
    if (!rMmr4?.ok || !rMmr12?.ok || !rMmr4.allTextsSet.includes("4") || !rMmr12.allTextsSet.includes("12")) {
      failures.push("META[mmr_count_fidelity]");
    } else console.log("[META] Multi-measure rest count fidelity (@mmr:4 -> @mmr:12): PASS");

    const rTs5 = await renderDslAndInspect(cdp, baseDsl.replace("time: 4/4", "time: 5/4"));
    if (!rTs5?.ok || !rTs5.allTextsSet.includes("5") || rTs5.noteCount !== rBase.noteCount) {
      failures.push("META[timesig_sensitivity]");
    } else console.log("[META] Time-signature sensitivity (4/4 -> 5/4): PASS");

    const beam68 = "title: MetaBeam\ntime: 6/8\nkey: C\nclef: treble\nV1:\nC4:8 D4:8 E4:8 F4:8 G4:8 A4:8 ||";
    const rB68 = await renderDslAndInspect(cdp, beam68);
    const rB34 = await renderDslAndInspect(cdp, beam68.replace("time: 6/8", "time: 3/4"));
    if (!rB68?.ok || !rB34?.ok || rB68.beamCount !== 2 || rB34.beamCount !== 3) {
      failures.push(`META[metric_beaming_68_vs_34]: 6/8=${rB68?.beamCount} 3/4=${rB34?.beamCount}`);
    } else console.log("[META] Metric beaming sensitivity (6/8 = 2 groups [3+3] vs 3/4 = 3 groups [2+2+2]): PASS");

    const rAlto = await renderDslAndInspect(cdp, baseDsl.replace("clef: treble", "clef: alto"));
    const altoCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-clef=\"alto\"]').length");
    if (!rAlto?.ok || rAlto.noteCount !== rBase.noteCount || altoCnt < 1) failures.push("META[alto_clef_sensitivity]");
    else console.log("[META] Alto C-clef sensitivity (renders alto clef, preserves note count): PASS");

    const rB32 = await renderDslAndInspect(
      cdp,
      "title: Meta32\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:32 D4:32 E4:32 F4:32 G4:32 A4:32 B4:32 C5:32 D5:2. ||"
    );
    const lv32 = await cdp.eval("document.querySelectorAll('#score-viewport svg polygon[data-beam-level=\"32\"]').length");
    if (!rB32?.ok || lv32 < 2) failures.push("META[beam_32nd_subdiv]");
    else console.log("[META] 32nd-note tertiary beam subdivision sensitivity: PASS");

    const rOrch = await renderDslAndInspect(
      cdp,
      "title: MetaOrch\ntime: 4/4\nkey: G\nclefs: treble,treble,alto,bass\nparts: V1,V2,Vla,Vc\nV1:\nG4:2 B4:2 ||\nV2:\nD4:2 G4:2 ||\nV3:\nB3:2 D4:2 ||\nV4:\nG2:1 ||"
    );
    const orchBr = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-orch-bracket]').length");
    if (!rOrch?.ok || rOrch.noteCount !== 7 || orchBr < 1) failures.push("META[orchestral_4staff]");
    else console.log("[META] 4-staff orchestral bracket & exact 4-voice note count (7 notes): PASS");

    const r15ma = await renderDslAndInspect(cdp, baseDsl.replace("V1:\n", "V1:\n@15ma ").replace("||", "@8end ||"));
    const ott15Cnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-ottava=\"15ma\"]').length");
    if (!r15ma?.ok || r15ma.noteCount !== rBase.noteCount || ott15Cnt < 1) failures.push("META[ottava_15ma]");
    else console.log("[META] Quindicesima (15ma) bracket sensitivity (preserves note count): PASS");

    const rMrep = await renderDslAndInspect(
      cdp,
      "title: MetaMrep\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4 E4:4 G4:4 C5:4 | @mrep r:1 | C4:1 ||"
    );
    const mrepCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-measure-repeat]').length");
    if (!rMrep?.ok || mrepCnt < 1) failures.push("META[mrep_percent]");
    else console.log("[META] Percent measure-repeat (@mrep) sensitivity: PASS");

    const rMezzo = await renderDslAndInspect(cdp, baseDsl.replace("clef: treble", "clef: mezzo"));
    const mezzoCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-clef=\"mezzo\"]').length");
    if (!rMezzo?.ok || rMezzo.noteCount !== rBase.noteCount || mezzoCnt < 1) failures.push("META[mezzo_clef]");
    else console.log("[META] Mezzo-soprano C-clef sensitivity (preserves note count): PASS");

    const rMrep2 = await renderDslAndInspect(
      cdp,
      "title: MetaMrep2\ntime: 4/4\nkey: C\nclef: treble\nV1:\nC4:4 E4:4 G4:4 C5:4 | G4:4 E4:4 D4:4 C4:4 | @mrep2 r:1 | C4:1 ||"
    );
    const mrep2Cnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-measure-repeat=\"2\"]').length");
    if (!rMrep2?.ok || mrep2Cnt < 1) failures.push("META[mrep2_double_percent]");
    else console.log("[META] Two-bar percent measure-repeat (@mrep2) sensitivity: PASS");

    const rMallet = await renderDslAndInspect(
      cdp,
      "title: MetaMallet\ntime: 4/4\nkey: C\nclef: perc\nV1:\n@mallet:yarn C5:4 A4:4 F4:2 ||"
    );
    const malletCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-mallet=\"yarn\"]').length");
    if (!rMallet?.ok || malletCnt < 1) failures.push("META[mallet_yarn]");
    else console.log("[META] Percussion mallet pictogram (@mallet:yarn) sensitivity: PASS");

    const rLyr2 = await renderDslAndInspect(
      cdp,
      "title: MetaLyr2\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@lyr:glor^ia @lyr2:pa^ce C4:4 E4:4 G4:2 ||"
    );
    const v2Cnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-lyric-verse=\"2\"]').length");
    const elCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-vocal-elision=\"1\"]').length");
    if (!rLyr2?.ok || v2Cnt < 1 || elCnt < 2) failures.push("META[lyr2_elision]");
    else console.log("[META] Multi-verse lyrics (@lyr2:) & vocal elision sensitivity: PASS");

    const rNtup = await renderDslAndInspect(
      cdp,
      "title: MetaNtup\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@tup:3:2 C4:4 @ntup:5:4 E4:8 G4:8 B4:8 @ntup:end C5:4 @tup:end ||"
    );
    const ntupCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-nested-tuplet=\"5:4\"]').length");
    if (!rNtup?.ok || ntupCnt < 1) failures.push("META[nested_tuplet]");
    else console.log("[META] Nested tuplet bracket (@ntup:5:4) sensitivity: PASS");

    const rTbr = await renderDslAndInspect(
      cdp,
      "title: MetaTbr\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@tbr:5s C4:4 E4:4 @tbr:end @vturn G4:2 ||"
    );
    const tbrCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-time-bracket=\"5s\"]').length");
    const vsCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-page-turn=\"VS\"]').length");
    if (!rTbr?.ok || tbrCnt < 1 || vsCnt < 1) failures.push("META[time_bracket_vs]");
    else console.log("[META] Time bracket (@tbr:5s) & V.S. turn cue (@vturn) sensitivity: PASS");

    const rHenh = await renderDslAndInspect(
      cdp,
      "title: MetaHenh\ntime: 4/4\nkey: C\nclef: treble\nV1:\n@henh:Db=C# C#4:4 E4:4 G4:2 ||"
    );
    const henhCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-harp-enh]').length");
    if (!rHenh?.ok || rHenh.noteCount !== 3 || henhCnt < 1) failures.push("META[harp_enh]");
    else console.log("[META] Harp enharmonic indicator (@henh:) sensitivity: PASS");

    const rDiv = await renderDslAndInspect(
      cdp,
      "title: MetaDiv\ntime: 4/4\nkey: G\nclef: treble\nV1:\n@trans:Bb @div G4:2 B4:2 | @unis D5:1 ||"
    );
    const divCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-divisi]').length");
    const trCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-trans-part]').length");
    if (!rDiv?.ok || rDiv.noteCount !== 3 || divCnt < 2 || trCnt < 1) failures.push("META[divisi_trans]");
    else console.log("[META] Divisi (@div/@unis) & transposing part (@trans:) sensitivity: PASS");

    const rBox = await renderDslAndInspect(
      cdp,
      "title: MetaBox\ntime: 4/4\nkey: C\nclef: perc\nV1:\n@box:free C5:4 E5:4 @boxend @change:To_Vib. G5:2 ||"
    );
    const boxCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-aleatoric-box=\"1\"]').length");
    const chgCnt = await cdp.eval("document.querySelectorAll('#score-viewport svg [data-perc-change]').length");
    if (!rBox?.ok || boxCnt < 1 || chgCnt < 1) failures.push("META[box_perc_change]");
    else console.log("[META] Aleatoric frame box (@box) & percussion changeover (@change:) sensitivity: PASS");

    const rDuo = await renderDslAndInspect(
      cdp,
      "title: MetaDuo\ntime: 4/4\nkey: C\nclefs: treble,bass\nV1:\nC5:4 D5:4 E5:4 F5:4 ||\nV2:\nC3:2 G3:2 ||"
    );
    if (!rDuo?.ok || rDuo.noteCount !== 6) failures.push("META[multistaff_independence]");
    else console.log("[META] Multi-staff voice independence (V1=4 + V2=2 => 6 notes): PASS");

    const rIdem1 = await renderDslAndInspect(cdp, baseDsl);
    const rIdem2 = await renderDslAndInspect(cdp, baseDsl);
    if (rIdem1.svgHtmlLen !== rIdem2.svgHtmlLen || rIdem1.paths !== rIdem2.paths || rIdem1.polygons !== rIdem2.polygons) {
      failures.push(`GEOM[idempotency]: len ${rIdem1.svgHtmlLen} vs ${rIdem2.svgHtmlLen}`);
    } else console.log(`[GEOM] Deterministic re-engrave idempotency (${rIdem1.svgHtmlLen} SVG bytes exact match): PASS`);

    if (cdp.errors.length > 0) failures.push(`BROWSER_ERRORS: ${cdp.errors.length} -> ${JSON.stringify(cdp.errors.slice(0, 5))}`);
    else console.log("[RUNTIME] Browser errors: 0");
  } finally {
    if (cdp) cdp.close();
    proc.kill("SIGTERM");
    await new Promise((r) => setTimeout(r, 150));
    fs.rmSync(tmpProfile, { recursive: true, force: true });
  }

  if (failures.length > 0) {
    console.log("\nANTI-CHEAT VERIFICATION FAILED:");
    for (const f of failures) console.log("  -", f);
    process.exit(1);
  }
  console.log("\nANTI-CHEAT VERIFICATION: ALL CHECKS PASSED (static + fuzz + metamorphic)");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
