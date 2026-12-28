// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Source: https://github.com/1337farm/licensing
// Copyright (c) 2026 Daniel White
//
// Zero-dependency, #![forbid(unsafe_code)] self-check & micro-benchmark for
// the shared 32-byte UMW1/UAK1 IPC protocol (`ipc_wire.rs`).

#![forbid(unsafe_code)]

#[path = "ipc_wire.rs"]
mod ipc_wire;

use ipc_wire::{OpCode, WorkerAck, WorkerCmd, FRAME_BYTES};
use std::time::Instant;

fn main() {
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
            !is_last,
        )
        .expect("valid batch cmd");
        let raw_cmd = cmd.encode();
        let dec_cmd = WorkerCmd::decode(&raw_cmd).expect("decode cmd");
        assert_eq!(dec_cmd, cmd);
        assert_eq!(dec_cmd.step_count(), steps_per_batch as u32);
        if !dec_cmd.is_no_ack() {
            let last_step = dec_cmd.step.saturating_add(dec_cmd.step_count() - 1);
            let ack = WorkerAck::ok(last_step, 1.0, 0.0);
            let dec_ack = WorkerAck::decode(&ack.encode()).expect("decode ack");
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
    let _ = OpCode::Ping;
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc_wire::{recv_ack, CMD_MAGIC, FLAG_NO_ACK};
    use std::io::Cursor;

    #[test]
    fn test_cmd_and_ack_roundtrip() {
        let cmd = WorkerCmd {
            op: OpCode::ExportMpbd,
            flags: FLAG_NO_ACK,
            step: 128,
            lr: 1.5e-4,
            batch_size: 256,
            planes: 3,
            seed: 0x1234_5678_9ABC_DEF0,
        };
        assert_eq!(WorkerCmd::decode(&cmd.encode()).unwrap(), cmd);

        let ack = WorkerAck {
            status: 0,
            step: 128,
            loss: 0.7295,
            step_ms: 66.705,
            reserved: [7u8; 12],
        };
        let mut cur = Cursor::new(ack.encode());
        assert_eq!(recv_ack(&mut cur).unwrap(), ack);
    }

    #[test]
    fn test_train_batch_and_strict_decode() {
        let async_cmd = WorkerCmd::train_batch(64, 64, 2e-3, 256, 3, 1337, true).unwrap();
        assert!(async_cmd.is_no_ack());
        assert_eq!(async_cmd.step_count(), 64);
        assert_eq!(WorkerCmd::decode(&async_cmd.encode()).unwrap(), async_cmd);
        assert!(WorkerCmd::train_batch(0, 0, 1e-3, 256, 3, 1, false).is_err());
        assert!(WorkerCmd::train_batch(0, 1, f32::NAN, 256, 3, 1, false).is_err());

        let mut bad = [0u8; FRAME_BYTES];
        assert!(WorkerCmd::decode(&bad).is_err());
        assert!(WorkerAck::decode(&bad).is_err());
        bad[0..4].copy_from_slice(&CMD_MAGIC.to_le_bytes());
        // Reserved flags bit 1 must fail
        bad[6..8].copy_from_slice(&0x0002u16.to_le_bytes());
        assert!(WorkerCmd::decode(&bad).is_err());
        // Non-TrainBatch with non-zero batch_steps must fail
        bad[6..8].copy_from_slice(&0x0400u16.to_le_bytes());
        assert!(WorkerCmd::decode(&bad).is_err());
        // TrainBatch with 0 steps must fail
        bad[4..6].copy_from_slice(&(OpCode::TrainBatch as u16).to_le_bytes());
        bad[6..8].copy_from_slice(&0u16.to_le_bytes());
        assert!(WorkerCmd::decode(&bad).is_err());
    }
}
