//! Tiled INT8 GEMM and `7x7` depthwise convolution kernels (`+simd128` + scalar).
//!
//! Uses baseline WebAssembly SIMD128 (`i16x8_extend_{low,high}_i8x16` +
//! `i32x4_dot_i16x8` + `i32x4_add`) with INT32 accumulation. No relaxed-simd
//! required.
//!
//! `gemm_i8_simd128` uses `2x2` register blocking (4 accumulators + 4 operands
//! = 8 live `v128` registers, avoiding the 16-XMM spill cliff seen with `4x4`
//! blocking which dropped from 8.02 -> 4.93 GMAC/s in Node v18 TurboFan).

/// Maximum K guaranteeing zero signed i32 accumulator wraparound even for
/// worst-case `(-128) * (-128) = 16384`: `131_071 * 16_384 = 2_147_467_264 < i32::MAX`.
/// Cross-checked in `examples/specs/src/OmrMemory.antt::i8_mac_i32_no_overflow`.
pub const MAX_SAFE_I8_GEMM_K: usize = 131_071;

/// Scalar reference INT8 GEMM: `C[M, N] (i32) = A[M, K] (i8) * B[N, K]^T (i8)`.
pub fn gemm_i8_scalar(m: usize, n: usize, k: usize, a: &[i8], b: &[i8], c: &mut [i32]) {
    assert!(k <= MAX_SAFE_I8_GEMM_K, "gemm_i8 K exceeds i32 non-overflow bound");
    if m == 0 || n == 0 || k == 0 {
        for v in c.iter_mut().take(m.saturating_mul(n)) {
            *v = 0;
        }
        return;
    }
    assert!(a.len() >= m * k && b.len() >= n * k && c.len() >= m * n);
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
    assert!(k <= MAX_SAFE_I8_GEMM_K, "gemm_i8 K exceeds i32 non-overflow bound");
    if m == 0 || n == 0 || k == 0 {
        for v in c.iter_mut().take(m.saturating_mul(n)) {
            *v = 0;
        }
        return;
    }
    assert!(a.len() >= m * k && b.len() >= n * k && c.len() >= m * n);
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
    if h == 0 || strip_cols == 0 || c == 0 {
        return;
    }
    if c % 16 != 0 {
        dwconv7x7_i8_scalar(h, strip_cols, c, halo, input, weights, output);
        return;
    }
    let eff_w = strip_cols + 2 * halo;
    assert!(input.len() >= h * eff_w * c && weights.len() >= 49 * c && output.len() >= h * strip_cols * c);
    let in_ptr = input.as_ptr();
    let w_ptr = weights.as_ptr();
    let out_ptr = output.as_mut_ptr();
    let row_stride = eff_w * c;
    let out_row_stride = strip_cols * c;
    let unclamped_x = halo >= 3;

    // L1D-friendly loop order: y -> ch -> x -> ky -> kx (13 peak live v128s, zero XMM spill)
    for y in 0..h {
        let mut sy_rows = [in_ptr; 7];
        for ky in 0..7 {
            let sy = (y + ky).saturating_sub(halo).min(h - 1);
            sy_rows[ky] = unsafe { in_ptr.add(sy * row_stride) };
        }
        let out_row = unsafe { out_ptr.add(y * out_row_stride) };

        let mut ch = 0usize;
        while ch < c {
            for x in 0..strip_cols {
                let mut acc0 = i32x4_splat(0);
                let mut acc1 = i32x4_splat(0);
                let mut acc2 = i32x4_splat(0);
                let mut acc3 = i32x4_splat(0);

                for ky in 0..7 {
                    let row_p = unsafe { sy_rows[ky].add(ch) };
                    let w_row_p = unsafe { w_ptr.add(ky * 7 * c + ch) };

                    // 3 adjacent kx pairs: (0,1), (2,3), (4,5) -> i32x4_dot_i16x8 (pmaddwd)
                    let mut kx = 0usize;
                    while kx < 6 {
                        let (sx0, sx1) = if unclamped_x {
                            (x + kx, x + kx + 1)
                        } else {
                            ((x + kx).min(eff_w - 1), (x + kx + 1).min(eff_w - 1))
                        };
                        unsafe {
                            let iv0 = v128_load(row_p.add(sx0 * c) as *const v128);
                            let iv1 = v128_load(row_p.add(sx1 * c) as *const v128);
                            let wv0 = v128_load(w_row_p.add(kx * c) as *const v128);
                            let wv1 = v128_load(w_row_p.add((kx + 1) * c) as *const v128);

                            let il = i8x16_shuffle::<
                                0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23,
                            >(iv0, iv1);
                            let wl = i8x16_shuffle::<
                                0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23,
                            >(wv0, wv1);
                            acc0 = i32x4_add(
                                acc0,
                                i32x4_dot_i16x8(i16x8_extend_low_i8x16(il), i16x8_extend_low_i8x16(wl)),
                            );
                            acc1 = i32x4_add(
                                acc1,
                                i32x4_dot_i16x8(i16x8_extend_high_i8x16(il), i16x8_extend_high_i8x16(wl)),
                            );

                            let ih = i8x16_shuffle::<
                                8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31,
                            >(iv0, iv1);
                            let wh = i8x16_shuffle::<
                                8, 24, 9, 25, 10, 26, 11, 27, 12, 28, 13, 29, 14, 30, 15, 31,
                            >(wv0, wv1);
                            acc2 = i32x4_add(
                                acc2,
                                i32x4_dot_i16x8(i16x8_extend_low_i8x16(ih), i16x8_extend_low_i8x16(wh)),
                            );
                            acc3 = i32x4_add(
                                acc3,
                                i32x4_dot_i16x8(i16x8_extend_high_i8x16(ih), i16x8_extend_high_i8x16(wh)),
                            );
                        }
                        kx += 2;
                    }

                    // Tail tap kx = 6: i16x8_extmul (exact in signed i16)
                    let sx6 = if unclamped_x {
                        x + 6
                    } else {
                        (x + 6).min(eff_w - 1)
                    };
                    unsafe {
                        let iv = v128_load(row_p.add(sx6 * c) as *const v128);
                        let wv = v128_load(w_row_p.add(6 * c) as *const v128);
                        let p_lo = i16x8_extmul_low_i8x16(iv, wv);
                        let p_hi = i16x8_extmul_high_i8x16(iv, wv);
                        acc0 = i32x4_add(acc0, i32x4_extend_low_i16x8(p_lo));
                        acc1 = i32x4_add(acc1, i32x4_extend_high_i16x8(p_lo));
                        acc2 = i32x4_add(acc2, i32x4_extend_low_i16x8(p_hi));
                        acc3 = i32x4_add(acc3, i32x4_extend_high_i16x8(p_hi));
                    }
                }

                unsafe {
                    let op = out_row.add(x * c + ch);
                    v128_store(op as *mut v128, acc0);
                    v128_store(op.add(4) as *mut v128, acc1);
                    v128_store(op.add(8) as *mut v128, acc2);
                    v128_store(op.add(12) as *mut v128, acc3);
                }
            }
            ch += 16;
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
