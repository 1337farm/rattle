// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Low-cost GitHub ref update poller for any repo/branch (not bound to one object).
// Uses conditional HTTP requests (`If-None-Match` + `ETag`) against:
//   GET https://api.github.com/repos/{owner}/{repo}/git/ref/heads/{branch}
// GitHub returns `304 Not Modified` with zero rate-limit cost when unchanged.

const DEFAULT_INTERVAL_MS = 5 * 60 * 1000; // 5 minutes
const MIN_INTERVAL_MS = 30 * 1000;

function defaultStorage() {
  try {
    if (typeof globalThis !== "undefined" && globalThis.localStorage) {
      return globalThis.localStorage;
    }
  } catch {
    // Ignore storage access errors (sandboxed iframes, private mode, Node).
  }
  const map = new Map();
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
  };
}

/**
 * Create a configurable GitHub update poller.
 *
 * @param {object} opts
 * @param {string} opts.owner - GitHub owner/org (e.g. "1337farm").
 * @param {string} opts.repo - GitHub repository name (e.g. "rattle").
 * @param {string} [opts.branch="main"] - Branch or ref name (without "refs/heads/").
 * @param {string} [opts.currentSha=""] - Currently loaded commit SHA to compare against.
 * @param {number} [opts.intervalMs=300000] - Poll interval in ms (clamped >= 30s).
 * @param {string} [opts.apiBase="https://api.github.com"] - GitHub API base URL.
 * @param {string} [opts.token] - Optional Bearer token for private repos / higher quota.
 * @param {typeof fetch} [opts.fetchImpl] - Optional fetch override for tests.
 * @param {{getItem: Function, setItem: Function}} [opts.storage] - Optional ETag storage.
 * @param {(info: object) => void} [opts.onUpdate] - Called when remote SHA differs from currentSha.
 * @param {(err: object) => void} [opts.onError] - Called on network/API errors.
 */
export function createGitHubUpdatePoller(opts) {
  if (!opts || !opts.owner || !opts.repo) {
    throw new Error("createGitHubUpdatePoller requires owner and repo");
  }
  const owner = String(opts.owner);
  const repo = String(opts.repo);
  const branch = String(opts.branch || "main").replace(/^refs\/heads\//, "");
  const apiBase = String(opts.apiBase || "https://api.github.com").replace(/\/+$/, "");
  const intervalMs = Math.max(MIN_INTERVAL_MS, Number(opts.intervalMs || DEFAULT_INTERVAL_MS));
  const fetchFn = opts.fetchImpl || globalThis.fetch;
  const storage = opts.storage || defaultStorage();
  const storageKey = `gh_update_etag:${owner}/${repo}#${branch}`;
  const url = `${apiBase}/repos/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/git/ref/heads/${branch
    .split("/")
    .map(encodeURIComponent)
    .join("/")}`;

  let currentSha = String(opts.currentSha || "");
  let latestSha = currentSha;
  let etag = storage.getItem(storageKey) || "";
  let rateRemaining = null;
  let backoffUntilMs = 0;
  let timer = null;
  let inFlight = false;
  let lastStatus = null;
  let lastCheckedAt = 0;

  async function checkNow() {
    if (inFlight) return { status: "skipped_inflight", latestSha, updateAvailable: false };
    const now = Date.now();
    if (now < backoffUntilMs) {
      return { status: "backed_off", retryAfterMs: backoffUntilMs - now, latestSha, updateAvailable: false };
    }
    inFlight = true;
    try {
      const headers = {
        Accept: "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
      };
      if (etag) headers["If-None-Match"] = etag;
      if (opts.token) headers.Authorization = `Bearer ${opts.token}`;

      const res = await fetchFn(url, { method: "GET", headers, cache: "no-store" });
      lastCheckedAt = Date.now();
      lastStatus = res.status;

      const remHeader = res.headers?.get?.("x-ratelimit-remaining");
      if (remHeader !== null && remHeader !== undefined && remHeader !== "") {
        rateRemaining = Number(remHeader);
      }

      if (res.status === 304) {
        return {
          status: 304,
          notModified: true,
          latestSha,
          updateAvailable: Boolean(currentSha && latestSha && latestSha !== currentSha),
          rateRemaining,
        };
      }

      if (res.status === 403 || res.status === 429) {
        const retrySec = Number(res.headers?.get?.("retry-after") || 0);
        const resetEpoch = Number(res.headers?.get?.("x-ratelimit-reset") || 0);
        if (retrySec > 0) backoffUntilMs = Date.now() + retrySec * 1000;
        else if (resetEpoch > 0) backoffUntilMs = Math.max(Date.now() + 60_000, resetEpoch * 1000);
        else backoffUntilMs = Date.now() + 5 * 60_000;
        const err = { status: res.status, message: "rate_limited", backoffUntilMs, rateRemaining };
        opts.onError?.(err);
        return { ...err, latestSha, updateAvailable: false };
      }

      if (!res.ok) {
        const err = { status: res.status, message: `http_${res.status}`, rateRemaining };
        opts.onError?.(err);
        return { ...err, latestSha, updateAvailable: false };
      }

      const newEtag = res.headers?.get?.("etag");
      if (newEtag) {
        etag = newEtag;
        storage.setItem(storageKey, etag);
      }

      const data = await res.json();
      const sha = String(data?.object?.sha || "");
      if (sha) latestSha = sha;

      const updateAvailable = Boolean(sha && currentSha && sha !== currentSha);
      if (updateAvailable) {
        opts.onUpdate?.({ owner, repo, branch, currentSha, latestSha: sha, url: data?.url || url, etag, rateRemaining });
      }
      return { status: res.status, notModified: false, latestSha, updateAvailable, rateRemaining };
    } catch (e) {
      const err = { status: 0, message: String(e?.message || e) };
      opts.onError?.(err);
      return { ...err, latestSha, updateAvailable: false };
    } finally {
      inFlight = false;
    }
  }

  function start() {
    if (timer) return;
    checkNow();
    timer = setInterval(() => {
      checkNow();
    }, intervalMs);
  }

  function stop() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  function setCurrentSha(sha) {
    currentSha = String(sha || "");
  }

  function getState() {
    return { owner, repo, branch, url, currentSha, latestSha, etag, rateRemaining, backoffUntilMs, lastStatus, lastCheckedAt };
  }

  return { checkNow, start, stop, setCurrentSha, getState };
}
