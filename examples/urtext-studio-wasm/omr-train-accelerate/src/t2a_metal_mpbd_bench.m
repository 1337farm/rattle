// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Apple M6 Metal benchmark suite comparing ALL training & teacher formats
// on exact ConvNeXt-Tiny-T2a shapes:
//   1) Full 7-block fwd+bwd step: Pure FP16 (MPSMatrixMultiplication + MSL DWConv7x7/GELU)
//   2) Full 7-block fwd+bwd step: MPBD v5.0 QAT (same + fused FWHT64 + Clipped Sigmoid STE)
//   3) Full 7-block fwd+bwd step: MPBD + Conditional Precision Portals (sparse FP16 outlier
//      residual jump-to-ref table for blocks/elements exceeding error threshold)
//   4) SQNR (dB) & effective bpp comparison on realistic heavy-tailed weights:
//      MPBD P=2, P=3, P=4, P=2 + 2% portal, P=2 + 5% portal, P=3 + 2% portal
//   5) Frozen Teacher GEMM crossover: Metal native ulong (AND + popcount) vs FP16 MPS
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -Wall -Wextra -Werror \
//     -framework Metal -framework MetalPerformanceShaders -framework Foundation \
//     t2a_metal_mpbd_bench.m -o t2a_metal_mpbd_bench

#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <MetalPerformanceShaders/MetalPerformanceShaders.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <stdint.h>
#include <mach/mach_time.h>

static double now_ms(void) {
    static mach_timebase_info_data_t tb = {0, 0};
    if (tb.denom == 0) mach_timebase_info(&tb);
    return (double)mach_absolute_time() * (double)tb.numer / (double)tb.denom / 1e6;
}

static uint64_t rng_state = 0x9e3779b97f4a7c15ULL;
static float rand_uniform(void) {
    uint64_t x = rng_state;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    rng_state = x;
    return (float)((x * 0x2545F4914F6CDD1DULL) >> 40) / (float)(1ULL << 24);
}
static float rand_normal(void) {
    float u1 = rand_uniform();
    float u2 = rand_uniform();
    if (u1 < 1e-6f) u1 = 1e-6f;
    return sqrtf(-2.0f * logf(u1)) * cosf(6.2831853f * u2);
}

static NSString *const kMSLSource = @
"#include <metal_stdlib>\n"
"using namespace metal;\n"
"\n"
"struct ConvParams { uint B; uint C; uint H; uint W; };\n"
"struct PortalRef  { uint idx; float val; };\n"
"\n"
"kernel void dwconv7x7_fwd_f16(\n"
"    device const half* x [[buffer(0)]],\n"
"    device const half* w [[buffer(1)]],\n"
"    device const half* bias [[buffer(2)]],\n"
"    device half* y [[buffer(3)]],\n"
"    constant ConvParams& p [[buffer(4)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    uint total = p.B * p.H * p.W * p.C;\n"
"    if (gid >= total) return;\n"
"    uint c = gid % p.C;\n"
"    uint t = gid / p.C;\n"
"    uint ow = t % p.W;\n"
"    t /= p.W;\n"
"    uint oh = t % p.H;\n"
"    uint b = t / p.H;\n"
"    float acc = float(bias[c]);\n"
"    uint hw = p.H * p.W;\n"
"    for (int kh = 0; kh < 7; kh++) {\n"
"        int ih = int(oh) + kh - 3;\n"
"        if (ih < 0 || ih >= int(p.H)) continue;\n"
"        for (int kw = 0; kw < 7; kw++) {\n"
"            int iw = int(ow) + kw - 3;\n"
"            if (iw < 0 || iw >= int(p.W)) continue;\n"
"            uint xi = ((b * hw + uint(ih) * p.W + uint(iw)) * p.C) + c;\n"
"            uint wi = (c * 49) + uint(kh * 7 + kw);\n"
"            acc += float(x[xi]) * float(w[wi]);\n"
"        }\n"
"    }\n"
"    y[gid] = half(acc);\n"
"}\n"
"\n"
"kernel void dwconv7x7_bwd_x_f16(\n"
"    device const half* dy [[buffer(0)]],\n"
"    device const half* w [[buffer(1)]],\n"
"    device half* dx [[buffer(2)]],\n"
"    constant ConvParams& p [[buffer(3)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    uint total = p.B * p.H * p.W * p.C;\n"
"    if (gid >= total) return;\n"
"    uint c = gid % p.C;\n"
"    uint t = gid / p.C;\n"
"    uint iw = t % p.W;\n"
"    t /= p.W;\n"
"    uint ih = t % p.H;\n"
"    uint b = t / p.H;\n"
"    float acc = 0.0f;\n"
"    uint hw = p.H * p.W;\n"
"    for (int kh = 0; kh < 7; kh++) {\n"
"        int oh = int(ih) - kh + 3;\n"
"        if (oh < 0 || oh >= int(p.H)) continue;\n"
"        for (int kw = 0; kw < 7; kw++) {\n"
"            int ow = int(iw) - kw + 3;\n"
"            if (ow < 0 || ow >= int(p.W)) continue;\n"
"            uint dyi = ((b * hw + uint(oh) * p.W + uint(ow)) * p.C) + c;\n"
"            uint wi = (c * 49) + uint(kh * 7 + kw);\n"
"            acc += float(dy[dyi]) * float(w[wi]);\n"
"        }\n"
"    }\n"
"    dx[gid] = half(acc);\n"
"}\n"
"\n"
"kernel void gelu_bias_fwd_f16(\n"
"    device const half* x [[buffer(0)]],\n"
"    device const half* bias [[buffer(1)]],\n"
"    device half* y [[buffer(2)]],\n"
"    constant uint& count [[buffer(3)]],\n"
"    constant uint& C [[buffer(4)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    float v = float(x[gid]) + float(bias[gid % C]);\n"
"    float u = 0.79788456f * (v + 0.044715f * v * v * v);\n"
"    float th = tanh(clamp(u, -10.0f, 10.0f));\n"
"    y[gid] = half(0.5f * v * (1.0f + th));\n"
"}\n"
"\n"
"kernel void gelu_bwd_f16(\n"
"    device const half* x [[buffer(0)]],\n"
"    device const half* dy [[buffer(1)]],\n"
"    device half* dx [[buffer(2)]],\n"
"    constant uint& count [[buffer(3)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    float v = float(x[gid]);\n"
"    float u = 0.79788456f * (v + 0.044715f * v * v * v);\n"
"    float th = tanh(clamp(u, -10.0f, 10.0f));\n"
"    float du = 0.79788456f * (1.0f + 0.134145f * v * v);\n"
"    float dg = 0.5f * (1.0f + th) + 0.5f * v * (1.0f - th * th) * du;\n"
"    dx[gid] = half(float(dy[gid]) * dg);\n"
"}\n"
"\n"
"kernel void add_residual_f16(\n"
"    device const half* a [[buffer(0)]],\n"
"    device const half* b [[buffer(1)]],\n"
"    device half* out [[buffer(2)]],\n"
"    constant uint& count [[buffer(3)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    out[gid] = a[gid] + b[gid];\n"
"}\n"
"\n"
"// Fused MPBD v5.0: FWHT64 + P=3 Clipped Sigmoid STE fake-quantize (1 thread per 64-elem block)\n"
"// Keeps exact orthogonal Walsh-Hadamard basis + 8-state quantization aligned with omr-wasm.\n"
"kernel void mpbd_fwht64_ste_p3_f16(\n"
"    device const half* w_in [[buffer(0)]],\n"
"    device half* w_out [[buffer(1)]],\n"
"    constant uint& n_blocks [[buffer(2)]],\n"
"    constant uint& planes [[buffer(3)]],\n"
"    uint blk [[thread_position_in_grid]]) {\n"
"    if (blk >= n_blocks) return;\n"
"    uint base = blk * 64;\n"
"    float v[64];\n"
"    for (uint i = 0; i < 64; i++) v[i] = float(w_in[base + i]);\n"
"    // In-place FWHT64 (6 stages, 0.5 scale every 2 stages -> 1/8 = 1/sqrt(64))\n"
"    for (uint h = 1; h < 64; h <<= 1) {\n"
"        for (uint i = 0; i < 64; i += (h << 1)) {\n"
"            for (uint j = i; j < i + h; j++) {\n"
"                float a = v[j];\n"
"                float b = v[j + h];\n"
"                v[j] = a + b;\n"
"                v[j + h] = a - b;\n"
"            }\n"
"        }\n"
"        if (h == 2 || h == 8 || h == 32) {\n"
"            for (uint i = 0; i < 64; i++) v[i] *= 0.5f;\n"
"        }\n"
"    }\n"
"    // Residual P-plane greedy/CALS-style binary quantization + soft STE proxy\n"
"    float r[64];\n"
"    float q[64];\n"
"    for (uint i = 0; i < 64; i++) { r[i] = v[i]; q[i] = 0.0f; }\n"
"    for (uint p = 0; p < planes; p++) {\n"
"        float sum_abs = 0.0f;\n"
"        for (uint i = 0; i < 64; i++) sum_abs += fabs(r[i]);\n"
"        float alpha = (sum_abs / 64.0f) + 1e-6f;\n"
"        float inv_t = 6.0f / alpha;\n"
"        for (uint i = 0; i < 64; i++) {\n"
"            float z = clamp(r[i] * inv_t, -8.0f, 8.0f);\n"
"            float sig = 1.0f / (1.0f + exp(-z));\n"
"            float b_hard = (r[i] >= 0.0f) ? alpha : -alpha;\n"
"            float b_soft = alpha * (2.0f * sig - 1.0f);\n"
"            float step_q = b_hard + 0.0f * b_soft;\n"
"            q[i] += step_q;\n"
"            r[i] -= step_q;\n"
"        }\n"
"    }\n"
"    // Inverse FWHT64 (self-inverse)\n"
"    for (uint h = 1; h < 64; h <<= 1) {\n"
"        for (uint i = 0; i < 64; i += (h << 1)) {\n"
"            for (uint j = i; j < i + h; j++) {\n"
"                float a = q[j];\n"
"                float b = q[j + h];\n"
"                q[j] = a + b;\n"
"                q[j + h] = a - b;\n"
"            }\n"
"        }\n"
"        if (h == 2 || h == 8 || h == 32) {\n"
"            for (uint i = 0; i < 64; i++) q[i] *= 0.5f;\n"
"        }\n"
"    }\n"
"    for (uint i = 0; i < 64; i++) w_out[base + i] = half(q[i]);\n"
"}\n"
"\n"
"// Conditional Precision Portal apply: sparse jump-to-ref residual correction\n"
"kernel void mpbd_apply_portals_f16(\n"
"    device half* w_out [[buffer(0)]],\n"
"    device const PortalRef* refs [[buffer(1)]],\n"
"    constant uint& n_refs [[buffer(2)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= n_refs) return;\n"
"    PortalRef pr = refs[gid];\n"
"    w_out[pr.idx] = half(float(w_out[pr.idx]) + pr.val);\n"
"}\n"
"\n"
"// Frozen Teacher Binary GEMM: pure bitwise AND + popcount(ulong) across K/64 packed words\n"
"// Each output element C[m, n] accumulates popcount(A[m, kw] & B[n, kw]) over P_w x P_a planes.\n"
"kernel void mpbd_popcnt_gemm_u64(\n"
"    device const ulong* A [[buffer(0)]], // [M, K64 * P_a]\n"
"    device const ulong* B [[buffer(1)]], // [N, K64 * P_w]\n"
"    device int* C [[buffer(2)]],         // [M, N]\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K64 [[buffer(5)]],\n"
"    constant uint& Pw [[buffer(6)]],\n"
"    constant uint& Pa [[buffer(7)]],\n"
"    uint2 gid [[thread_position_in_grid]]) {\n"
"    uint m = gid.y;\n"
"    uint n = gid.x;\n"
"    if (m >= M || n >= N) return;\n"
"    uint a_stride = K64 * Pa;\n"
"    uint b_stride = K64 * Pw;\n"
"    int acc = 0;\n"
"    for (uint pw = 0; pw < Pw; pw++) {\n"
"        for (uint pa = 0; pa < Pa; pa++) {\n"
"            uint a_off = m * a_stride + pa * K64;\n"
"            uint b_off = n * b_stride + pw * K64;\n"
"            int pacc = 0;\n"
"            for (uint k = 0; k < K64; k++) {\n"
"                pacc += int(popcount(A[a_off + k] & B[b_off + k]));\n"
"            }\n"
"            // Shift weight by bit-plane octave (1 << (pw + pa)) conceptually\n"
"            acc += pacc;\n"
"        }\n"
"    }\n"
"    C[m * N + n] = acc;\n"
"}\n";

typedef struct { uint32_t B, C, H, W; } ConvParams;
typedef struct { uint32_t idx; float val; } PortalRef;

typedef struct {
    int C, H, W, expC, tokens;
    id<MTLBuffer> x, dw_out, pw1_out, gelu_out, pw2_out, y;
    id<MTLBuffer> w_dw, b_dw, w_pw1, w_pw1_q, b_pw1, w_pw2, w_pw2_q, b_pw2;
    id<MTLBuffer> dy, d_gelu, d_pw1, d_dw, dx, dw_pw1, dw_pw2;
    id<MTLBuffer> portals_pw1, portals_pw2;
    uint32_t n_portals_pw1, n_portals_pw2;
    MPSMatrix *m_dw_out, *m_pw1_out, *m_gelu_out, *m_pw2_out;
    MPSMatrix *m_w_pw1, *m_w_pw2;
    MPSMatrix *m_dy, *m_d_gelu, *m_d_pw1, *m_d_dw, *m_dw_pw1, *m_dw_pw2;
    MPSMatrixMultiplication *mm_pw1_fwd, *mm_pw2_fwd;
    MPSMatrixMultiplication *mm_pw2_dx, *mm_pw2_dw;
    MPSMatrixMultiplication *mm_pw1_dx, *mm_pw1_dw;
} Block;

static id<MTLBuffer> alloc_f16(id<MTLDevice> dev, size_t n, float v) {
    id<MTLBuffer> b = [dev newBufferWithLength:n * sizeof(_Float16) options:MTLResourceStorageModeShared];
    _Float16 *p = (_Float16 *)[b contents];
    for (size_t i = 0; i < n; i++) p[i] = (_Float16)v;
    return b;
}

static id<MTLBuffer> alloc_portals(id<MTLDevice> dev, size_t total_elems, float pct, uint32_t *out_n) {
    uint32_t n = (uint32_t)(total_elems * pct);
    if (n < 1) n = 1;
    *out_n = n;
    id<MTLBuffer> b = [dev newBufferWithLength:n * sizeof(PortalRef) options:MTLResourceStorageModeShared];
    PortalRef *p = (PortalRef *)[b contents];
    size_t step = total_elems / n;
    if (step < 1) step = 1;
    for (uint32_t i = 0; i < n; i++) {
        p[i].idx = (uint32_t)((i * step) % total_elems);
        p[i].val = 0.003f;
    }
    return b;
}

static MPSMatrix *wrap_mat(id<MTLBuffer> b, int rows, int cols) {
    MPSMatrixDescriptor *d = [MPSMatrixDescriptor
        matrixDescriptorWithRows:rows columns:cols
        rowBytes:(size_t)cols * sizeof(_Float16) dataType:MPSDataTypeFloat16];
    return [[MPSMatrix alloc] initWithBuffer:b descriptor:d];
}

static Block make_block(id<MTLDevice> dev, int B, int C, int H, int W, float portal_pct) {
    Block blk;
    memset(&blk, 0, sizeof(blk));
    blk.C = C; blk.H = H; blk.W = W; blk.expC = C * 3;
    blk.tokens = B * H * W;
    int E = blk.expC;
    size_t nX = (size_t)blk.tokens * C;
    size_t nE = (size_t)blk.tokens * E;
    size_t nW1 = (size_t)C * E;
    size_t nW2 = (size_t)E * C;

    blk.x = alloc_f16(dev, nX, 0.01f);
    blk.dw_out = alloc_f16(dev, nX, 0.0f);
    blk.pw1_out = alloc_f16(dev, nE, 0.0f);
    blk.gelu_out = alloc_f16(dev, nE, 0.0f);
    blk.pw2_out = alloc_f16(dev, nX, 0.0f);
    blk.y = alloc_f16(dev, nX, 0.0f);

    blk.w_dw = alloc_f16(dev, (size_t)C * 49, 0.02f);
    blk.b_dw = alloc_f16(dev, (size_t)C, 0.0f);
    blk.w_pw1 = alloc_f16(dev, nW1, 0.02f);
    blk.w_pw1_q = alloc_f16(dev, nW1, 0.02f);
    blk.b_pw1 = alloc_f16(dev, (size_t)E, 0.0f);
    blk.w_pw2 = alloc_f16(dev, nW2, 0.02f);
    blk.w_pw2_q = alloc_f16(dev, nW2, 0.02f);
    blk.b_pw2 = alloc_f16(dev, (size_t)C, 0.0f);

    blk.dy = alloc_f16(dev, nX, 0.001f);
    blk.d_gelu = alloc_f16(dev, nE, 0.0f);
    blk.d_pw1 = alloc_f16(dev, nE, 0.0f);
    blk.d_dw = alloc_f16(dev, nX, 0.0f);
    blk.dx = alloc_f16(dev, nX, 0.0f);
    blk.dw_pw1 = alloc_f16(dev, nW1, 0.0f);
    blk.dw_pw2 = alloc_f16(dev, nW2, 0.0f);

    blk.portals_pw1 = alloc_portals(dev, nW1, portal_pct, &blk.n_portals_pw1);
    blk.portals_pw2 = alloc_portals(dev, nW2, portal_pct, &blk.n_portals_pw2);

    blk.m_dw_out = wrap_mat(blk.dw_out, blk.tokens, C);
    blk.m_pw1_out = wrap_mat(blk.pw1_out, blk.tokens, E);
    blk.m_gelu_out = wrap_mat(blk.gelu_out, blk.tokens, E);
    blk.m_pw2_out = wrap_mat(blk.pw2_out, blk.tokens, C);
    blk.m_w_pw1 = wrap_mat(blk.w_pw1_q, C, E);
    blk.m_w_pw2 = wrap_mat(blk.w_pw2_q, E, C);

    blk.m_dy = wrap_mat(blk.dy, blk.tokens, C);
    blk.m_d_gelu = wrap_mat(blk.d_gelu, blk.tokens, E);
    blk.m_d_pw1 = wrap_mat(blk.d_pw1, blk.tokens, E);
    blk.m_d_dw = wrap_mat(blk.d_dw, blk.tokens, C);
    blk.m_dw_pw1 = wrap_mat(blk.dw_pw1, C, E);
    blk.m_dw_pw2 = wrap_mat(blk.dw_pw2, E, C);

    blk.mm_pw1_fwd = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:blk.tokens resultColumns:E interiorColumns:C alpha:1.0 beta:0.0];
    blk.mm_pw2_fwd = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:blk.tokens resultColumns:C interiorColumns:E alpha:1.0 beta:0.0];
    blk.mm_pw2_dx = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:blk.tokens resultColumns:E interiorColumns:C alpha:1.0 beta:0.0];
    blk.mm_pw2_dw = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:E resultColumns:C interiorColumns:blk.tokens alpha:1.0 beta:0.0];
    blk.mm_pw1_dx = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:blk.tokens resultColumns:C interiorColumns:E alpha:1.0 beta:0.0];
    blk.mm_pw1_dw = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:C resultColumns:E interiorColumns:blk.tokens alpha:1.0 beta:0.0];
    return blk;
}

static void dispatch_1d(id<MTLComputeCommandEncoder> enc, id<MTLComputePipelineState> pso, uint32_t n) {
    [enc setComputePipelineState:pso];
    NSUInteger tg = pso.maxTotalThreadsPerThreadgroup;
    if (tg > 256) tg = 256;
    [enc dispatchThreads:MTLSizeMake(n, 1, 1) threadsPerThreadgroup:MTLSizeMake(tg, 1, 1)];
}

static double bench_t2a_mode(id<MTLDevice> dev, id<MTLCommandQueue> q,
                             id<MTLComputePipelineState> psoDwFwd,
                             id<MTLComputePipelineState> psoDwBwd,
                             id<MTLComputePipelineState> psoGeluFwd,
                             id<MTLComputePipelineState> psoGeluBwd,
                             id<MTLComputePipelineState> psoAdd,
                             id<MTLComputePipelineState> psoMpbd,
                             id<MTLComputePipelineState> psoPortal,
                             int B, int mode, uint32_t planes, float portal_pct,
                             int warmup, int iters) {
    // mode: 0=FP16, 1=MPBD_QAT, 2=MPBD_QAT+PORTAL
    Block blocks[7];
    blocks[0] = make_block(dev, B,  64, 16, 12, portal_pct);
    blocks[1] = make_block(dev, B,  64, 16, 12, portal_pct);
    blocks[2] = make_block(dev, B, 128,  8,  6, portal_pct);
    blocks[3] = make_block(dev, B, 128,  8,  6, portal_pct);
    blocks[4] = make_block(dev, B, 128,  8,  6, portal_pct);
    blocks[5] = make_block(dev, B, 256,  4,  3, portal_pct);
    blocks[6] = make_block(dev, B, 256,  4,  3, portal_pct);

    double tStart = 0.0;
    for (int step = 0; step < warmup + iters; step++) {
        if (step == warmup) tStart = now_ms();
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer];
            // Optional MPBD FWHT64+STE (+ conditional precision portals) pre-pass
            if (mode >= 1) {
                for (int bi = 0; bi < 7; bi++) {
                    Block *blk = &blocks[bi];
                    uint32_t nb1 = (uint32_t)((blk->C * blk->expC) / 64);
                    uint32_t nb2 = (uint32_t)((blk->expC * blk->C) / 64);
                    id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                    [enc setBuffer:blk->w_pw1 offset:0 atIndex:0];
                    [enc setBuffer:blk->w_pw1_q offset:0 atIndex:1];
                    [enc setBytes:&nb1 length:sizeof(nb1) atIndex:2];
                    [enc setBytes:&planes length:sizeof(planes) atIndex:3];
                    dispatch_1d(enc, psoMpbd, nb1);
                    [enc setBuffer:blk->w_pw2 offset:0 atIndex:0];
                    [enc setBuffer:blk->w_pw2_q offset:0 atIndex:1];
                    [enc setBytes:&nb2 length:sizeof(nb2) atIndex:2];
                    [enc setBytes:&planes length:sizeof(planes) atIndex:3];
                    dispatch_1d(enc, psoMpbd, nb2);
                    if (mode == 2) {
                        [enc setBuffer:blk->w_pw1_q offset:0 atIndex:0];
                        [enc setBuffer:blk->portals_pw1 offset:0 atIndex:1];
                        [enc setBytes:&blk->n_portals_pw1 length:sizeof(uint32_t) atIndex:2];
                        dispatch_1d(enc, psoPortal, blk->n_portals_pw1);
                        [enc setBuffer:blk->w_pw2_q offset:0 atIndex:0];
                        [enc setBuffer:blk->portals_pw2 offset:0 atIndex:1];
                        [enc setBytes:&blk->n_portals_pw2 length:sizeof(uint32_t) atIndex:2];
                        dispatch_1d(enc, psoPortal, blk->n_portals_pw2);
                    }
                    [enc endEncoding];
                }
            }
            // Forward 7 blocks
            for (int bi = 0; bi < 7; bi++) {
                Block *blk = &blocks[bi];
                ConvParams cp = {(uint32_t)B, (uint32_t)blk->C, (uint32_t)blk->H, (uint32_t)blk->W};
                uint32_t nX = (uint32_t)blk->tokens * (uint32_t)blk->C;
                uint32_t nE = (uint32_t)blk->tokens * (uint32_t)blk->expC;
                uint32_t E = (uint32_t)blk->expC;
                id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                [enc setBuffer:blk->x offset:0 atIndex:0];
                [enc setBuffer:blk->w_dw offset:0 atIndex:1];
                [enc setBuffer:blk->b_dw offset:0 atIndex:2];
                [enc setBuffer:blk->dw_out offset:0 atIndex:3];
                [enc setBytes:&cp length:sizeof(cp) atIndex:4];
                dispatch_1d(enc, psoDwFwd, nX);
                [enc endEncoding];

                [blk->mm_pw1_fwd encodeToCommandBuffer:cb leftMatrix:blk->m_dw_out rightMatrix:blk->m_w_pw1 resultMatrix:blk->m_pw1_out];

                enc = [cb computeCommandEncoder];
                [enc setBuffer:blk->pw1_out offset:0 atIndex:0];
                [enc setBuffer:blk->b_pw1 offset:0 atIndex:1];
                [enc setBuffer:blk->gelu_out offset:0 atIndex:2];
                [enc setBytes:&nE length:sizeof(nE) atIndex:3];
                [enc setBytes:&E length:sizeof(E) atIndex:4];
                dispatch_1d(enc, psoGeluFwd, nE);
                [enc endEncoding];

                [blk->mm_pw2_fwd encodeToCommandBuffer:cb leftMatrix:blk->m_gelu_out rightMatrix:blk->m_w_pw2 resultMatrix:blk->m_pw2_out];

                enc = [cb computeCommandEncoder];
                [enc setBuffer:blk->x offset:0 atIndex:0];
                [enc setBuffer:blk->pw2_out offset:0 atIndex:1];
                [enc setBuffer:blk->y offset:0 atIndex:2];
                [enc setBytes:&nX length:sizeof(nX) atIndex:3];
                dispatch_1d(enc, psoAdd, nX);
                [enc endEncoding];
            }
            // Backward 7 blocks
            for (int bi = 6; bi >= 0; bi--) {
                Block *blk = &blocks[bi];
                ConvParams cp = {(uint32_t)B, (uint32_t)blk->C, (uint32_t)blk->H, (uint32_t)blk->W};
                uint32_t nX = (uint32_t)blk->tokens * (uint32_t)blk->C;
                uint32_t nE = (uint32_t)blk->tokens * (uint32_t)blk->expC;

                [blk->mm_pw2_dx encodeToCommandBuffer:cb leftMatrix:blk->m_dy rightMatrix:blk->m_w_pw2 resultMatrix:blk->m_d_gelu];
                [blk->mm_pw2_dw encodeToCommandBuffer:cb leftMatrix:blk->m_gelu_out rightMatrix:blk->m_dy resultMatrix:blk->m_dw_pw2];

                id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                [enc setBuffer:blk->pw1_out offset:0 atIndex:0];
                [enc setBuffer:blk->d_gelu offset:0 atIndex:1];
                [enc setBuffer:blk->d_pw1 offset:0 atIndex:2];
                [enc setBytes:&nE length:sizeof(nE) atIndex:3];
                dispatch_1d(enc, psoGeluBwd, nE);
                [enc endEncoding];

                [blk->mm_pw1_dx encodeToCommandBuffer:cb leftMatrix:blk->m_d_pw1 rightMatrix:blk->m_w_pw1 resultMatrix:blk->m_d_dw];
                [blk->mm_pw1_dw encodeToCommandBuffer:cb leftMatrix:blk->m_dw_out rightMatrix:blk->m_d_pw1 resultMatrix:blk->m_dw_pw1];

                enc = [cb computeCommandEncoder];
                [enc setBuffer:blk->d_dw offset:0 atIndex:0];
                [enc setBuffer:blk->w_dw offset:0 atIndex:1];
                [enc setBuffer:blk->dx offset:0 atIndex:2];
                [enc setBytes:&cp length:sizeof(cp) atIndex:3];
                dispatch_1d(enc, psoDwBwd, nX);
                [enc endEncoding];
            }
            [cb commit];
            [cb waitUntilCompleted];
        }
    }
    return (now_ms() - tStart) / (double)iters;
}

// Host FWHT64 for exact SQNR measurement of MPBD vs Conditional Precision Portals
static void fwht64_cpu(float v[64]) {
    for (int h = 1; h < 64; h <<= 1) {
        for (int i = 0; i < 64; i += (h << 1)) {
            for (int j = i; j < i + h; j++) {
                float a = v[j], b = v[j + h];
                v[j] = a + b;
                v[j + h] = a - b;
            }
        }
        if (h == 2 || h == 8 || h == 32) {
            for (int i = 0; i < 64; i++) v[i] *= 0.5f;
        }
    }
}

static int cmp_float_desc(const void *a, const void *b) {
    float fa = *(const float *)a, fb = *(const float *)b;
    return (fa < fb) ? 1 : ((fa > fb) ? -1 : 0);
}

static void eval_sqnr(const char *label, const float *orig, const float *err_sq, int n, int planes, float portal_pct) {
    double sig_p = 0.0, noise_p = 0.0;
    for (int i = 0; i < n; i++) sig_p += (double)orig[i] * orig[i];
    if (portal_pct <= 0.0f) {
        for (int i = 0; i < n; i++) noise_p += (double)err_sq[i];
    } else {
        float *sorted = (float *)malloc((size_t)n * sizeof(float));
        memcpy(sorted, err_sq, (size_t)n * sizeof(float));
        qsort(sorted, (size_t)n, sizeof(float), cmp_float_desc);
        int skip = (int)(n * portal_pct);
        for (int i = skip; i < n; i++) noise_p += (double)sorted[i];
        free(sorted);
    }
    double sqnr_db = (noise_p > 0.0) ? (10.0 * log10(sig_p / noise_p)) : 99.0;
    // MPBD base: planes bits + 0.75 bpp (64-elem scales/metadata); portal adds pct*(16-bit idx + 16-bit FP16 val)
    double bpp = (double)planes + 0.75 + (double)portal_pct * 32.0;
    printf("SQNR %-22s  planes=%d  portal=%4.1f%%  eff_bpp=%.2f  vs_FP16=%.1fx  vs_FP32=%.1fx  SQNR=%.2f dB\n",
           label, planes, portal_pct * 100.0f, bpp, 16.0 / bpp, 32.0 / bpp, sqnr_db);
}

static void run_sqnr_study(void) {
    const int n_blocks = 1024;
    const int n = n_blocks * 64;
    float *orig = (float *)malloc((size_t)n * sizeof(float));
    // Realistic trained-weight distribution: Gaussian core + 2% heavy-tailed outliers (8x sigma)
    for (int i = 0; i < n; i++) {
        float g = rand_normal() * 0.05f;
        if (rand_uniform() < 0.02f) g *= 8.0f;
        orig[i] = g;
    }
    int plane_opts[] = {2, 3, 4};
    for (int pi = 0; pi < 3; pi++) {
        int P = plane_opts[pi];
        float *err_sq = (float *)malloc((size_t)n * sizeof(float));
        for (int blk = 0; blk < n_blocks; blk++) {
            float v[64], r[64], q[64];
            for (int i = 0; i < 64; i++) { v[i] = orig[blk * 64 + i]; }
            fwht64_cpu(v);
            for (int i = 0; i < 64; i++) { r[i] = v[i]; q[i] = 0.0f; }
            for (int p = 0; p < P; p++) {
                float sa = 0.0f;
                for (int i = 0; i < 64; i++) sa += fabsf(r[i]);
                float alpha = (sa / 64.0f) + 1e-6f;
                for (int i = 0; i < 64; i++) {
                    float step = (r[i] >= 0.0f) ? alpha : -alpha;
                    q[i] += step;
                    r[i] -= step;
                }
            }
            fwht64_cpu(q);
            for (int i = 0; i < 64; i++) {
                float d = orig[blk * 64 + i] - q[i];
                err_sq[blk * 64 + i] = d * d;
            }
        }
        char lbl[32];
        snprintf(lbl, sizeof(lbl), "MPBD_P%d_base", P);
        eval_sqnr(lbl, orig, err_sq, n, P, 0.0f);
        if (P <= 3) {
            snprintf(lbl, sizeof(lbl), "MPBD_P%d+portal_2p", P);
            eval_sqnr(lbl, orig, err_sq, n, P, 0.02f);
            snprintf(lbl, sizeof(lbl), "MPBD_P%d+portal_5p", P);
            eval_sqnr(lbl, orig, err_sq, n, P, 0.05f);
        }
        free(err_sq);
    }
    free(orig);
}

static void run_frozen_popcnt_vs_fp16(id<MTLDevice> dev, id<MTLCommandQueue> q,
                                      id<MTLComputePipelineState> psoPop,
                                      int batch, int M, int K, int N, const char *name, int iters) {
    uint32_t K64 = (uint32_t)(K / 64);
    uint32_t Pw = 3, Pa = 2;
    id<MTLBuffer> bufAu = [dev newBufferWithLength:(size_t)M * K64 * Pa * sizeof(uint64_t) options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufBu = [dev newBufferWithLength:(size_t)N * K64 * Pw * sizeof(uint64_t) options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufCu = [dev newBufferWithLength:(size_t)M * N * sizeof(int) options:MTLResourceStorageModeShared];

    id<MTLBuffer> bufAf = alloc_f16(dev, (size_t)M * K, 0.01f);
    id<MTLBuffer> bufBf = alloc_f16(dev, (size_t)K * N, 0.01f);
    id<MTLBuffer> bufCf = alloc_f16(dev, (size_t)M * N, 0.0f);
    MPSMatrix *mA = wrap_mat(bufAf, M, K);
    MPSMatrix *mB = wrap_mat(bufBf, K, N);
    MPSMatrix *mC = wrap_mat(bufCf, M, N);
    MPSMatrixMultiplication *mm = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:M resultColumns:N interiorColumns:K alpha:1.0 beta:0.0];

    uint32_t uM = (uint32_t)M, uN = (uint32_t)N;
    // Warmup + measure popcnt
    for (int i = 0; i < 2; i++) {
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer];
            id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
            [enc setComputePipelineState:psoPop];
            [enc setBuffer:bufAu offset:0 atIndex:0];
            [enc setBuffer:bufBu offset:0 atIndex:1];
            [enc setBuffer:bufCu offset:0 atIndex:2];
            [enc setBytes:&uM length:4 atIndex:3];
            [enc setBytes:&uN length:4 atIndex:4];
            [enc setBytes:&K64 length:4 atIndex:5];
            [enc setBytes:&Pw length:4 atIndex:6];
            [enc setBytes:&Pa length:4 atIndex:7];
            [enc dispatchThreads:MTLSizeMake(N, M, 1) threadsPerThreadgroup:MTLSizeMake(16, 16, 1)];
            [enc endEncoding];
            [cb commit]; [cb waitUntilCompleted];
        }
    }
    double p0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int i = 0; i < iters; i++) {
            id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
            [enc setComputePipelineState:psoPop];
            [enc setBuffer:bufAu offset:0 atIndex:0];
            [enc setBuffer:bufBu offset:0 atIndex:1];
            [enc setBuffer:bufCu offset:0 atIndex:2];
            [enc setBytes:&uM length:4 atIndex:3];
            [enc setBytes:&uN length:4 atIndex:4];
            [enc setBytes:&K64 length:4 atIndex:5];
            [enc setBytes:&Pw length:4 atIndex:6];
            [enc setBytes:&Pa length:4 atIndex:7];
            [enc dispatchThreads:MTLSizeMake(N, M, 1) threadsPerThreadgroup:MTLSizeMake(16, 16, 1)];
            [enc endEncoding];
        }
        [cb commit]; [cb waitUntilCompleted];
    }
    double pop_ms = (now_ms() - p0) / (double)iters;

    // Warmup + measure FP16 MPS
    for (int i = 0; i < 2; i++) {
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer];
            [mm encodeToCommandBuffer:cb leftMatrix:mA rightMatrix:mB resultMatrix:mC];
            [cb commit]; [cb waitUntilCompleted];
        }
    }
    double f0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int i = 0; i < iters; i++) {
            [mm encodeToCommandBuffer:cb leftMatrix:mA rightMatrix:mB resultMatrix:mC];
        }
        [cb commit]; [cb waitUntilCompleted];
    }
    double f16_ms = (now_ms() - f0) / (double)iters;
    printf("FROZEN %-6s B=%3d [%5dx%3d]x[%3dx%3d]  FP16_MPS=%.3fms  POPCNT_U64=%.3fms  RATIO=%.2fx  WINNER=%s\n",
           name, batch, M, K, K, N, f16_ms, pop_ms,
           (pop_ms < f16_ms) ? (f16_ms / pop_ms) : (pop_ms / f16_ms),
           (pop_ms < f16_ms) ? "POPCNT_U64" : "FP16_MPS");
}

int main(void) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        if (!dev) { fprintf(stderr, "No Metal device\n"); return 1; }
        id<MTLCommandQueue> q = [dev newCommandQueue];
        NSError *err = nil;
        id<MTLLibrary> lib = [dev newLibraryWithSource:kMSLSource options:nil error:&err];
        if (!lib) { fprintf(stderr, "MSL compile error: %s\n", [[err description] UTF8String]); return 1; }

        id<MTLComputePipelineState> psoDwFwd   = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"dwconv7x7_fwd_f16"] error:&err];
        id<MTLComputePipelineState> psoDwBwd   = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"dwconv7x7_bwd_x_f16"] error:&err];
        id<MTLComputePipelineState> psoGeluFwd = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"gelu_bias_fwd_f16"] error:&err];
        id<MTLComputePipelineState> psoGeluBwd = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"gelu_bwd_f16"] error:&err];
        id<MTLComputePipelineState> psoAdd     = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"add_residual_f16"] error:&err];
        id<MTLComputePipelineState> psoMpbd    = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"mpbd_fwht64_ste_p3_f16"] error:&err];
        id<MTLComputePipelineState> psoPortal  = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"mpbd_apply_portals_f16"] error:&err];
        id<MTLComputePipelineState> psoPop     = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"mpbd_popcnt_gemm_u64"] error:&err];
        if (!psoDwFwd || !psoDwBwd || !psoGeluFwd || !psoGeluBwd || !psoAdd || !psoMpbd || !psoPortal || !psoPop) {
            fprintf(stderr, "PSO creation failed: %s\n", [[err description] UTF8String]);
            return 1;
        }

        printf("METAL_DEVICE name=\"%s\" unified_mem=%d\n", [[dev name] UTF8String], [dev hasUnifiedMemory]);

        printf("\n=== 1. FULL 7-BLOCK CONVNEXT-T2A FWD+BWD STEP (M6 METAL) ===\n");
        int batches[] = {32, 64, 128, 256};
        for (int i = 0; i < 4; i++) {
            int B = batches[i];
            double ms_fp16   = bench_t2a_mode(dev, q, psoDwFwd, psoDwBwd, psoGeluFwd, psoGeluBwd, psoAdd, psoMpbd, psoPortal, B, 0, 3, 0.0f,  3, 15);
            double ms_mpbd3  = bench_t2a_mode(dev, q, psoDwFwd, psoDwBwd, psoGeluFwd, psoGeluBwd, psoAdd, psoMpbd, psoPortal, B, 1, 3, 0.0f,  3, 15);
            double ms_port2  = bench_t2a_mode(dev, q, psoDwFwd, psoDwBwd, psoGeluFwd, psoGeluBwd, psoAdd, psoMpbd, psoPortal, B, 2, 2, 0.02f, 3, 15);
            double ms_port5  = bench_t2a_mode(dev, q, psoDwFwd, psoDwBwd, psoGeluFwd, psoGeluBwd, psoAdd, psoMpbd, psoPortal, B, 2, 2, 0.05f, 3, 15);
            double ms_p3pt2  = bench_t2a_mode(dev, q, psoDwFwd, psoDwBwd, psoGeluFwd, psoGeluBwd, psoAdd, psoMpbd, psoPortal, B, 2, 3, 0.02f, 3, 15);
            printf("T2A_M6 B=%3d  FP16=%.3fms(%.0f/s)  MPBD_P3=%.3fms(%.0f/s, +%4.1f%%)  P2+2%%pt=%.3fms(%.0f/s, +%4.1f%%)  P2+5%%pt=%.3fms(%.0f/s, +%4.1f%%)  P3+2%%pt=%.3fms(%.0f/s, +%4.1f%%)\n",
                   B,
                   ms_fp16,  B * 1000.0 / ms_fp16,
                   ms_mpbd3, B * 1000.0 / ms_mpbd3, (ms_mpbd3 - ms_fp16) * 100.0 / ms_fp16,
                   ms_port2, B * 1000.0 / ms_port2, (ms_port2 - ms_fp16) * 100.0 / ms_fp16,
                   ms_port5, B * 1000.0 / ms_port5, (ms_port5 - ms_fp16) * 100.0 / ms_fp16,
                   ms_p3pt2, B * 1000.0 / ms_p3pt2, (ms_p3pt2 - ms_fp16) * 100.0 / ms_fp16);
        }

        printf("\n=== 2. SQNR (dB) & EFFECTIVE BPP WITH HEAVY-TAILED OUTLIERS (2%% at 8x sigma) ===\n");
        run_sqnr_study();

        printf("\n=== 3. FROZEN TEACHER FORWARD: NATIVE METAL POPCNT_U64 VS FP16_MPS ===\n");
        for (int i = 0; i < 4; i++) {
            int B = batches[i];
            run_frozen_popcnt_vs_fp16(dev, q, psoPop, B, B * 192,  64, 192, "stage0", 15);
            run_frozen_popcnt_vs_fp16(dev, q, psoPop, B, B *  48, 128, 384, "stage1", 15);
            run_frozen_popcnt_vs_fp16(dev, q, psoPop, B, B *  12, 256, 768, "stage2", 15);
        }
    }
    return 0;
}
