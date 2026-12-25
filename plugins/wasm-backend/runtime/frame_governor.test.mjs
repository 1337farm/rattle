// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

import test from "node:test";
import assert from "node:assert/strict";
import { REFRESH_TIERS_HZ, createFrameGovernor } from "./frame_governor.mjs";

test("FrameGovernor promotes with leaky streak and rejects 4-frame bursts & transient overlays", () => {
  assert.deepEqual(REFRESH_TIERS_HZ, [60, 90, 120]);
  const gov = createFrameGovernor({ initialHz: 90, reducedMotion: false });
  assert.equal(gov.targetHz, 90);

  for (let i = 0; i < 20; i++) gov.record(1.0, 11.1, 4000 + i * 11);
  gov.record(3.0, 12.0, 4220);
  for (let i = 0; i < 8; i++) gov.record(1.0, 11.1, 4231 + i * 11);
  assert.equal(gov.targetHz, 120);

  for (let i = 0; i < 4; i++) gov.record(6.0, 14.0, 6000 + i * 14);
  assert.equal(gov.targetHz, 120);

  for (let i = 0; i < 10; i++) gov.record(12.0, 20.0, 6200 + i * 20, true);
  assert.equal(gov.targetHz, 120);
});

test("FrameGovernor demotes on sustained pressure, compensates overshoot, and honors reducedMotion", () => {
  const gov = createFrameGovernor({ initialHz: 120, reducedMotion: false });
  for (let i = 0; i < 16; i++) gov.record(6.5, 14.0, 7000 + i * 14);
  assert.equal(gov.targetHz, 90);
  for (let i = 0; i < 16; i++) gov.record(9.0, 18.0, 9000 + i * 18);
  assert.equal(gov.targetHz, 60);

  const ovGov = createFrameGovernor({ initialHz: 120, reducedMotion: false });
  const baseDelay = ovGov.nextDelayMs(0.5);
  for (let i = 0; i < 16; i++) ovGov.record(0.5, baseDelay + 2.5, 1000 + i * 10);
  assert.ok(ovGov.nextDelayMs(0.5) < baseDelay);

  const rmGov = createFrameGovernor({ initialHz: 120, reducedMotion: true });
  assert.equal(rmGov.targetHz, 60);
  assert.equal(rmGov.record(0.1, 8.0, 99999), 60);

  ovGov.reset();
  assert.equal(ovGov.emaWorkMs, 0);
  assert.equal(ovGov.emaOvershootMs, 0);
});


test("FrameGovernor resists NaN and Infinity telemetry without poisoning EWMA", () => {
  const gov = createFrameGovernor({ initialHz: 90 });
  gov.record(Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY, Number.NaN);
  gov.record(Number.NaN, -5, 100);
  assert.ok(Number.isFinite(gov.emaWorkMs));
  assert.ok(Number.isFinite(gov.emaOvershootMs));
  assert.ok(Number.isFinite(gov.nextDelayMs(Number.POSITIVE_INFINITY)));
  assert.equal(gov.nextDelayMs(Number.POSITIVE_INFINITY), 11);
});
