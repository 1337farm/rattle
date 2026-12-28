// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Minimal Burn v0.22 training-step POC for Urtext Studio OMR ConvNeXt-Tiny-T2a block:
//   batch B, C=128 channels, H=16, W=12 (stage 1 spatial dims for 64x48 input)
//   forward: PW1 (C -> 3C) -> GELU -> PW2 (3C -> C) -> residual -> MSE loss
//   backward: autodiff gradient step + SGD update

use std::time::Instant;

use burn::backend::Autodiff;
use burn::module::Module;
use burn::nn::{Linear, LinearConfig};
use burn::optim::{Optimizer, SgdConfig, GradientsParams};
use burn::prelude::*;
use burn::tensor::activation::gelu;
use burn::tensor::backend::AutodiffBackend;

#[cfg(feature = "wgpu")]
type BaseBackend = burn::backend::Wgpu;
#[cfg(all(feature = "ndarray", not(feature = "wgpu")))]
type BaseBackend = burn::backend::NdArray;

type TrainBackend = Autodiff<BaseBackend>;

#[derive(Module, Debug)]
struct ConvNeXtMlpBlock<B: Backend> {
    pw1: Linear<B>,
    pw2: Linear<B>,
}

impl<B: Backend> ConvNeXtMlpBlock<B> {
    fn init(c: usize, exp: usize, device: &B::Device) -> Self {
        Self {
            pw1: LinearConfig::new(c, c * exp).init(device),
            pw2: LinearConfig::new(c * exp, c).init(device),
        }
    }

    fn forward(&self, x: Tensor<B, 2>) -> Tensor<B, 2> {
        let h = gelu(self.pw1.forward(x.clone()));
        self.pw2.forward(h) + x
    }
}

fn bench_train<B: AutodiffBackend>(device: &B::Device) {
    let batch: usize = 64;
    let h: usize = 16;
    let w: usize = 12;
    let c: usize = 128;
    let exp: usize = 3;
    let tokens = batch * h * w;
    let warmup = 5;
    let iters = 20;
    let lr = 1e-3;

    let mut model = ConvNeXtMlpBlock::<B>::init(c, exp, device);
    let mut optim = SgdConfig::new().init();

    let x = Tensor::<B, 2>::random([tokens, c], burn::tensor::Distribution::Uniform(-0.5, 0.5), device);
    let target = Tensor::<B, 2>::zeros([tokens, c], device);

    for _ in 0..warmup {
        let y = model.forward(x.clone());
        let diff = y - target.clone();
        let loss = (diff.clone() * diff).mean();
        let grads = GradientsParams::from_grads(loss.backward(), &model);
        model = optim.step(lr, model, grads);
    }

    let t0 = Instant::now();
    let mut last_loss = 0.0f32;
    for _ in 0..iters {
        let y = model.forward(x.clone());
        let diff = y - target.clone();
        let loss = (diff.clone() * diff).mean();
        last_loss = loss.clone().into_data().to_vec::<f32>().unwrap()[0];
        let grads = GradientsParams::from_grads(loss.backward(), &model);
        model = optim.step(lr, model, grads);
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let ms_per_step = elapsed_ms / (iters as f64);
    let img_per_sec = (batch as f64) * 1000.0 / ms_per_step;

    #[cfg(feature = "wgpu")]
    let backend_name = "burn-wgpu (Metal/Vulkan CubeCL)";
    #[cfg(all(feature = "ndarray", not(feature = "wgpu")))]
    let backend_name = "burn-ndarray (CPU)";

    println!(
        "BENCH_RESULT engine=\"{backend_name}\" batch={batch} tokens={tokens} c={c} exp={exp} iters={iters} ms_per_step={ms_per_step:.3} img_per_sec={img_per_sec:.1} last_loss={last_loss:.6}"
    );
}

fn main() {
    let device = Default::default();
    bench_train::<TrainBackend>(&device);
}
