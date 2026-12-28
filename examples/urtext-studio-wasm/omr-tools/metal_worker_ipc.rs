// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Minimal-overhead, zero-dependency, #![forbid(unsafe_code)] binary IPC
// protocol for driving an out-of-process Apple Metal/MPS GPU worker from
// pure safe Rust.
//
// Design:
//   - Zero tensor copying over pipes: the worker maps the UMC1 shard and
//     model buffers once in unified RAM at startup.
//   - Each training step exchanges a single fixed 32-byte command frame and
//     a single fixed 32-byte reply frame over stdin/stdout (~1-2 us pipe RTT
//     vs ~67,000 us Apple M6 step time = <0.003% overhead).

#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::time::Instant;

pub const FRAME_BYTES: usize = 32;
pub const CMD_MAGIC: u32 = 0x3157_4D55; // "UMW1" LE
pub const ACK_MAGIC: u32 = 0x314B_4155; // "UAK1" LE

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum OpCode {
    Ping = 0,
    TrainStep = 1,
    SaveTeacher = 2,
    ExportMpbd = 3,
    Shutdown = 4,
}

impl OpCode {
    pub fn from_u16(v: u16) -> Result<Self, &'static str> {
        match v {
            0 => Ok(Self::Ping),
            1 => Ok(Self::TrainStep),
            2 => Ok(Self::SaveTeacher),
            3 => Ok(Self::ExportMpbd),
            4 => Ok(Self::Shutdown),
            _ => Err("invalid opcode"),
        }
    }
}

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
    // Self-check / protocol micro-benchmark (1000 round-trips in memory).
    let rounds = 1000u32;
    let t0 = Instant::now();
    let mut acc = 0.0f32;
    for step in 0..rounds {
        let cmd = WorkerCmd {
            op: OpCode::TrainStep,
            flags: 0,
            step,
            lr: 2e-3,
            batch_size: 256,
            planes: 3,
            seed: 1337,
        };
        let raw_cmd = cmd.encode();
        let dec_cmd = WorkerCmd::decode(&raw_cmd).expect("decode cmd");
        assert_eq!(dec_cmd, cmd);
        let ack = WorkerAck {
            status: 0,
            step: dec_cmd.step,
            loss: 1.0,
            step_ms: 0.0,
            reserved: [0u8; 12],
        };
        let raw_ack = ack.encode();
        let dec_ack = WorkerAck::decode(&raw_ack).expect("decode ack");
        assert_eq!(dec_ack, ack);
        acc += dec_ack.loss;
    }
    let ns_per_rt = t0.elapsed().as_nanos() / (rounds as u128);
    assert!(acc > 0.0);
    println!(
        "METAL_WORKER_IPC_OK frame_bytes={FRAME_BYTES} rounds={rounds} codec_ns_per_rt={ns_per_rt} unsafe=forbidden"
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
    fn test_bad_magic_and_opcode_rejected() {
        let mut bad = [0u8; FRAME_BYTES];
        assert!(WorkerCmd::decode(&bad).is_err());
        assert!(WorkerAck::decode(&bad).is_err());
        bad[0..4].copy_from_slice(&CMD_MAGIC.to_le_bytes());
        bad[4..6].copy_from_slice(&99u16.to_le_bytes());
        assert!(WorkerCmd::decode(&bad).is_err());
    }
}
