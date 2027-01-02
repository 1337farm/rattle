//! Deterministic binary wire codec (`RJT2`) for `rattle-judge-kernel` so
//! `rant-oracle` and `rant-judge` invoke full typed kernel equality checking
//! through `VerifierFn = fn(&[u8]) -> bool`.
//!
//! Wire format (`RJT2`, little-endian):
//! - `[0..4]`   magic: `b"RJT2"` (legacy `RJT1` rejected fail-closed)
//! - `[4]`      flags: `u8` (must be `0`)
//! - `[5..13]`  step_budget: `u64` (`1..=MAX_WIRE_STEPS`)
//! - `[13..17]` node_count: `u32` (`1..=MAX_WIRE_NODES`)
//! - `node_count` encoded `TermNode` entries (DAG references must be `< i`):
//!   - `0` => `Type(level: u32)` (must satisfy `level <= MAX_WRITTEN`, materialized in `LevelArena`)
//!   - `1` => `Var(ix: u32)`
//!   - `2` => `NatLit(val: u64)`
//!   - `3` => `NatTy`
//!   - `4` => `EmptyTy`
//!   - `5` => `Pi(dom: u32, cod: u32)`
//!   - `6` => `Lam(body: u32)`
//!   - `7` => `App(f: u32, a: u32)`
//!   - `8` => `Let(def: u32, body: u32)`
//!   - `9` => `Ann(tm: u32, ty: u32)`
//! - `ty: u32`, `lhs: u32`, `rhs: u32` (all `< node_count`)

use crate::bigint::MAX_BIGUINT_LIMBS;
use crate::native_nat::NatOp;
use crate::w6_i03::Context;
use crate::w6_i11::{JudgeReceipt, Kernel};
use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i18::{LevelArena, MAX_WRITTEN};
use crate::w6_i20::{JudgeStop, Meter};

pub const WIRE_MAGIC: &[u8; 4] = b"RJT2";
pub const MAX_WIRE_NODES: usize = 4096;
pub const MAX_WIRE_STEPS: u64 = 1_000_000;
pub const MAX_WIRE_FIELDS: usize = 64;
pub const MAX_LABEL_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    BadMagic,
    UnsupportedFlags(u8),
    InvalidBudget(u64),
    InvalidNodeCount(u32),
    Truncated,
    InvalidTag(u8),
    UnsupportedNode,
    InvalidChildRef { node: usize, child: u32 },
    InvalidRootRef(u32),
    TrailingBytes(usize),
    LevelOutOfRange(u32),
    Kernel(JudgeStop),
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn read_u8(&mut self) -> Result<u8, WireError> {
        let b = *self.data.get(self.pos).ok_or(WireError::Truncated)?;
        self.pos += 1;
        Ok(b)
    }

    fn read_u16(&mut self) -> Result<u16, WireError> {
        let end = self.pos.checked_add(2).ok_or(WireError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(WireError::Truncated)?;
        self.pos = end;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    fn read_label(&mut self) -> Result<String, WireError> {
        let len = usize::from(self.read_u16()?);
        if len == 0 || len > MAX_LABEL_LEN {
            return Err(WireError::UnsupportedNode);
        }
        let end = self.pos.checked_add(len).ok_or(WireError::Truncated)?;
        let slice = self.data.get(self.pos..end).ok_or(WireError::Truncated)?;
        self.pos = end;
        std::str::from_utf8(slice)
            .map(|x| x.to_string())
            .map_err(|_| WireError::UnsupportedNode)
    }

    fn read_u32(&mut self) -> Result<u32, WireError> {
        let end = self.pos.checked_add(4).ok_or(WireError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(WireError::Truncated)?;
        self.pos = end;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, WireError> {
        let end = self.pos.checked_add(8).ok_or(WireError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(WireError::Truncated)?;
        self.pos = end;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }
}

/// Encodes a typed equality judgment (`lhs == rhs : ty`) into canonical `RJT2` bytes.
/// Node child `Tm(idx)` indices must refer to earlier nodes (`idx < i`), and
/// `TermNode::Type(LevelId(v))` stores the literal universe level `v <= MAX_WRITTEN`.
pub fn encode_rjt2(
    step_budget: u64,
    nodes: &[TermNode],
    ty: u32,
    lhs: u32,
    rhs: u32,
) -> Result<Vec<u8>, WireError> {
    if step_budget == 0 || step_budget > MAX_WIRE_STEPS {
        return Err(WireError::InvalidBudget(step_budget));
    }
    if nodes.is_empty() || nodes.len() > MAX_WIRE_NODES {
        return Err(WireError::InvalidNodeCount(nodes.len() as u32));
    }
    let count = nodes.len() as u32;
    for &root in &[ty, lhs, rhs] {
        if root >= count {
            return Err(WireError::InvalidRootRef(root));
        }
    }

    let mut out = Vec::with_capacity(29 + nodes.len() * 9);
    out.extend_from_slice(WIRE_MAGIC);
    out.push(0);
    out.extend_from_slice(&step_budget.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let check_ref = |node: usize, child: Tm| -> Result<u32, WireError> {
        if (child.0 as usize) >= node {
            Err(WireError::InvalidChildRef {
                node,
                child: child.0,
            })
        } else {
            Ok(child.0)
        }
    };

    for (i, node) in nodes.iter().enumerate() {
        match node {
            TermNode::Type(lvl) => {
                if u64::from(lvl.0) > MAX_WRITTEN {
                    return Err(WireError::LevelOutOfRange(lvl.0));
                }
                out.push(0);
                out.extend_from_slice(&lvl.0.to_le_bytes());
            }
            TermNode::Var(ix) => {
                out.push(1);
                out.extend_from_slice(&ix.to_le_bytes());
            }
            TermNode::NatLit(v) => {
                out.push(2);
                out.extend_from_slice(&v.to_le_bytes());
            }
            TermNode::NatTy => out.push(3),
            TermNode::EmptyTy => out.push(4),
            TermNode::Pi(d, c) => {
                let d_idx = check_ref(i, *d)?;
                let c_idx = check_ref(i, *c)?;
                out.push(5);
                out.extend_from_slice(&d_idx.to_le_bytes());
                out.extend_from_slice(&c_idx.to_le_bytes());
            }
            TermNode::Lam(b) => {
                let b_idx = check_ref(i, *b)?;
                out.push(6);
                out.extend_from_slice(&b_idx.to_le_bytes());
            }
            TermNode::App(f, a) => {
                let f_idx = check_ref(i, *f)?;
                let a_idx = check_ref(i, *a)?;
                out.push(7);
                out.extend_from_slice(&f_idx.to_le_bytes());
                out.extend_from_slice(&a_idx.to_le_bytes());
            }
            TermNode::Let(d, b) => {
                let d_idx = check_ref(i, *d)?;
                let b_idx = check_ref(i, *b)?;
                out.push(8);
                out.extend_from_slice(&d_idx.to_le_bytes());
                out.extend_from_slice(&b_idx.to_le_bytes());
            }
            TermNode::Ann(tm, ann_ty) => {
                let tm_idx = check_ref(i, *tm)?;
                let ty_idx = check_ref(i, *ann_ty)?;
                out.push(9);
                out.extend_from_slice(&tm_idx.to_le_bytes());
                out.extend_from_slice(&ty_idx.to_le_bytes());
            }
            TermNode::RecTy(fields) => {
                if fields.len() > MAX_WIRE_FIELDS {
                    return Err(WireError::UnsupportedNode);
                }
                out.push(10);
                out.extend_from_slice(&(fields.len() as u16).to_le_bytes());
                for (name, fty) in fields {
                    if name.is_empty() || name.len() > MAX_LABEL_LEN {
                        return Err(WireError::UnsupportedNode);
                    }
                    let idx = check_ref(i, *fty)?;
                    out.extend_from_slice(&(name.len() as u16).to_le_bytes());
                    out.extend_from_slice(name.as_bytes());
                    out.extend_from_slice(&idx.to_le_bytes());
                }
            }
            TermNode::RecVal(fields) => {
                if fields.len() > MAX_WIRE_FIELDS {
                    return Err(WireError::UnsupportedNode);
                }
                out.push(11);
                out.extend_from_slice(&(fields.len() as u16).to_le_bytes());
                for (name, fval) in fields {
                    if name.is_empty() || name.len() > MAX_LABEL_LEN {
                        return Err(WireError::UnsupportedNode);
                    }
                    let idx = check_ref(i, *fval)?;
                    out.extend_from_slice(&(name.len() as u16).to_le_bytes());
                    out.extend_from_slice(name.as_bytes());
                    out.extend_from_slice(&idx.to_le_bytes());
                }
            }
            TermNode::Proj(base, label) => {
                if label.is_empty() || label.len() > MAX_LABEL_LEN {
                    return Err(WireError::UnsupportedNode);
                }
                let b_idx = check_ref(i, *base)?;
                out.push(12);
                out.extend_from_slice(&b_idx.to_le_bytes());
                out.extend_from_slice(&(label.len() as u16).to_le_bytes());
                out.extend_from_slice(label.as_bytes());
            }
            TermNode::Sub(ty, face_top, boundary) => {
                let ty_idx = check_ref(i, *ty)?;
                let b_idx = check_ref(i, *boundary)?;
                out.push(13);
                out.extend_from_slice(&ty_idx.to_le_bytes());
                out.push(if *face_top { 1 } else { 0 });
                out.extend_from_slice(&b_idx.to_le_bytes());
            }
            TermNode::InS(inner) => {
                let in_idx = check_ref(i, *inner)?;
                out.push(14);
                out.extend_from_slice(&in_idx.to_le_bytes());
            }
            TermNode::OutS(inner) => {
                let in_idx = check_ref(i, *inner)?;
                out.push(15);
                out.extend_from_slice(&in_idx.to_le_bytes());
            }
            TermNode::BigNatLit(bytes) => {
                if bytes.len() > MAX_BIGUINT_LIMBS * 4 || bytes.len() > u16::MAX as usize {
                    return Err(WireError::UnsupportedNode);
                }
                out.push(16);
                out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
                out.extend_from_slice(bytes);
            }
            TermNode::NatBin(op, a, b) => {
                let op_tag = match op {
                    NatOp::Add => 0u8,
                    NatOp::Sub => 1u8,
                    NatOp::Mul => 2u8,
                    NatOp::Div => 3u8,
                    NatOp::Mod => 4u8,
                    NatOp::Pow => 5u8,
                };
                let a_idx = check_ref(i, *a)?;
                let b_idx = check_ref(i, *b)?;
                out.push(17);
                out.push(op_tag);
                out.extend_from_slice(&a_idx.to_le_bytes());
                out.extend_from_slice(&b_idx.to_le_bytes());
            }
        }
    }

    out.extend_from_slice(&ty.to_le_bytes());
    out.extend_from_slice(&lhs.to_le_bytes());
    out.extend_from_slice(&rhs.to_le_bytes());
    Ok(out)
}

/// Decodes and verifies an `RJT2` typed equality payload, returning the full `JudgeReceipt`
/// or a structured `WireError`.
pub fn verify_wire_bytes_detailed(bytes: &[u8]) -> Result<JudgeReceipt, WireError> {
    if bytes.len() < 4 || &bytes[0..4] != WIRE_MAGIC {
        return Err(WireError::BadMagic);
    }
    let mut cur = Cursor {
        data: bytes,
        pos: 4,
    };
    let flags = cur.read_u8()?;
    if flags != 0 {
        return Err(WireError::UnsupportedFlags(flags));
    }
    let step_budget = cur.read_u64()?;
    if step_budget == 0 || step_budget > MAX_WIRE_STEPS {
        return Err(WireError::InvalidBudget(step_budget));
    }
    let node_count_u32 = cur.read_u32()?;
    let node_count = node_count_u32 as usize;
    if node_count == 0 || node_count > MAX_WIRE_NODES {
        return Err(WireError::InvalidNodeCount(node_count_u32));
    }

    let mut arena = TermArena::new(0);
    let mut levels = LevelArena::new();
    let mut tms: Vec<Tm> = Vec::with_capacity(node_count);

    for i in 0..node_count {
        let tag = cur.read_u8()?;
        let read_child = |c: &mut Cursor<'_>| -> Result<Tm, WireError> {
            let v = c.read_u32()?;
            if (v as usize) < i {
                Ok(tms[v as usize])
            } else {
                Err(WireError::InvalidChildRef { node: i, child: v })
            }
        };
        let node = match tag {
            0 => {
                let v = cur.read_u32()?;
                if u64::from(v) > MAX_WRITTEN {
                    return Err(WireError::LevelOutOfRange(v));
                }
                let remapped = levels.nat(u64::from(v)).map_err(WireError::Kernel)?;
                TermNode::Type(remapped)
            }
            1 => TermNode::Var(cur.read_u32()?),
            2 => TermNode::NatLit(cur.read_u64()?),
            3 => TermNode::NatTy,
            4 => TermNode::EmptyTy,
            5 => {
                let d = read_child(&mut cur)?;
                let c = read_child(&mut cur)?;
                TermNode::Pi(d, c)
            }
            6 => TermNode::Lam(read_child(&mut cur)?),
            7 => {
                let f = read_child(&mut cur)?;
                let a = read_child(&mut cur)?;
                TermNode::App(f, a)
            }
            8 => {
                let d = read_child(&mut cur)?;
                let b = read_child(&mut cur)?;
                TermNode::Let(d, b)
            }
            9 => {
                let tm = read_child(&mut cur)?;
                let ann_ty = read_child(&mut cur)?;
                TermNode::Ann(tm, ann_ty)
            }
            10 => {
                let count = usize::from(cur.read_u16()?);
                if count > MAX_WIRE_FIELDS {
                    return Err(WireError::UnsupportedNode);
                }
                let mut fields = Vec::with_capacity(count);
                for _ in 0..count {
                    let name = cur.read_label()?;
                    let fty = read_child(&mut cur)?;
                    fields.push((name, fty));
                }
                TermNode::RecTy(fields)
            }
            11 => {
                let count = usize::from(cur.read_u16()?);
                if count > MAX_WIRE_FIELDS {
                    return Err(WireError::UnsupportedNode);
                }
                let mut fields = Vec::with_capacity(count);
                for _ in 0..count {
                    let name = cur.read_label()?;
                    let fval = read_child(&mut cur)?;
                    fields.push((name, fval));
                }
                TermNode::RecVal(fields)
            }
            12 => {
                let base = read_child(&mut cur)?;
                let label = cur.read_label()?;
                TermNode::Proj(base, label)
            }
            13 => {
                let ty = read_child(&mut cur)?;
                let ft = match cur.read_u8()? {
                    0 => false,
                    1 => true,
                    other => return Err(WireError::UnsupportedFlags(other)),
                };
                let boundary = read_child(&mut cur)?;
                TermNode::Sub(ty, ft, boundary)
            }
            14 => TermNode::InS(read_child(&mut cur)?),
            15 => TermNode::OutS(read_child(&mut cur)?),
            16 => {
                let len = usize::from(cur.read_u16()?);
                if len > MAX_BIGUINT_LIMBS * 4 {
                    return Err(WireError::UnsupportedNode);
                }
                let end = cur.pos.checked_add(len).ok_or(WireError::Truncated)?;
                let slice = cur.data.get(cur.pos..end).ok_or(WireError::Truncated)?;
                cur.pos = end;
                TermNode::BigNatLit(slice.to_vec())
            }
            17 => {
                let op = match cur.read_u8()? {
                    0 => NatOp::Add,
                    1 => NatOp::Sub,
                    2 => NatOp::Mul,
                    3 => NatOp::Div,
                    4 => NatOp::Mod,
                    5 => NatOp::Pow,
                    other => return Err(WireError::UnsupportedFlags(other)),
                };
                let a = read_child(&mut cur)?;
                let b = read_child(&mut cur)?;
                TermNode::NatBin(op, a, b)
            }
            other => return Err(WireError::InvalidTag(other)),
        };
        let tm = arena.intern(node).map_err(WireError::Kernel)?;
        tms.push(tm);
    }

    let read_root = |c: &mut Cursor<'_>| -> Result<Tm, WireError> {
        let v = c.read_u32()?;
        if (v as usize) < node_count {
            Ok(tms[v as usize])
        } else {
            Err(WireError::InvalidRootRef(v))
        }
    };
    let ty = read_root(&mut cur)?;
    let lhs = read_root(&mut cur)?;
    let rhs = read_root(&mut cur)?;
    if cur.pos != bytes.len() {
        return Err(WireError::TrailingBytes(bytes.len() - cur.pos));
    }

    let kernel = Kernel::open(0, true);
    let mut door = kernel.connect();
    let mut cx = Context::new();
    let mut meter = Meter::new(step_budget, 256);
    door.judge_typed_equal(&arena, &mut levels, &mut cx, ty, lhs, rhs, &mut meter)
        .map_err(WireError::Kernel)
}

/// Fail-closed verifier callback matching `rant_oracle::w2_i01::VerifierFn`.
pub fn verify_wire_bytes(bytes: &[u8]) -> bool {
    verify_wire_bytes_detailed(bytes)
        .is_ok_and(|receipt| receipt.accepted && receipt.audit_leaks_detected == 0)
}


/// Reads an `RJT2` payload from disk. If `path` ends with `.hex`, strips ASCII whitespace
/// and decodes hex pairs (allowing zero-binary plain-text fixtures in git); otherwise reads raw bytes.
pub fn load_rjt2_file(path: &std::path::Path) -> Result<Vec<u8>, std::io::Error> {
    let is_hex = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("hex"));
    if !is_hex {
        return std::fs::read(path);
    }
    let text = std::fs::read_to_string(path)?;
    let hex: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if hex.len() % 2 != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "odd number of hex characters in .hex fixture",
        ));
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.chunks_exact(2) {
        let hi = match pair[0] {
            b'0'..=b'9' => pair[0] - b'0',
            b'a'..=b'f' => pair[0] - b'a' + 10,
            b'A'..=b'F' => pair[0] - b'A' + 10,
            _ => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "non-hex byte in .hex fixture",
                ))
            }
        };
        let lo = match pair[1] {
            b'0'..=b'9' => pair[1] - b'0',
            b'a'..=b'f' => pair[1] - b'a' + 10,
            b'A'..=b'F' => pair[1] - b'A' + 10,
            _ => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "non-hex byte in .hex fixture",
                ))
            }
        };
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w6_i08::ConversionEngine;
    use crate::w6_i12::{EvalEngine, Val};
    use crate::w6_i18::LevelId;
    use crate::w6_i20::{Limit, No};

    #[test]
    fn rjt2_accepts_valid_and_rejects_malformed_or_legacy() {
        let eq_bytes = encode_rjt2(
            1_000,
            &[TermNode::NatTy, TermNode::NatLit(42), TermNode::NatLit(42)],
            0,
            1,
            2,
        )
        .expect("encode eq");
        assert!(verify_wire_bytes(&eq_bytes));

        let neq_bytes = encode_rjt2(
            1_000,
            &[TermNode::NatTy, TermNode::NatLit(1), TermNode::NatLit(2)],
            0,
            1,
            2,
        )
        .expect("encode neq");
        assert!(!verify_wire_bytes(&neq_bytes));

        // Legacy RJT1 magic must fail closed.
        let mut legacy = eq_bytes.clone();
        legacy[3] = b'1';
        assert_eq!(verify_wire_bytes_detailed(&legacy), Err(WireError::BadMagic));

        // Trailing bytes rejected.
        let mut trailing = eq_bytes;
        trailing.push(0);
        assert_eq!(
            verify_wire_bytes_detailed(&trailing),
            Err(WireError::TrailingBytes(1))
        );

        // Unbound De Bruijn var at depth 0 fails closed.
        let unbound = encode_rjt2(1_000, &[TermNode::NatTy, TermNode::Var(0)], 0, 1, 1)
            .expect("encode unbound");
        assert_eq!(
            verify_wire_bytes_detailed(&unbound),
            Err(WireError::Kernel(JudgeStop::Refusal(No::AuditViolation)))
        );
    }

    #[test]
    fn rjt2_reduces_typed_beta_redex_via_ann() {
        // ((λx. x) : Nat -> Nat) 99 == 99 : Nat
        let nodes = [
            TermNode::NatTy,                  // 0: Nat
            TermNode::Pi(Tm(0), Tm(0)),       // 1: Nat -> Nat
            TermNode::Var(0),                 // 2: x
            TermNode::Lam(Tm(2)),             // 3: λx. x
            TermNode::Ann(Tm(3), Tm(1)),      // 4: (λx. x) : Nat -> Nat
            TermNode::NatLit(99),             // 5: 99
            TermNode::App(Tm(4), Tm(5)),      // 6: ((λx. x) : Nat -> Nat) 99
        ];
        let bytes = encode_rjt2(10_000, &nodes, 0, 6, 5).expect("encode beta");
        assert!(verify_wire_bytes(&bytes));
    }

    #[test]
    fn regression_rejects_ill_typed_app_and_untyped_eta() {
        // Soundness #1: App(NatLit(1), NatLit(2)) == App(NatLit(1), NatLit(2)) : Nat MUST reject!
        let nodes = [
            TermNode::NatTy,
            TermNode::NatLit(1),
            TermNode::NatLit(2),
            TermNode::App(Tm(1), Tm(2)),
        ];
        let ill_typed = encode_rjt2(10_000, &nodes, 0, 3, 3).expect("encode ill-typed");
        assert_eq!(
            verify_wire_bytes_detailed(&ill_typed),
            Err(WireError::Kernel(JudgeStop::Refusal(No::TypeMismatch)))
        );

        // Soundness #2: Untyped η must NOT equate (λx. 1 x) == 1 when ty = None!
        let mut arena = TermArena::new(0);
        let one = arena.intern(TermNode::NatLit(1)).expect("one");
        let x = arena.intern(TermNode::Var(0)).expect("x");
        let app = arena.intern(TermNode::App(one, x)).expect("app");
        let lam = arena.intern(TermNode::Lam(app)).expect("lam");
        let mut eval = EvalEngine::new(true);
        let mut conv = ConversionEngine::new(true);
        let mut meter = Meter::new(10_000, 64);
        let v_lam = eval.eval(&arena, &[], lam, &mut meter).expect("eval lam");
        let v_one = eval.eval(&arena, &[], one, &mut meter).expect("eval one");
        assert!(!conv
            .equal(&arena, &mut eval, 0, 0, None, &v_lam, &v_one, &mut meter)
            .expect("conv"));
    }

    #[test]
    fn regression_41_node_dag_dos_bounded_by_meter() {
        let mut nodes = Vec::with_capacity(42);
        nodes.push(TermNode::NatTy); // 0
        nodes.push(TermNode::NatLit(0)); // 1
        for i in 1..=40u32 {
            nodes.push(TermNode::App(Tm(i), Tm(i)));
        }
        // Step budget = 1 must immediately hit Limit::Steps instead of visiting 2^41 nodes.
        let bytes = encode_rjt2(1, &nodes, 0, 41, 41).expect("encode dag");
        assert_eq!(
            verify_wire_bytes_detailed(&bytes),
            Err(WireError::Kernel(JudgeStop::Limit(Limit::Steps)))
        );
    }

    #[test]
    fn regression_type_level_remapping_and_outs_neutrality() {
        // Type(0) == Type(0) : Type(1) must work without panicking on empty LevelArena.
        let nodes = [
            TermNode::Type(LevelId(0)), // 0: Type 0
            TermNode::Type(LevelId(1)), // 1: Type 1
        ];
        let ok_bytes = encode_rjt2(10_000, &nodes, 1, 0, 0).expect("encode type0");
        assert!(verify_wire_bytes(&ok_bytes));

        // Raw wire payload with Type(MAX_WRITTEN + 1) must fail closed with LevelOutOfRange.
        let mut bad_lvl = Vec::new();
        bad_lvl.extend_from_slice(WIRE_MAGIC);
        bad_lvl.push(0);
        bad_lvl.extend_from_slice(&1_000u64.to_le_bytes());
        bad_lvl.extend_from_slice(&1u32.to_le_bytes());
        bad_lvl.push(0);
        bad_lvl.extend_from_slice(&((MAX_WRITTEN as u32) + 1).to_le_bytes());
        bad_lvl.extend_from_slice(&0u32.to_le_bytes());
        bad_lvl.extend_from_slice(&0u32.to_le_bytes());
        bad_lvl.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            verify_wire_bytes_detailed(&bad_lvl),
            Err(WireError::LevelOutOfRange((MAX_WRITTEN as u32) + 1))
        );

        // OutS(NatLit(7)) must stay NeutralOutS, never collapse to NatLit(7).
        let mut arena = TermArena::new(0);
        let seven = arena.intern(TermNode::NatLit(7)).expect("7");
        let outs = arena.intern(TermNode::OutS(seven)).expect("outs");
        let mut eval = EvalEngine::new(true);
        let mut meter = Meter::new(1_000, 64);
        let val = eval.eval(&arena, &[], outs, &mut meter).expect("eval outs");
        assert_eq!(val, Val::NeutralOutS(Box::new(Val::NatLit(7))));
    }

    #[test]
    fn rjt2_records_and_cubical_subtypes_full_surface() {
        // { a = 10, b = 20 }.b == 20 : Nat
        let rec_nodes = [
            TermNode::NatTy,                                                  // 0
            TermNode::NatLit(10),                                             // 1
            TermNode::NatLit(20),                                             // 2
            TermNode::RecVal(vec![("a".into(), Tm(1)), ("b".into(), Tm(2))]), // 3
            TermNode::Proj(Tm(3), "b".into()),                                // 4
        ];
        let rec_ok = encode_rjt2(10_000, &rec_nodes, 0, 4, 2).expect("encode rec");
        assert!(verify_wire_bytes(&rec_ok));

        // Duplicate field label must fail closed with InvalidRecordType.
        let dup_nodes = [
            TermNode::NatTy,
            TermNode::NatLit(1),
            TermNode::RecVal(vec![("a".into(), Tm(1)), ("a".into(), Tm(1))]),
            TermNode::Proj(Tm(2), "a".into()),
        ];
        let dup_bytes = encode_rjt2(10_000, &dup_nodes, 0, 3, 1).expect("encode dup");
        assert_eq!(
            verify_wire_bytes_detailed(&dup_bytes),
            Err(WireError::Kernel(JudgeStop::Refusal(No::InvalidRecordType)))
        );

        // outS ((inS 42) : Sub Nat true 42) == 42 : Nat
        let sub_nodes = [
            TermNode::NatTy,                      // 0
            TermNode::NatLit(42),                 // 1
            TermNode::Sub(Tm(0), true, Tm(1)),    // 2: Sub Nat true 42
            TermNode::InS(Tm(1)),                 // 3: inS 42
            TermNode::Ann(Tm(3), Tm(2)),          // 4: (inS 42) : Sub Nat true 42
            TermNode::OutS(Tm(4)),                // 5: outS (...)
        ];
        let sub_ok = encode_rjt2(10_000, &sub_nodes, 0, 5, 1).expect("encode sub");
        assert!(verify_wire_bytes(&sub_ok));

        // Cubical subtype boundary mismatch: (inS 99) : Sub Nat true 42 MUST reject!
        let bad_sub_nodes = [
            TermNode::NatTy,                      // 0
            TermNode::NatLit(42),                 // 1
            TermNode::NatLit(99),                 // 2
            TermNode::Sub(Tm(0), true, Tm(1)),    // 3: Sub Nat true 42
            TermNode::InS(Tm(2)),                 // 4: inS 99
            TermNode::Ann(Tm(4), Tm(3)),          // 5: (inS 99) : Sub Nat true 42
            TermNode::OutS(Tm(5)),                // 6
        ];
        let bad_sub = encode_rjt2(10_000, &bad_sub_nodes, 0, 6, 2).expect("encode bad sub");
        assert_eq!(
            verify_wire_bytes_detailed(&bad_sub),
            Err(WireError::Kernel(JudgeStop::Refusal(No::TypeMismatch)))
        );
    }

    #[test]
    fn rjt2_big_nat_arithmetic_and_div_zero_reject() {
        use crate::bigint::BigUint;
        let expected_2_64 = BigUint::from_u64(u64::MAX).add(&BigUint::from_u64(1)).to_le_bytes();
        // u64::MAX + 1 == 2^64 : Nat
        let nodes = vec![
            TermNode::NatTy,
            TermNode::NatLit(u64::MAX),
            TermNode::NatLit(1),
            TermNode::NatBin(NatOp::Add, Tm(1), Tm(2)),
            TermNode::BigNatLit(expected_2_64),
        ];
        let payload = encode_rjt2(200, &nodes, 0, 3, 4).expect("encode add overflow");
        assert!(verify_wire_bytes(&payload));

        // 1 - u64::MAX == 0 : Nat (saturating Nat.sub)
        let sat_nodes = vec![
            TermNode::NatTy,
            TermNode::NatLit(1),
            TermNode::NatLit(u64::MAX),
            TermNode::NatBin(NatOp::Sub, Tm(1), Tm(2)),
            TermNode::NatLit(0),
        ];
        let sat_payload = encode_rjt2(200, &sat_nodes, 0, 3, 4).expect("encode sat sub");
        assert!(verify_wire_bytes(&sat_payload));

        // 5 / 0 == 0 : Nat MUST reject fail-closed
        let div0_nodes = vec![
            TermNode::NatTy,
            TermNode::NatLit(5),
            TermNode::NatLit(0),
            TermNode::NatBin(NatOp::Div, Tm(1), Tm(2)),
        ];
        let div0_payload = encode_rjt2(200, &div0_nodes, 0, 3, 2).expect("encode div0");
        assert!(!verify_wire_bytes(&div0_payload));
    }
}
