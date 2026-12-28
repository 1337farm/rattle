// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency hand-rolled Rust + Apple Accelerate (cblas_sgemm / AMX) training-step POC
// for the exact same ConvNeXt-Tiny-T2a MLP block workload as burn-bench:
//   batch B=64, tokens=B*16*12=12288, C=128, exp=3 (hidden=384)
//   forward: PW1 (C->3C) -> GELU -> PW2 (3C->C) -> residual -> MSE loss
//   backward: exact analytical gradients + SGD update
//
// On macOS, compile with:
//   rustc --edition 2021 -O -l framework=Accelerate src/main.rs -o ../.build/apple_raw_bench
// On Linux/non-macOS, uses a blocked naive FP32 fallback so the exact math & CLI can be verified.

use std::time::Instant;

#[cfg(target_os = "macos")]
#[link(name = "Accelerate", kind = "framework")]
extern "C" {
    fn cblas_sgemm(
        order: i32,
        trans_a: i32,
        trans_b: i32,
        m: i32,
        n: i32,
        k: i32,
        alpha: f32,
        a: *const f32,
        lda: i32,
        b: *const f32,
        ldb: i32,
        beta: f32,
        c: *mut f32,
        ldc: i32,
    );
}

#[cfg(target_os = "macos")]
const CBLAS_ROW_MAJOR: i32 = 101;
#[cfg(target_os = "macos")]
const CBLAS_NO_TRANS: i32 = 111;
#[cfg(target_os = "macos")]
const CBLAS_TRANS: i32 = 112;

fn sgemm_rm(
    trans_a: bool,
    trans_b: bool,
    m: usize,
    n: usize,
    k: usize,
    alpha: f32,
    a: &[f32],
    b: &[f32],
    beta: f32,
    c: &mut [f32],
) {
    #[cfg(target_os = "macos")]
    unsafe {
        let ta = if trans_a { CBLAS_TRANS } else { CBLAS_NO_TRANS };
        let tb = if trans_b { CBLAS_TRANS } else { CBLAS_NO_TRANS };
        let lda = if trans_a { m as i32 } else { k as i32 };
        let ldb = if trans_b { k as i32 } else { n as i32 };
        cblas_sgemm(
            CBLAS_ROW_MAJOR,
            ta,
            tb,
            m as i32,
            n as i32,
            k as i32,
            alpha,
            a.as_ptr(),
            lda,
            b.as_ptr(),
            ldb,
            beta,
            c.as_mut_ptr(),
            n as i32,
        );
    }

    #[cfg(not(target_os = "macos"))]
    {
        if beta == 0.0 {
            c.fill(0.0);
        } else if beta != 1.0 {
            for v in c.iter_mut() {
                *v *= beta;
            }
        }
        for i in 0..m {
            for p in 0..k {
                let av = if trans_a { a[p * m + i] } else { a[i * k + p] } * alpha;
                let c_row = &mut c[i * n..(i + 1) * n];
                if !trans_b {
                    let b_row = &b[p * n..(p + 1) * n];
                    for j in 0..n {
                        c_row[j] += av * b_row[j];
                    }
                } else {
                    for j in 0..n {
                        c_row[j] += av * b[j * k + p];
                    }
                }
            }
        }
    }
}

#[inline(always)]
fn gelu_fwd(x: f32) -> f32 {
    let k = 0.797_884_6_f32; // sqrt(2 / pi)
    let inner = k * (x + 0.044_715 * x * x * x);
    0.5 * x * (1.0 + inner.tanh())
}

#[inline(always)]
fn gelu_bwd(x: f32, dy: f32) -> f32 {
    let k = 0.797_884_6_f32;
    let x2 = x * x;
    let inner = k * (x + 0.044_715 * x2 * x);
    let t = inner.tanh();
    let dt = (1.0 - t * t) * k * (1.0 + 3.0 * 0.044_715 * x2);
    dy * (0.5 * (1.0 + t) + 0.5 * x * dt)
}

fn fill_det(buf: &mut [f32], seed: &mut u64, scale: f32) {
    for v in buf.iter_mut() {
        let mut x = *seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *seed = x;
        let u = ((x >> 40) as f32) / ((1u64 << 24) as f32);
        *v = (u - 0.5) * 2.0 * scale;
    }
}

fn train_step(
    tokens: usize,
    c: usize,
    h: usize,
    lr: f32,
    x: &[f32],
    w1: &mut [f32],
    w2: &mut [f32],
    z1: &mut [f32],
    a1: &mut [f32],
    y: &mut [f32],
    dy: &mut [f32],
    da1: &mut [f32],
    dz1: &mut [f32],
    dw1: &mut [f32],
    dw2: &mut [f32],
) -> f32 {
    // Forward: z1 = x @ w1  ([T, C] @ [C, H] -> [T, H])
    sgemm_rm(false, false, tokens, h, c, 1.0, x, w1, 0.0, z1);
    for i in 0..tokens * h {
        a1[i] = gelu_fwd(z1[i]);
    }
    // y = a1 @ w2 + x  ([T, H] @ [H, C] -> [T, C])
    y.copy_from_slice(x);
    sgemm_rm(false, false, tokens, c, h, 1.0, a1, w2, 1.0, y);

    // MSE loss against target = 0: loss = mean(y^2), dy = 2*y / (T*C)
    let inv = 2.0 / ((tokens * c) as f32);
    let mut sum_sq = 0.0f64;
    for i in 0..tokens * c {
        let v = y[i];
        sum_sq += (v * v) as f64;
        dy[i] = v * inv;
    }

    // Backward: dw2 = a1^T @ dy ([H, T] @ [T, C] -> [H, C])
    sgemm_rm(true, false, h, c, tokens, 1.0, a1, dy, 0.0, dw2);
    // da1 = dy @ w2^T ([T, C] @ [C, H] -> [T, H])
    sgemm_rm(false, true, tokens, h, c, 1.0, dy, w2, 0.0, da1);
    for i in 0..tokens * h {
        dz1[i] = gelu_bwd(z1[i], da1[i]);
    }
    // dw1 = x^T @ dz1 ([C, T] @ [T, H] -> [C, H])
    sgemm_rm(true, false, c, h, tokens, 1.0, x, dz1, 0.0, dw1);

    // SGD update
    for i in 0..c * h {
        w1[i] -= lr * dw1[i];
    }
    for i in 0..h * c {
        w2[i] -= lr * dw2[i];
    }
    (sum_sq / ((tokens * c) as f64)) as f32
}

fn main() {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let batch: usize = if smoke { 2 } else { 64 };
    let tokens = batch * 16 * 12;
    let c: usize = 128;
    let exp: usize = 3;
    let h = c * exp;
    let warmup = if smoke { 1 } else { 5 };
    let iters = if smoke { 2 } else { 20 };
    let lr = 1e-3f32;

    let mut seed = 42u64;
    let mut x = vec![0.0f32; tokens * c];
    let mut w1 = vec![0.0f32; c * h];
    let mut w2 = vec![0.0f32; h * c];
    fill_det(&mut x, &mut seed, 0.5);
    fill_det(&mut w1, &mut seed, 0.05);
    fill_det(&mut w2, &mut seed, 0.05);

    let mut z1 = vec![0.0f32; tokens * h];
    let mut a1 = vec![0.0f32; tokens * h];
    let mut y = vec![0.0f32; tokens * c];
    let mut dy = vec![0.0f32; tokens * c];
    let mut da1 = vec![0.0f32; tokens * h];
    let mut dz1 = vec![0.0f32; tokens * h];
    let mut dw1 = vec![0.0f32; c * h];
    let mut dw2 = vec![0.0f32; h * c];

    for _ in 0..warmup {
        let _ = train_step(tokens, c, h, lr, &x, &mut w1, &mut w2, &mut z1, &mut a1, &mut y, &mut dy, &mut da1, &mut dz1, &mut dw1, &mut dw2);
    }
    let t0 = Instant::now();
    let mut last_loss = 0.0f32;
    for _ in 0..iters {
        last_loss = train_step(tokens, c, h, lr, &x, &mut w1, &mut w2, &mut z1, &mut a1, &mut y, &mut dy, &mut da1, &mut dz1, &mut dw1, &mut dw2);
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let ms_per_step = elapsed_ms / (iters as f64);
    let img_per_sec = (batch as f64) * 1000.0 / ms_per_step;

    #[cfg(target_os = "macos")]
    let engine = "apple-raw-accelerate (cblas_sgemm AMX)";
    #[cfg(not(target_os = "macos"))]
    let engine = "portable-fallback (non-macos naive fp32)";

    println!(
        "BENCH_RESULT engine=\"{engine}\" batch={batch} tokens={tokens} c={c} exp={exp} iters={iters} ms_per_step={ms_per_step:.3} img_per_sec={img_per_sec:.1} last_loss={last_loss:.6}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn training_step_reduces_loss() {
        let tokens = 16;
        let c = 16;
        let h = 48;
        let mut seed = 7u64;
        let mut x = vec![0.0f32; tokens * c];
        let mut w1 = vec![0.0f32; c * h];
        let mut w2 = vec![0.0f32; h * c];
        fill_det(&mut x, &mut seed, 0.5);
        fill_det(&mut w1, &mut seed, 0.08);
        fill_det(&mut w2, &mut seed, 0.08);
        let mut z1 = vec![0.0f32; tokens * h];
        let mut a1 = vec![0.0f32; tokens * h];
        let mut y = vec![0.0f32; tokens * c];
        let mut dy = vec![0.0f32; tokens * c];
        let mut da1 = vec![0.0f32; tokens * h];
        let mut dz1 = vec![0.0f32; tokens * h];
        let mut dw1 = vec![0.0f32; c * h];
        let mut dw2 = vec![0.0f32; h * c];

        let l0 = train_step(tokens, c, h, 0.1, &x, &mut w1, &mut w2, &mut z1, &mut a1, &mut y, &mut dy, &mut da1, &mut dz1, &mut dw1, &mut dw2);
        let mut l_last = l0;
        for _ in 0..10 {
            l_last = train_step(tokens, c, h, 0.1, &x, &mut w1, &mut w2, &mut z1, &mut a1, &mut y, &mut dy, &mut da1, &mut dz1, &mut dw1, &mut dw2);
        }
        assert!(l_last < l0, "expected loss to drop: {l0} -> {l_last}");
    }
}
