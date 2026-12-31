#![forbid(unsafe_code)]

/// Execution mode for `WP5N-ABBA-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelMode {
    /// Candidate A: heap Vec in level::Sum, intermediate Vec in packed::unpack, cloning satisfy.
    Baseline,
    /// Candidate B: inline [u64; 8] level::Sum, streaming packed::unpack, undo-trail satisfy.
    ZeroAllocHot,
}

/// Deterministic kernel error / refusal code (never panics or wraps).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelErr {
    LevelOverflow,
    NoFrame,
    GasLimit(u8),
    InvalidHeight,
    TrustedRejected,
    MalformedBytecode,
    InvalidRecordType,
    ExtBoundaryScope,
    MalformedPlan,
    SealedDefinition,
}

/// Monotonic, non-wrapping gas/work budget (Verifier Invariant 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advice {
    pub spent: u64,
    pub most: u64,
    pub in_trial: bool,
}

impl Advice {
    pub fn new(most: u64) -> Self {
        Self {
            spent: 0,
            most,
            in_trial: false,
        }
    }

    /// Checked monotonic tick: never wraps past `u64::MAX`, always enforces `spent + work <= most`.
    #[inline]
    pub fn tick(&mut self, work: u64) -> Result<(), KernelErr> {
        let next = self.spent.saturating_add(work);
        if next > self.most || self.spent.checked_add(work).is_none() {
            self.spent = next;
            return Err(KernelErr::GasLimit(2));
        }
        self.spent = next;
        Ok(())
    }
}

/// Checked canonical unsigned LEB128 decoder refusing `u64` overflow with `NoFrame` (Verifier Invariant 1).
pub fn wire_uint(code: &[u8], at: &mut usize) -> Result<u64, KernelErr> {
    let mut out = 0u64;
    let mut shift = 0u32;
    loop {
        let &b = code.get(*at).ok_or(KernelErr::NoFrame)?;
        *at += 1;
        if shift == 63 && b > 1 {
            return Err(KernelErr::NoFrame);
        }
        if b == 0 && shift > 0 {
            return Err(KernelErr::NoFrame);
        }
        out |= u64::from(b & 0x7f) << shift;
        if (b & 0x80) == 0 {
            return Ok(out);
        }
        shift += 7;
        if shift > 63 {
            return Err(KernelErr::NoFrame);
        }
    }
}

pub fn encode_uint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
            out.push(b);
        } else {
            out.push(b);
            break;
        }
    }
}

/// Canonical universe level `(constant, sorted (param, offset))` with non-wrapping checked arithmetic
/// (Verifier Invariant 1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Level {
    pub constant: u64,
    pub pairs: Vec<(u32, u64)>,
}

impl Level {
    pub fn constant(c: u64) -> Self {
        Self {
            constant: c,
            pairs: Vec::new(),
        }
    }

    /// Normalize `(constant, raw_pairs)` using either Candidate A (`Vec<u64>`) or Candidate B (inline `[u64; 8]`).
    pub fn normal(
        mut constant: u64,
        raw_pairs: &[(u32, u64)],
        mode: KernelMode,
        adv: &mut Advice,
    ) -> Result<Self, KernelErr> {
        adv.tick(1)?;
        match mode {
            KernelMode::Baseline => {
                let mut offsets: Vec<(u32, u64)> = Vec::with_capacity(raw_pairs.len());
                for &(p, k) in raw_pairs {
                    if k > constant {
                        constant = k;
                    }
                    offsets.push((p, k));
                }
                offsets.sort_by_key(|(p, _)| *p);
                let mut merged: Vec<(u32, u64)> = Vec::with_capacity(offsets.len());
                for (p, k) in offsets {
                    if let Some(last) = merged.last_mut() {
                        if last.0 == p {
                            if k > last.1 {
                                last.1 = k;
                            }
                            continue;
                        }
                    }
                    merged.push((p, k));
                }
                Ok(Self {
                    constant,
                    pairs: merged,
                })
            }
            KernelMode::ZeroAllocHot => {
                if raw_pairs.len() <= 8 {
                    let mut buf = [(0u32, 0u64); 8];
                    let mut len = 0usize;
                    for &(p, k) in raw_pairs {
                        if k > constant {
                            constant = k;
                        }
                        let mut found = false;
                        for item in buf.iter_mut().take(len) {
                            if item.0 == p {
                                if k > item.1 {
                                    item.1 = k;
                                }
                                found = true;
                                break;
                            }
                        }
                        if !found {
                            buf[len] = (p, k);
                            len += 1;
                        }
                    }
                    // Insertion sort for `<= 8` inline entries
                    for i in 1..len {
                        let key = buf[i];
                        let mut j = i;
                        while j > 0 && buf[j - 1].0 > key.0 {
                            buf[j] = buf[j - 1];
                            j -= 1;
                        }
                        buf[j] = key;
                    }
                    Ok(Self {
                        constant,
                        pairs: buf[..len].to_vec(),
                    })
                } else {
                    Self::normal(constant, raw_pairs, KernelMode::Baseline, adv)
                }
            }
        }
    }

    /// Checked successor `u + 1` (Verifier Invariant 1: never wraps at `u64::MAX`).
    pub fn succ(&self, mode: KernelMode, adv: &mut Advice) -> Result<Self, KernelErr> {
        let next_c = self.constant.checked_add(1).ok_or(KernelErr::LevelOverflow)?;
        let mut next_pairs = Vec::with_capacity(self.pairs.len());
        for &(p, k) in &self.pairs {
            let nk = k.checked_add(1).ok_or(KernelErr::LevelOverflow)?;
            next_pairs.push((p, nk));
        }
        Self::normal(next_c, &next_pairs, mode, adv)
    }

    /// Checked max `max(a, b)`.
    pub fn max(a: &Self, b: &Self, mode: KernelMode, adv: &mut Advice) -> Result<Self, KernelErr> {
        let c = a.constant.max(b.constant);
        let mut combined = Vec::with_capacity(a.pairs.len() + b.pairs.len());
        combined.extend_from_slice(&a.pairs);
        combined.extend_from_slice(&b.pairs);
        Self::normal(c, &combined, mode, adv)
    }

    /// Two-pointer sorted comparison `a <= b` (`at_most(succ(u), u)` is always `false`).
    pub fn at_most(a: &Self, b: &Self) -> bool {
        if a.constant > b.constant {
            return false;
        }
        let mut j = 0usize;
        for &(pa, ka) in &a.pairs {
            while j < b.pairs.len() && b.pairs[j].0 < pa {
                j += 1;
            }
            if j < b.pairs.len() && b.pairs[j].0 == pa {
                if ka > b.pairs[j].1 {
                    return false;
                }
            } else {
                return false;
            }
        }
        true
    }

    pub fn word(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        h ^= self.constant;
        h = h.wrapping_mul(0x100000001b3);
        for &(p, k) in &self.pairs {
            h ^= p as u64;
            h = h.wrapping_mul(0x100000001b3);
            h ^= k;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }
}
