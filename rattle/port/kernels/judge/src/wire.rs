//! Deterministic binary wire codec for `rattle-judge-kernel` so `rant-oracle`
//! can invoke real kernel equality checking through `VerifierFn = fn(&[u8]) -> bool`.
//!
//! Wire format (`RJT1`, little-endian):
//! - `[0..4]`  magic: `b"RJT1"`
//! - `[4]`     flags: `u8` (must be `0`)
//! - `[5..13]` step_budget: `u64` (capped at `MAX_WIRE_STEPS`)
//! - `[13..17]` node_count: `u32` (capped at `MAX_WIRE_NODES`)
//! - `node_count` encoded `TermNode` entries:
//!   - `0` => `Type(level: u32)`
//!   - `1` => `Var(ix: u32)`
//!   - `2` => `NatLit(val: u64)`
//!   - `3` => `NatTy`
//!   - `4` => `EmptyTy`
//!   - `5` => `Pi(dom: u32, cod: u32)`
//!   - `6` => `Lam(body: u32)`
//!   - `7` => `App(f: u32, a: u32)`
//!   - `8` => `Let(def: u32, body: u32)`
//! - `lhs: u32`, `rhs: u32` (must be `< node_count`)

use crate::w6_i03::Context;
use crate::w6_i11::Kernel;
use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i18::{LevelArena, LevelId};
use crate::w6_i20::Meter;

pub const WIRE_MAGIC: &[u8; 4] = b"RJT1";
pub const MAX_WIRE_NODES: usize = 4096;
pub const MAX_WIRE_STEPS: u64 = 1_000_000;

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn read_u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn read_u32(&mut self) -> Option<u32> {
        let end = self.pos.checked_add(4)?;
        let s = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn read_u64(&mut self) -> Option<u64> {
        let end = self.pos.checked_add(8)?;
        let s = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }
}

/// Fail-closed verifier callback matching `rant_oracle::w2_i01::VerifierFn`.
pub fn verify_wire_bytes(bytes: &[u8]) -> bool {
    if bytes.len() < 17 || &bytes[0..4] != WIRE_MAGIC {
        return false;
    }
    let mut cur = Cursor {
        data: bytes,
        pos: 4,
    };
    let flags = match cur.read_u8() {
        Some(0) => 0u8,
        _ => return false,
    };
    let _ = flags;
    let step_budget = match cur.read_u64() {
        Some(s) if s > 0 && s <= MAX_WIRE_STEPS => s,
        _ => return false,
    };
    let node_count = match cur.read_u32() {
        Some(n) if n > 0 && (n as usize) <= MAX_WIRE_NODES => n as usize,
        _ => return false,
    };

    let mut arena = TermArena::new(0);
    let mut tms: Vec<Tm> = Vec::with_capacity(node_count);

    for i in 0..node_count {
        let tag = match cur.read_u8() {
            Some(t) => t,
            None => return false,
        };
        let node = match tag {
            0 => TermNode::Type(match cur.read_u32() {
                Some(v) => LevelId(v),
                None => return false,
            }),
            1 => TermNode::Var(match cur.read_u32() {
                Some(v) => v,
                None => return false,
            }),
            2 => TermNode::NatLit(match cur.read_u64() {
                Some(v) => v,
                None => return false,
            }),
            3 => TermNode::NatTy,
            4 => TermNode::EmptyTy,
            5 => {
                let d = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                let c = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                TermNode::Pi(d, c)
            }
            6 => {
                let b = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                TermNode::Lam(b)
            }
            7 => {
                let f = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                let a = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                TermNode::App(f, a)
            }
            8 => {
                let d = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                let b = match cur.read_u32() {
                    Some(v) if (v as usize) < i => tms[v as usize],
                    _ => return false,
                };
                TermNode::Let(d, b)
            }
            _ => return false,
        };
        let tm = match arena.intern(node) {
            Ok(t) => t,
            Err(_) => return false,
        };
        tms.push(tm);
    }

    let lhs = match cur.read_u32() {
        Some(v) if (v as usize) < node_count => tms[v as usize],
        _ => return false,
    };
    let rhs = match cur.read_u32() {
        Some(v) if (v as usize) < node_count => tms[v as usize],
        _ => return false,
    };
    if cur.pos != bytes.len() {
        return false;
    }

    let kernel = Kernel::open(0, true);
    let mut door = kernel.connect();
    let mut levels = LevelArena::new();
    let cx = Context::new();
    let mut meter = Meter::new(step_budget, 256);
    match door.judge_equal(&arena, &mut levels, &cx, None, lhs, rhs, &mut meter) {
        Ok(receipt) => receipt.accepted && receipt.audit_leaks_detected == 0,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_nat_eq(a: u64, b: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(WIRE_MAGIC);
        out.push(0); // flags
        out.extend_from_slice(&1000u64.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.push(2); // NatLit(a)
        out.extend_from_slice(&a.to_le_bytes());
        out.push(2); // NatLit(b)
        out.extend_from_slice(&b.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // lhs
        out.extend_from_slice(&1u32.to_le_bytes()); // rhs
        out
    }

    #[test]
    fn wire_verifier_accepts_equal_and_rejects_invalid() {
        assert!(verify_wire_bytes(&encode_nat_eq(42, 42)));
        assert!(!verify_wire_bytes(&encode_nat_eq(1, 2)));
        assert!(!verify_wire_bytes(b"BAD!"));
        let mut trailing = encode_nat_eq(7, 7);
        trailing.push(0);
        assert!(!verify_wire_bytes(&trailing));

        // Unbound De Bruijn var at depth 0 must fail closed.
        let mut unbound = Vec::new();
        unbound.extend_from_slice(WIRE_MAGIC);
        unbound.push(0);
        unbound.extend_from_slice(&1000u64.to_le_bytes());
        unbound.extend_from_slice(&1u32.to_le_bytes());
        unbound.push(1); // Var(0)
        unbound.extend_from_slice(&0u32.to_le_bytes());
        unbound.extend_from_slice(&0u32.to_le_bytes());
        unbound.extend_from_slice(&0u32.to_le_bytes());
        assert!(!verify_wire_bytes(&unbound));
    }

    #[test]
    fn wire_verifier_reduces_beta_redex() {
        // (\x. x) 99 == 99
        let mut out = Vec::new();
        out.extend_from_slice(WIRE_MAGIC);
        out.push(0);
        out.extend_from_slice(&10_000u64.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        out.push(1); out.extend_from_slice(&0u32.to_le_bytes()); // 0: Var(0)
        out.push(6); out.extend_from_slice(&0u32.to_le_bytes()); // 1: Lam(0)
        out.push(2); out.extend_from_slice(&99u64.to_le_bytes()); // 2: NatLit(99)
        out.push(7); out.extend_from_slice(&1u32.to_le_bytes()); out.extend_from_slice(&2u32.to_le_bytes()); // 3: App(1,2)
        out.extend_from_slice(&3u32.to_le_bytes()); // lhs
        out.extend_from_slice(&2u32.to_le_bytes()); // rhs
        assert!(verify_wire_bytes(&out));
    }
}
