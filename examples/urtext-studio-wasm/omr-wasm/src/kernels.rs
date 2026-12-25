//! Tiled INT8 GEMM and `7x7` depthwise convolution kernels (`+simd128` + scalar).
//!
//! Uses baseline WebAssembly SIMD128 (`i16x8_extend_{low,high}_i8x16` +
//! `i32x4_dot_i16x8` + `i32x4_add`) with INT32 accumulation. No relaxed-simd
//! required.
//!
//! `gemm_i8_simd128` uses `2x2` register blocking (4 accumulators + 4 operands
//! = 8 live `v128` registers, avoiding the 16-XMM spill cliff seen with `4x4`
//! blocking which dropped from 8.02 -> 4.93 GMAC/s in Node v18 TurboFan).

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
#[inline]
fn hsum_i32x4(v: core::arch::wasm32::v128) -> i32 {
    use core::arch::wasm32::*;
    i32x4_extract_lane::<0>(v)
        + i32x4_extract_lane::<1>(v)
        + i32x4_extract_lane::<2>(v)
        + i32x4_extract_lane::<3>(v)
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
pub fn gemm_i8_simd128(m: usize, n: usize, k: usize, a: &[i8], b: &[i8], c: &mut [i32]) {
    use core::arch::wasm32::*;
    if k % 16 != 0 {
        gemm_i8_scalar(m, n, k, a, b, c);
        return;
    }

    let m2 = m & !1;
    let n2 = n & !1;

    // 2x2 register blocking: 4 accumulators, fits cleanly inside 16 XMM registers
    let mut row = 0usize;
    while row < m2 {
        let a0_base = a.as_ptr().wrapping_add(row * k);
        let a1_base = a.as_ptr().wrapping_add((row + 1) * k);

        let mut col = 0usize;
        while col < n2 {
            let b0_base = b.as_ptr().wrapping_add(col * k);
            let b1_base = b.as_ptr().wrapping_add((col + 1) * k);

            let mut c00 = i32x4_splat(0);
            let mut c01 = i32x4_splat(0);
            let mut c10 = i32x4_splat(0);
            let mut c11 = i32x4_splat(0);

            let mut p = 0usize;
            while p < k {
                unsafe {
                    let av0 = v128_load(a0_base.add(p) as *const v128);
                    let av1 = v128_load(a1_base.add(p) as *const v128);
                    let bv0 = v128_load(b0_base.add(p) as *const v128);
                    let bv1 = v128_load(b1_base.add(p) as *const v128);

                    let a0l = i16x8_extend_low_i8x16(av0);
                    let a1l = i16x8_extend_low_i8x16(av1);
                    let b0l = i16x8_extend_low_i8x16(bv0);
                    let b1l = i16x8_extend_low_i8x16(bv1);
                    c00 = i32x4_add(c00, i32x4_dot_i16x8(a0l, b0l));
                    c01 = i32x4_add(c01, i32x4_dot_i16x8(a0l, b1l));
                    c10 = i32x4_add(c10, i32x4_dot_i16x8(a1l, b0l));
                    c11 = i32x4_add(c11, i32x4_dot_i16x8(a1l, b1l));

                    let a0h = i16x8_extend_high_i8x16(av0);
                    let a1h = i16x8_extend_high_i8x16(av1);
                    let b0h = i16x8_extend_high_i8x16(bv0);
                    let b1h = i16x8_extend_high_i8x16(bv1);
                    c00 = i32x4_add(c00, i32x4_dot_i16x8(a0h, b0h));
                    c01 = i32x4_add(c01, i32x4_dot_i16x8(a0h, b1h));
                    c10 = i32x4_add(c10, i32x4_dot_i16x8(a1h, b0h));
                    c11 = i32x4_add(c11, i32x4_dot_i16x8(a1h, b1h));
                }
                p += 16;
            }

            let r0 = row * n + col;
            let r1 = r0 + n;
            c[r0] = hsum_i32x4(c00);
            c[r0 + 1] = hsum_i32x4(c01);
            c[r1] = hsum_i32x4(c10);
            c[r1 + 1] = hsum_i32x4(c11);
            col += 2;
        }

        if n2 < n {
            for rr in row..row + 2 {
                let a_ptr = a.as_ptr().wrapping_add(rr * k);
                let b_ptr = b.as_ptr().wrapping_add(n2 * k);
                let mut acc = i32x4_splat(0);
                let mut p = 0usize;
                while p < k {
                    unsafe {
                        let av = v128_load(a_ptr.add(p) as *const v128);
                        let bv = v128_load(b_ptr.add(p) as *const v128);
                        acc = i32x4_add(acc, i32x4_dot_i16x8(i16x8_extend_low_i8x16(av), i16x8_extend_low_i8x16(bv)));
                        acc = i32x4_add(acc, i32x4_dot_i16x8(i16x8_extend_high_i8x16(av), i16x8_extend_high_i8x16(bv)));
                    }
                    p += 16;
                }
                c[rr * n + n2] = hsum_i32x4(acc);
            }
        }
        row += 2;
    }

    if m2 < m {
        let a_ptr = a.as_ptr().wrapping_add(m2 * k);
        for cc in 0..n {
            let b_ptr = b.as_ptr().wrapping_add(cc * k);
            let mut acc = i32x4_splat(0);
            let mut p = 0usize;
            while p < k {
                unsafe {
                    let av = v128_load(a_ptr.add(p) as *const v128);
                    let bv = v128_load(b_ptr.add(p) as *const v128);
                    acc = i32x4_add(acc, i32x4_dot_i16x8(i16x8_extend_low_i8x16(av), i16x8_extend_low_i8x16(bv)));
                    acc = i32x4_add(acc, i32x4_dot_i16x8(i16x8_extend_high_i8x16(av), i16x8_extend_high_i8x16(bv)));
                }
                p += 16;
            }
            c[m2 * n + cc] = hsum_i32x4(acc);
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
