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
    let (Some(mk), Some(nk), Some(mn)) = (m.checked_mul(k), n.checked_mul(k), m.checked_mul(n)) else {
        return;
    };
    assert!(a.len() >= mk && b.len() >= nk && c.len() >= mn);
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
    if h == 0 || strip_cols == 0 || c == 0 {
        return;
    }
    let Some(eff_w) = halo.checked_mul(2).and_then(|v| strip_cols.checked_add(v)) else {
        return;
    };
    let (Some(w_need), Some(out_need), Some(in_need)) = (
        c.checked_mul(49),
        h.checked_mul(strip_cols).and_then(|v| v.checked_mul(c)),
        h.checked_mul(eff_w).and_then(|v| v.checked_mul(c)),
    ) else {
        return;
    };
    if input.len() < in_need || weights.len() < w_need || output.len() < out_need {
        return;
    }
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
    let (Some(mk), Some(nk), Some(mn)) = (m.checked_mul(k), n.checked_mul(k), m.checked_mul(n)) else {
        return;
    };
    assert!(a.len() >= mk && b.len() >= nk && c.len() >= mn);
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
                // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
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
                    // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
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
                // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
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
    let (Some(eff_w), Some(w_need), Some(out_need)) = (
        halo.checked_mul(2).and_then(|v| strip_cols.checked_add(v)),
        c.checked_mul(49),
        h.checked_mul(strip_cols).and_then(|v| v.checked_mul(c)),
    ) else {
        return;
    };
    let Some(in_need) = h.checked_mul(eff_w).and_then(|v| v.checked_mul(c)) else {
        return;
    };
    assert!(input.len() >= in_need && weights.len() >= w_need && output.len() >= out_need);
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
            // SAFETY: entry asserts and clamped `sy` keep `in_ptr`/`w_ptr`/`out_ptr` offsets strictly within validated DWCONV7x7 slice bounds.
            sy_rows[ky] = unsafe { in_ptr.add(sy * row_stride) };
        }
        // SAFETY: entry asserts and clamped `sy` keep `in_ptr`/`w_ptr`/`out_ptr` offsets strictly within validated DWCONV7x7 slice bounds.
        let out_row = unsafe { out_ptr.add(y * out_row_stride) };

        let mut ch = 0usize;
        while ch < c {
            for x in 0..strip_cols {
                let mut acc0 = i32x4_splat(0);
                let mut acc1 = i32x4_splat(0);
                let mut acc2 = i32x4_splat(0);
                let mut acc3 = i32x4_splat(0);

                for ky in 0..7 {
                    // SAFETY: entry asserts and clamped `sy` keep `in_ptr`/`w_ptr`/`out_ptr` offsets strictly within validated DWCONV7x7 slice bounds.
                    let row_p = unsafe { sy_rows[ky].add(ch) };
                    // SAFETY: entry asserts and clamped `sy` keep `in_ptr`/`w_ptr`/`out_ptr` offsets strictly within validated DWCONV7x7 slice bounds.
                    let w_row_p = unsafe { w_ptr.add(ky * 7 * c + ch) };

                    // 3 adjacent kx pairs: (0,1), (2,3), (4,5) -> i32x4_dot_i16x8 (pmaddwd)
                    let mut kx = 0usize;
                    while kx < 6 {
                        let (sx0, sx1) = if unclamped_x {
                            (x + kx, x + kx + 1)
                        } else {
                            ((x + kx).min(eff_w - 1), (x + kx + 1).min(eff_w - 1))
                        };
                        // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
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
                    // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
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

                // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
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

/// Saturating INT8 residual add (scalar reference).
#[inline]
pub fn residual_add_sat_i8_scalar(a: &[i8], b: &[i8], out: &mut [i8]) {
    let n = a.len().min(b.len()).min(out.len());
    for i in 0..n {
        out[i] = a[i].saturating_add(b[i]);
    }
}

/// Saturating INT8 residual add (WASM SIMD128 `i8x16_add_sat`).
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[inline]
pub fn residual_add_sat_i8_simd128(a: &[i8], b: &[i8], out: &mut [i8]) {
    use core::arch::wasm32::*;
    let n = a.len().min(b.len()).min(out.len());
    let mut i = 0usize;
    while i + 16 <= n {
        // SAFETY: loop bounds and entry checks guarantee valid 16-byte/64-byte SIMD128 lane accesses within validated slices.
        unsafe {
            let va = v128_load(a.as_ptr().add(i) as *const v128);
            let vb = v128_load(b.as_ptr().add(i) as *const v128);
            let vr = i8x16_add_sat(va, vb);
            v128_store(out.as_mut_ptr().add(i) as *mut v128, vr);
        }
        i += 16;
    }
    while i < n {
        out[i] = a[i].saturating_add(b[i]);
        i += 1;
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[inline]
pub fn residual_add_sat_i8_simd128(a: &[i8], b: &[i8], out: &mut [i8]) {
    residual_add_sat_i8_scalar(a, b, out);
}

/// Deterministic integer piecewise GELU approximation (i32 -> i8).
/// Mirrors smooth GELU shape without floating point or libm:
///   - `x <= -192` => `0`
///   - `x >= 192`  => `(x >> shift)` saturated to `i8`
///   - otherwise   => `((x * (x + 192)) / 384) >> shift` saturated to `i8`
#[inline]
pub fn gelu_scalar_i32_to_i8(x: i32, shift: u32) -> i8 {
    let y = if x <= -192 {
        0
    } else if x >= 192 {
        x
    } else {
        (x * (x + 192)) / 384
    };
    let s = if shift >= 31 { y >> 31 } else { y >> shift };
    if s < -128 {
        -128
    } else if s > 127 {
        127
    } else {
        s as i8
    }
}

/// Zero-alloc per-token integer LayerNorm + GELU fusion (`c` channels per token).
/// Exact bit-for-bit scalar & WASM SIMD128 parity.
#[inline]
pub fn layernorm_gelu_i8_scalar(
    tokens: usize,
    c: usize,
    inp: &[i8],
    out: &mut [i8],
    shift: u32,
) {
    if tokens == 0 || c == 0 || c > (i32::MAX as usize) {
        return;
    }
    let Some(need) = tokens.checked_mul(c) else {
        return;
    };
    if inp.len() < need || out.len() < need {
        return;
    }
    let ci = c as i32;
    for t in 0..tokens {
        let row_in = &inp[t * c..(t + 1) * c];
        let row_out = &mut out[t * c..(t + 1) * c];
        let mut sum: i32 = 0;
        for &v in row_in {
            sum += v as i32;
        }
        let mean = sum / ci;
        let mut var_sum: i64 = 0;
        for &v in row_in {
            let d = (v as i32 - mean) as i64;
            var_sum += d * d;
        }
        let mut std_i = isqrt_u64((var_sum / ci as i64) as u64) as i32;
        if std_i < 1 {
            std_i = 1;
        }
        for i in 0..c {
            let norm = ((row_in[i] as i32 - mean) * 64) / std_i;
            row_out[i] = gelu_scalar_i32_to_i8(norm, shift);
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[inline]
pub fn layernorm_gelu_i8_simd128(
    tokens: usize,
    c: usize,
    inp: &[i8],
    out: &mut [i8],
    shift: u32,
) {
    use core::arch::wasm32::*;
    if tokens == 0 || c == 0 || c > (i32::MAX as usize) {
        return;
    }
    let Some(need) = tokens.checked_mul(c) else {
        return;
    };
    if inp.len() < need || out.len() < need {
        return;
    }
    let ci = c as i32;
    for t in 0..tokens {
        let row_in = &inp[t * c..(t + 1) * c];
        let row_out = &mut out[t * c..(t + 1) * c];

        // SIMD128 sum reduction across channels (exact i32)
        let mut sum_v = i32x4_splat(0);
        let mut i = 0usize;
        while i + 16 <= c {
            // SAFETY: loop guard guarantees 16 readable bytes remain in `row_in` for unaligned SIMD128 `v128_load`.
            let v = unsafe { v128_load(row_in.as_ptr().add(i) as *const v128) };
            let lo = i16x8_extend_low_i8x16(v);
            let hi = i16x8_extend_high_i8x16(v);
            sum_v = i32x4_add(sum_v, i32x4_extend_low_i16x8(lo));
            sum_v = i32x4_add(sum_v, i32x4_extend_high_i16x8(lo));
            sum_v = i32x4_add(sum_v, i32x4_extend_low_i16x8(hi));
            sum_v = i32x4_add(sum_v, i32x4_extend_high_i16x8(hi));
            i += 16;
        }
        let mut sum: i32 = i32x4_extract_lane::<0>(sum_v)
            + i32x4_extract_lane::<1>(sum_v)
            + i32x4_extract_lane::<2>(sum_v)
            + i32x4_extract_lane::<3>(sum_v);
        while i < c {
            sum += row_in[i] as i32;
            i += 1;
        }
        let mean = sum / ci;

        let mut var_sum: i64 = 0;
        let mean_v = i32x4_splat(mean);
        let mut j = 0usize;
        while j + 16 <= c {
            // SAFETY: loop guard guarantees 16 readable bytes remain in `row_in` for unaligned SIMD128 `v128_load`.
            let v = unsafe { v128_load(row_in.as_ptr().add(j) as *const v128) };
            let lo = i16x8_extend_low_i8x16(v);
            let hi = i16x8_extend_high_i8x16(v);
            let d0 = i32x4_sub(i32x4_extend_low_i16x8(lo), mean_v);
            let d1 = i32x4_sub(i32x4_extend_high_i16x8(lo), mean_v);
            let d2 = i32x4_sub(i32x4_extend_low_i16x8(hi), mean_v);
            let d3 = i32x4_sub(i32x4_extend_high_i16x8(hi), mean_v);
            let s0 = i32x4_add(i32x4_mul(d0, d0), i32x4_mul(d1, d1));
            let s1 = i32x4_add(i32x4_mul(d2, d2), i32x4_mul(d3, d3));
            let st = i32x4_add(s0, s1);
            var_sum += i32x4_extract_lane::<0>(st) as i64
                + i32x4_extract_lane::<1>(st) as i64
                + i32x4_extract_lane::<2>(st) as i64
                + i32x4_extract_lane::<3>(st) as i64;
            j += 16;
        }
        while j < c {
            let d = (row_in[j] as i32 - mean) as i64;
            var_sum += d * d;
            j += 1;
        }
        let mut std_i = isqrt_u64((var_sum / ci as i64) as u64) as i32;
        if std_i < 1 {
            std_i = 1;
        }
        for k in 0..c {
            let norm = ((row_in[k] as i32 - mean) * 64) / std_i;
            row_out[k] = gelu_scalar_i32_to_i8(norm, shift);
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[inline]
pub fn layernorm_gelu_i8_simd128(
    tokens: usize,
    c: usize,
    inp: &[i8],
    out: &mut [i8],
    shift: u32,
) {
    layernorm_gelu_i8_scalar(tokens, c, inp, out, shift);
}

#[inline]
fn isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) >> 1;
    while y < x {
        x = y;
        y = (x + n / x) >> 1;
    }
    x
}

/// Checksum sink for INT8 outputs preventing dead-code elimination.
#[inline]
pub fn checksum_i8(buf: &[i8]) -> i64 {
    let mut s: i64 = 0;
    for &v in buf {
        s = s.wrapping_add(v as i64);
    }
    s
}

/// Deterministic integer requantization (i32 -> i8) with shift-guard.
#[inline]
pub fn requant_i32_to_i8_shift(acc: i32, shift: u32) -> i8 {
    let s = if shift >= 31 { acc >> 31 } else { acc >> shift };
    if s < -128 {
        -128
    } else if s > 127 {
        127
    } else {
        s as i8
    }
}

/// Safe GELU wrapper that clamps i32 accumulators to [-40_000, 40_000]
/// before `x * (x + 192)` to prevent i32 overflow, and guards `shift >= 31`.
#[inline]
pub fn gelu_safe_i32_to_i8(acc: i32, pre_shift: u32, post_shift: u32) -> i8 {
    let x = if pre_shift >= 31 { acc >> 31 } else { acc >> pre_shift };
    let clamped = if x < -40_000 {
        -40_000
    } else if x > 40_000 {
        40_000
    } else {
        x
    };
    let sh = if post_shift >= 31 { 31 } else { post_shift };
    gelu_scalar_i32_to_i8(clamped, sh)
}

/// Per-token integer LayerNorm without GELU (standard ConvNeXt order: DW -> LN -> PW1 -> GELU -> PW2).
#[inline]
pub fn layernorm_i8_scalar(tokens: usize, c: usize, inp: &[i8], out: &mut [i8], shift: u32) {
    if tokens == 0 || c == 0 || c > (i32::MAX as usize) {
        return;
    }
    let Some(need) = tokens.checked_mul(c) else {
        return;
    };
    if inp.len() < need || out.len() < need {
        return;
    }
    let ci = c as i32;
    let sh = if shift >= 31 { 31 } else { shift };
    for t in 0..tokens {
        let row_in = &inp[t * c..(t + 1) * c];
        let row_out = &mut out[t * c..(t + 1) * c];
        let mut sum: i32 = 0;
        for &v in row_in {
            sum += v as i32;
        }
        let mean = sum / ci;
        let mut var_sum: i64 = 0;
        for &v in row_in {
            let d = (v as i32 - mean) as i64;
            var_sum += d * d;
        }
        let mut std_i = isqrt_u64((var_sum / ci as i64) as u64) as i32;
        if std_i < 1 {
            std_i = 1;
        }
        for i in 0..c {
            let norm = ((row_in[i] as i32 - mean) * 64) / std_i;
            row_out[i] = requant_i32_to_i8_shift(norm, sh);
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[inline]
pub fn layernorm_i8_simd128(tokens: usize, c: usize, inp: &[i8], out: &mut [i8], shift: u32) {
    use core::arch::wasm32::*;
    if tokens == 0 || c == 0 || c > (i32::MAX as usize) {
        return;
    }
    let Some(need) = tokens.checked_mul(c) else {
        return;
    };
    if inp.len() < need || out.len() < need {
        return;
    }
    let ci = c as i32;
    let sh = if shift >= 31 { 31 } else { shift };
    for t in 0..tokens {
        let row_in = &inp[t * c..(t + 1) * c];
        let row_out = &mut out[t * c..(t + 1) * c];

        let mut sum_v = i32x4_splat(0);
        let mut i = 0usize;
        while i + 16 <= c {
            // SAFETY: loop guard guarantees 16 readable bytes remain in `row_in` for unaligned SIMD128 `v128_load`.
            let v = unsafe { v128_load(row_in.as_ptr().add(i) as *const v128) };
            let lo = i16x8_extend_low_i8x16(v);
            let hi = i16x8_extend_high_i8x16(v);
            sum_v = i32x4_add(sum_v, i32x4_extend_low_i16x8(lo));
            sum_v = i32x4_add(sum_v, i32x4_extend_high_i16x8(lo));
            sum_v = i32x4_add(sum_v, i32x4_extend_low_i16x8(hi));
            sum_v = i32x4_add(sum_v, i32x4_extend_high_i16x8(hi));
            i += 16;
        }
        let mut sum: i32 = i32x4_extract_lane::<0>(sum_v)
            + i32x4_extract_lane::<1>(sum_v)
            + i32x4_extract_lane::<2>(sum_v)
            + i32x4_extract_lane::<3>(sum_v);
        while i < c {
            sum += row_in[i] as i32;
            i += 1;
        }
        let mean = sum / ci;

        let mut var_sum: i64 = 0;
        let mean_v = i32x4_splat(mean);
        let mut j = 0usize;
        while j + 16 <= c {
            // SAFETY: loop guard guarantees 16 readable bytes remain in `row_in` for unaligned SIMD128 `v128_load`.
            let v = unsafe { v128_load(row_in.as_ptr().add(j) as *const v128) };
            let lo = i16x8_extend_low_i8x16(v);
            let hi = i16x8_extend_high_i8x16(v);
            let d0 = i32x4_sub(i32x4_extend_low_i16x8(lo), mean_v);
            let d1 = i32x4_sub(i32x4_extend_high_i16x8(lo), mean_v);
            let d2 = i32x4_sub(i32x4_extend_low_i16x8(hi), mean_v);
            let d3 = i32x4_sub(i32x4_extend_high_i16x8(hi), mean_v);
            let s0 = i32x4_add(i32x4_mul(d0, d0), i32x4_mul(d1, d1));
            let s1 = i32x4_add(i32x4_mul(d2, d2), i32x4_mul(d3, d3));
            let st = i32x4_add(s0, s1);
            var_sum += i32x4_extract_lane::<0>(st) as i64
                + i32x4_extract_lane::<1>(st) as i64
                + i32x4_extract_lane::<2>(st) as i64
                + i32x4_extract_lane::<3>(st) as i64;
            j += 16;
        }
        while j < c {
            let d = (row_in[j] as i32 - mean) as i64;
            var_sum += d * d;
            j += 1;
        }
        let mut std_i = isqrt_u64((var_sum / ci as i64) as u64) as i32;
        if std_i < 1 {
            std_i = 1;
        }
        for k in 0..c {
            let norm = ((row_in[k] as i32 - mean) * 64) / std_i;
            row_out[k] = requant_i32_to_i8_shift(norm, sh);
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[inline]
pub fn layernorm_i8_simd128(tokens: usize, c: usize, inp: &[i8], out: &mut [i8], shift: u32) {
    layernorm_i8_scalar(tokens, c, inp, out, shift);
}

#[inline]
const fn align_up_16(x: usize) -> usize {
    (x + 15) & !15
}

#[inline]
fn align_up_16_checked(x: usize) -> Option<usize> {
    x.checked_add(15).map(|v| v & !15)
}

/// Checked scratch arena byte computation for one tiled `ConvNeXtBlock`.
/// Returns `None` on any `usize` overflow instead of wrapping or panicking.
#[inline]
pub fn convnext_block_arena_bytes_checked(
    h: usize,
    strip_cols: usize,
    c: usize,
    mid_c: usize,
    m_tile: usize,
) -> Option<usize> {
    let tokens = h.checked_mul(strip_cols)?;
    let c4 = c.checked_mul(4)?;
    let pw1_cap = if mid_c > c4 { mid_c } else { c4 };
    let tile_cols = if mid_c > c { mid_c } else { c };
    let ping_b = align_up_16_checked(tokens.checked_mul(c)?)?;
    let pw1_buf = align_up_16_checked(tokens.checked_mul(pw1_cap)?)?;
    let tile_i32 = align_up_16_checked(m_tile.checked_mul(tile_cols)?.checked_mul(4)?)?;
    ping_b.checked_add(pw1_buf)?.checked_add(tile_i32)
}

/// Exact scratch arena bytes required for one tiled `ConvNeXtBlock`
/// (`DWConv7x7 -> LayerNorm -> PW1 GEMM + GELU -> PW2 GEMM -> ResidualAdd`)
/// with arbitrary 16-aligned expansion width `mid_c` (e.g. `3*c` for Tier-2a
/// or `4*c` for OMR-64M).
#[inline]
pub const fn convnext_block_arena_bytes_ex(
    h: usize,
    strip_cols: usize,
    c: usize,
    mid_c: usize,
    m_tile: usize,
) -> usize {
    let tokens = h * strip_cols;
    let c4 = 4 * c;
    let pw1_cap = if mid_c > c4 { mid_c } else { c4 };
    let tile_cols = if mid_c > c { mid_c } else { c };
    let ping_b = align_up_16(tokens * c);
    let pw1_buf = align_up_16(tokens * pw1_cap); // >= tokens * c * 4 bytes (also holds dw_i32)
    let tile_i32 = align_up_16(m_tile * tile_cols * 4);
    ping_b + pw1_buf + tile_i32
}

/// Backward-compatible arena sizing for standard `4*c` expansion `ConvNeXtBlock`.
#[inline]
pub const fn convnext_block_arena_bytes(h: usize, strip_cols: usize, c: usize, m_tile: usize) -> usize {
    convnext_block_arena_bytes_ex(h, strip_cols, c, 4 * c, m_tile)
}

#[inline]
fn convnext_block_i8_impl(
    use_simd: bool,
    h: usize,
    strip_cols: usize,
    c: usize,
    mid_c: usize,
    halo: usize,
    m_tile: usize,
    input: &[i8],
    dw_w: &[i8],
    pw1_w: &[i8],
    pw2_w: &[i8],
    out: &mut [i8],
    arena: &mut [u8],
    dw_shift: u32,
    ln_shift: u32,
    pw1_shift: u32,
    pw2_shift: u32,
) -> i32 {
    if h == 0 || strip_cols == 0 || c == 0 || mid_c == 0 || m_tile == 0 || (c % 16) != 0 || (mid_c % 16) != 0 {
        return -1;
    }
    let Some(eff_w) = halo.checked_mul(2).and_then(|v| strip_cols.checked_add(v)) else {
        return -1;
    };
    let Some(tokens) = h.checked_mul(strip_cols) else {
        return -1;
    };
    let (Some(in_need), Some(dw_need), Some(pw_need), Some(out_need)) = (
        h.checked_mul(eff_w).and_then(|v| v.checked_mul(c)),
        c.checked_mul(49),
        mid_c.checked_mul(c),
        tokens.checked_mul(c),
    ) else {
        return -1;
    };
    let Some(req) = convnext_block_arena_bytes_checked(h, strip_cols, c, mid_c, m_tile) else {
        return -1;
    };
    let Some(pw1_elems) = tokens.checked_mul(mid_c) else {
        return -1;
    };
    if arena.len() < req
        || (arena.as_ptr() as usize) % 16 != 0
        || input.len() < in_need
        || dw_w.len() < dw_need
        || pw1_w.len() < pw_need
        || pw2_w.len() < pw_need
        || out.len() < out_need
    {
        return -2;
    }

    let c4 = 4 * c;
    let pw1_cap = if mid_c > c4 { mid_c } else { c4 };
    let tile_cols = if mid_c > c { mid_c } else { c };
    let ping_b_bytes = align_up_16(tokens * c);
    let pw1_bytes = align_up_16(tokens * pw1_cap);
    let (ping_b_raw, rest) = arena.split_at_mut(ping_b_bytes);
    let (pw1_raw, tile_raw) = rest.split_at_mut(pw1_bytes);

    let ping_b: &mut [i8] = match crate::slice_cast::bytes_as_i8_mut(ping_b_raw, tokens * c) {
        Some(s) => s,
        None => return -1,
    };
    let tile_i32: &mut [i32] = match crate::slice_cast::bytes_as_i32_mut(tile_raw, m_tile * tile_cols) {
        Some(s) => s,
        None => return -1,
    };

    // Step 1: DWConv7x7 (i8 -> i32 into pw1_raw)
    {
        let dw_i32: &mut [i32] = match crate::slice_cast::bytes_as_i32_mut(pw1_raw, tokens * c) {
            Some(s) => s,
            None => return -1,
        };
        if use_simd {
            dwconv7x7_i8_simd128(h, strip_cols, c, halo, input, dw_w, dw_i32);
        } else {
            dwconv7x7_i8_scalar(h, strip_cols, c, halo, input, dw_w, dw_i32);
        }
        // Step 2a: Requantize dw_i32 -> ping_b (i8) before pw1_raw is reused
        for i in 0..(tokens * c) {
            ping_b[i] = requant_i32_to_i8_shift(dw_i32[i], dw_shift);
        }
    }

    // Step 2b: Per-token LayerNorm (ping_b -> out -> ping_b)
    if use_simd {
        layernorm_i8_simd128(tokens, c, ping_b, out, ln_shift);
    } else {
        layernorm_i8_scalar(tokens, c, ping_b, out, ln_shift);
    }
    ping_b.copy_from_slice(&out[..tokens * c]);

    // Step 3: Tiled PW1 GEMM ([tokens, c] * [mid_c, c]^T -> [tokens, mid_c]) + GELU into pw1_i8
    let pw1_i8: &mut [i8] = match crate::slice_cast::bytes_as_i8_mut(pw1_raw, pw1_elems) {
        Some(s) => s,
        None => return -1,
    };
    let mut t0 = 0usize;
    while t0 < tokens {
        let m_cur = (tokens - t0).min(m_tile);
        let a_slice = &ping_b[t0 * c..(t0 + m_cur) * c];
        let c_slice = &mut tile_i32[..m_cur * mid_c];
        if use_simd {
            gemm_i8_simd128(m_cur, mid_c, c, a_slice, pw1_w, c_slice);
        } else {
            gemm_i8_scalar(m_cur, mid_c, c, a_slice, pw1_w, c_slice);
        }
        let dst = &mut pw1_i8[t0 * mid_c..(t0 + m_cur) * mid_c];
        for i in 0..(m_cur * mid_c) {
            dst[i] = gelu_safe_i32_to_i8(c_slice[i], pw1_shift, 0);
        }
        t0 += m_cur;
    }

    // Step 4: Tiled PW2 GEMM ([tokens, mid_c] * [c, mid_c]^T -> [tokens, c]) + requant into ping_b
    t0 = 0;
    while t0 < tokens {
        let m_cur = (tokens - t0).min(m_tile);
        let a_slice = &pw1_i8[t0 * mid_c..(t0 + m_cur) * mid_c];
        let c_slice = &mut tile_i32[..m_cur * c];
        if use_simd {
            gemm_i8_simd128(m_cur, c, mid_c, a_slice, pw2_w, c_slice);
        } else {
            gemm_i8_scalar(m_cur, c, mid_c, a_slice, pw2_w, c_slice);
        }
        let dst = &mut ping_b[t0 * c..(t0 + m_cur) * c];
        for i in 0..(m_cur * c) {
            dst[i] = requant_i32_to_i8_shift(c_slice[i], pw2_shift);
        }
        t0 += m_cur;
    }

    // Step 5: Row-sliced saturating ResidualAdd (skipping halo columns of input)
    for y in 0..h {
        let a_off = (y * eff_w + halo) * c;
        let b_off = y * strip_cols * c;
        let a_row = &input[a_off..a_off + strip_cols * c];
        let b_row = &ping_b[b_off..b_off + strip_cols * c];
        let o_row = &mut out[b_off..b_off + strip_cols * c];
        if use_simd {
            residual_add_sat_i8_simd128(a_row, b_row, o_row);
        } else {
            residual_add_sat_i8_scalar(a_row, b_row, o_row);
        }
    }
    0
}

#[inline]
pub fn convnext_block_i8_ex_scalar(
    h: usize,
    strip_cols: usize,
    c: usize,
    mid_c: usize,
    halo: usize,
    m_tile: usize,
    input: &[i8],
    dw_w: &[i8],
    pw1_w: &[i8],
    pw2_w: &[i8],
    out: &mut [i8],
    arena: &mut [u8],
    dw_shift: u32,
    ln_shift: u32,
    pw1_shift: u32,
    pw2_shift: u32,
) -> i32 {
    convnext_block_i8_impl(
        false, h, strip_cols, c, mid_c, halo, m_tile, input, dw_w, pw1_w, pw2_w, out, arena,
        dw_shift, ln_shift, pw1_shift, pw2_shift,
    )
}

#[inline]
pub fn convnext_block_i8_ex_simd128(
    h: usize,
    strip_cols: usize,
    c: usize,
    mid_c: usize,
    halo: usize,
    m_tile: usize,
    input: &[i8],
    dw_w: &[i8],
    pw1_w: &[i8],
    pw2_w: &[i8],
    out: &mut [i8],
    arena: &mut [u8],
    dw_shift: u32,
    ln_shift: u32,
    pw1_shift: u32,
    pw2_shift: u32,
) -> i32 {
    convnext_block_i8_impl(
        true, h, strip_cols, c, mid_c, halo, m_tile, input, dw_w, pw1_w, pw2_w, out, arena,
        dw_shift, ln_shift, pw1_shift, pw2_shift,
    )
}

#[inline]
pub fn convnext_block_i8_scalar(
    h: usize,
    strip_cols: usize,
    c: usize,
    halo: usize,
    m_tile: usize,
    input: &[i8],
    dw_w: &[i8],
    pw1_w: &[i8],
    pw2_w: &[i8],
    out: &mut [i8],
    arena: &mut [u8],
    dw_shift: u32,
    ln_shift: u32,
    pw1_shift: u32,
    pw2_shift: u32,
) -> i32 {
    convnext_block_i8_ex_scalar(
        h, strip_cols, c, 4 * c, halo, m_tile, input, dw_w, pw1_w, pw2_w, out, arena,
        dw_shift, ln_shift, pw1_shift, pw2_shift,
    )
}

#[inline]
pub fn convnext_block_i8_simd128(
    h: usize,
    strip_cols: usize,
    c: usize,
    halo: usize,
    m_tile: usize,
    input: &[i8],
    dw_w: &[i8],
    pw1_w: &[i8],
    pw2_w: &[i8],
    out: &mut [i8],
    arena: &mut [u8],
    dw_shift: u32,
    ln_shift: u32,
    pw1_shift: u32,
    pw2_shift: u32,
) -> i32 {
    convnext_block_i8_ex_simd128(
        h, strip_cols, c, 4 * c, halo, m_tile, input, dw_w, pw1_w, pw2_w, out, arena,
        dw_shift, ln_shift, pw1_shift, pw2_shift,
    )
}


// ============================================================================
// Urtext Studio OMR v2 — Tree-Routed Partial-Chunk Kernels (no_std + SIMD128)
// ============================================================================

/// Fast `#![no_std]` expf approximation (range reduction + degree-5 minimax polynomial,
/// max relative error < 1e-5 for x in [-40, 0]; used strictly on shifted logits `x - max_x <= 0`).
#[inline]
fn fast_exp_neg_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= -88.0 {
        return 0.0;
    }
    if x >= 0.0 {
        return 1.0;
    }
    // x = k * ln(2) + r, with r in [-ln(2)/2, ln(2)/2]
    const INV_LN2: f32 = 1.4426950408889634;
    const LN2: f32 = 0.6931471805599453;
    let kf = (x * INV_LN2) - 0.5;
    let k = kf as i32;
    let r = x - (k as f32) * LN2;
    let p = 1.0 + r * (1.0 + r * (0.5 + r * (0.16666667 + r * (0.041666668 + r * 0.008333334))));
    let exp_bits = ((k + 127).clamp(0, 255) as u32) << 23;
    p * f32::from_bits(exp_bits)
}

/// Exact `#![no_std]` parity with Python `tier2a_model.resolve_c_clef_line()` and
/// JS `omr_wasm_bridge.mjs:resolveCClefLine()`.
/// Returns `Some((line_idx_1_to_5, residual_sp, is_ambiguous))` or `None` on non-finite inputs.
#[inline]
pub fn resolve_c_clef_line_f32(
    y_notch: f32,
    staff_y_lines: &[f32; 5],
    ambiguity_threshold_sp: f32,
) -> Option<(u8, f32, bool)> {
    if !y_notch.is_finite() || !ambiguity_threshold_sp.is_finite() || ambiguity_threshold_sp < 0.0 {
        return None;
    }
    let mut y_min = f32::INFINITY;
    let mut y_max = f32::NEG_INFINITY;
    let mut i = 0usize;
    while i < 5 {
        let v = staff_y_lines[i];
        if !v.is_finite() {
            return None;
        }
        if v < y_min {
            y_min = v;
        }
        if v > y_max {
            y_max = v;
        }
        i += 1;
    }
    let sp = ((y_max - y_min) * 0.25).max(1e-6);
    let raw_line = 1.0 + (y_max - y_notch) / sp;
    let rounded = if raw_line >= 0.0 {
        (raw_line + 0.5) as i32
    } else {
        (raw_line - 0.5) as i32
    };
    let line_idx = rounded.clamp(1, 5) as u8;
    let diff = raw_line - (line_idx as f32);
    let residual_sp = if diff < 0.0 { -diff } else { diff };
    Some((line_idx, residual_sp, residual_sp > ambiguity_threshold_sp))
}

/// Cycle-2 FiLM Top-Down Modulator (scalar): `out[b, d] = feat[b, d] * gamma[d] + beta[d]`.
#[inline]
pub fn film_modulate_f32_scalar(
    batch: usize,
    dim: usize,
    feat: &[f32],
    gamma: &[f32],
    beta: &[f32],
    out: &mut [f32],
) -> i32 {
    if batch == 0 || dim == 0 {
        return 0;
    }
    let Some(total) = batch.checked_mul(dim) else {
        return -1;
    };
    if feat.len() < total || out.len() < total || gamma.len() < dim || beta.len() < dim {
        return -1;
    }
    let mut b = 0usize;
    while b < batch {
        let row = b * dim;
        let mut d = 0usize;
        while d < dim {
            out[row + d] = feat[row + d] * gamma[d] + beta[d];
            d += 1;
        }
        b += 1;
    }
    0
}

/// Cycle-2 FiLM Top-Down Modulator (WASM SIMD128 `f32x4_mul` + `f32x4_add` with scalar tail).
#[inline]
pub fn film_modulate_f32_simd128(
    batch: usize,
    dim: usize,
    feat: &[f32],
    gamma: &[f32],
    beta: &[f32],
    out: &mut [f32],
) -> i32 {
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        use core::arch::wasm32::{f32x4_add, f32x4_mul, v128, v128_load, v128_store};
        if batch == 0 || dim == 0 {
            return 0;
        }
        let Some(total) = batch.checked_mul(dim) else {
            return -1;
        };
        if feat.len() < total || out.len() < total || gamma.len() < dim || beta.len() < dim {
            return -1;
        }
        let vec_end = dim & !3usize;
        let mut b = 0usize;
        while b < batch {
            let row = b * dim;
            let mut d = 0usize;
            while d < vec_end {
                unsafe {
                    let vf = v128_load(feat.as_ptr().add(row + d) as *const v128);
                    let vg = v128_load(gamma.as_ptr().add(d) as *const v128);
                    let vb = v128_load(beta.as_ptr().add(d) as *const v128);
                    let vr = f32x4_add(f32x4_mul(vf, vg), vb);
                    v128_store(out.as_mut_ptr().add(row + d) as *mut v128, vr);
                }
                d += 4;
            }
            while d < dim {
                out[row + d] = feat[row + d] * gamma[d] + beta[d];
                d += 1;
            }
            b += 1;
        }
        0
    }
    #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
    {
        film_modulate_f32_scalar(batch, dim, feat, gamma, beta, out)
    }
}

/// Zero-alloc `#![no_std]` Cycle-2 selective re-query margin selector.
/// Computes per-leaf softmax top1-top2 margin across `num_classes` (2..=64), selects leaves
/// with `margin < tau_margin` in ascending margin order (most uncertain first), capped at
/// `max_k.min(out_indices.len())`, and returns the selected count.
pub fn select_requery_leaves_f32(
    n_leaves: usize,
    num_classes: usize,
    logits: &[f32],
    tau_margin: f32,
    max_k: usize,
    out_indices: &mut [u32],
) -> i32 {
    if num_classes < 2 || num_classes > 64 || !tau_margin.is_finite() {
        return -1;
    }
    let Some(total) = n_leaves.checked_mul(num_classes) else {
        return -1;
    };
    if logits.len() < total {
        return -1;
    }
    let cap = max_k.min(out_indices.len()).min(64);
    if n_leaves == 0 || cap == 0 {
        return 0;
    }

    let mut sel_margins = [f32::INFINITY; 64];
    let mut sel_count: usize = 0;

    let mut i = 0usize;
    while i < n_leaves {
        let base = i * num_classes;
        let mut max_l = f32::NEG_INFINITY;
        let mut c = 0usize;
        while c < num_classes {
            let v = logits[base + c];
            if v > max_l {
                max_l = v;
            }
            c += 1;
        }
        let mut sum_e = 0.0f32;
        let mut top1 = 0.0f32;
        let mut top2 = 0.0f32;
        c = 0;
        while c < num_classes {
            let e = fast_exp_neg_f32(logits[base + c] - max_l);
            sum_e += e;
            if e >= top1 {
                top2 = top1;
                top1 = e;
            } else if e > top2 {
                top2 = e;
            }
            c += 1;
        }
        let margin = if sum_e > 1e-12 {
            (top1 - top2) / sum_e
        } else {
            0.0
        };
        if margin < tau_margin {
            // Sorted insertion into top-cap lowest-margin array
            let mut pos = sel_count;
            if sel_count < cap {
                sel_count += 1;
            } else if margin >= sel_margins[cap - 1] {
                i += 1;
                continue;
            } else {
                pos = cap - 1;
            }
            while pos > 0 && margin < sel_margins[pos - 1] {
                sel_margins[pos] = sel_margins[pos - 1];
                out_indices[pos] = out_indices[pos - 1];
                pos -= 1;
            }
            sel_margins[pos] = margin;
            out_indices[pos] = i as u32;
        }
        i += 1;
    }
    sel_count as i32
}

/// Zero-alloc `#![no_std]` L1 CTC greedy text/lyric decoder (`SCORE_TEXT_VOCAB_192`, blank = 0).
/// For each timestep `t in 0..timesteps`, takes `argmax` over `0..vocab_size`, collapses
/// consecutive identical tokens, drops blank (`0`), and writes emitted `u16` token IDs
/// into `out_tokens`. Returns the emitted count (`>= 0`) or `-1` on invalid arguments.
pub fn ctc_greedy_decode_f32(
    timesteps: usize,
    vocab_size: usize,
    logits: &[f32],
    out_tokens: &mut [u16],
) -> i32 {
    if vocab_size < 2 || vocab_size > 1024 {
        return -1;
    }
    let Some(total) = timesteps.checked_mul(vocab_size) else {
        return -1;
    };
    if logits.len() < total {
        return -1;
    }
    let mut emitted: usize = 0;
    let mut prev_tok: u32 = 0; // blank
    let mut t = 0usize;
    while t < timesteps {
        let base = t * vocab_size;
        let mut best_idx: u32 = 0;
        let mut best_val = f32::NEG_INFINITY;
        let mut v = 0usize;
        while v < vocab_size {
            let val = logits[base + v];
            if val > best_val {
                best_val = val;
                best_idx = v as u32;
            }
            v += 1;
        }
        if best_idx != prev_tok {
            if best_idx != 0 && emitted < out_tokens.len() {
                out_tokens[emitted] = best_idx as u16;
                emitted += 1;
            }
            prev_tok = best_idx;
        }
        t += 1;
    }
    emitted as i32
}

/// Zero-alloc `#![no_std]` L0 8x8 block blank-pruning kernel (white=255, dark ink < `ink_thresh_u8`).
/// Computes a `(h/8) x (w/8)` binary active-cell mask (`1` = active, `0` = blank) and returns
/// the number of active cells (`>= 0`), or `-1` on invalid arguments / undersized buffers.
pub fn l0_blank_prune_u8(
    h: usize,
    w: usize,
    page: &[u8],
    ink_thresh_u8: u8,
    min_ink_pixels: u32,
    out_mask: &mut [u8],
) -> i32 {
    if h < 8 || w < 8 {
        return -1;
    }
    let Some(page_len) = h.checked_mul(w) else {
        return -1;
    };
    let grid_h = h / 8;
    let grid_w = w / 8;
    let Some(grid_len) = grid_h.checked_mul(grid_w) else {
        return -1;
    };
    if page.len() < page_len || out_mask.len() < grid_len {
        return -1;
    }
    let req = if min_ink_pixels == 0 { 1 } else { min_ink_pixels };
    let mut active_cells: usize = 0;
    let mut gy = 0usize;
    while gy < grid_h {
        let y0 = gy * 8;
        let mut gx = 0usize;
        while gx < grid_w {
            let x0 = gx * 8;
            let mut ink_count: u32 = 0;
            let mut dy = 0usize;
            while dy < 8 {
                let row_off = (y0 + dy) * w + x0;
                let mut dx = 0usize;
                while dx < 8 {
                    if page[row_off + dx] < ink_thresh_u8 {
                        ink_count += 1;
                    }
                    dx += 1;
                }
                if ink_count >= req {
                    break;
                }
                dy += 1;
            }
            let active = if ink_count >= req { 1u8 } else { 0u8 };
            out_mask[gy * grid_w + gx] = active;
            if active != 0 {
                active_cells += 1;
            }
            gx += 1;
        }
        gy += 1;
    }
    active_cells as i32
}

/// Zero-alloc `#![no_std]` L1 fixed-tile extractor (`tile_size x tile_size`, typically 64x64).
/// `origins_xy` stores interleaved `[x0, y0, x1, y1, ...]` top-left coordinates (may be negative
/// or extend past page edges; out-of-bounds pixels are filled with `pad_val`, e.g. `255` white).
/// Returns `num_tiles as i32` on success, or `-1` on invalid arguments / undersized buffers.
pub fn l1_tile_extract_u8(
    h: usize,
    w: usize,
    page: &[u8],
    num_tiles: usize,
    origins_xy: &[i32],
    tile_size: usize,
    pad_val: u8,
    out_tiles: &mut [u8],
) -> i32 {
    if h == 0 || w == 0 || tile_size == 0 || tile_size > 256 {
        return -1;
    }
    if num_tiles == 0 {
        return 0;
    }
    let Some(page_len) = h.checked_mul(w) else {
        return -1;
    };
    let Some(origins_len) = num_tiles.checked_mul(2) else {
        return -1;
    };
    let Some(tile_area) = tile_size.checked_mul(tile_size) else {
        return -1;
    };
    let Some(out_len) = num_tiles.checked_mul(tile_area) else {
        return -1;
    };
    if page.len() < page_len || origins_xy.len() < origins_len || out_tiles.len() < out_len {
        return -1;
    }
    let hi = h as i64;
    let wi = w as i64;
    let mut ti = 0usize;
    while ti < num_tiles {
        let x0 = origins_xy[ti * 2] as i64;
        let y0 = origins_xy[ti * 2 + 1] as i64;
        let dst_base = ti * tile_area;
        let mut dy = 0usize;
        while dy < tile_size {
            let sy = y0 + (dy as i64);
            let dst_row = dst_base + dy * tile_size;
            if sy < 0 || sy >= hi {
                let mut dx = 0usize;
                while dx < tile_size {
                    out_tiles[dst_row + dx] = pad_val;
                    dx += 1;
                }
            } else {
                let src_row = (sy as usize) * w;
                let mut dx = 0usize;
                while dx < tile_size {
                    let sx = x0 + (dx as i64);
                    out_tiles[dst_row + dx] = if sx < 0 || sx >= wi {
                        pad_val
                    } else {
                        page[src_row + (sx as usize)]
                    };
                    dx += 1;
                }
            }
            dy += 1;
        }
        ti += 1;
    }
    num_tiles as i32
}


/// In-place 64-element orthogonal Fast Walsh-Hadamard Transform (MPBD v5.0).
/// Rejects non-finite inputs (`-2`) before mutating the buffer.
/// Scales by `0.5` every 2 butterfly stages (`0.5^3 = 0.125 = 1/sqrt(64)`) to prevent
/// intermediate FP32 overflow, and uses WASM SIMD128 `f32x4` butterflies for `step >= 4`.
/// Exact self-inverse: applying twice restores the input (within FP32 rounding).
pub fn fwht64_f32_inplace(buf: &mut [f32]) -> i32 {
    let n = buf.len();
    if n == 0 || (n & 63) != 0 {
        return -1;
    }
    // Fail-closed finiteness check before mutating any element
    let mut chk = 0usize;
    while chk < n {
        if !buf[chk].is_finite() {
            return -2;
        }
        chk += 1;
    }

    let mut base = 0usize;
    while base < n {
        // Stage 1 (step = 1)
        let mut i = 0usize;
        while i < 64 {
            let ia = base + i;
            let ib = ia + 1;
            let a = buf[ia];
            let b = buf[ib];
            buf[ia] = a + b;
            buf[ib] = a - b;
            i += 2;
        }
        // Stage 2 (step = 2) + scale by 0.5
        i = 0;
        while i < 64 {
            let mut j = 0usize;
            while j < 2 {
                let ia = base + i + j;
                let ib = ia + 2;
                let a = buf[ia];
                let b = buf[ib];
                buf[ia] = (a + b) * 0.5f32;
                buf[ib] = (a - b) * 0.5f32;
                j += 1;
            }
            i += 4;
        }
        // Stages 3..6 (step = 4, 8, 16, 32), scaling by 0.5 on step == 8 and step == 32
        let mut step = 4usize;
        while step < 64 {
            let stride = step << 1;
            let do_scale = step == 8 || step == 32;
            #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
            {
                use core::arch::wasm32::*;
                let vhalf = f32x4_splat(0.5f32);
                let mut i2 = 0usize;
                while i2 < 64 {
                    let mut j = 0usize;
                    while j < step {
                        let ia = base + i2 + j;
                        let ib = ia + step;
                        // SAFETY: ia + 4 <= base + 64 <= n and ib + 4 <= base + 64 <= n.
                        let va = unsafe { v128_load(buf.as_ptr().add(ia) as *const v128) };
                        let vb = unsafe { v128_load(buf.as_ptr().add(ib) as *const v128) };
                        let mut sum = f32x4_add(va, vb);
                        let mut diff = f32x4_sub(va, vb);
                        if do_scale {
                            sum = f32x4_mul(sum, vhalf);
                            diff = f32x4_mul(diff, vhalf);
                        }
                        unsafe {
                            v128_store(buf.as_mut_ptr().add(ia) as *mut v128, sum);
                            v128_store(buf.as_mut_ptr().add(ib) as *mut v128, diff);
                        }
                        j += 4;
                    }
                    i2 += stride;
                }
            }
            #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
            {
                let mut i2 = 0usize;
                while i2 < 64 {
                    let mut j = 0usize;
                    while j < step {
                        let ia = base + i2 + j;
                        let ib = ia + step;
                        let a = buf[ia];
                        let b = buf[ib];
                        if do_scale {
                            buf[ia] = (a + b) * 0.5f32;
                            buf[ib] = (a - b) * 0.5f32;
                        } else {
                            buf[ia] = a + b;
                            buf[ib] = a - b;
                        }
                        j += 1;
                    }
                    i2 += stride;
                }
            }
            step <<= 1;
        }
        base += 64;
    }
    (n >> 6) as i32
}

/// Scalar reference for MPBD bitwise AND + popcnt dot product over packed u64 bit-planes.
pub fn mpbd_dot_u64_popcnt_scalar(w_planes: &[u64], a_planes: &[u64]) -> u64 {
    let n = if w_planes.len() < a_planes.len() {
        w_planes.len()
    } else {
        a_planes.len()
    };
    let mut acc: u64 = 0;
    let mut i = 0usize;
    while i < n {
        acc += (w_planes[i] & a_planes[i]).count_ones() as u64;
        i += 1;
    }
    acc
}

/// WASM SIMD128 accelerated MPBD bitwise AND + popcnt (v128.and + i8x16.popcnt).
/// Evaluates 128 synaptic bit connections per SIMD iteration with zero multiplications
/// and accumulates in `u64` to eliminate 32-bit wraparound at large scales.
pub fn mpbd_dot_u64_popcnt(w_planes: &[u64], a_planes: &[u64]) -> u64 {
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        use core::arch::wasm32::*;
        let n = if w_planes.len() < a_planes.len() {
            w_planes.len()
        } else {
            a_planes.len()
        };
        let mut acc: u64 = 0;
        let mut i = 0usize;
        while i + 2 <= n {
            // SAFETY: i + 2 <= n <= len of both slices (16 bytes readable).
            let vw = unsafe { v128_load(w_planes.as_ptr().add(i) as *const v128) };
            let va = unsafe { v128_load(a_planes.as_ptr().add(i) as *const v128) };
            let vand = v128_and(vw, va);
            let p8 = i8x16_popcnt(vand);
            let p16 = u16x8_extadd_pairwise_u8x16(p8);
            let p32 = u32x4_extadd_pairwise_u16x8(p16);
            let s = (u32x4_extract_lane::<0>(p32)
                + u32x4_extract_lane::<1>(p32))
                + (u32x4_extract_lane::<2>(p32)
                + u32x4_extract_lane::<3>(p32));
            acc += s as u64;
            i += 2;
        }
        while i < n {
            acc += (w_planes[i] & a_planes[i]).count_ones() as u64;
            i += 1;
        }
        acc
    }
    #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
    {
        mpbd_dot_u64_popcnt_scalar(w_planes, a_planes)
    }
}

// ============================================================================
// Urtext Studio OMR v2.1 — Folded 3-Layer FP32 Conv2D Stem (no_std + SIMD128)
// Matches Python `omr_tree_v2_model.forward_l2_conv_stem` to FP32 epsilon:
//   Input : (64, 48, 2) uint8 HWC -> NCHW FP32 * (1/255)
//   Stage0: Conv2d(2->32, k=3, s=2, p=1) + folded BN/bias + SiLU -> (32, 32, 24)
//   Stage1: Conv2d(32->64, k=3, s=2, p=1) + folded BN/bias + SiLU -> (64, 16, 12)
//   Stage2: Conv2d(64->128, k=3, s=2, p=1) + folded BN/bias + SiLU
//           fused with AdaptiveAvgPool2d((2, 3)) directly into (768,) FP32.
// Transient scratch: 36,864 f32 = 144 KiB (buf_in aliases buf_c2[0..6144]).
// ============================================================================

pub const L2_STEM_IN_H: usize = 64;
pub const L2_STEM_IN_W: usize = 48;
pub const L2_STEM_IN_C: usize = 2;
pub const L2_STEM_C1: usize = 32;
pub const L2_STEM_C2: usize = 64;
pub const L2_STEM_C3: usize = 128;
pub const L2_STEM_OUT_DIM: usize = L2_STEM_C3 * 2 * 3; // 768
pub const L2_STEM_SCRATCH_F32: usize =
    (L2_STEM_C1 * 32 * 24) + (L2_STEM_C2 * 16 * 12); // 24,576 + 12,288 = 36,864 (144 KiB)

/// Overflow-safe `#![no_std]` SiLU activation: `x * sigmoid(x)`.
#[inline]
pub fn silu_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 0.0 {
        let e = fast_exp_neg_f32(-x);
        x / (1.0 + e)
    } else {
        let e = fast_exp_neg_f32(x);
        (x * e) / (1.0 + e)
    }
}

/// Inner 3x3 dot product helper for a single output channel over `in_c` channels.
/// Bounds (`kh_lo..kh_hi`, `kw_lo..kw_hi`) are hoisted outside the `ic` loop so
/// interior pixels execute branch-free unrolled 3x3 taps.
#[inline(always)]
fn dot3x3_oc4_interior(
    in_c: usize,
    in_plane: usize,
    in_w: usize,
    inp: &[f32],
    base_off: usize,
    w0: &[f32],
    w1: &[f32],
    w2: &[f32],
    w3: &[f32],
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
) -> (f32, f32, f32, f32) {
    let mut a0 = b0;
    let mut a1 = b1;
    let mut a2 = b2;
    let mut a3 = b3;
    let mut ic = 0usize;
    while ic < in_c {
        let p = base_off + ic * in_plane;
        let wo = ic * 9;
        // Load 3x3 input window once and reuse across 4 output channels (4x less input traffic)
        let r0 = p;
        let r1 = p + in_w;
        let r2 = p + in_w + in_w;
        let x00 = inp[r0];
        let x01 = inp[r0 + 1];
        let x02 = inp[r0 + 2];
        let x10 = inp[r1];
        let x11 = inp[r1 + 1];
        let x12 = inp[r1 + 2];
        let x20 = inp[r2];
        let x21 = inp[r2 + 1];
        let x22 = inp[r2 + 2];

        let k0 = &w0[wo..wo + 9];
        let k1 = &w1[wo..wo + 9];
        let k2 = &w2[wo..wo + 9];
        let k3 = &w3[wo..wo + 9];

        a0 += x00 * k0[0] + x01 * k0[1] + x02 * k0[2]
            + x10 * k0[3] + x11 * k0[4] + x12 * k0[5]
            + x20 * k0[6] + x21 * k0[7] + x22 * k0[8];
        a1 += x00 * k1[0] + x01 * k1[1] + x02 * k1[2]
            + x10 * k1[3] + x11 * k1[4] + x12 * k1[5]
            + x20 * k1[6] + x21 * k1[7] + x22 * k1[8];
        a2 += x00 * k2[0] + x01 * k2[1] + x02 * k2[2]
            + x10 * k2[3] + x11 * k2[4] + x12 * k2[5]
            + x20 * k2[6] + x21 * k2[7] + x22 * k2[8];
        a3 += x00 * k3[0] + x01 * k3[1] + x02 * k3[2]
            + x10 * k3[3] + x11 * k3[4] + x12 * k3[5]
            + x20 * k3[6] + x21 * k3[7] + x22 * k3[8];
        ic += 1;
    }
    (a0, a1, a2, a3)
}

#[inline(always)]
fn dot3x3_oc4_border(
    in_c: usize,
    in_h: usize,
    in_w: usize,
    in_plane: usize,
    inp: &[f32],
    ih_base: isize,
    iw_base: isize,
    w0: &[f32],
    w1: &[f32],
    w2: &[f32],
    w3: &[f32],
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
) -> (f32, f32, f32, f32) {
    let kh_lo = if ih_base < 0 { -ih_base } else { 0 } as usize;
    let kh_hi = if ih_base + 3 > in_h as isize {
        (in_h as isize - ih_base) as usize
    } else {
        3
    };
    let kw_lo = if iw_base < 0 { -iw_base } else { 0 } as usize;
    let kw_hi = if iw_base + 3 > in_w as isize {
        (in_w as isize - iw_base) as usize
    } else {
        3
    };
    let mut a0 = b0;
    let mut a1 = b1;
    let mut a2 = b2;
    let mut a3 = b3;
    for ic in 0..in_c {
        let ic_off = ic * in_plane;
        let wo = ic * 9;
        for kh in kh_lo..kh_hi {
            let ih = (ih_base + kh as isize) as usize;
            let row_off = ic_off + ih * in_w;
            let wk_row = wo + kh * 3;
            for kw in kw_lo..kw_hi {
                let iw = (iw_base + kw as isize) as usize;
                let x = inp[row_off + iw];
                let wk = wk_row + kw;
                a0 += x * w0[wk];
                a1 += x * w1[wk];
                a2 += x * w2[wk];
                a3 += x * w3[wk];
            }
        }
    }
    (a0, a1, a2, a3)
}

/// Zero-alloc `#![no_std]` Conv2d 3x3 stride=2 pad=1 + bias + SiLU (NCHW, OIHW).
/// Fast path processes 4 output channels together with branch-free interior 3x3 unrolling.
/// Returns `0` on success, negative code on shape mismatch.
pub fn conv2d_3x3_s2_p1_silu_f32(
    in_c: usize,
    in_h: usize,
    in_w: usize,
    out_c: usize,
    inp: &[f32],
    w: &[f32],
    b: &[f32],
    out: &mut [f32],
) -> i32 {
    let out_h = (in_h + 1) / 2;
    let out_w = (in_w + 1) / 2;
    if inp.len() < in_c * in_h * in_w
        || w.len() < out_c * in_c * 9
        || b.len() < out_c
        || out.len() < out_c * out_h * out_w
    {
        return -1;
    }
    let in_plane = in_h * in_w;
    let out_plane = out_h * out_w;
    let w_oc_stride = in_c * 9;

    let mut oc = 0usize;
    while oc + 4 <= out_c {
        let w0 = &w[oc * w_oc_stride..(oc + 1) * w_oc_stride];
        let w1 = &w[(oc + 1) * w_oc_stride..(oc + 2) * w_oc_stride];
        let w2 = &w[(oc + 2) * w_oc_stride..(oc + 3) * w_oc_stride];
        let w3 = &w[(oc + 3) * w_oc_stride..(oc + 4) * w_oc_stride];
        let (b0, b1, b2, b3) = (b[oc], b[oc + 1], b[oc + 2], b[oc + 3]);
        let o0 = oc * out_plane;
        let o1 = (oc + 1) * out_plane;
        let o2 = (oc + 2) * out_plane;
        let o3 = (oc + 3) * out_plane;

        for oh in 0..out_h {
            let ih_base = (oh as isize) * 2 - 1;
            let row_off = oh * out_w;
            let row_interior = ih_base >= 0 && ih_base + 2 < in_h as isize;
            for ow in 0..out_w {
                let iw_base = (ow as isize) * 2 - 1;
                let (a0, a1, a2, a3) = if row_interior && iw_base >= 0 && iw_base + 2 < in_w as isize {
                    let base_off = (ih_base as usize) * in_w + (iw_base as usize);
                    dot3x3_oc4_interior(in_c, in_plane, in_w, inp, base_off, w0, w1, w2, w3, b0, b1, b2, b3)
                } else {
                    dot3x3_oc4_border(in_c, in_h, in_w, in_plane, inp, ih_base, iw_base, w0, w1, w2, w3, b0, b1, b2, b3)
                };
                let dst = row_off + ow;
                out[o0 + dst] = silu_f32(a0);
                out[o1 + dst] = silu_f32(a1);
                out[o2 + dst] = silu_f32(a2);
                out[o3 + dst] = silu_f32(a3);
            }
        }
        oc += 4;
    }

    // Scalar tail for any `out_c % 4 != 0`
    while oc < out_c {
        let bias = b[oc];
        let w_oc = &w[oc * w_oc_stride..(oc + 1) * w_oc_stride];
        let out_oc = &mut out[oc * out_plane..(oc + 1) * out_plane];
        for oh in 0..out_h {
            let ih_base = (oh as isize) * 2 - 1;
            let kh_lo = if ih_base < 0 { -ih_base } else { 0 } as usize;
            let kh_hi = if ih_base + 3 > in_h as isize { (in_h as isize - ih_base) as usize } else { 3 };
            let row_off = oh * out_w;
            for ow in 0..out_w {
                let iw_base = (ow as isize) * 2 - 1;
                let kw_lo = if iw_base < 0 { -iw_base } else { 0 } as usize;
                let kw_hi = if iw_base + 3 > in_w as isize { (in_w as isize - iw_base) as usize } else { 3 };
                let mut acc = bias;
                for ic in 0..in_c {
                    let ic_off = ic * in_plane;
                    let wo = ic * 9;
                    for kh in kh_lo..kh_hi {
                        let ih = (ih_base + kh as isize) as usize;
                        let r = ic_off + ih * in_w;
                        let wr = wo + kh * 3;
                        for kw in kw_lo..kw_hi {
                            acc += inp[r + (iw_base + kw as isize) as usize] * w_oc[wr + kw];
                        }
                    }
                }
                out_oc[row_off + ow] = silu_f32(acc);
            }
        }
        oc += 1;
    }
    0
}

/// Fused Stage-2 Conv2d(64->128, k=3, s=2, p=1) + SiLU + AdaptiveAvgPool2d((2, 3))
/// writing directly into `out_768` (eliminates the 24 KiB Stage-2 output buffer and pass).
fn conv2d_stage2_fused_pool_f32(
    inp: &[f32],
    w: &[f32],
    b: &[f32],
    out_768: &mut [f32],
) {
    const IN_C: usize = L2_STEM_C2; // 64
    const IN_H: usize = 16;
    const IN_W: usize = 12;
    const OUT_C: usize = L2_STEM_C3; // 128
    const OUT_H: usize = 8;
    const OUT_W: usize = 6;
    const IN_PLANE: usize = IN_H * IN_W;
    const W_OC_STRIDE: usize = IN_C * 9;
    const INV_8: f32 = 0.125;

    for v in &mut out_768[..L2_STEM_OUT_DIM] {
        *v = 0.0;
    }

    let mut oc = 0usize;
    while oc + 4 <= OUT_C {
        let w0 = &w[oc * W_OC_STRIDE..(oc + 1) * W_OC_STRIDE];
        let w1 = &w[(oc + 1) * W_OC_STRIDE..(oc + 2) * W_OC_STRIDE];
        let w2 = &w[(oc + 2) * W_OC_STRIDE..(oc + 3) * W_OC_STRIDE];
        let w3 = &w[(oc + 3) * W_OC_STRIDE..(oc + 4) * W_OC_STRIDE];
        let (b0, b1, b2, b3) = (b[oc], b[oc + 1], b[oc + 2], b[oc + 3]);
        let o0 = oc * 6;
        let o1 = (oc + 1) * 6;
        let o2 = (oc + 2) * 6;
        let o3 = (oc + 3) * 6;

        for oh in 0..OUT_H {
            let ih_base = (oh as isize) * 2 - 1;
            let row_interior = ih_base >= 0 && ih_base + 2 < IN_H as isize;
            let py_off = (oh >> 2) * 3;
            for ow in 0..OUT_W {
                let iw_base = (ow as isize) * 2 - 1;
                let (a0, a1, a2, a3) = if row_interior && iw_base >= 0 && iw_base + 2 < IN_W as isize {
                    let base_off = (ih_base as usize) * IN_W + (iw_base as usize);
                    dot3x3_oc4_interior(IN_C, IN_PLANE, IN_W, inp, base_off, w0, w1, w2, w3, b0, b1, b2, b3)
                } else {
                    dot3x3_oc4_border(IN_C, IN_H, IN_W, IN_PLANE, inp, ih_base, iw_base, w0, w1, w2, w3, b0, b1, b2, b3)
                };
                let p_idx = py_off + (ow >> 1);
                out_768[o0 + p_idx] += silu_f32(a0);
                out_768[o1 + p_idx] += silu_f32(a1);
                out_768[o2 + p_idx] += silu_f32(a2);
                out_768[o3 + p_idx] += silu_f32(a3);
            }
        }
        oc += 4;
    }

    for v in &mut out_768[..L2_STEM_OUT_DIM] {
        *v *= INV_8;
    }
}

/// Zero-alloc `#![no_std]` 3-layer folded FP32 Conv2D stem for uncompressed `(64, 48, 2)` uint8 crops.
/// Produces exact `(768,)` FP32 output matching `omr_tree_v2_model.forward_l2_conv_stem`.
/// `scratch` must hold at least `L2_STEM_SCRATCH_F32` (36,864) f32 elements (144 KiB).
pub fn l2_conv_stem_f32(
    crop_hwc_u8: &[u8],
    w0: &[f32],
    b0: &[f32],
    w1: &[f32],
    b1: &[f32],
    w2: &[f32],
    b2: &[f32],
    scratch: &mut [f32],
    out_768: &mut [f32],
) -> i32 {
    if crop_hwc_u8.len() < L2_STEM_IN_H * L2_STEM_IN_W * L2_STEM_IN_C
        || w0.len() < L2_STEM_C1 * L2_STEM_IN_C * 9
        || b0.len() < L2_STEM_C1
        || w1.len() < L2_STEM_C2 * L2_STEM_C1 * 9
        || b1.len() < L2_STEM_C2
        || w2.len() < L2_STEM_C3 * L2_STEM_C2 * 9
        || b2.len() < L2_STEM_C3
        || scratch.len() < L2_STEM_SCRATCH_F32
        || out_768.len() < L2_STEM_OUT_DIM
    {
        return -1;
    }

    let in_len = L2_STEM_IN_C * L2_STEM_IN_H * L2_STEM_IN_W; // 6,144
    let c1_len = L2_STEM_C1 * 32 * 24; // 24,576
    let c2_len = L2_STEM_C2 * 16 * 12; // 12,288
    let (buf_c1, rest) = scratch.split_at_mut(c1_len);
    let buf_c2 = &mut rest[..c2_len];

    // Stage 0 input aliases buf_c2[0..6144] (non-overlapping lifetimes)
    const INV_255: f32 = 1.0 / 255.0;
    let plane = L2_STEM_IN_H * L2_STEM_IN_W;
    {
        let buf_in = &mut buf_c2[..in_len];
        for y in 0..L2_STEM_IN_H {
            let row_hwc = y * L2_STEM_IN_W * L2_STEM_IN_C;
            let row_nchw = y * L2_STEM_IN_W;
            for x in 0..L2_STEM_IN_W {
                let p = row_hwc + x * L2_STEM_IN_C;
                buf_in[row_nchw + x] = (crop_hwc_u8[p] as f32) * INV_255;
                buf_in[plane + row_nchw + x] = (crop_hwc_u8[p + 1] as f32) * INV_255;
            }
        }
        // Stage 0: (2, 64, 48) -> (32, 32, 24)
        if conv2d_3x3_s2_p1_silu_f32(L2_STEM_IN_C, L2_STEM_IN_H, L2_STEM_IN_W, L2_STEM_C1, buf_in, w0, b0, buf_c1) != 0 {
            return -2;
        }
    }

    // Stage 1: (32, 32, 24) -> (64, 16, 12)
    if conv2d_3x3_s2_p1_silu_f32(L2_STEM_C1, 32, 24, L2_STEM_C2, buf_c1, w1, b1, buf_c2) != 0 {
        return -3;
    }

    // Stage 2 + fused AdaptiveAvgPool2d((2, 3)): (64, 16, 12) -> (768,)
    conv2d_stage2_fused_pool_f32(buf_c2, w2, b2, out_768);
    0
}


// ============================================================================
// Urtext Studio OMR v2.1 — Full MPBD v5.0 Matvec (no_std, AND + popcnt)
// Exact parity with Python `omr_mpbd.mpbd_matvec_popcnt`:
//   1. Optional 64-element FWHT rotation (`fwht64_f32_inplace`) per block
//   2. Per-block min/max uniform quantization into `num_act_planes` u64 bit-planes
//   3. Pure bitwise `(w_u64 & a_u64)` + `popcnt` inner loop (zero multiplies)
//   4. Deferred block scale & zero-point cross-terms accumulated in `f64`
//   5. Optional FP32 bias add -> `out[out_features]`
// ============================================================================

/// Maximum activation bit-planes supported by `mpbd_quantize_vector_u64_f32`.
pub const MPBD_MAX_ACT_PLANES: usize = 8;

/// Quantize a 64-element-aligned vector into packed `u64` bit-planes (LSB-first).
///
/// Layouts:
/// - `x_rot`: `[num_blocks * 64]`
/// - `act_u64`: `[num_blocks * num_act_planes]`
/// - `act_scales`: `[num_blocks * num_act_planes]`
/// - `act_offsets`: `[num_blocks]`
#[inline]
pub fn mpbd_quantize_vector_u64_f32(
    x_rot: &[f32],
    num_blocks: usize,
    num_act_planes: usize,
    act_u64: &mut [u64],
    act_scales: &mut [f32],
    act_offsets: &mut [f32],
) -> i32 {
    if num_blocks == 0 || num_act_planes == 0 || num_act_planes > MPBD_MAX_ACT_PLANES {
        return -1;
    }
    let need_x = num_blocks.saturating_mul(64);
    let need_p = num_blocks.saturating_mul(num_act_planes);
    if x_rot.len() < need_x
        || act_u64.len() < need_p
        || act_scales.len() < need_p
        || act_offsets.len() < num_blocks
    {
        return -2;
    }
    let levels_u32 = (1u32 << num_act_planes) - 1;
    let levels_f = levels_u32 as f32;

    let mut b = 0usize;
    while b < num_blocks {
        let base = b * 64;
        let mut x_min = x_rot[base];
        let mut x_max = x_rot[base];
        let mut i = 1usize;
        while i < 64 {
            let v = x_rot[base + i];
            if v < x_min {
                x_min = v;
            }
            if v > x_max {
                x_max = v;
            }
            i += 1;
        }
        let raw_span = x_max - x_min;
        let span = if raw_span > 1e-8f32 { raw_span } else { 1e-8f32 };
        let inv_span_levels = levels_f / span;
        let step = span / levels_f;
        act_offsets[b] = x_min;

        let pbase = b * num_act_planes;
        let mut pa = 0usize;
        while pa < num_act_planes {
            act_u64[pbase + pa] = 0u64;
            act_scales[pbase + pa] = step * ((1u32 << pa) as f32);
            pa += 1;
        }

        let mut j = 0usize;
        while j < 64 {
            let raw_q = (x_rot[base + j] - x_min) * inv_span_levels;
            let q_rnd = round_ties_even_f32(raw_q);
            let q = if q_rnd < 0.0f32 {
                0u32
            } else if q_rnd > levels_f {
                levels_u32
            } else {
                q_rnd as u32
            };
            let bit = 1u64 << j;
            let mut p = 0usize;
            while p < num_act_planes {
                if ((q >> p) & 1u32) != 0 {
                    act_u64[pbase + p] |= bit;
                }
                p += 1;
            }
            j += 1;
        }
        b += 1;
    }
    0
}

#[inline(always)]
fn round_ties_even_f32(x: f32) -> f32 {
    // IEEE 754 round-to-nearest-even without std `f32::round_ties_even`
    let ax = if x < 0.0f32 { -x } else { x };
    if ax >= 8_388_608.0f32 {
        return x;
    }
    let shifted = if x >= 0.0f32 {
        (x + 8_388_608.0f32) - 8_388_608.0f32
    } else {
        (x - 8_388_608.0f32) + 8_388_608.0f32
    };
    shifted
}

/// Compute `out = W @ x (+ bias)` using packed MPBD v5.0 `u64` weight bit-planes.
///
/// Layouts (row-major matching `omr_mpbd.py`):
/// - `w_planes`: `[out_features, num_blocks, num_w_planes]`
/// - `w_scales`: `[out_features, num_blocks, num_w_planes]`
/// - `w_offsets`: `[out_features, num_blocks]`
/// - `bias`: optional `[out_features]`
/// - `x_rot_buf`: caller scratch `[num_blocks * 64]` (populated from `x` + optional FWHT64)
/// - `act_u64_buf`: caller scratch `[num_blocks * num_act_planes]`
/// - `act_scales_buf`: caller scratch `[num_blocks * num_act_planes]`
/// - `act_offsets_buf`: caller scratch `[num_blocks]`
/// - `act_block_sum_buf`: caller scratch `[num_blocks]`
#[allow(clippy::too_many_arguments)]
pub fn mpbd_matvec_popcnt_f32(
    out_features: usize,
    in_features: usize,
    num_w_planes: usize,
    num_act_planes: usize,
    use_fwht: bool,
    w_planes: &[u64],
    w_scales: &[f32],
    w_offsets: &[f32],
    bias: Option<&[f32]>,
    x: &[f32],
    out: &mut [f32],
    x_rot_buf: &mut [f32],
    act_u64_buf: &mut [u64],
    act_scales_buf: &mut [f32],
    act_offsets_buf: &mut [f32],
    act_block_sum_buf: &mut [f64],
) -> i32 {
    if out_features == 0
        || in_features == 0
        || num_w_planes == 0
        || num_act_planes == 0
        || num_act_planes > MPBD_MAX_ACT_PLANES
    {
        return -1;
    }
    let num_blocks = (in_features + 63) / 64;
    let padded_in = num_blocks * 64;
    let need_w = out_features.saturating_mul(num_blocks).saturating_mul(num_w_planes);
    let need_wo = out_features.saturating_mul(num_blocks);
    let need_ap = num_blocks.saturating_mul(num_act_planes);
    if w_planes.len() < need_w
        || w_scales.len() < need_w
        || w_offsets.len() < need_wo
        || x.len() < in_features
        || out.len() < out_features
        || x_rot_buf.len() < padded_in
        || act_u64_buf.len() < need_ap
        || act_scales_buf.len() < need_ap
        || act_offsets_buf.len() < num_blocks
        || act_block_sum_buf.len() < num_blocks
    {
        return -2;
    }
    if let Some(b) = bias {
        if b.len() < out_features {
            return -2;
        }
    }

    // 1. Pad x to multiple of 64 and optionally rotate with FWHT64
    let mut i = 0usize;
    while i < in_features {
        x_rot_buf[i] = x[i];
        i += 1;
    }
    while i < padded_in {
        x_rot_buf[i] = 0.0f32;
        i += 1;
    }
    if use_fwht {
        let mut b = 0usize;
        while b < num_blocks {
            let rc = fwht64_f32_inplace(&mut x_rot_buf[b * 64..(b + 1) * 64]);
            if rc < 0 {
                return rc;
            }
            b += 1;
        }
    }

    // 2. Quantize rotated activation into packed u64 bit-planes
    let qrc = mpbd_quantize_vector_u64_f32(
        &x_rot_buf[..padded_in],
        num_blocks,
        num_act_planes,
        &mut act_u64_buf[..need_ap],
        &mut act_scales_buf[..need_ap],
        &mut act_offsets_buf[..num_blocks],
    );
    if qrc != 0 {
        return qrc;
    }

    // 3. Precompute reconstructed activation sum per block
    let mut b = 0usize;
    while b < num_blocks {
        let pbase = b * num_act_planes;
        let mut s = 64.0f64 * (act_offsets_buf[b] as f64);
        let mut pa = 0usize;
        while pa < num_act_planes {
            let pop = act_u64_buf[pbase + pa].count_ones() as f64;
            s += (act_scales_buf[pbase + pa] as f64) * pop;
            pa += 1;
        }
        act_block_sum_buf[b] = s;
        b += 1;
    }

    // 4. Outer-scaled bitwise AND + popcnt matvec
    let mut o = 0usize;
    while o < out_features {
        let mut acc = 0.0f64;
        let wo_row = o * num_blocks;
        let wp_row = o * num_blocks * num_w_planes;
        let mut blk = 0usize;
        while blk < num_blocks {
            acc += (w_offsets[wo_row + blk] as f64) * act_block_sum_buf[blk];
            let a_off = act_offsets_buf[blk] as f64;
            let ap_base = blk * num_act_planes;
            let wp_base = wp_row + blk * num_w_planes;
            let mut pw = 0usize;
            while pw < num_w_planes {
                let w_word = w_planes[wp_base + pw];
                let w_sc = w_scales[wp_base + pw] as f64;
                acc += w_sc * a_off * (w_word.count_ones() as f64);
                let mut pa = 0usize;
                while pa < num_act_planes {
                    let and_pop = (w_word & act_u64_buf[ap_base + pa]).count_ones() as f64;
                    acc += w_sc * (act_scales_buf[ap_base + pa] as f64) * and_pop;
                    pa += 1;
                }
                pw += 1;
            }
            blk += 1;
        }
        if let Some(b_slice) = bias {
            acc += b_slice[o] as f64;
        }
        out[o] = acc as f32;
        o += 1;
    }
    0
}

/// Canonical `#![no_std]` 64x48x2 HWC crop extractor shared across training & browser inference.
/// - Channel 0: inverted bilinearly sampled grayscale (or levels-normalized when `span > 0.0`).
/// - Channel 1: staff-line proximity map (255 on primary row `ry`, 128 on `ry + 1`, 0 elsewhere).
/// - `out_crop`: interleaved HWC buffer of length `>= 64 * 48 * 2` (`6144` bytes).
/// - Pass `span <= 0.0` to disable levels normalization (raw `255 - val`).
/// Returns `0` on success, `-1` on invalid dimensions, non-finite params, or undersized buffers.
#[inline(always)]
fn floor_f32_i32(x: f32) -> i32 {
    let t = x as i32;
    if (t as f32) > x { t - 1 } else { t }
}

pub fn extract_crop_64x48x2_u8(
    h: usize,
    w: usize,
    gray: &[u8],
    cx: f32,
    cy: f32,
    staff_y_lines: &[f32],
    sp: f32,
    paper_white: f32,
    span: f32,
    out_crop: &mut [u8],
) -> i32 {
    const CROP_H: usize = 64;
    const CROP_W: usize = 48;
    const CROP_BYTES: usize = CROP_H * CROP_W * 2;
    if h == 0 || w == 0 || !cx.is_finite() || !cy.is_finite() || !sp.is_finite() || sp <= 0.0 {
        return -1;
    }
    let Some(page_len) = h.checked_mul(w) else { return -1; };
    if gray.len() < page_len || out_crop.len() < CROP_BYTES {
        return -1;
    }
    let use_levels = paper_white.is_finite() && span.is_finite() && span > 0.0;

    let half_h = 4.0_f32 * sp;
    let half_w = 3.0_f32 * sp;
    let x0 = cx - half_w;
    let y0 = cy - half_h;
    let scale_x = (2.0_f32 * half_w) / (CROP_W as f32);
    let scale_y = (2.0_f32 * half_h) / (CROP_H as f32);
    let wi = w as i32;
    let hi = h as i32;

    let mut ry = 0usize;
    while ry < CROP_H {
        let sy = y0 + ((ry as f32) + 0.5_f32) * scale_y;
        let y_int = floor_f32_i32(sy);
        let fy = sy - (y_int as f32);
        let row_out = ry * CROP_W * 2;

        let mut rx = 0usize;
        while rx < CROP_W {
            let sx = x0 + ((rx as f32) + 0.5_f32) * scale_x;
            let x_int = floor_f32_i32(sx);
            let fx = sx - (x_int as f32);

            let val: f32 = if x_int >= 0 && x_int < wi && y_int >= 0 && y_int < hi {
                let xi0 = x_int as usize;
                let yi0 = y_int as usize;
                let xi1 = if x_int + 1 < wi { xi0 + 1 } else { xi0 };
                let yi1 = if y_int + 1 < hi { yi0 + 1 } else { yi0 };
                let p00 = gray[yi0 * w + xi0] as f32;
                let p10 = gray[yi0 * w + xi1] as f32;
                let p01 = gray[yi1 * w + xi0] as f32;
                let p11 = gray[yi1 * w + xi1] as f32;
                (p00 * (1.0_f32 - fx) + p10 * fx) * (1.0_f32 - fy)
                    + (p01 * (1.0_f32 - fx) + p11 * fx) * fy
            } else {
                255.0_f32
            };

            let ink_f = if use_levels {
                ((paper_white - val) / span) * 255.0_f32
            } else {
                255.0_f32 - val
            };
            let rounded = floor_f32_i32(ink_f + 0.5_f32) as f32;
            let ch0 = if rounded <= 0.0_f32 {
                0u8
            } else if rounded >= 255.0_f32 {
                255u8
            } else {
                rounded as u8
            };
            let dst = row_out + rx * 2;
            out_crop[dst] = ch0;
            out_crop[dst + 1] = 0u8;
            rx += 1;
        }
        ry += 1;
    }

    // Channel 1: staff-line proximity map (255 on primary row, 128 on ry+1)
    let denom = if 2.0_f32 * half_h > 1e-6_f32 { 2.0_f32 * half_h } else { 1e-6_f32 };
    let mut li = 0usize;
    while li < staff_y_lines.len() {
        let ly = staff_y_lines[li];
        if ly.is_finite() {
            let rf = ((ly - y0) / denom) * (CROP_H as f32);
            let r_line = floor_f32_i32(rf + 0.5_f32);
            if r_line >= 0 && r_line < (CROP_H as i32) {
                let ru = r_line as usize;
                let base0 = ru * CROP_W * 2;
                let mut rx = 0usize;
                while rx < CROP_W {
                    out_crop[base0 + rx * 2 + 1] = 255u8;
                    rx += 1;
                }
                if ru + 1 < CROP_H {
                    let base1 = (ru + 1) * CROP_W * 2;
                    let mut rx2 = 0usize;
                    while rx2 < CROP_W {
                        if out_crop[base1 + rx2 * 2 + 1] < 128u8 {
                            out_crop[base1 + rx2 * 2 + 1] = 128u8;
                        }
                        rx2 += 1;
                    }
                }
            }
        }
        li += 1;
    }
    0
}
