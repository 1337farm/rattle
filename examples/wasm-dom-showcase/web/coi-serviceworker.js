// Copyright (c) 2026 Daniel White (1337farm) — All Rights Reserved
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// PUBLIC SOURCE CODE IS NOT OPEN SOURCE. Mandatory attribution to Daniel White
// (1337farm) and prior written permission required for any human, AI, machine,
// electronic, non-electronic, or algorithmic use/consumption. See LICENSE-ATTRIBUTION.md.

// Zero-dependency COOP/COEP Service Worker for GitHub Pages SharedArrayBuffer support.
// Injects Cross-Origin-Opener-Policy: same-origin and Cross-Origin-Embedder-Policy: require-corp
// on same-origin responses so browsers enable `window.crossOriginIsolated === true`,
// `SharedArrayBuffer`, and `Atomics.waitAsync` without interfering with cross-origin CDN/HF streams.

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.cache === "only-if-cached" && req.mode !== "same-origin") return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  event.respondWith(
    fetch(req)
      .then((res) => {
        if (res.status === 0) return res;
        const headers = new Headers(res.headers);
        headers.set("Cross-Origin-Opener-Policy", "same-origin");
        headers.set("Cross-Origin-Embedder-Policy", "require-corp");
        headers.set("Cross-Origin-Resource-Policy", "same-origin");
        return new Response(res.body, {
          status: res.status,
          statusText: res.statusText,
          headers,
        });
      })
      .catch((err) => {
        console.error("[rattle-coi-sw]", err);
        throw err;
      })
  );
});
