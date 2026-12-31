use std::fs::File;
use std::io::Read;

use crate::w2_i06::OracleError;

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

pub fn encode_hex_32(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for &b in bytes {
        let hi = (b >> 4) as usize;
        let lo = (b & 0x0F) as usize;
        if let (Some(&c1), Some(&c2)) = (HEX_LOWER.get(hi), HEX_LOWER.get(lo)) {
            out.push(c1 as char);
            out.push(c2 as char);
        }
    }
    out
}

pub fn parse_nonce_hex(hex: &str) -> Result<[u8; 32], OracleError> {
    let raw = hex.as_bytes();
    if raw.len() != 64 {
        return Err(OracleError::JsonInvalid);
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(*raw.get(i * 2).ok_or(OracleError::JsonInvalid)?)?;
        let lo = hex_nibble(*raw.get(i * 2 + 1).ok_or(OracleError::JsonInvalid)?)?;
        *slot = (hi << 4) | lo;
    }
    Ok(out)
}

#[inline]
fn hex_nibble(b: u8) -> Result<u8, OracleError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        _ => Err(OracleError::JsonInvalid),
    }
}

/// Generates a 256-bit CSPRNG lowercase hex nonce from `/dev/urandom` (Linux & macOS).
pub fn generate_nonce_hex() -> Result<String, OracleError> {
    let mut f = File::open("/dev/urandom").map_err(|_| OracleError::OracleInternal)?;
    let mut buf = [0u8; 32];
    f.read_exact(&mut buf).map_err(|_| OracleError::OracleInternal)?;
    Ok(encode_hex_32(&buf))
}
