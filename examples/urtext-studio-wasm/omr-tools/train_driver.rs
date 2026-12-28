// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency, #![forbid(unsafe_code)] pure Rust training orchestrator
// for Urtext Studio OMR (ConvNeXt-Tiny-T2a, 32 classes, UMC1 shards).
//
// Drives any `--ipc-worker` binary speaking the fixed 32-byte UMW1/UAK1
// binary protocol over stdin/stdout pipes using:
//   - `OpCode::TrainBatch` (1..=255 steps/cmd -> 16x-64x fewer syscalls)
//   - `FLAG_NO_ACK` async coalescing until sync checkpoint/final batch
//   - Linear warmup + cosine LR decay matching `t2a_metal_trainer.m`
//
// Includes `--mock-worker` and `--self-test` modes to verify full
// end-to-end parent<->child OS pipe IPC on both Linux CI and macOS.

#![forbid(unsafe_code)]

use std::env;
use std::f32::consts::PI;
use std::io::{self, Read, Write};
use std::process::{self, ChildStdin, ChildStdout, Command, Stdio};

const FRAME_BYTES: usize = 32;
const CMD_MAGIC: u32 = 0x3157_4D55; // "UMW1" LE
const ACK_MAGIC: u32 = 0x314B_4155; // "UAK1" LE
const FLAG_NO_ACK: u16 = 1 << 0;

const OP_PING: u16 = 0;
const OP_TRAIN_STEP: u16 = 1;
const OP_SAVE_TEACHER: u16 = 2;
const OP_EXPORT_MPBD: u16 = 3;
const OP_SHUTDOWN: u16 = 4;
const OP_TRAIN_BATCH: u16 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cmd {
    op: u16,
    flags: u16,
    step: u32,
    lr: f32,
    batch_size: u32,
    planes: u32,
    seed: u64,
}

impl Cmd {
    fn train_batch(step: u32, steps: u8, lr: f32, batch_size: u32, planes: u32, seed: u64, no_ack: bool) -> Self {
        let mut flags = (steps as u16) << 8;
        if no_ack {
            flags |= FLAG_NO_ACK;
        }
        Self {
            op: OP_TRAIN_BATCH,
            flags,
            step,
            lr,
            batch_size,
            planes,
            seed,
        }
    }

    fn simple(op: u16, planes: u32, seed: u64) -> Self {
        Self {
            op,
            flags: 0,
            step: 0,
            lr: 0.0,
            batch_size: 0,
            planes,
            seed,
        }
    }

    fn is_no_ack(self) -> bool {
        (self.flags & FLAG_NO_ACK) != 0
    }

    fn step_count(self) -> u32 {
        match self.op {
            OP_TRAIN_STEP => 1,
            OP_TRAIN_BATCH => ((self.flags >> 8) & 0xFF) as u32,
            _ => 0,
        }
    }

    fn encode(self) -> [u8; FRAME_BYTES] {
        let mut b = [0u8; FRAME_BYTES];
        b[0..4].copy_from_slice(&CMD_MAGIC.to_le_bytes());
        b[4..6].copy_from_slice(&self.op.to_le_bytes());
        b[6..8].copy_from_slice(&self.flags.to_le_bytes());
        b[8..12].copy_from_slice(&self.step.to_le_bytes());
        b[12..16].copy_from_slice(&self.lr.to_le_bytes());
        b[16..20].copy_from_slice(&self.batch_size.to_le_bytes());
        b[20..24].copy_from_slice(&self.planes.to_le_bytes());
        b[24..32].copy_from_slice(&self.seed.to_le_bytes());
        b
    }

    fn decode(b: &[u8; FRAME_BYTES]) -> Result<Self, &'static str> {
        let magic = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if magic != CMD_MAGIC {
            return Err("bad UMW1 magic");
        }
        let op = u16::from_le_bytes([b[4], b[5]]);
        if op > OP_TRAIN_BATCH {
            return Err("invalid opcode");
        }
        let flags = u16::from_le_bytes([b[6], b[7]]);
        if op == OP_TRAIN_BATCH && ((flags >> 8) & 0xFF) == 0 {
            return Err("TrainBatch with 0 steps");
        }
        Ok(Self {
            op,
            flags,
            step: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            lr: f32::from_le_bytes([b[12], b[13], b[14], b[15]]),
            batch_size: u32::from_le_bytes([b[16], b[17], b[18], b[19]]),
            planes: u32::from_le_bytes([b[20], b[21], b[22], b[23]]),
            seed: u64::from_le_bytes([b[24], b[25], b[26], b[27], b[28], b[29], b[30], b[31]]),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ack {
    status: u32,
    step: u32,
    loss: f32,
    step_ms: f32,
}

impl Ack {
    fn encode(self) -> [u8; FRAME_BYTES] {
        let mut b = [0u8; FRAME_BYTES];
        b[0..4].copy_from_slice(&ACK_MAGIC.to_le_bytes());
        b[4..8].copy_from_slice(&self.status.to_le_bytes());
        b[8..12].copy_from_slice(&self.step.to_le_bytes());
        b[12..16].copy_from_slice(&self.loss.to_le_bytes());
        b[16..20].copy_from_slice(&self.step_ms.to_le_bytes());
        b
    }

    fn decode(b: &[u8; FRAME_BYTES]) -> Result<Self, &'static str> {
        let magic = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if magic != ACK_MAGIC {
            return Err("bad UAK1 magic");
        }
        Ok(Self {
            status: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            step: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            loss: f32::from_le_bytes([b[12], b[13], b[14], b[15]]),
            step_ms: f32::from_le_bytes([b[16], b[17], b[18], b[19]]),
        })
    }
}

/// Linear warmup + cosine LR decay schedule matching `t2a_metal_trainer.m`.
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

pub fn schedule_lr(step: u32, warmup: u32, total: u32, base_lr: f32, min_lr: f32) -> f32 {
    if total == 0 {
        return min_lr;
    }
    if step < warmup && warmup > 0 {
        let frac = ((step + 1) as f32) / (warmup as f32);
        return (base_lr * frac).max(min_lr);
    }
    let decay_steps = total.saturating_sub(warmup).max(1);
    let progress = ((step.saturating_sub(warmup)) as f32 / (decay_steps as f32)).clamp(0.0, 1.0);
    let cosine = 0.5 * (1.0 + (PI * progress).cos());
    min_lr + (base_lr - min_lr) * cosine
}

fn send_cmd(stdin: &mut ChildStdin, cmd: Cmd) -> io::Result<()> {
    stdin.write_all(&cmd.encode())?;
    stdin.flush()
}

fn recv_ack(stdout: &mut ChildStdout) -> io::Result<Ack> {
    let mut buf = [0u8; FRAME_BYTES];
    stdout.read_exact(&mut buf)?;
    Ack::decode(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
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
        let cmd = Cmd::decode(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        match cmd.op {
            OP_PING => {
                stdout.write_all(&Ack { status: 0, step: last_step, loss, step_ms: 0.0 }.encode())?;
                stdout.flush()?;
            }
            OP_TRAIN_STEP | OP_TRAIN_BATCH => {
                let n = cmd.step_count();
                for i in 0..n {
                    last_step = cmd.step + i;
                    // Deterministic monotonic decay proxy for pipe verification
                    loss = (loss * 0.992).max(0.15);
                }
                if !cmd.is_no_ack() {
                    stdout.write_all(&Ack { status: 0, step: last_step, loss, step_ms: 0.0 }.encode())?;
                    stdout.flush()?;
                }
            }
            OP_SAVE_TEACHER | OP_EXPORT_MPBD => {
                stdout.write_all(&Ack { status: 0, step: last_step, loss, step_ms: 0.0 }.encode())?;
                stdout.flush()?;
            }
            OP_SHUTDOWN => {
                stdout.write_all(&Ack { status: 0, step: last_step, loss, step_ms: 0.0 }.encode())?;
                stdout.flush()?;
                break;
            }
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "unknown op")),
        }
    }
    Ok(())
}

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
) -> io::Result<(Ack, u32, u32)> {
    let mut child = Command::new(worker_bin)
        .args(worker_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let mut stdout = child.stdout.take().expect("piped stdout");

    send_cmd(&mut stdin, Cmd::simple(OP_PING, planes, seed))?;
    let ping = recv_ack(&mut stdout)?;
    if ping.status != 0 {
        return Err(io::Error::new(io::ErrorKind::Other, "worker ping failed"));
    }

    let mut step = 0u32;
    let mut cmd_frames = 0u32;
    let mut sync_acks = 0u32;
    let mut last_ack = ping;

    while step < total_steps {
        let rem = (total_steps - step).min(batch_k as u32) as u8;
        let is_last = step + (rem as u32) >= total_steps;
        let lr = schedule_lr(step, warmup, total_steps, base_lr, min_lr);
        let cmd = Cmd::train_batch(step, rem, lr, batch_size, planes, seed, !is_last);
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
        send_cmd(&mut stdin, Cmd::simple(OP_SAVE_TEACHER, planes, seed))?;
        let ack = recv_ack(&mut stdout)?;
        if ack.status != 0 {
            return Err(io::Error::new(io::ErrorKind::Other, "save teacher failed"));
        }
        last_ack = ack;
        sync_acks += 1;
    }
    if export_mpbd {
        send_cmd(&mut stdin, Cmd::simple(OP_EXPORT_MPBD, planes, seed))?;
        let ack = recv_ack(&mut stdout)?;
        if ack.status != 0 {
            return Err(io::Error::new(io::ErrorKind::Other, "export mpbd failed"));
        }
        last_ack = ack;
        sync_acks += 1;
    }

    send_cmd(&mut stdin, Cmd::simple(OP_SHUTDOWN, planes, seed))?;
    let shut = recv_ack(&mut stdout)?;
    if shut.status != 0 {
        return Err(io::Error::new(io::ErrorKind::Other, "shutdown failed"));
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(io::Error::new(io::ErrorKind::Other, "worker exited non-zero"));
    }
    Ok((last_ack, cmd_frames, sync_acks))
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

    let self_test = args.iter().any(|a| a == "--self-test");
    if self_test {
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
        assert_eq!(cmd_frames, 4);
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

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--worker" if i + 1 < args.len() => {
                worker = args[i + 1].clone();
                i += 2;
            }
            "--steps" if i + 1 < args.len() => {
                total_steps = args[i + 1].parse().unwrap_or(128);
                i += 2;
            }
            "--warmup" if i + 1 < args.len() => {
                warmup = args[i + 1].parse().unwrap_or(8);
                i += 2;
            }
            "--batch-k" if i + 1 < args.len() => {
                batch_k = args[i + 1].parse().unwrap_or(32).max(1);
                i += 2;
            }
            "--batch-size" if i + 1 < args.len() => {
                batch_size = args[i + 1].parse().unwrap_or(256);
                i += 2;
            }
            "--planes" if i + 1 < args.len() => {
                planes = args[i + 1].parse().unwrap_or(3);
                i += 2;
            }
            "--lr" if i + 1 < args.len() => {
                base_lr = args[i + 1].parse().unwrap_or(2e-3);
                i += 2;
            }
            "--min-lr" if i + 1 < args.len() => {
                min_lr = args[i + 1].parse().unwrap_or(1e-4);
                i += 2;
            }
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or(1337);
                i += 2;
            }
            "--save-teacher" => {
                save_teacher = true;
                i += 1;
            }
            "--export-mpbd" => {
                export_mpbd = true;
                i += 1;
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
        &[String::from("--ipc-worker")],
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
    println!(
        "TRAIN_DRIVER_OK steps={total_steps} batch_k={batch_k} cmd_frames={cmd_frames} sync_acks={sync_acks} last_step={} loss={:.4} step_ms={:.3}",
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
        assert!(w < peak && end < peak);
        assert!(validate_run_params(128, 32, 256, 2e-3, 1e-4).is_ok());
        assert!(validate_run_params(0, 32, 256, 2e-3, 1e-4).is_err());
        assert!(validate_run_params(128, 0, 256, 2e-3, 1e-4).is_err());
        assert!(validate_run_params(128, 32, 0, 2e-3, 1e-4).is_err());
        assert!(validate_run_params(128, 32, 256, f32::NAN, 1e-4).is_err());
        assert!(validate_run_params(128, 32, 256, 1e-4, 2e-3).is_err());
    }

    #[test]
    fn test_cmd_and_ack_codec_strict() {
        let c = Cmd::train_batch(32, 64, 1e-3, 256, 3, 99, true);
        assert_eq!(Cmd::decode(&c.encode()).unwrap(), c);
        assert!(c.is_no_ack());
        assert_eq!(c.step_count(), 64);

        let a = Ack { status: 0, step: 95, loss: 0.91, step_ms: 66.5 };
        assert_eq!(Ack::decode(&a.encode()).unwrap(), a);

        let mut bad = [0u8; FRAME_BYTES];
        assert!(Cmd::decode(&bad).is_err());
        bad[0..4].copy_from_slice(&CMD_MAGIC.to_le_bytes());
        bad[4..6].copy_from_slice(&OP_TRAIN_BATCH.to_le_bytes());
        assert!(Cmd::decode(&bad).is_err());
    }
}
