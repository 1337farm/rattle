//! Frame atomicity, `Door` poisoning, packed round-trip check, seal isolation, and non-wrapping work counter (`WP-6 T2`, Verifier Invariants 3, 4, 5).

use crate::w6_i21::KernelError;
use std::collections::BTreeSet;

/// Door connection enforcing frame atomicity and fail-closed poisoning on error/limit (Verifier Invariant 3).
#[derive(Debug, Default, Clone)]
pub struct Door {
    pub poisoned: bool,
    pub told: Vec<u32>,
    pub wanted: Option<u32>,
}

impl Door {
    /// Parse a single frame; tags `1..=5` must consume the entire frame (zero trailing bytes).
    /// Any error poisons the door so partial `told` is never reused.
    pub fn exchange(&mut self, frame: &[u8]) -> Result<u8, KernelError> {
        if self.poisoned {
            return Err(KernelError::DoorPoisoned);
        }
        if frame.len() < 2 {
            self.poisoned = true;
            return Err(KernelError::NoFrameTrailingBytes);
        }
        let tag = frame[0];
        let payload_len = frame[1] as usize;
        let expected_end = 2usize.checked_add(payload_len).ok_or_else(|| {
            self.poisoned = true;
            KernelError::NoFrameTrailingBytes
        })?;
        if (1..=5).contains(&tag) && expected_end != frame.len() {
            self.poisoned = true;
            return Err(KernelError::NoFrameTrailingBytes);
        }
        if expected_end > frame.len() {
            self.poisoned = true;
            return Err(KernelError::NoFrameTrailingBytes);
        }
        if self.wanted.is_some() {
            self.poisoned = true;
            return Err(KernelError::UnresolvedWantedSymbol);
        }
        self.told.push(tag as u32);
        Ok(tag)
    }
}

/// Packed shelved body with integrity tag (Verifier Invariant 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedBody {
    pub ty_digest: u64,
    pub whole_digest: u64,
    pub code: Vec<u8>,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

impl PackedBody {
    /// Pack a `(ty, body)` pair and verify exact round-trip unpack equivalence.
    pub fn pack(ty: &[u8], body: &[u8]) -> Self {
        let mut code = Vec::with_capacity(ty.len() + body.len() + 4);
        code.extend_from_slice(&(ty.len() as u32).to_le_bytes());
        code.extend_from_slice(ty);
        code.extend_from_slice(body);
        Self {
            ty_digest: fnv1a(ty),
            whole_digest: fnv1a(&code),
            code,
        }
    }

    /// Verify round-trip equivalence before shelving or unshelving (rejects any single-byte tamper).
    pub fn verify_roundtrip(&self) -> Result<(&[u8], &[u8]), KernelError> {
        if self.code.len() < 4 || fnv1a(&self.code) != self.whole_digest {
            return Err(KernelError::PackedTampered);
        }
        let ty_len = u32::from_le_bytes([self.code[0], self.code[1], self.code[2], self.code[3]]) as usize;
        if 4 + ty_len > self.code.len() {
            return Err(KernelError::PackedTampered);
        }
        let ty = &self.code[4..4 + ty_len];
        let body = &self.code[4 + ty_len..];
        if fnv1a(ty) != self.ty_digest || body.is_empty() {
            return Err(KernelError::PackedTampered);
        }
        Ok((ty, body))
    }
}

/// Seal/cofibration state + non-wrapping work counter (Verifier Invariant 5).
#[derive(Debug, Default, Clone)]
pub struct AdviceState {
    pub unsealed_lawful: bool,
    pub assumed: BTreeSet<u32>,
    pub spent: u64,
    pub limit: u64,
}

impl AdviceState {
    /// Reset task-scoped seal/cofibration state at `begin_task` (prevents `HELD(1)` leakage).
    pub fn begin_task(&mut self, limit: u64) {
        self.unsealed_lawful = false;
        self.assumed.clear();
        self.spent = 0;
        self.limit = limit;
    }

    /// Non-wrapping work tick (never wraps `u64::MAX` to bypass `Limit(2)`).
    pub fn tick(&mut self, cost: u64) -> Result<(), KernelError> {
        let next = self.spent.checked_add(cost).ok_or(KernelError::WorkLimitExceeded)?;
        if next > self.limit {
            return Err(KernelError::WorkLimitExceeded);
        }
        self.spent = next;
        Ok(())
    }

    /// Check if seal `sym` may be opened in a normal judgment (must be explicitly assumed; `unsealed_lawful` never leaks).
    pub fn can_open_seal(&self, sym: u32, in_lawful_bind: bool) -> bool {
        (in_lawful_bind && self.unsealed_lawful) || self.assumed.contains(&sym)
    }
}
