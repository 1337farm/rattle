// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Minimal-overhead, zero-dependency, #![forbid(unsafe_code)] binary IPC
// protocol for driving an out-of-process Apple Metal/MPS GPU worker from
// pure safe Rust.
//
// Design (same fixed 32-byte frame):
//   - Zero tensor copying over pipes: the worker maps the UMC1 shard and
//     model buffers once in unified RAM at startup.
//   - Multi-step batching (`OpCode::TrainBatch`): one UMW1 command runs
//     1..=255 steps and emits one UAK1 summary (cuts syscalls 16x-64x).
//   - Async coalesced acks (`FLAG_NO_ACK = 1`): lets the GPU queue keep
//     executing without stalling on stdout reads between batches.

#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::time::Instant;

pub const FRAME_BYTES: usize = 32;
pub const CMD_MAGIC: u32 = 0x3157_4D55; // "UMW1" LE
pub const ACK_MAGIC: u32 = 0x314B_4155; // "UAK1" LE

/// When set in `WorkerCmd::flags`, the worker omits the `UAK1` reply so the
/// GPU command queue never stalls waiting for a host read.
pub const FLAG_NO_ACK: u16 = 1 << 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum OpCode {
    Ping = 0,
    TrainStep = 1,
    SaveTeacher = 2,
    ExportMpbd = 3,
    Shutdown = 4,
    TrainBatch = 5,
}

impl OpCode {
    pub fn from_u16(v: u16) -> Result<Self, &'static str> {
        match v {
            0 => Ok(Self::Ping),
            1 => Ok(Self::TrainStep),
            2 => Ok(Self::SaveTeacher),
            3 => Ok(Self::ExportMpbd),
            4 => Ok(Self::Shutdown),
            5 => Ok(Self::TrainBatch),
            _ => Err("invalid opcode"),
        }
    }
}

/// Wire layout (32 bytes LE):
///   [0..4]   magic       "UMW1"
///   [4..6]   op          OpCode (u16)
///   [6..8]   flags       bit 0 = FLAG_NO_ACK; bits 8..15 = batch_steps (1..=255 for TrainBatch)
///   [8..12]  step        starting step index (u32)
///   [12..16] lr          learning rate (f32)
///   [16..20] batch_size  samples per step (u32)
///   [20..24] planes      MPBD bit planes (u32)
///   [24..32] seed        PRNG seed (u64)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkerCmd {
    pub op: OpCode,
    pub flags: u16,
    pub step: u32,
    pub lr: f32,
    pub batch_size: u32,
    pub planes: u32,
    pub seed: u64,
}

impl WorkerCmd {
    pub fn train_batch(
        step: u32,
        steps: u8,
        lr: f32,
        batch_size: u32,
        planes: u32,
        seed: u64,
        no_ack: bool,
    ) -> Result<Self, &'static str> {
        if steps == 0 {
            return Err("train_batch requires steps >= 1");
        }
        let mut flags = (steps as u16) << 8;
        if no_ack {
            flags |= FLAG_NO_ACK;
        }
        Ok(Self {
            op: OpCode::TrainBatch,
            flags,
            step,
            lr,
            batch_size,
            planes,
            seed,
        })
    }

    pub fn is_no_ack(self) -> bool {
        (self.flags & FLAG_NO_ACK) != 0
    }

    pub fn step_count(self) -> u32 {
        match self.op {
            OpCode::TrainStep => 1,
            OpCode::TrainBatch => ((self.flags >> 8) & 0xFF) as u32,
            _ => 0,
        }
    }

    pub fn encode(self) -> [u8; FRAME_BYTES] {
        let mut buf = [0u8; FRAME_BYTES];
        buf[0..4].copy_from_slice(&CMD_MAGIC.to_le_bytes());
        buf[4..6].copy_from_slice(&(self.op as u16).to_le_bytes());
        buf[6..8].copy_from_slice(&self.flags.to_le_bytes());
        buf[8..12].copy_from_slice(&self.step.to_le_bytes());
        buf[12..16].copy_from_slice(&self.lr.to_le_bytes());
        buf[16..20].copy_from_slice(&self.batch_size.to_le_bytes());
        buf[20..24].copy_from_slice(&self.planes.to_le_bytes());
        buf[24..32].copy_from_slice(&self.seed.to_le_bytes());
        buf
    }

    pub fn decode(buf: &[u8; FRAME_BYTES]) -> Result<Self, &'static str> {
        let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if magic != CMD_MAGIC {
            return Err("bad command magic");
        }
        let op = OpCode::from_u16(u16::from_le_bytes([buf[4], buf[5]]))?;
        let flags = u16::from_le_bytes([buf[6], buf[7]]);
        if op == OpCode::TrainBatch && ((flags >> 8) & 0xFF) == 0 {
            return Err("TrainBatch with 0 steps");
        }
        let step = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let lr = f32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let batch_size = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
        let planes = u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]);
        let seed = u64::from_le_bytes([buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31]]);
        Ok(Self {
            op,
            flags,
            step,
            lr,
            batch_size,
            planes,
            seed,
        })
    }
}

/// Wire layout (32 bytes LE):
///   [0..4]   magic     "UAK1"
///   [4..8]   status    0 = ok (u32)
///   [8..12]  step      last completed step index (u32)
///   [12..16] loss      last step loss (f32)
///   [16..20] step_ms   mean ms per step across command (f32)
///   [20..32] reserved  zeroed (12 bytes)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkerAck {
    pub status: u32,
    pub step: u32,
    pub loss: f32,
    pub step_ms: f32,
    pub reserved: [u8; 12],
}

impl WorkerAck {
    pub fn encode(self) -> [u8; FRAME_BYTES] {
        let mut buf = [0u8; FRAME_BYTES];
        buf[0..4].copy_from_slice(&ACK_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&self.status.to_le_bytes());
        buf[8..12].copy_from_slice(&self.step.to_le_bytes());
        buf[12..16].copy_from_slice(&self.loss.to_le_bytes());
        buf[16..20].copy_from_slice(&self.step_ms.to_le_bytes());
        buf[20..32].copy_from_slice(&self.reserved);
        buf
    }

    pub fn decode(buf: &[u8; FRAME_BYTES]) -> Result<Self, &'static str> {
        let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if magic != ACK_MAGIC {
            return Err("bad ack magic");
        }
        let status = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let step = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let loss = f32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let step_ms = f32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
        let mut reserved = [0u8; 12];
        reserved.copy_from_slice(&buf[20..32]);
        Ok(Self {
            status,
            step,
            loss,
            step_ms,
            reserved,
        })
    }
}

pub fn send_cmd<W: Write>(w: &mut W, cmd: WorkerCmd) -> io::Result<()> {
    w.write_all(&cmd.encode())?;
    w.flush()
}

pub fn recv_ack<R: Read>(r: &mut R) -> io::Result<Result<WorkerAck, &'static str>> {
    let mut buf = [0u8; FRAME_BYTES];
    r.read_exact(&mut buf)?;
    Ok(WorkerAck::decode(&buf))
}

fn main() {
    // Self-check / protocol micro-benchmark (1024 steps batched at K=64 -> 16 frames).
    let steps_per_batch: u8 = 64;
    let total_batches = 16u32;
    let total_steps = total_batches * (steps_per_batch as u32);
    let t0 = Instant::now();
    let mut acc = 0.0f32;
    for b in 0..total_batches {
        let is_last = b + 1 == total_batches;
        let cmd = WorkerCmd::train_batch(
            b * (steps_per_batch as u32),
            steps_per_batch,
            2e-3,
            256,
            3,
            1337,
            !is_last, // Async no-ack until final sync batch
        )
        .expect("valid batch cmd");
        let raw_cmd = cmd.encode();
        let dec_cmd = WorkerCmd::decode(&raw_cmd).expect("decode cmd");
        assert_eq!(dec_cmd, cmd);
        assert_eq!(dec_cmd.step_count(), steps_per_batch as u32);
        if !dec_cmd.is_no_ack() {
            let ack = WorkerAck {
                status: 0,
                step: dec_cmd.step + dec_cmd.step_count() - 1,
                loss: 1.0,
                step_ms: 0.0,
                reserved: [0u8; 12],
            };
            let raw_ack = ack.encode();
            let dec_ack = WorkerAck::decode(&raw_ack).expect("decode ack");
            assert_eq!(dec_ack, ack);
            acc += dec_ack.loss;
        }
    }
    let ns_total = t0.elapsed().as_nanos();
    assert!(acc > 0.0);
    println!(
        "METAL_WORKER_IPC_OK frame_bytes={FRAME_BYTES} total_steps={total_steps} cmd_frames={total_batches} sync_acks=1 syscall_reduction={}x ns_total={ns_total} unsafe=forbidden",
        total_steps / total_batches
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_cmd_and_ack_roundtrip() {
        let cmd = WorkerCmd {
            op: OpCode::ExportMpbd,
            flags: 3,
            step: 128,
            lr: 1.5e-4,
            batch_size: 256,
            planes: 3,
            seed: 0x1234_5678_9ABC_DEF0,
        };
        let raw = cmd.encode();
        assert_eq!(raw.len(), FRAME_BYTES);
        assert_eq!(WorkerCmd::decode(&raw).unwrap(), cmd);

        let ack = WorkerAck {
            status: 0,
            step: 128,
            loss: 0.7295,
            step_ms: 66.705,
            reserved: [0u8; 12],
        };
        let mut cur = Cursor::new(ack.encode());
        let decoded = recv_ack(&mut cur).unwrap().unwrap();
        assert_eq!(decoded, ack);
    }

    #[test]
    fn test_train_batch_and_no_ack_flags() {
        let async_cmd = WorkerCmd::train_batch(64, 64, 2e-3, 256, 3, 1337, true).unwrap();
        assert!(async_cmd.is_no_ack());
        assert_eq!(async_cmd.step_count(), 64);
        assert_eq!(WorkerCmd::decode(&async_cmd.encode()).unwrap(), async_cmd);

        let sync_cmd = WorkerCmd::train_batch(128, 16, 1e-4, 256, 3, 1337, false).unwrap();
        assert!(!sync_cmd.is_no_ack());
        assert_eq!(sync_cmd.step_count(), 16);
        assert_eq!(WorkerCmd::decode(&sync_cmd.encode()).unwrap(), sync_cmd);

        assert!(WorkerCmd::train_batch(0, 0, 1e-3, 256, 3, 1, false).is_err());
    }

    #[test]
    fn test_bad_magic_and_opcode_rejected() {
        let mut bad = [0u8; FRAME_BYTES];
        assert!(WorkerCmd::decode(&bad).is_err());
        assert!(WorkerAck::decode(&bad).is_err());
        bad[0..4].copy_from_slice(&CMD_MAGIC.to_le_bytes());
        bad[4..6].copy_from_slice(&99u16.to_le_bytes());
        assert!(WorkerCmd::decode(&bad).is_err());
        // TrainBatch with 0 steps must fail decode
        bad[4..6].copy_from_slice(&(OpCode::TrainBatch as u16).to_le_bytes());
        bad[6..8].copy_from_slice(&0u16.to_le_bytes());
        assert!(WorkerCmd::decode(&bad).is_err());
    }
}
