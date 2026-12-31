//! Canonical `Char` UTF-8 scalar bijection (`WP-5c`, Verifier Invariant 3).

use crate::w5c_i01::{from_u64, to_u64_exact};

/// Validation error for `Char` decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharError {
    InvalidUtf8,
    Empty,
    MultipleScalars,
    InvalidScalarCodepoint,
}

/// Decode a canonical UTF-8 byte sequence representing exactly one Unicode scalar value.
pub fn decode_char_utf8(bytes: &[u8]) -> Result<char, CharError> {
    if bytes.is_empty() {
        return Err(CharError::Empty);
    }
    let s = std::str::from_utf8(bytes).map_err(|_| CharError::InvalidUtf8)?;
    let mut chars = s.chars();
    let ch = chars.next().ok_or(CharError::Empty)?;
    if chars.next().is_some() {
        return Err(CharError::MultipleScalars);
    }
    Ok(ch)
}

/// Encode a `char` into its canonical UTF-8 bytes.
pub fn encode_char_utf8(ch: char) -> Vec<u8> {
    let mut buf = [0u8; 4];
    ch.encode_utf8(&mut buf).as_bytes().to_vec()
}

/// Convert canonical LE `Nat` bytes to a Unicode scalar `char`, rejecting surrogates and `>= 0x110000` / `>= 2^64`.
pub fn nat_to_char(nat: &[u8]) -> Result<char, CharError> {
    let val = to_u64_exact(nat).ok_or(CharError::InvalidScalarCodepoint)?;
    let cp = u32::try_from(val).map_err(|_| CharError::InvalidScalarCodepoint)?;
    char::from_u32(cp).ok_or(CharError::InvalidScalarCodepoint)
}

/// Convert a Unicode scalar `char` into canonical LE `Nat` bytes.
pub fn char_to_nat(ch: char) -> Vec<u8> {
    from_u64(ch as u64)
}
