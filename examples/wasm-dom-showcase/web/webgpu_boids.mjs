// Copyright (c) 2026 Daniel White (1337farm) — All Rights Reserved
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// PUBLIC SOURCE CODE IS NOT OPEN SOURCE. Mandatory attribution to Daniel White
// (1337farm) and prior written permission required for any human, AI, machine,
// electronic, non-electronic, or algorithmic use/consumption. See LICENSE-ATTRIBUTION.md.

// Zero-Allocation Multi-Pass WebGPU (+ Canvas2D fallback) Renderer for Rattle WASM Flock Simulation.
// 100% of simulation physics, custom force fields, turbulence, arena walls, elastic collisions,
// GPU spark integration, agent seeding, and telemetry run natively inside `rattle_dom_showcase.wasm`.
// This module performs ONLY:
// - 6 curated demo configurations (passing `fieldMode` 1..6 directly to WASM)
// - Procedural 128x128 HiDPI vector sprite painting
// - Zero-allocation persistent SharedArrayBuffer views -> 3-pass WebGPU instanced rendering
//   (velocity-stretched trails + animated sprites + WASM-computed collision sparks)

export const BOID_COUNT = 600;
export const PTR_BOIDS_A = 0x10000;
export const PTR_BOIDS_B = 0x20000;
export const PTR_FLOCK_PARAMS = 0x0600;
export const PTR_TELEMETRY = 0x0680;
export const PTR_SPARK_GPU = 0x30000;
export const MAX_SPARKS = 96;

const SPRITE_SIZE = 128;

// Shader style flags (passed as u.styleMode):
// 0 = wing/tail flutter (birds, fish, bees, wolves)
// 1 = rainbow per-instance hue shift (bumper cars)
// 2 = async bioluminescent pulse (fireflies)
export const FLOCK_DEMOS = [
  {
    id: "bumper_cars",
    name: "Bumper Cars",
    tagline: "Rainbow neon cars racing a magnetic oval track with WASM crashes",
    spriteType: "car",
    styleMode: 1,
    fieldMode: 2,
    trailLen: 1.4,
    rotate: true,
    color1: "#f43f5e",
    color2: "#22d3ee",
    count: 27,
    sep: 0.0,
    ali: 1.80,
    coh: 2.50,
    vortex: 2.20,
    maxSpd: 1.80,
    bounce: 0.20,
    walls: "bounce",
    jitter: 0.52,
    gravity: 0.0,
    drag: 0.85,
    magPower: 2.1,
    visRange: 0.25,
    fxLabel: "-vx * 0.08 (WASM elastic O(N²))",
    fyLabel: "-vy * 0.08 + arena reflect",
  },
  {
    id: "starlings",
    name: "Starling Murmuration",
    tagline: "Tight twilight flock swooping in synchronized waves",
    spriteType: "bird",
    styleMode: 0,
    fieldMode: 1,
    trailLen: 2.2,
    rotate: true,
    color1: "#fb923c",
    color2: "#6366f1",
    count: 380,
    sep: 0.065,
    ali: 2.35,
    coh: 1.90,
    vortex: 0.65,
    maxSpd: 1.15,
    bounce: 0.0,
    walls: "wrap",
    jitter: 0.04,
    gravity: 0.0,
    drag: 0.0,
    magPower: 1.0,
    visRange: 0.17,
    fxLabel: "fast_sin(y*3 + t*1.4) * 0.25",
    fyLabel: "fast_cos(x*3 - t*1.1) * 0.20",
  },
  {
    id: "sardines",
    name: "Sardine Baitball",
    tagline: "Massive defensive vortex school swirling in open water",
    spriteType: "fish",
    styleMode: 0,
    fieldMode: 3,
    trailLen: 2.5,
    rotate: true,
    color1: "#38bdf8",
    color2: "#0284c7",
    count: 460,
    sep: 0.055,
    ali: 2.55,
    coh: 2.10,
    vortex: 1.35,
    maxSpd: 1.25,
    bounce: 0.0,
    walls: "wrap",
    jitter: 0.03,
    fxLabel: "-y * 0.45",
    fyLabel: "x * 0.45",
  },
  {
    id: "honeybees",
    name: "Honeybee Swarm",
    tagline: "Energetic buzzing cluster orbiting a central hive",
    spriteType: "bee",
    styleMode: 0,
    fieldMode: 4,
    trailLen: 1.5,
    rotate: true,
    color1: "#facc15",
    color2: "#f59e0b",
    count: 150,
    sep: 0.085,
    ali: 0.90,
    coh: 1.15,
    vortex: 0.40,
    maxSpd: 1.05,
    bounce: 0.0,
    walls: "wrap",
    jitter: 0.36,
    fxLabel: "-x * 0.55",
    fyLabel: "-y * 0.55",
  },
  {
    id: "wolves",
    name: "Wolf Pack Hunt",
    tagline: "Fast cohesive pack sweeping across a winter ridge",
    spriteType: "wolf",
    styleMode: 0,
    fieldMode: 5,
    trailLen: 1.9,
    rotate: true,
    color1: "#94a3b8",
    color2: "#38bdf8",
    count: 42,
    sep: 0.11,
    ali: 2.15,
    coh: 2.25,
    vortex: 0.20,
    maxSpd: 1.35,
    bounce: 0.0,
    walls: "wrap",
    jitter: 0.05,
    fxLabel: "fast_cos(t * 0.9) * 0.30",
    fyLabel: "fast_sin(t * 0.7) * 0.25",
  },
  {
    id: "fireflies",
    name: "Meadow Fireflies",
    tagline: "Asynchronous bioluminescent swarm drifting in a breeze",
    spriteType: "firefly",
    styleMode: 2,
    fieldMode: 6,
    trailLen: 1.8,
    rotate: false,
    color1: "#fde047",
    color2: "#4ade80",
    count: 110,
    sep: 0.095,
    ali: 0.45,
    coh: 0.55,
    vortex: 0.15,
    maxSpd: 0.58,
    bounce: 0.0,
    walls: "wrap",
    jitter: 0.16,
    fxLabel: "fast_sin(y*4 + t*1.5) * 0.35",
    fyLabel: "fast_cos(x*4 + t*1.2) * 0.30",
  },
];

// Multi-entry WGSL shader:
// 1. vs_trail / fs_trail: velocity-stretched glowing motion wakes behind each agent
// 2. vs_main  / fs_main : animated instanced custom sprites with per-instance color/pulse
// 3. vs_spark / fs_spark: WASM-computed elastic collision & wall-impact spark bursts
const WGSL_PROGRAM = /* wgsl */ `
struct Uniforms {
  aspect: f32,
  scale: f32,
  rotate: f32,
  time: f32,
  styleMode: f32,
  trailLen: f32,
  c1r: f32,
  c1g: f32,
  c1b: f32,
  c2r: f32,
  c2g: f32,
  c2b: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var spriteSamp: sampler;
@group(0) @binding(2) var spriteTex: texture_2d<f32>;

fn rainbow(idx: f32) -> vec3<f32> {
  let h = fract(idx * 0.61803399);
  let r = abs(h * 6.0 - 3.0) - 1.0;
  let g = 2.0 - abs(h * 6.0 - 2.0);
  let b = 2.0 - abs(h * 6.0 - 4.0);
  return clamp(vec3<f32>(r, g, b), vec3<f32>(0.2), vec3<f32>(1.0));
}

struct TrailOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) color: vec4<f32>,
};

@vertex
fn vs_trail(
  @location(0) localPt: vec2<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) boid: vec4<f32>,
  @builtin(instance_index) idx: u32,
) -> TrailOut {
  let vel = boid.zw;
  let spd = length(vel);
  let dir = select(vec2<f32>(1.0, 0.0), vel / max(spd, 0.0001), spd > 0.01);
  let perp = vec2<f32>(-dir.y, dir.x);

  let lengthScale = u.scale * u.trailLen * clamp(spd * 1.15, 0.25, 1.8);
  let widthScale = u.scale * 0.24;
  let along = (localPt.x - 1.0) * 0.5 * lengthScale;
  let across = localPt.y * widthScale;
  let p = dir * along + perp * across;
  let world = vec2<f32>(boid.x + p.x / u.aspect, boid.y + p.y);

  var col = mix(vec3<f32>(u.c2r, u.c2g, u.c2b), vec3<f32>(u.c1r, u.c1g, u.c1b), uv.x);
  var alpha = 0.42;
  if (u.styleMode > 0.5 && u.styleMode < 1.5) {
    col = rainbow(f32(idx));
    alpha = 0.50;
  } else if (u.styleMode >= 1.5) {
    let pulse = 0.35 + 0.65 * (0.5 + 0.5 * sin(u.time * 2.8 + f32(idx) * 1.9));
    alpha = 0.55 * pulse;
  }

  var out: TrailOut;
  out.pos = vec4<f32>(world, 0.0, 1.0);
  out.uv = uv;
  out.color = vec4<f32>(col, alpha);
  return out;
}

@fragment
fn fs_trail(in: TrailOut) -> @location(0) vec4<f32> {
  let edge = 1.0 - abs(in.uv.y * 2.0 - 1.0);
  let fade = in.uv.x * in.uv.x * edge * in.color.a;
  if (fade < 0.01) { discard; }
  return vec4<f32>(in.color.rgb, fade);
}

struct SpriteOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) tint: vec4<f32>,
};

@vertex
fn vs_main(
  @location(0) localPt: vec2<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) boid: vec4<f32>,
  @builtin(instance_index) idx: u32,
) -> SpriteOut {
  let vel = boid.zw;
  let spd = max(length(vel), 0.0001);
  let dir = select(vec2<f32>(1.0, 0.0), vel / spd, u.rotate > 0.5);
  let perp = vec2<f32>(-dir.y, dir.x);

  var sx = localPt.x;
  var sy = localPt.y;
  var tint = vec4<f32>(1.0, 1.0, 1.0, 1.0);

  if (u.styleMode < 0.5) {
    let flutter = 1.0 + 0.10 * sin(u.time * 13.0 + f32(idx) * 2.3);
    sy = sy * flutter;
  } else if (u.styleMode < 1.5) {
    let rb = rainbow(f32(idx));
    tint = vec4<f32>(mix(vec3<f32>(1.0), rb * 1.18, 0.48), 1.0);
  } else {
    let pulse = 0.42 + 0.58 * (0.5 + 0.5 * sin(u.time * 2.8 + f32(idx) * 1.9));
    let sc = 0.78 + 0.34 * pulse;
    sx = sx * sc;
    sy = sy * sc;
    tint = vec4<f32>(1.0, 1.0, 1.0, pulse);
  }

  let p = (dir * sx + perp * sy) * u.scale;
  let world = vec2<f32>(boid.x + p.x / u.aspect, boid.y + p.y);

  var out: SpriteOut;
  out.pos = vec4<f32>(world, 0.0, 1.0);
  out.uv = uv;
  out.tint = tint;
  return out;
}

@fragment
fn fs_main(in: SpriteOut) -> @location(0) vec4<f32> {
  let c = textureSample(spriteTex, spriteSamp, in.uv) * in.tint;
  if (c.a < 0.03) { discard; }
  return c;
}

struct SparkOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) local: vec2<f32>,
  @location(1) life: f32,
};

@vertex
fn vs_spark(
  @location(0) localPt: vec2<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) spark: vec4<f32>, // x, y, life (0..1), size
) -> SparkOut {
  let sz = spark.w * (0.4 + 0.9 * spark.z);
  let world = vec2<f32>(spark.x + (localPt.x * sz) / u.aspect, spark.y + localPt.y * sz);
  var out: SparkOut;
  out.pos = vec4<f32>(world, 0.0, 1.0);
  out.local = localPt;
  out.life = spark.z;
  return out;
}

@fragment
fn fs_spark(in: SparkOut) -> @location(0) vec4<f32> {
  let d = length(in.local);
  if (d > 1.0 || in.life <= 0.01) { discard; }
  let glow = pow(1.0 - d, 2.0) * in.life;
  let col = mix(vec3<f32>(1.0, 0.35, 0.15), vec3<f32>(1.0, 0.97, 0.72), glow);
  return vec4<f32>(col, glow);
}
`;

const QUAD_VERTS = new Float32Array([
  -1.0, -1.0, 0.0, 1.0,
   1.0, -1.0, 1.0, 1.0,
   1.0,  1.0, 1.0, 0.0,
  -1.0, -1.0, 0.0, 1.0,
   1.0,  1.0, 1.0, 0.0,
  -1.0,  1.0, 0.0, 0.0,
]);

function hexToRgb01(hex) {
  const s = String(hex || "#38bdf8").replace("#", "");
  if (s.length !== 6) return [0.22, 0.74, 0.97];
  return [
    parseInt(s.slice(0, 2), 16) / 255,
    parseInt(s.slice(2, 4), 16) / 255,
    parseInt(s.slice(4, 6), 16) / 255,
  ];
}

export function spriteScaleForCount(activeCount) {
  if (activeCount <= 35) return 0.095;
  if (activeCount <= 70) return 0.072;
  if (activeCount <= 180) return 0.054;
  if (activeCount <= 320) return 0.040;
  if (activeCount <= 460) return 0.033;
  return 0.028;
}

const _telViewCache = new WeakMap();
function getCachedTelViews(buf) {
  let v = _telViewCache.get(buf);
  if (!v) {
    v = {
      telI32: new Int32Array(buf, PTR_TELEMETRY, 6),
      telF32: new Float32Array(buf, PTR_TELEMETRY, 6),
      boidsA: new Float32Array(buf, PTR_BOIDS_A, 16),
      boidsB: new Float32Array(buf, PTR_BOIDS_B, 16),
    };
    _telViewCache.set(buf, v);
  }
  return v;
}

// O(1) read of live telemetry computed directly inside Rattle WASM (`PTR_TELEMETRY = 0x0680`).
export function getSabTelemetry(memory, boidPtr, activeCount) {
  const n = Math.max(1, Math.min(BOID_COUNT, activeCount));
  const { telI32, telF32, boidsA, boidsB } = getCachedTelViews(memory.buffer);
  const boids = boidPtr === PTR_BOIDS_A ? boidsA : boidsB;
  const sample = [];
  for (let i = 0; i < Math.min(4, n); i++) {
    const b = i * 4;
    sample.push(
      `#${i} pos=(${boids[b].toFixed(2)}, ${boids[b + 1].toFixed(2)}) vel=(${boids[b + 2].toFixed(2)}, ${boids[b + 3].toFixed(2)})`
    );
  }
  return {
    neighbors: telI32[0],
    collisions: telI32[1],
    avgSpeed: telF32[2],
    kineticEnergy: telF32[3],
    activeSparks: telI32[4],
    sample,
  };
}

// Crisp HiDPI 128x128 procedural vector sprite painter (canonical 64x64 coordinate space scaled cleanly)
export function paintSpriteCanvas(spriteCanvas, spriteType = "bird", color1 = "#38bdf8", color2 = "#a78bfa") {
  const ctx = spriteCanvas.getContext("2d");
  const W = spriteCanvas.width;
  const S = 64;
  const cx = 32;
  const cy = 32;
  ctx.clearRect(0, 0, W, W);

  ctx.save();
  ctx.scale(W / S, W / S);

  // Soft colored radial glow behind every sprite
  const halo = ctx.createRadialGradient(cx, cy, S * 0.05, cx, cy, S * 0.48);
  halo.addColorStop(0, `${color1}66`);
  halo.addColorStop(0.55, `${color2}26`);
  halo.addColorStop(1, "rgba(0,0,0,0)");
  ctx.fillStyle = halo;
  ctx.beginPath();
  ctx.arc(cx, cy, S * 0.48, 0, Math.PI * 2);
  ctx.fill();

  if (spriteType === "bird") {
    const g = ctx.createLinearGradient(10, cy, S - 6, cy);
    g.addColorStop(0, color2);
    g.addColorStop(1, color1);
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.moveTo(S - 6, cy);
    ctx.quadraticCurveTo(S * 0.62, cy - 5, S * 0.48, cy - 7);
    ctx.lineTo(S * 0.20, 7);
    ctx.quadraticCurveTo(S * 0.28, cy - 8, S * 0.30, cy - 3);
    ctx.lineTo(8, cy - 6);
    ctx.lineTo(14, cy);
    ctx.lineTo(8, cy + 6);
    ctx.lineTo(S * 0.30, cy + 3);
    ctx.quadraticCurveTo(S * 0.28, cy + 8, S * 0.20, S - 7);
    ctx.lineTo(S * 0.48, cy + 7);
    ctx.quadraticCurveTo(S * 0.62, cy + 5, S - 6, cy);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = "#fff8eb";
    ctx.lineWidth = 1.2;
    ctx.stroke();
  } else if (spriteType === "car") {
    // 1. Thick chunky black rubber bumper ring with ribbed outer edge
    ctx.fillStyle = "#0f172a";
    ctx.strokeStyle = "#475569";
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    ctx.ellipse(cx, cy, 26, 20.5, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Inner bright chrome bumper rail
    ctx.strokeStyle = "#e2e8f0";
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.ellipse(cx, cy, 22, 16.5, 0, 0, Math.PI * 2);
    ctx.stroke();

    // 2. Glossy fiberglass carnival car shell
    const bodyGrad = ctx.createLinearGradient(10, cy - 14, 54, cy + 14);
    bodyGrad.addColorStop(0, color2);
    bodyGrad.addColorStop(0.55, color1);
    bodyGrad.addColorStop(1, "#ffffff");
    ctx.fillStyle = bodyGrad;
    ctx.beginPath();
    ctx.ellipse(cx + 0.5, cy, 19.5, 14, 0, 0, Math.PI * 2);
    ctx.fill();

    // Twin hood racing stripes
    ctx.fillStyle = "rgba(255,255,255,0.45)";
    ctx.fillRect(cx + 8, cy - 3.6, 10, 2.2);
    ctx.fillRect(cx + 8, cy + 1.4, 10, 2.2);

    // 3. Recessed padded cockpit + steering wheel + seat
    ctx.fillStyle = "#0b1120";
    ctx.strokeStyle = "rgba(255,255,255,0.35)";
    ctx.lineWidth = 1.1;
    ctx.beginPath();
    ctx.ellipse(cx - 2.5, cy, 8.8, 7.6, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Padded seat backrest
    ctx.fillStyle = "#334155";
    ctx.beginPath();
    ctx.roundRect(cx - 9.5, cy - 5.2, 4.2, 10.4, 2);
    ctx.fill();

    // Steering wheel
    ctx.strokeStyle = "#cbd5e1";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(cx + 2.2, cy, 3.1, 0, Math.PI * 2);
    ctx.stroke();

    // 4. Curved tinted glass windshield
    ctx.fillStyle = "#bae6fd";
    ctx.beginPath();
    ctx.ellipse(cx + 7.5, cy, 3.2, 7.4, 0, -Math.PI * 0.52, Math.PI * 0.52);
    ctx.fill();

    // 5. Dual glowing front headlights + dual red taillights
    ctx.fillStyle = "#fef08a";
    ctx.beginPath();
    ctx.arc(cx + 18.5, cy - 6.2, 2.7, 0, Math.PI * 2);
    ctx.arc(cx + 18.5, cy + 6.2, 2.7, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = "#fb7185";
    ctx.beginPath();
    ctx.arc(cx - 17.5, cy - 5.5, 2.0, 0, Math.PI * 2);
    ctx.arc(cx - 17.5, cy + 5.5, 2.0, 0, Math.PI * 2);
    ctx.fill();

    // 6. Iconic rear bumper-car power pole spark tip
    ctx.fillStyle = "#f8fafc";
    ctx.strokeStyle = "#38bdf8";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(cx - 13.5, cy, 2.4, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  } else if (spriteType === "fish") {
    const g = ctx.createLinearGradient(10, cy, S - 6, cy);
    g.addColorStop(0, color2);
    g.addColorStop(0.7, color1);
    g.addColorStop(1, "#e0f2fe");
    ctx.fillStyle = g;

    ctx.beginPath();
    ctx.moveTo(20, cy);
    ctx.lineTo(6, cy - 11);
    ctx.lineTo(13, cy);
    ctx.lineTo(6, cy + 11);
    ctx.closePath();
    ctx.fill();

    ctx.beginPath();
    ctx.moveTo(S - 6, cy);
    ctx.quadraticCurveTo(S * 0.62, cy - 13, 18, cy);
    ctx.quadraticCurveTo(S * 0.62, cy + 13, S - 6, cy);
    ctx.closePath();
    ctx.fill();

    ctx.fillStyle = "#0f172a";
    ctx.beginPath();
    ctx.arc(S - 15, cy - 2.5, 2.2, 0, Math.PI * 2);
    ctx.fill();
  } else if (spriteType === "bee") {
    ctx.fillStyle = "rgba(224, 242, 254, 0.72)";
    ctx.beginPath();
    ctx.ellipse(cx + 2, cy - 13, 11, 6, -0.4, 0, Math.PI * 2);
    ctx.ellipse(cx + 2, cy + 13, 11, 6, 0.4, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = color1;
    ctx.beginPath();
    ctx.ellipse(cx, cy, 16, 10, 0, 0, Math.PI * 2);
    ctx.fill();

    ctx.save();
    ctx.beginPath();
    ctx.ellipse(cx, cy, 16, 10, 0, 0, Math.PI * 2);
    ctx.clip();
    ctx.fillStyle = "#0f172a";
    ctx.fillRect(cx - 10, cy - 12, 4.5, 24);
    ctx.fillRect(cx - 1, cy - 12, 4.5, 24);
    ctx.fillRect(cx + 8, cy - 12, 8, 24);
    ctx.restore();

    ctx.fillStyle = "#0f172a";
    ctx.beginPath();
    ctx.moveTo(cx - 15, cy - 2.5);
    ctx.lineTo(cx - 21, cy);
    ctx.lineTo(cx - 15, cy + 2.5);
    ctx.closePath();
    ctx.fill();
  } else if (spriteType === "wolf") {
    const g = ctx.createLinearGradient(10, cy, S - 6, cy);
    g.addColorStop(0, color2);
    g.addColorStop(0.55, color1);
    g.addColorStop(1, "#f8fafc");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.moveTo(S - 5, cy);
    ctx.lineTo(S * 0.56, cy - 11);
    ctx.lineTo(S * 0.36, cy - 21);
    ctx.lineTo(S * 0.32, cy - 8);
    ctx.lineTo(10, cy - 5);
    ctx.lineTo(18, cy);
    ctx.lineTo(10, cy + 5);
    ctx.lineTo(S * 0.32, cy + 8);
    ctx.lineTo(S * 0.36, cy + 21);
    ctx.lineTo(S * 0.56, cy + 11);
    ctx.closePath();
    ctx.fill();

    ctx.fillStyle = "#38bdf8";
    ctx.beginPath();
    ctx.arc(S * 0.62, cy - 4.5, 2.2, 0, Math.PI * 2);
    ctx.arc(S * 0.62, cy + 4.5, 2.2, 0, Math.PI * 2);
    ctx.fill();
  } else if (spriteType === "firefly") {
    ctx.fillStyle = "rgba(254, 249, 195, 0.38)";
    ctx.beginPath();
    ctx.ellipse(cx - 7, cy - 8, 9, 4.5, -0.5, 0, Math.PI * 2);
    ctx.ellipse(cx - 7, cy + 8, 9, 4.5, 0.5, 0, Math.PI * 2);
    ctx.fill();

    const orb = ctx.createRadialGradient(cx + 2, cy, 2, cx + 2, cy, 18);
    orb.addColorStop(0, "#ffffff");
    orb.addColorStop(0.35, color1);
    orb.addColorStop(0.75, `${color2}88`);
    orb.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = orb;
    ctx.beginPath();
    ctx.arc(cx + 2, cy, 18, 0, Math.PI * 2);
    ctx.fill();
  } else {
    const dGrad = ctx.createLinearGradient(8, cy, S - 6, cy);
    dGrad.addColorStop(0, color2);
    dGrad.addColorStop(1, color1);
    ctx.fillStyle = dGrad;
    ctx.beginPath();
    ctx.moveTo(S - 6, cy);
    ctx.lineTo(12, S * 0.22);
    ctx.lineTo(24, cy);
    ctx.lineTo(12, S * 0.78);
    ctx.closePath();
    ctx.fill();
  }

  ctx.restore();
}

export function renderSpriteThumbnail(spriteType, color1, color2) {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  paintSpriteCanvas(c, spriteType, color1, color2);
  return c.toDataURL("image/png");
}

function attachHiDpiResize(canvas) {
  const syncSize = () => {
    const rect = canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
  };
  syncSize();
  if (typeof ResizeObserver !== "undefined") {
    const ro = new ResizeObserver(syncSize);
    ro.observe(canvas);
  }
}

export async function createBoidsRenderer(canvas, memory, maxCount = BOID_COUNT) {
  attachHiDpiResize(canvas);

  const spriteCanvas = document.createElement("canvas");
  spriteCanvas.width = SPRITE_SIZE;
  spriteCanvas.height = SPRITE_SIZE;
  let rotateSprite = true;
  let styleMode = 0;
  let trailLen = 2.0;
  let c1Rgb = hexToRgb01("#fb923c");
  let c2Rgb = hexToRgb01("#6366f1");
  paintSpriteCanvas(spriteCanvas, "bird", "#fb923c", "#6366f1");

  // Persistent zero-allocation SharedArrayBuffer views (allocated ONCE, reused every frame)
  const boidsViewA = new Float32Array(memory.buffer, PTR_BOIDS_A, maxCount * 4);
  const boidsViewB = new Float32Array(memory.buffer, PTR_BOIDS_B, maxCount * 4);
  const sparkGpuView = new Float32Array(memory.buffer, PTR_SPARK_GPU, MAX_SPARKS * 4);
  const telemetryI32 = new Int32Array(memory.buffer, PTR_TELEMETRY, 6);

  if (navigator.gpu) {
    try {
      const adapter = await navigator.gpu.requestAdapter();
      const isSoftware =
        adapter?.isFallbackAdapter ||
        String(adapter?.info?.architecture || "").toLowerCase().includes("swiftshader");
      if (adapter && !isSoftware) {
        const device = await adapter.requestDevice();
        const ctx = canvas.getContext("webgpu");
        if (!ctx) throw new Error("WebGPU canvas context unavailable");

        const format = navigator.gpu.getPreferredCanvasFormat();
        ctx.configure({ device, format, alphaMode: "premultiplied" });

        const module = device.createShaderModule({ code: WGSL_PROGRAM });
        const compInfo = await module.getCompilationInfo();
        const wgslErr = compInfo.messages.find((m) => m.type === "error");
        if (wgslErr) throw new Error(`WGSL compile error: ${wgslErr.message}`);

        const bindGroupLayout = device.createBindGroupLayout({
          entries: [
            { binding: 0, visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, buffer: { type: "uniform" } },
            { binding: 1, visibility: GPUShaderStage.FRAGMENT, sampler: { type: "filtering" } },
            { binding: 2, visibility: GPUShaderStage.FRAGMENT, texture: { sampleType: "float" } },
          ],
        });
        const pipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [bindGroupLayout] });

        const commonBuffers = [
          {
            arrayStride: 16,
            stepMode: "vertex",
            attributes: [
              { shaderLocation: 0, offset: 0, format: "float32x2" },
              { shaderLocation: 1, offset: 8, format: "float32x2" },
            ],
          },
          {
            arrayStride: 16,
            stepMode: "instance",
            attributes: [{ shaderLocation: 2, offset: 0, format: "float32x4" }],
          },
        ];

        const alphaBlend = {
          color: { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" },
          alpha: { srcFactor: "one", dstFactor: "one-minus-src-alpha", operation: "add" },
        };
        const additiveBlend = {
          color: { srcFactor: "src-alpha", dstFactor: "one", operation: "add" },
          alpha: { srcFactor: "one", dstFactor: "one", operation: "add" },
        };

        const trailPipeline = device.createRenderPipeline({
          layout: pipelineLayout,
          vertex: { module, entryPoint: "vs_trail", buffers: commonBuffers },
          fragment: { module, entryPoint: "fs_trail", targets: [{ format, blend: additiveBlend }] },
          primitive: { topology: "triangle-list" },
        });
        const spritePipeline = device.createRenderPipeline({
          layout: pipelineLayout,
          vertex: { module, entryPoint: "vs_main", buffers: commonBuffers },
          fragment: { module, entryPoint: "fs_main", targets: [{ format, blend: alphaBlend }] },
          primitive: { topology: "triangle-list" },
        });
        const sparkPipeline = device.createRenderPipeline({
          layout: pipelineLayout,
          vertex: { module, entryPoint: "vs_spark", buffers: commonBuffers },
          fragment: { module, entryPoint: "fs_spark", targets: [{ format, blend: additiveBlend }] },
          primitive: { topology: "triangle-list" },
        });

        const quadBuf = device.createBuffer({
          size: QUAD_VERTS.byteLength,
          usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
        });
        device.queue.writeBuffer(quadBuf, 0, QUAD_VERTS);

        const instBuf = device.createBuffer({
          size: maxCount * 16,
          usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
        });
        const sparkBuf = device.createBuffer({
          size: MAX_SPARKS * 16,
          usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
        });
        const uBuf = device.createBuffer({
          size: 48, // 12 x f32
          usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
        });

        const spriteTex = device.createTexture({
          size: [SPRITE_SIZE, SPRITE_SIZE, 1],
          format: "rgba8unorm",
          usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT,
        });
        const uploadSprite = () => {
          device.queue.copyExternalImageToTexture(
            { source: spriteCanvas },
            { texture: spriteTex },
            [SPRITE_SIZE, SPRITE_SIZE]
          );
        };
        uploadSprite();

        const sampler = device.createSampler({ magFilter: "linear", minFilter: "linear" });
        const bindGroup = device.createBindGroup({
          layout: bindGroupLayout,
          entries: [
            { binding: 0, resource: { buffer: uBuf } },
            { binding: 1, resource: sampler },
            { binding: 2, resource: spriteTex.createView() },
          ],
        });

        // Persistent non-shared staging buffers for zero-GC GPU uploads
        const staging = new Float32Array(maxCount * 4);
        const sparkStaging = new Float32Array(MAX_SPARKS * 4);
        const uData = new Float32Array(12);
        let gpuLostFallback = null;
        let lastVisualArgs = ["bird", "#38bdf8", "#a78bfa", true, 0, 2.0];

        const webgpuHandle = {
          backend: "WebGPU Zero-Alloc (WGSL)",
          setAgentVisual(spriteType, color1, color2, rotatePref = true, nextStyleMode = 0, nextTrailLen = 2.0) {
            lastVisualArgs = [spriteType, color1, color2, rotatePref, nextStyleMode, nextTrailLen];
            if (gpuLostFallback) {
              gpuLostFallback.setAgentVisual(...lastVisualArgs);
              return;
            }
            rotateSprite = Boolean(rotatePref);
            styleMode = nextStyleMode;
            trailLen = nextTrailLen;
            c1Rgb = hexToRgb01(color1);
            c2Rgb = hexToRgb01(color2);
            paintSpriteCanvas(spriteCanvas, spriteType, color1, color2);
            uploadSprite();
          },
          getSpriteDataUrl() {
            return spriteCanvas.toDataURL("image/png");
          },
          render(boidPtr, activeCount = maxCount, simTime = 0) {
            const n = Math.max(1, Math.min(maxCount, activeCount));
            const w = Math.max(1, canvas.width);
            const h = Math.max(1, canvas.height);

            if (gpuLostFallback) {
              gpuLostFallback.render(boidPtr, n, simTime);
              return;
            }
            // Zero-allocation sliced memcpy from persistent SAB view -> GPU instance buffer
            const srcView = boidPtr === PTR_BOIDS_A ? boidsViewA : boidsViewB;
            staging.set(srcView.subarray(0, n * 4));
            device.queue.writeBuffer(instBuf, 0, staging.buffer, 0, n * 16);

            // Zero-allocation sliced memcpy of WASM-computed GPU sparks directly from PTR_SPARK_GPU
            const nSparks = Math.max(0, Math.min(MAX_SPARKS, telemetryI32[4]));
            if (nSparks > 0) {
              sparkStaging.set(sparkGpuView.subarray(0, nSparks * 4));
              device.queue.writeBuffer(sparkBuf, 0, sparkStaging.buffer, 0, nSparks * 16);
            }

            uData[0] = w / h;
            uData[1] = spriteScaleForCount(n);
            uData[2] = rotateSprite ? 1.0 : 0.0;
            uData[3] = simTime;
            uData[4] = styleMode;
            uData[5] = trailLen;
            uData[6] = c1Rgb[0]; uData[7] = c1Rgb[1]; uData[8] = c1Rgb[2];
            uData[9] = c2Rgb[0]; uData[10] = c2Rgb[1]; uData[11] = c2Rgb[2];
            device.queue.writeBuffer(uBuf, 0, uData);

            const enc = device.createCommandEncoder();
            const pass = enc.beginRenderPass({
              colorAttachments: [{
                view: ctx.getCurrentTexture().createView(),
                clearValue: { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
                loadOp: "clear",
                storeOp: "store",
              }],
            });
            pass.setBindGroup(0, bindGroup);
            pass.setVertexBuffer(0, quadBuf);

            // Pass 1: Velocity-stretched glowing trails
            pass.setPipeline(trailPipeline);
            pass.setVertexBuffer(1, instBuf);
            pass.draw(6, n);

            // Pass 2: Animated instanced HiDPI sprites
            pass.setPipeline(spritePipeline);
            pass.draw(6, n);

            // Pass 3: WASM-driven elastic collision & wall impact sparks
            if (nSparks > 0) {
              pass.setPipeline(sparkPipeline);
              pass.setVertexBuffer(1, sparkBuf);
              pass.draw(6, nSparks);
            }

            pass.end();
            device.queue.submit([enc.finish()]);
          },
        };

        device.lost.then((info) => {
          console.warn("[rattle-webgpu] Device lost, switching to Canvas2D fallback:", info?.message || info?.reason);
          gpuLostFallback = createCanvas2DFallback();
          gpuLostFallback.setAgentVisual(...lastVisualArgs);
          webgpuHandle.backend = "Canvas2D Fallback (GPU Lost)";
        });

        return webgpuHandle;
      }
    } catch (e) {
      console.warn("WebGPU boids init fell back to Canvas2D:", e);
    }
  }

  // Fallback Canvas2D renderer reading the exact same persistent SharedArrayBuffer views
  function createCanvas2DFallback() {
  const ctx2d = canvas.getContext("2d");
  return {
    backend: "Canvas2D Zero-Alloc Fallback",
    setAgentVisual(spriteType, color1, color2, rotatePref = true, nextStyleMode = 0, nextTrailLen = 2.0) {
      rotateSprite = Boolean(rotatePref);
      styleMode = nextStyleMode;
      trailLen = nextTrailLen;
      paintSpriteCanvas(spriteCanvas, spriteType, color1, color2);
    },
    getSpriteDataUrl() {
      return spriteCanvas.toDataURL("image/png");
    },
    render(boidPtr, activeCount = maxCount, simTime = 0) {
      const n = Math.max(1, Math.min(maxCount, activeCount));
      const w = canvas.width, h = canvas.height;
      ctx2d.save();
      ctx2d.globalCompositeOperation = "destination-out";
      ctx2d.fillStyle = "rgba(0, 0, 0, 0.34)";
      ctx2d.fillRect(0, 0, w, h);
      ctx2d.restore();
      const boids = boidPtr === PTR_BOIDS_A ? boidsViewA : boidsViewB;
      const scale = spriteScaleForCount(n);
      const px = Math.max(8, Math.round(scale * h));
      const half = px * 0.5;
      for (let i = 0; i < n; i++) {
        const b = i * 4;
        const x = (boids[b] * 0.5 + 0.5) * w;
        const y = (-boids[b + 1] * 0.5 + 0.5) * h;
        const vx = boids[b + 2];
        const vy = boids[b + 3];
        if (styleMode === 2) {
          ctx2d.globalAlpha = 0.42 + 0.58 * (0.5 + 0.5 * Math.sin(simTime * 2.8 + i * 1.9));
        } else {
          ctx2d.globalAlpha = 1.0;
        }
        if (rotateSprite) {
          ctx2d.save();
          ctx2d.translate(x, y);
          ctx2d.rotate(Math.atan2(-vy, vx));
          ctx2d.drawImage(spriteCanvas, -half, -half, px, px);
          ctx2d.restore();
        } else {
          ctx2d.drawImage(spriteCanvas, x - half, y - half, px, px);
        }
      }
      ctx2d.globalAlpha = 1.0;
      const nSparks = Math.max(0, Math.min(MAX_SPARKS, telemetryI32[4]));
      for (let i = 0; i < nSparks; i++) {
        const sb = i * 4;
        const sx = (sparkGpuView[sb] * 0.5 + 0.5) * w;
        const sy = (-sparkGpuView[sb + 1] * 0.5 + 0.5) * h;
        const life = sparkGpuView[sb + 2];
        const sz = sparkGpuView[sb + 3];
        if (life > 0.01) {
          ctx2d.fillStyle = `rgba(255, 230, 140, ${life})`;
          ctx2d.beginPath();
          ctx2d.arc(sx, sy, Math.max(2, sz * h * 0.4), 0, Math.PI * 2);
          ctx2d.fill();
        }
      }
    },
  };
  }
  return createCanvas2DFallback();
}
