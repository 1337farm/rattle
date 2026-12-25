//! Tiled INT8 GEMM and `7x7` depthwise convolution kernels (`+simd128` + scalar).
//!
//! Uses baseline WebAssembly SIMD128 (`i16x8_extend_{low,high}_i8x16` +
//! `i32x4_dot_i16x8` + `i32x4_add`) with INT32 accumulation. No relaxed-simd
//! required.

/// Scalar reference INT8 GEMM: `C[M, N] (i32) = A[M, K] (i8) * B[N, K]^T (i8)`.
pub fn gemm_i8_scalar(m: usize, n: usize, k: usize, a: &[i8], b: &[i8], c: &mut [i32]) {
    for row in 0..m {
        let a_row = &a[row * k..(row + 1) * k];
        for col in 0..n {
            let b_row = &b[col * k..(col + 1) * k];
            let mut acc: i32 = 0;
            for p in 0..k {
                acc += (a_row[p] as i32) * (b_row[p] as i32);
            }
            c[row * n + col] = acc;
        }
    }
}

/// Scalar reference `7x7` depthwise conv (NHWC strip with halo=3, INT32 output).
pub fn dwconv7x7_i8_scalar(
    h: usize,
    strip_cols: usize,
    c: usize,
    halo: usize,
    input: &[i8],
    weights: &[i8],
    output: &mut [i32],
) {
    let eff_w = strip_cols + 2 * halo;
    for y in 0..h {
        for x in 0..strip_cols {
            let out_base = (y * strip_cols + x) * c;
            for ch in 0..c {
                let mut acc: i32 = 0;
                for ky in 0..7 {
                    let sy = (y + ky).saturating_sub(halo).min(h - 1);
                    for kx in 0..7 {
                        let sx = (x + kx).min(eff_w - 1);
                        let iv = input[(sy * eff_w + sx) * c + ch] as i32;
                        let wv = weights[(ky * 7 + kx) * c + ch] as i32;
                        acc += iv * wv;
                    }
                }
                output[out_base + ch] = acc;
            }
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub fn gemm_i8_simd128(m: usize, n: usize, k: usize, a: &[i8], b: &[i8], c: &mut [i32]) {
    use core::arch::wasm32::*;
    if k % 16 != 0 {
        gemm_i8_scalar(m, n, k, a, b, c);
        return;
    }
    for row in 0..m {
        let a_ptr = a.as_ptr().wrapping_add(row * k);
        for col in 0..n {
            let b_ptr = b.as_ptr().wrapping_add(col * k);
            let mut acc = i32x4_splat(0);
            let mut p = 0usize;
            while p < k {
                unsafe {
                    let av = v128_load(a_ptr.add(p) as *const v128);
                    let bv = v128_load(b_ptr.add(p) as *const v128);
                    let a_lo = i16x8_extend_low_i8x16(av);
                    let b_lo = i16x8_extend_low_i8x16(bv);
                    let a_hi = i16x8_extend_high_i8x16(av);
                    let b_hi = i16x8_extend_high_i8x16(bv);
                    acc = i32x4_add(acc, i32x4_dot_i16x8(a_lo, b_lo));
                    acc = i32x4_add(acc, i32x4_dot_i16x8(a_hi, b_hi));
                }
                p += 16;
            }
            let lanes = [
                i32x4_extract_lane::<0>(acc),
                i32x4_extract_lane::<1>(acc),
                i32x4_extract_lane::<2>(acc),
                i32x4_extract_lane::<3>(acc),
            ];
            c[row * n + col] = lanes[0] + lanes[1] + lanes[2] + lanes[3];
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[inline]
pub fn gemm_i8_simd128(m: usize, n: usize, k: usize, a: &[i8], b: &[i8], c: &mut [i32]) {
    gemm_i8_scalar(m, n, k, a, b, c);
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub fn dwconv7x7_i8_simd128(
    h: usize,
    strip_cols: usize,
    c: usize,
    halo: usize,
    input: &[i8],
    weights: &[i8],
    output: &mut [i32],
) {
    use core::arch::wasm32::*;
    if c % 16 != 0 {
        dwconv7x7_i8_scalar(h, strip_cols, c, halo, input, weights, output);
        return;
    }
    let eff_w = strip_cols + 2 * halo;
    for y in 0..h {
        for x in 0..strip_cols {
            let out_base = (y * strip_cols + x) * c;
            let mut ch = 0usize;
            while ch < c {
                let mut acc0 = i32x4_splat(0);
                let mut acc1 = i32x4_splat(0);
                let mut acc2 = i32x4_splat(0);
                let mut acc3 = i32x4_splat(0);
                for ky in 0..7 {
                    let sy = (y + ky).saturating_sub(halo).min(h - 1);
                    for kx in 0..7 {
                        let sx = (x + kx).min(eff_w - 1);
                        unsafe {
                            let iv = v128_load(
                                input.as_ptr().add((sy * eff_w + sx) * c + ch) as *const v128,
                            );
                            let wv = v128_load(
                                weights.as_ptr().add((ky * 7 + kx) * c + ch) as *const v128,
                            );
                            let i_lo = i16x8_extend_low_i8x16(iv);
                            let w_lo = i16x8_extend_low_i8x16(wv);
                            let i_hi = i16x8_extend_high_i8x16(iv);
                            let w_hi = i16x8_extend_high_i8x16(wv);
                            acc0 = i32x4_add(acc0, i32x4_mul(i32x4_extend_low_i16x8(i_lo), i32x4_extend_low_i16x8(w_lo)));
                            acc1 = i32x4_add(acc1, i32x4_mul(i32x4_extend_high_i16x8(i_lo), i32x4_extend_high_i16x8(w_lo)));
                            acc2 = i32x4_add(acc2, i32x4_mul(i32x4_extend_low_i16x8(i_hi), i32x4_extend_low_i16x8(w_hi)));
                            acc3 = i32x4_add(acc3, i32x4_mul(i32x4_extend_high_i16x8(i_hi), i32x4_extend_high_i16x8(w_hi)));
                        }
                    }
                }
                unsafe {
                    let op = output.as_mut_ptr().add(out_base + ch);
                    v128_store(op as *mut v128, acc0);
                    v128_store(op.add(4) as *mut v128, acc1);
                    v128_store(op.add(8) as *mut v128, acc2);
                    v128_store(op.add(12) as *mut v128, acc3);
                }
                ch += 16;
            }
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[inline]
pub fn dwconv7x7_i8_simd128(
    h: usize,
    strip_cols: usize,
    c: usize,
    halo: usize,
    input: &[i8],
    weights: &[i8],
    output: &mut [i32],
) {
    dwconv7x7_i8_scalar(h, strip_cols, c, halo, input, weights, output);
}

/// Checksum sink preventing dead-code elimination during GMAC/s benchmarking.
#[inline]
pub fn checksum_i32(buf: &[i32]) -> i64 {
    let mut s: i64 = 0;
    for &v in buf {
        s = s.wrapping_add(v as i64);
    }
    s
}
