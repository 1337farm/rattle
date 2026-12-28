// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-Python Urtext Studio OMR music-score crop & print-artifact generator.
// Outputs binary UMC1 shards (64x48x2: [glyph_gray, staff_line_mask]) for all 32 exact
// Urtext classes with realistic physical print & scan degradations:
//   - Spills & stains (radial coffee/water blotch + darkened drying ring)
//   - Ink bleed / dilation & faded toner / stroke dropout
//   - Double-strike ghosting, horizontal/vertical printer streaks
//   - Page-curl shadow gradient, uneven illumination, dust/flyspecks, salt-pepper noise
//   - Staff-line tilt, variable spacing/thickness, broken staff segments
//   - Geometric affine jitter (translation, scale, slight rotation)
//
// Build & run:
//   clang -O3 -Wall -Wextra -Werror gen_umc1_music_crops.c -lm -o gen_umc1_music_crops
//   ./gen_umc1_music_crops --out train.umc1 --count 16384 --seed 1337 --artifact-rate 0.85

#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <math.h>

#define H 64
#define W 48
#define C 2
#define NUM_CLASSES 32

static uint64_t g_rng = 0x9E3779B97F4A7C15ULL;
static float rng_u(void) {
    uint64_t x = g_rng;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    g_rng = x;
    return (float)((x * 2685821657736338717ULL) >> 40) / (float)(1ULL << 24);
}
static float rng_r(float lo, float hi) { return lo + (hi - lo) * rng_u(); }
static float rng_n(void) {
    float u1 = rng_u(); if (u1 < 1e-6f) u1 = 1e-6f;
    return sqrtf(-2.0f * logf(u1)) * cosf(6.2831853f * rng_u());
}

static inline float clamp01(float v) { return v < 0.0f ? 0.0f : (v > 1.0f ? 1.0f : v); }

static void draw_line(float *img, float x0, float y0, float x1, float y1, float thick, float val) {
    float dx = x1 - x0, dy = y1 - y0;
    float len2 = dx * dx + dy * dy + 1e-6f;
    for (int y = 0; y < H; y++) {
        for (int x = 0; x < W; x++) {
            float t = ((x - x0) * dx + (y - y0) * dy) / len2;
            if (t < 0.0f) t = 0.0f;
            if (t > 1.0f) t = 1.0f;
            float px = x0 + t * dx, py = y0 + t * dy;
            float d = sqrtf((x - px) * (x - px) + (y - py) * (y - py));
            if (d < thick) {
                float a = clamp01(1.0f - (d - thick * 0.5f) / (thick * 0.5f + 0.3f));
                float *p = &img[y * W + x];
                if (val * a > *p) *p = val * a;
            }
        }
    }
}

static void draw_ellipse(float *img, float cx, float cy, float rx, float ry, float ang, int filled, float thick, float val) {
    float ca = cosf(ang), sa = sinf(ang);
    for (int y = 0; y < H; y++) {
        for (int x = 0; x < W; x++) {
            float dx = x - cx, dy = y - cy;
            float u = (dx * ca + dy * sa) / rx;
            float v = (-dx * sa + dy * ca) / ry;
            float r = sqrtf(u * u + v * v);
            float hit = 0.0f;
            if (filled) {
                if (r < 1.05f) hit = clamp01((1.05f - r) * 5.0f);
            } else {
                float d = fabsf(r - 1.0f);
                if (d < thick) hit = clamp01(1.0f - d / thick);
            }
            if (hit > 0.0f) {
                float *p = &img[y * W + x];
                if (val * hit > *p) *p = val * hit;
            }
        }
    }
}

// Render all 32 exact Urtext Studio music symbols into ink plane [H*W]
static void render_symbol(float *ink, uint8_t cls) {
    float cx = 24.0f + rng_r(-2.5f, 2.5f);
    float cy = 32.0f + rng_r(-3.0f, 3.0f);
    float sc = rng_r(0.86f, 1.14f);
    switch (cls) {
        case 0: // clef_treble
            draw_line(ink, cx, cy - 18*sc, cx - 2*sc, cy + 16*sc, 1.4f*sc, 1.0f);
            draw_ellipse(ink, cx + 1*sc, cy - 8*sc, 4.5f*sc, 7.5f*sc, -0.2f, 0, 0.35f, 1.0f);
            draw_ellipse(ink, cx, cy + 6*sc, 6.5f*sc, 6.5f*sc, 0.1f, 0, 0.32f, 1.0f);
            break;
        case 1: // clef_bass
            draw_ellipse(ink, cx - 4*sc, cy - 6*sc, 3.2f*sc, 3.2f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_ellipse(ink, cx - 1*sc, cy + 1*sc, 7.0f*sc, 8.0f*sc, 0.3f, 0, 0.35f, 1.0f);
            draw_ellipse(ink, cx + 8*sc, cy - 6*sc, 1.7f*sc, 1.7f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_ellipse(ink, cx + 8*sc, cy + 1*sc, 1.7f*sc, 1.7f*sc, 0.0f, 1, 0.0f, 1.0f);
            break;
        case 2: // clef_alto
            draw_line(ink, cx - 6*sc, cy - 14*sc, cx - 6*sc, cy + 14*sc, 2.0f*sc, 1.0f);
            draw_line(ink, cx - 2*sc, cy - 14*sc, cx - 2*sc, cy + 14*sc, 1.1f*sc, 1.0f);
            draw_ellipse(ink, cx + 4*sc, cy - 6*sc, 5.0f*sc, 5.5f*sc, 0.0f, 0, 0.35f, 1.0f);
            draw_ellipse(ink, cx + 4*sc, cy + 6*sc, 5.0f*sc, 5.5f*sc, 0.0f, 0, 0.35f, 1.0f);
            break;
        case 3: // clef_tenor
            draw_line(ink, cx - 6*sc, cy - 18*sc, cx - 6*sc, cy + 10*sc, 2.0f*sc, 1.0f);
            draw_line(ink, cx - 2*sc, cy - 18*sc, cx - 2*sc, cy + 10*sc, 1.1f*sc, 1.0f);
            draw_ellipse(ink, cx + 4*sc, cy - 10*sc, 5.0f*sc, 5.5f*sc, 0.0f, 0, 0.35f, 1.0f);
            draw_ellipse(ink, cx + 4*sc, cy + 2*sc, 5.0f*sc, 5.5f*sc, 0.0f, 0, 0.35f, 1.0f);
            break;
        case 4: // acc_#
            draw_line(ink, cx - 3*sc, cy - 12*sc, cx - 3*sc, cy + 12*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx + 3*sc, cy - 13*sc, cx + 3*sc, cy + 11*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx - 7*sc, cy - 3*sc, cx + 7*sc, cy - 5*sc, 1.6f*sc, 1.0f);
            draw_line(ink, cx - 7*sc, cy + 5*sc, cx + 7*sc, cy + 3*sc, 1.6f*sc, 1.0f);
            break;
        case 5: // acc_b
            draw_line(ink, cx - 3*sc, cy - 15*sc, cx - 3*sc, cy + 9*sc, 1.2f*sc, 1.0f);
            draw_ellipse(ink, cx + 1.5f*sc, cy + 3.5f*sc, 4.5f*sc, 5.5f*sc, -0.25f, 0, 0.35f, 1.0f);
            break;
        case 6: // acc_n
            draw_line(ink, cx - 3*sc, cy - 14*sc, cx - 3*sc, cy + 6*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx + 3*sc, cy - 6*sc, cx + 3*sc, cy + 14*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx - 3*sc, cy - 4*sc, cx + 3*sc, cy - 6*sc, 1.5f*sc, 1.0f);
            draw_line(ink, cx - 3*sc, cy + 6*sc, cx + 3*sc, cy + 4*sc, 1.5f*sc, 1.0f);
            break;
        case 7: // acc_##
            draw_line(ink, cx - 6*sc, cy - 6*sc, cx + 6*sc, cy + 6*sc, 1.3f*sc, 1.0f);
            draw_line(ink, cx - 6*sc, cy + 6*sc, cx + 6*sc, cy - 6*sc, 1.3f*sc, 1.0f);
            draw_ellipse(ink, cx - 5*sc, cy - 5*sc, 2.0f*sc, 2.0f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_ellipse(ink, cx + 5*sc, cy - 5*sc, 2.0f*sc, 2.0f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_ellipse(ink, cx - 5*sc, cy + 5*sc, 2.0f*sc, 2.0f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_ellipse(ink, cx + 5*sc, cy + 5*sc, 2.0f*sc, 2.0f*sc, 0.0f, 1, 0.0f, 1.0f);
            break;
        case 8: // acc_bb
            draw_line(ink, cx - 7*sc, cy - 14*sc, cx - 7*sc, cy + 8*sc, 1.1f*sc, 1.0f);
            draw_ellipse(ink, cx - 3.5f*sc, cy + 3*sc, 3.5f*sc, 4.5f*sc, -0.25f, 0, 0.35f, 1.0f);
            draw_line(ink, cx + 1*sc, cy - 14*sc, cx + 1*sc, cy + 8*sc, 1.1f*sc, 1.0f);
            draw_ellipse(ink, cx + 4.5f*sc, cy + 3*sc, 3.5f*sc, 4.5f*sc, -0.25f, 0, 0.35f, 1.0f);
            break;
        case 9: // nh_solid
            draw_ellipse(ink, cx, cy, 6.2f*sc, 4.5f*sc, -0.35f, 1, 0.0f, 1.0f);
            if (rng_u() < 0.7f) draw_line(ink, cx + 5*sc, cy, cx + 5*sc, cy - 22*sc, 1.1f*sc, 1.0f);
            break;
        case 10: // nh_half
            draw_ellipse(ink, cx, cy, 6.5f*sc, 4.7f*sc, -0.35f, 0, 0.38f, 1.0f);
            draw_line(ink, cx + 5.5f*sc, cy, cx + 5.5f*sc, cy - 22*sc, 1.1f*sc, 1.0f);
            break;
        case 11: // nh_whole
            draw_ellipse(ink, cx, cy, 7.2f*sc, 4.8f*sc, 0.0f, 0, 0.42f, 1.0f);
            break;
        case 12: // rest_1_2
            for (int y = (int)(cy - 3*sc); y <= (int)(cy + 3*sc); y++)
                for (int x = (int)(cx - 7*sc); x <= (int)(cx + 7*sc); x++)
                    if (y >= 0 && y < H && x >= 0 && x < W) ink[y * W + x] = 1.0f;
            break;
        case 13: // rest_4
            draw_line(ink, cx - 3*sc, cy - 11*sc, cx + 3*sc, cy - 4*sc, 1.4f*sc, 1.0f);
            draw_line(ink, cx + 3*sc, cy - 4*sc, cx - 3*sc, cy + 3*sc, 1.9f*sc, 1.0f);
            draw_line(ink, cx - 3*sc, cy + 3*sc, cx + 3*sc, cy + 10*sc, 1.4f*sc, 1.0f);
            break;
        case 14: // rest_8
            draw_ellipse(ink, cx - 2*sc, cy - 5*sc, 2.5f*sc, 2.5f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_line(ink, cx + 4*sc, cy - 6*sc, cx - 2*sc, cy + 10*sc, 1.3f*sc, 1.0f);
            break;
        case 15: // rest_16_plus
            draw_ellipse(ink, cx - 2*sc, cy - 7*sc, 2.3f*sc, 2.3f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_ellipse(ink, cx - 4*sc, cy - 1*sc, 2.3f*sc, 2.3f*sc, 0.0f, 1, 0.0f, 1.0f);
            draw_line(ink, cx + 4*sc, cy - 8*sc, cx - 4*sc, cy + 12*sc, 1.2f*sc, 1.0f);
            break;
        case 16: // flag_8
            draw_line(ink, cx - 4*sc, cy - 14*sc, cx - 4*sc, cy + 14*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx - 4*sc, cy - 14*sc, cx + 6*sc, cy - 4*sc, 1.8f*sc, 1.0f);
            break;
        case 17: // flag_16
            draw_line(ink, cx - 4*sc, cy - 15*sc, cx - 4*sc, cy + 14*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx - 4*sc, cy - 15*sc, cx + 6*sc, cy - 6*sc, 1.6f*sc, 1.0f);
            draw_line(ink, cx - 4*sc, cy - 8*sc,  cx + 6*sc, cy + 1*sc, 1.6f*sc, 1.0f);
            break;
        case 18: // flag_32_plus
            draw_line(ink, cx - 4*sc, cy - 16*sc, cx - 4*sc, cy + 14*sc, 1.1f*sc, 1.0f);
            draw_line(ink, cx - 4*sc, cy - 16*sc, cx + 6*sc, cy - 8*sc, 1.4f*sc, 1.0f);
            draw_line(ink, cx - 4*sc, cy - 10*sc, cx + 6*sc, cy - 2*sc, 1.4f*sc, 1.0f);
            draw_line(ink, cx - 4*sc, cy - 4*sc,  cx + 6*sc, cy + 4*sc, 1.4f*sc, 1.0f);
            break;
        case 19: case 20: case 21: case 22: case 23: { // digits 2,3,4,6,8
            float d = (float)(cls - 19);
            draw_ellipse(ink, cx, cy - 5*sc, 5.2f*sc, 5.0f*sc, 0.0f, 0, 0.35f, 1.0f);
            if (d >= 1.0f) draw_ellipse(ink, cx, cy + 5*sc, 5.5f*sc, 5.2f*sc, 0.0f, 0, 0.35f, 1.0f);
            if (d == 0.0f || d == 2.0f) draw_line(ink, cx - 5*sc, cy + 9*sc, cx + 6*sc, cy + 9*sc, 1.5f*sc, 1.0f);
            if (d == 2.0f) draw_line(ink, cx + 4*sc, cy - 10*sc, cx + 4*sc, cy + 10*sc, 1.4f*sc, 1.0f);
            if (d == 3.0f) draw_line(ink, cx - 5*sc, cy - 10*sc, cx - 5*sc, cy + 6*sc, 1.4f*sc, 1.0f);
            break;
        }
        case 24: // time_C
            draw_ellipse(ink, cx, cy, 7.5f*sc, 8.5f*sc, 0.0f, 0, 0.35f, 1.0f);
            for (int y = 0; y < H; y++)
                for (int x = (int)(cx + 2*sc); x < W; x++) ink[y * W + x] *= 0.1f;
            break;
        case 25: case 26: case 27: case 28: { // dynamics p, f, mp/mf, pp/ff
            int nbars = (cls == 28) ? 2 : 1;
            for (int k = 0; k < nbars; k++) {
                float ox = (nbars == 2) ? (k == 0 ? -5*sc : 5*sc) : 0.0f;
                draw_line(ink, cx + ox, cy - 10*sc, cx + ox - 2*sc, cy + 11*sc, 1.6f*sc, 1.0f);
                if (cls == 25 || cls == 27) draw_ellipse(ink, cx + ox + 2*sc, cy - 2*sc, 4.0f*sc, 5.0f*sc, -0.2f, 0, 0.38f, 1.0f);
                if (cls == 26 || cls == 28) draw_line(ink, cx + ox - 4*sc, cy - 1*sc, cx + ox + 4*sc, cy - 2*sc, 1.4f*sc, 1.0f);
            }
            break;
        }
        case 29: // NONE_DUST_STAFF
            for (int k = 0; k < 4; k++) {
                draw_ellipse(ink, rng_r(4, 44), rng_r(4, 60), rng_r(0.8f, 2.0f), rng_r(0.8f, 2.0f), 0.0f, 1, 0.0f, rng_r(0.4f, 1.0f));
            }
            break;
        case 30: // TEXT_LYRIC
            for (int k = 0; k < 3; k++) {
                float lx = 10.0f + k * 10.0f;
                draw_line(ink, lx, cy - 4*sc, lx + 6*sc, cy + 4*sc, 1.0f, 0.9f);
                draw_line(ink, lx, cy + 4*sc, lx + 6*sc, cy - 4*sc, 1.0f, 0.9f);
            }
            break;
        default: // OTHER_SYMBOL
            draw_line(ink, cx - 10*sc, cy - 8*sc, cx + 10*sc, cy - 2*sc, 1.8f*sc, 1.0f);
            draw_line(ink, cx - 10*sc, cy + 2*sc, cx + 10*sc, cy + 8*sc, 1.8f*sc, 1.0f);
            break;
    }
}

static void apply_artifacts(float *ink, float *staff, float art_rate) {
    // 1) Staff lines (with tilt, variable spacing, broken segments)
    float y_base = 16.0f + rng_r(-4.0f, 4.0f);
    float spacing = 7.0f + rng_r(-1.2f, 1.5f);
    float tilt = rng_r(-0.07f, 0.07f);
    float sthick = rng_r(0.55f, 1.15f);
    int broken = (rng_u() < art_rate * 0.35f);
    for (int l = 0; l < 5; l++) {
        for (int x = 0; x < W; x++) {
            if (broken && rng_u() < 0.08f) continue;
            float ly = y_base + l * spacing + (x - 24.0f) * tilt;
            for (int y = 0; y < H; y++) {
                float d = fabsf((float)y - ly);
                if (d < sthick) {
                    float a = clamp01(1.0f - d / sthick);
                    if (a > staff[y * W + x]) staff[y * W + x] = a;
                }
            }
        }
    }

    // 2) Ink bleed / dilation (print over-inking)
    if (rng_u() < art_rate * 0.40f) {
        float tmp[H * W];
        memcpy(tmp, ink, sizeof(tmp));
        float str = rng_r(0.25f, 0.70f);
        for (int y = 1; y < H - 1; y++) {
            for (int x = 1; x < W - 1; x++) {
                float m = fmaxf(fmaxf(tmp[(y-1)*W+x], tmp[(y+1)*W+x]),
                                fmaxf(tmp[y*W+x-1], tmp[y*W+x+1]));
                if (m * str > ink[y * W + x]) ink[y * W + x] = m * str;
            }
        }
    }

    // 3) Double-strike / ghosting print error
    if (rng_u() < art_rate * 0.25f) {
        int ox = (rng_u() < 0.5f) ? 1 : -1;
        int oy = (rng_u() < 0.5f) ? 1 : 0;
        float gval = rng_r(0.20f, 0.45f);
        for (int y = 1; y < H - 1; y++) {
            for (int x = 1; x < W - 1; x++) {
                float gv = ink[(y - oy) * W + (x - ox)] * gval;
                if (gv > ink[y * W + x]) ink[y * W + x] = gv;
            }
        }
    }

    // 4) Faded toner / dropout streaks
    if (rng_u() < art_rate * 0.35f) {
        float fade = rng_r(0.45f, 0.80f);
        for (int i = 0; i < H * W; i++) ink[i] *= fade;
        if (rng_u() < 0.5f) {
            int sy = (int)rng_r(4, H - 5);
            for (int x = 0; x < W; x++) ink[sy * W + x] *= rng_r(0.1f, 0.4f);
        } else {
            int sx = (int)rng_r(4, W - 5);
            for (int y = 0; y < H; y++) ink[y * W + sx] *= rng_r(0.1f, 0.4f);
        }
    }

    // 5) Merge ink + staff
    for (int i = 0; i < H * W; i++) {
        if (staff[i] * 0.78f > ink[i]) ink[i] = staff[i] * 0.78f;
    }

    // 6) Coffee / ink spill stain with darkened drying rim
    if (rng_u() < art_rate * 0.30f) {
        float sx = rng_r(4.0f, W - 4.0f), sy = rng_r(4.0f, H - 4.0f);
        float sr = rng_r(6.0f, 18.0f);
        float sstr = rng_r(0.18f, 0.52f);
        for (int y = 0; y < H; y++) {
            for (int x = 0; x < W; x++) {
                float r = sqrtf((x - sx) * (x - sx) + (y - sy) * (y - sy)) / sr;
                if (r < 1.1f) {
                    float rim = expf(-((r - 0.92f) * (r - 0.92f)) / 0.015f) * 1.4f;
                    float fill = (r < 0.92f) ? 0.55f : 0.0f;
                    ink[y * W + x] = clamp01(ink[y * W + x] + sstr * (fill + rim));
                }
            }
        }
    }

    // 7) Page-curl / uneven lighting gradient
    if (rng_u() < art_rate * 0.55f) {
        float gx = rng_r(-0.22f, 0.22f), gy = rng_r(-0.22f, 0.22f);
        for (int y = 0; y < H; y++) {
            for (int x = 0; x < W; x++) {
                float shade = gx * ((float)x / W - 0.5f) + gy * ((float)y / H - 0.5f);
                ink[y * W + x] = clamp01(ink[y * W + x] + shade);
            }
        }
    }

    // 8) Dust/flyspecks & Gaussian scanner noise
    if (rng_u() < art_rate * 0.70f) {
        float sig = rng_r(0.02f, 0.08f);
        for (int i = 0; i < H * W; i++) ink[i] = clamp01(ink[i] + rng_n() * sig);
        int specks = (int)rng_r(0, 8);
        for (int k = 0; k < specks; k++) {
            int px = (int)rng_r(0, W - 1), py = (int)rng_r(0, H - 1);
            ink[py * W + px] = rng_u() < 0.5f ? 1.0f : 0.0f;
        }
    }
}

int main(int argc, char **argv) {
    const char *out_path = "train.umc1";
    uint32_t count = 16384;
    uint64_t seed = 1337;
    float art_rate = 0.85f;
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--out") == 0 && i + 1 < argc) out_path = argv[++i];
        else if (strcmp(argv[i], "--count") == 0 && i + 1 < argc) count = (uint32_t)strtoul(argv[++i], NULL, 10);
        else if (strcmp(argv[i], "--seed") == 0 && i + 1 < argc) seed = strtoull(argv[++i], NULL, 10);
        else if (strcmp(argv[i], "--artifact-rate") == 0 && i + 1 < argc) art_rate = (float)atof(argv[++i]);
    }
    g_rng = seed ^ 0x9E3779B97F4A7C15ULL;
    FILE *f = fopen(out_path, "wb");
    if (!f) { fprintf(stderr, "Failed to open %s\n", out_path); return 1; }
    uint32_t hdr[8] = {0x31434D55u, 1u, count, H, W, C, NUM_CLASSES, 0u};
    fwrite(hdr, 4, 8, f);

    uint8_t rec_hdr[4] = {0, 0, 0, 0};
    uint8_t out_pix[H * W * C];
    float ink[H * W], staff[H * W];
    for (uint32_t i = 0; i < count; i++) {
        uint8_t cls = (uint8_t)(i % NUM_CLASSES);
        memset(ink, 0, sizeof(ink));
        memset(staff, 0, sizeof(staff));
        render_symbol(ink, cls);
        apply_artifacts(ink, staff, art_rate);
        for (int p = 0; p < H * W; p++) {
            out_pix[p * 2]     = (uint8_t)(clamp01(ink[p]) * 255.0f + 0.5f);
            out_pix[p * 2 + 1] = (uint8_t)(clamp01(staff[p]) * 255.0f + 0.5f);
        }
        rec_hdr[0] = cls;
        fwrite(rec_hdr, 1, 4, f);
        fwrite(out_pix, 1, sizeof(out_pix), f);
    }
    fclose(f);
    printf("UMC1_GEN_OK path=%s count=%u classes=%d shape=%dx%dx%d artifact_rate=%.2f\n",
           out_path, count, NUM_CLASSES, H, W, C, art_rate);
    return 0;
}
