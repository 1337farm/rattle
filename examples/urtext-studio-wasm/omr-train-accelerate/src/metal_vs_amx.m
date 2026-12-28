// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency Apple M6 Metal GPU (MPSMatrixMultiplication FP32 & FP16) vs CPU AMX
// (cblas_sgemm) vs overlapped Hybrid (GPU + AMX simultaneously) crossover probe on exact
// ConvNeXt-Tiny-T2a PW1 GEMM shapes:
//   Stage 0: [B*192,  64] @ [64,  192]
//   Stage 1: [B*48,  128] @ [128, 384]
//   Stage 2: [B*12,  256] @ [256, 768]
//
// Build & run on macOS:
//   clang -O3 -fobjc-arc -framework Metal -framework MetalPerformanceShaders \
//     -framework Foundation -framework Accelerate metal_vs_amx.m -o metal_vs_amx

#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <MetalPerformanceShaders/MetalPerformanceShaders.h>
#import <Accelerate/Accelerate.h>
#include <stdio.h>
#include <stdlib.h>
#include <mach/mach_time.h>

static double now_ms(void) {
    static mach_timebase_info_data_t tb = {0, 0};
    if (tb.denom == 0) mach_timebase_info(&tb);
    return (double)mach_absolute_time() * (double)tb.numer / (double)tb.denom / 1e6;
}

static void bench_shape(id<MTLDevice> dev, id<MTLCommandQueue> q,
                        const char *name, int batch, int m, int k, int n, int iters) {
    size_t szA = (size_t)m * k * sizeof(float);
    size_t szB = (size_t)k * n * sizeof(float);
    size_t szC = (size_t)m * n * sizeof(float);

    float *A = (float *)malloc(szA);
    float *B = (float *)malloc(szB);
    float *C = (float *)malloc(szC);
    for (size_t i = 0; i < (size_t)m * k; i++) A[i] = (float)(i % 13) * 0.01f;
    for (size_t i = 0; i < (size_t)k * n; i++) B[i] = (float)(i % 17) * 0.01f;

    // FP16 copies
    size_t szA16 = (size_t)m * k * sizeof(_Float16);
    size_t szB16 = (size_t)k * n * sizeof(_Float16);
    size_t szC16 = (size_t)m * n * sizeof(_Float16);
    _Float16 *A16 = (_Float16 *)malloc(szA16);
    _Float16 *B16 = (_Float16 *)malloc(szB16);
    for (size_t i = 0; i < (size_t)m * k; i++) A16[i] = (_Float16)A[i];
    for (size_t i = 0; i < (size_t)k * n; i++) B16[i] = (_Float16)B[i];

    // 1) CPU AMX (Accelerate cblas_sgemm)
    for (int i = 0; i < 3; i++) {
        cblas_sgemm(CblasRowMajor, CblasNoTrans, CblasNoTrans, m, n, k, 1.0f, A, k, B, n, 0.0f, C, n);
    }
    double t0 = now_ms();
    for (int i = 0; i < iters; i++) {
        cblas_sgemm(CblasRowMajor, CblasNoTrans, CblasNoTrans, m, n, k, 1.0f, A, k, B, n, 0.0f, C, n);
    }
    double amx_ms = (now_ms() - t0) / iters;

    // 2) Metal GPU FP32 (shared unified memory buffers)
    id<MTLBuffer> bufA = [dev newBufferWithBytes:A length:szA options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufB = [dev newBufferWithBytes:B length:szB options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufC = [dev newBufferWithLength:szC options:MTLResourceStorageModeShared];

    MPSMatrixDescriptor *descA = [MPSMatrixDescriptor matrixDescriptorWithRows:m columns:k rowBytes:k * sizeof(float) dataType:MPSDataTypeFloat32];
    MPSMatrixDescriptor *descB = [MPSMatrixDescriptor matrixDescriptorWithRows:k columns:n rowBytes:n * sizeof(float) dataType:MPSDataTypeFloat32];
    MPSMatrixDescriptor *descC = [MPSMatrixDescriptor matrixDescriptorWithRows:m columns:n rowBytes:n * sizeof(float) dataType:MPSDataTypeFloat32];

    MPSMatrix *matA = [[MPSMatrix alloc] initWithBuffer:bufA descriptor:descA];
    MPSMatrix *matB = [[MPSMatrix alloc] initWithBuffer:bufB descriptor:descB];
    MPSMatrix *matC = [[MPSMatrix alloc] initWithBuffer:bufC descriptor:descC];

    MPSMatrixMultiplication *mm32 = [[MPSMatrixMultiplication alloc]
        initWithDevice:dev transposeLeft:NO transposeRight:NO
        resultRows:m resultColumns:n interiorColumns:k alpha:1.0 beta:0.0];

    for (int i = 0; i < 3; i++) {
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer];
            [mm32 encodeToCommandBuffer:cb leftMatrix:matA rightMatrix:matB resultMatrix:matC];
            [cb commit];
            [cb waitUntilCompleted];
        }
    }
    double g0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int i = 0; i < iters; i++) {
            [mm32 encodeToCommandBuffer:cb leftMatrix:matA rightMatrix:matB resultMatrix:matC];
        }
        [cb commit];
        [cb waitUntilCompleted];
    }
    double gpu32_ms = (now_ms() - g0) / iters;

    // 3) Metal GPU FP16 (shared unified memory buffers)
    id<MTLBuffer> bufA16 = [dev newBufferWithBytes:A16 length:szA16 options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufB16 = [dev newBufferWithBytes:B16 length:szB16 options:MTLResourceStorageModeShared];
    id<MTLBuffer> bufC16 = [dev newBufferWithLength:szC16 options:MTLResourceStorageModeShared];

    MPSMatrixDescriptor *descA16 = [MPSMatrixDescriptor matrixDescriptorWithRows:m columns:k rowBytes:k * sizeof(_Float16) dataType:MPSDataTypeFloat16];
    MPSMatrixDescriptor *descB16 = [MPSMatrixDescriptor matrixDescriptorWithRows:k columns:n rowBytes:n * sizeof(_Float16) dataType:MPSDataTypeFloat16];
    MPSMatrixDescriptor *descC16 = [MPSMatrixDescriptor matrixDescriptorWithRows:m columns:n rowBytes:n * sizeof(_Float16) dataType:MPSDataTypeFloat16];

    MPSMatrix *matA16 = [[MPSMatrix alloc] initWithBuffer:bufA16 descriptor:descA16];
    MPSMatrix *matB16 = [[MPSMatrix alloc] initWithBuffer:bufB16 descriptor:descB16];
    MPSMatrix *matC16 = [[MPSMatrix alloc] initWithBuffer:bufC16 descriptor:descC16];

    MPSMatrixMultiplication *mm16 = [[MPSMatrixMultiplication alloc]
        initWithDevice:dev transposeLeft:NO transposeRight:NO
        resultRows:m resultColumns:n interiorColumns:k alpha:1.0 beta:0.0];

    for (int i = 0; i < 3; i++) {
        @autoreleasepool {
            id<MTLCommandBuffer> cb = [q commandBuffer];
            [mm16 encodeToCommandBuffer:cb leftMatrix:matA16 rightMatrix:matB16 resultMatrix:matC16];
            [cb commit];
            [cb waitUntilCompleted];
        }
    }
    double g16_0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int i = 0; i < iters; i++) {
            [mm16 encodeToCommandBuffer:cb leftMatrix:matA16 rightMatrix:matB16 resultMatrix:matC16];
        }
        [cb commit];
        [cb waitUntilCompleted];
    }
    double gpu16_ms = (now_ms() - g16_0) / iters;

    // 4) Hybrid parallel FP32 GPU + CPU AMX
    double h32_0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int i = 0; i < iters; i++) {
            [mm32 encodeToCommandBuffer:cb leftMatrix:matA rightMatrix:matB resultMatrix:matC];
        }
        [cb commit];
        for (int i = 0; i < iters; i++) {
            cblas_sgemm(CblasRowMajor, CblasNoTrans, CblasNoTrans, m, n, k, 1.0f, A, k, B, n, 0.0f, C, n);
        }
        [cb waitUntilCompleted];
    }
    double hyb32_ms = (now_ms() - h32_0) / (2.0 * iters);

    // 5) Hybrid parallel FP16 GPU + CPU AMX
    double h16_0 = now_ms();
    @autoreleasepool {
        id<MTLCommandBuffer> cb = [q commandBuffer];
        for (int i = 0; i < iters; i++) {
            [mm16 encodeToCommandBuffer:cb leftMatrix:matA16 rightMatrix:matB16 resultMatrix:matC16];
        }
        [cb commit];
        for (int i = 0; i < iters; i++) {
            cblas_sgemm(CblasRowMajor, CblasNoTrans, CblasNoTrans, m, n, k, 1.0f, A, k, B, n, 0.0f, C, n);
        }
        [cb waitUntilCompleted];
    }
    double hyb16_ms = (now_ms() - h16_0) / (2.0 * iters);

    double best = amx_ms;
    const char *winner = "CPU_AMX";
    if (gpu32_ms < best) { best = gpu32_ms; winner = "GPU_F32"; }
    if (gpu16_ms < best) { best = gpu16_ms; winner = "GPU_F16"; }
    if (hyb32_ms < best) { best = hyb32_ms; winner = "HYB_F32+AMX"; }
    if (hyb16_ms < best) { best = hyb16_ms; winner = "HYB_F16+AMX"; }

    double flops = 2.0 * (double)m * (double)k * (double)n;
    printf("%-6s B=%3d [%5dx%3d]x[%3dx%3d]  AMX=%.3fms(%.1fTF)  G32=%.3fms(%.1fTF)  G16=%.3fms(%.1fTF)  H32=%.3fms(%.1fTF)  H16=%.3fms(%.1fTF)  BEST=%s\n",
           name, batch, m, k, k, n,
           amx_ms, flops / (amx_ms * 1e9),
           gpu32_ms, flops / (gpu32_ms * 1e9),
           gpu16_ms, flops / (gpu16_ms * 1e9),
           hyb32_ms, flops / (hyb32_ms * 1e9),
           hyb16_ms, flops / (hyb16_ms * 1e9),
           winner);

    free(A); free(B); free(C);
    free(A16); free(B16);
}

int main(void) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        if (!dev) {
            fprintf(stderr, "No Metal device found\n");
            return 1;
        }
        id<MTLCommandQueue> q = [dev newCommandQueue];
        printf("METAL_DEVICE name=\"%s\" unified_mem=%d\n",
               [[dev name] UTF8String], [dev hasUnifiedMemory]);
        int batches[] = {32, 64, 128, 256};
        for (int bi = 0; bi < 4; bi++) {
            int b = batches[bi];
            bench_shape(dev, q, "stage0", b, b * 192,  64, 192, 20);
            bench_shape(dev, q, "stage1", b, b *  48, 128, 384, 20);
            bench_shape(dev, q, "stage2", b, b *  12, 256, 768, 20);
        }
    }
    return 0;
}
