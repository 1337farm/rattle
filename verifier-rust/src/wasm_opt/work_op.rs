// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Clock-free, deterministic `WorkOp` ledger (96 bytes, `#[repr(C)]`) shared across
//! `1337farm/rattle` (`rattle_wasm_opt`, Urtext Studio) and `vectrafw-tesseraslice`.

use super::codec::{read_sleb32, read_sleb64, read_uleb32};

/// Clock-free, deterministic work ledger shared across native, `no_std`, and WASM.
/// 96 bytes total, `#[repr(C)]`, zero allocations, zero strings, zero clock reads.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct WorkOp {
    // 8 shared machine-level buckets (64 B — one cache line)
    pub branches: u64,    // loop back-edges / br / br_if / br_table
    pub mem_ops: u64,     // loads, stores, memory.fill / memory.copy / bulk mem
    pub int_divs: u64,    // integer div / rem
    pub fp_ops: u64,      // f32 / f64 arithmetic & compares
    pub fp_trans: u64,    // f32 / f64 div, sqrt
    pub calls: u64,       // direct + indirect calls
    pub alloc_ops: u64,   // GlobalAlloc calls (native) or memory.grow (WASM)
    pub alloc_bytes: u64, // total bytes allocated

    // 4 caller-defined domain slots (32 B) — avoids cross-repo enum coupling
    pub domain: [u64; 4],
}

const _: () = assert!(core::mem::size_of::<WorkOp>() == WorkOp::BYTE_SIZE);
const _: () = assert!(core::mem::align_of::<WorkOp>() == 8);

impl WorkOp {
    /// Frozen cross-repo byte size of the `#[repr(C)]` `WorkOp` ledger.
    pub const BYTE_SIZE: usize = 96;

    /// Returns `true` iff `self` Pareto-dominates `other` (`<=` on every word, `<` on at least one).
    pub fn dominates(&self, other: &Self) -> bool {
        let a = self.to_words();
        let b = other.to_words();
        let mut strictly_less = false;
        for i in 0..12 {
            if a[i] > b[i] {
                return false;
            }
            if a[i] < b[i] {
                strictly_less = true;
            }
        }
        strictly_less
    }

    /// Returns the 12 `u64` words in exact `#[repr(C)]` memory order.
    pub fn to_words(&self) -> [u64; 12] {
        [
            self.branches,
            self.mem_ops,
            self.int_divs,
            self.fp_ops,
            self.fp_trans,
            self.calls,
            self.alloc_ops,
            self.alloc_bytes,
            self.domain[0],
            self.domain[1],
            self.domain[2],
            self.domain[3],
        ]
    }
}

/// Static instruction-mix scan over a WebAssembly module's Code section (id = 10).
/// Zero runtime overhead: does not modify or instrument the binary.
pub fn analyze_wasm_work_op(wasm: &[u8]) -> Result<WorkOp, String> {
    if wasm.len() < 8 || &wasm[0..8] != b"\x00asm\x01\x00\x00\x00" {
        return Err("invalid WebAssembly magic/version header".into());
    }
    let mut op = WorkOp::default();
    let mut i = 8usize;
    while i < wasm.len() {
        let sid = wasm[i];
        i += 1;
        let slen = read_uleb32(wasm, &mut i)? as usize;
        if i + slen > wasm.len() {
            return Err(format!("section {sid} truncated"));
        }
        let end = i + slen;
        if sid == 10 {
            let fn_count = read_uleb32(wasm, &mut i)?;
            for _ in 0..fn_count {
                let body_len = read_uleb32(wasm, &mut i)? as usize;
                let body_end = i + body_len;
                if body_end > end {
                    return Err("function body truncated".into());
                }
                // Skip local declarations
                let local_decls = read_uleb32(wasm, &mut i)?;
                for _ in 0..local_decls {
                    let _cnt = read_uleb32(wasm, &mut i)?;
                    if i >= body_end {
                        return Err("local type truncated".into());
                    }
                    i += 1; // valtype
                }
                // Scan opcodes and advance over immediates
                while i < body_end {
                    let b = wasm[i];
                    i += 1;
                    match b {
                        0x02..=0x04 => {
                            // block / loop / if blocktype
                            let _ = read_sleb32(wasm, &mut i)?;
                        }
                        0x0C | 0x0D => {
                            // br / br_if
                            op.branches += 1;
                            let _ = read_uleb32(wasm, &mut i)?;
                        }
                        0x0E => {
                            // br_table
                            op.branches += 1;
                            let n = read_uleb32(wasm, &mut i)?;
                            for _ in 0..=n {
                                let _ = read_uleb32(wasm, &mut i)?;
                            }
                        }
                        0x10 => {
                            // call
                            op.calls += 1;
                            let _ = read_uleb32(wasm, &mut i)?;
                        }
                        0x11 => {
                            // call_indirect
                            op.calls += 1;
                            let _ = read_uleb32(wasm, &mut i)?;
                            let _ = read_uleb32(wasm, &mut i)?;
                        }
                        0x1C => {
                            // select_t
                            let n = read_uleb32(wasm, &mut i)?;
                            i = (i + n as usize).min(body_end);
                        }
                        0x20..=0x24 => {
                            // local.* / global.*
                            let _ = read_uleb32(wasm, &mut i)?;
                        }
                        0x28..=0x3E => {
                            // loads & stores
                            op.mem_ops += 1;
                            let _ = read_uleb32(wasm, &mut i)?; // align
                            let _ = read_uleb32(wasm, &mut i)?; // offset
                        }
                        0x3F => {
                            // memory.size
                            let _ = read_uleb32(wasm, &mut i)?;
                        }
                        0x40 => {
                            // memory.grow
                            op.alloc_ops += 1;
                            let _ = read_uleb32(wasm, &mut i)?;
                        }
                        0x41 => {
                            let _ = read_sleb32(wasm, &mut i)?;
                        }
                        0x42 => {
                            let _ = read_sleb64(wasm, &mut i)?;
                        }
                        0x43 => {
                            i = (i + 4).min(body_end);
                        }
                        0x44 => {
                            i = (i + 8).min(body_end);
                        }
                        0x6D..=0x70 | 0x7F..=0x82 => {
                            // i32/i64 div_s, div_u, rem_s, rem_u
                            op.int_divs += 1;
                        }
                        0x5B..=0x66 | 0x8B..=0x90 | 0x92..=0x94 | 0x96..=0x98 | 0x99..=0x9E | 0xA0..=0xA2 | 0xA4..=0xA6 => {
                            // f32/f64 compares & arithmetic (excluding div/sqrt)
                            op.fp_ops += 1;
                        }
                        0x91 | 0x95 | 0x9F | 0xA3 => {
                            // f32.sqrt / f32.div / f64.sqrt / f64.div
                            // (note: 0x91/0x9F handled below via unreachable pattern; guard above excludes them)
                            op.fp_trans += 1;
                        }
                        0xFC => {
                            let sub = read_uleb32(wasm, &mut i)?;
                            match sub {
                                8 => {
                                    // memory.init
                                    op.mem_ops += 1;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                }
                                10 => {
                                    // memory.copy
                                    op.mem_ops += 1;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                }
                                11 => {
                                    // memory.fill
                                    op.mem_ops += 1;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                }
                                9 | 12..=17 => {
                                    let _ = read_uleb32(wasm, &mut i)?;
                                }
                                _ => {}
                            }
                        }
                        0xFD => {
                            // SIMD prefix
                            let sub = read_uleb32(wasm, &mut i)?;
                            match sub {
                                0..=11 | 92 | 93 => {
                                    // v128 load / store
                                    op.mem_ops += 1;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                }
                                84..=91 => {
                                    // v128 load/store lane
                                    op.mem_ops += 1;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                    let _ = read_uleb32(wasm, &mut i)?;
                                    if i < body_end { i += 1; }
                                }
                                12 | 13 => {
                                    // v128.const / i8x16.shuffle (16-byte immediate)
                                    i = (i + 16).min(body_end);
                                }
                                21..=34 => {
                                    // lane extract/replace
                                    if i < body_end { i += 1; }
                                }
                                _ => {}
                            }
                        }
                        0xFE => {
                            // Atomics prefix
                            let _sub = read_uleb32(wasm, &mut i)?;
                            op.mem_ops += 1;
                            let _ = read_uleb32(wasm, &mut i)?; // align
                            let _ = read_uleb32(wasm, &mut i)?; // offset
                        }
                        _ => {}
                    }
                }
            }
        }
        i = end;
    }
    Ok(op)
}
