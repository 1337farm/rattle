// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White

import assert from "node:assert/strict";
import { createGitHubUpdatePoller } from "./src/js/update_poller.mjs";

const seenRequests = [];
const updates = [];
let callNum = 0;

function makeHeaders(obj) {
  return { get: (k) => obj[k.toLowerCase()] ?? null };
}

const mockFetch = async (url, init) => {
  seenRequests.push({ url, headers: init.headers });
  callNum += 1;
  if (callNum === 1) {
    return {
      ok: true,
      status: 200,
      headers: makeHeaders({ etag: '"abc-v1"', "x-ratelimit-remaining": "59" }),
      json: async () => ({ ref: "refs/heads/feat/wasm-target", object: { sha: "deadbeef0001" } }),
    };
  }
  if (callNum === 2) {
    assert.equal(init.headers["If-None-Match"], '"abc-v1"');
    return {
      ok: false,
      status: 304,
      headers: makeHeaders({ etag: '"abc-v1"', "x-ratelimit-remaining": "59" }),
    };
  }
  return {
    ok: false,
    status: 429,
    headers: makeHeaders({ "retry-after": "120", "x-ratelimit-remaining": "0" }),
  };
};

const poller = createGitHubUpdatePoller({
  owner: "1337farm",
  repo: "rattle",
  branch: "feat/wasm-target",
  currentSha: "000000000000",
  fetchImpl: mockFetch,
  onUpdate: (info) => updates.push(info),
});

const r1 = await poller.checkNow();
assert.equal(r1.status, 200);
assert.equal(r1.updateAvailable, true);
assert.equal(r1.latestSha, "deadbeef0001");
assert.equal(updates.length, 1);

const r2 = await poller.checkNow();
assert.equal(r2.status, 304);
assert.equal(r2.notModified, true);
assert.equal(updates.length, 1);

// 3rd call hits 429 -> sets backoff; 4th call skips network entirely
const r3 = await poller.checkNow();
assert.equal(r3.status, 429);
const r4 = await poller.checkNow();
assert.equal(r4.status, "backed_off");
assert.equal(seenRequests.length, 3);

// Configurable for any other repo/branch (not bound to one object)
const other = createGitHubUpdatePoller({
  owner: "acme",
  repo: "other-app",
  branch: "release/v2",
  fetchImpl: mockFetch,
});
assert.equal(other.getState().url, "https://api.github.com/repos/acme/other-app/git/ref/heads/release/v2");

console.log("UPDATE_POLLER_OK: 200->update | If-None-Match->304 free | 429->backoff | generic repo/ref");
