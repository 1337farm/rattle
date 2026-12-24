// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// WebAssembly instruction IR, decoder, and encoder for `rattle_wasm_opt`.

use super::codec::*;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum ConstKey {
    I32(i32),
    I64(i64),
    F32([u8; 4]),
    F64([u8; 8]),
    V128([u8; 16]),
}

impl ConstKey {
    pub(super) fn valtype(&self) -> u8 {
        match self {
            ConstKey::I32(_) => 0x7F,
            ConstKey::I64(_) => 0x7E,
            ConstKey::F32(_) => 0x7D,
            ConstKey::F64(_) => 0x7C,
            ConstKey::V128(_) => 0x7B,
        }
    }

    pub(super) fn encoded_len(&self) -> usize {
        match self {
            ConstKey::I32(v) => 1 + sleb32_len(*v),
            ConstKey::I64(v) => 1 + sleb64_len(*v),
            ConstKey::F32(_) => 5,
            ConstKey::F64(_) => 9,
            ConstKey::V128(_) => 18,
        }
    }

    /// True iff WebAssembly's spec-guaranteed zero-initialized local holds the exact same bit pattern.
    pub(super) fn is_exact_zero(&self) -> bool {
        match self {
            ConstKey::I32(0) => true,
            ConstKey::I64(0) => true,
            ConstKey::F32([0, 0, 0, 0]) => true,
            ConstKey::F64([0, 0, 0, 0, 0, 0, 0, 0]) => true,
            ConstKey::V128(b) => b.iter().all(|&x| x == 0),
            _ => false,
        }
    }

    pub(super) fn to_insn(&self) -> Insn {
        match *self {
            ConstKey::I32(v) => Insn::I32Const(v),
            ConstKey::I64(v) => Insn::I64Const(v),
            ConstKey::F32(b) => Insn::F32Const(b),
            ConstKey::F64(b) => Insn::F64Const(b),
            ConstKey::V128(b) => Insn::V128Const(b),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Insn {
    Simple(u8),
    Block(u8, Vec<u8>), // block/loop/if + raw blocktype bytes
    U32(u8, u32),       // br, br_if, call, local.get/set/tee, global.get/set
    BrTable(Vec<u32>, u32),
    CallIndirect(u32, u32),
    Mem(u8, u32, u64),  // 0x28..=0x3E: opcode, align, offset
    MemIdx(u8, u32),    // memory.size, memory.grow
    I32Const(i32),
    I64Const(i64),
    F32Const([u8; 4]),
    F64Const([u8; 8]),
    AtomicMem(u32, u32, u64), // 0xFE subop, align, offset
    SimdMem(u32, u32, u64),   // 0xFD subop (0..=11, 92..=93), align, offset
    V128Const([u8; 16]),      // 0xFD 12 + 16 payload bytes
    SimdShuffle([u8; 16]),    // 0xFD 13 + 16 lane bytes
    SimdLane(u32, u8),        // 0xFD 21..=34 + 1 lane byte
    SimdOp(u32),              // 0xFD zero-immediate SIMD128 op
    Raw(Vec<u8>),             // 0xFC, load/store lane 0xFD, atomic.fence, etc.
}

impl Insn {
    pub(super) fn as_const_key(&self) -> Option<ConstKey> {
        match *self {
            Insn::I32Const(v) => Some(ConstKey::I32(v)),
            Insn::I64Const(v) => Some(ConstKey::I64(v)),
            Insn::F32Const(b) => Some(ConstKey::F32(b)),
            Insn::F64Const(b) => Some(ConstKey::F64(b)),
            Insn::V128Const(b) => Some(ConstKey::V128(b)),
            _ => None,
        }
    }

    pub(super) fn is_pure_push(&self) -> bool {
        matches!(
            self,
            Insn::I32Const(_)
                | Insn::I64Const(_)
                | Insn::F32Const(_)
                | Insn::F64Const(_)
                | Insn::V128Const(_)
                | Insn::U32(0x20, _) // local.get
                | Insn::U32(0x23, _) // global.get
        )
    }

    /// Stack delta (pops, pushes) for pure, side-effect-free, non-control-flow instructions.
    pub(super) fn pure_stack_io(&self) -> Option<(usize, usize)> {
        match self {
            Insn::I32Const(_)
            | Insn::I64Const(_)
            | Insn::F32Const(_)
            | Insn::F64Const(_)
            | Insn::V128Const(_)
            | Insn::U32(0x20, _) // local.get
            | Insn::U32(0x23, _) // global.get
            => Some((0, 1)),
            Insn::Simple(op) => match *op {
                0x45 | 0x50 | 0x67..=0x69 | 0x79..=0x7B | 0x8B..=0x91 | 0x99..=0x9F
                | 0xA7 | 0xAC..=0xAD | 0xB2..=0xBB | 0xBC..=0xBF | 0xC0..=0xC4 => Some((1, 1)),
                0x46..=0x4F | 0x51..=0x66 | 0x6A..=0x6C | 0x71..=0x78 | 0x7C..=0x7E
                | 0x83..=0x8A | 0x92..=0x98 | 0xA0..=0xA6 => Some((2, 1)),
                0x1B => Some((3, 1)), // select
                _ => None,
            },
            Insn::Mem(op, _, _) if (0x28..=0x35).contains(op) => Some((1, 1)),
            Insn::SimdShuffle(_) => Some((2, 1)),
            Insn::SimdLane(sub, _) => match *sub {
                21 | 22 | 24 | 25 | 27 | 29 | 31 | 33 => Some((1, 1)), // extract_lane
                23 | 26 | 28 | 30 | 32 | 34 => Some((2, 1)),           // replace_lane
                _ => None,
            },
            Insn::SimdOp(sub) => match *sub {
                // splat, v128.not, v128.any_true, f32x4/f64x2 abs/neg/sqrt
                15..=20 | 77 | 83 | 160 | 161 | 163 | 224 | 225 | 227 => Some((1, 1)),
                // v128.and/andnot/or/xor, f32x4/f64x2 add/sub/mul/div
                78..=81 | 228..=231 | 240..=243 => Some((2, 1)),
                // v128.bitselect
                82 => Some((3, 1)),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Insn::Simple(op) => out.push(*op),
            Insn::Block(op, bt) => {
                out.push(*op);
                out.extend_from_slice(bt);
            }
            Insn::U32(op, idx) => {
                out.push(*op);
                write_uleb32(*idx, out);
            }
            Insn::BrTable(targets, def) => {
                out.push(0x0E);
                write_uleb32(targets.len() as u32, out);
                for t in targets {
                    write_uleb32(*t, out);
                }
                write_uleb32(*def, out);
            }
            Insn::CallIndirect(tidx, tbl) => {
                out.push(0x11);
                write_uleb32(*tidx, out);
                write_uleb32(*tbl, out);
            }
            Insn::Mem(op, align, off) => {
                out.push(*op);
                write_uleb32(*align, out);
                write_uleb64(*off, out);
            }
            Insn::MemIdx(op, idx) => {
                out.push(*op);
                write_uleb32(*idx, out);
            }
            Insn::I32Const(v) => {
                out.push(0x41);
                write_sleb32(*v, out);
            }
            Insn::I64Const(v) => {
                out.push(0x42);
                write_sleb64(*v, out);
            }
            Insn::F32Const(bytes) => {
                out.push(0x43);
                out.extend_from_slice(bytes);
            }
            Insn::F64Const(bytes) => {
                out.push(0x44);
                out.extend_from_slice(bytes);
            }
            Insn::AtomicMem(sub, align, off) => {
                out.push(0xFE);
                write_uleb32(*sub, out);
                write_uleb32(*align, out);
                write_uleb64(*off, out);
            }
            Insn::SimdMem(sub, align, off) => {
                out.push(0xFD);
                write_uleb32(*sub, out);
                write_uleb32(*align, out);
                write_uleb64(*off, out);
            }
            Insn::V128Const(bytes) => {
                out.push(0xFD);
                write_uleb32(12, out);
                out.extend_from_slice(bytes);
            }
            Insn::SimdShuffle(lanes) => {
                out.push(0xFD);
                write_uleb32(13, out);
                out.extend_from_slice(lanes);
            }
            Insn::SimdLane(sub, lane) => {
                out.push(0xFD);
                write_uleb32(*sub, out);
                out.push(*lane);
            }
            Insn::SimdOp(sub) => {
                out.push(0xFD);
                write_uleb32(*sub, out);
            }
            Insn::Raw(raw) => out.extend_from_slice(raw),
        }
    }
}

pub(super) fn decode_insns(body: &[u8]) -> Result<Vec<Insn>, String> {
    let mut insns = Vec::new();
    let mut i = 0usize;
    while i < body.len() {
        let start = i;
        let op = body[i];
        i += 1;
        let insn = match op {
            0x02..=0x04 => {
                let bt_start = i;
                if i >= body.len() {
                    return Err("EOF in blocktype".into());
                }
                if body[i] == 0x40 || (body[i] & 0x80 == 0 && (body[i] & 0x40) != 0) {
                    i += 1;
                } else {
                    let _ = read_sleb64(body, &mut i)?;
                }
                Insn::Block(op, body[bt_start..i].to_vec())
            }
            0x0C | 0x0D | 0x10 | 0x20..=0x24 | 0xD2 => {
                let idx = read_uleb32(body, &mut i)?;
                Insn::U32(op, idx)
            }
            0x0E => {
                let n = read_uleb32(body, &mut i)? as usize;
                let mut targets = Vec::with_capacity(n);
                for _ in 0..n {
                    targets.push(read_uleb32(body, &mut i)?);
                }
                let def = read_uleb32(body, &mut i)?;
                Insn::BrTable(targets, def)
            }
            0x11 => {
                let tidx = read_uleb32(body, &mut i)?;
                let tbl = read_uleb32(body, &mut i)?;
                Insn::CallIndirect(tidx, tbl)
            }
            0x28..=0x3E => {
                let align = read_uleb32(body, &mut i)?;
                let off = read_uleb64(body, &mut i)?;
                Insn::Mem(op, align, off)
            }
            0x3F | 0x40 => {
                let idx = read_uleb32(body, &mut i)?;
                Insn::MemIdx(op, idx)
            }
            0x41 => Insn::I32Const(read_sleb32(body, &mut i)?),
            0x42 => Insn::I64Const(read_sleb64(body, &mut i)?),
            0x43 => {
                if i + 4 > body.len() {
                    return Err("EOF in f32.const".into());
                }
                let mut arr = [0u8; 4];
                arr.copy_from_slice(&body[i..i + 4]);
                i += 4;
                Insn::F32Const(arr)
            }
            0x44 => {
                if i + 8 > body.len() {
                    return Err("EOF in f64.const".into());
                }
                let mut arr = [0u8; 8];
                arr.copy_from_slice(&body[i..i + 8]);
                i += 8;
                Insn::F64Const(arr)
            }
            0xFC => {
                let sub = read_uleb32(body, &mut i)?;
                match sub {
                    0..=7 => {}
                    8 | 10 | 12 | 14 => {
                        let _ = read_uleb32(body, &mut i)?;
                        let _ = read_uleb32(body, &mut i)?;
                    }
                    9 | 11 | 13 | 15..=17 => {
                        let _ = read_uleb32(body, &mut i)?;
                    }
                    _ => return Err(err_unsupported_fc(sub)),
                }
                Insn::Raw(body[start..i].to_vec())
            }
            0xFE => {
                let sub = read_uleb32(body, &mut i)?;
                if sub == 0x03 {
                    if i >= body.len() {
                        return Err("EOF in atomic.fence".into());
                    }
                    i += 1;
                    Insn::Raw(body[start..i].to_vec())
                } else {
                    let align = read_uleb32(body, &mut i)?;
                    let off = read_uleb64(body, &mut i)?;
                    Insn::AtomicMem(sub, align, off)
                }
            }
            0xFD => {
                let sub = read_uleb32(body, &mut i)?;
                match sub {
                    0..=11 | 92..=93 => {
                        let align = read_uleb32(body, &mut i)?;
                        let off = read_uleb64(body, &mut i)?;
                        Insn::SimdMem(sub, align, off)
                    }
                    12 => {
                        if i + 16 > body.len() {
                            return Err("EOF in v128.const".into());
                        }
                        let mut arr = [0u8; 16];
                        arr.copy_from_slice(&body[i..i + 16]);
                        i += 16;
                        Insn::V128Const(arr)
                    }
                    13 => {
                        if i + 16 > body.len() {
                            return Err("EOF in i8x16.shuffle".into());
                        }
                        let mut arr = [0u8; 16];
                        arr.copy_from_slice(&body[i..i + 16]);
                        i += 16;
                        Insn::SimdShuffle(arr)
                    }
                    21..=34 => {
                        if i >= body.len() {
                            return Err("EOF in v128 lane".into());
                        }
                        let lane = body[i];
                        i += 1;
                        Insn::SimdLane(sub, lane)
                    }
                    84..=91 => {
                        let _ = read_uleb32(body, &mut i)?;
                        let _ = read_uleb64(body, &mut i)?;
                        if i >= body.len() {
                            return Err("EOF in v128 load/store lane".into());
                        }
                        i += 1;
                        Insn::Raw(body[start..i].to_vec())
                    }
                    _ => Insn::SimdOp(sub),
                }
            }
            _ => Insn::Simple(op),
        };
        insns.push(insn);
    }
    Ok(insns)
}


#[cold]
fn err_unsupported_fc(sub: u32) -> String {
    format!("unsupported 0xFC subopcode {sub}")
}
