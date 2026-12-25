import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const snapSrc = fs.readFileSync(path.join(__dirname, 'src/js/14_snapshots.js'), 'utf8');

// 1. Static invariants: Zero-rAF, Zero-Math.random, Zero /api/ backend dependency
assert.ok(!/requestAnimationFrame/.test(snapSrc), '14_snapshots.js must not use requestAnimationFrame');
assert.ok(!/Math\.random/.test(snapSrc), '14_snapshots.js must not use Math.random');
assert.ok(!/\/api\//.test(snapSrc), '14_snapshots.js must be zero-server (no /api/ fetch)');
assert.ok(snapSrc.includes('localStorage'), '14_snapshots.js must persist to localStorage');

// 2. Functional test of prompt & HTML bundle generation in a sandboxed VM
const store = new Map();
const sandbox = {
  window: {},
  localStorage: {
    getItem: (k) => (store.has(k) ? store.get(k) : null),
    setItem: (k, v) => store.set(k, String(v)),
  },
  console,
};
vm.runInNewContext(snapSrc, sandbox);
const api = sandbox.window.UrtextSnapshots;
assert.ok(api, 'window.UrtextSnapshots must be exposed');

const sampleSnap = {
  id: 'snap-1700000000-1',
  createdAt: '2026-12-25T12:00:00.000Z',
  scoreTitle: 'Test <Score> & "Quotes"',
  presetId: 'bach_prelude',
  pageIdx: 0,
  totalPages: 2,
  measureCount: 8,
  zoom: 1,
  transpose: 0,
  theme: 'cream',
  note: 'Slur collides with accidental </script><img src=x onerror=alert(1)>',
  diagnostics: ['Measure 2: beam clearance 1.2px'],
  dsl: 'title: Test\nV1:\nC4:4 D4:4 E4:4 F4:4 ||',
  annotations: [
    { type: 'pin', x: 0.25, y: 0.5, color: '#e11d48', label: 'Collision on m.2 <tag>' },
    { type: 'rect', x: 0.1, y: 0.2, w: 0.3, h: 0.15, color: '#d97706', label: 'Tight spacing' },
    { type: 'pen', color: '#2563eb', points: [{ x: 0.1, y: 0.1 }, { x: 0.2, y: 0.2 }] },
  ],
  imageDataUrl: 'data:image/png;base64,iVBORw0KGgo=',
};

const prompt = api.buildPrompt(sampleSnap);
assert.ok(prompt.includes('Test <Score> & "Quotes"'), 'prompt must include score title');
assert.ok(prompt.includes('Page 1 of 2'), 'prompt must include 1-based page number');
assert.ok(prompt.includes('Collision on m.2 <tag>'), 'prompt must include pin label');
assert.ok(prompt.includes('Urtext DSL Source'), 'prompt must include DSL section');

const html = api.buildMarkedUpHtml(sampleSnap, sampleSnap.imageDataUrl);
assert.ok(html.includes('src="data:image/png;base64,iVBORw0KGgo="'), 'HTML bundle must embed base64 image');
assert.ok(html.includes('<script type="application/json" id="urtext-snapshot-data">'), 'HTML bundle must embed JSON');
assert.ok(html.includes('Copy Prompt'), 'HTML bundle must include Copy Prompt button');
assert.ok(!html.includes('</script><img src=x'), 'HTML bundle must escape </script> inside JSON/HTML');
assert.ok(html.includes('&lt;Score&gt;'), 'HTML bundle must escape title HTML');

// 3. Delete & clearAll via localStorage
store.set(api.STORAGE_KEY, JSON.stringify([sampleSnap]));
assert.equal(api.list().length, 1);
api.deleteById(sampleSnap.id);
assert.equal(api.list().length, 0);

console.log('PASS: all snapshot gallery, markup, localStorage & LLM HTML/prompt.md checks green.');
