// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency canonical MPBD v5.0 CALS (FP64 ridge-stabilized, iters=6, lambda=1e-5,
// {0,1} LSB-first + offset beta) SQNR & dot-product accuracy test comparing:
//   3x3, 3x2, 3x1, 2x2, 2x1 (weight planes P_w x activation planes P_a)
// with FWHT64 pre-rotation on synthetic ConvNeXt-like weight/activation distributions:
//   1. Gaussian W x Gaussian A
//   2. Heavy-tailed W (2% at 8*sigma) x GELU-like post-activation A
//   3. Uniform W x Heavy-tailed A (2% at 8*sigma)
//
// Build & run:
//   clang -O3 -Wall -Wextra -Werror mpbd_3x1_sqnr.c -lm -o mpbd_3x1_sqnr

#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <math.h>
#include <string.h>

#define BLK 64
#define MAX_P 4

static uint64_t rng_state = 0x9E3779B97F4A7C15ULL;
static double rand_u(void) {
    uint64_t x = rng_state;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    rng_state = x;
    return (double)(x * 2685821657736338717ULL >> 11) * (1.0 / 9007199254740992.0);
}
static double rand_n(void) {
    double u1 = rand_u(); if (u1 < 1e-12) u1 = 1e-12;
    double u2 = rand_u();
    return sqrt(-2.0 * log(u1)) * cos(6.28318530717958647692 * u2);
}

static void fwht64(double *x) {
    for (int len = 1; len < BLK; len <<= 1) {
        for (int i = 0; i < BLK; i += (len << 1)) {
            for (int j = 0; j < len; j++) {
                double a = x[i + j], b = x[i + j + len];
                x[i + j] = a + b;
                x[i + j + len] = a - b;
            }
        }
    }
    const double inv = 1.0 / 8.0;
    for (int i = 0; i < BLK; i++) x[i] *= inv;
}

// Solve small (M x M) linear system A*x = b via Gaussian elimination with partial pivoting
static int solve_lin(int m, double A[MAX_P+1][MAX_P+1], double b[MAX_P+1], double x[MAX_P+1]) {
    double M[MAX_P+1][MAX_P+2];
    for (int i = 0; i < m; i++) {
        for (int j = 0; j < m; j++) M[i][j] = A[i][j];
        M[i][m] = b[i];
    }
    for (int col = 0; col < m; col++) {
        int piv = col;
        double mx = fabs(M[col][col]);
        for (int r = col + 1; r < m; r++) {
            double v = fabs(M[r][col]);
            if (v > mx) { mx = v; piv = r; }
        }
        if (mx < 1e-15) return 0;
        if (piv != col) {
            for (int j = col; j <= m; j++) {
                double t = M[col][j]; M[col][j] = M[piv][j]; M[piv][j] = t;
            }
        }
        double d = M[col][col];
        for (int j = col; j <= m; j++) M[col][j] /= d;
        for (int r = 0; r < m; r++) {
            if (r == col) continue;
            double f = M[r][col];
            for (int j = col; j <= m; j++) M[r][j] -= f * M[col][j];
        }
    }
    for (int i = 0; i < m; i++) x[i] = M[i][m];
    return 1;
}

// Canonical FP64 ridge-stabilized CALS quantization (iters=6, lambda=1e-5, {0,1} LSB-first + beta)
static void cals_quantize(const double *src, int P, double *q_out, uint64_t planes[MAX_P], double scales[MAX_P], double *beta_out) {
    double mean = 0.0;
    for (int i = 0; i < BLK; i++) mean += src[i];
    mean /= BLK;
    double r[BLK];
    double beta = mean;
    for (int i = 0; i < BLK; i++) r[i] = src[i] - mean;

    // Greedy init: LSB-first order -> initialize MSB down then reverse into LSB-first
    uint8_t bits[MAX_P][BLK];
    double a[MAX_P];
    for (int p = P - 1; p >= 0; p--) {
        double sum_abs = 0.0;
        for (int i = 0; i < BLK; i++) sum_abs += fabs(r[i]);
        double s = sum_abs / BLK;
        if (s < 1e-12) s = 1e-12;
        double alpha = 2.0 * s;
        double b_off = -s;
        for (int i = 0; i < BLK; i++) {
            uint8_t bt = (r[i] >= 0.0) ? 1 : 0;
            bits[p][i] = bt;
            r[i] -= (bt ? alpha : 0.0) + b_off;
        }
        a[p] = alpha;
        beta += b_off;
    }

    // 6 iterations of ridge-stabilized CALS refit + coordinate bit update
    for (int it = 0; it < 6; it++) {
        // Fit [a_0..a_{P-1}, beta] via (B^T B + lambda I) theta = B^T src
        int M = P + 1;
        double G[MAX_P+1][MAX_P+1];
        double rhs[MAX_P+1];
        memset(G, 0, sizeof(G));
        memset(rhs, 0, sizeof(rhs));
        for (int i = 0; i < BLK; i++) {
            double v[MAX_P+1];
            for (int p = 0; p < P; p++) v[p] = (double)bits[p][i];
            v[P] = 1.0;
            for (int p = 0; p < M; p++) {
                rhs[p] += v[p] * src[i];
                for (int q = 0; q < M; q++) G[p][q] += v[p] * v[q];
            }
        }
        for (int p = 0; p < M; p++) G[p][p] += 1e-5;
        double theta[MAX_P+1];
        if (solve_lin(M, G, rhs, theta)) {
            for (int p = 0; p < P; p++) a[p] = theta[p];
            beta = theta[P];
        }
        // Re-assign bits greedily using current scales (MSB down)
        for (int i = 0; i < BLK; i++) r[i] = src[i] - beta;
        for (int p = P - 1; p >= 0; p--) {
            for (int i = 0; i < BLK; i++) {
                double err0 = r[i] * r[i];
                double d1 = r[i] - a[p];
                double err1 = d1 * d1;
                bits[p][i] = (err1 < err0) ? 1 : 0;
                r[i] -= bits[p][i] * a[p];
            }
        }
    }

    // Final refit
    int M = P + 1;
    double G[MAX_P+1][MAX_P+1];
    double rhs[MAX_P+1];
    memset(G, 0, sizeof(G));
    memset(rhs, 0, sizeof(rhs));
    for (int i = 0; i < BLK; i++) {
        double v[MAX_P+1];
        for (int p = 0; p < P; p++) v[p] = (double)bits[p][i];
        v[P] = 1.0;
        for (int p = 0; p < M; p++) {
            rhs[p] += v[p] * src[i];
            for (int q = 0; q < M; q++) G[p][q] += v[p] * v[q];
        }
    }
    for (int p = 0; p < M; p++) G[p][p] += 1e-5;
    double theta[MAX_P+1];
    if (solve_lin(M, G, rhs, theta)) {
        for (int p = 0; p < P; p++) a[p] = theta[p];
        beta = theta[P];
    }

    for (int p = 0; p < P; p++) {
        uint64_t mask = 0;
        for (int i = 0; i < BLK; i++) if (bits[p][i]) mask |= (1ULL << i);
        planes[p] = mask;
        scales[p] = a[p];
    }
    *beta_out = beta;
    for (int i = 0; i < BLK; i++) {
        double s = beta;
        for (int p = 0; p < P; p++) s += ((planes[p] >> i) & 1ULL) * scales[p];
        q_out[i] = s;
    }
}

static double gelu(double x) {
    return 0.5 * x * (1.0 + tanh(0.7978845608028654 * (x + 0.044715 * x * x * x)));
}

static void eval_suite(const char *label, int mode) {
    const int ROWS = 4096;
    const int K_BLKS = 16; // K = 1024 per dot product
    printf("\n=== %s (dots=%d, K=%d, FWHT64 + FP64 CALS iters=6, lam=1e-5) ===\n", label, ROWS, K_BLKS * BLK);
    printf("%-8s %10s %10s %10s %12s\n", "Profile", "W_SQNR(dB)", "A_SQNR(dB)", "Dot_SQNR", "CosineSim");

    struct { int pw, pa; } profs[] = {{3,3}, {3,2}, {3,1}, {2,2}, {2,1}};
    for (size_t ip = 0; ip < sizeof(profs)/sizeof(profs[0]); ip++) {
        int pw = profs[ip].pw, pa = profs[ip].pa;
        double w_sig = 0, w_err = 0, a_sig = 0, a_err = 0;
        double y_sig = 0, y_err = 0, y_dot = 0, y_ref2 = 0, y_hat2 = 0;
        rng_state = 0x123456789ABCDEF0ULL;
        for (int r = 0; r < ROWS; r++) {
            double dot_ref = 0.0, dot_hat = 0.0;
            for (int kb = 0; kb < K_BLKS; kb++) {
                double w[BLK], a[BLK], wq[BLK], aq[BLK];
                uint64_t wp[MAX_P], ap[MAX_P];
                double ws[MAX_P], as[MAX_P], wb, ab;
                for (int i = 0; i < BLK; i++) {
                    if (mode == 0) {
                        w[i] = rand_n();
                        a[i] = rand_n();
                    } else if (mode == 1) {
                        w[i] = (rand_u() < 0.02) ? rand_n() * 8.0 : rand_n();
                        a[i] = gelu(rand_n());
                    } else {
                        w[i] = (rand_u() * 2.0 - 1.0) * 1.7320508;
                        a[i] = (rand_u() < 0.02) ? rand_n() * 8.0 : rand_n();
                    }
                }
                fwht64(w);
                fwht64(a);
                cals_quantize(w, pw, wq, wp, ws, &wb);
                cals_quantize(a, pa, aq, ap, as, &ab);
                for (int i = 0; i < BLK; i++) {
                    w_sig += w[i] * w[i]; w_err += (w[i] - wq[i]) * (w[i] - wq[i]);
                    a_sig += a[i] * a[i]; a_err += (a[i] - aq[i]) * (a[i] - aq[i]);
                    dot_ref += w[i] * a[i];
                    dot_hat += wq[i] * aq[i];
                }
            }
            y_sig += dot_ref * dot_ref;
            y_err += (dot_ref - dot_hat) * (dot_ref - dot_hat);
            y_dot += dot_ref * dot_hat;
            y_ref2 += dot_ref * dot_ref;
            y_hat2 += dot_hat * dot_hat;
        }
        double w_sqnr = 10.0 * log10(w_sig / w_err);
        double a_sqnr = 10.0 * log10(a_sig / a_err);
        double d_sqnr = 10.0 * log10(y_sig / y_err);
        double cosim  = y_dot / sqrt(y_ref2 * y_hat2);
        printf("%dx%d      %9.2f  %9.2f  %9.2f  %11.6f\n", pw, pa, w_sqnr, a_sqnr, d_sqnr, cosim);
    }
}

int main(void) {
    eval_suite("Gaussian W x Gaussian A", 0);
    eval_suite("HeavyTail W (2%@8x) x GELU(N) A", 1);
    eval_suite("Uniform W x HeavyTail A (2%@8x)", 2);
    return 0;
}
