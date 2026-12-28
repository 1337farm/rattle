// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency, #![forbid(unsafe_code)] pure Rust training orchestrator
// for Urtext Studio OMR (ConvNeXt-Tiny-T2a, 32 classes, UMC1 shards).
// Uses shared `ipc_wire.rs` so the 32B UMW1/UAK1 wire codec has zero drift.

#![forbid(unsafe_code)]

#[path = "ipc_wire.rs"]
mod ipc_wire;

use ipc_wire::{recv_ack, send_cmd, OpCode, WorkerAck, WorkerCmd, FRAME_BYTES};
use std::env;
use std::f32::consts::PI;
use std::io::{self, Read, Write};
use std::process::{self, Child, Command, Stdio};

/// Ensures child worker processes are cleanly killed and reaped on error paths.
struct ChildGuard {
    child: Option<Child>,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    fn finish(mut self) -> io::Result<process::ExitStatus> {
        let mut c = self.child.take().expect("child present");
        c.wait()
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

pub fn validate_run_params(
    total_steps: u32,
    batch_k: u8,
    batch_size: u32,
    base_lr: f32,
    min_lr: f32,
) -> Result<(), &'static str> {
    if total_steps == 0 {
        return Err("steps must be >= 1");
    }
    if batch_k == 0 {
        return Err("batch_k must be >= 1");
    }
    if batch_size == 0 {
        return Err("batch_size must be >= 1");
    }
    if !base_lr.is_finite() || base_lr <= 0.0 || !min_lr.is_finite() || min_lr < 0.0 {
        return Err("learning rates must be finite and positive");
    }
    if min_lr > base_lr {
        return Err("min_lr must be <= base_lr");
    }
    Ok(())
}

/// Linear warmup + cosine LR decay schedule matching `t2a_metal_trainer.m`.
pub fn schedule_lr(step: u32, warmup: u32, total: u32, base_lr: f32, min_lr: f32) -> f32 {
    if total == 0 {
        return min_lr;
    }
    if step < warmup && warmup > 0 {
        let frac = ((step + 1) as f32) / (warmup as f32);
        return (base_lr * frac).max(min_lr);
    }
    if total <= warmup {
        return min_lr;
    }
    let decay_steps = total - warmup;
    let progress = ((step.saturating_sub(warmup)) as f32 / (decay_steps as f32)).clamp(0.0, 1.0);
    let cosine = 0.5 * (1.0 + (PI * progress).cos());
    min_lr + (base_lr - min_lr) * cosine
}

fn run_mock_worker() -> io::Result<()> {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut buf = [0u8; FRAME_BYTES];
    let mut last_step = 0u32;
    let mut loss = 3.4607f32;

    loop {
        match stdin.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e),
        }
        let cmd = WorkerCmd::decode(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        match cmd.op {
            OpCode::Ping | OpCode::SaveTeacher | OpCode::ExportMpbd => {
                stdout.write_all(&WorkerAck::ok(last_step, loss, 0.0).encode())?;
                stdout.flush()?;
            }
            OpCode::TrainStep | OpCode::TrainBatch => {
                let n = cmd.step_count();
                for i in 0..n {
                    last_step = cmd
                        .step
                        .checked_add(i)
                        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "step overflow"))?;
                    loss = (loss * 0.992).max(0.15);
                }
                if !cmd.is_no_ack() {
                    stdout.write_all(&WorkerAck::ok(last_step, loss, 0.0).encode())?;
                    stdout.flush()?;
                }
            }
            OpCode::Shutdown => {
                stdout.write_all(&WorkerAck::ok(last_step, loss, 0.0).encode())?;
                stdout.flush()?;
                break;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn drive_worker(
    worker_bin: &str,
    worker_args: &[String],
    total_steps: u32,
    warmup: u32,
    batch_k: u8,
    batch_size: u32,
    planes: u32,
    base_lr: f32,
    min_lr: f32,
    seed: u64,
    save_teacher: bool,
    export_mpbd: bool,
) -> io::Result<(WorkerAck, u32, u32)> {
    let mut child = Command::new(worker_bin)
        .args(worker_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let mut stdout = child.stdout.take().expect("piped stdout");
    let guard = ChildGuard::new(child);

    send_cmd(&mut stdin, WorkerCmd::simple(OpCode::Ping, planes, seed))?;
    let ping = recv_ack(&mut stdout)?;
    if ping.status != 0 {
        return Err(io::Error::new(io::ErrorKind::Other, "worker ping failed"));
    }

    let mut step = 0u32;
    let mut cmd_frames = 0u32;
    let mut sync_acks = 0u32;
    let mut last_ack = ping;

    while step < total_steps {
        // Avoid staircase LR during linear warmup: step one-at-a-time while step < warmup.
        let chunk_cap = if step < warmup { 1u32 } else { batch_k as u32 };
        let rem = (total_steps - step).min(chunk_cap) as u8;
        let is_last = step + (rem as u32) >= total_steps;
        let lr = schedule_lr(step, warmup, total_steps, base_lr, min_lr);
        let cmd = WorkerCmd::train_batch(step, rem, lr, batch_size, planes, seed, !is_last)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        send_cmd(&mut stdin, cmd)?;
        cmd_frames += 1;
        if is_last {
            last_ack = recv_ack(&mut stdout)?;
            sync_acks += 1;
            if last_ack.status != 0 {
                return Err(io::Error::new(io::ErrorKind::Other, "train batch failed"));
            }
        }
        step += rem as u32;
    }

    if save_teacher {
        send_cmd(&mut stdin, WorkerCmd::simple(OpCode::SaveTeacher, planes, seed))?;
        let ack = recv_ack(&mut stdout)?;
        if ack.status != 0 {
            return Err(io::Error::new(io::ErrorKind::Other, "save teacher failed"));
        }
        sync_acks += 1;
    }
    if export_mpbd {
        send_cmd(&mut stdin, WorkerCmd::simple(OpCode::ExportMpbd, planes, seed))?;
        let ack = recv_ack(&mut stdout)?;
        if ack.status != 0 {
            return Err(io::Error::new(io::ErrorKind::Other, "export mpbd failed"));
        }
        sync_acks += 1;
    }

    send_cmd(&mut stdin, WorkerCmd::simple(OpCode::Shutdown, planes, seed))?;
    let shut = recv_ack(&mut stdout)?;
    if shut.status != 0 {
        return Err(io::Error::new(io::ErrorKind::Other, "shutdown failed"));
    }
    drop(stdin);
    drop(stdout);
    let status = guard.finish()?;
    if !status.success() {
        return Err(io::Error::new(io::ErrorKind::Other, "worker exited non-zero"));
    }
    Ok((last_ack, cmd_frames, sync_acks))
}

fn parse_arg<T: std::str::FromStr>(args: &[String], idx: usize, flag: &str) -> T {
    let val = args.get(idx).unwrap_or_else(|| {
        eprintln!("missing value for {flag}");
        process::exit(2);
    });
    val.parse::<T>().unwrap_or_else(|_| {
        eprintln!("invalid value for {flag}: {val}");
        process::exit(2);
    })
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--mock-worker") {
        if let Err(e) = run_mock_worker() {
            eprintln!("MOCK_WORKER_ERR: {e}");
            process::exit(1);
        }
        return;
    }

    if args.iter().any(|a| a == "--self-test") {
        let exe = env::current_exe().expect("current_exe");
        let exe_s = exe.to_string_lossy().to_string();
        let (ack, cmd_frames, sync_acks) = drive_worker(
            &exe_s,
            &[String::from("--mock-worker")],
            128,
            8,
            32,
            256,
            3,
            2e-3,
            1e-4,
            1337,
            true,
            true,
        )
        .unwrap_or_else(|e| {
            eprintln!("TRAIN_DRIVER_SELF_TEST_ERR: {e}");
            process::exit(1);
        });
        assert_eq!(ack.step, 127);
        assert_eq!(cmd_frames, 12); // 8 single-step linear warmup frames + ceil(120/32)=4 batched cosine frames
        assert!(ack.loss < 2.0, "expected loss decay, got {}", ack.loss);
        println!(
            "TRAIN_DRIVER_PIPE_OK steps=128 batch_k=32 cmd_frames={cmd_frames} sync_acks={sync_acks} last_step={} loss={:.4} syscall_reduction={}x unsafe=forbidden",
            ack.step,
            ack.loss,
            128 / cmd_frames
        );
        return;
    }

    let mut worker = String::new();
    let mut total_steps = 128u32;
    let mut warmup = 8u32;
    let mut batch_k = 32u8;
    let mut batch_size = 256u32;
    let mut planes = 3u32;
    let mut base_lr = 2e-3f32;
    let mut min_lr = 1e-4f32;
    let mut seed = 1337u64;
    let mut save_teacher = false;
    let mut export_mpbd = false;
    let mut worker_args = vec![String::from("--ipc-worker")];

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--worker" => {
                worker = args.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("missing value for --worker");
                    process::exit(2);
                });
                i += 2;
            }
            "--steps" => { total_steps = parse_arg(&args, i + 1, "--steps"); i += 2; }
            "--warmup" => { warmup = parse_arg(&args, i + 1, "--warmup"); i += 2; }
            "--batch-k" => { batch_k = parse_arg(&args, i + 1, "--batch-k"); i += 2; }
            "--batch-size" => { batch_size = parse_arg(&args, i + 1, "--batch-size"); i += 2; }
            "--planes" => { planes = parse_arg(&args, i + 1, "--planes"); i += 2; }
            "--lr" => { base_lr = parse_arg(&args, i + 1, "--lr"); i += 2; }
            "--min-lr" => { min_lr = parse_arg(&args, i + 1, "--min-lr"); i += 2; }
            "--seed" => { seed = parse_arg(&args, i + 1, "--seed"); i += 2; }
            "--save-teacher" => { save_teacher = true; i += 1; }
            "--export-mpbd" => { export_mpbd = true; i += 1; }
            "--worker-arg" => {
                let a = args.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("missing value for --worker-arg");
                    process::exit(2);
                });
                worker_args.push(a);
                i += 2;
            }
            other => {
                eprintln!("unknown arg: {other}");
                process::exit(2);
            }
        }
    }

    if worker.is_empty() {
        eprintln!("Usage: train_driver --self-test | --worker <path> [options]");
        process::exit(2);
    }
    if let Err(msg) = validate_run_params(total_steps, batch_k, batch_size, base_lr, min_lr) {
        eprintln!("invalid parameter: {msg}");
        process::exit(2);
    }
    let (ack, cmd_frames, sync_acks) = drive_worker(
        &worker,
        &worker_args,
        total_steps,
        warmup,
        batch_k,
        batch_size,
        planes,
        base_lr,
        min_lr,
        seed,
        save_teacher,
        export_mpbd,
    )
    .unwrap_or_else(|e| {
        eprintln!("TRAIN_DRIVER_ERR: {e}");
        process::exit(1);
    });
    let img_per_sec = if ack.step_ms > 0.0 {
        (batch_size as f32) * 1000.0 / ack.step_ms
    } else {
        0.0
    };
    println!(
        "TRAIN_DRIVER_OK steps={total_steps} batch_k={batch_k} cmd_frames={cmd_frames} sync_acks={sync_acks} last_step={} loss={:.4} step_ms={:.3} img_per_sec={img_per_sec:.1}",
        ack.step, ack.loss, ack.step_ms
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lr_warmup_and_cosine_bounds() {
        let base = 2e-3;
        let floor = 1e-4;
        let w = schedule_lr(0, 8, 128, base, floor);
        let peak = schedule_lr(8, 8, 128, base, floor);
        let end = schedule_lr(128, 8, 128, base, floor);
        assert!(w >= floor && w <= base);
        assert!((peak - base).abs() < 1e-6);
        assert!((end - floor).abs() < 1e-6);
        assert!((schedule_lr(8, 8, 8, base, floor) - floor).abs() < 1e-6);
        assert!(validate_run_params(128, 32, 256, 2e-3, 1e-4).is_ok());
        assert!(validate_run_params(0, 32, 256, 2e-3, 1e-4).is_err());
        assert!(validate_run_params(128, 0, 256, 2e-3, 1e-4).is_err());
        assert!(validate_run_params(128, 32, 0, 2e-3, 1e-4).is_err());
        assert!(validate_run_params(128, 32, 256, f32::NAN, 1e-4).is_err());
        assert!(validate_run_params(128, 32, 256, 1e-4, 2e-3).is_err());
    }

    #[test]
    fn test_shared_ipc_wire_codec() {
        let c = WorkerCmd::train_batch(32, 64, 1e-3, 256, 3, 99, true).unwrap();
        assert_eq!(WorkerCmd::decode(&c.encode()).unwrap(), c);
        assert!(c.is_no_ack());
        assert_eq!(c.step_count(), 64);

        let a = WorkerAck::ok(95, 0.91, 66.5);
        assert_eq!(WorkerAck::decode(&a.encode()).unwrap(), a);
    }
}
