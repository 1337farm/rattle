// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Apple M6 cold-DRAM benchmark pushing MPBD v5.0 POPCNT_U64 to the
// hardware roofline (96 MB MPBD P=3 vs 384 MB FP16, blowing far past 8 MB L2 cache):
//   - FP16_MPS          : Apple tuned MPSMatrixMultiplication (384 MB FP16)
//   - POP_V0_NAIVE      : Previous 1-thread-per-(m,n) scalar ulong reference
//   - POP_V1_VEC128     : Coalesced uint4 (128-bit) + 1 simdgroup/row + fused 3x2 planes
//                         + simd_sum (decode / small-batch DRAM-saturator)
//   - POP_V2_TILED_32x32: Threadgroup shared-memory tiled A & B + fused 3x2 planes
//   - POP_V3_REGBLOCK   : Threadgroup tiled + 4x4 register blocking per thread + fused
//                         3x2 plane accumulation (16x arithmetic reuse per load!)
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -Wall -Wextra -Werror \
//     -framework Metal -framework MetalPerformanceShaders -framework Foundation \
//     mpbd_popcnt_turbo.m -o mpbd_popcnt_turbo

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
"using namespace metal;\n"
"\n"
"inline int pop4(uint4 x) {\n"
"    return int(popcount(x.x) + popcount(x.y) + popcount(x.z) + popcount(x.w));\n"
"}\n"
"\n"
"// V0: Previous naive 1-thread-per-(m,n) scalar ulong reference\n"
"kernel void pop_v0_naive(\n"
"    device const ulong* A [[buffer(0)]],\n"
"    device const ulong* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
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
"}\n"
"\n"
"// V1: Coalesced uint4 (128-bit) + 1 simdgroup/row + fused 3x2 planes + simd_sum\n"
"// Weight B is loaded ONCE per k4 step and reused across up to 8 M rows simultaneously!\n"
"kernel void pop_v1_vec128_simd(\n"
"    device const uint4* A [[buffer(0)]], // [M, 2, K4]\n"
"    device const uint4* B [[buffer(1)]], // [N, 3, K4]\n"
"    device int* C [[buffer(2)]],         // [M, N]\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],     // K / 128\n"
"    uint n [[threadgroup_position_in_grid]],\n"
"    uint lane [[thread_index_in_simdgroup]]) {\n"
"    if (n >= N) return;\n"
"    uint n_base = n * 3 * K4;\n"
"    // Process M in chunks of 8 so B is read ONCE from DRAM for 8 rows of M!\n"
"    for (uint m0 = 0; m0 < M; m0 += 8) {\n"
"        int acc[8] = {0,0,0,0,0,0,0,0};\n"
"        uint m_cnt = min(8u, M - m0);\n"
"        for (uint k = lane; k < K4; k += 32) {\n"
"            uint4 b0 = B[n_base + 0 * K4 + k];\n"
"            uint4 b1 = B[n_base + 1 * K4 + k];\n"
"            uint4 b2 = B[n_base + 2 * K4 + k];\n"
"            for (uint mi = 0; mi < m_cnt; mi++) {\n"
"                uint a_base = (m0 + mi) * 2 * K4;\n"
"                uint4 a0 = A[a_base + 0 * K4 + k];\n"
"                uint4 a1 = A[a_base + 1 * K4 + k];\n"
"                acc[mi] += pop4(a0 & b0)\n"
"                         + ((pop4(a0 & b1) + pop4(a1 & b0)) << 1)\n"
"                         + ((pop4(a0 & b2) + pop4(a1 & b1)) << 2)\n"
"                         + (pop4(a1 & b2) << 3);\n"
"            }\n"
"        }\n"
"        for (uint mi = 0; mi < m_cnt; mi++) {\n"
"            int s = simd_sum(acc[mi]);\n"
"            if (lane == 0) C[(m0 + mi) * N + n] = s;\n"
"        }\n"
"    }\n"
"}\n"
"\n"
"// V2: Threadgroup shared-memory tiled (16x16 threads, tile 16x16 outputs, BK=8 uint4 = 1024 bits/tile)\n"
"// Fused 3x2 planes loaded once per K tile.\n"
"kernel void pop_v2_tiled_16x16(\n"
"    device const uint4* A [[buffer(0)]], // [M, 2, K4]\n"
"    device const uint4* B [[buffer(1)]], // [N, 3, K4]\n"
"    device int* C [[buffer(2)]],         // [M, N]\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 16, TN = 16, TK = 8;\n"
"    threadgroup uint4 shA0[TM][TK];\n"
"    threadgroup uint4 shA1[TM][TK];\n"
"    threadgroup uint4 shB0[TN][TK];\n"
"    threadgroup uint4 shB1[TN][TK];\n"
"    threadgroup uint4 shB2[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x;\n"
"    uint lin = lm * TN + ln; // 0..255\n"
"    int acc = 0;\n"
"    for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"        if (lin < TM * TK) {\n"
"            uint r = lin / TK, c = lin % TK;\n"
"            uint mg = m0 + r;\n"
"            if (mg < M && (k0 + c) < K4) {\n"
"                shA0[r][c] = A[(mg * 2 + 0) * K4 + (k0 + c)];\n"
"                shA1[r][c] = A[(mg * 2 + 1) * K4 + (k0 + c)];\n"
"            } else {\n"
"                shA0[r][c] = uint4(0); shA1[r][c] = uint4(0);\n"
"            }\n"
"        } else {\n"
"            uint li = lin - TM * TK;\n"
"            uint r = li / TK, c = li % TK;\n"
"            uint ng = n0 + r;\n"
"            if (ng < N && (k0 + c) < K4) {\n"
"                shB0[r][c] = B[(ng * 3 + 0) * K4 + (k0 + c)];\n"
"                shB1[r][c] = B[(ng * 3 + 1) * K4 + (k0 + c)];\n"
"                shB2[r][c] = B[(ng * 3 + 2) * K4 + (k0 + c)];\n"
"            } else {\n"
"                shB0[r][c] = uint4(0); shB1[r][c] = uint4(0); shB2[r][c] = uint4(0);\n"
"            }\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        for (uint k = 0; k < TK; k++) {\n"
"            uint4 a0 = shA0[lm][k], a1 = shA1[lm][k];\n"
"            uint4 b0 = shB0[ln][k], b1 = shB1[ln][k], b2 = shB2[ln][k];\n"
"            acc += pop4(a0 & b0)\n"
"                 + ((pop4(a0 & b1) + pop4(a1 & b0)) << 1)\n"
"                 + ((pop4(a0 & b2) + pop4(a1 & b1)) << 2)\n"
"                 + (pop4(a1 & b2) << 3);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    }\n"
"    if ((m0 + lm) < M && (n0 + ln) < N) C[(m0 + lm) * N + (n0 + ln)] = acc;\n"
"}\n"
"\n"
"// V3: Threadgroup shared-memory tiled + 4x4 register blocking per thread!\n"
"// Block = 16x16 threads -> computes 64x64 output tile per threadgroup.\n"
"// Each A/B uint4 loaded from threadgroup RAM is reused 4x in registers (16x total ops/load).\n"
"kernel void pop_v3_regblock_4x4(\n"
"    device const uint4* A [[buffer(0)]], // [M, 2, K4]\n"
"    device const uint4* B [[buffer(1)]], // [N, 3, K4]\n"
"    device int* C [[buffer(2)]],         // [M, N]\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint BM = 64, BN = 64, BK = 4;\n"
"    threadgroup uint4 shA0[BM][BK];\n"
"    threadgroup uint4 shA1[BM][BK];\n"
"    threadgroup uint4 shB0[BN][BK];\n"
"    threadgroup uint4 shB1[BN][BK];\n"
"    threadgroup uint4 shB2[BN][BK];\n"
"    uint m0 = tg.y * BM, n0 = tg.x * BN;\n"
"    uint lm = tid.y, ln = tid.x;\n"
"    uint lin = lm * 16 + ln; // 0..255 (256 threads load 64*4=256 uint4s each of A and B)\n"
"    uint lr = lin / BK, lc = lin % BK;\n"
"    int acc[4][4] = {{0}};\n"
"    for (uint k0 = 0; k0 < K4; k0 += BK) {\n"
"        uint mg = m0 + lr, ng = n0 + lr, kg = k0 + lc;\n"
"        if (mg < M && kg < K4) {\n"
"            shA0[lr][lc] = A[(mg * 2 + 0) * K4 + kg];\n"
"            shA1[lr][lc] = A[(mg * 2 + 1) * K4 + kg];\n"
"        } else { shA0[lr][lc] = uint4(0); shA1[lr][lc] = uint4(0); }\n"
"        if (ng < N && kg < K4) {\n"
"            shB0[lr][lc] = B[(ng * 3 + 0) * K4 + kg];\n"
"            shB1[lr][lc] = B[(ng * 3 + 1) * K4 + kg];\n"
"            shB2[lr][lc] = B[(ng * 3 + 2) * K4 + kg];\n"
"        } else { shB0[lr][lc] = uint4(0); shB1[lr][lc] = uint4(0); shB2[lr][lc] = uint4(0); }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        for (uint k = 0; k < BK; k++) {\n"
"            uint4 a0[4], a1[4], b0[4], b1[4], b2[4];\n"
"            for (uint i = 0; i < 4; i++) {\n"
"                a0[i] = shA0[lm * 4 + i][k]; a1[i] = shA1[lm * 4 + i][k];\n"
"                b0[i] = shB0[ln * 4 + i][k]; b1[i] = shB1[ln * 4 + i][k]; b2[i] = shB2[ln * 4 + i][k];\n"
"            }\n"
"            for (uint i = 0; i < 4; i++) {\n"
"                for (uint j = 0; j < 4; j++) {\n"
"                    acc[i][j] += pop4(a0[i] & b0[j])\n"
"                               + ((pop4(a0[i] & b1[j]) + pop4(a1[i] & b0[j])) << 1)\n"
"                               + ((pop4(a0[i] & b2[j]) + pop4(a1[i] & b1[j])) << 2)\n"
"                               + (pop4(a1[i] & b2[j]) << 3);\n"
"                }\n"
"            }\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    }\n"
"    for (uint i = 0; i < 4; i++) {\n"
"        uint mg = m0 + lm * 4 + i;\n"
"        if (mg >= M) continue;\n"
"        for (uint j = 0; j < 4; j++) {\n"
"            uint ng = n0 + ln * 4 + j;\n"
"            if (ng < N) C[mg * N + ng] = acc[i][j];\n"
"        }\n"
"    }\n"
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
                       id<MTLComputePipelineState> psoV0,
                       id<MTLComputePipelineState> psoV1,
                       id<MTLComputePipelineState> psoV2,
                       id<MTLComputePipelineState> psoV3,
                       const char *label, int layers, int M, int K, int N, int iters) {
    uint32_t K64 = (uint32_t)(K / 64);
    uint32_t K4  = (uint32_t)(K / 128);
    uint32_t uM = (uint32_t)M, uN = (uint32_t)N;
    size_t fp16_b = (size_t)K * (size_t)N * 2;
    size_t u64_b  = (size_t)N * (size_t)K64 * 3 * 8;

    id<MTLBuffer> bufX = [dev newBufferWithLength:(size_t)M * K * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufY = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufA = [dev newBufferWithLength:(size_t)M * K64 * 2 * 8 options:MTLResourceStorageModePrivate];
    id<MTLBuffer> bufC = [dev newBufferWithLength:(size_t)M * N * 4 options:MTLResourceStorageModePrivate];

    NSMutableArray<id<MTLBuffer>> *w_f16 = [NSMutableArray array];
    NSMutableArray<id<MTLBuffer>> *w_u64 = [NSMutableArray array];
    NSMutableArray<MPSMatrix *> *m_wf16  = [NSMutableArray array];
    for (int l = 0; l < layers; l++) {
        id<MTLBuffer> wf = [dev newBufferWithLength:fp16_b options:MTLResourceStorageModePrivate];
        id<MTLBuffer> wu = [dev newBufferWithLength:u64_b options:MTLResourceStorageModePrivate];
        [w_f16 addObject:wf]; [w_u64 addObject:wu]; [m_wf16 addObject:wrap_f16(wf, K, N)];
    }
    MPSMatrix *mX = wrap_f16(bufX, M, K), *mY = wrap_f16(bufY, M, N);
    MPSMatrixMultiplication *mm = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:M resultColumns:N interiorColumns:K alpha:1.0 beta:0.0];

    // Warmup & measure FP16_MPS
    @autoreleasepool { id<MTLCommandBuffer> cb = [q commandBuffer]; [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_wf16[0] resultMatrix:mY]; [cb commit]; [cb waitUntilCompleted]; }
    double t0 = now_ms();
    @autoreleasepool { id<MTLCommandBuffer> cb = [q commandBuffer]; for (int it = 0; it < iters; it++) for (int l = 0; l < layers; l++) [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_wf16[l] resultMatrix:mY]; [cb commit]; [cb waitUntilCompleted]; }
    double ms_fp16 = (now_ms() - t0) / (double)iters;

    // V0 naive
    double tv0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer]; id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
        [enc setComputePipelineState:psoV0]; [enc setBuffer:bufA offset:0 atIndex:0]; [enc setBuffer:bufC offset:0 atIndex:2];
        [enc setBytes:&uM length:4 atIndex:3]; [enc setBytes:&uN length:4 atIndex:4]; [enc setBytes:&K64 length:4 atIndex:5];
        for (int it = 0; it < iters; it++) for (int l = 0; l < layers; l++) {
            [enc setBuffer:w_u64[l] offset:0 atIndex:1];
            [enc dispatchThreads:MTLSizeMake(N, M, 1) threadsPerThreadgroup:MTLSizeMake(16, (M >= 16 ? 16 : M), 1)];
        }
        [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
    }
    double ms_v0 = (now_ms() - tv0) / (double)iters;

    // V1 vec128 simdgroup/row
    double tv1 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer]; id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
        [enc setComputePipelineState:psoV1]; [enc setBuffer:bufA offset:0 atIndex:0]; [enc setBuffer:bufC offset:0 atIndex:2];
        [enc setBytes:&uM length:4 atIndex:3]; [enc setBytes:&uN length:4 atIndex:4]; [enc setBytes:&K4 length:4 atIndex:5];
        for (int it = 0; it < iters; it++) for (int l = 0; l < layers; l++) {
            [enc setBuffer:w_u64[l] offset:0 atIndex:1];
            [enc dispatchThreadgroups:MTLSizeMake(N, 1, 1) threadsPerThreadgroup:MTLSizeMake(32, 1, 1)];
        }
        [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
    }
    double ms_v1 = (now_ms() - tv1) / (double)iters;

    // V2 tiled 16x16
    double ms_v2 = 0.0;
    if (M >= 16) {
        double tv2 = now_ms();
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer]; id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
            [enc setComputePipelineState:psoV2]; [enc setBuffer:bufA offset:0 atIndex:0]; [enc setBuffer:bufC offset:0 atIndex:2];
            [enc setBytes:&uM length:4 atIndex:3]; [enc setBytes:&uN length:4 atIndex:4]; [enc setBytes:&K4 length:4 atIndex:5];
            for (int it = 0; it < iters; it++) for (int l = 0; l < layers; l++) {
                [enc setBuffer:w_u64[l] offset:0 atIndex:1];
                [enc dispatchThreadgroups:MTLSizeMake((N + 15) / 16, (M + 15) / 16, 1) threadsPerThreadgroup:MTLSizeMake(16, 16, 1)];
            }
            [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
        }
        ms_v2 = (now_ms() - tv2) / (double)iters;
    }

    // V3 regblock 4x4 (64x64 tile)
    double ms_v3 = 0.0;
    if (M >= 64) {
        double tv3 = now_ms();
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer]; id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
            [enc setComputePipelineState:psoV3]; [enc setBuffer:bufA offset:0 atIndex:0]; [enc setBuffer:bufC offset:0 atIndex:2];
            [enc setBytes:&uM length:4 atIndex:3]; [enc setBytes:&uN length:4 atIndex:4]; [enc setBytes:&K4 length:4 atIndex:5];
            for (int it = 0; it < iters; it++) for (int l = 0; l < layers; l++) {
                [enc setBuffer:w_u64[l] offset:0 atIndex:1];
                [enc dispatchThreadgroups:MTLSizeMake((N + 63) / 64, (M + 63) / 64, 1) threadsPerThreadgroup:MTLSizeMake(16, 16, 1)];
            }
            [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
        }
        ms_v3 = (now_ms() - tv3) / (double)iters;
    }

    double u64_tot_mb = (double)(layers * u64_b) / (1024.0 * 1024.0);
    double fp16_tot_mb = (double)(layers * fp16_b) / (1024.0 * 1024.0);
    printf("\n--- %s : %dx [%d,%d,%d] (U64=%.0fMB vs FP16=%.0fMB) ---\n", label, layers, M, K, N, u64_tot_mb, fp16_tot_mb);
    printf("FP16_MPS      = %7.3f ms  (eff_BW=%5.1f GB/s)  [1.00x]\n", ms_fp16, (double)(layers * fp16_b) / (ms_fp16 * 1e6));
    printf("POP_V0_NAIVE  = %7.3f ms  (eff_BW=%5.1f GB/s)  [%.2fx vs FP16]\n", ms_v0, (double)(layers * u64_b) / (ms_v0 * 1e6), ms_fp16 / ms_v0);
    printf("POP_V1_VEC128 = %7.3f ms  (eff_BW=%5.1f GB/s)  [%.2fx vs FP16]\n", ms_v1, (double)(layers * u64_b) / (ms_v1 * 1e6), ms_fp16 / ms_v1);
    if (ms_v2 > 0) printf("POP_V2_TILE16 = %7.3f ms  (eff_BW=%5.1f GB/s)  [%.2fx vs FP16]\n", ms_v2, (double)(layers * u64_b) / (ms_v2 * 1e6), ms_fp16 / ms_v2);
    if (ms_v3 > 0) printf("POP_V3_REG4x4 = %7.3f ms  (eff_BW=%5.1f GB/s)  [%.2fx vs FP16]\n", ms_v3, (double)(layers * u64_b) / (ms_v3 * 1e6), ms_fp16 / ms_v3);
}

int main(void) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        id<MTLCommandQueue> q = [dev newCommandQueue];
        NSError *err = nil;
        id<MTLLibrary> lib = [dev newLibraryWithSource:kMSLSource options:nil error:&err];
        if (!lib) { fprintf(stderr, "MSL err: %s\n", [[err description] UTF8String]); return 1; }
        id<MTLComputePipelineState> p0 = make_pso(dev, lib, @"pop_v0_naive");
        id<MTLComputePipelineState> p1 = make_pso(dev, lib, @"pop_v1_vec128_simd");
        id<MTLComputePipelineState> p2 = make_pso(dev, lib, @"pop_v2_tiled_16x16");
        id<MTLComputePipelineState> p3 = make_pso(dev, lib, @"pop_v3_regblock_4x4");
        printf("METAL_DEVICE name=\"%s\" unified_mem=%d\n", [[dev name] UTF8String], [dev hasUnifiedMemory]);
        bench_case(dev, q, p0, p1, p2, p3, "DECODE_M1",   6,   1, 4096, 8192, 5);
        bench_case(dev, q, p0, p1, p2, p3, "SMALL_B8",    6,   8, 4096, 8192, 4);
        bench_case(dev, q, p0, p1, p2, p3, "MED_B64",     6,  64, 4096, 8192, 3);
        bench_case(dev, q, p0, p1, p2, p3, "LARGE_B256",  3, 256, 4096, 4096, 3);
    }
    return 0;
}
