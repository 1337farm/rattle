// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Single-source-of-truth 32-byte UMW1/UAK1 binary IPC wire codec for driving
// an out-of-process Apple Metal/MPS GPU worker from `#![forbid(unsafe_code)]`
// zero-dependency Rust. Included via `#[path = "ipc_wire.rs"]` by both
// `metal_worker_ipc.rs` and `train_driver.rs`.

use std::io::{self, Read, Write};

pub const FRAME_BYTES: usize = 32;
pub const CMD_MAGIC: u32 = 0x3157_4D55; // "UMW1" LE
pub const ACK_MAGIC: u32 = 0x314B_4155; // "UAK1" LE

/// Bit 0 of `WorkerCmd::flags`: suppress `UAK1` reply so the GPU queue never
/// stalls waiting for host stdout reads between batched steps.
pub const FLAG_NO_ACK: u16 = 1 << 0;
pub const RESERVED_FLAGS_MASK: u16 = 0x00FE; // bits 1..=7 must be zero
pub const BATCH_STEPS_SHIFT: u32 = 8;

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
///   [6..8]   flags       bit 0 = FLAG_NO_ACK; bits 1..=7 = 0; bits 8..=15 = batch_steps
///   [8..12]  step        starting step index (u32)
///   [12..16] lr          learning rate (f32, finite & >= 0.0)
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
    #[allow(dead_code)]
    pub fn simple(op: OpCode, planes: u32, seed: u64) -> Self {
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
        if !lr.is_finite() || lr < 0.0 {
            return Err("lr must be finite and >= 0.0");
        }
        let mut flags = (steps as u16) << BATCH_STEPS_SHIFT;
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
            OpCode::TrainBatch => ((self.flags >> BATCH_STEPS_SHIFT) & 0xFF) as u32,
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
            return Err("bad UMW1 magic");
        }
        let op = OpCode::from_u16(u16::from_le_bytes([buf[4], buf[5]]))?;
        let flags = u16::from_le_bytes([buf[6], buf[7]]);
        if (flags & RESERVED_FLAGS_MASK) != 0 {
            return Err("non-zero reserved flags bits");
        }
        let steps_byte = (flags >> BATCH_STEPS_SHIFT) & 0xFF;
        if op == OpCode::TrainBatch && steps_byte == 0 {
            return Err("TrainBatch with 0 steps");
        }
        if op != OpCode::TrainBatch && steps_byte != 0 {
            return Err("non-zero batch_steps on non-TrainBatch opcode");
        }
        let lr = f32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        if !lr.is_finite() || lr < 0.0 {
            return Err("lr must be finite and >= 0.0");
        }
        Ok(Self {
            op,
            flags,
            step: u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
            lr,
            batch_size: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
            planes: u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]),
            seed: u64::from_le_bytes([buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31]]),
        })
    }
}

/// Wire layout (32 bytes LE):
///   [0..4]   magic     "UAK1"
///   [4..8]   status    0 = ok (u32)
///   [8..12]  step      last completed step index (u32)
///   [12..16] loss      last step loss (f32)
///   [16..20] step_ms   mean ms per step across command (f32)
///   [20..32] reserved  preserved verbatim (12 bytes)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkerAck {
    pub status: u32,
    pub step: u32,
    pub loss: f32,
    pub step_ms: f32,
    pub reserved: [u8; 12],
}

impl WorkerAck {
    pub fn ok(step: u32, loss: f32, step_ms: f32) -> Self {
        Self {
            status: 0,
            step,
            loss,
            step_ms,
            reserved: [0u8; 12],
        }
    }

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
            return Err("bad UAK1 magic");
        }
        let mut reserved = [0u8; 12];
        reserved.copy_from_slice(&buf[20..32]);
        Ok(Self {
            status: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            step: u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
            loss: f32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
            step_ms: f32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
            reserved,
        })
    }
}

#[allow(dead_code)]
pub fn send_cmd<W: Write>(w: &mut W, cmd: WorkerCmd) -> io::Result<()> {
    w.write_all(&cmd.encode())?;
    w.flush()
}

#[allow(dead_code)]
pub fn recv_ack<R: Read>(r: &mut R) -> io::Result<WorkerAck> {
    let mut buf = [0u8; FRAME_BYTES];
    r.read_exact(&mut buf)?;
    WorkerAck::decode(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
