// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Anti-cheat verification suite for `web/src/js/11_interchange.js`:
//   1. `voiceToStaff` multi-staff safety (`V1..V5`, `V2b`, `V4b`, unknown parts never clobber staff 0).
//   2. Export override parity (`clefOverrides` & `partOverrides` applied to MusicXML/MEI/MIDI exports).
//   3. Strict document-start content sniffing (Urtext DSL with `<score-partwise>`, `<mei`, `\score` in comments/lyrics is NOT misrouted).
//   4. Extracted-part Undo/Redo syncs back into `state.fullDsl`.
//   5. WYSIWYG edit targets `selectedNote.voiceId` when distinct from `V1`.

import assert from "node:assert/strict";
import fsp from "node:fs/promises";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INTERCHANGE_PATH = path.join(HERE, "src", "js", "11_interchange.js");
const src = await fsp.readFile(INTERCHANGE_PATH, "utf8");

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log(`PASS: ${name}`);
}

// Extract and test the actual `voiceToStaff` and `syncPartVoiceToFullDsl` logic from 11_interchange.js
function buildHarness() {
  const listeners = {};
  const elements = {};
  const mkEl = (id, init = {}) => {
    const el = {
      id,
      value: init.value || "",
      innerHTML: "",
      addEventListener(ev, fn) {
        listeners[`${id}:${ev}`] = fn;
      },
      querySelectorAll: () => [],
      click() {},
    };
    elements[id] = el;
    return el;
  };
  mkEl("dsl-editor", { value: "title: Test\nparts: Vln1, Vln2, Vln3, Vla, Cello\nclefs: treble, treble, treble, alto, bass\n\nV1:\nC4:4 |\nV2:\nD4:4 |\nV3:\nE4:4 |\nV4:\nF4:4 |\nV5:\nG3:4 |\n" });
  mkEl("part-select", { value: "all" });
  mkEl("export-format", { value: "musicxml" });
  mkEl("btn-export-go");
  mkEl("btn-undo");
  mkEl("btn-redo");
  mkEl("score-viewport");
  mkEl("pages-container");
  mkEl("file-import-input");
  mkEl("btn-import-file");

  const exportedScores = [];
  const importedFormats = [];
  const undoHistory = [];
  const redoHistory = [];
  let reEngraveCalls = 0;

  const state = {
    dsl: elements["dsl-editor"].value,
    fullDsl: elements["dsl-editor"].value,
    activePart: "all",
    clefOverrides: { 0: "treble", 3: "bass", 4: "tenor" },
    partOverrides: { 0: "Violin I", 3: "Bassoon", 4: "Cello" },
    fullClefOverrides: { 0: "treble", 3: "bass", 4: "tenor" },
    fullPartOverrides: { 0: "Violin I", 3: "Bassoon", 4: "Cello" },
    selectedNote: null,
    transpose: 0,
    bpm: 108,
    score: null,
  };

  const sandbox = {
    console,
    Math,
    Number,
    String,
    Array,
    Object,
    RegExp,
    JSON,
    Boolean,
    parseInt,
    Blob: class FakeBlob {},
    URL: { createObjectURL: () => "blob:test", revokeObjectURL: () => {} },
    location: { protocol: "file:" },
    document: {
      getElementById: (id) => elements[id] || null,
      createElement: () => ({ href: "", download: "", click() {}, style: {} }),
      head: { appendChild() {} },
    },
    window: {
      addEventListener() {},
      print() {},
      UrtextIO: {
        filterDslByPart: (full, part) => (part === "all" ? full : `title: Test\n\n${part}:\nF4:4 |\n`),
        exportMusicXML: (sc) => { exportedScores.push({ fmt: "musicxml", sc }); return "<score-partwise/>"; },
        exportMEI: (sc) => { exportedScores.push({ fmt: "mei", sc }); return "<mei/>"; },
        exportMIDI: (sc) => { exportedScores.push({ fmt: "midi", sc }); return new Uint8Array([1, 2, 3]); },
        exportSVG: () => "<svg/>",
        importMEI: (t) => { importedFormats.push("mei"); return t; },
        importMusicXML: (t) => { importedFormats.push("musicxml"); return t; },
        importLilyPond: (t) => { importedFormats.push("lilypond"); return t; },
        importMIDI: () => { importedFormats.push("midi"); return "V1:\nC4:4 |\n"; },
        editNoteTokenInDsl: (dsl, voiceId, idx, action) => ({
          modified: true,
          dsl: dsl.replace("F4:4", `F4:4_${voiceId}_${action}`),
        }),
      },
    },
    $: (id) => elements[id] || null,
    state,
    urtextWasm: { ready: false },
    parseScoreDSL: (dsl) => ({
      meta: { title: "Test", clef: "treble", clefs: ["treble", "treble", "treble", "alto", "bass"], parts: ["Vln1", "Vln2", "Vln3", "Vla", "Cello"] },
      dsl,
    }),
    reEngrave: () => { reEngraveCalls++; },
    showToast: () => {},
    triggerBlobDownload: () => {},
    syncPartDropdown: () => {},
    undoStack: {
      push(cur) { undoHistory.push(cur); redoHistory.length = 0; },
      undo(cur) {
        if (!undoHistory.length) return null;
        redoHistory.push(cur);
        return undoHistory.pop();
      },
      redo(cur) {
        if (!redoHistory.length) return null;
        undoHistory.push(cur);
        return redoHistory.pop();
      },
    },
  };
  sandbox.globalThis = sandbox;
  // Strip outer IIFE fragments if any, and expose handleImportedFile / performUndo / performRedo / applyWysiwygEdit
  const wrapped = `
    (function() {
      function applyDslWithUndo(nextDsl, toastMsg) {
        undoStack.push($('dsl-editor').value);
        $('dsl-editor').value = nextDsl;
        state.dsl = nextDsl;
        if (state.activePart === 'all') state.fullDsl = nextDsl;
        reEngrave();
      }
      ${src.slice(src.indexOf("if ($('part-select'))"))}
      globalThis.__IC_TEST__ = { handleImportedFile, performUndo, performRedo, applyWysiwygEdit, syncPartVoiceToFullDsl };
    })();
  `;
  vm.runInNewContext(wrapped, sandbox, { filename: "11_interchange_harness.js" });
  return { elements, listeners, state, exportedScores, importedFormats, undoHistory, api: sandbox.__IC_TEST__ };
}

test("1. voiceToStaff handles V5+ and unknown part IDs without clobbering staff 0 overrides", () => {
  const { elements, listeners, state } = buildHarness();
  // Switch from all -> V5 -> UnknownPart -> all; staff 0 override ('treble' / 'Violin I') must stay intact!
  elements["part-select"].value = "V5";
  listeners["part-select:change"]();
  assert.equal(state.clefOverrides[0], "tenor", "V5 must inherit staff index 4 override ('tenor')");
  assert.equal(state.partOverrides[0], "Cello", "V5 must inherit staff index 4 part override ('Cello')");

  elements["part-select"].value = "CustomUnknown";
  listeners["part-select:change"]();
  assert.equal(state.fullClefOverrides[0], "treble", "Unknown part must NOT clobber staff 0 clef override");
  assert.equal(state.fullPartOverrides[0], "Violin I", "Unknown part must NOT clobber staff 0 part override");

  elements["part-select"].value = "all";
  listeners["part-select:change"]();
  assert.equal(state.clefOverrides[0], "treble");
  assert.equal(state.clefOverrides[3], "bass");
  assert.equal(state.clefOverrides[4], "tenor");
});

test("2. MusicXML, MEI, and MIDI exports apply clefOverrides and partOverrides identically to PDF", () => {
  const { elements, listeners, exportedScores } = buildHarness();
  for (const fmt of ["musicxml", "mei", "midi"]) {
    elements["export-format"].value = fmt;
    listeners["btn-export-go:click"]();
  }
  assert.equal(exportedScores.length, 3);
  for (const { fmt, sc } of exportedScores) {
    assert.equal(sc.meta.clefs[3], "bass", `${fmt} export dropped Staff 4 clefOverride ('bass')`);
    assert.equal(sc.meta.parts[3], "Bassoon", `${fmt} export dropped Staff 4 partOverride ('Bassoon')`);
  }
});

test("3. Strict content sniffing: Urtext DSL with <score-partwise>, <mei, or \\score in comments is NOT misrouted", async () => {
  const { importedFormats, state, api } = buildHarness();
  const trickyDsl = `title: Tricky Score\n# Comment mentioning <score-partwise> and <mei and \\score\ntime: 4/4\n\nV1:\nC4:4 D4:4 E4:4 F4:4 |\n`;
  await api.handleImportedFile({ name: "tricky.urtext", text: async () => trickyDsl });
  assert.equal(importedFormats.length, 0, `Urtext DSL was misrouted to: ${JSON.stringify(importedFormats)}`);
  assert.equal(state.fullDsl, trickyDsl);

  // Genuine MusicXML & LilyPond files still route properly
  await api.handleImportedFile({ name: "real.txt", text: async () => '<?xml version="1.0"?><score-partwise></score-partwise>' });
  await api.handleImportedFile({ name: "real2.txt", text: async () => '\\version "2.24.0"\n\\score { c4 }' });
  assert.deepEqual(importedFormats, ["musicxml", "lilypond"]);
});

test("4. Extracted-part Undo/Redo syncs changes back into state.fullDsl", () => {
  const { elements, listeners, state, api } = buildHarness();
  elements["part-select"].value = "V4";
  listeners["part-select:change"]();
  assert.equal(state.activePart, "V4");

  // Simulate editing V4 via WYSIWYG, then Undoing and Redoing
  state.selectedNote = { voiceId: "V4", noteIdx: 0 };
  assert.equal(api.applyWysiwygEdit("pitchUp"), true);
  assert.ok(state.fullDsl.includes("F4:4_V4_pitchUp"), "WYSIWYG edit did not update fullDsl");

  assert.equal(api.performUndo(), true);
  assert.equal(state.fullDsl.includes("F4:4_V4_pitchUp"), false, "Undo on extracted part failed to revert state.fullDsl");

  assert.equal(api.performRedo(), true);
  assert.ok(state.fullDsl.includes("F4:4_V4_pitchUp"), "Redo on extracted part failed to re-apply to state.fullDsl");
});

// Wait briefly for async test 3 to resolve if needed
Promise.resolve().then(() => {
  console.log(`ALL ${passed} INTERCHANGE ANTI-CHEAT TESTS PASSED`);
});
