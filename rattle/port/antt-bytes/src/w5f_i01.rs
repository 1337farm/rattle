#![forbid(unsafe_code)]

/// Execution mode for `WP5F-ABBA-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BytesMode {
    /// Candidate A: baseline Vec re-encode level check, loop-based XXH64 stripe, general uint loop.
    Baseline,
    /// Candidate B: zero-alloc canonical LEB128 check, register-hoisted 4-lane XXH64, 1-byte uint fast path.
    FastPath,
}

/// Binary decode error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    Overflow,
    NonCanonical,
    OutOfBounds,
    TrailingBytes,
    InvalidTag(u8),
}

/// Encode `u64` as canonical unsigned LEB128.
pub fn put_u64(out: &mut Vec<u8>, mut v: u64) {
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

/// Encode `u128` as canonical unsigned LEB128.
pub fn put_u128(out: &mut Vec<u8>, mut v: u128) {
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

/// Zero-copy binary reader enforcing Verifier Invariants 1 & 2:
/// - Strict 64/128-bit LEB128 bounds (`shift == 63 && b > 1`, `shift == 126 && b > 3`)
/// - Canonicality (`b == 0 && shift > 0` rejected)
/// - Checked `usize::try_from` and upfront remaining-byte bounds checks.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    pub bytes: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    #[inline]
    pub fn left(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    #[inline]
    pub fn uint(&mut self, mode: BytesMode) -> Result<u64, DecodeError> {
        if mode == BytesMode::FastPath {
            if let Some(&b) = self.bytes.get(self.pos) {
                if b < 0x80 {
                    self.pos += 1;
                    return Ok(u64::from(b));
                }
            }
        }
        self.long_uint()
    }

    #[cold]
    fn long_uint(&mut self) -> Result<u64, DecodeError> {
        let mut out: u64 = 0;
        let mut shift: u32 = 0;
        loop {
            let &b = self.bytes.get(self.pos).ok_or(DecodeError::Truncated)?;
            self.pos += 1;
            if shift == 63 && b > 1 {
                return Err(DecodeError::Overflow);
            }
            if b == 0 && shift > 0 {
                return Err(DecodeError::NonCanonical);
            }
            out |= u64::from(b & 0x7f) << shift;
            if (b & 0x80) == 0 {
                return Ok(out);
            }
            shift += 7;
            if shift > 63 {
                return Err(DecodeError::Overflow);
            }
        }
    }

    pub fn uint128(&mut self) -> Result<u128, DecodeError> {
        let mut out: u128 = 0;
        let mut shift: u32 = 0;
        loop {
            let &b = self.bytes.get(self.pos).ok_or(DecodeError::Truncated)?;
            self.pos += 1;
            if shift == 126 && b > 3 {
                return Err(DecodeError::Overflow);
            }
            if b == 0 && shift > 0 {
                return Err(DecodeError::NonCanonical);
            }
            out |= u128::from(b & 0x7f) << shift;
            if (b & 0x80) == 0 {
                return Ok(out);
            }
            shift += 7;
            if shift > 126 {
                return Err(DecodeError::Overflow);
            }
        }
    }

    /// Checked `usize` length decode with upfront `min_elem_bytes` bound (Verifier Invariant 2).
    pub fn checked_count(&mut self, min_elem_bytes: usize, mode: BytesMode) -> Result<usize, DecodeError> {
        let raw = self.uint(mode)?;
        let len = usize::try_from(raw).map_err(|_| DecodeError::Overflow)?;
        let max_possible = if min_elem_bytes == 0 {
            self.left()
        } else {
            self.left() / min_elem_bytes
        };
        if len > max_possible {
            return Err(DecodeError::OutOfBounds);
        }
        Ok(len)
    }

    pub fn take_slice(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(len).ok_or(DecodeError::Overflow)?;
        if end > self.bytes.len() {
            return Err(DecodeError::Truncated);
        }
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    /// Validate and return the raw canonical LEB128 slice for a level entry.
    pub fn read_level_slice(&mut self, mode: BytesMode) -> Result<&'a [u8], DecodeError> {
        let start = self.pos;
        let val = self.uint(mode)?;
        let slice = &self.bytes[start..self.pos];
        if mode == BytesMode::Baseline {
            let mut again = Vec::new();
            put_u64(&mut again, val);
            if again.as_slice() != slice {
                return Err(DecodeError::NonCanonical);
            }
        }
        Ok(slice)
    }

    pub fn finish(&self) -> Result<(), DecodeError> {
        if self.pos != self.bytes.len() {
            Err(DecodeError::TrailingBytes)
        } else {
            Ok(())
        }
    }
}
