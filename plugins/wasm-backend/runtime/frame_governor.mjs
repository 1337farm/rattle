// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//
// Standalone, zero-dependency, O(1) zero-allocation Zero-rAF Adaptive Refresh Governor
// (60 / 90 / 120 Hz ladder) with asymmetric EWMA spike immunity, damped OS timer
// overshoot compensation, transient overlay masking, and prefers-reduced-motion cap.
// Works identically in browsers and Node.js 18+/22+.

export const REFRESH_TIERS_HZ = Object.freeze([60, 90, 120]);
const _TIER_BUDGET_MS = Object.freeze([1000 / 60, 1000 / 90, 1000 / 120]);
const _SLOW_WORK_MS = Object.freeze([
  _TIER_BUDGET_MS[0] * 0.55,
  _TIER_BUDGET_MS[1] * 0.55,
  _TIER_BUDGET_MS[2] * 0.55,
]);
const _SLOW_DT_MS = Object.freeze([
  _TIER_BUDGET_MS[0] * 1.35,
  _TIER_BUDGET_MS[1] * 1.35,
  _TIER_BUDGET_MS[2] * 1.35,
]);
const _PROMOTE_WORK_MS = Object.freeze([
  _TIER_BUDGET_MS[1] * 0.35,
  _TIER_BUDGET_MS[2] * 0.35,
  0,
]);
const _PROMOTE_DT_MS = Object.freeze([
  _TIER_BUDGET_MS[0] * 1.2,
  _TIER_BUDGET_MS[1] * 1.2,
  0,
]);

export function createFrameGovernor({ initialHz = 90, reducedMotion = false } = {}) {
  let tierIdx = reducedMotion ? 0 : Math.max(0, REFRESH_TIERS_HZ.indexOf(initialHz));
  let hz = REFRESH_TIERS_HZ[tierIdx];
  let budget = _TIER_BUDGET_MS[tierIdx];
  let slowWork = _SLOW_WORK_MS[tierIdx];
  let slowDt = _SLOW_DT_MS[tierIdx];
  let promoteWork = _PROMOTE_WORK_MS[tierIdx];
  let promoteDt = _PROMOTE_DT_MS[tierIdx];
  let lastChangeMs = -Infinity;
  let lastDelay = budget;
  let emaWork = 0;
  let emaOvershoot = 0;
  let slowCount = 0;
  let promoteStreak = 0;

  function setTier(idx, nowMs) {
    tierIdx = idx;
    hz = REFRESH_TIERS_HZ[idx];
    budget = _TIER_BUDGET_MS[idx];
    slowWork = _SLOW_WORK_MS[idx];
    slowDt = _SLOW_DT_MS[idx];
    promoteWork = _PROMOTE_WORK_MS[idx];
    promoteDt = _PROMOTE_DT_MS[idx];
    lastChangeMs = nowMs;
    slowCount = 0;
    promoteStreak = 0;
    emaOvershoot = 0;
    lastDelay = budget;
  }

  return {
    get targetHz() { return hz; },
    get budgetMs() { return budget; },
    get emaWorkMs() { return emaWork; },
    get emaOvershootMs() { return emaOvershoot; },

    record(workMs, dtMs, nowMs = 0, transient = false) {
      if (reducedMotion) return 60;
      const w = Number.isFinite(workMs) && workMs > 0 ? workMs : 0;
      const dt = Number.isFinite(dtMs) && dtMs > 0 ? dtMs : budget;
      const now = Number.isFinite(nowMs) ? nowMs : 0;

      const rawOv = dt - lastDelay;
      if (rawOv > 0) {
        const ov = rawOv < 20 ? rawOv : 20;
        emaOvershoot += (ov - emaOvershoot) * 0.125;
      } else {
        emaOvershoot *= 0.875;
      }

      if (transient) return hz;

      emaWork += (w - emaWork) * 0.125;

      if (w > slowWork || dt > slowDt) {
        slowCount++;
        promoteStreak = promoteStreak > 3 ? promoteStreak - 3 : 0;
        const sustained = (slowCount >= 6 && emaWork > slowWork) || slowCount >= 8;
        if (sustained && tierIdx > 0 && (now - lastChangeMs) >= 1500) {
          setTier(tierIdx - 1, now);
        }
        return hz;
      }

      if (slowCount > 0) slowCount--;
      if (tierIdx < 2) {
        if (emaWork <= promoteWork && dt <= promoteDt) {
          promoteStreak++;
          if (promoteStreak >= 24 && (now - lastChangeMs) >= 3000) {
            setTier(tierIdx + 1, now);
          }
        } else if (promoteStreak > 3) {
          promoteStreak -= 3;
        } else {
          promoteStreak = 0;
        }
      }
      return hz;
    },

    nextDelayMs(elapsedMs = 0) {
      const e = Number.isFinite(elapsedMs) && elapsedMs > 0 ? elapsedMs : 0;
      const d = budget - e - emaOvershoot * 0.5;
      const clamped = d > 2 ? (d + 0.5) | 0 : 2;
      lastDelay = clamped;
      return clamped;
    },

    reset() {
      lastChangeMs = -Infinity;
      lastDelay = budget;
      emaWork = 0;
      emaOvershoot = 0;
      slowCount = 0;
      promoteStreak = 0;
    },
  };
}
