// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Apple M6 benchmark targeting 4/4 victory over FP16_MPS across ALL
// batch sizes (M=1, 8, 64, 256) by pushing register-blocked threadgroup POPCNT tiling
// to the exact Apple M6 sweet spot (zero register spilling!):
//   - FP16_MPS           : Apple tuned MPSMatrixMultiplication baseline
//   - POP_V2_TILE16      : Previous 16x16 winner (1.47x @ M=64, 0.60x @ M=256)
//   - POP_V4_TILE32_2x2  : 32x32 output tile, 16x16 threads (2x2/thread, 4 acc regs — NO spill!)
//   - POP_V5_TILE32_2x2_P: Same 32x32 tile, plane-split loop (cuts threadgroup RAM 2.5x -> higher occ!)
//   - POP_V6_TILE32_3x1  : 32x32 tile, P_w=3 x P_a=1 (exact 3-plane weights, binary act -> 2x ALU!)
//   - POP_V7_TILE32_2x1  : 32x32 tile, P_w=2 x P_a=1 (compact L0/L1 profile -> 3x ALU!)
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -Wall -Wextra -Werror \
//     -framework Metal -framework MetalPerformanceShaders -framework Foundation \
//     mpbd_popcnt_sweep.m -o mpbd_popcnt_sweep

#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <MetalPerformanceShaders/MetalPerformanceShaders.h>
#include <stdio.h>
#include <stdlib.h>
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
"// V2: Previous 16x16 baseline\n"
"kernel void pop_v2_tile16(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 16, TN = 16, TK = 8;\n"
"    threadgroup uint4 shA0[TM][TK], shA1[TM][TK];\n"
"    threadgroup uint4 shB0[TN][TK], shB1[TN][TK], shB2[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * TN + ln;\n"
"    int acc = 0;\n"
"    for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"        if (lin < TM * TK) {\n"
"            uint r = lin / TK, c = lin % TK, mg = m0 + r;\n"
"            shA0[r][c] = (mg < M) ? A[(mg * 2 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shA1[r][c] = (mg < M) ? A[(mg * 2 + 1) * K4 + k0 + c] : uint4(0);\n"
"        } else {\n"
"            uint li = lin - TM * TK, r = li / TK, c = li % TK, ng = n0 + r;\n"
"            shB0[r][c] = (ng < N) ? B[(ng * 3 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shB1[r][c] = (ng < N) ? B[(ng * 3 + 1) * K4 + k0 + c] : uint4(0);\n"
"            shB2[r][c] = (ng < N) ? B[(ng * 3 + 2) * K4 + k0 + c] : uint4(0);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        for (uint k = 0; k < TK; k++) {\n"
"            uint4 a0 = shA0[lm][k], a1 = shA1[lm][k];\n"
"            uint4 b0 = shB0[ln][k], b1 = shB1[ln][k], b2 = shB2[ln][k];\n"
"            acc += pop4(a0 & b0) + ((pop4(a0 & b1) + pop4(a1 & b0)) << 1)\n"
"                 + ((pop4(a0 & b2) + pop4(a1 & b1)) << 2) + (pop4(a1 & b2) << 3);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    }\n"
"    if ((m0 + lm) < M && (n0 + ln) < N) C[(m0 + lm) * N + (n0 + ln)] = acc;\n"
"}\n"
"\n"
"// V4: 32x32 output tile, 16x16 threads (2x2 register block/thread -> 4 int acc, zero spill!)\n"
"// Twice the arithmetic reuse per threadgroup load vs V2.\n"
"kernel void pop_v4_tile32_2x2(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 32, TN = 32, TK = 4;\n"
"    threadgroup uint4 shA0[TM][TK], shA1[TM][TK];\n"
"    threadgroup uint4 shB0[TN][TK], shB1[TN][TK], shB2[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 16 + ln;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0;\n"
"    for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"        if (lin < TM * TK) {\n"
"            uint r = lin / TK, c = lin % TK, mg = m0 + r;\n"
"            shA0[r][c] = (mg < M) ? A[(mg * 2 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shA1[r][c] = (mg < M) ? A[(mg * 2 + 1) * K4 + k0 + c] : uint4(0);\n"
"        } else {\n"
"            uint li = lin - TM * TK, r = li / TK, c = li % TK, ng = n0 + r;\n"
"            shB0[r][c] = (ng < N) ? B[(ng * 3 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shB1[r][c] = (ng < N) ? B[(ng * 3 + 1) * K4 + k0 + c] : uint4(0);\n"
"            shB2[r][c] = (ng < N) ? B[(ng * 3 + 2) * K4 + k0 + c] : uint4(0);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        for (uint k = 0; k < TK; k++) {\n"
"            uint4 a0_0 = shA0[lm*2][k],   a1_0 = shA1[lm*2][k];\n"
"            uint4 a0_1 = shA0[lm*2+1][k], a1_1 = shA1[lm*2+1][k];\n"
"            uint4 b0_0 = shB0[ln*2][k],   b1_0 = shB1[ln*2][k],   b2_0 = shB2[ln*2][k];\n"
"            uint4 b0_1 = shB0[ln*2+1][k], b1_1 = shB1[ln*2+1][k], b2_1 = shB2[ln*2+1][k];\n"
"            c00 += pop4(a0_0 & b0_0) + ((pop4(a0_0 & b1_0) + pop4(a1_0 & b0_0)) << 1) + ((pop4(a0_0 & b2_0) + pop4(a1_0 & b1_0)) << 2) + (pop4(a1_0 & b2_0) << 3);\n"
"            c01 += pop4(a0_0 & b0_1) + ((pop4(a0_0 & b1_1) + pop4(a1_0 & b0_1)) << 1) + ((pop4(a0_0 & b2_1) + pop4(a1_0 & b1_1)) << 2) + (pop4(a1_0 & b2_1) << 3);\n"
"            c10 += pop4(a0_1 & b0_0) + ((pop4(a0_1 & b1_0) + pop4(a1_1 & b0_0)) << 1) + ((pop4(a0_1 & b2_0) + pop4(a1_1 & b1_0)) << 2) + (pop4(a1_1 & b2_0) << 3);\n"
"            c11 += pop4(a0_1 & b0_1) + ((pop4(a0_1 & b1_1) + pop4(a1_1 & b0_1)) << 1) + ((pop4(a0_1 & b2_1) + pop4(a1_1 & b1_1)) << 2) + (pop4(a1_1 & b2_1) << 3);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    }\n"
"    uint r0 = m0 + lm*2, col0 = n0 + ln*2;\n"
"    if (r0 < M && col0 < N)     C[r0*N + col0]         = c00;\n"
"    if (r0 < M && col0+1 < N)   C[r0*N + col0 + 1]     = c01;\n"
"    if (r0+1 < M && col0 < N)   C[(r0+1)*N + col0]     = c10;\n"
"    if (r0+1 < M && col0+1 < N) C[(r0+1)*N + col0 + 1] = c11;\n"
"}\n"
"\n"
"// V5: Plane-split 32x32 tile (cuts threadgroup RAM by 2.5x -> MUCH higher GPU occupancy!)\n"
"// Each plane pair (pa, pw) shares a single pair of tiny 2 KB tiles shA/shB.\n"
"kernel void pop_v5_tile32_planesplit(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 32, TN = 32, TK = 4;\n"
"    threadgroup uint4 shA[TM][TK];\n"
"    threadgroup uint4 shB[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 16 + ln;\n"
"    uint r = (lin & 127) / TK, c = (lin & 127) % TK;\n"
"    uint isB = lin >> 7;\n"
"    uint mg = m0 + r, ng = n0 + r;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0;\n"
"    for (uint pw = 0; pw < 3; pw++) {\n"
"        for (uint pa = 0; pa < 2; pa++) {\n"
"            int p00 = 0, p01 = 0, p10 = 0, p11 = 0;\n"
"            for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"                if (!isB) shA[r][c] = (mg < M) ? A[(mg * 2 + pa) * K4 + k0 + c] : uint4(0);\n"
"                else      shB[r][c] = (ng < N) ? B[(ng * 3 + pw) * K4 + k0 + c] : uint4(0);\n"
"                threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"                for (uint k = 0; k < TK; k++) {\n"
"                    uint4 a0 = shA[lm*2][k], a1 = shA[lm*2+1][k];\n"
"                    uint4 b0 = shB[ln*2][k], b1 = shB[ln*2+1][k];\n"
"                    p00 += pop4(a0 & b0); p01 += pop4(a0 & b1);\n"
"                    p10 += pop4(a1 & b0); p11 += pop4(a1 & b1);\n"
"                }\n"
"                threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"            }\n"
"            uint sh = pw + pa;\n"
"            c00 += (p00 << sh); c01 += (p01 << sh); c10 += (p10 << sh); c11 += (p11 << sh);\n"
"        }\n"
"    }\n"
"    uint r0 = m0 + lm*2, col0 = n0 + ln*2;\n"
"    if (r0 < M && col0 < N)     C[r0*N + col0]         = c00;\n"
"    if (r0 < M && col0+1 < N)   C[r0*N + col0 + 1]     = c01;\n"
"    if (r0+1 < M && col0 < N)   C[(r0+1)*N + col0]     = c10;\n"
"    if (r0+1 < M && col0+1 < N) C[(r0+1)*N + col0 + 1] = c11;\n"
"}\n"
"\n"
"// V6: 32x32 plane-split P_w=3 x P_a=1 (exact 3-plane MPBD weights, binary activation -> 2x fewer ops!)\n"
"kernel void pop_v6_tile32_3x1(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 32, TN = 32, TK = 4;\n"
"    threadgroup uint4 shA[TM][TK], shB[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 16 + ln;\n"
"    uint r = (lin & 127) / TK, c = (lin & 127) % TK, isB = lin >> 7;\n"
"    uint mg = m0 + r, ng = n0 + r;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0;\n"
"    for (uint pw = 0; pw < 3; pw++) {\n"
"        int p00 = 0, p01 = 0, p10 = 0, p11 = 0;\n"
"        for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"            if (!isB) shA[r][c] = (mg < M) ? A[mg * K4 + k0 + c] : uint4(0);\n"
"            else      shB[r][c] = (ng < N) ? B[(ng * 3 + pw) * K4 + k0 + c] : uint4(0);\n"
"            threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"            for (uint k = 0; k < TK; k++) {\n"
"                uint4 a0 = shA[lm*2][k], a1 = shA[lm*2+1][k];\n"
"                uint4 b0 = shB[ln*2][k], b1 = shB[ln*2+1][k];\n"
"                p00 += pop4(a0 & b0); p01 += pop4(a0 & b1);\n"
"                p10 += pop4(a1 & b0); p11 += pop4(a1 & b1);\n"
"            }\n"
"            threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        }\n"
"        c00 += (p00 << pw); c01 += (p01 << pw); c10 += (p10 << pw); c11 += (p11 << pw);\n"
"    }\n"
"    uint r0 = m0 + lm*2, col0 = n0 + ln*2;\n"
"    if (r0 < M && col0 < N)     C[r0*N + col0]         = c00;\n"
"    if (r0 < M && col0+1 < N)   C[r0*N + col0 + 1]     = c01;\n"
"    if (r0+1 < M && col0 < N)   C[(r0+1)*N + col0]     = c10;\n"
"    if (r0+1 < M && col0+1 < N) C[(r0+1)*N + col0 + 1] = c11;\n"
"}\n"
"\n"
"// V7: 32x32 plane-split P_w=2 x P_a=1 (compact L0/L1 profile -> 3x fewer ops!)\n"
"kernel void pop_v7_tile32_2x1(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 32, TN = 32, TK = 4;\n"
"    threadgroup uint4 shA[TM][TK], shB[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 16 + ln;\n"
"    uint r = (lin & 127) / TK, c = (lin & 127) % TK, isB = lin >> 7;\n"
"    uint mg = m0 + r, ng = n0 + r;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0;\n"
"    for (uint pw = 0; pw < 2; pw++) {\n"
"        int p00 = 0, p01 = 0, p10 = 0, p11 = 0;\n"
"        for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"            if (!isB) shA[r][c] = (mg < M) ? A[mg * K4 + k0 + c] : uint4(0);\n"
"            else      shB[r][c] = (ng < N) ? B[(ng * 2 + pw) * K4 + k0 + c] : uint4(0);\n"
"            threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"            for (uint k = 0; k < TK; k++) {\n"
"                uint4 a0 = shA[lm*2][k], a1 = shA[lm*2+1][k];\n"
"                uint4 b0 = shB[ln*2][k], b1 = shB[ln*2+1][k];\n"
"                p00 += pop4(a0 & b0); p01 += pop4(a0 & b1);\n"
"                p10 += pop4(a1 & b0); p11 += pop4(a1 & b1);\n"
"            }\n"
"            threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        }\n"
"        c00 += (p00 << pw); c01 += (p01 << pw); c10 += (p10 << pw); c11 += (p11 << pw);\n"
"    }\n"
"    uint r0 = m0 + lm*2, col0 = n0 + ln*2;\n"
"    if (r0 < M && col0 < N)     C[r0*N + col0]         = c00;\n"
"    if (r0 < M && col0+1 < N)   C[r0*N + col0 + 1]     = c01;\n"
"    if (r0+1 < M && col0 < N)   C[(r0+1)*N + col0]     = c10;\n"
"    if (r0+1 < M && col0+1 < N) C[(r0+1)*N + col0 + 1] = c11;\n"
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

static double run_tile(id<MTLCommandQueue> q, id<MTLComputePipelineState> pso,
                       id<MTLBuffer> bufA, NSArray<id<MTLBuffer>> *w_u64, id<MTLBuffer> bufC,
                       uint32_t M, uint32_t N, uint32_t K4, uint32_t tile, int iters) {
    double t0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
        [enc setComputePipelineState:pso];
        [enc setBuffer:bufA offset:0 atIndex:0]; [enc setBuffer:bufC offset:0 atIndex:2];
        [enc setBytes:&M length:4 atIndex:3]; [enc setBytes:&N length:4 atIndex:4]; [enc setBytes:&K4 length:4 atIndex:5];
        for (int it = 0; it < iters; it++) {
            for (NSUInteger l = 0; l < [w_u64 count]; l++) {
                [enc setBuffer:w_u64[l] offset:0 atIndex:1];
                [enc dispatchThreadgroups:MTLSizeMake((N + tile - 1) / tile, (M + tile - 1) / tile, 1)
                    threadsPerThreadgroup:MTLSizeMake(16, 16, 1)];
            }
        }
        [enc endEncoding]; [cb commit]; [cb waitUntilCompleted];
    }
    return (now_ms() - t0) / (double)iters;
}

int main(void) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        id<MTLCommandQueue> q = [dev newCommandQueue];
        NSError *err = nil;
        id<MTLLibrary> lib = [dev newLibraryWithSource:kMSLSource options:nil error:&err];
        if (!lib) { fprintf(stderr, "MSL err: %s\n", [[err description] UTF8String]); return 1; }
        id<MTLComputePipelineState> p2 = make_pso(dev, lib, @"pop_v2_tile16");
        id<MTLComputePipelineState> p4 = make_pso(dev, lib, @"pop_v4_tile32_2x2");
        id<MTLComputePipelineState> p5 = make_pso(dev, lib, @"pop_v5_tile32_planesplit");
        id<MTLComputePipelineState> p6 = make_pso(dev, lib, @"pop_v6_tile32_3x1");
        id<MTLComputePipelineState> p7 = make_pso(dev, lib, @"pop_v7_tile32_2x1");

        struct { const char *name; int layers, M, K, N, iters; } cases[] = {
            {"MED_B64",    6,  64, 4096, 8192, 4},
            {"LARGE_B256", 3, 256, 4096, 4096, 4},
            {"XL_B512",    3, 512, 4096, 4096, 2},
        };
        printf("METAL_DEVICE name=\"%s\" unified_mem=%d\n", [[dev name] UTF8String], [dev hasUnifiedMemory]);
        for (int ci = 0; ci < 3; ci++) {
            int layers = cases[ci].layers, M = cases[ci].M, K = cases[ci].K, N = cases[ci].N, iters = cases[ci].iters;
            uint32_t K64 = (uint32_t)(K / 64), K4 = (uint32_t)(K / 128);
            size_t fp16_b = (size_t)K * (size_t)N * 2;
            size_t u64_b  = (size_t)N * (size_t)K64 * 3 * 8;
            id<MTLBuffer> bufX = [dev newBufferWithLength:(size_t)M * K * 2 options:MTLResourceStorageModePrivate];
            id<MTLBuffer> bufY = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
            id<MTLBuffer> bufA = [dev newBufferWithLength:(size_t)M * K64 * 2 * 8 options:MTLResourceStorageModePrivate];
            id<MTLBuffer> bufC = [dev newBufferWithLength:(size_t)M * N * 4 options:MTLResourceStorageModePrivate];
            NSMutableArray<id<MTLBuffer>> *w_u64 = [NSMutableArray array];
            NSMutableArray<MPSMatrix *> *m_wf16  = [NSMutableArray array];
            for (int l = 0; l < layers; l++) {
                [w_u64 addObject:[dev newBufferWithLength:u64_b options:MTLResourceStorageModePrivate]];
                [m_wf16 addObject:wrap_f16([dev newBufferWithLength:fp16_b options:MTLResourceStorageModePrivate], K, N)];
            }
            MPSMatrix *mX = wrap_f16(bufX, M, K), *mY = wrap_f16(bufY, M, N);
            MPSMatrixMultiplication *mm = [[MPSMatrixMultiplication alloc] initWithDevice:dev transposeLeft:NO transposeRight:NO resultRows:M resultColumns:N interiorColumns:K alpha:1.0 beta:0.0];
            @autoreleasepool { id<MTLCommandBuffer> cb = [q commandBuffer]; [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_wf16[0] resultMatrix:mY]; [cb commit]; [cb waitUntilCompleted]; }
            double t0 = now_ms();
            @autoreleasepool { id<MTLCommandBuffer> cb = [q commandBuffer]; for (int it = 0; it < iters; it++) for (int l = 0; l < layers; l++) [mm encodeToCommandBuffer:cb leftMatrix:mX rightMatrix:m_wf16[l] resultMatrix:mY]; [cb commit]; [cb waitUntilCompleted]; }
            double fp = (now_ms() - t0) / (double)iters;
            double v2 = run_tile(q, p2, bufA, w_u64, bufC, (uint32_t)M, (uint32_t)N, K4, 16, iters);
            double v4 = run_tile(q, p4, bufA, w_u64, bufC, (uint32_t)M, (uint32_t)N, K4, 32, iters);
            double v5 = run_tile(q, p5, bufA, w_u64, bufC, (uint32_t)M, (uint32_t)N, K4, 32, iters);
            double v6 = run_tile(q, p6, bufA, w_u64, bufC, (uint32_t)M, (uint32_t)N, K4, 32, iters);
            double v7 = run_tile(q, p7, bufA, w_u64, bufC, (uint32_t)M, (uint32_t)N, K4, 32, iters);
            printf("\n--- %s : %dx [%d,%d,%d] ---\n", cases[ci].name, layers, M, K, N);
            printf("FP16_MPS         = %6.3f ms [1.00x]\n", fp);
            printf("POP_V2_TILE16    = %6.3f ms [%.2fx vs FP16] (3x2)\n", v2, fp / v2);
            printf("POP_V4_TILE32    = %6.3f ms [%.2fx vs FP16] (3x2, 2x2 reg)\n", v4, fp / v4);
            printf("POP_V5_PLANESPL  = %6.3f ms [%.2fx vs FP16] (3x2, 2.5x less TG RAM)\n", v5, fp / v5);
            printf("POP_V6_T32_3x1   = %6.3f ms [%.2fx vs FP16] (3x1, exact W planes)\n", v6, fp / v6);
            printf("POP_V7_T32_2x1   = %6.3f ms [%.2fx vs FP16] (2x1, L0/L1 profile)\n", v7, fp / v7);
        }
    }
    return 0;
}
