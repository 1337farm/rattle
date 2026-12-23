#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// Zero-wildcard, 1-to-1 SHA-256 pinned corpus manifest validator (zero npm deps, Node 18+/22+ ESM).
// Enforces exact byte sizes, SHA-256 hashes, zero wildcards/traversals, zero dangling refs,
// and explicit expected-miss accounting against a pinned JSON ledger.
//
// Usage:
//   node scripts/check_corpus_ledger.mjs [--ledger <path>] [--root <dir>]
//   node scripts/check_corpus_ledger.mjs --generate [--ledger <path>] [--root <dir>]

import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';

const WILDCARD_RE = /[*?\[\]\\]|\.\./;

function printUsage() {
  console.log(`Usage: node scripts/check_corpus_ledger.mjs [options]
  --ledger <path>   Path to corpus ledger JSON (default: <cwd>/corpus_ledger.json)
  --root <dir>      Corpus root directory (default: <ledgerDir>/corpus if present, else <ledgerDir>)
  --generate        Generate/update ledger JSON from --root (preserves existing knownMisses if present)
  -h, --help        Show this help`);
}

async function existsDir(p) {
  try {
    const st = await fs.stat(p);
    return st.isDirectory();
  } catch {
    return false;
  }
}

async function parseArgs(argv) {
  let ledgerArg = null;
  let rootArg = null;
  let generate = false;

  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '-h' || a === '--help') {
      printUsage();
      process.exit(0);
    } else if (a === '--generate') {
      generate = true;
    } else if (a === '--ledger') {
      if (!argv[i + 1]) throw new Error('Missing path for --ledger');
      ledgerArg = path.resolve(argv[++i]);
    } else if (a.startsWith('--ledger=')) {
      ledgerArg = path.resolve(a.slice('--ledger='.length));
    } else if (a === '--root' || a === '--dir') {
      if (!argv[i + 1]) throw new Error(`Missing path for ${a}`);
      rootArg = path.resolve(argv[++i]);
    } else if (a.startsWith('--root=')) {
      rootArg = path.resolve(a.slice('--root='.length));
    } else if (a.startsWith('--dir=')) {
      rootArg = path.resolve(a.slice('--dir='.length));
    } else {
      throw new Error(`Unknown argument: ${a}`);
    }
  }

  const ledger = ledgerArg || path.resolve(process.cwd(), 'corpus_ledger.json');
  let root = rootArg;
  if (!root) {
    const candidate = path.join(path.dirname(ledger), 'corpus');
    root = (await existsDir(candidate)) ? candidate : path.dirname(ledger);
  }

  return { ledger, root, generate };
}

function assertCleanRelPath(rel, label) {
  if (typeof rel !== 'string' || rel.length === 0) {
    throw new Error(`Invalid empty path in ${label}`);
  }
  if (rel.startsWith('/') || WILDCARD_RE.test(rel)) {
    throw new Error(`Forbidden wildcard, absolute, or traversal path in ${label}: ${rel}`);
  }
}

const MAX_WALK_DEPTH = 32;

async function walkFiles(baseDir) {
  const out = [];
  const stack = [{ dir: baseDir, depth: 0 }];
  while (stack.length > 0) {
    const { dir, depth } = stack.pop();
    if (depth > MAX_WALK_DEPTH) {
      throw new Error(`Directory nesting exceeded MAX_WALK_DEPTH (${MAX_WALK_DEPTH}) at ${dir}`);
    }
    const dirents = await fs.readdir(dir, { withFileTypes: true });
    for (const d of dirents) {
      const full = path.join(dir, d.name);
      if (d.isDirectory()) {
        stack.push({ dir: full, depth: depth + 1 });
      } else if (d.isFile()) {
        const rel = path.relative(baseDir, full).split(path.sep).join('/');
        out.push({ rel, full });
      }
    }
  }
  return out;
}

async function hashFile(fullPath) {
  const data = await fs.readFile(fullPath);
  return {
    bytes: data.byteLength,
    sha256: crypto.createHash('sha256').update(data).digest('hex'),
  };
}

async function generateLedger(opts) {
  let existingMisses = [];
  try {
    const prev = JSON.parse(await fs.readFile(opts.ledger, 'utf8'));
    if (Array.isArray(prev.knownMisses)) existingMisses = prev.knownMisses;
  } catch {}

  const files = await walkFiles(opts.root);
  files.sort((a, b) => a.rel.localeCompare(b.rel));
  const packs = {};
  const entries = [];
  for (const f of files) {
    assertCleanRelPath(f.rel, 'corpus scan');
    const pack = f.rel.includes('/') ? f.rel.split('/')[0] : '_root';
    packs[pack] = (packs[pack] || 0) + 1;
    const { bytes, sha256 } = await hashFile(f.full);
    entries.push({ path: f.rel, bytes, sha256 });
  }

  const entrySet = new Set(entries.map((e) => e.path));
  for (const km of existingMisses) {
    assertCleanRelPath(km.path, 'knownMisses');
    if (!entrySet.has(km.path)) {
      throw new Error(`Existing knownMiss not present in corpus: ${km.path}`);
    }
  }

  const sortedPacks = Object.fromEntries(Object.keys(packs).sort().map((k) => [k, packs[k]]));
  const ledger = {
    version: 1,
    expectedTotal: entries.length,
    expectedPassed: entries.length - existingMisses.length,
    packs: sortedPacks,
    knownMisses: existingMisses,
    entries,
  };
  await fs.writeFile(opts.ledger, JSON.stringify(ledger, null, 2) + '\n', 'utf8');
  console.log(
    `Generated ${opts.ledger}: ${entries.length} entries (${Object.keys(sortedPacks).length} packs, ${existingMisses.length} known misses)`,
  );
}

async function verifyLedger(opts) {
  let raw;
  try {
    raw = await fs.readFile(opts.ledger, 'utf8');
  } catch (err) {
    throw new Error(`Ledger file missing or unreadable: ${opts.ledger} (${err.message})`);
  }
  const ledger = JSON.parse(raw);
  const errors = [];

  if (ledger.version !== 1) errors.push(`Expected ledger version 1, got ${ledger.version}`);
  if (!Array.isArray(ledger.entries)) throw new Error('ledger.entries must be an array');
  if (!Array.isArray(ledger.knownMisses)) throw new Error('ledger.knownMisses must be an array');

  const ledgerMap = new Map();
  const packCounts = {};
  for (const entry of ledger.entries) {
    try {
      assertCleanRelPath(entry.path, 'entries');
    } catch (e) {
      errors.push(e.message);
      continue;
    }
    if (ledgerMap.has(entry.path)) {
      errors.push(`Duplicate ledger entry: ${entry.path}`);
      continue;
    }
    if (!Number.isInteger(entry.bytes) || entry.bytes < 0) {
      errors.push(`Invalid byte size for ${entry.path}: ${entry.bytes}`);
    }
    if (typeof entry.sha256 !== 'string' || !/^[0-9a-f]{64}$/.test(entry.sha256)) {
      errors.push(`Invalid SHA-256 hex for ${entry.path}`);
    }
    ledgerMap.set(entry.path, entry);
    const pack = entry.path.includes('/') ? entry.path.split('/')[0] : '_root';
    packCounts[pack] = (packCounts[pack] || 0) + 1;
  }

  if (ledger.expectedTotal !== ledger.entries.length) {
    errors.push(`expectedTotal (${ledger.expectedTotal}) != entries.length (${ledger.entries.length})`);
  }
  const expectedPassedCalc = ledger.entries.length - ledger.knownMisses.length;
  if (ledger.expectedPassed !== undefined && ledger.expectedPassed !== expectedPassedCalc) {
    errors.push(`expectedPassed (${ledger.expectedPassed}) != entries.length - knownMisses.length (${expectedPassedCalc})`);
  }

  if (ledger.packs && typeof ledger.packs === 'object') {
    const allPacks = new Set([...Object.keys(ledger.packs), ...Object.keys(packCounts)]);
    for (const p of allPacks) {
      if ((ledger.packs[p] || 0) !== (packCounts[p] || 0)) {
        errors.push(`Pack count mismatch for ${p}: ledger=${ledger.packs[p] || 0}, entries=${packCounts[p] || 0}`);
      }
    }
  }

  const seenMiss = new Set();
  for (const km of ledger.knownMisses) {
    try {
      assertCleanRelPath(km.path, 'knownMisses');
    } catch (e) {
      errors.push(e.message);
      continue;
    }
    if (seenMiss.has(km.path)) errors.push(`Duplicate knownMiss: ${km.path}`);
    seenMiss.add(km.path);
    if (!ledgerMap.has(km.path)) errors.push(`Dangling knownMiss not in entries: ${km.path}`);
    if (typeof km.reason !== 'string' || km.reason.trim().length === 0) {
      errors.push(`Empty reason for knownMiss: ${km.path}`);
    }
  }

  let diskFiles;
  try {
    diskFiles = await walkFiles(opts.root);
  } catch (err) {
    throw new Error(`Corpus directory missing or unreadable: ${opts.root} (${err.message})`);
  }

  const diskSet = new Set();
  for (const f of diskFiles) {
    diskSet.add(f.rel);
    const expected = ledgerMap.get(f.rel);
    if (!expected) {
      errors.push(`Extra untracked file on disk (not in ledger): ${f.rel}`);
      continue;
    }
    const { bytes, sha256 } = await hashFile(f.full);
    if (bytes !== expected.bytes) {
      errors.push(`Byte size mismatch for ${f.rel}: disk=${bytes}, ledger=${expected.bytes}`);
    } else if (sha256 !== expected.sha256) {
      errors.push(`SHA-256 mismatch for ${f.rel}: disk=${sha256}, ledger=${expected.sha256}`);
    }
  }
  for (const rel of ledgerMap.keys()) {
    if (!diskSet.has(rel)) {
      errors.push(`Missing file from disk (listed in ledger): ${rel}`);
    }
  }

  if (errors.length > 0) {
    console.error(`=== Corpus Ledger Check: FAIL (${errors.length} issue(s)) ===`);
    for (const e of errors.slice(0, 25)) console.error(`  [FAIL] ${e}`);
    if (errors.length > 25) console.error(`  ... and ${errors.length - 25} more`);
    process.exit(1);
  }

  const packSummary = Object.keys(packCounts).sort().map((k) => `${k}=${packCounts[k]}`).join(', ');
  const expectedPassed = ledger.expectedPassed ?? expectedPassedCalc;
  const pct = ledger.expectedTotal > 0 ? ((expectedPassed / ledger.expectedTotal) * 100).toFixed(1) : '100.0';
  console.log('=== Corpus Ledger Check: PASS ===');
  console.log(`  1-to-1 verified: ${ledger.entries.length}/${ledger.expectedTotal} files | zero wildcards | zero dangling refs`);
  console.log(`  Known misses: ${ledger.knownMisses.length} (expected ${expectedPassed}/${ledger.expectedTotal} = ${pct}%)`);
  console.log(`  Packs: ${packSummary}`);
}

const opts = await parseArgs(process.argv.slice(2));
if (opts.generate) await generateLedger(opts);
else await verifyLedger(opts);
