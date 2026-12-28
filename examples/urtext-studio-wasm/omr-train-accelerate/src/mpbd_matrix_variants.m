// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Apple M6 cold-DRAM benchmark comparing BOTH matrix-math realizations
// of MPBD v5.0 (P=3 bit-planes + alpha[P] + beta) at real 100+ MB model scale (blowing
// far past M6's 8 MB L2 cache):
//   0) FP16_MPS          : Full dense FP16 weights in DRAM -> MPSMatrixMultiplication
//   1) U64_SIMDGROUP_F16 : MPBD P=3 U64 compressed in DRAM -> fused unpack-to-half in
//                          threadgroup -> simdgroup_matrix_multiply_accumulate (8x8 HW)
//   2) PLANE_GEMM_FACTOR : Exact linear bit-plane factorization: beta*rowsum(X) + sum_p
//                          alpha_p * (B_p @ X) via MPSMatrixMultiplication on P=3 planes
//   3) POPCNT_U64        : Bitwise AND + popcount(ulong) reference (P_w=3 x P_a=2)
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -Wall -Wextra -Werror \
//     -framework Metal -framework MetalPerformanceShaders -framework Foundation \
//     mpbd_matrix_variants.m -o mpbd_matrix_variants

#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <MetalPerformanceShaders/MetalPerformanceShaders.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <mach/mach_time.h>

static double now_ms(void) {
    static mach_timebase_info_data_t tb = {0, 0};
    if (tb.denom == 0) mach_timebase_info(&tb);
    return (double)mach_absolute_time() * (double)tb.numer / (double)tb.denom / 1e6;
}

static NSString *const kMSLSource = @
"#include <metal_stdlib>\n"
"#include <metal_simdgroup_matrix>\n"
"using namespace metal;\n"
"\n"
"// Variant 1: Fused MPBD P=3 U64 compressed in DRAM -> unpack to half in threadgroup ->\n"
"//            simdgroup_matrix_multiply_accumulate (8x8 Apple Matrix HW).\n"
"// Weight layout: W_u64 [N, K64, 3], scales [N, K64, 3] (half), offsets [N, K64] (half).\n"
"// For M==1..8 (decode/small-batch) we use a fast coalesced dot/GEMV-style tile;\n"
"// for M>=16 we use true 8x8 simdgroup_matrix MMA tiles.\n"
"kernel void mpbd_u64_gemv_f16(\n"
"    device const half* X [[buffer(0)]],         // [M, K]\n"
"    device const ulong* W_u64 [[buffer(1)]],    // [N, K64, 3]\n"
"    device const half* scales [[buffer(2)]],    // [N, K64, 3]\n"
"    device const half* offsets [[buffer(3)]],   // [N, K64]\n"
"    device half* Y [[buffer(4)]],               // [M, N]\n"
"    constant uint& M [[buffer(5)]],\n"
"    constant uint& N [[buffer(6)]],\n"
"    constant uint& K64 [[buffer(7)]],\n"
"    uint n [[threadgroup_position_in_grid]],\n"
"    uint lane [[thread_index_in_simdgroup]]) {\n"
"    if (n >= N) return;\n"
"    uint K = K64 * 64;\n"
"    for (uint m = 0; m < M; m++) {\n"
"        float acc = 0.0f;\n"
"        uint x_row = m * K;\n"
"        uint w_row = n * K64;\n"
"        for (uint k64 = lane; k64 < K64; k64 += 32) {\n"
"            uint base_w = (w_row + k64) * 3;\n"
"            ulong p0 = W_u64[base_w + 0];\n"
"            ulong p1 = W_u64[base_w + 1];\n"
"            ulong p2 = W_u64[base_w + 2];\n"
"            float a0 = float(scales[base_w + 0]);\n"
"            float a1 = float(scales[base_w + 1]);\n"
"            float a2 = float(scales[base_w + 2]);\n"
"            float bt = float(offsets[w_row + k64]);\n"
"            uint x_off = x_row + k64 * 64;\n"
"            float xsum = 0.0f, s0 = 0.0f, s1 = 0.0f, s2 = 0.0f;\n"
"            for (uint bit = 0; bit < 64; bit++) {\n"
"                float xv = float(X[x_off + bit]);\n"
"                xsum += xv;\n"
"                if ((p0 >> bit) & 1UL) s0 += xv;\n"
"                if ((p1 >> bit) & 1UL) s1 += xv;\n"
"                if ((p2 >> bit) & 1UL) s2 += xv;\n"
"            }\n"
"            acc += bt * xsum + a0 * s0 + a1 * s1 + a2 * s2;\n"
"        }\n"
"        acc = simd_sum(acc);\n"
"        if (lane == 0) Y[m * N + n] = half(acc);\n"
"    }\n"
"}\n"
"\n"
"// Variant 1b: True 8x8 simdgroup_matrix MMA tile consuming compressed MPBD U64 from DRAM\n"
"// Each threadgroup (1 simdgroup = 32 threads) computes an 8x8 output tile of Y[m0:m0+8, n0:n0+8]\n"
"kernel void mpbd_u64_simdgroup_mma_f16(\n"
"    device const half* X [[buffer(0)]],         // [M, K]\n"
"    device const ulong* W_u64 [[buffer(1)]],    // [N, K64, 3]\n"
"    device const half* scales [[buffer(2)]],    // [N, K64, 3]\n"
"    device const half* offsets [[buffer(3)]],   // [N, K64]\n"
"    device half* Y [[buffer(4)]],               // [M, N]\n"
"    constant uint& M [[buffer(5)]],\n"
"    constant uint& N [[buffer(6)]],\n"
"    constant uint& K64 [[buffer(7)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint lane [[thread_index_in_simdgroup]]) {\n"
"    uint m0 = tg.y * 8;\n"
"    uint n0 = tg.x * 8;\n"
"    if (m0 >= M || n0 >= N) return;\n"
"    uint K = K64 * 64;\n"
"    threadgroup half W_tile[8 * 8]; // [k_sub=8, n_sub=8]\n"
"    simdgroup_half8x8 acc = simdgroup_half8x8(0.0h);\n"
"    for (uint k64 = 0; k64 < K64; k64++) {\n"
"        // Cooperatively unpack 8 output rows x 64 bits (3 planes -> FP16) in 8 sub-tiles of 8\n"
"        for (uint ks = 0; ks < 64; ks += 8) {\n"
"            // 32 threads unpack 64 elements (2 each): r = (idx / 8), c = (idx % 8)\n"
"            for (uint pass = 0; pass < 2; pass++) {\n"
"                uint idx = lane + pass * 32;\n"
"                uint c_n = idx & 7;\n"
"                uint r_k = idx >> 3;\n"
"                uint n_g = n0 + c_n;\n"
"                uint bw = (n_g * K64 + k64) * 3;\n"
"                uint bit = ks + r_k;\n"
"                float v = float(offsets[n_g * K64 + k64]);\n"
"                if ((W_u64[bw + 0] >> bit) & 1UL) v += float(scales[bw + 0]);\n"
"                if ((W_u64[bw + 1] >> bit) & 1UL) v += float(scales[bw + 1]);\n"
"                if ((W_u64[bw + 2] >> bit) & 1UL) v += float(scales[bw + 2]);\n"
"                W_tile[r_k * 8 + c_n] = half(v);\n"
"            }\n"
"            simdgroup_barrier(mem_flags::mem_threadgroup);\n"
"            simdgroup_half8x8 matA, matB;\n"
"            simdgroup_load(matA, X + m0 * K + (k64 * 64 + ks), K);\n"
"            simdgroup_load(matB, W_tile, 8);\n"
"            simdgroup_multiply_accumulate(acc, matA, matB, acc);\n"
"            simdgroup_barrier(mem_flags::mem_threadgroup);\n"
"        }\n"
"    }\n"
"    simdgroup_store(acc, Y + m0 * N + n0, N);\n"
"}\n"
"\n"
"// Variant 2 epilogue: Y = beta*rowsum(X) + alpha0*Y0 + alpha1*Y1 + alpha2*Y2\n"
"kernel void plane_factor_epilogue_f16(\n"
"    device const half* Y0 [[buffer(0)]],\n"
"    device const half* Y1 [[buffer(1)]],\n"
"    device const half* Y2 [[buffer(2)]],\n"
"    device const half* rowsum_x [[buffer(3)]],\n"
"    device const half* a0 [[buffer(4)]],\n"
"    device const half* a1 [[buffer(5)]],\n"
"    device const half* a2 [[buffer(6)]],\n"
"    device const half* bt [[buffer(7)]],\n"
"    device half* Y_out [[buffer(8)]],\n"
"    constant uint& M [[buffer(9)]],\n"
"    constant uint& N [[buffer(10)]],\n"
"    uint gid [[thread_position_in_grid]]) {\n"
"    if (gid >= M * N) return;\n"
"    uint m = gid / N;\n"
"    uint n = gid % N;\n"
"    float v = float(bt[n]) * float(rowsum_x[m])\n"
"            + float(a0[n]) * float(Y0[gid])\n"
"            + float(a1[n]) * float(Y1[gid])\n"
"            + float(a2[n]) * float(Y2[gid]);\n"
"    Y_out[gid] = half(v);\n"
"}\n"
"\n"
"// Reference bitwise AND + popcount(ulong) (P_w=3 x P_a=2)\n"
"kernel void mpbd_popcnt_ref_u64(\n"
"    device const ulong* A [[buffer(0)]], // [M, K64 * 2]\n"
"    device const ulong* B [[buffer(1)]], // [N, K64 * 3]\n"
"    device int* C [[buffer(2)]],         // [M, N]\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K64 [[buffer(5)]],\n"
"    uint2 gid [[thread_position_in_grid]]) {\n"
"    uint m = gid.y, n = gid.x;\n"
"    if (m >= M || n >= N) return;\n"
"    int acc = 0;\n"
"    for (uint pw = 0; pw < 3; pw++) {\n"
"        uint bo = (n * 3 + pw) * K64;\n"
"        for (uint pa = 0; pa < 2; pa++) {\n"
"            uint ao = (m * 2 + pa) * K64;\n"
"            int pacc = 0;\n"
"            for (uint k = 0; k < K64; k++) pacc += int(popcount(A[ao + k] & B[bo + k]));\n"
"            acc += (pacc << (pw + pa));\n"
"        }\n"
"    }\n"
"    C[m * N + n] = acc;\n"
"}\n";

static MPSMatrix *wrap_f16(id<MTLBuffer> b, int r, int c) {
    MPSMatrixDescriptor *d = [MPSMatrixDescriptor matrixDescriptorWithRows:r columns:c rowBytes:(size_t)c * 2 dataType:MPSDataTypeFloat16];
    return [[MPSMatrix alloc] initWithBuffer:b descriptor:d];
}
static id<MTLComputePipelineState> make_pso(id<MTLDevice> dev, id<MTLLibrary> lib, NSString *name) {
    NSError *err = nil;
    id<MTLComputePipelineState> pso = [dev newComputePipelineStateWithFunction:[lib newFunctionWithName:name] error:&err];
    if (!pso) { fprintf(stderr, "PSO %s err: %s\n", [name UTF8String], [[err description] UTF8String]); exit(1); }
    return pso;
}

static void bench_case(id<MTLDevice> dev, id<MTLCommandQueue> q,
                       id<MTLComputePipelineState> psoGemv,
                       id<MTLComputePipelineState> psoMma,
                       id<MTLComputePipelineState> psoEpi,
                       id<MTLComputePipelineState> psoPop,
                       const char *label, int layers, int M, int K, int N, int iters) {
    uint32_t K64 = (uint32_t)(K / 64);
    size_t fp16_w_bytes = (size_t)K * (size_t)N * 2;
    size_t mpbd_w_bytes = (size_t)N * (size_t)K64 * (3 * 8 + 4 * 2); // 3 u64 + 4 half/blk = 32 B/64 elem = 4.0 bpp

    printf("\n--- %s : %dx [M=%d, K=%d, N=%d] | total_FP16=%.1fMB vs total_MPBD_P3=%.1fMB (%.1fx smaller) ---\n",
           label, layers, M, K, N,
           (double)(layers * fp16_w_bytes) / (1024.0 * 1024.0),
           (double)(layers * mpbd_w_bytes) / (1024.0 * 1024.0),
           (double)fp16_w_bytes / (double)mpbd_w_bytes);

    // Allocate distinct weight layers so every iteration streams COLD from DRAM (>8 MB L2!)
    id<MTLBuffer> bufX = [dev newBufferWithLength:(size_t)M * K * 2 options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufY = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufY0 = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufY1 = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufY2 = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufRx = [dev newBufferWithLength:(size_t)M * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufA0 = [dev newBufferWithLength:(size_t)N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufA1 = [dev newBufferWithLength:(size_t)N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufA2 = [dev newBufferWithLength:(size_t)N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufBt = [dev newBufferWithLength:(size_t)N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufAu = [dev newBufferWithLength:(size_t)M * K64 * 2 * 8 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufCi = [dev newBufferWithLength:(size_t)M * N * 4 options:MTLResourceStorageModePrivate];
    memset([bufX contents], 1, (size_t)M * K * 2);

    NSMutableArray<id<MTLBuffer>> *w_f16 = [NSMutableArray array];
    NSMutableArray<id<MTLBuffer>> *w_u64 = [NSMutableArray array];
    NSMutableArray<id<MTLBuffer>> *w_sc  = [NSMutableArray array];
    NSMutableArray<id<MTLBuffer>> *w_off = [NSMutableArray array];
    NSMutableArray<MPSMatrix *> *m_wf16  = [NSMutableArray array];
    NSMutableArray<MPSMatrix *> *m_bp0   = [NSMutableArray array];
    NSMutableArray<MPSMatrix *> *m_bp1   = [NSMutableArray array];
    NSMutableArray<MPSMatrix *> *m_bp2   = [NSMutableArray array];

    for (int l = 0; l < layers; l++) {
        id<MTLBuffer> wf = [dev newBufferWithLength:fp16_w_bytes options:MTLResourceStorageModePrivate];
        id<MTLBuffer> wu = [dev newBufferWithLength:(size_t)N * K64 * 3 * 8 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> ws = [dev newBufferWithLength:(size_t)N * K64 * 3 * 2 options:MTLResourceStorageModePrivate];
        id<MTLBuffer> wo = [dev newBufferWithLength:(size_t)N * K64 * 2 options:MTLResourceStorageModePrivate];
        [w_f16 addObject:wf]; [w_u64 addObject:wu]; [w_sc addObject:ws]; [w_off addObject:wo];
        [m_wf16 addObject:wrap_f16(wf, K, N)];
        [m_bp0 addObject:wrap_f16([dev newBufferWithLength:fp16_w_bytes options:MTLResourceStorageModePrivate], K, N)];
        [m_bp1 addObject:wrap_f16([dev newBufferWithLength:fp16_w_bytes options:MTLResourceStorageModePrivate], K, N)];
        [m_bp2 addObject:wrap_f16([dev newBufferWithLength:fp16_w_bytes options:MTLResourceStorageModePrivate], K, N)];
    }

    MPSMatrix *mX = wrap_f16(bufX, M, K);
    MPSMatrix *mY = wrap_f16(bufY, M, N);
    MPSMatrix *mY0 = wrap_f16(bufY0, M, N), *mY1 = wrap_f16(bufY1, M, N), *mY2 = wrap_f16(bufY2, M, N);
    MPSMatrixMultiplication *mm = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:M resultColumns:N interiorColumns:K alpha:1.0 beta:0.0];
    uint32_t uM = (uint32_t)M, uN = (uint32_t)N;

    // 0) Baseline FP16_MPS
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_wf16[0] resultMatrix:mY];
        [cb commit]; [cb waitUntilCompleted];
    }
    double t0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int it = 0; it < iters; it++) {
            for (int l = 0; l < layers; l++) {
                [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_wf16[l] resultMatrix:mY];
            }
        }
        [cb commit]; [cb waitUntilCompleted];
    }
    double fp16_ms = (now_ms() - t0) / (double)iters;

    // 1) Variant 1: Compressed MPBD U64 in DRAM -> fused unpack -> simdgroup (GEMV for M<=8, MMA 8x8 for M>=16)
    int use_mma = (M >= 16);
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
        [enc setComputePipelineState:(use_mma ? psoMma : psoGemv)];
        [enc setBuffer:bufX offset:0 atIndex:0]; [enc setBuffer:w_u64[0] offset:0 atIndex:1];
        [enc setBuffer:w_sc[0] offset:0 atIndex:2]; [enc setBuffer:w_off[0] offset:0 atIndex:3];
        [enc setBuffer:bufY offset:0 atIndex:4]; [enc setBytes:&uM length:4 atIndex:5];
        [enc setBytes:&uN length:4 atIndex:6]; [enc setBytes:&K64 length:4 atIndex:7];
        if (use_mma) [enc dispatchThreadgroups:MTLSizeMake(N/8, M/8, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
        else [enc dispatchThreadgroups:MTLSizeMake(N, 1, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
        [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
    }
    double t1 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
        [enc setComputePipelineState:(use_mma ? psoMma : psoGemv)];
        [enc setBuffer:bufX offset:0 atIndex:0]; [enc setBuffer:bufY offset:0 atIndex:4];
        [enc setBytes:&uM length:4 atIndex:5]; [enc setBytes:&uN length:4 atIndex:6]; [enc setBytes:&K64 length:4 atIndex:7];
        for (int it = 0; it < iters; it++) {
            for (int l = 0; l < layers; l++) {
                [enc setBuffer:w_u64[l] offset:0 atIndex:1];
                [enc setBuffer:w_sc[l] offset:0 atIndex:2];
                [enc setBuffer:w_off[l] offset:0 atIndex:3];
                if (use_mma) [enc dispatchThreadgroups:MTLSizeMake(N/8, M/8, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
                else [enc dispatchThreadgroups:MTLSizeMake(N, 1, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
            }
        }
        [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
    }
    double v1_ms = (now_ms() - t1) / (double)iters;

    // 2) Variant 2: Exact bit-plane GEMM factorization (3 plane GEMMs + linear epilogue)
    double t2 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int it = 0; it < iters; it++) {
            for (int l = 0; l < layers; l++) {
                [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_bp0[l] resultMatrix:mY0];
                [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_bp1[l] resultMatrix:mY1];
                [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_bp2[l] resultMatrix:mY2];
                id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                [enc setComputePipelineState:psoEpi];
                [enc setBuffer:bufY0 offset:0 atIndex:0]; [enc setBuffer:bufY1 offset:0 atIndex:1]; [enc setBuffer:bufY2 offset:0 atIndex:2];
                [enc setBuffer:bufRx offset:0 atIndex:3]; [enc setBuffer:bufA0 offset:0 atIndex:4]; [enc setBuffer:bufA1 offset:0 atIndex:5];
                [enc setBuffer:bufA2 offset:0 atIndex:6]; [enc setBuffer:bufBt offset:0 atIndex:7]; [enc setBuffer:bufY offset:0 atIndex:8];
                [enc setBytes:&uM length:4 atIndex:9]; [enc setBytes:&uN length:4 atIndex:10];
                [enc dispatchThreads:MTLSizeMake((size_t)M * N, 1, 1) threadsPerThreadgroup:MTLSizeMake(256, 1, 1)];
                [enc endEncoding];
            }
        }
        [cb commit]; [cb waitUntilCompleted];
    }
    double v2_ms = (now_ms() - t2) / (double)iters;

    // 3) Reference POPCNT_U64 (P_w=3 x P_a=2)
    double t3 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
        [enc setComputePipelineState:psoPop];
        [enc setBuffer:bufAu offset:0 atIndex:0]; [enc setBuffer:bufCi offset:0 atIndex:2];
        [enc setBytes:&uM length:4 atIndex:3]; [enc setBytes:&uN length:4 atIndex:4]; [enc setBytes:&K64 length:4 atIndex:5];
        for (int it = 0; it < iters; it++) {
            for (int l = 0; l < layers; l++) {
                [enc setBuffer:w_u64[l] offset:0 atIndex:1];
                [enc dispatchThreads:MTLSizeMake(N, M, 1) threadsPerThreadgroup:MTLSizeMake(16, (M >= 16 ? 16 : M), 1)];
            }
        }
        [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
    }
    double pop_ms = (now_ms() - t3) / (double)iters;

    double fp16_bw = (double)(layers * fp16_w_bytes) / (fp16_ms * 1e6); // GB/s effective
    double v1_bw   = (double)(layers * mpbd_w_bytes) / (v1_ms * 1e6);
    printf("FP16_MPS         = %7.3f ms  (eff_BW=%6.1f GB/s)  [1.00x baseline]\n", fp16_ms, fp16_bw);
    printf("V1_U64_%s = %7.3f ms  (eff_BW=%6.1f GB/s)  [%.2fx vs FP16_MPS]\n",
           (use_mma ? "MMA8x8" : "GEMV  "), v1_ms, v1_bw, fp16_ms / v1_ms);
    printf("V2_PLANE_GEMM_x3 = %7.3f ms  [%.2fx vs FP16_MPS]\n", v2_ms, fp16_ms / v2_ms);
    printf("REF_POPCNT_U64   = %7.3f ms  [%.2fx vs FP16_MPS]\n", pop_ms, fp16_ms / pop_ms);
}

int main(void) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        if (!dev) { fprintf(stderr, "No Metal device\n"); return 1; }
        id<MTLCommandQueue> q = [dev newCommandQueue];
        NSError *err = nil;
        id<MTLLibrary> lib = [dev newLibraryWithSource:kMSLSource options:nil error:&err];
        if (!lib) { fprintf(stderr, "MSL err: %s\n", [[err description] UTF8String]); return 1; }

        id<MTLComputePipelineState> psoGemv = make_pso(dev, lib, @"mpbd_u64_gemv_f16");
        id<MTLComputePipelineState> psoMma  = make_pso(dev, lib, @"mpbd_u64_simdgroup_mma_f16");
        id<MTLComputePipelineState> psoEpi  = make_pso(dev, lib, @"plane_factor_epilogue_f16");
        id<MTLComputePipelineState> psoPop  = make_pso(dev, lib, @"mpbd_popcnt_ref_u64");

        printf("METAL_DEVICE name=\"%s\" unified_mem=%d\n", [[dev name] UTF8String], [dev hasUnifiedMemory]);
        // Cold-DRAM stacked layers (>100 MB MPBD, >400 MB FP16!)
        bench_case(dev, q, psoGemv, psoMma, psoEpi, psoPop, "DECODE_M1_100MB",    6,   1, 4096, 8192, 5);
        bench_case(dev, q, psoGemv, psoMma, psoEpi, psoPop, "SMALL_B8_100MB",     6,   8, 4096, 8192, 3);
        bench_case(dev, q, psoGemv, psoMma, psoEpi, psoPop, "MED_B64_100MB",      6,  64, 4096, 8192, 2);
        bench_case(dev, q, psoGemv, psoMma, psoEpi, psoPop, "LARGE_B256_50MB",    3, 256, 4096, 4096, 2);
    }
    return 0;
}
