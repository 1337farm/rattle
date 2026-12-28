// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Consensus Apple M6 Metal FP16 + MPBD v5.0 CALS full end-to-end ConvNeXt-Tiny-T2a trainer.
// Addresses all findings from the 3-way dueling audit:
//   - Exact 2+2+3 block layout (2@C64 16x12, 2@C128 8x6, 3@C256 4x3) = 1,670,400 params
//   - Complete pipeline: stem 4x4/s4, ds0 2x2/s2, ds1 2x2/s2, 7 blocks (incl. dwconv7x7 dW+dBias,
//     pw1/pw2 dBias, fixed z1 = pw1_out + b_pw1 saved for gelu_bwd), GAP, Linear(256->64),
//     numerically-stable Softmax Cross-Entropy, FP32-master AdamW with decoupled weight decay
//   - FP32-output dW GEMMs (prevents Stage-0 K=49,152 FP16 accumulation overflow/underflow)
//   - Simdgroup-shuffled FWHT64 MSL kernel (32 threads/block, simd_shuffle_xor, zero float[64] spill)
//     with pre-FWHT isfinite fail-closed guard
//   - Shared ping-pong backward scratch + inner @autoreleasepool per step (400-500 MB RSS target)
//   - Canonical MPBD v5.0 CALS (iters=6, ridge=1e-5, FP64 refit, {0,1} LSB-first u64 + offset beta)
//     for exact SQNR/bpp study (corrected bpp = P + 0.25*(P+1)) AND uniform P=3/P=4 U64 .safetensors
//     export (16-byte aligned, header <= 524,288 B, all biases & DWConv included for untouched omr-wasm)
//   - Dynamic OS perf-level topology query (hw.perflevel0..3, zero hardcoded core counts)
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -Wall -Wextra -Werror \
//     -framework Metal -framework MetalPerformanceShaders -framework Foundation \
//     t2a_metal_trainer.m -o t2a_metal_trainer

#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <MetalPerformanceShaders/MetalPerformanceShaders.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
#include <stdint.h>

/* Wire-exact 32-byte UMW1/UAK1 IPC frames matching omr-tools/metal_worker_ipc.rs */
#define UMW_FRAME_BYTES 32u
#define UMW_CMD_MAGIC   0x31574D55u
#define UMW_ACK_MAGIC   0x314B4155u
#define UMW_FLAG_NO_ACK 1u
#define UMW_RESERVED_FLAGS_MASK 0x00FEu
#define UMW_BATCH_STEPS_SHIFT   8u

enum {
    UMW_OP_PING = 0u, UMW_OP_TRAIN_STEP = 1u, UMW_OP_SAVE_TEACHER = 2u,
    UMW_OP_EXPORT_MPBD = 3u, UMW_OP_SHUTDOWN = 4u, UMW_OP_TRAIN_BATCH = 5u
};
typedef struct {
    uint32_t magic; uint16_t op; uint16_t flags;
    uint32_t step; float lr; uint32_t batch_size; uint32_t planes; uint64_t seed;
} umw_cmd_t;
typedef struct {
    uint32_t magic; uint32_t status; uint32_t step; float loss; float step_ms; uint8_t reserved[12];
} umw_ack_t;
_Static_assert(sizeof(umw_cmd_t) == UMW_FRAME_BYTES, "umw_cmd_t must be 32 bytes");
_Static_assert(sizeof(umw_ack_t) == UMW_FRAME_BYTES, "umw_ack_t must be 32 bytes");
_Static_assert(offsetof(umw_cmd_t, step) == 8u, "umw_cmd_t.step offset");
_Static_assert(offsetof(umw_cmd_t, lr) == 12u, "umw_cmd_t.lr offset");
_Static_assert(offsetof(umw_cmd_t, seed) == 24u, "umw_cmd_t.seed offset");
_Static_assert(offsetof(umw_ack_t, loss) == 12u, "umw_ack_t.loss offset");
#include <math.h>
#include <unistd.h>
#include <mach/mach_time.h>
#include <sys/sysctl.h>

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

static void print_os_topology(void) {
    int logical = 0;
    size_t sz = sizeof(logical);
    sysctlbyname("hw.logicalcpu", &logical, &sz, NULL, 0);
    int levels = 0;
    sz = sizeof(levels);
    sysctlbyname("hw.nperflevels", &levels, &sz, NULL, 0);
    printf("OS_TOPO logical=%d perflevels=%d", logical, levels);
    for (int l = 0; l < levels && l < 4; l++) {
        char key[64];
        int cnt = 0;
        snprintf(key, sizeof(key), "hw.perflevel%d.logicalcpu", l);
        sz = sizeof(cnt);
        if (sysctlbyname(key, &cnt, &sz, NULL, 0) == 0) {
            printf(" level%d=%d", l, cnt);
        }
    }
    int64_t l2 = 0;
    sz = sizeof(l2);
    if (sysctlbyname("hw.l2cachesize", &l2, &sz, NULL, 0) == 0) {
        printf(" l2_kb=%lld", (long long)(l2 / 1024));
    }
    printf("\n");
}

// ---------- MSL Kernels (Simdgroup-shuffled FWHT64, zero float[64] spill) ----------
static NSString *const kMSLSource = @
"#include <metal_stdlib>\n"
"using namespace metal;\n"
"\n"
"struct ConvParams  { uint B; uint C; uint H; uint W; };\n"
"struct PatchParams { uint B; uint H_in; uint W_in; uint C_in; uint P; };\n"
"struct AdamParams  { float lr; float beta1; float beta2; float eps; float wd; float bc1; float bc2; float grad_scale; uint n; };\n"
"\n"
"// Patchify non-overlapping PxP stride-P (stem 4x4/s4 & downsamples 2x2/s2)\n"
"kernel void patchify_f16(\n"
"    device const half* x [[buffer(0)]],\n"
"    device half* out [[buffer(1)]],\n"
"    constant PatchParams& p [[buffer(2)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    uint Ho = p.H_in / p.P;\n"
"    uint Wo = p.W_in / p.P;\n"
"    uint K = p.P * p.P * p.C_in;\n"
"    uint total = p.B * Ho * Wo * K;\n"
"    if (gid >= total) return;\n"
"    uint k = gid % K;\n"
"    uint t = gid / K;\n"
"    uint ow = t % Wo;\n"
"    t /= Wo;\n"
"    uint oh = t % Ho;\n"
"    uint b = t / Ho;\n"
"    uint c = k % p.C_in;\n"
"    uint pk = k / p.C_in;\n"
"    uint kw = pk % p.P;\n"
"    uint kh = pk / p.P;\n"
"    uint ih = oh * p.P + kh;\n"
"    uint iw = ow * p.P + kw;\n"
"    out[gid] = x[((b * p.H_in + ih) * p.W_in + iw) * p.C_in + c];\n"
"}\n"
"\n"
"kernel void unpatchify_f16(\n"
"    device const half* dout [[buffer(0)]],\n"
"    device half* dx [[buffer(1)]],\n"
"    constant PatchParams& p [[buffer(2)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    uint Ho = p.H_in / p.P;\n"
"    uint Wo = p.W_in / p.P;\n"
"    uint K = p.P * p.P * p.C_in;\n"
"    uint total = p.B * p.H_in * p.W_in * p.C_in;\n"
"    if (gid >= total) return;\n"
"    uint c = gid % p.C_in;\n"
"    uint t = gid / p.C_in;\n"
"    uint iw = t % p.W_in;\n"
"    t /= p.W_in;\n"
"    uint ih = t % p.H_in;\n"
"    uint b = t / p.H_in;\n"
"    uint oh = ih / p.P, kh = ih % p.P;\n"
"    uint ow = iw / p.P, kw = iw % p.P;\n"
"    uint k = (kh * p.P + kw) * p.C_in + c;\n"
"    dx[gid] = dout[((b * Ho + oh) * Wo + ow) * K + k];\n"
"}\n"
"\n"
"kernel void add_bias_f16(\n"
"    device half* y [[buffer(0)]],\n"
"    device const half* bias [[buffer(1)]],\n"
"    constant uint& count [[buffer(2)]],\n"
"    constant uint& C [[buffer(3)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    y[gid] = half(float(y[gid]) + float(bias[gid % C]));\n"
"}\n"
"\n"
"kernel void reduce_bias_grad_f32(\n"
"    device const half* dy [[buffer(0)]],\n"
"    device float* db [[buffer(1)]],\n"
"    constant uint& tokens [[buffer(2)]],\n"
"    constant uint& C [[buffer(3)]],\n"
"    uint c [[threadgroup_position_in_grid]],\n"
"    uint tid [[thread_index_in_threadgroup]],\n"
"    uint tg_sz [[threads_per_threadgroup]]) {\n"
"    if (c >= C) return;\n"
"    float acc = 0.0f;\n"
"    for (uint t = tid; t < tokens; t += tg_sz) acc += float(dy[t * C + c]);\n"
"    threadgroup float sh[8];\n"
"    float s = simd_sum(acc);\n"
"    uint lane = tid & 31, sg = tid >> 5;\n"
"    if (lane == 0) sh[sg] = s;\n"
"    threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    if (tid == 0) {\n"
"        float tot = 0.0f;\n"
"        for (uint i = 0; i < (tg_sz >> 5); i++) tot += sh[i];\n"
"        db[c] += tot;\n"
"    }\n"
"}\n"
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
"    uint ow = t % p.W; t /= p.W;\n"
"    uint oh = t % p.H; uint b = t / p.H;\n"
"    float acc = float(bias[c]);\n"
"    uint hw = p.H * p.W;\n"
"    for (int kh = 0; kh < 7; kh++) {\n"
"        int ih = int(oh) + kh - 3;\n"
"        if (ih < 0 || ih >= int(p.H)) continue;\n"
"        for (int kw = 0; kw < 7; kw++) {\n"
"            int iw = int(ow) + kw - 3;\n"
"            if (iw < 0 || iw >= int(p.W)) continue;\n"
"            acc += float(x[((b * hw + uint(ih) * p.W + uint(iw)) * p.C) + c]) * float(w[c * 49 + uint(kh * 7 + kw)]);\n"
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
"    uint iw = t % p.W; t /= p.W;\n"
"    uint ih = t % p.H; uint b = t / p.H;\n"
"    float acc = 0.0f;\n"
"    uint hw = p.H * p.W;\n"
"    for (int kh = 0; kh < 7; kh++) {\n"
"        int oh = int(ih) - kh + 3;\n"
"        if (oh < 0 || oh >= int(p.H)) continue;\n"
"        for (int kw = 0; kw < 7; kw++) {\n"
"            int ow = int(iw) - kw + 3;\n"
"            if (ow < 0 || ow >= int(p.W)) continue;\n"
"            acc += float(dy[((b * hw + uint(oh) * p.W + uint(ow)) * p.C) + c]) * float(w[c * 49 + uint(kh * 7 + kw)]);\n"
"        }\n"
"    }\n"
"    dx[gid] = half(acc);\n"
"}\n"
"\n"
"kernel void dwconv7x7_bwd_w_f32(\n"
"    device const half* x [[buffer(0)]],\n"
"    device const half* dy [[buffer(1)]],\n"
"    device float* dw [[buffer(2)]],\n"
"    constant ConvParams& p [[buffer(3)]],\n"
"    uint gid [[threadgroup_position_in_grid]],\n"
"    uint tid [[thread_index_in_threadgroup]],\n"
"    uint tg_sz [[threads_per_threadgroup]]) {\n"
"    uint total = p.C * 49;\n"
"    if (gid >= total) return;\n"
"    uint c = gid / 49;\n"
"    uint k = gid % 49;\n"
"    int kh = int(k / 7) - 3;\n"
"    int kw = int(k % 7) - 3;\n"
"    uint hw = p.H * p.W;\n"
"    uint n_tok = p.B * hw;\n"
"    float acc = 0.0f;\n"
"    for (uint idx = tid; idx < n_tok; idx += tg_sz) {\n"
"        uint b = idx / hw;\n"
"        uint rem = idx % hw;\n"
"        uint oh = rem / p.W;\n"
"        uint ow = rem % p.W;\n"
"        int ih = int(oh) + kh;\n"
"        int iw = int(ow) + kw;\n"
"        if (ih >= 0 && ih < int(p.H) && iw >= 0 && iw < int(p.W)) {\n"
"            uint xi = ((b * hw + uint(ih) * p.W + uint(iw)) * p.C) + c;\n"
"            uint yi = (idx * p.C) + c;\n"
"            acc += float(x[xi]) * float(dy[yi]);\n"
"        }\n"
"    }\n"
"    threadgroup float sh[4];\n"
"    float s = simd_sum(acc);\n"
"    uint lane = tid & 31, sg = tid >> 5;\n"
"    if (lane == 0) sh[sg] = s;\n"
"    threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    if (tid == 0) {\n"
"        float tot = 0.0f;\n"
"        for (uint i = 0; i < (tg_sz >> 5); i++) tot += sh[i];\n"
"        dw[gid] += tot;\n"
"    }\n"
"}\n"
"\n"
"// Saves z1 = pw1_out + b_pw1 so gelu_bwd computes derivative at the EXACT forward input!\n"
"kernel void gelu_bias_fwd_f16(\n"
"    device const half* x [[buffer(0)]],\n"
"    device const half* bias [[buffer(1)]],\n"
"    device half* z1_out [[buffer(2)]],\n"
"    device half* y [[buffer(3)]],\n"
"    constant uint& count [[buffer(4)]],\n"
"    constant uint& C [[buffer(5)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    float v = float(x[gid]) + float(bias[gid % C]);\n"
"    z1_out[gid] = half(v);\n"
"    float u = 0.79788456f * (v + 0.044715f * v * v * v);\n"
"    float th = tanh(clamp(u, -10.0f, 10.0f));\n"
"    y[gid] = half(0.5f * v * (1.0f + th));\n"
"}\n"
"\n"
"kernel void gelu_bwd_f16(\n"
"    device const half* z1 [[buffer(0)]],\n"
"    device const half* dy [[buffer(1)]],\n"
"    device half* dx [[buffer(2)]],\n"
"    constant uint& count [[buffer(3)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    float v = float(z1[gid]);\n"
"    float u = 0.79788456f * (v + 0.044715f * v * v * v);\n"
"    float th = tanh(clamp(u, -10.0f, 10.0f));\n"
"    float du = 0.79788456f * (1.0f + 0.134145f * v * v);\n"
"    float dg = 0.5f * (1.0f + th) + 0.5f * v * (1.0f - th * th) * du;\n"
"    dx[gid] = half(float(dy[gid]) * dg);\n"
"}\n"
"\n"
"// Fused PW2 bias + residual: out = pw2_out + b_pw2 + residual_x\n"
"kernel void add_bias_residual_f16(\n"
"    device const half* pw2_out [[buffer(0)]],\n"
"    device const half* bias [[buffer(1)]],\n"
"    device const half* res_x [[buffer(2)]],\n"
"    device half* out [[buffer(3)]],\n"
"    constant uint& count [[buffer(4)]],\n"
"    constant uint& C [[buffer(5)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    out[gid] = half(float(pw2_out[gid]) + float(bias[gid % C]) + float(res_x[gid]));\n"
"}\n"
"\n"
"kernel void add_inplace_f16(\n"
"    device half* a [[buffer(0)]],\n"
"    device const half* b [[buffer(1)]],\n"
"    constant uint& count [[buffer(2)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= count) return;\n"
"    a[gid] = half(float(a[gid]) + float(b[gid]));\n"
"}\n"
"\n"
"kernel void gap_fwd_f16(\n"
"    device const half* x [[buffer(0)]],\n"
"    device half* pooled [[buffer(1)]],\n"
"    constant uint& B [[buffer(2)]],\n"
"    constant uint& HW [[buffer(3)]],\n"
"    constant uint& C [[buffer(4)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= B * C) return;\n"
"    uint b = gid / C;\n"
"    uint c = gid % C;\n"
"    float acc = 0.0f;\n"
"    for (uint s = 0; s < HW; s++) acc += float(x[(b * HW + s) * C + c]);\n"
"    pooled[gid] = half(acc / float(HW));\n"
"}\n"
"\n"
"kernel void gap_bwd_f16(\n"
"    device const half* d_pooled [[buffer(0)]],\n"
"    device half* dx [[buffer(1)]],\n"
"    constant uint& B [[buffer(2)]],\n"
"    constant uint& HW [[buffer(3)]],\n"
"    constant uint& C [[buffer(4)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    uint total = B * HW * C;\n"
"    if (gid >= total) return;\n"
"    uint c = gid % C;\n"
"    uint b = gid / (HW * C);\n"
"    dx[gid] = half(float(d_pooled[b * C + c]) / float(HW));\n"
"}\n"
"\n"
"kernel void softmax_ce_f16(\n"
"    device const half* logits [[buffer(0)]],\n"
"    device const uint* labels [[buffer(1)]],\n"
"    device half* dlogits [[buffer(2)]],\n"
"    device float* losses [[buffer(3)]],\n"
"    constant uint& B [[buffer(4)]],\n"
"    constant uint& K [[buffer(5)]],\n"
"    constant float& ls [[buffer(6)]],\n"
"    uint b [[thread_position_in_grid]]) {\n"
"    if (b >= B) return;\n"
"    uint off = b * K;\n"
"    float mx = -1e30f;\n"
"    for (uint k = 0; k < K; k++) mx = max(mx, float(logits[off + k]));\n"
"    float s = 0.0f;\n"
"    for (uint k = 0; k < K; k++) s += exp(float(logits[off + k]) - mx);\n"
"    float log_s = mx + log(s + 1e-12f);\n"
"    uint tgt = labels[b];\n"
"    float smooth_off = ls / float(K);\n"
"    float ce_loss = 0.0f;\n"
"    float inv_b = 1.0f / float(B);\n"
"    for (uint k = 0; k < K; k++) {\n"
"        float prob = exp(float(logits[off + k]) - log_s);\n"
"        float yk = ((k == tgt) ? (1.0f - ls) : 0.0f) + smooth_off;\n"
"        if (yk > 0.0f) ce_loss -= yk * (float(logits[off + k]) - log_s);\n"
"        dlogits[off + k] = half((prob - yk) * inv_b);\n"
"    }\n"
"    losses[b] = ce_loss;\n"
"}\n"
"\n"
"// Simdgroup-shuffled FWHT64 + MPBD QAT (32 threads/block, 2 elems/thread, zero float[64] spill!)\n"
"kernel void mpbd_fwht64_simd_f16(\n"
"    device const float* w_fp32 [[buffer(0)]],\n"
"    device half* w_q_f16 [[buffer(1)]],\n"
"    constant uint& n_blocks [[buffer(2)]],\n"
"    constant uint& planes [[buffer(3)]],\n"
"    uint tg_id [[threadgroup_position_in_grid]],\n"
"    uint lane [[thread_index_in_simdgroup]]) {\n"
"    if (tg_id >= n_blocks) return;\n"
"    uint base = tg_id * 64;\n"
"    float v0 = w_fp32[base + lane];\n"
"    float v1 = w_fp32[base + lane + 32];\n"
"    // Pre-FWHT isfinite guard (fail-closed)\n"
"    bool bad = !isfinite(v0) || !isfinite(v1);\n"
"    if (simd_any(bad)) {\n"
"        w_q_f16[base + lane] = half(0.0f);\n"
"        w_q_f16[base + lane + 32] = half(0.0f);\n"
"        return;\n"
"    }\n"
"    // Forward FWHT64 via simd_shuffle_xor (stages 1,2,4,8,16 + register butterfly 32)\n"
"    for (uint h = 1; h <= 16; h <<= 1) {\n"
"        float o0 = simd_shuffle_xor(v0, h);\n"
"        float o1 = simd_shuffle_xor(v1, h);\n"
"        bool upper = (lane & h) != 0;\n"
"        v0 = upper ? (o0 - v0) : (v0 + o0);\n"
"        v1 = upper ? (o1 - v1) : (v1 + o1);\n"
"        if (h == 2 || h == 8) { v0 *= 0.5f; v1 *= 0.5f; }\n"
"    }\n"
"    float a = v0, b = v1;\n"
"    v0 = (a + b) * 0.5f;\n"
"    v1 = (a - b) * 0.5f;\n"
"    // Multi-plane residual quantization with simd_sum (exact reduction in registers)\n"
"    float r0 = v0, r1 = v1;\n"
"    float q0 = 0.0f, q1 = 0.0f;\n"
"    for (uint p = 0; p < planes; p++) {\n"
"        float sa = simd_sum(fabs(r0) + fabs(r1));\n"
"        float alpha = (sa / 64.0f) + 1e-6f;\n"
"        float s0 = (r0 >= 0.0f) ? alpha : -alpha;\n"
"        float s1 = (r1 >= 0.0f) ? alpha : -alpha;\n"
"        q0 += s0; q1 += s1;\n"
"        r0 -= s0; r1 -= s1;\n"
"    }\n"
"    // Inverse FWHT64 (self-inverse)\n"
"    for (uint h = 1; h <= 16; h <<= 1) {\n"
"        float o0 = simd_shuffle_xor(q0, h);\n"
"        float o1 = simd_shuffle_xor(q1, h);\n"
"        bool upper = (lane & h) != 0;\n"
"        q0 = upper ? (o0 - q0) : (q0 + o0);\n"
"        q1 = upper ? (o1 - q1) : (q1 + o1);\n"
"        if (h == 2 || h == 8) { q0 *= 0.5f; q1 *= 0.5f; }\n"
"    }\n"
"    float qa = q0, qb = q1;\n"
"    q0 = clamp((qa + qb) * 0.5f, -65000.0f, 65000.0f);\n"
"    q1 = clamp((qa - qb) * 0.5f, -65000.0f, 65000.0f);\n"
"    w_q_f16[base + lane] = half(q0);\n"
"    w_q_f16[base + lane + 32] = half(q1);\n"
"}\n"
"\n"
"// FP32-master AdamW update + cast to FP16 working buffer (clears grad buffer to 0)\n"
"kernel void adamw_update_f32_to_f16(\n"
"    device float* w [[buffer(0)]],\n"
"    device float* m [[buffer(1)]],\n"
"    device float* v [[buffer(2)]],\n"
"    device float* g [[buffer(3)]],\n"
"    device half* w_f16 [[buffer(4)]],\n"
"    constant AdamParams& p [[buffer(5)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= p.n) return;\n"
"    float grad = clamp(g[gid] * p.grad_scale, -5.0f, 5.0f);\n"
"    g[gid] = 0.0f;\n"
"    float wi = w[gid];\n"
"    wi *= (1.0f - p.lr * p.wd);\n"
"    float mi = p.beta1 * m[gid] + (1.0f - p.beta1) * grad;\n"
"    float vi = p.beta2 * v[gid] + (1.0f - p.beta2) * grad * grad;\n"
"    m[gid] = mi; v[gid] = vi;\n"
"    float mhat = mi / p.bc1;\n"
"    float vhat = vi / p.bc2;\n"
"    wi -= p.lr * mhat / (sqrt(vhat) + p.eps);\n"
"    w[gid] = wi;\n"
"    w_f16[gid] = half(clamp(wi, -65000.0f, 65000.0f));\n"
"}\n"
"\n"
"kernel void adamw_bias_update_f32_to_f16(\n"
"    device float* w [[buffer(0)]],\n"
"    device float* m [[buffer(1)]],\n"
"    device float* v [[buffer(2)]],\n"
"    device float* g [[buffer(3)]],\n"
"    device half* w_f16 [[buffer(4)]],\n"
"    constant AdamParams& p [[buffer(5)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= p.n) return;\n"
"    float grad = clamp(g[gid], -5.0f, 5.0f);\n"
"    g[gid] = 0.0f;\n"
"    float mi = p.beta1 * m[gid] + (1.0f - p.beta1) * grad;\n"
"    float vi = p.beta2 * v[gid] + (1.0f - p.beta2) * grad * grad;\n"
"    m[gid] = mi; v[gid] = vi;\n"
"    float wi = w[gid] - p.lr * (mi / p.bc1) / (sqrt(vi / p.bc2) + p.eps);\n"
"    w[gid] = wi;\n"
"    w_f16[gid] = half(clamp(wi, -65000.0f, 65000.0f));\n"
"}\n";

typedef struct { uint32_t B, C, H, W; } ConvParams;
typedef struct { uint32_t B, H_in, W_in, C_in, P; } PatchParams;
typedef struct { float lr, beta1, beta2, eps, wd, bc1, bc2, grad_scale; uint32_t n; } AdamParams;

typedef struct {
    id<MTLBuffer> w32, m32, v32, g32, w16, wq16;
    uint32_t n;
    int is_bias;
    int use_mpbd;
} ParamTensor;

static ParamTensor make_param(id<MTLDevice> dev, uint32_t n, float init_std, int is_bias, int use_mpbd) {
    ParamTensor pt = {0};
    pt.n = n; pt.is_bias = is_bias; pt.use_mpbd = use_mpbd;
    pt.w32  = [dev newBufferWithLength:n * 4 options:MTLResourceStorageModeShared];
    pt.m32  = [dev newBufferWithLength:n * 4 options:MTLResourceStorageModeShared];
    pt.v32  = [dev newBufferWithLength:n * 4 options:MTLResourceStorageModeShared];
    pt.g32  = [dev newBufferWithLength:n * 4 options:MTLResourceStorageModeShared];
    pt.w16  = [dev newBufferWithLength:n * 2 options:MTLResourceStorageModeShared];
    pt.wq16 = use_mpbd ? [dev newBufferWithLength:n * 2 options:MTLResourceStorageModeShared] : pt.w16;
    float *pw = (float *)[pt.w32 contents];
    _Float16 *p16 = (_Float16 *)[pt.w16 contents];
    _Float16 *pq = (_Float16 *)[pt.wq16 contents];
    memset([pt.m32 contents], 0, n * 4);
    memset([pt.v32 contents], 0, n * 4);
    memset([pt.g32 contents], 0, n * 4);
    for (uint32_t i = 0; i < n; i++) {
        float val = is_bias ? 0.0f : (rand_normal() * init_std);
        pw[i] = val;
        p16[i] = (_Float16)val;
        if (use_mpbd) pq[i] = (_Float16)val;
    }
    return pt;
}

static MPSMatrix *wrap_f16(id<MTLBuffer> b, int rows, int cols) {
    MPSMatrixDescriptor *d = [MPSMatrixDescriptor matrixDescriptorWithRows:rows columns:cols rowBytes:(size_t)cols * 2 dataType:MPSDataTypeFloat16];
    return [[MPSMatrix alloc] initWithBuffer:b descriptor:d];
}
static MPSMatrix *wrap_f32(id<MTLBuffer> b, int rows, int cols) {
    MPSMatrixDescriptor *d = [MPSMatrixDescriptor matrixDescriptorWithRows:rows columns:cols rowBytes:(size_t)cols * 4 dataType:MPSDataTypeFloat32];
    return [[MPSMatrix alloc] initWithBuffer:b descriptor:d];
}

// ---------- Canonical MPBD v5.0 CALS Encoder (FP64 ridge-stabilized LS) ----------
static void fwht64_f64(double v[64]) {
    for (int h = 1; h < 64; h <<= 1) {
        for (int i = 0; i < 64; i += (h << 1)) {
            for (int j = i; j < i + h; j++) {
                double a = v[j], b = v[j + h];
                v[j] = a + b;
                v[j + h] = a - b;
            }
        }
        if (h == 2 || h == 8 || h == 32) {
            for (int i = 0; i < 64; i++) v[i] *= 0.5;
        }
    }
}

// Solve (k x k) linear system via Gaussian elimination with partial pivoting (k <= 8)
static int solve_ls_f64(int k, double A[8][8], double b[8], double x[8]) {
    for (int i = 0; i < k; i++) {
        int piv = i;
        double mx = fabs(A[i][i]);
        for (int r = i + 1; r < k; r++) {
            if (fabs(A[r][i]) > mx) { mx = fabs(A[r][i]); piv = r; }
        }
        if (mx < 1e-14) return 0;
        if (piv != i) {
            for (int c = 0; c < k; c++) { double t = A[i][c]; A[i][c] = A[piv][c]; A[piv][c] = t; }
            double t = b[i]; b[i] = b[piv]; b[piv] = t;
        }
        double inv = 1.0 / A[i][i];
        for (int r = i + 1; r < k; r++) {
            double f = A[r][i] * inv;
            for (int c = i; c < k; c++) A[r][c] -= f * A[i][c];
            b[r] -= f * b[i];
        }
    }
    for (int i = k - 1; i >= 0; i--) {
        double s = b[i];
        for (int c = i + 1; c < k; c++) s -= A[i][c] * x[c];
        x[i] = s / A[i][i];
    }
    return 1;
}

// Encodes 1 64-elem block into canonical MPBD {0,1}^P planes + alpha[P] + beta (FP64 CALS)
static void mpbd_cals_encode_block(const float w[64], int P, int iters,
                                   uint64_t out_planes[6], float out_alphas[6], float *out_beta,
                                   float out_recon[64]) {
    double y[64];
    for (int i = 0; i < 64; i++) y[i] = (double)w[i];
    fwht64_f64(y);

    double ymin = y[0], ymax = y[0];
    for (int i = 1; i < 64; i++) {
        if (y[i] < ymin) ymin = y[i];
        if (y[i] > ymax) ymax = y[i];
    }
    double span = (ymax - ymin) + 1e-12;
    double beta = ymin;
    double alpha[6] = {0};
    double denom = (double)((1 << P) - 1);
    for (int p = 0; p < P; p++) alpha[p] = (span / denom) * (double)(1 << p);

    uint8_t bits[64] = {0};
    int states = 1 << P;
    for (int it = 0; it < iters; it++) {
        double lut[64];
        for (int s = 0; s < states; s++) {
            double val = beta;
            for (int p = 0; p < P; p++) if ((s >> p) & 1) val += alpha[p];
            lut[s] = val;
        }
        // Exhaustive nearest state per element
        for (int i = 0; i < 64; i++) {
            int best_s = 0;
            double best_d = fabs(y[i] - lut[0]);
            for (int s = 1; s < states; s++) {
                double d = fabs(y[i] - lut[s]);
                if (d < best_d) { best_d = d; best_s = s; }
            }
            bits[i] = (uint8_t)best_s;
        }
        // Joint FP64 ridge-stabilized LS: (A^T A + lambda I) theta = A^T y, lambda=1e-5
        int K = P + 1;
        double ATA[8][8] = {{0}};
        double ATy[8] = {0};
        for (int i = 0; i < 64; i++) {
            double row[8];
            for (int p = 0; p < P; p++) row[p] = (double)((bits[i] >> p) & 1);
            row[P] = 1.0;
            for (int r = 0; r < K; r++) {
                ATy[r] += row[r] * y[i];
                for (int c = 0; c < K; c++) ATA[r][c] += row[r] * row[c];
            }
        }
        for (int r = 0; r < K; r++) ATA[r][r] += 1e-5;
        double theta[8] = {0};
        if (solve_ls_f64(K, ATA, ATy, theta)) {
            for (int p = 0; p < P; p++) alpha[p] = theta[p];
            beta = theta[P];
        }
    }
    for (int p = 0; p < P; p++) {
        uint64_t word = 0;
        for (int i = 0; i < 64; i++) {
            if ((bits[i] >> p) & 1) word |= (1ULL << i);
        }
        out_planes[p] = word;
        out_alphas[p] = (float)alpha[p];
    }
    *out_beta = (float)beta;

    double recon[64];
    for (int i = 0; i < 64; i++) {
        double v = beta;
        for (int p = 0; p < P; p++) if ((out_planes[p] >> i) & 1ULL) v += alpha[p];
        recon[i] = v;
    }
    fwht64_f64(recon);
    for (int i = 0; i < 64; i++) out_recon[i] = (float)recon[i];
}

// Verified canonical MPBD CALS SQNR study (exact bpp = P + 0.25*(P+1) for FP16 metadata)
static void run_cals_sqnr_study(void) {
    const int n_blocks = 1024;
    const int n = n_blocks * 64;
    float *gauss = (float *)malloc((size_t)n * sizeof(float));
    float *heavy = (float *)malloc((size_t)n * sizeof(float));
    for (int i = 0; i < n; i++) {
        float g = rand_normal() * 0.05f;
        gauss[i] = g;
        heavy[i] = (rand_uniform() < 0.02f) ? (g * 8.0f) : g;
    }
    const char *dists[2] = {"gaussian", "heavy_2p_8x"};
    const float *arrs[2] = {gauss, heavy};
    printf("\n=== CANONICAL MPBD v5.0 CALS (iters=6, ridge=1e-5, FP64 refit, bpp=P+0.25*(P+1)) ===\n");
    for (int di = 0; di < 2; di++) {
        const float *w = arrs[di];
        double sig = 0.0;
        for (int i = 0; i < n; i++) sig += (double)w[i] * w[i];
        // Uniform P=2,3,4,5
        for (int P = 2; P <= 5; P++) {
            double err = 0.0;
            for (int blk = 0; blk < n_blocks; blk++) {
                uint64_t pl[6]; float al[6], bt, rec[64];
                mpbd_cals_encode_block(w + blk * 64, P, 6, pl, al, &bt, rec);
                for (int i = 0; i < 64; i++) { double d = w[blk * 64 + i] - rec[i]; err += d * d; }
            }
            double sqnr = 10.0 * log10(sig / (err + 1e-30));
            double bpp = (double)P + 0.25 * (double)(P + 1);
            printf("CALS %-11s P=%d  eff_bpp=%.2f  vs_FP16=%.1fx  vs_FP32=%.1fx  SQNR=%.2f dB\n",
                   dists[di], P, bpp, 16.0 / bpp, 32.0 / bpp, sqnr);
        }
        // Adaptive block-level P=3/4/5 using block-energy threshold
        double block_e[1024];
        double mean_e = 0.0;
        for (int blk = 0; blk < n_blocks; blk++) {
            double e = 0.0;
            for (int i = 0; i < 64; i++) e += (double)w[blk * 64 + i] * w[blk * 64 + i];
            block_e[blk] = e;
            mean_e += e;
        }
        mean_e /= (double)n_blocks;
        double err_a = 0.0, total_bits = 0.0;
        int c3 = 0, c4 = 0, c5 = 0;
        for (int blk = 0; blk < n_blocks; blk++) {
            int P = (block_e[blk] <= mean_e * 0.9) ? 3 : ((block_e[blk] <= mean_e * 2.0) ? 4 : 5);
            if (P == 3) c3++; else if (P == 4) c4++; else c5++;
            uint64_t pl[6]; float al[6], bt, rec[64];
            mpbd_cals_encode_block(w + blk * 64, P, 6, pl, al, &bt, rec);
            for (int i = 0; i < 64; i++) { double d = w[blk * 64 + i] - rec[i]; err_a += d * d; }
            total_bits += 64.0 * ((double)P + 0.25 * (double)(P + 1)) + 2.0; // +2-bit depth header/block
        }
        double sqnr_a = 10.0 * log10(sig / (err_a + 1e-30));
        double bpp_a = total_bits / (double)n;
        printf("CALS %-11s ADAPT(3/4/5 %d/%d/%d)  eff_bpp=%.2f  vs_FP16=%.1fx  SQNR=%.2f dB\n",
               dists[di], c3, c4, c5, bpp_a, 16.0 / bpp_a, sqnr_a);
    }
    free(gauss);
    free(heavy);
}

// ---------- Zero-drop Uniform MPBD U64 .safetensors Exporter (untouched omr-wasm compatible) ----------
typedef struct {
    char name[64];
    char dtype[8]; // "U64" or "F32"
    int rank;
    size_t shape[4];
    const void *data;
    size_t byte_len;
    size_t start_off;
    size_t end_off;
} ExportTensor;

static int write_safetensors_mpbd(const char *path, int P, ExportTensor *tensors, int n_tensors) {
    // Compute 16-byte aligned offsets relative to data start
    size_t cursor = 0;
    for (int i = 0; i < n_tensors; i++) {
        cursor = (cursor + 15) & ~((size_t)15);
        tensors[i].start_off = cursor;
        tensors[i].end_off = cursor + tensors[i].byte_len;
        cursor = tensors[i].end_off;
    }
    const size_t cap = 262144;
    char *json = (char *)malloc(cap);
    if (!json) return -1;
    size_t pos = 0;
    int nw = snprintf(json + pos, cap - pos,
        "{\"__metadata__\":{\"model_version\":\"urtext-omr-t2a-v2.1\",\"quant_format\":\"mpbd_v5_p%d\"}",
        P);
    if (nw < 0 || (size_t)nw >= cap - pos) { free(json); return -2; }
    pos += (size_t)nw;
    for (int i = 0; i < n_tensors; i++) {
        ExportTensor *t = &tensors[i];
        nw = snprintf(json + pos, cap - pos,
            ",\"%s\":{\"dtype\":\"%s\",\"shape\":[", t->name, t->dtype);
        if (nw < 0 || (size_t)nw >= cap - pos) { free(json); return -2; }
        pos += (size_t)nw;
        for (int r = 0; r < t->rank; r++) {
            nw = snprintf(json + pos, cap - pos, "%s%zu", (r > 0 ? "," : ""), t->shape[r]);
            if (nw < 0 || (size_t)nw >= cap - pos) { free(json); return -2; }
            pos += (size_t)nw;
        }
        nw = snprintf(json + pos, cap - pos,
            "],\"data_offsets\":[%zu,%zu]}", t->start_off, t->end_off);
        if (nw < 0 || (size_t)nw >= cap - pos) { free(json); return -2; }
        pos += (size_t)nw;
    }
    nw = snprintf(json + pos, cap - pos, "}");
    if (nw < 0 || (size_t)nw >= cap - pos) { free(json); return -2; }
    pos += (size_t)nw;
    // Pad header so (8 + header_len) % 16 == 0 (mandatory for omr-wasm U64 alignment!)
    size_t header_len = pos;
    size_t pad = (16 - ((8 + header_len) % 16)) % 16;
    if (header_len + pad > cap) { free(json); return -2; }
    for (size_t i = 0; i < pad; i++) json[header_len++] = ' ';

    char tmp_path[1024];
    int np_len = snprintf(tmp_path, sizeof(tmp_path), "%s.tmp.%ld", path, (long)getpid());
    if (np_len < 0 || (size_t)np_len >= sizeof(tmp_path)) { free(json); return -5; }
    FILE *f = fopen(tmp_path, "wb");
    if (!f) { free(json); return -3; }
    uint64_t hl_le = (uint64_t)header_len;
    int io_err = 0;
    if (fwrite(&hl_le, 8, 1, f) != 1 || fwrite(json, 1, header_len, f) != header_len) io_err = 1;
    size_t file_cursor = 0;
    uint8_t zeros[16] = {0};
    for (int i = 0; !io_err && i < n_tensors; i++) {
        size_t need_pad = tensors[i].start_off - file_cursor;
        if (need_pad > 0 && fwrite(zeros, 1, need_pad, f) != need_pad) { io_err = 1; break; }
        if (fwrite(tensors[i].data, 1, tensors[i].byte_len, f) != tensors[i].byte_len) { io_err = 1; break; }
        file_cursor = tensors[i].end_off;
    }
    if (fflush(f) != 0 || fsync(fileno(f)) != 0) io_err = 1;
    if (fclose(f) != 0) io_err = 1;
    free(json);
    if (io_err) { unlink(tmp_path); return -4; }
    if (rename(tmp_path, path) != 0) { unlink(tmp_path); return -6; }
    return 0;
}

typedef struct {
    int C, H, W, expC, tokens;
    ParamTensor w_dw, b_dw, w_pw1, b_pw1, w_pw2, b_pw2;
    id<MTLBuffer> x_in, dw_out, z1_out, gelu_out, y_out;
    MPSMatrix *m_dw_out, *m_pw1_out, *m_gelu_out, *m_pw2_out;
    MPSMatrix *m_w_pw1, *m_w_pw2;
    MPSMatrix *m_dw_pw1_f32, *m_dw_pw2_f32;
    MPSMatrixMultiplication *mm_pw1_fwd, *mm_pw2_fwd;
    MPSMatrixMultiplication *mm_pw2_dx, *mm_pw2_dw;
    MPSMatrixMultiplication *mm_pw1_dx, *mm_pw1_dw;
} Block;

static Block make_block(id<MTLDevice> dev, int B, int C, int H, int W, int use_mpbd) {
    Block blk = {0};
    blk.C = C; blk.H = H; blk.W = W; blk.expC = C * 3;
    blk.tokens = B * H * W;
    int E = blk.expC;
    float s = sqrtf(2.0f / (float)C) * 0.25f;
    blk.w_dw  = make_param(dev, (uint32_t)(C * 49), 0.05f, 0, 0);
    blk.b_dw  = make_param(dev, (uint32_t)C, 0.0f, 1, 0);
    blk.w_pw1 = make_param(dev, (uint32_t)(C * E), s, 0, use_mpbd);
    blk.b_pw1 = make_param(dev, (uint32_t)E, 0.0f, 1, 0);
    blk.w_pw2 = make_param(dev, (uint32_t)(E * C), s, 0, use_mpbd);
    blk.b_pw2 = make_param(dev, (uint32_t)C, 0.0f, 1, 0);

    size_t bX = (size_t)blk.tokens * (size_t)C * 2;
    size_t bE = (size_t)blk.tokens * (size_t)E * 2;
    blk.x_in     = [dev newBufferWithLength:bX options:MTLResourceStorageModePrivate];
    blk.dw_out   = [dev newBufferWithLength:bX options:MTLResourceStorageModePrivate];
    blk.z1_out   = [dev newBufferWithLength:bE options:MTLResourceStorageModePrivate];
    blk.gelu_out = [dev newBufferWithLength:bE options:MTLResourceStorageModePrivate];
    blk.y_out    = [dev newBufferWithLength:bX options:MTLResourceStorageModePrivate];

    blk.m_dw_out   = wrap_f16(blk.dw_out, blk.tokens, C);
    blk.m_pw1_out  = wrap_f16(blk.z1_out, blk.tokens, E); // temp before gelu_bias adds b_pw1 into z1_out
    blk.m_gelu_out = wrap_f16(blk.gelu_out, blk.tokens, E);
    blk.m_pw2_out  = wrap_f16(blk.y_out, blk.tokens, C);
    blk.m_w_pw1    = wrap_f16(blk.w_pw1.wq16, C, E);
    blk.m_w_pw2    = wrap_f16(blk.w_pw2.wq16, E, C);
    blk.m_dw_pw1_f32 = wrap_f32(blk.w_pw1.g32, C, E);
    blk.m_dw_pw2_f32 = wrap_f32(blk.w_pw2.g32, E, C);

    blk.mm_pw1_fwd = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:blk.tokens resultColumns:E interiorColumns:C alpha:1.0 beta:0.0];
    blk.mm_pw2_fwd = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:blk.tokens resultColumns:C interiorColumns:E alpha:1.0 beta:0.0];
    blk.mm_pw2_dx  = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:blk.tokens resultColumns:E interiorColumns:C alpha:1.0 beta:0.0];
    blk.mm_pw2_dw  = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:E resultColumns:C interiorColumns:blk.tokens alpha:1.0 beta:1.0];
    blk.mm_pw1_dx  = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:blk.tokens resultColumns:C interiorColumns:E alpha:1.0 beta:0.0];
    blk.mm_pw1_dw  = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:C resultColumns:E interiorColumns:blk.tokens alpha:1.0 beta:1.0];
    return blk;
}

static void dispatch_tg(id<MTLComputeCommandEncoder> enc, id<MTLComputePipelineState> pso, uint32_t groups, uint32_t tg) {
    [enc setComputePipelineState:pso];
    [enc dispatchThreadgroups:MTLSizeMake(groups, 1, 1) threadsPerThreadgroup:MTLSizeMake(tg, 1, 1)];
}
static void dispatch_1d(id<MTLComputeCommandEncoder> enc, id<MTLComputePipelineState> pso, uint32_t n) {
    [enc setComputePipelineState:pso];
    NSUInteger tg = pso.maxTotalThreadsPerThreadgroup;
    if (tg > 256) tg = 256;
    [enc dispatchThreads:MTLSizeMake(n, 1, 1) threadsPerThreadgroup:MTLSizeMake(tg, 1, 1)];
}

static id<MTLComputePipelineState> make_pso(id<MTLDevice> dev, id<MTLLibrary> lib, NSString *name) {
    NSError *err = nil;
    id<MTLFunction> fn = [lib newFunctionWithName:name];
    id<MTLComputePipelineState> pso = [dev newComputePipelineStateWithFunction:fn error:&err];
    if (!pso) { fprintf(stderr, "PSO %s failed: %s\n", [name UTF8String], [[err description] UTF8String]); exit(1); }
    return pso;
}


typedef struct {
    uint32_t count;
    uint32_t H;
    uint32_t W;
    uint32_t C;
    uint32_t num_classes;
    uint8_t *labels;
    uint8_t *pixels;
    double *cdf;
    uint32_t per_cls[64];
} UmcDataset;

static int load_umc1(const char *path, uint32_t expected_classes, UmcDataset *ds, int uniform_sampling) {
    memset(ds, 0, sizeof(*ds));
    FILE *f = fopen(path, "rb");
    if (!f) { fprintf(stderr, "UMC1 open failed: %s\n", path); return -1; }
    uint32_t hdr[8];
    if (fread(hdr, 4, 8, f) != 8) { fclose(f); return -2; }
    if (hdr[0] != 0x31434D55u /* "UMC1" LE */ || hdr[1] != 1u) {
        fprintf(stderr, "UMC1 bad magic/version in %s\n", path);
        fclose(f); return -3;
    }
    ds->count = hdr[2]; ds->H = hdr[3]; ds->W = hdr[4]; ds->C = hdr[5]; ds->num_classes = hdr[6];
    if (ds->count == 0 || ds->H != 64 || ds->W != 48 || ds->C != 2 || ds->num_classes > 64 ||
        (expected_classes > 0 && ds->num_classes != expected_classes)) {
        fprintf(stderr, "UMC1 shape mismatch: count=%u %ux%ux%u classes=%u\n",
                ds->count, ds->H, ds->W, ds->C, ds->num_classes);
        fclose(f); return -4;
    }
    size_t img_bytes = (size_t)ds->H * ds->W * ds->C;
    ds->labels = (uint8_t *)malloc((size_t)ds->count);
    ds->pixels = (uint8_t *)malloc((size_t)ds->count * img_bytes);
    if (!ds->labels || !ds->pixels) { free(ds->labels); free(ds->pixels); fclose(f); return -5; }
    uint8_t rec_hdr[4];
    for (uint32_t i = 0; i < ds->count; i++) {
        if (fread(rec_hdr, 1, 4, f) != 4 || fread(ds->pixels + (size_t)i * img_bytes, 1, img_bytes, f) != img_bytes) {
            fprintf(stderr, "UMC1 truncated at record %u\n", i);
            free(ds->labels); free(ds->pixels); fclose(f); return -6;
        }
        uint8_t lbl = rec_hdr[0];
        if (lbl >= ds->num_classes) {
            fprintf(stderr, "UMC1 out-of-range label %u (num_classes=%u) at record %u\n", lbl, ds->num_classes, i);
            free(ds->labels); free(ds->pixels); fclose(f); return -7;
        }
        ds->labels[i] = lbl;
        ds->per_cls[lbl]++;
    }
    fclose(f);
    double boost[64];
    for (int c = 0; c < 64; c++) boost[c] = 1.0;
    if (ds->num_classes == 32 && !uniform_sampling) {
        // Exact Urtext Studio music-score hard-class boosts (tier2a_train_report.json)
        // acc_#=4, acc_n=6, nh_half=10, nh_whole=11, rest_1_2=12, rest_4=13
        boost[4] = 10.0; boost[11] = 10.0; boost[13] = 10.0;
        boost[6] = 2.5;  boost[10] = 2.5;  boost[12] = 2.5;
    }
    ds->cdf = (double *)malloc((size_t)ds->count * sizeof(double));
    if (!ds->cdf) { free(ds->labels); free(ds->pixels); return -5; }
    double total = 0.0;
    for (uint32_t i = 0; i < ds->count; i++) {
        uint8_t c = ds->labels[i];
        double w = boost[c] / (double)(ds->per_cls[c] > 0 ? ds->per_cls[c] : 1);
        total += w;
        ds->cdf[i] = total;
    }
    if (total > 0.0) {
        for (uint32_t i = 0; i < ds->count; i++) ds->cdf[i] /= total;
    }
    return 0;
}

static uint32_t sample_umc1(const UmcDataset *ds) {
    double u = (double)rand_uniform();
    uint32_t lo = 0, hi = ds->count - 1;
    while (lo < hi) {
        uint32_t mid = lo + ((hi - lo) >> 1);
        if (ds->cdf[mid] < u) lo = mid + 1; else hi = mid;
    }
    return lo;
}

static void fill_batch_from_umc1(const UmcDataset *ds, int B, _Float16 *img_p, uint32_t *lbl_p, int sequential_offset) {
    const size_t img_bytes = 64u * 48u * 2u;
    const float inv = 1.0f / 255.0f;
    for (int b = 0; b < B; b++) {
        uint32_t idx = (sequential_offset >= 0) ? (uint32_t)((sequential_offset + b) % (int)ds->count) : sample_umc1(ds);
        lbl_p[b] = (uint32_t)ds->labels[idx];
        const uint8_t *src = ds->pixels + (size_t)idx * img_bytes;
        _Float16 *dst = img_p + (size_t)b * img_bytes;
        for (size_t p = 0; p < img_bytes; p++) dst[p] = (_Float16)((float)src[p] * inv);
    }
}

/* TCH2 = { magic=0x32484354 ("TCH2" LE), count=u32, adam_step=u64 } + per-tensor (n, w32, m32, v32). */
static int save_teacher_f32(const char *path, ParamTensor **all_params, int np, uint64_t adam_step) {
    char tmp_path[1024];
    int n_path = snprintf(tmp_path, sizeof(tmp_path), "%s.tmp.%ld", path, (long)getpid());
    if (n_path < 0 || (size_t)n_path >= sizeof(tmp_path)) return -5;
    FILE *f = fopen(tmp_path, "wb");
    if (!f) return -1;
    uint32_t magic = 0x32484354u; /* "TCH2" LE */
    uint32_t count = (uint32_t)np;
    if (fwrite(&magic, 4, 1, f) != 1 || fwrite(&count, 4, 1, f) != 1 || fwrite(&adam_step, 8, 1, f) != 1) {
        fclose(f); unlink(tmp_path); return -2;
    }
    for (int i = 0; i < np; i++) {
        uint32_t n = all_params[i]->n;
        if (fwrite(&n, 4, 1, f) != 1 ||
            fwrite([all_params[i]->w32 contents], 4, n, f) != n ||
            fwrite([all_params[i]->m32 contents], 4, n, f) != n ||
            fwrite([all_params[i]->v32 contents], 4, n, f) != n) {
            fclose(f); unlink(tmp_path); return -3;
        }
    }
    if (fflush(f) != 0 || fsync(fileno(f)) != 0 || fclose(f) != 0) { unlink(tmp_path); return -4; }
    if (rename(tmp_path, path) != 0) { unlink(tmp_path); return -6; }
    return 0;
}

static int load_teacher_f32(const char *path, ParamTensor **all_params, int np, uint64_t *out_adam_step, int reset_opt) {
    FILE *f = fopen(path, "rb");
    if (!f) return -1;
    uint32_t magic = 0, count = 0;
    uint64_t saved_step = 0;
    if (fread(&magic, 4, 1, f) != 1 || fread(&count, 4, 1, f) != 1 || fread(&saved_step, 8, 1, f) != 1 || magic != 0x32484354u || (int)count != np) {
        fclose(f); return -2;
    }
    for (int i = 0; i < np; i++) {
        uint32_t n = 0;
        if (fread(&n, 4, 1, f) != 1 || n != all_params[i]->n) { fclose(f); return -3; }
        float *w32 = (float *)[all_params[i]->w32 contents];
        float *m32 = (float *)[all_params[i]->m32 contents];
        float *v32 = (float *)[all_params[i]->v32 contents];
        _Float16 *w16 = (_Float16 *)[all_params[i]->w16 contents];
        if (fread(w32, 4, n, f) != n || fread(m32, 4, n, f) != n || fread(v32, 4, n, f) != n) { fclose(f); return -4; }
        if (reset_opt) { memset(m32, 0, n * 4); memset(v32, 0, n * 4); }
        for (uint32_t j = 0; j < n; j++) { if (!isfinite(w32[j]) || !isfinite(m32[j]) || !isfinite(v32[j])) { fclose(f); return -6; } w16[j] = (_Float16)w32[j]; }
    }
    if (fgetc(f) != EOF) { fclose(f); return -5; }
    fclose(f);
    if (out_adam_step) *out_adam_step = reset_opt ? 0ULL : saved_step;
    return 0;
}
static void free_umc1(UmcDataset *ds) {
    free(ds->labels); free(ds->pixels); free(ds->cdf);
    memset(ds, 0, sizeof(*ds));
}

int main(int argc, char **argv) {
    int B = 256, iters = 20, warmup = 3, use_mpbd = 1, export_P = 3, num_classes = 32;
    float base_lr = 2e-3f, min_lr = 1e-4f, wd = 1e-2f;
    const char *export_path = NULL;
    const char *data_path = NULL;
    const char *save_teacher = NULL;
    const char *load_teacher = NULL;
    int ipc_worker = 0;
    int uniform_sampling = 0;
    const char *val_path = NULL;
    float label_smooth = 0.0f;
    int reset_opt = 0;
    uint64_t global_adam_step = 0;
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--batch") == 0 && i + 1 < argc) B = atoi(argv[++i]);
        else if (strcmp(argv[i], "--iters") == 0 && i + 1 < argc) iters = atoi(argv[++i]);
        else if (strcmp(argv[i], "--warmup") == 0 && i + 1 < argc) warmup = atoi(argv[++i]);
        else if (strcmp(argv[i], "--mpbd") == 0 && i + 1 < argc) use_mpbd = atoi(argv[++i]);
        else if (strcmp(argv[i], "--planes") == 0 && i + 1 < argc) export_P = atoi(argv[++i]);
        else if (strcmp(argv[i], "--classes") == 0 && i + 1 < argc) num_classes = atoi(argv[++i]);
        else if (strcmp(argv[i], "--lr") == 0 && i + 1 < argc) base_lr = (float)atof(argv[++i]);
        else if (strcmp(argv[i], "--min-lr") == 0 && i + 1 < argc) min_lr = (float)atof(argv[++i]);
        else if (strcmp(argv[i], "--wd") == 0 && i + 1 < argc) wd = (float)atof(argv[++i]);
        else if (strcmp(argv[i], "--data") == 0 && i + 1 < argc) data_path = argv[++i];
        else if (strcmp(argv[i], "--export") == 0 && i + 1 < argc) export_path = argv[++i];
        else if (strcmp(argv[i], "--save-teacher") == 0 && i + 1 < argc) save_teacher = argv[++i];
        else if (strcmp(argv[i], "--load-teacher") == 0 && i + 1 < argc) load_teacher = argv[++i];
        else if (strcmp(argv[i], "--ipc-worker") == 0) ipc_worker = 1;
        else if (strcmp(argv[i], "--uniform") == 0) uniform_sampling = 1;
        else if (strcmp(argv[i], "--reset-opt") == 0) reset_opt = 1;
        else if (strcmp(argv[i], "--val") == 0 && i + 1 < argc) val_path = argv[++i];
        else if (strcmp(argv[i], "--label-smooth") == 0 && i + 1 < argc) label_smooth = (float)atof(argv[++i]);
        else if (strcmp(argv[i], "--seed") == 0 && i + 1 < argc) { uint64_t sd = strtoull(argv[++i], NULL, 10); rng_state = sd ? sd ^ 0x9E3779B97F4A7C15ULL : 0x9E3779B97F4A7C15ULL; }
        else { fprintf(stderr, "ERROR: unknown or incomplete arg: %s\n", argv[i]); return 2; }
    }
    if (B < 1 || B > 4096 || iters < 1 || warmup < 0 || num_classes < 1 || num_classes > 64) {
        fprintf(stderr, "ERROR: invalid dims B=%d (1..4096) iters=%d warmup=%d classes=%d\n", B, iters, warmup, num_classes);
        return 2;
    }
    if (export_path != NULL && export_P != 3 && export_P != 4) {
        fprintf(stderr, "ERROR: --export requires --planes 3 or 4 (got %d)\n", export_P);
        return 2;
    }
    if (!isfinite(label_smooth) || label_smooth < 0.0f || label_smooth >= 1.0f) {
        fprintf(stderr, "ERROR: --label-smooth must be in [0, 1), got %g\n", label_smooth);
        return 2;
    }
    if (!isfinite(base_lr) || base_lr <= 0.0f || !isfinite(min_lr) || min_lr < 0.0f || !isfinite(wd) || wd < 0.0f) {
        fprintf(stderr, "ERROR: invalid optimizer hyperparams lr=%g min_lr=%g wd=%g\n", base_lr, min_lr, wd);
        return 2;
    }
    FILE *ipc_out = NULL;
    if (ipc_worker) {
        int raw_out = dup(STDOUT_FILENO);
        if (raw_out < 0) { fprintf(stderr, "IPC dup stdout failed\n"); return 1; }
        if (dup2(STDERR_FILENO, STDOUT_FILENO) < 0) { close(raw_out); fprintf(stderr, "IPC dup2 failed\n"); return 1; }
        ipc_out = fdopen(raw_out, "wb");
        if (!ipc_out) { close(raw_out); fprintf(stderr, "IPC fdopen failed\n"); return 1; }
    }

    @autoreleasepool {
        print_os_topology();
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        if (!dev) { fprintf(stderr, "No Metal device\n"); return 1; }
        id<MTLCommandQueue> q = [dev newCommandQueue];
        NSError *err = nil;
        id<MTLLibrary> lib = [dev newLibraryWithSource:kMSLSource options:nil error:&err];
        if (!lib) { fprintf(stderr, "MSL compile error: %s\n", [[err description] UTF8String]); return 1; }

        id<MTLComputePipelineState> psoPatch    = make_pso(dev, lib, @"patchify_f16");
        id<MTLComputePipelineState> psoUnpatch  = make_pso(dev, lib, @"unpatchify_f16");
        id<MTLComputePipelineState> psoAddBias  = make_pso(dev, lib, @"add_bias_f16");
        id<MTLComputePipelineState> psoBiasGrad = make_pso(dev, lib, @"reduce_bias_grad_f32");
        id<MTLComputePipelineState> psoDwFwd    = make_pso(dev, lib, @"dwconv7x7_fwd_f16");
        id<MTLComputePipelineState> psoDwBwdX   = make_pso(dev, lib, @"dwconv7x7_bwd_x_f16");
        id<MTLComputePipelineState> psoDwBwdW   = make_pso(dev, lib, @"dwconv7x7_bwd_w_f32");
        id<MTLComputePipelineState> psoGeluFwd  = make_pso(dev, lib, @"gelu_bias_fwd_f16");
        id<MTLComputePipelineState> psoGeluBwd  = make_pso(dev, lib, @"gelu_bwd_f16");
        id<MTLComputePipelineState> psoAddBR    = make_pso(dev, lib, @"add_bias_residual_f16");
        id<MTLComputePipelineState> psoAddIn    = make_pso(dev, lib, @"add_inplace_f16");
        id<MTLComputePipelineState> psoGapFwd   = make_pso(dev, lib, @"gap_fwd_f16");
        id<MTLComputePipelineState> psoGapBwd   = make_pso(dev, lib, @"gap_bwd_f16");
        id<MTLComputePipelineState> psoCE       = make_pso(dev, lib, @"softmax_ce_f16");
        id<MTLComputePipelineState> psoMpbd     = make_pso(dev, lib, @"mpbd_fwht64_simd_f16");
        id<MTLComputePipelineState> psoAdamW    = make_pso(dev, lib, @"adamw_update_f32_to_f16");
        id<MTLComputePipelineState> psoAdamB    = make_pso(dev, lib, @"adamw_bias_update_f32_to_f16");

        const int NUM_CLASSES = num_classes;
        printf("METAL_DEVICE name=\"%s\" unified_mem=%d layout=2+2+3 classes=%d batch=%d mpbd=%d planes=%d lr=%.5f->%.5f data=%s\n",
               [[dev name] UTF8String], [dev hasUnifiedMemory], NUM_CLASSES, B, use_mpbd, export_P, base_lr, min_lr,
               data_path ? data_path : "synthetic_music_32");

        UmcDataset train_ds = {0};
        int use_real_data = 0;
        if (data_path) {
            if (load_umc1(data_path, (uint32_t)NUM_CLASSES, &train_ds, uniform_sampling) == 0) {
                use_real_data = 1;
                printf("UMC1_LOADED path=%s count=%u classes=%u\n", data_path, train_ds.count, train_ds.num_classes);
            } else {
                fprintf(stderr, "Fatal: failed to load UMC1 dataset %s\n", data_path);
                return 2;
            }
        }
        id<MTLBuffer> bufImg    = [dev newBufferWithLength:(size_t)B * 64 * 48 * 2 * 2 options:MTLResourceStorageModeShared];
        id<MTLBuffer> bufLabels = [dev newBufferWithLength:(size_t)B * 4 options:MTLResourceStorageModeShared];
        id<MTLBuffer> bufLosses = [dev newBufferWithLength:(size_t)B * 4 options:MTLResourceStorageModeShared];
        _Float16 *img_p = (_Float16 *)[bufImg contents];
        uint32_t *lbl_p = (uint32_t *)[bufLabels contents];
        if (use_real_data) {
            fill_batch_from_umc1(&train_ds, B, img_p, lbl_p, -1);
        } else {
            for (int b = 0; b < B; b++) {
                uint32_t cls = (uint32_t)(b % NUM_CLASSES);
                lbl_p[b] = cls;
                float cx = (float)(cls % 8) * 6.0f + 3.0f;
                float cy = (float)(cls / 4) * 8.0f + 4.0f;
                for (int r = 0; r < 64; r++) {
                    for (int c = 0; c < 48; c++) {
                        float d2 = ((float)r - cy) * ((float)r - cy) + ((float)c - cx) * ((float)c - cx);
                        float v = expf(-d2 / 64.0f);
                        size_t idx = ((size_t)(b * 64 + r) * 48 + (size_t)c) * 2;
                        img_p[idx]     = (_Float16)v;
                        img_p[idx + 1] = (_Float16)((r % 12 == 0 && r >= 8 && r <= 56) ? 0.5f : 0.0f);
                    }
                }
            }
        }

        // Stem (4x4/s4: [B*192, 32] x [32, 64]) & Downsamples (2x2/s2)
        ParamTensor stem_w = make_param(dev, 32 * 64, 0.08f, 0, 0);
        ParamTensor stem_b = make_param(dev, 64, 0.0f, 1, 0);
        ParamTensor ds0_w  = make_param(dev, 256 * 128, 0.04f, 0, use_mpbd);
        ParamTensor ds0_b  = make_param(dev, 128, 0.0f, 1, 0);
        ParamTensor ds1_w  = make_param(dev, 512 * 256, 0.03f, 0, use_mpbd);
        ParamTensor ds1_b  = make_param(dev, 256, 0.0f, 1, 0);
        ParamTensor head_w = make_param(dev, 256 * NUM_CLASSES, 0.04f, 0, 0);
        ParamTensor head_b = make_param(dev, NUM_CLASSES, 0.0f, 1, 0);

        // Exact 2+2+3 ConvNeXt-Tiny-T2a layout matching main.rs STAGE_SPECS
        Block blk[7];
        blk[0] = make_block(dev, B,  64, 16, 12, use_mpbd);
        blk[1] = make_block(dev, B,  64, 16, 12, use_mpbd);
        blk[2] = make_block(dev, B, 128,  8,  6, use_mpbd);
        blk[3] = make_block(dev, B, 128,  8,  6, use_mpbd);
        blk[4] = make_block(dev, B, 256,  4,  3, use_mpbd);
        blk[5] = make_block(dev, B, 256,  4,  3, use_mpbd);
        blk[6] = make_block(dev, B, 256,  4,  3, use_mpbd);

        // Shared ping-pong backward scratch & patch buffers (PRIVATE GPU-only RAM -> tiny RSS!)
        id<MTLBuffer> bufStemPatch = [dev newBufferWithLength:(size_t)B * 192 * 32 * 2 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> bufDs0Patch  = [dev newBufferWithLength:(size_t)B * 48 * 256 * 2 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> bufDs1Patch  = [dev newBufferWithLength:(size_t)B * 12 * 512 * 2 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> bufPooled    = [dev newBufferWithLength:(size_t)B * 256 * 2 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> bufLogits    = [dev newBufferWithLength:(size_t)B * NUM_CLASSES * 2 options:MTLResourceStorageModeShared];

        // Backward ping-pong scratch sized to Stage-0 max
        size_t maxX = (size_t)B * 192 * 64 * 2;
        size_t maxE = (size_t)B * 192 * 192 * 2;
        id<MTLBuffer> dact_a   = [dev newBufferWithLength:maxX options:MTLResourceStorageModePrivate];
        id<MTLBuffer> dact_b   = [dev newBufferWithLength:maxX options:MTLResourceStorageModePrivate];
        id<MTLBuffer> d_dw     = [dev newBufferWithLength:maxX options:MTLResourceStorageModePrivate];
        id<MTLBuffer> d_gelu   = [dev newBufferWithLength:maxE options:MTLResourceStorageModePrivate];
        id<MTLBuffer> d_pw1    = [dev newBufferWithLength:maxE options:MTLResourceStorageModePrivate];
        id<MTLBuffer> d_pooled = [dev newBufferWithLength:(size_t)B * 256 * 2 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> d_logits = [dev newBufferWithLength:(size_t)B * NUM_CLASSES * 2 options:MTLResourceStorageModePrivate];

        // Stem / DS / Head MPS descriptors
        MPSMatrix *mStemP = wrap_f16(bufStemPatch, B * 192, 32), *mStemW = wrap_f16(stem_w.w16, 32, 64), *mStemOut = wrap_f16(blk[0].x_in, B * 192, 64), *mdStemW = wrap_f32(stem_w.g32, 32, 64);
        MPSMatrix *mDs0P  = wrap_f16(bufDs0Patch, B * 48, 256),  *mDs0W  = wrap_f16(ds0_w.wq16, 256, 128), *mDs0Out = wrap_f16(blk[2].x_in, B * 48, 128), *mdDs0W = wrap_f32(ds0_w.g32, 256, 128);
        MPSMatrix *mDs1P  = wrap_f16(bufDs1Patch, B * 12, 512),  *mDs1W  = wrap_f16(ds1_w.wq16, 512, 256), *mDs1Out = wrap_f16(blk[4].x_in, B * 12, 256), *mdDs1W = wrap_f32(ds1_w.g32, 512, 256);
        MPSMatrix *mPool  = wrap_f16(bufPooled, B, 256), *mHeadW = wrap_f16(head_w.w16, 256, NUM_CLASSES), *mLogits = wrap_f16(bufLogits, B, NUM_CLASSES);
        MPSMatrix *mdLog  = wrap_f16(d_logits, B, NUM_CLASSES), *mdPool = wrap_f16(d_pooled, B, 256), *mdHeadW = wrap_f32(head_w.g32, 256, NUM_CLASSES);

        MPSMatrixMultiplication *mmStemF = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:B*192 resultColumns:64 interiorColumns:32 alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmStemDW= [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:32 resultColumns:64 interiorColumns:B*192 alpha:1.0 beta:1.0];
        MPSMatrixMultiplication *mmDs0F  = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:B*48 resultColumns:128 interiorColumns:256 alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmDs0DX = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:B*48 resultColumns:256 interiorColumns:128 alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmDs0DW = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:256 resultColumns:128 interiorColumns:B*48 alpha:1.0 beta:1.0];
        MPSMatrixMultiplication *mmDs1F  = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:B*12 resultColumns:256 interiorColumns:512 alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmDs1DX = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:B*12 resultColumns:512 interiorColumns:256 alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmDs1DW = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:512 resultColumns:256 interiorColumns:B*12 alpha:1.0 beta:1.0];
        MPSMatrixMultiplication *mmHeadF = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:B resultColumns:NUM_CLASSES interiorColumns:256 alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmHeadDX= [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:YES resultRows:B resultColumns:256 interiorColumns:NUM_CLASSES alpha:1.0 beta:0.0];
        MPSMatrixMultiplication *mmHeadDW= [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:YES transposeRight:NO resultRows:256 resultColumns:NUM_CLASSES interiorColumns:B alpha:1.0 beta:1.0];

        // Collect all 50 trainable tensors for AdamW
        ParamTensor *all_params[50];
        int np = 0;
        all_params[np++] = &stem_w; all_params[np++] = &stem_b;
        all_params[np++] = &ds0_w;  all_params[np++] = &ds0_b;
        all_params[np++] = &ds1_w;  all_params[np++] = &ds1_b;
        all_params[np++] = &head_w; all_params[np++] = &head_b;
        for (int i = 0; i < 7; i++) {
            all_params[np++] = &blk[i].w_dw;  all_params[np++] = &blk[i].b_dw;
            all_params[np++] = &blk[i].w_pw1; all_params[np++] = &blk[i].b_pw1;
            all_params[np++] = &blk[i].w_pw2; all_params[np++] = &blk[i].b_pw2;
        }

        float first_loss = 0.0f, last_loss = 0.0f, first_acc = 0.0f, last_acc = 0.0f;
        double tStart = 0.0;
        int total_steps = warmup + iters;
        uint32_t uPlanes = (uint32_t)export_P;

        if (load_teacher) {
            int lrc = load_teacher_f32(load_teacher, all_params, np, &global_adam_step, reset_opt);
            if (lrc == 0) printf("TEACHER_LOADED path=%s tensors=%d adam_step=%llu reset_opt=%d\n", load_teacher, np, (unsigned long long)global_adam_step, reset_opt);
            else { fprintf(stderr, "TEACHER_LOAD_ERR path=%s rc=%d\n", load_teacher, lrc); return 3; }
        }
        ParamTensor **params_ptr = all_params;
        Block *blk_ptr = blk;
        float (^run_one_step)(int, float, float *) = ^float(int step, float step_lr, float *out_acc) {
            if (use_real_data) {
                fill_batch_from_umc1(&train_ds, B, img_p, lbl_p, -1);
            }
            float avg = 0.0f;
            @autoreleasepool {
                id<MTLCommandBuffer> cb = [q commandBuffer];
                // 1) Optional single-encoder MPBD simdgroup-shuffled FWHT64 QAT pre-pass
                if (use_mpbd) {
                    id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                    [enc setComputePipelineState:psoMpbd];
                    for (int pi = 0; pi < np; pi++) {
                        ParamTensor *pt = params_ptr[pi];
                        if (!pt->use_mpbd) continue;
                        uint32_t nb = pt->n / 64;
                        [enc setBuffer:pt->w32 offset:0 atIndex:0];
                        [enc setBuffer:pt->wq16 offset:0 atIndex:1];
                        [enc setBytes:&nb length:4 atIndex:2];
                        [enc setBytes:&uPlanes length:4 atIndex:3];
                        [enc dispatchThreadgroups:MTLSizeMake(nb, 1, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
                    }
                    [enc endEncoding];
                }

                // 2) Stem 4x4/s4
                PatchParams ppS = {(uint32_t)B, 64, 48, 2, 4};
                uint32_t nS = (uint32_t)B * 192 * 32, nSO = (uint32_t)B * 192 * 64, c64 = 64;
                id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                [enc setBuffer:bufImg offset:0 atIndex:0]; [enc setBuffer:bufStemPatch offset:0 atIndex:1]; [enc setBytes:&ppS length:sizeof(ppS) atIndex:2];
                dispatch_1d(enc, psoPatch, nS); [enc endEncoding];
                [mmStemF encodeToCommandBuffer:cb leftMatrix:mStemP rightMatrix:mStemW resultMatrix:mStemOut];
                enc = [cb computeCommandEncoder];
                [enc setBuffer:blk_ptr[0].x_in offset:0 atIndex:0]; [enc setBuffer:stem_b.w16 offset:0 atIndex:1]; [enc setBytes:&nSO length:4 atIndex:2]; [enc setBytes:&c64 length:4 atIndex:3];
                dispatch_1d(enc, psoAddBias, nSO); [enc endEncoding];

                // 3) Forward 7 blocks (2+2+3) with downsamples DS0/DS1
                for (int i = 0; i < 7; i++) {
                    Block *b = &blk_ptr[i];
                    ConvParams cp = {(uint32_t)B, (uint32_t)b->C, (uint32_t)b->H, (uint32_t)b->W};
                    uint32_t nX = (uint32_t)b->tokens * (uint32_t)b->C;
                    uint32_t nE = (uint32_t)b->tokens * (uint32_t)b->expC;
                    uint32_t uC = (uint32_t)b->C, uE = (uint32_t)b->expC;
                    enc = [cb computeCommandEncoder];
                    [enc setBuffer:b->x_in offset:0 atIndex:0]; [enc setBuffer:b->w_dw.w16 offset:0 atIndex:1];
                    [enc setBuffer:b->b_dw.w16 offset:0 atIndex:2]; [enc setBuffer:b->dw_out offset:0 atIndex:3];
                    [enc setBytes:&cp length:sizeof(cp) atIndex:4];
                    dispatch_1d(enc, psoDwFwd, nX); [enc endEncoding];
                    [b->mm_pw1_fwd encodeToCommandBuffer:cb leftMatrix:b->m_dw_out rightMatrix:b->m_w_pw1 resultMatrix:b->m_pw1_out];
                    enc = [cb computeCommandEncoder];
                    [enc setBuffer:b->z1_out offset:0 atIndex:0]; [enc setBuffer:b->b_pw1.w16 offset:0 atIndex:1];
                    [enc setBuffer:b->z1_out offset:0 atIndex:2]; [enc setBuffer:b->gelu_out offset:0 atIndex:3];
                    [enc setBytes:&nE length:4 atIndex:4]; [enc setBytes:&uE length:4 atIndex:5];
                    dispatch_1d(enc, psoGeluFwd, nE); [enc endEncoding];
                    [b->mm_pw2_fwd encodeToCommandBuffer:cb leftMatrix:b->m_gelu_out rightMatrix:b->m_w_pw2 resultMatrix:b->m_pw2_out];
                    enc = [cb computeCommandEncoder];
                    [enc setBuffer:b->y_out offset:0 atIndex:0]; [enc setBuffer:b->b_pw2.w16 offset:0 atIndex:1];
                    [enc setBuffer:b->x_in offset:0 atIndex:2]; [enc setBuffer:b->y_out offset:0 atIndex:3];
                    [enc setBytes:&nX length:4 atIndex:4]; [enc setBytes:&uC length:4 atIndex:5];
                    dispatch_1d(enc, psoAddBR, nX); [enc endEncoding];

                    // Route y_out -> next block x_in (or downsample)
                    if (i == 0 || i == 2 || i == 4 || i == 5) {
                        id<MTLBlitCommandEncoder> bl = [cb blitCommandEncoder];
                        [bl copyFromBuffer:b->y_out sourceOffset:0 toBuffer:blk_ptr[i + 1].x_in destinationOffset:0 size:(size_t)nX * 2];
                        [bl endEncoding];
                    } else if (i == 1) {
                        PatchParams pp = {(uint32_t)B, 16, 12, 64, 2};
                        uint32_t nP = (uint32_t)B * 48 * 256, nO = (uint32_t)B * 48 * 128, c128 = 128;
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:b->y_out offset:0 atIndex:0]; [enc setBuffer:bufDs0Patch offset:0 atIndex:1]; [enc setBytes:&pp length:sizeof(pp) atIndex:2];
                        dispatch_1d(enc, psoPatch, nP); [enc endEncoding];
                        [mmDs0F encodeToCommandBuffer:cb leftMatrix:mDs0P rightMatrix:mDs0W resultMatrix:mDs0Out];
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:blk_ptr[2].x_in offset:0 atIndex:0]; [enc setBuffer:ds0_b.w16 offset:0 atIndex:1]; [enc setBytes:&nO length:4 atIndex:2]; [enc setBytes:&c128 length:4 atIndex:3];
                        dispatch_1d(enc, psoAddBias, nO); [enc endEncoding];
                    } else if (i == 3) {
                        PatchParams pp = {(uint32_t)B, 8, 6, 128, 2};
                        uint32_t nP = (uint32_t)B * 12 * 512, nO = (uint32_t)B * 12 * 256, c256 = 256;
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:b->y_out offset:0 atIndex:0]; [enc setBuffer:bufDs1Patch offset:0 atIndex:1]; [enc setBytes:&pp length:sizeof(pp) atIndex:2];
                        dispatch_1d(enc, psoPatch, nP); [enc endEncoding];
                        [mmDs1F encodeToCommandBuffer:cb leftMatrix:mDs1P rightMatrix:mDs1W resultMatrix:mDs1Out];
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:blk_ptr[4].x_in offset:0 atIndex:0]; [enc setBuffer:ds1_b.w16 offset:0 atIndex:1]; [enc setBytes:&nO length:4 atIndex:2]; [enc setBytes:&c256 length:4 atIndex:3];
                        dispatch_1d(enc, psoAddBias, nO); [enc endEncoding];
                    }
                }

                // 4) GAP -> Head -> Softmax Cross-Entropy
                uint32_t uB = (uint32_t)B, uHW = 12, uC256 = 256, uK = NUM_CLASSES;
                enc = [cb computeCommandEncoder];
                [enc setBuffer:blk_ptr[6].y_out offset:0 atIndex:0]; [enc setBuffer:bufPooled offset:0 atIndex:1];
                [enc setBytes:&uB length:4 atIndex:2]; [enc setBytes:&uHW length:4 atIndex:3]; [enc setBytes:&uC256 length:4 atIndex:4];
                dispatch_1d(enc, psoGapFwd, uB * uC256); [enc endEncoding];
                [mmHeadF encodeToCommandBuffer:cb leftMatrix:mPool rightMatrix:mHeadW resultMatrix:mLogits];
                uint32_t nLog = uB * uK;
                enc = [cb computeCommandEncoder];
                [enc setBuffer:bufLogits offset:0 atIndex:0]; [enc setBuffer:head_b.w16 offset:0 atIndex:1]; [enc setBytes:&nLog length:4 atIndex:2]; [enc setBytes:&uK length:4 atIndex:3];
                dispatch_1d(enc, psoAddBias, nLog);
                [enc setBuffer:bufLogits offset:0 atIndex:0]; [enc setBuffer:bufLabels offset:0 atIndex:1];
                [enc setBuffer:d_logits offset:0 atIndex:2]; [enc setBuffer:bufLosses offset:0 atIndex:3];
                float uLS = label_smooth;
                [enc setBytes:&uB length:4 atIndex:4]; [enc setBytes:&uK length:4 atIndex:5]; [enc setBytes:&uLS length:4 atIndex:6];
                dispatch_1d(enc, psoCE, uB);
                // Head bwd bias + linear
                [enc setBuffer:d_logits offset:0 atIndex:0]; [enc setBuffer:head_b.g32 offset:0 atIndex:1]; [enc setBytes:&uB length:4 atIndex:2]; [enc setBytes:&uK length:4 atIndex:3];
                dispatch_tg(enc, psoBiasGrad, uK, 128); [enc endEncoding];
                [mmHeadDW encodeToCommandBuffer:cb leftMatrix:mPool rightMatrix:mdLog resultMatrix:mdHeadW];
                [mmHeadDX encodeToCommandBuffer:cb leftMatrix:mdLog rightMatrix:mHeadW resultMatrix:mdPool];

                // GAP bwd into dact_a
                enc = [cb computeCommandEncoder];
                [enc setBuffer:d_pooled offset:0 atIndex:0]; [enc setBuffer:dact_a offset:0 atIndex:1];
                [enc setBytes:&uB length:4 atIndex:2]; [enc setBytes:&uHW length:4 atIndex:3]; [enc setBytes:&uC256 length:4 atIndex:4];
                dispatch_1d(enc, psoGapBwd, uB * uHW * uC256); [enc endEncoding];

                // 5) Backward 7 blocks (ping-pong dact_a <-> dact_b)
                id<MTLBuffer> dy_cur = dact_a, dx_nxt = dact_b;
                for (int i = 6; i >= 0; i--) {
                    Block *b = &blk_ptr[i];
                    ConvParams cp = {(uint32_t)B, (uint32_t)b->C, (uint32_t)b->H, (uint32_t)b->W};
                    uint32_t uT = (uint32_t)b->tokens, uC = (uint32_t)b->C, uE = (uint32_t)b->expC;
                    uint32_t nX = uT * uC, nE = uT * uE;
                    MPSMatrix *mDy = wrap_f16(dy_cur, b->tokens, b->C);
                    MPSMatrix *mDG = wrap_f16(d_gelu, b->tokens, b->expC);
                    MPSMatrix *mDP = wrap_f16(d_pw1, b->tokens, b->expC);
                    MPSMatrix *mDD = wrap_f16(d_dw, b->tokens, b->C);

                    enc = [cb computeCommandEncoder];
                    [enc setBuffer:dy_cur offset:0 atIndex:0]; [enc setBuffer:b->b_pw2.g32 offset:0 atIndex:1]; [enc setBytes:&uT length:4 atIndex:2]; [enc setBytes:&uC length:4 atIndex:3];
                    dispatch_tg(enc, psoBiasGrad, uC, 128); [enc endEncoding];
                    [b->mm_pw2_dw encodeToCommandBuffer:cb leftMatrix:b->m_gelu_out rightMatrix:mDy resultMatrix:b->m_dw_pw2_f32];
                    [b->mm_pw2_dx encodeToCommandBuffer:cb leftMatrix:mDy rightMatrix:b->m_w_pw2 resultMatrix:mDG];

                    enc = [cb computeCommandEncoder];
                    // FIXED: passes saved z1_out (= pw1_out + b_pw1), NOT unbiased pw1_out!
                    [enc setBuffer:b->z1_out offset:0 atIndex:0]; [enc setBuffer:d_gelu offset:0 atIndex:1]; [enc setBuffer:d_pw1 offset:0 atIndex:2]; [enc setBytes:&nE length:4 atIndex:3];
                    dispatch_1d(enc, psoGeluBwd, nE);
                    [enc setBuffer:d_pw1 offset:0 atIndex:0]; [enc setBuffer:b->b_pw1.g32 offset:0 atIndex:1]; [enc setBytes:&uT length:4 atIndex:2]; [enc setBytes:&uE length:4 atIndex:3];
                    dispatch_tg(enc, psoBiasGrad, uE, 128); [enc endEncoding];

                    [b->mm_pw1_dw encodeToCommandBuffer:cb leftMatrix:b->m_dw_out rightMatrix:mDP resultMatrix:b->m_dw_pw1_f32];
                    [b->mm_pw1_dx encodeToCommandBuffer:cb leftMatrix:mDP rightMatrix:b->m_w_pw1 resultMatrix:mDD];

                    enc = [cb computeCommandEncoder];
                    [enc setBuffer:d_dw offset:0 atIndex:0]; [enc setBuffer:b->b_dw.g32 offset:0 atIndex:1]; [enc setBytes:&uT length:4 atIndex:2]; [enc setBytes:&uC length:4 atIndex:3];
                    dispatch_tg(enc, psoBiasGrad, uC, 128);
                    [enc setBuffer:b->x_in offset:0 atIndex:0]; [enc setBuffer:d_dw offset:0 atIndex:1]; [enc setBuffer:b->w_dw.g32 offset:0 atIndex:2]; [enc setBytes:&cp length:sizeof(cp) atIndex:3];
                    dispatch_tg(enc, psoDwBwdW, uC * 49, 128);
                    [enc setBuffer:d_dw offset:0 atIndex:0]; [enc setBuffer:b->w_dw.w16 offset:0 atIndex:1]; [enc setBuffer:dx_nxt offset:0 atIndex:2]; [enc setBytes:&cp length:sizeof(cp) atIndex:3];
                    dispatch_1d(enc, psoDwBwdX, nX);
                    // Residual: dx_nxt += dy_cur
                    [enc setBuffer:dx_nxt offset:0 atIndex:0]; [enc setBuffer:dy_cur offset:0 atIndex:1]; [enc setBytes:&nX length:4 atIndex:2];
                    dispatch_1d(enc, psoAddIn, nX); [enc endEncoding];

                    id<MTLBuffer> tmp = dy_cur; dy_cur = dx_nxt; dx_nxt = tmp;
                    if (i == 4) {
                        uint32_t t12 = (uint32_t)B * 12, c256 = 256;
                        MPSMatrix *mDyDs = wrap_f16(dy_cur, B * 12, 256), *mDxP = wrap_f16(bufDs1Patch, B * 12, 512);
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:dy_cur offset:0 atIndex:0]; [enc setBuffer:ds1_b.g32 offset:0 atIndex:1]; [enc setBytes:&t12 length:4 atIndex:2]; [enc setBytes:&c256 length:4 atIndex:3];
                        dispatch_tg(enc, psoBiasGrad, c256, 128); [enc endEncoding];
                        [mmDs1DW encodeToCommandBuffer:cb leftMatrix:mDs1P rightMatrix:mDyDs resultMatrix:mdDs1W];
                        [mmDs1DX encodeToCommandBuffer:cb leftMatrix:mDyDs rightMatrix:mDs1W resultMatrix:mDxP];
                        PatchParams pp = {(uint32_t)B, 8, 6, 128, 2};
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:bufDs1Patch offset:0 atIndex:0]; [enc setBuffer:dx_nxt offset:0 atIndex:1]; [enc setBytes:&pp length:sizeof(pp) atIndex:2];
                        dispatch_1d(enc, psoUnpatch, (uint32_t)B * 48 * 128); [enc endEncoding];
                        tmp = dy_cur; dy_cur = dx_nxt; dx_nxt = tmp;
                    } else if (i == 2) {
                        uint32_t t48 = (uint32_t)B * 48, c128 = 128;
                        MPSMatrix *mDyDs = wrap_f16(dy_cur, B * 48, 128), *mDxP = wrap_f16(bufDs0Patch, B * 48, 256);
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:dy_cur offset:0 atIndex:0]; [enc setBuffer:ds0_b.g32 offset:0 atIndex:1]; [enc setBytes:&t48 length:4 atIndex:2]; [enc setBytes:&c128 length:4 atIndex:3];
                        dispatch_tg(enc, psoBiasGrad, c128, 128); [enc endEncoding];
                        [mmDs0DW encodeToCommandBuffer:cb leftMatrix:mDs0P rightMatrix:mDyDs resultMatrix:mdDs0W];
                        [mmDs0DX encodeToCommandBuffer:cb leftMatrix:mDyDs rightMatrix:mDs0W resultMatrix:mDxP];
                        PatchParams pp = {(uint32_t)B, 16, 12, 64, 2};
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:bufDs0Patch offset:0 atIndex:0]; [enc setBuffer:dx_nxt offset:0 atIndex:1]; [enc setBytes:&pp length:sizeof(pp) atIndex:2];
                        dispatch_1d(enc, psoUnpatch, (uint32_t)B * 192 * 64); [enc endEncoding];
                        tmp = dy_cur; dy_cur = dx_nxt; dx_nxt = tmp;
                    }
                }
                // Stem dW / dBias
                uint32_t t192 = (uint32_t)B * 192;
                MPSMatrix *mDyS = wrap_f16(dy_cur, B * 192, 64);
                enc = [cb computeCommandEncoder];
                [enc setBuffer:dy_cur offset:0 atIndex:0]; [enc setBuffer:stem_b.g32 offset:0 atIndex:1]; [enc setBytes:&t192 length:4 atIndex:2]; [enc setBytes:&c64 length:4 atIndex:3];
                dispatch_tg(enc, psoBiasGrad, c64, 128); [enc endEncoding];
                [mmStemDW encodeToCommandBuffer:cb leftMatrix:mStemP rightMatrix:mDyS resultMatrix:mdStemW];

                // 6) FP32-master AdamW step (caller supplies scheduled step_lr)
                float t_f = (float)(global_adam_step + (uint64_t)step + 1ULL);
                AdamParams ap = {step_lr, 0.9f, 0.999f, 1e-8f, wd, 1.0f - powf(0.9f, t_f), 1.0f - powf(0.999f, t_f), 1.0f, 0};
                enc = [cb computeCommandEncoder];
                for (int pi = 0; pi < np; pi++) {
                    ParamTensor *pt = params_ptr[pi];
                    ap.n = pt->n;
                    [enc setBuffer:pt->w32 offset:0 atIndex:0]; [enc setBuffer:pt->m32 offset:0 atIndex:1];
                    [enc setBuffer:pt->v32 offset:0 atIndex:2]; [enc setBuffer:pt->g32 offset:0 atIndex:3];
                    [enc setBuffer:pt->w16 offset:0 atIndex:4]; [enc setBytes:&ap length:sizeof(ap) atIndex:5];
                    dispatch_1d(enc, pt->is_bias ? psoAdamB : psoAdamW, pt->n);
                }
                [enc endEncoding];

                [cb commit];
                [cb waitUntilCompleted];
                if (cb.status != MTLCommandBufferStatusCompleted) {
                    fprintf(stderr, "METAL_CMD_ERR status=%ld err=%s\n", (long)cb.status, [[cb.error description] UTF8String]);
                    exit(5);
                }

                float *lp = (float *)[bufLosses contents];
                for (int b = 0; b < B; b++) avg += lp[b];
                avg /= (float)B;
                if (out_acc) {
                    *out_acc = 0.0f;
                    const _Float16 *lg = (const _Float16 *)[bufLogits contents];
                    const uint32_t *lb = (const uint32_t *)[bufLabels contents];
                    if (lg && lb) {
                    int correct = 0;
                    for (int b = 0; b < B; b++) {
                        int best_c = 0;
                        float best_v = (float)lg[b * NUM_CLASSES];
                        for (int c = 1; c < NUM_CLASSES; c++) {
                            float v = (float)lg[b * NUM_CLASSES + c];
                            if (v > best_v) { best_v = v; best_c = c; }
                        }
                        if ((uint32_t)best_c == lb[b]) correct++;
                    }
                    *out_acc = 100.0f * (float)correct / (float)B;
                    }
                }
            }
            return avg;
        };

        ParamTensor *p_stem_w = &stem_w, *p_stem_b = &stem_b;
        ParamTensor *p_ds0_w = &ds0_w, *p_ds0_b = &ds0_b;
        ParamTensor *p_ds1_w = &ds1_w, *p_ds1_b = &ds1_b;
        ParamTensor *p_head_w = &head_w, *p_head_b = &head_b;
        int (^do_export_mpbd)(const char *) = ^int(const char *path) {
            if (!path || (export_P != 3 && export_P != 4)) return -1;
            ExportTensor exp[128];
            int ne = 0;
            uint64_t *owned_u64[32]; int nu = 0;
            float *owned_f32[64]; int nf = 0;
            const char *names[7] = {"s0.b0","s0.b1","s1.b0","s1.b1","s2.b0","s2.b1","s2.b2"};
            struct { const char *k; ParamTensor *pt; int r; size_t s0, s1; } f32_items[] = {
                {"stem.w", p_stem_w, 2, 64, 32}, {"stem.b", p_stem_b, 1, 64, 0},
                {"ds0.w",  p_ds0_w,  2, 128, 256}, {"ds0.b",  p_ds0_b,  1, 128, 0},
                {"ds1.w",  p_ds1_w,  2, 256, 512}, {"ds1.b",  p_ds1_b,  1, 256, 0},
                {"head.w", p_head_w, 2, NUM_CLASSES, 256}, {"head.b", p_head_b, 1, NUM_CLASSES, 0},
            };
            for (int i = 0; i < 8; i++) {
                ExportTensor *t = &exp[ne++];
                snprintf(t->name, sizeof(t->name), "%s", f32_items[i].k);
                snprintf(t->dtype, sizeof(t->dtype), "F32");
                t->rank = f32_items[i].r; t->shape[0] = f32_items[i].s0; t->shape[1] = f32_items[i].s1;
                t->data = [f32_items[i].pt->w32 contents]; t->byte_len = f32_items[i].pt->n * 4;
            }
            for (int bi = 0; bi < 7; bi++) {
                Block *b = &blk_ptr[bi];
                ExportTensor *tdw = &exp[ne++];
                snprintf(tdw->name, sizeof(tdw->name), "%s.dw.w", names[bi]); snprintf(tdw->dtype, sizeof(tdw->dtype), "F32");
                tdw->rank = 2; tdw->shape[0] = (size_t)b->C; tdw->shape[1] = 49; tdw->data = [b->w_dw.w32 contents]; tdw->byte_len = b->w_dw.n * 4;
                ExportTensor *tdb = &exp[ne++];
                snprintf(tdb->name, sizeof(tdb->name), "%s.dw.b", names[bi]); snprintf(tdb->dtype, sizeof(tdb->dtype), "F32");
                tdb->rank = 1; tdb->shape[0] = (size_t)b->C; tdb->data = [b->b_dw.w32 contents]; tdb->byte_len = b->b_dw.n * 4;
                ExportTensor *tp1b = &exp[ne++];
                snprintf(tp1b->name, sizeof(tp1b->name), "%s.pw1.b", names[bi]); snprintf(tp1b->dtype, sizeof(tp1b->dtype), "F32");
                tp1b->rank = 1; tp1b->shape[0] = (size_t)b->expC; tp1b->data = [b->b_pw1.w32 contents]; tp1b->byte_len = b->b_pw1.n * 4;
                ExportTensor *tp2b = &exp[ne++];
                snprintf(tp2b->name, sizeof(tp2b->name), "%s.pw2.b", names[bi]); snprintf(tp2b->dtype, sizeof(tp2b->dtype), "F32");
                tp2b->rank = 1; tp2b->shape[0] = (size_t)b->C; tp2b->data = [b->b_pw2.w32 contents]; tp2b->byte_len = b->b_pw2.n * 4;
                for (int widx = 0; widx < 2; widx++) {
                    ParamTensor *pt = (widx == 0) ? &b->w_pw1 : &b->w_pw2;
                    size_t out_f = (widx == 0) ? (size_t)b->expC : (size_t)b->C;
                    size_t in_f  = (widx == 0) ? (size_t)b->C : (size_t)b->expC;
                    size_t nb = in_f / 64;
                    uint64_t *planes_buf = (uint64_t *)calloc(out_f * nb * (size_t)export_P, 8);
                    float *scales_buf = (float *)calloc(out_f * nb * (size_t)export_P, 4);
                    float *offs_buf = (float *)calloc(out_f * nb, 4);
                    if (!planes_buf || !scales_buf || !offs_buf) {
                        free(planes_buf); free(scales_buf); free(offs_buf);
                        for (int i = 0; i < nu; i++) free(owned_u64[i]);
                        for (int i = 0; i < nf; i++) free(owned_f32[i]);
                        return -5;
                    }
                    owned_u64[nu++] = planes_buf;
                    owned_f32[nf++] = scales_buf;
                    owned_f32[nf++] = offs_buf;
                    const float *src = (const float *)[pt->w32 contents];
                    for (size_t i = 0; i < out_f * nb; i++) {
                        uint64_t pl[6]; float al[6], bt, rec[64];
                        mpbd_cals_encode_block(src + i * 64, export_P, 6, pl, al, &bt, rec);
                        for (int p = 0; p < export_P; p++) {
                            planes_buf[i * (size_t)export_P + (size_t)p] = pl[p];
                            scales_buf[i * (size_t)export_P + (size_t)p] = al[p];
                        }
                        offs_buf[i] = bt;
                    }
                    const char *wk = (widx == 0) ? "pw1" : "pw2";
                    ExportTensor *tp = &exp[ne++];
                    snprintf(tp->name, sizeof(tp->name), "%s.%s.planes_u64", names[bi], wk);
                    snprintf(tp->dtype, sizeof(tp->dtype), "U64");
                    tp->rank = 3; tp->shape[0] = out_f; tp->shape[1] = nb; tp->shape[2] = (size_t)export_P;
                    tp->data = planes_buf; tp->byte_len = out_f * nb * (size_t)export_P * 8;
                    ExportTensor *ts = &exp[ne++];
                    snprintf(ts->name, sizeof(ts->name), "%s.%s.scales", names[bi], wk);
                    snprintf(ts->dtype, sizeof(ts->dtype), "F32");
                    ts->rank = 3; ts->shape[0] = out_f; ts->shape[1] = nb; ts->shape[2] = (size_t)export_P;
                    ts->data = scales_buf; ts->byte_len = out_f * nb * (size_t)export_P * 4;
                    ExportTensor *to = &exp[ne++];
                    snprintf(to->name, sizeof(to->name), "%s.%s.offsets", names[bi], wk);
                    snprintf(to->dtype, sizeof(to->dtype), "F32");
                    to->rank = 2; to->shape[0] = out_f; to->shape[1] = nb;
                    to->data = offs_buf; to->byte_len = out_f * nb * 4;
                }
            }
            int rc = write_safetensors_mpbd(path, export_P, exp, ne);
            if (rc == 0) {
                FILE *f = fopen(path, "rb");
                long sz = 0;
                if (f) { fseek(f, 0, SEEK_END); sz = ftell(f); fclose(f); }
                printf("MPBD_SAFETENSORS_EXPORT_OK path=%s tensors=%d planes=%d bytes=%ld\n",
                       path, ne, export_P, sz);
            } else {
                printf("MPBD_SAFETENSORS_EXPORT_ERR rc=%d\n", rc);
            }
            for (int i = 0; i < nu; i++) free(owned_u64[i]);
            for (int i = 0; i < nf; i++) free(owned_f32[i]);
            return rc;
        };

        if (ipc_worker) {
            umw_cmd_t cmd;
            uint32_t last_step = 0;
            int ipc_rc = 0;
            while (fread(&cmd, sizeof(cmd), 1, stdin) == 1) {
                umw_ack_t ack;
                memset(&ack, 0, sizeof(ack));
                ack.magic = UMW_ACK_MAGIC;
                ack.step = last_step;
                ack.loss = last_loss;
                if (cmd.magic != UMW_CMD_MAGIC || (cmd.flags & UMW_RESERVED_FLAGS_MASK) != 0 || !isfinite(cmd.lr) || cmd.lr < 0.0f) {
                    ack.status = 1u;
                    fwrite(&ack, sizeof(ack), 1, ipc_out);
                    fflush(ipc_out);
                    continue;
                }
                if (cmd.op == UMW_OP_PING) {
                    fwrite(&ack, sizeof(ack), 1, ipc_out);
                    fflush(ipc_out);
                } else if (cmd.op == UMW_OP_TRAIN_STEP || cmd.op == UMW_OP_TRAIN_BATCH) {
                    uint32_t n_steps = (cmd.op == UMW_OP_TRAIN_BATCH) ? ((uint32_t)(cmd.flags >> UMW_BATCH_STEPS_SHIFT) & 0xFFu) : 1u;
                    if (n_steps == 0 || cmd.step > UINT32_MAX - (n_steps - 1u)) {
                        ack.status = 2u;
                        fwrite(&ack, sizeof(ack), 1, ipc_out);
                        fflush(ipc_out);
                        continue;
                    }
                    double bt0 = now_ms();
                    for (uint32_t si = 0; si < n_steps; si++) {
                        uint32_t cur = cmd.step + si;
                        float step_acc = 0.0f; float avg = run_one_step((int)si, cmd.lr, &step_acc); (void)step_acc;
                        if (cur == 0) first_loss = avg;
                        last_loss = avg;
                        last_step = cur;
                    }
                    global_adam_step += (uint64_t)n_steps;
                    double elapsed_ms = now_ms() - bt0;
                    ack.step = last_step;
                    ack.loss = last_loss;
                    ack.step_ms = (float)(elapsed_ms / (double)n_steps);
                    if ((cmd.flags & UMW_FLAG_NO_ACK) == 0) {
                        fwrite(&ack, sizeof(ack), 1, ipc_out);
                        fflush(ipc_out);
                    }
                } else if (cmd.op == UMW_OP_SAVE_TEACHER) {
                    const char *sp = save_teacher ? save_teacher : "teacher_ipc.tch2";
                    int src_rc = save_teacher_f32(sp, all_params, np, global_adam_step);
                    ack.status = (src_rc == 0) ? 0u : 3u;
                    fprintf(stderr, "IPC_TEACHER_SAVE path=%s rc=%d\n", sp, src_rc);
                    fwrite(&ack, sizeof(ack), 1, ipc_out);
                    fflush(ipc_out);
                } else if (cmd.op == UMW_OP_EXPORT_MPBD) {
                    const char *ep = export_path ? export_path : "mpbd_ipc.safetensors";
                    int erc = do_export_mpbd(ep);
                    ack.status = (erc == 0) ? 0u : 5u;
                    fprintf(stderr, "IPC_EXPORT_MPBD path=%s planes=%d rc=%d\n", ep, export_P, erc);
                    fwrite(&ack, sizeof(ack), 1, ipc_out);
                    fflush(ipc_out);
                } else if (cmd.op == UMW_OP_SHUTDOWN) {
                    fwrite(&ack, sizeof(ack), 1, ipc_out);
                    fflush(ipc_out);
                    break;
                } else {
                    ack.status = 4u;
                    fwrite(&ack, sizeof(ack), 1, ipc_out);
                    fflush(ipc_out);
                }
            }
            if (use_real_data) free_umc1(&train_ds);
            fclose(ipc_out);
            return ipc_rc;
        }

        for (int step = 0; step < total_steps; step++) {
            if (step == warmup) tStart = now_ms();
            float step_lr = base_lr;
            if (step < warmup) {
                step_lr = base_lr * (float)(step + 1) / (float)(warmup > 0 ? warmup : 1);
            } else if (iters > 1) {
                float prog = (float)(step - warmup) / (float)(iters - 1);
                if (prog > 1.0f) prog = 1.0f;
                step_lr = min_lr + 0.5f * (base_lr - min_lr) * (1.0f + cosf(3.14159265359f * prog));
            }
            float step_acc = 0.0f;
            float avg = run_one_step(step, step_lr, &step_acc);
            if (step == 0) { first_loss = avg; first_acc = step_acc; }
            last_loss = avg;
            last_acc = step_acc;
        }
        double ms_per_step = (now_ms() - tStart) / (double)iters;
        double img_per_sec = (ms_per_step >= 1e-9) ? ((double)B * 1000.0 / ms_per_step) : 0.0;
        double epoch_100k_s = (img_per_sec >= 1e-9) ? (100000.0 / img_per_sec) : 0.0;
        printf("METAL_TRAINER_OK layout=2+2+3 classes=%d batch=%d mpbd=%d planes=%d uniform=%d iters=%d ms_per_step=%.3f img_per_sec=%.1f epoch_100k_s=%.2f loss=%.4f->%.4f acc=%.2f%%->%.2f%%\n",
               NUM_CLASSES, B, use_mpbd, export_P, uniform_sampling, iters, ms_per_step, img_per_sec, epoch_100k_s, first_loss, last_loss, first_acc, last_acc);
        if (save_teacher) {
            uint64_t next_adam_step = global_adam_step + (uint64_t)total_steps;
            int src_rc = save_teacher_f32(save_teacher, all_params, np, next_adam_step);
            if (src_rc == 0) printf("TEACHER_SAVED path=%s tensors=%d adam_step=%llu\n", save_teacher, np, (unsigned long long)next_adam_step);
            else { fprintf(stderr, "TEACHER_SAVE_ERR path=%s rc=%d\n", save_teacher, src_rc); return 4; }
        }
        int val_rc = 0;
            // Optional held-out validation evaluation (sequential forward-only, zero weight updates)
        if (val_path != NULL) {
            UmcDataset val_ds = {0};
            if (load_umc1(val_path, (uint32_t)NUM_CLASSES, &val_ds, 1) == 0) {
                uint32_t v_total = 0, v_correct = 0;
                uint32_t cls_tot[64] = {0}, cls_ok[64] = {0};
                int n_batches = (int)(val_ds.count / (uint32_t)B);
                if (n_batches == 0) {
                    fprintf(stderr, "VAL_ERR samples=0 count=%u batch=%d (dropped=%u)\n", val_ds.count, B, val_ds.count);
                    free_umc1(&val_ds);
                    val_rc = 1;
                } else {
                if (use_mpbd) {
                    id<MTLCommandBuffer> cbQ = [q commandBuffer];
                    id<MTLComputeCommandEncoder> encQ = [cbQ computeCommandEncoder];
                    [encQ setComputePipelineState:psoMpbd];
                    for (int pi = 0; pi < np; pi++) {
                        ParamTensor *pt = params_ptr[pi];
                        if (!pt->use_mpbd) continue;
                        uint32_t nb = pt->n / 64;
                        [encQ setBuffer:pt->w32 offset:0 atIndex:0];
                        [encQ setBuffer:pt->wq16 offset:0 atIndex:1];
                        [encQ setBytes:&nb length:4 atIndex:2];
                        [encQ setBytes:&uPlanes length:4 atIndex:3];
                        [encQ dispatchThreadgroups:MTLSizeMake(nb, 1, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
                    }
                    [encQ endEncoding]; [cbQ commit]; [cbQ waitUntilCompleted];
                }
                for (int bi = 0; bi < n_batches; bi++) {
                    fill_batch_from_umc1(&val_ds, B, img_p, lbl_p, bi * B);
                    @autoreleasepool {
                        id<MTLCommandBuffer> cb = [q commandBuffer];
                        PatchParams ppS = {(uint32_t)B, 64, 48, 2, 4};
                        uint32_t nS = (uint32_t)B * 192 * 32, nSO = (uint32_t)B * 192 * 64, c64 = 64;
                        id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                        [enc setBuffer:bufImg offset:0 atIndex:0]; [enc setBuffer:bufStemPatch offset:0 atIndex:1]; [enc setBytes:&ppS length:sizeof(ppS) atIndex:2];
                        dispatch_1d(enc, psoPatch, nS); [enc endEncoding];
                        [mmStemF encodeToCommandBuffer:cb leftMatrix:mStemP rightMatrix:mStemW resultMatrix:mStemOut];
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:blk_ptr[0].x_in offset:0 atIndex:0]; [enc setBuffer:stem_b.w16 offset:0 atIndex:1]; [enc setBytes:&nSO length:4 atIndex:2]; [enc setBytes:&c64 length:4 atIndex:3];
                        dispatch_1d(enc, psoAddBias, nSO); [enc endEncoding];
                        for (int i = 0; i < 7; i++) {
                            Block *b = &blk_ptr[i];
                            ConvParams cp = {(uint32_t)B, (uint32_t)b->C, (uint32_t)b->H, (uint32_t)b->W};
                            uint32_t nX = (uint32_t)b->tokens * (uint32_t)b->C;
                            uint32_t nE = (uint32_t)b->tokens * (uint32_t)b->expC;
                            uint32_t uC = (uint32_t)b->C, uE = (uint32_t)b->expC;
                            enc = [cb computeCommandEncoder];
                            [enc setBuffer:b->x_in offset:0 atIndex:0]; [enc setBuffer:b->w_dw.w16 offset:0 atIndex:1];
                            [enc setBuffer:b->b_dw.w16 offset:0 atIndex:2]; [enc setBuffer:b->dw_out offset:0 atIndex:3];
                            [enc setBytes:&cp length:sizeof(cp) atIndex:4];
                            dispatch_1d(enc, psoDwFwd, nX); [enc endEncoding];
                            [b->mm_pw1_fwd encodeToCommandBuffer:cb leftMatrix:b->m_dw_out rightMatrix:b->m_w_pw1 resultMatrix:b->m_pw1_out];
                            enc = [cb computeCommandEncoder];
                            [enc setBuffer:b->z1_out offset:0 atIndex:0]; [enc setBuffer:b->b_pw1.w16 offset:0 atIndex:1];
                            [enc setBuffer:b->z1_out offset:0 atIndex:2]; [enc setBuffer:b->gelu_out offset:0 atIndex:3];
                            [enc setBytes:&nE length:4 atIndex:4]; [enc setBytes:&uE length:4 atIndex:5];
                            dispatch_1d(enc, psoGeluFwd, nE); [enc endEncoding];
                            [b->mm_pw2_fwd encodeToCommandBuffer:cb leftMatrix:b->m_gelu_out rightMatrix:b->m_w_pw2 resultMatrix:b->m_pw2_out];
                            enc = [cb computeCommandEncoder];
                            [enc setBuffer:b->y_out offset:0 atIndex:0]; [enc setBuffer:b->b_pw2.w16 offset:0 atIndex:1];
                            [enc setBuffer:b->x_in offset:0 atIndex:2]; [enc setBuffer:b->y_out offset:0 atIndex:3];
                            [enc setBytes:&nX length:4 atIndex:4]; [enc setBytes:&uC length:4 atIndex:5];
                            dispatch_1d(enc, psoAddBR, nX); [enc endEncoding];
                            if (i == 0 || i == 2 || i == 4 || i == 5) {
                                id<MTLBlitCommandEncoder> bl = [cb blitCommandEncoder];
                                [bl copyFromBuffer:b->y_out sourceOffset:0 toBuffer:blk_ptr[i + 1].x_in destinationOffset:0 size:(size_t)nX * 2];
                                [bl endEncoding];
                            } else if (i == 1) {
                                PatchParams pp = {(uint32_t)B, 16, 12, 64, 2};
                                uint32_t nP = (uint32_t)B * 48 * 256, nO = (uint32_t)B * 48 * 128, c128 = 128;
                                enc = [cb computeCommandEncoder];
                                [enc setBuffer:b->y_out offset:0 atIndex:0]; [enc setBuffer:bufDs0Patch offset:0 atIndex:1]; [enc setBytes:&pp length:sizeof(pp) atIndex:2];
                                dispatch_1d(enc, psoPatch, nP); [enc endEncoding];
                                [mmDs0F encodeToCommandBuffer:cb leftMatrix:mDs0P rightMatrix:mDs0W resultMatrix:mDs0Out];
                                enc = [cb computeCommandEncoder];
                                [enc setBuffer:blk_ptr[2].x_in offset:0 atIndex:0]; [enc setBuffer:ds0_b.w16 offset:0 atIndex:1]; [enc setBytes:&nO length:4 atIndex:2]; [enc setBytes:&c128 length:4 atIndex:3];
                                dispatch_1d(enc, psoAddBias, nO); [enc endEncoding];
                            } else if (i == 3) {
                                PatchParams pp = {(uint32_t)B, 8, 6, 128, 2};
                                uint32_t nP = (uint32_t)B * 12 * 512, nO = (uint32_t)B * 12 * 256, c256 = 256;
                                enc = [cb computeCommandEncoder];
                                [enc setBuffer:b->y_out offset:0 atIndex:0]; [enc setBuffer:bufDs1Patch offset:0 atIndex:1]; [enc setBytes:&pp length:sizeof(pp) atIndex:2];
                                dispatch_1d(enc, psoPatch, nP); [enc endEncoding];
                                [mmDs1F encodeToCommandBuffer:cb leftMatrix:mDs1P rightMatrix:mDs1W resultMatrix:mDs1Out];
                                enc = [cb computeCommandEncoder];
                                [enc setBuffer:blk_ptr[4].x_in offset:0 atIndex:0]; [enc setBuffer:ds1_b.w16 offset:0 atIndex:1]; [enc setBytes:&nO length:4 atIndex:2]; [enc setBytes:&c256 length:4 atIndex:3];
                                dispatch_1d(enc, psoAddBias, nO); [enc endEncoding];
                            }
                        }
                        uint32_t uB = (uint32_t)B, uHW = 12, uC256 = 256, uK = NUM_CLASSES;
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:blk_ptr[6].y_out offset:0 atIndex:0]; [enc setBuffer:bufPooled offset:0 atIndex:1];
                        [enc setBytes:&uB length:4 atIndex:2]; [enc setBytes:&uHW length:4 atIndex:3]; [enc setBytes:&uC256 length:4 atIndex:4];
                        dispatch_1d(enc, psoGapFwd, uB * uC256); [enc endEncoding];
                        [mmHeadF encodeToCommandBuffer:cb leftMatrix:mPool rightMatrix:mHeadW resultMatrix:mLogits];
                        uint32_t nLog = uB * uK;
                        enc = [cb computeCommandEncoder];
                        [enc setBuffer:bufLogits offset:0 atIndex:0]; [enc setBuffer:head_b.w16 offset:0 atIndex:1]; [enc setBytes:&nLog length:4 atIndex:2]; [enc setBytes:&uK length:4 atIndex:3];
                        dispatch_1d(enc, psoAddBias, nLog); [enc endEncoding];
                        [cb commit];
                        [cb waitUntilCompleted];
                        const _Float16 *lg = (const _Float16 *)[bufLogits contents];
                        const uint32_t *lb = (const uint32_t *)[bufLabels contents];
                        for (int b = 0; b < B; b++) {
                            int best_c = 0;
                            float best_v = (float)lg[b * NUM_CLASSES];
                            for (int c = 1; c < NUM_CLASSES; c++) {
                                float v = (float)lg[b * NUM_CLASSES + c];
                                if (v > best_v) { best_v = v; best_c = c; }
                            }
                            uint32_t tgt = lb[b];
                            v_total++;
                            if (tgt < 64) {
                                cls_tot[tgt]++;
                                if ((uint32_t)best_c == tgt) { v_correct++; cls_ok[tgt]++; }
                            }
                        }
                    }
                }
                double top1 = v_total ? 100.0 * (double)v_correct / (double)v_total : 0.0;
                double macro_sum = 0.0, worst_acc = 100.0;
                int n_seen = 0, worst_cls = 0;
                for (int c = 0; c < NUM_CLASSES && c < 64; c++) {
                    if (cls_tot[c] > 0) {
                        double ca = 100.0 * (double)cls_ok[c] / (double)cls_tot[c];
                        macro_sum += ca; n_seen++;
                        if (ca < worst_acc) { worst_acc = ca; worst_cls = c; }
                    }
                }
                double macro = n_seen ? macro_sum / (double)n_seen : 0.0;
                if (n_seen == 0) worst_acc = 0.0;
                printf("VAL_OK samples=%u top1_acc=%.2f%% macro_acc=%.2f%% worst_cls=%d worst_acc=%.2f%% mpbd=%d\n",
                       v_total, top1, macro, worst_cls, worst_acc, use_mpbd);
                free_umc1(&val_ds);
                }
            } else {
                fprintf(stderr, "VAL_LOAD_ERR path=%s\n", val_path);
                val_rc = 1;
            }
        }


        if (use_real_data) free_umc1(&train_ds);

        // Optional canonical uniform MPBD DType::U64 .safetensors export (incl. ALL biases & DWConv)
        if (val_rc != 0) return val_rc;
        if (export_path != NULL) {
            if (export_P != 3 && export_P != 4) {
                fprintf(stderr, "ERROR: --export requires --planes 3 or 4 (got %d)\n", export_P);
                return 2;
            }
            if (do_export_mpbd(export_path) != 0) {
                fprintf(stderr, "ERROR: MPBD export failed path=%s\n", export_path);
                return 1;
            }
        }

        // Canonical CALS SQNR study (exact corrected bpp = P + 0.25*(P+1))
        run_cals_sqnr_study();
    }
    return 0;
}
