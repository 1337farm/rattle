// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Apple M6 benchmark testing the AM-GM optimal 3:2 tile ratio
// (TM/TN = Pw/Pa = 3/2) and minimal TK (<= 16 KB threadgroup occupancy wall):
//   - FP16_MPS       : Apple tuned MPSMatrixMultiplication baseline
//   - POP_V4_T32_BK4 : Previous best 3x2 (32x32, BK=4, 2x2 reg, 10.0 KB TG)
//   - POP_V12_T32_BK2: Same 32x32 tile, BK=2 (5.0 KB TG)
//   - POP_V13_48x32_2: Exact 3:2 AM-GM tile (48x32, BK=2, 3x2 reg, 6.0 KB TG)
//   - POP_V14_48x32_4: Exact 3:2 AM-GM tile (48x32, BK=4, 3x2 reg, 12.0 KB TG)
//   - POP_V15_32x24_4: Compact 3:2 tile (32x24, BK=4, 16x12 thr, 2x2 reg, 8.5 KB TG)
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -Wall -Wextra -Werror \
//     -framework Metal -framework MetalPerformanceShaders -framework Foundation \
//     mpbd_popcnt_amgm.m -o mpbd_popcnt_amgm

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
"// V4: Previous best 3x2 baseline (32x32, BK=4, 2x2 reg, 10 KB TG)\n"
"kernel void pop_v4_t32_bk4(\n"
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
"// V12: 32x32, BK=2 (5 KB TG RAM)\n"
"kernel void pop_v12_t32_bk2(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 32, TN = 32, TK = 2;\n"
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
"        } else if (lin < (TM + TN) * TK) {\n"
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
"// V13: Exact 3:2 AM-GM optimum (48x32, BK=2, 16x16 thr -> 3x2 reg, 6.0 KB TG RAM)\n"
"kernel void pop_v13_48x32_bk2(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 48, TN = 32, TK = 2;\n"
"    threadgroup uint4 shA0[TM][TK], shA1[TM][TK];\n"
"    threadgroup uint4 shB0[TN][TK], shB1[TN][TK], shB2[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 16 + ln;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0, c20 = 0, c21 = 0;\n"
"    for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"        if (lin < TM * TK) {\n"
"            uint r = lin / TK, c = lin % TK, mg = m0 + r;\n"
"            shA0[r][c] = (mg < M) ? A[(mg * 2 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shA1[r][c] = (mg < M) ? A[(mg * 2 + 1) * K4 + k0 + c] : uint4(0);\n"
"        } else if (lin < (TM + TN) * TK) {\n"
"            uint li = lin - TM * TK, r = li / TK, c = li % TK, ng = n0 + r;\n"
"            shB0[r][c] = (ng < N) ? B[(ng * 3 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shB1[r][c] = (ng < N) ? B[(ng * 3 + 1) * K4 + k0 + c] : uint4(0);\n"
"            shB2[r][c] = (ng < N) ? B[(ng * 3 + 2) * K4 + k0 + c] : uint4(0);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        for (uint k = 0; k < TK; k++) {\n"
"            uint4 b0_0 = shB0[ln*2][k],   b1_0 = shB1[ln*2][k],   b2_0 = shB2[ln*2][k];\n"
"            uint4 b0_1 = shB0[ln*2+1][k], b1_1 = shB1[ln*2+1][k], b2_1 = shB2[ln*2+1][k];\n"
"            uint4 a0 = shA0[lm*3][k], a1 = shA1[lm*3][k];\n"
"            c00 += pop4(a0 & b0_0) + ((pop4(a0 & b1_0) + pop4(a1 & b0_0)) << 1) + ((pop4(a0 & b2_0) + pop4(a1 & b1_0)) << 2) + (pop4(a1 & b2_0) << 3);\n"
"            c01 += pop4(a0 & b0_1) + ((pop4(a0 & b1_1) + pop4(a1 & b0_1)) << 1) + ((pop4(a0 & b2_1) + pop4(a1 & b1_1)) << 2) + (pop4(a1 & b2_1) << 3);\n"
"            a0 = shA0[lm*3+1][k]; a1 = shA1[lm*3+1][k];\n"
"            c10 += pop4(a0 & b0_0) + ((pop4(a0 & b1_0) + pop4(a1 & b0_0)) << 1) + ((pop4(a0 & b2_0) + pop4(a1 & b1_0)) << 2) + (pop4(a1 & b2_0) << 3);\n"
"            c11 += pop4(a0 & b0_1) + ((pop4(a0 & b1_1) + pop4(a1 & b0_1)) << 1) + ((pop4(a0 & b2_1) + pop4(a1 & b1_1)) << 2) + (pop4(a1 & b2_1) << 3);\n"
"            a0 = shA0[lm*3+2][k]; a1 = shA1[lm*3+2][k];\n"
"            c20 += pop4(a0 & b0_0) + ((pop4(a0 & b1_0) + pop4(a1 & b0_0)) << 1) + ((pop4(a0 & b2_0) + pop4(a1 & b1_0)) << 2) + (pop4(a1 & b2_0) << 3);\n"
"            c21 += pop4(a0 & b0_1) + ((pop4(a0 & b1_1) + pop4(a1 & b0_1)) << 1) + ((pop4(a0 & b2_1) + pop4(a1 & b1_1)) << 2) + (pop4(a1 & b2_1) << 3);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    }\n"
"    uint r0 = m0 + lm*3, col0 = n0 + ln*2;\n"
"    if (r0 < M && col0 < N)     C[r0*N + col0]         = c00;\n"
"    if (r0 < M && col0+1 < N)   C[r0*N + col0 + 1]     = c01;\n"
"    if (r0+1 < M && col0 < N)   C[(r0+1)*N + col0]     = c10;\n"
"    if (r0+1 < M && col0+1 < N) C[(r0+1)*N + col0 + 1] = c11;\n"
"    if (r0+2 < M && col0 < N)   C[(r0+2)*N + col0]     = c20;\n"
"    if (r0+2 < M && col0+1 < N) C[(r0+2)*N + col0 + 1] = c21;\n"
"}\n"
"\n"
"// V14: Exact 3:2 AM-GM optimum (48x32, BK=4, 16x16 thr -> 3x2 reg, 12.0 KB TG RAM)\n"
"kernel void pop_v14_48x32_bk4(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 48, TN = 32, TK = 4;\n"
"    threadgroup uint4 shA0[TM][TK], shA1[TM][TK];\n"
"    threadgroup uint4 shB0[TN][TK], shB1[TN][TK], shB2[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 16 + ln;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0, c20 = 0, c21 = 0;\n"
"    for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"        if (lin < TM * TK) {\n"
"            uint r = lin / TK, c = lin % TK, mg = m0 + r;\n"
"            shA0[r][c] = (mg < M) ? A[(mg * 2 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shA1[r][c] = (mg < M) ? A[(mg * 2 + 1) * K4 + k0 + c] : uint4(0);\n"
"        }\n"
"        if (lin < TN * TK) {\n"
"            uint r = lin / TK, c = lin % TK, ng = n0 + r;\n"
"            shB0[r][c] = (ng < N) ? B[(ng * 3 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shB1[r][c] = (ng < N) ? B[(ng * 3 + 1) * K4 + k0 + c] : uint4(0);\n"
"            shB2[r][c] = (ng < N) ? B[(ng * 3 + 2) * K4 + k0 + c] : uint4(0);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"        for (uint k = 0; k < TK; k++) {\n"
"            uint4 b0_0 = shB0[ln*2][k],   b1_0 = shB1[ln*2][k],   b2_0 = shB2[ln*2][k];\n"
"            uint4 b0_1 = shB0[ln*2+1][k], b1_1 = shB1[ln*2+1][k], b2_1 = shB2[ln*2+1][k];\n"
"            uint4 a0 = shA0[lm*3][k], a1 = shA1[lm*3][k];\n"
"            c00 += pop4(a0 & b0_0) + ((pop4(a0 & b1_0) + pop4(a1 & b0_0)) << 1) + ((pop4(a0 & b2_0) + pop4(a1 & b1_0)) << 2) + (pop4(a1 & b2_0) << 3);\n"
"            c01 += pop4(a0 & b0_1) + ((pop4(a0 & b1_1) + pop4(a1 & b0_1)) << 1) + ((pop4(a0 & b2_1) + pop4(a1 & b1_1)) << 2) + (pop4(a1 & b2_1) << 3);\n"
"            a0 = shA0[lm*3+1][k]; a1 = shA1[lm*3+1][k];\n"
"            c10 += pop4(a0 & b0_0) + ((pop4(a0 & b1_0) + pop4(a1 & b0_0)) << 1) + ((pop4(a0 & b2_0) + pop4(a1 & b1_0)) << 2) + (pop4(a1 & b2_0) << 3);\n"
"            c11 += pop4(a0 & b0_1) + ((pop4(a0 & b1_1) + pop4(a1 & b0_1)) << 1) + ((pop4(a0 & b2_1) + pop4(a1 & b1_1)) << 2) + (pop4(a1 & b2_1) << 3);\n"
"            a0 = shA0[lm*3+2][k]; a1 = shA1[lm*3+2][k];\n"
"            c20 += pop4(a0 & b0_0) + ((pop4(a0 & b1_0) + pop4(a1 & b0_0)) << 1) + ((pop4(a0 & b2_0) + pop4(a1 & b1_0)) << 2) + (pop4(a1 & b2_0) << 3);\n"
"            c21 += pop4(a0 & b0_1) + ((pop4(a0 & b1_1) + pop4(a1 & b0_1)) << 1) + ((pop4(a0 & b2_1) + pop4(a1 & b1_1)) << 2) + (pop4(a1 & b2_1) << 3);\n"
"        }\n"
"        threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"    }\n"
"    uint r0 = m0 + lm*3, col0 = n0 + ln*2;\n"
"    if (r0 < M && col0 < N)     C[r0*N + col0]         = c00;\n"
"    if (r0 < M && col0+1 < N)   C[r0*N + col0 + 1]     = c01;\n"
"    if (r0+1 < M && col0 < N)   C[(r0+1)*N + col0]     = c10;\n"
"    if (r0+1 < M && col0+1 < N) C[(r0+1)*N + col0 + 1] = c11;\n"
"    if (r0+2 < M && col0 < N)   C[(r0+2)*N + col0]     = c20;\n"
"    if (r0+2 < M && col0+1 < N) C[(r0+2)*N + col0 + 1] = c21;\n"
"}\n"
"\n"
"// V15: Compact 3:2 tile (32x24, BK=4, 12x16 thr = 192 thr, 2x2 reg, 8.5 KB TG RAM)\n"
"kernel void pop_v15_32x24_bk4(\n"
"    device const uint4* A [[buffer(0)]],\n"
"    device const uint4* B [[buffer(1)]],\n"
"    device int* C [[buffer(2)]],\n"
"    constant uint& M [[buffer(3)]],\n"
"    constant uint& N [[buffer(4)]],\n"
"    constant uint& K4 [[buffer(5)]],\n"
"    uint2 tg [[threadgroup_position_in_grid]],\n"
"    uint2 tid [[thread_position_in_threadgroup]]) {\n"
"    const uint TM = 32, TN = 24, TK = 4;\n"
"    threadgroup uint4 shA0[TM][TK], shA1[TM][TK];\n"
"    threadgroup uint4 shB0[TN][TK], shB1[TN][TK], shB2[TN][TK];\n"
"    uint m0 = tg.y * TM, n0 = tg.x * TN;\n"
"    uint lm = tid.y, ln = tid.x, lin = lm * 12 + ln;\n"
"    int c00 = 0, c01 = 0, c10 = 0, c11 = 0;\n"
"    for (uint k0 = 0; k0 < K4; k0 += TK) {\n"
"        if (lin < TM * TK) {\n"
"            uint r = lin / TK, c = lin % TK, mg = m0 + r;\n"
"            shA0[r][c] = (mg < M) ? A[(mg * 2 + 0) * K4 + k0 + c] : uint4(0);\n"
"            shA1[r][c] = (mg < M) ? A[(mg * 2 + 1) * K4 + k0 + c] : uint4(0);\n"
"        }\n"
"        if (lin < TN * TK) {\n"
"            uint r = lin / TK, c = lin % TK, ng = n0 + r;\n"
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
"}\n";

static id<MTLComputePipelineState> make_pso(id<MTLDevice> dev, id<MTLLibrary> lib, NSString *name) {
    NSError *err = nil;
    id<MTLFunction> fn = [lib newFunctionWithName:name];
    if (!fn) { fprintf(stderr, "Missing fn %s\n", name.UTF8String); exit(1); }
    id<MTLComputePipelineState> pso = [dev newComputePipelineStateWithFunction:fn error:&err];
    if (!pso) { fprintf(stderr, "PSO err %s: %s\n", name.UTF8String, err.localizedDescription.UTF8String); exit(1); }
    return pso;
}

static double bench_mps(id<MTLCommandQueue> q, id<MTLDevice> dev, int reps, uint32_t M, uint32_t N, uint32_t K, int iters) {
    MPSMatrixMultiplication *mm = [[MPSMatrixMultiplication alloc] initWithDevice:dev
        transposeLeft:NO transposeRight:YES resultRows:M resultColumns:N interiorColumns:K alpha:1.0 beta:0.0];
    NSMutableArray<MPSMatrix *> *Bs = [NSMutableArray array];
    for (int r = 0; r < reps; r++) {
        id<MTLBuffer> bb = [dev newBufferWithLength:(size_t)N * K * 2 options:MTLResourceStorageModeShared];
        uint16_t *p = (uint16_t *)bb.contents;
        for (size_t i = 0; i < (size_t)N * K; i++) p[i] = 0x3800;
        [Bs addObject:[[MPSMatrix alloc] initWithBuffer:bb descriptor:[MPSMatrixDescriptor matrixDescriptorWithRows:N columns:K rowBytes:K*2 dataType:MPSDataTypeFloat16]]];
    }
    id<MTLBuffer> ab = [dev newBufferWithLength:(size_t)M * K * 2 options:MTLResourceStorageModeShared];
    id<MTLBuffer> cb = [dev newBufferWithLength:(size_t)M * N * 2 options:MTLResourceStorageModePrivate];
    MPSMatrix *mA = [[MPSMatrix alloc] initWithBuffer:ab descriptor:[MPSMatrixDescriptor matrixDescriptorWithRows:M columns:K rowBytes:K*2 dataType:MPSDataTypeFloat16]];
    MPSMatrix *mC = [[MPSMatrix alloc] initWithBuffer:cb descriptor:[MPSMatrixDescriptor matrixDescriptorWithRows:M columns:N rowBytes:N*2 dataType:MPSDataTypeFloat16]];
    for (int w = 0; w < 2; w++) {
        id<MTLCommandBuffer> cmd = [q commandBuffer];
        for (int r = 0; r < reps; r++) [mm encodeToCommandBuffer:cmd leftMatrix:mA rightMatrix:Bs[r] resultMatrix:mC];
        [cmd commit]; [cmd waitUntilCompleted];
    }
    double best = 1e9;
    for (int t = 0; t < iters; t++) {
        double t0 = now_ms();
        id<MTLCommandBuffer> cmd = [q commandBuffer];
        for (int r = 0; r < reps; r++) [mm encodeToCommandBuffer:cmd leftMatrix:mA rightMatrix:Bs[r] resultMatrix:mC];
        [cmd commit]; [cmd waitUntilCompleted];
        double dt = now_ms() - t0;
        if (dt < best) best = dt;
    }
    return best;
}

static double bench_pop(id<MTLCommandQueue> q, id<MTLDevice> dev, id<MTLComputePipelineState> pso,
                        int reps, uint32_t M, uint32_t N, uint32_t K,
                        uint32_t TM, uint32_t TN, uint32_t tx, uint32_t ty, int iters) {
    uint32_t K4 = K / 128;
    NSMutableArray<id<MTLBuffer>> *Bs = [NSMutableArray array];
    for (int r = 0; r < reps; r++) {
        id<MTLBuffer> bb = [dev newBufferWithLength:(size_t)N * 3 * K4 * 16 options:MTLResourceStorageModeShared];
        uint32_t *p = (uint32_t *)bb.contents;
        for (size_t i = 0; i < (size_t)N * 3 * K4 * 4; i++) p[i] = 0xA5A55A5Au ^ (uint32_t)i;
        [Bs addObject:bb];
    }
    id<MTLBuffer> ab = [dev newBufferWithLength:(size_t)M * 2 * K4 * 16 options:MTLResourceStorageModeShared];
    uint32_t *pa = (uint32_t *)ab.contents;
    for (size_t i = 0; i < (size_t)M * 2 * K4 * 4; i++) pa[i] = 0x5A5AA5A5u ^ (uint32_t)i;
    id<MTLBuffer> cb = [dev newBufferWithLength:(size_t)M * N * 4 options:MTLResourceStorageModePrivate];
    MTLSize grid = MTLSizeMake((N + TN - 1) / TN, (M + TM - 1) / TM, 1);
    MTLSize tg   = MTLSizeMake(tx, ty, 1);
    for (int w = 0; w < 2; w++) {
        id<MTLCommandBuffer> cmd = [q commandBuffer];
        id<MTLComputeCommandEncoder> enc = [cmd computeCommandEncoder];
        [enc setComputePipelineState:pso];
        [enc setBuffer:ab offset:0 atIndex:0];
        [enc setBuffer:cb offset:0 atIndex:2];
        [enc setBytes:&M length:4 atIndex:3];
        [enc setBytes:&N length:4 atIndex:4];
        [enc setBytes:&K4 length:4 atIndex:5];
        for (int r = 0; r < reps; r++) {
            [enc setBuffer:Bs[r] offset:0 atIndex:1];
            [enc dispatchThreadgroups:grid threadsPerThreadgroup:tg];
        }
        [enc endEncoding]; [cmd commit]; [cmd waitUntilCompleted];
    }
    double best = 1e9;
    for (int t = 0; t < iters; t++) {
        double t0 = now_ms();
        id<MTLCommandBuffer> cmd = [q commandBuffer];
        id<MTLComputeCommandEncoder> enc = [cmd computeCommandEncoder];
        [enc setComputePipelineState:pso];
        [enc setBuffer:ab offset:0 atIndex:0];
        [enc setBuffer:cb offset:0 atIndex:2];
        [enc setBytes:&M length:4 atIndex:3];
        [enc setBytes:&N length:4 atIndex:4];
        [enc setBytes:&K4 length:4 atIndex:5];
        for (int r = 0; r < reps; r++) {
            [enc setBuffer:Bs[r] offset:0 atIndex:1];
            [enc dispatchThreadgroups:grid threadsPerThreadgroup:tg];
        }
        [enc endEncoding]; [cmd commit]; [cmd waitUntilCompleted];
        double dt = now_ms() - t0;
        if (dt < best) best = dt;
    }
    return best;
}

int main(void) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        id<MTLCommandQueue> q = [dev newCommandQueue];
        NSError *err = nil;
        id<MTLLibrary> lib = [dev newLibraryWithSource:kMSLSource options:nil error:&err];
        if (!lib) { fprintf(stderr, "MSL err: %s\n", err.localizedDescription.UTF8String); return 1; }
        id<MTLComputePipelineState> pV4  = make_pso(dev, lib, @"pop_v4_t32_bk4");
        id<MTLComputePipelineState> pV12 = make_pso(dev, lib, @"pop_v12_t32_bk2");
        id<MTLComputePipelineState> pV13 = make_pso(dev, lib, @"pop_v13_48x32_bk2");
        id<MTLComputePipelineState> pV14 = make_pso(dev, lib, @"pop_v14_48x32_bk4");
        id<MTLComputePipelineState> pV15 = make_pso(dev, lib, @"pop_v15_32x24_bk4");
        printf("METAL_DEVICE name=\"%s\" unified_mem=%d\n", dev.name.UTF8String, (int)dev.hasUnifiedMemory);

        struct Case { const char *name; int reps; uint32_t M, N, K; } cases[] = {
            {"MED_B64",    6,  64, 4096, 8192},
            {"LARGE_B256", 3, 256, 4096, 4096},
            {"XL_B512",    3, 512, 4096, 4096},
        };
        for (size_t i = 0; i < sizeof(cases)/sizeof(cases[0]); i++) {
            struct Case c = cases[i];
            double fp16 = bench_mps(q, dev, c.reps, c.M, c.N, c.K, 6);
            double v4   = bench_pop(q, dev, pV4,  c.reps, c.M, c.N, c.K, 32, 32, 16, 16, 6);
            double v12  = bench_pop(q, dev, pV12, c.reps, c.M, c.N, c.K, 32, 32, 16, 16, 6);
            double v13  = bench_pop(q, dev, pV13, c.reps, c.M, c.N, c.K, 48, 32, 16, 16, 6);
            double v14  = bench_pop(q, dev, pV14, c.reps, c.M, c.N, c.K, 48, 32, 16, 16, 6);
            double v15  = bench_pop(q, dev, pV15, c.reps, c.M, c.N, c.K, 32, 24, 12, 16, 6);
            printf("\n--- %s : %dx [%u,%u,%u] (all 3x2) ---\n", c.name, c.reps, c.M, c.N, c.K);
            printf("FP16_MPS         = %6.3f ms [1.00x]\n", fp16);
            printf("POP_V4_T32_BK4   = %6.3f ms [%.2fx vs FP16] (32x32, BK=4, 10.0 KB TG)\n", v4, fp16/v4);
            printf("POP_V12_T32_BK2  = %6.3f ms [%.2fx vs FP16] (32x32, BK=2,  5.0 KB TG)\n", v12, fp16/v12);
            printf("POP_V13_48x32_2  = %6.3f ms [%.2fx vs FP16] (48x32, BK=2,  6.0 KB TG)\n", v13, fp16/v13);
            printf("POP_V14_48x32_4  = %6.3f ms [%.2fx vs FP16] (48x32, BK=4, 12.0 KB TG)\n", v14, fp16/v14);
            printf("POP_V15_32x24_4  = %6.3f ms [%.2fx vs FP16] (32x24, BK=4,  8.5 KB TG)\n", v15, fp16/v15);
        }
    }
    return 0;
}
