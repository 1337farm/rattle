//! Pure-`std` decoder primitives matching `antt/kernels/judge/src/load.rs`
//! (unsigned LEB128, `below(n)`, backward relative DAG index `back(i)`, length-prefixed
//! `bytes`/`text`, guarded `list`, and syntactic place bitmask constants).

/// Syntactic place bitmask flags matching `antt/kernels/judge/src/load.rs`.
pub const PLACE_T: u32 = 1;
pub const PLACE_K: u32 = 2;
pub const PLACE_D: u32 = 4;
pub const PLACE_N: u32 = 8;
pub const PLACE_R: u32 = 16;
pub const PLACE_PHI: u32 = 32;
pub const PLACE_S: u32 = 64;
pub const PLACE_STATED: u32 = 53;
pub const PLACE_LISTED: u32 = 1 << 31;

/// Failure returned when decoding malformed or overflowing `antt` raw-term streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    Truncated,
    VarintOverflow,
    OutOfRange,
    InvalidBackRef,
    InvalidUtf8,
    ListTooLarge,
}

/// Cursor over an `antt` raw-term byte slice using unsigned LEB128 encoding.
#[derive(Debug, Clone)]
pub struct AnttReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> AnttReader<'a> {
    /// Create a new reader positioned at byte `0`.
    #[must_use]
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Number of unread bytes remaining.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// Current byte offset.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Read a single raw byte.
    pub fn byte(&mut self) -> Result<u8, LoadError> {
        let b = *self.data.get(self.pos).ok_or(LoadError::Truncated)?;
        self.pos += 1;
        Ok(b)
    }

    /// Read a canonical unsigned LEB128 `u64` (`long()`).
    pub fn long(&mut self) -> Result<u64, LoadError> {
        let mut out = 0u64;
        let mut shift = 0u32;
        loop {
            let b = self.byte()?;
            let low = u64::from(b & 0x7F);
            if shift == 63 && low > 1 {
                return Err(LoadError::VarintOverflow);
            }
            out |= low << shift;
            if (b & 0x80) == 0 {
                return Ok(out);
            }
            shift = shift.checked_add(7).ok_or(LoadError::VarintOverflow)?;
            if shift >= 64 {
                return Err(LoadError::VarintOverflow);
            }
        }
    }

    /// Read a canonical unsigned LEB128 `u32` (`uint()`).
    pub fn uint(&mut self) -> Result<u32, LoadError> {
        let v = self.long()?;
        u32::try_from(v).map_err(|_| LoadError::OutOfRange)
    }

    /// Read an unsigned LEB128 `u128` (`rank()`).
    pub fn rank(&mut self) -> Result<u128, LoadError> {
        let mut out = 0u128;
        let mut shift = 0u32;
        loop {
            let b = self.byte()?;
            let low = u128::from(b & 0x7F);
            if shift == 126 && low > 3 {
                return Err(LoadError::VarintOverflow);
            }
            out |= low << shift;
            if (b & 0x80) == 0 {
                return Ok(out);
            }
            shift = shift.checked_add(7).ok_or(LoadError::VarintOverflow)?;
            if shift >= 128 {
                return Err(LoadError::VarintOverflow);
            }
        }
    }

    /// Read an unsigned index strictly less than `limit` (`below(n)`).
    pub fn below(&mut self, limit: usize) -> Result<usize, LoadError> {
        let v = self.long()?;
        let idx = usize::try_from(v).map_err(|_| LoadError::OutOfRange)?;
        if idx < limit {
            Ok(idx)
        } else {
            Err(LoadError::OutOfRange)
        }
    }

    /// Read a backward relative DAG reference strictly before `current_index` (`back(i)`).
    pub fn back(&mut self, current_index: usize) -> Result<usize, LoadError> {
        let delta = usize::try_from(self.long()?).map_err(|_| LoadError::InvalidBackRef)?;
        if delta == 0 {
            return Err(LoadError::InvalidBackRef);
        }
        current_index
            .checked_sub(delta)
            .ok_or(LoadError::InvalidBackRef)
    }

    /// Read a length-prefixed byte slice (`bytes()`).
    pub fn bytes(&mut self) -> Result<&'a [u8], LoadError> {
        let len = usize::try_from(self.long()?).map_err(|_| LoadError::OutOfRange)?;
        let end = self.pos.checked_add(len).ok_or(LoadError::Truncated)?;
        let slice = self.data.get(self.pos..end).ok_or(LoadError::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    /// Read a length-prefixed UTF-8 string (`text()`).
    pub fn text(&mut self) -> Result<&'a str, LoadError> {
        std::str::from_utf8(self.bytes()?).map_err(|_| LoadError::InvalidUtf8)
    }

    /// Read a guarded length-prefixed list (`list(one)`), matching `n.min(remaining) >> 30 == 0`.
    pub fn list<T, F>(&mut self, mut one: F) -> Result<Vec<T>, LoadError>
    where
        F: FnMut(&mut Self) -> Result<T, LoadError>,
    {
        let n = usize::try_from(self.long()?).map_err(|_| LoadError::ListTooLarge)?;
        if (n.min(self.remaining()) >> 30) != 0 {
            return Err(LoadError::ListTooLarge);
        }
        let mut out = Vec::with_capacity(n.min(self.remaining()));
        for _ in 0..n {
            out.push(one(self)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leb128_backref_text_and_list_roundtrip() {
        // 0xAC 0x02 = 300; 0x02 = back(5) -> 3; 0x02 'h' 'i' = "hi"; list [1, 2]
        let buf = [
            0xAC, 0x02, // long = 300
            0x02,       // back(5) => 3
            0x02, b'h', b'i', // text = "hi"
            0x02, 0x01, 0x02, // list [1, 2]
        ];
        let mut r = AnttReader::new(&buf);
        assert_eq!(r.long(), Ok(300));
        assert_eq!(r.back(5), Ok(3));
        assert_eq!(r.text(), Ok("hi"));
        assert_eq!(r.list(|cr| cr.uint()), Ok(vec![1, 2]));
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn rejects_invalid_backref_and_overflow() {
        let mut r_zero = AnttReader::new(&[0x00]);
        assert_eq!(r_zero.back(5), Err(LoadError::InvalidBackRef));
        let mut r_past = AnttReader::new(&[0x06]);
        assert_eq!(r_past.back(5), Err(LoadError::InvalidBackRef));
        let mut r_ovf = AnttReader::new(&[0xFF; 10]);
        assert_eq!(r_ovf.long(), Err(LoadError::VarintOverflow));
        assert_eq!(PLACE_STATED, PLACE_T | PLACE_D | PLACE_R | PLACE_PHI);
    }
}
