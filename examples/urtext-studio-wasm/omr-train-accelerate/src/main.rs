// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency pure Rust ConvNeXt-Tiny-T2a trainer tuned for Apple Silicon (Accelerate AMX +
// multithreaded vecLib vvtanhf via std::thread::scope). Zero Python. Zero external crates.
//
// Exact architecture matching omr-wasm/src/kernels.rs & omr-wasm/src/safetensors.rs:
//   Input: 64x48x2 (NHWC) -> 4x4/s4 stem (K=32 -> 64, 16x12)
//   Stage 0: 2 x ConvNeXtBlock (C=64,  exp=3, DW7x7 packed [49, C])
//   Downsample 0: 2x2/s2 (K=256 -> 128, 8x6)
//   Stage 1: 2 x ConvNeXtBlock (C=128, exp=3, DW7x7 packed [49, C])
//   Downsample 1: 2x2/s2 (K=512 -> 256, 4x3)
//   Stage 2: 3 x ConvNeXtBlock (C=256, exp=3, DW7x7 packed [49, C])
//   GAP -> Linear head (256 -> num_classes, % 16 == 0: 32, 48, or 64)

use std::fs;
use std::thread;
use std::time::Instant;

const IN_H: usize = 64;
const IN_W: usize = 48;
const IN_C: usize = 2;
const STAGE_SPECS: [(usize, usize, usize, usize, usize); 3] = [
    // (num_blocks, C, exp, H, W)
    (2, 64, 3, 16, 12),
    (2, 128, 3, 8, 6),
    (3, 256, 3, 4, 3),
];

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
    fn vvtanhf(out: *mut f32, x: *const f32, n: *const i32);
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

fn vec_tanh(x: &[f32], out: &mut [f32]) {
    #[cfg(target_os = "macos")]
    unsafe {
        let n = x.len() as i32;
        vvtanhf(out.as_mut_ptr(), x.as_ptr(), &n);
    }
    #[cfg(not(target_os = "macos"))]
    {
        for (o, &v) in out.iter_mut().zip(x.iter()) {
            *o = v.tanh();
        }
    }
}

fn gelu_fwd_par(z: &[f32], a: &mut [f32], tanh_buf: &mut [f32], threads: usize) {
    let n = z.len();
    let k = 0.797_884_6_f32;
    if threads <= 1 || n < 8192 {
        for i in 0..n {
            let v = z[i];
            a[i] = k * (v + 0.044_715 * v * v * v);
        }
        vec_tanh(a, tanh_buf);
        for i in 0..n {
            a[i] = 0.5 * z[i] * (1.0 + tanh_buf[i]);
        }
        return;
    }
    let chunk = (n + threads - 1) / threads;
    thread::scope(|s| {
        for ((zc, ac), tc) in z
            .chunks(chunk)
            .zip(a.chunks_mut(chunk))
            .zip(tanh_buf.chunks_mut(chunk))
        {
            s.spawn(move || {
                for i in 0..zc.len() {
                    let v = zc[i];
                    ac[i] = k * (v + 0.044_715 * v * v * v);
                }
                vec_tanh(ac, tc);
                for i in 0..zc.len() {
                    ac[i] = 0.5 * zc[i] * (1.0 + tc[i]);
                }
            });
        }
    });
}

fn gelu_bwd_par(z: &[f32], tanh_buf: &[f32], da: &[f32], dz: &mut [f32], threads: usize) {
    let n = z.len();
    let k = 0.797_884_6_f32;
    if threads <= 1 || n < 8192 {
        for i in 0..n {
            let v = z[i];
            let t = tanh_buf[i];
            let dt = (1.0 - t * t) * k * (1.0 + 3.0 * 0.044_715 * v * v);
            dz[i] = da[i] * (0.5 * (1.0 + t) + 0.5 * v * dt);
        }
        return;
    }
    let chunk = (n + threads - 1) / threads;
    thread::scope(|s| {
        for (((zc, tc), dac), dzc) in z
            .chunks(chunk)
            .zip(tanh_buf.chunks(chunk))
            .zip(da.chunks(chunk))
            .zip(dz.chunks_mut(chunk))
        {
            s.spawn(move || {
                for i in 0..zc.len() {
                    let v = zc[i];
                    let t = tc[i];
                    let dt = (1.0 - t * t) * k * (1.0 + 3.0 * 0.044_715 * v * v);
                    dzc[i] = dac[i] * (0.5 * (1.0 + t) + 0.5 * v * dt);
                }
            });
        }
    });
}

struct Rng(u64);
impl Rng {
    fn next_f32(&mut self, scale: f32) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        let u = ((x >> 40) as f32) / ((1u64 << 24) as f32);
        (u - 0.5) * 2.0 * scale
    }
}

#[allow(dead_code)]
struct BlockParams {
    c: usize,
    exp: usize,
    dw_w: Vec<f32>, // [49, C] exact omr-wasm layout
    dw_b: Vec<f32>, // [C]
    pw1_w: Vec<f32>, // [C, exp*C] row-major for sgemm
    pw1_b: Vec<f32>, // [exp*C]
    pw2_w: Vec<f32>, // [exp*C, C]
    pw2_b: Vec<f32>, // [C]
    // grads
    d_dw_w: Vec<f32>,
    d_dw_b: Vec<f32>,
    d_pw1_w: Vec<f32>,
    d_pw1_b: Vec<f32>,
    d_pw2_w: Vec<f32>,
    d_pw2_b: Vec<f32>,
}

impl BlockParams {
    fn new(c: usize, exp: usize, rng: &mut Rng) -> Self {
        let h = c * exp;
        let pw1_std = (2.0 / c as f32).sqrt();
        let pw2_std = (2.0 / h as f32).sqrt();
        Self {
            c,
            exp,
            dw_w: (0..49 * c).map(|_| rng.next_f32(0.08)).collect(),
            dw_b: vec![0.0; c],
            pw1_w: (0..c * h).map(|_| rng.next_f32(pw1_std)).collect(),
            pw1_b: vec![0.0; h],
            pw2_w: (0..h * c).map(|_| rng.next_f32(pw2_std)).collect(),
            pw2_b: vec![0.0; c],
            d_dw_w: vec![0.0; 49 * c],
            d_dw_b: vec![0.0; c],
            d_pw1_w: vec![0.0; c * h],
            d_pw1_b: vec![0.0; h],
            d_pw2_w: vec![0.0; h * c],
            d_pw2_b: vec![0.0; c],
        }
    }

    fn sgd_step(&mut self, lr: f32) {
        for (w, g) in self.dw_w.iter_mut().zip(&self.d_dw_w) { *w -= lr * g; }
        for (w, g) in self.dw_b.iter_mut().zip(&self.d_dw_b) { *w -= lr * g; }
        for (w, g) in self.pw1_w.iter_mut().zip(&self.d_pw1_w) { *w -= lr * g; }
        for (w, g) in self.pw1_b.iter_mut().zip(&self.d_pw1_b) { *w -= lr * g; }
        for (w, g) in self.pw2_w.iter_mut().zip(&self.d_pw2_w) { *w -= lr * g; }
        for (w, g) in self.pw2_b.iter_mut().zip(&self.d_pw2_b) { *w -= lr * g; }
    }
}

struct Model {
    stem_w: Vec<f32>, // [32, 64]
    stem_b: Vec<f32>, // [64]
    d_stem_w: Vec<f32>,
    d_stem_b: Vec<f32>,
    ds_w: [Vec<f32>; 2], // [256,128], [512,256]
    ds_b: [Vec<f32>; 2],
    d_ds_w: [Vec<f32>; 2],
    d_ds_b: [Vec<f32>; 2],
    blocks: Vec<BlockParams>,
    head_w: Vec<f32>, // [256, num_classes]
    head_b: Vec<f32>,
    d_head_w: Vec<f32>,
    d_head_b: Vec<f32>,
    num_classes: usize,
}

impl Model {
    fn new(num_classes: usize, seed: u64) -> Self {
        assert!(num_classes % 16 == 0, "num_classes must be SIMD128 aligned");
        let mut rng = Rng(if seed == 0 { 42 } else { seed });
        let mut blocks = Vec::new();
        for &(nb, c, exp, _, _) in &STAGE_SPECS {
            for _ in 0..nb {
                blocks.push(BlockParams::new(c, exp, &mut rng));
            }
        }
        Self {
            stem_w: (0..32 * 64).map(|_| rng.next_f32((2.0 / 32.0f32).sqrt())).collect(),
            stem_b: vec![0.0; 64],
            d_stem_w: vec![0.0; 32 * 64],
            d_stem_b: vec![0.0; 64],
            ds_w: [
                (0..256 * 128).map(|_| rng.next_f32((2.0 / 256.0f32).sqrt())).collect(),
                (0..512 * 256).map(|_| rng.next_f32((2.0 / 512.0f32).sqrt())).collect(),
            ],
            ds_b: [vec![0.0; 128], vec![0.0; 256]],
            d_ds_w: [vec![0.0; 256 * 128], vec![0.0; 512 * 256]],
            d_ds_b: [vec![0.0; 128], vec![0.0; 256]],
            blocks,
            head_w: (0..256 * num_classes).map(|_| rng.next_f32((2.0 / 256.0f32).sqrt())).collect(),
            head_b: vec![0.0; num_classes],
            d_head_w: vec![0.0; 256 * num_classes],
            d_head_b: vec![0.0; num_classes],
            num_classes,
        }
    }

    fn export_safetensors_int8(&self, path: &str) -> Result<usize, String> {
        // Export header + symmetric per-channel INT8 tensors (matching omr-wasm/src/safetensors.rs).
        fn quant_tensor(name: &str, w: &[f32], out_c: usize, in_c: usize, entries: &mut Vec<(String, Vec<i8>, Vec<f32>, [usize; 2])>) {
            let mut q = vec![0i8; w.len()];
            let mut sc = vec![0f32; out_c];
            for o in 0..out_c {
                let mut mx = 1e-8f32;
                for i in 0..in_c {
                    mx = mx.max(w[i * out_c + o].abs());
                }
                let s = mx / 127.0;
                sc[o] = s;
                let inv = 1.0 / s;
                for i in 0..in_c {
                    let v = (w[i * out_c + o] * inv).round().clamp(-127.0, 127.0) as i8;
                    q[o * in_c + i] = v;
                }
            }
            entries.push((name.to_string(), q, sc, [out_c, in_c]));
        }

        let mut entries = Vec::new();
        quant_tensor("stem.w", &self.stem_w, 64, 32, &mut entries);
        quant_tensor("ds0.w", &self.ds_w[0], 128, 256, &mut entries);
        quant_tensor("ds1.w", &self.ds_w[1], 256, 512, &mut entries);
        let mut bi = 0usize;
        for (si, &(nb, c, exp, _, _)) in STAGE_SPECS.iter().enumerate() {
            for b in 0..nb {
                let p = &self.blocks[bi];
                bi += 1;
                quant_tensor(&format!("s{si}.b{b}.pw1.w"), &p.pw1_w, c * exp, c, &mut entries);
                quant_tensor(&format!("s{si}.b{b}.pw2.w"), &p.pw2_w, c, c * exp, &mut entries);
            }
        }
        quant_tensor("head.w", &self.head_w, self.num_classes, 256, &mut entries);

        let mut header = String::from("{");
        let mut payload = Vec::new();
        for (idx, (name, q, sc, shape)) in entries.iter().enumerate() {
            if idx > 0 { header.push(','); }
            let q_start = payload.len();
            payload.extend(q.iter().map(|&v| v as u8));
            let q_end = payload.len();
            let s_start = payload.len();
            for &f in sc { payload.extend_from_slice(&f.to_le_bytes()); }
            let s_end = payload.len();
            header.push_str(&format!(
                "\"{name}\":{{\"dtype\":\"I8\",\"shape\":[{},{}],\"data_offsets\":[{q_start},{q_end}]}},\
                 \"{name}.scale\":{{\"dtype\":\"F32\",\"shape\":[{}],\"data_offsets\":[{s_start},{s_end}]}}",
                shape[0], shape[1], shape[0]
            ));
        }
        header.push('}');
        let hb = header.as_bytes();
        let pad = (16 - ((8 + hb.len()) % 16)) % 16;
        let hlen = (hb.len() + pad) as u64;
        let mut file_bytes = Vec::with_capacity(8 + hlen as usize + payload.len());
        file_bytes.extend_from_slice(&hlen.to_le_bytes());
        file_bytes.extend_from_slice(hb);
        file_bytes.resize(8 + hlen as usize, b' ');
        file_bytes.extend_from_slice(&payload);
        fs::write(path, &file_bytes).map_err(|e| format!("write {path}: {e}"))?;
        Ok(file_bytes.len())
    }
}

fn dwconv7x7_fwd(
    x: &[f32],
    w: &[f32], // [49, C]
    b: &[f32], // [C]
    out: &mut [f32],
    _batch: usize,
    h: usize,
    w_dim: usize,
    c: usize,
) {
    let hw = h * w_dim;
    let sample_len = hw * c;
    thread::scope(|s| {
        for (bx, bo) in x.chunks(sample_len).zip(out.chunks_mut(sample_len)) {
            s.spawn(move || {
                for y in 0..h {
                    for xx in 0..w_dim {
                        let dst = &mut bo[(y * w_dim + xx) * c..(y * w_dim + xx + 1) * c];
                        dst.copy_from_slice(b);
                        for ky in 0..7usize {
                            let iy = y as isize + ky as isize - 3;
                            if iy < 0 || iy >= h as isize { continue; }
                            for kx in 0..7usize {
                                let ix = xx as isize + kx as isize - 3;
                                if ix < 0 || ix >= w_dim as isize { continue; }
                                let src = &bx[(iy as usize * w_dim + ix as usize) * c..(iy as usize * w_dim + ix as usize + 1) * c];
                                let kw = &w[(ky * 7 + kx) * c..(ky * 7 + kx + 1) * c];
                                for ch in 0..c { dst[ch] += src[ch] * kw[ch]; }
                            }
                        }
                    }
                }
            });
        }
    });
}
fn dwconv7x7_bwd(
    x: &[f32],
    w: &[f32],
    dout: &[f32],
    dx: &mut [f32],
    dw: &mut [f32],
    db: &mut [f32],
    _batch: usize,
    h: usize,
    w_dim: usize,
    c: usize,
) {
    let sample_len = h * w_dim * c;
    let dw_len = dw.len();
    let db_len = db.len();
    let partials: Vec<(Vec<f32>, Vec<f32>)> = thread::scope(|s| {
        let mut handles = Vec::new();
        for ((bx, bdout), bdx) in x.chunks(sample_len).zip(dout.chunks(sample_len)).zip(dx.chunks_mut(sample_len)) {
            handles.push(s.spawn(move || {
                bdx.fill(0.0);
                let mut ldw = vec![0.0f32; dw_len];
                let mut ldb = vec![0.0f32; db_len];
                for y in 0..h {
                    for xx in 0..w_dim {
                        let g = &bdout[(y * w_dim + xx) * c..(y * w_dim + xx + 1) * c];
                        for ch in 0..c { ldb[ch] += g[ch]; }
                        for ky in 0..7usize {
                            let iy = y as isize + ky as isize - 3;
                            if iy < 0 || iy >= h as isize { continue; }
                            for kx in 0..7usize {
                                let ix = xx as isize + kx as isize - 3;
                                if ix < 0 || ix >= w_dim as isize { continue; }
                                let s_off = (iy as usize * w_dim + ix as usize) * c;
                                let k_off = (ky * 7 + kx) * c;
                                for ch in 0..c {
                                    ldw[k_off + ch] += bx[s_off + ch] * g[ch];
                                    bdx[s_off + ch] += w[k_off + ch] * g[ch];
                                }
                            }
                        }
                    }
                }
                (ldw, ldb)
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    dw.fill(0.0);
    db.fill(0.0);
    for (ldw, ldb) in partials {
        for (d, v) in dw.iter_mut().zip(ldw) { *d += v; }
        for (d, v) in db.iter_mut().zip(ldb) { *d += v; }
    }
}
fn patchify_4x4(inp: &[f32], out: &mut [f32], batch: usize) {
    // [B, 64, 48, 2] -> [B*16*12, 32]
    let mut tok = 0usize;
    for b in 0..batch {
        let base = b * IN_H * IN_W * IN_C;
        for gy in 0..16usize {
            for gx in 0..12usize {
                let dst = &mut out[tok * 32..(tok + 1) * 32];
                let mut o = 0;
                for dy in 0..4usize {
                    for dx in 0..4usize {
                        let off = base + ((gy * 4 + dy) * IN_W + (gx * 4 + dx)) * IN_C;
                        dst[o] = inp[off];
                        dst[o + 1] = inp[off + 1];
                        o += 2;
                    }
                }
                tok += 1;
            }
        }
    }
}

fn patchify_2x2(inp: &[f32], out: &mut [f32], batch: usize, h: usize, w: usize, c: usize) {
    let oh = h / 2;
    let ow = w / 2;
    let k = 4 * c;
    let mut tok = 0usize;
    for b in 0..batch {
        let base = b * h * w * c;
        for gy in 0..oh {
            for gx in 0..ow {
                let dst = &mut out[tok * k..(tok + 1) * k];
                let mut o = 0;
                for dy in 0..2usize {
                    for dx in 0..2usize {
                        let off = base + ((gy * 2 + dy) * w + (gx * 2 + dx)) * c;
                        dst[o..o + c].copy_from_slice(&inp[off..off + c]);
                        o += c;
                    }
                }
                tok += 1;
            }
        }
    }
}

fn unpatchify_2x2(dout: &[f32], dinp: &mut [f32], batch: usize, h: usize, w: usize, c: usize) {
    let oh = h / 2;
    let ow = w / 2;
    let k = 4 * c;
    let mut tok = 0usize;
    for b in 0..batch {
        let base = b * h * w * c;
        for gy in 0..oh {
            for gx in 0..ow {
                let src = &dout[tok * k..(tok + 1) * k];
                let mut o = 0;
                for dy in 0..2usize {
                    for dx in 0..2usize {
                        let off = base + ((gy * 2 + dy) * w + (gx * 2 + dx)) * c;
                        dinp[off..off + c].copy_from_slice(&src[o..o + c]);
                        o += c;
                    }
                }
                tok += 1;
            }
        }
    }
}

#[derive(Default)]
struct Phases {
    stem_ds: f64,
    dwconv: f64,
    pw_gemm: f64,
    gelu: f64,
    head: f64,
    optim: f64,
}

fn run_step(
    model: &mut Model,
    x_img: &[f32],
    labels: &[usize],
    batch: usize,
    lr: f32,
    threads: usize,
    ph: &mut Phases,
) -> f32 {
    let nc = model.num_classes;

    // 1) Stem 4x4/s4: [B,64,48,2] -> [B*192, 64]
    let t0 = Instant::now();
    let mut stem_in = vec![0.0f32; batch * 192 * 32];
    patchify_4x4(x_img, &mut stem_in, batch);
    let mut act = vec![0.0f32; batch * 192 * 64];
    sgemm_rm(false, false, batch * 192, 64, 32, 1.0, &stem_in, &model.stem_w, 0.0, &mut act);
    for t in 0..(batch * 192) {
        let r = &mut act[t * 64..(t + 1) * 64];
        for c in 0..64 { r[c] += model.stem_b[c]; }
    }
    ph.stem_ds += t0.elapsed().as_secs_f64() * 1000.0;

    // Save activations for backward
    let mut block_in: Vec<Vec<f32>> = Vec::with_capacity(model.blocks.len());
    let mut block_dw: Vec<Vec<f32>> = Vec::with_capacity(model.blocks.len());
    let mut block_z1: Vec<Vec<f32>> = Vec::with_capacity(model.blocks.len());
    let mut block_th: Vec<Vec<f32>> = Vec::with_capacity(model.blocks.len());
    let mut block_a1: Vec<Vec<f32>> = Vec::with_capacity(model.blocks.len());
    let mut ds_in: Vec<Vec<f32>> = Vec::with_capacity(2);

    let mut bi = 0usize;
    for (si, &(nb, c, exp, h, w)) in STAGE_SPECS.iter().enumerate() {
        if si > 0 {
            let td = Instant::now();
            let (prev_c, prev_h, prev_w) = (STAGE_SPECS[si - 1].1, STAGE_SPECS[si - 1].3, STAGE_SPECS[si - 1].4);
            let toks = batch * h * w;
            let k = 4 * prev_c;
            let mut din = vec![0.0f32; toks * k];
            patchify_2x2(&act, &mut din, batch, prev_h, prev_w, prev_c);
            let mut next_act = vec![0.0f32; toks * c];
            sgemm_rm(false, false, toks, c, k, 1.0, &din, &model.ds_w[si - 1], 0.0, &mut next_act);
            for t in 0..toks {
                let r = &mut next_act[t * c..(t + 1) * c];
                for ch in 0..c { r[ch] += model.ds_b[si - 1][ch]; }
            }
            ds_in.push(din);
            act = next_act;
            ph.stem_ds += td.elapsed().as_secs_f64() * 1000.0;
        }
        let toks = batch * h * w;
        let hid = c * exp;
        for _ in 0..nb {
            let p = &model.blocks[bi];
            let tdw = Instant::now();
            let mut dw = vec![0.0f32; toks * c];
            dwconv7x7_fwd(&act, &p.dw_w, &p.dw_b, &mut dw, batch, h, w, c);
            ph.dwconv += tdw.elapsed().as_secs_f64() * 1000.0;

            let tp1 = Instant::now();
            let mut z1 = vec![0.0f32; toks * hid];
            sgemm_rm(false, false, toks, hid, c, 1.0, &dw, &p.pw1_w, 0.0, &mut z1);
            for t in 0..toks {
                let r = &mut z1[t * hid..(t + 1) * hid];
                for j in 0..hid { r[j] += p.pw1_b[j]; }
            }
            ph.pw_gemm += tp1.elapsed().as_secs_f64() * 1000.0;

            let tg = Instant::now();
            let mut a1 = vec![0.0f32; toks * hid];
            let mut th = vec![0.0f32; toks * hid];
            gelu_fwd_par(&z1, &mut a1, &mut th, threads);
            ph.gelu += tg.elapsed().as_secs_f64() * 1000.0;

            let tp2 = Instant::now();
            let mut out = act.clone();
            sgemm_rm(false, false, toks, c, hid, 1.0, &a1, &p.pw2_w, 1.0, &mut out);
            for t in 0..toks {
                let r = &mut out[t * c..(t + 1) * c];
                for ch in 0..c { r[ch] += p.pw2_b[ch]; }
            }
            ph.pw_gemm += tp2.elapsed().as_secs_f64() * 1000.0;

            block_in.push(act);
            block_dw.push(dw);
            block_z1.push(z1);
            block_th.push(th);
            block_a1.push(a1);
            act = out;
            bi += 1;
        }
    }

    // 2) GAP + Linear head + Softmax CE loss
    let thd = Instant::now();
    let mut pooled = vec![0.0f32; batch * 256];
    let hw2 = 4 * 3;
    for b in 0..batch {
        let pd = &mut pooled[b * 256..(b + 1) * 256];
        for t in 0..hw2 {
            let src = &act[(b * hw2 + t) * 256..(b * hw2 + t + 1) * 256];
            for ch in 0..256 { pd[ch] += src[ch]; }
        }
        let inv = 1.0 / (hw2 as f32);
        for ch in 0..256 { pd[ch] *= inv; }
    }
    let mut logits = vec![0.0f32; batch * nc];
    sgemm_rm(false, false, batch, nc, 256, 1.0, &pooled, &model.head_w, 0.0, &mut logits);
    for b in 0..batch {
        let r = &mut logits[b * nc..(b + 1) * nc];
        for j in 0..nc { r[j] += model.head_b[j]; }
    }
    let mut dlogits = vec![0.0f32; batch * nc];
    let mut loss = 0.0f32;
    let inv_b = 1.0 / (batch as f32);
    for b in 0..batch {
        let r = &logits[b * nc..(b + 1) * nc];
        let mx = r.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut sum = 0.0f32;
        let dr = &mut dlogits[b * nc..(b + 1) * nc];
        for j in 0..nc {
            let e = (r[j] - mx).exp();
            dr[j] = e;
            sum += e;
        }
        let p_y = dr[labels[b]] / sum;
        loss -= p_y.max(1e-7).ln();
        for j in 0..nc {
            let prob = dr[j] / sum;
            dr[j] = (prob - if j == labels[b] { 1.0 } else { 0.0 }) * inv_b;
        }
    }
    loss *= inv_b;

    sgemm_rm(true, false, 256, nc, batch, 1.0, &pooled, &dlogits, 0.0, &mut model.d_head_w);
    model.d_head_b.fill(0.0);
    for b in 0..batch {
        for j in 0..nc { model.d_head_b[j] += dlogits[b * nc + j]; }
    }
    let mut dpooled = vec![0.0f32; batch * 256];
    sgemm_rm(false, true, batch, 256, nc, 1.0, &dlogits, &model.head_w, 0.0, &mut dpooled);
    let mut dact = vec![0.0f32; batch * hw2 * 256];
    let inv_hw = 1.0 / (hw2 as f32);
    for b in 0..batch {
        for t in 0..hw2 {
            let dst = &mut dact[(b * hw2 + t) * 256..(b * hw2 + t + 1) * 256];
            for ch in 0..256 { dst[ch] = dpooled[b * 256 + ch] * inv_hw; }
        }
    }
    ph.head += thd.elapsed().as_secs_f64() * 1000.0;

    // 3) Backward through stages
    bi = model.blocks.len();
    for si in (0..STAGE_SPECS.len()).rev() {
        let (nb, c, exp, h, w) = STAGE_SPECS[si];
        let toks = batch * h * w;
        let hid = c * exp;
        for _ in 0..nb {
            bi -= 1;
            let p = &mut model.blocks[bi];
            let tp = Instant::now();
            sgemm_rm(true, false, hid, c, toks, 1.0, &block_a1[bi], &dact, 0.0, &mut p.d_pw2_w);
            p.d_pw2_b.fill(0.0);
            for t in 0..toks {
                for ch in 0..c { p.d_pw2_b[ch] += dact[t * c + ch]; }
            }
            let mut da1 = vec![0.0f32; toks * hid];
            sgemm_rm(false, true, toks, hid, c, 1.0, &dact, &p.pw2_w, 0.0, &mut da1);
            ph.pw_gemm += tp.elapsed().as_secs_f64() * 1000.0;

            let tg = Instant::now();
            let mut dz1 = vec![0.0f32; toks * hid];
            gelu_bwd_par(&block_z1[bi], &block_th[bi], &da1, &mut dz1, threads);
            ph.gelu += tg.elapsed().as_secs_f64() * 1000.0;

            let tp1 = Instant::now();
            sgemm_rm(true, false, c, hid, toks, 1.0, &block_dw[bi], &dz1, 0.0, &mut p.d_pw1_w);
            p.d_pw1_b.fill(0.0);
            for t in 0..toks {
                for j in 0..hid { p.d_pw1_b[j] += dz1[t * hid + j]; }
            }
            let mut ddw = vec![0.0f32; toks * c];
            sgemm_rm(false, true, toks, c, hid, 1.0, &dz1, &p.pw1_w, 0.0, &mut ddw);
            ph.pw_gemm += tp1.elapsed().as_secs_f64() * 1000.0;

            let tdw = Instant::now();
            let mut dskip = vec![0.0f32; toks * c];
            dwconv7x7_bwd(
                &block_in[bi],
                &p.dw_w,
                &ddw,
                &mut dskip,
                &mut p.d_dw_w,
                &mut p.d_dw_b,
                batch,
                h,
                w,
                c,
            );
            for i in 0..toks * c { dact[i] += dskip[i]; }
            ph.dwconv += tdw.elapsed().as_secs_f64() * 1000.0;
        }
        if si > 0 {
            let td = Instant::now();
            let (prev_c, prev_h, prev_w) = (STAGE_SPECS[si - 1].1, STAGE_SPECS[si - 1].3, STAGE_SPECS[si - 1].4);
            let k = 4 * prev_c;
            sgemm_rm(true, false, k, c, toks, 1.0, &ds_in[si - 1], &dact, 0.0, &mut model.d_ds_w[si - 1]);
            model.d_ds_b[si - 1].fill(0.0);
            for t in 0..toks {
                for ch in 0..c { model.d_ds_b[si - 1][ch] += dact[t * c + ch]; }
            }
            let mut ddin = vec![0.0f32; toks * k];
            sgemm_rm(false, true, toks, k, c, 1.0, &dact, &model.ds_w[si - 1], 0.0, &mut ddin);
            let mut prev_dact = vec![0.0f32; batch * prev_h * prev_w * prev_c];
            unpatchify_2x2(&ddin, &mut prev_dact, batch, prev_h, prev_w, prev_c);
            dact = prev_dact;
            ph.stem_ds += td.elapsed().as_secs_f64() * 1000.0;
        }
    }

    // Stem backward
    let ts = Instant::now();
    sgemm_rm(true, false, 32, 64, batch * 192, 1.0, &stem_in, &dact, 0.0, &mut model.d_stem_w);
    model.d_stem_b.fill(0.0);
    for t in 0..(batch * 192) {
        for ch in 0..64 { model.d_stem_b[ch] += dact[t * 64 + ch]; }
    }
    ph.stem_ds += ts.elapsed().as_secs_f64() * 1000.0;

    // 4) SGD update
    let to = Instant::now();
    for (w, g) in model.stem_w.iter_mut().zip(&model.d_stem_w) { *w -= lr * g; }
    for (w, g) in model.stem_b.iter_mut().zip(&model.d_stem_b) { *w -= lr * g; }
    for i in 0..2 {
        for (w, g) in model.ds_w[i].iter_mut().zip(&model.d_ds_w[i]) { *w -= lr * g; }
        for (w, g) in model.ds_b[i].iter_mut().zip(&model.d_ds_b[i]) { *w -= lr * g; }
    }
    for blk in &mut model.blocks { blk.sgd_step(lr); }
    for (w, g) in model.head_w.iter_mut().zip(&model.d_head_w) { *w -= lr * g; }
    for (w, g) in model.head_b.iter_mut().zip(&model.d_head_b) { *w -= lr * g; }
    ph.optim += to.elapsed().as_secs_f64() * 1000.0;

    loss
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let smoke = args.iter().any(|a| a == "--smoke");
    let batch = if smoke { 2 } else { 32 };
    let iters = if smoke { 3 } else { 15 };
    let warmup = if smoke { 1 } else { 3 };
    let num_classes = 64usize;
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let lr = 0.05f32;

    let mut model = Model::new(num_classes, 42);
    let mut rng = Rng(12345);
    let x_img: Vec<f32> = (0..batch * IN_H * IN_W * IN_C).map(|_| rng.next_f32(1.0)).collect();
    let labels: Vec<usize> = (0..batch).map(|i| i % num_classes).collect();

    let mut discard = Phases::default();
    for _ in 0..warmup {
        let _ = run_step(&mut model, &x_img, &labels, batch, lr, threads, &mut discard);
    }

    let mut ph = Phases::default();
    let t0 = Instant::now();
    let mut first_loss = 0.0f32;
    let mut last_loss = 0.0f32;
    for i in 0..iters {
        let l = run_step(&mut model, &x_img, &labels, batch, lr, threads, &mut ph);
        if i == 0 { first_loss = l; }
        last_loss = l;
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let ms_per_step = elapsed_ms / iters as f64;
    let img_per_sec = batch as f64 * 1000.0 / ms_per_step;

    let mut export_note = String::new();
    if let Some(pos) = args.iter().position(|a| a == "--export") {
        if let Some(path) = args.get(pos + 1) {
            let bytes = model.export_safetensors_int8(path).expect("export safetensors");
            export_note = format!(" export_bytes={bytes}");
        }
    }

    println!(
        "CONVNEXT_T2A_ACCEL_OK batch={batch} classes={num_classes} threads={threads} iters={iters} ms_per_step={ms_per_step:.3} img_per_sec={img_per_sec:.1} loss={first_loss:.4}->{last_loss:.4}{export_note}"
    );
    println!(
        "PHASE_BREAKDOWN stem_ds_ms={:.3} dwconv_ms={:.3} pw_gemm_ms={:.3} gelu_ms={:.3} head_ms={:.3} optim_ms={:.3}",
        ph.stem_ds / iters as f64,
        ph.dwconv / iters as f64,
        ph.pw_gemm / iters as f64,
        ph.gelu / iters as f64,
        ph.head / iters as f64,
        ph.optim / iters as f64,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_convnext_t2a_reduces_loss_and_exports_aligned_safetensors() {
        let mut model = Model::new(32, 7);
        let mut rng = Rng(99);
        let batch = 2;
        let x: Vec<f32> = (0..batch * IN_H * IN_W * IN_C).map(|_| rng.next_f32(1.0)).collect();
        let labels = vec![3usize, 17usize];
        let mut ph = Phases::default();
        let l0 = run_step(&mut model, &x, &labels, batch, 0.08, 2, &mut ph);
        let mut l_last = l0;
        for _ in 0..4 {
            l_last = run_step(&mut model, &x, &labels, batch, 0.08, 2, &mut ph);
        }
        assert!(l_last < l0, "expected full ConvNeXt-Tiny-T2a loss drop: {l0} -> {l_last}");
        let tmp = std::env::temp_dir().join("t2a_test.safetensors");
        let sz = model.export_safetensors_int8(tmp.to_str().unwrap()).unwrap();
        assert!(sz > 100_000, "unexpected tiny safetensors size: {sz}");
        let _ = fs::remove_file(tmp);
    }
}
