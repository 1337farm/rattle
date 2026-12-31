//! Envelope header-line uniqueness & `has_its_sum` framing (`WP-5g`, Verifier Invariant 2).

use crate::w5g_i01::{hex_encode, sha256};
use std::collections::BTreeSet;

/// Envelope framing errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeError {
    MissingHeadSum,
    HeadSumNotFinalLine,
    HeadSumMismatch,
    DuplicateSingletonKey(String),
    MalformedLine,
}

const SINGLETON_KEYS: [&str; 5] = [
    "--@ head ",
    "--@ shows ",
    "--@ directory ",
    "--@ seal ",
    "--@ content ",
];

/// Build an envelope head with a trailing `--@ head <sha256>\n` over all preceding bytes.
pub fn seal_envelope_head(lines: &[&str]) -> Result<String, EnvelopeError> {
    let mut seen = BTreeSet::new();
    let mut buf = String::new();
    for line in lines {
        if line.contains('\n') || line.contains('\r') {
            return Err(EnvelopeError::MalformedLine);
        }
        for key in SINGLETON_KEYS {
            if line.starts_with(key) {
                if key == "--@ head " {
                    return Err(EnvelopeError::DuplicateSingletonKey(key.trim().to_string()));
                }
                if !seen.insert(key) {
                    return Err(EnvelopeError::DuplicateSingletonKey(key.trim().to_string()));
                }
            }
        }
        buf.push_str(line);
        buf.push('\n');
    }
    let digest = hex_encode(sha256(buf.as_bytes()));
    buf.push_str("--@ head ");
    buf.push_str(&digest);
    buf.push('\n');
    Ok(buf)
}

/// Verify envelope head uniqueness & `has_its_sum` framing strictly on `&head[..line_start]`.
pub fn verify_envelope_head(head: &str) -> Result<(), EnvelopeError> {
    if !head.ends_with('\n') {
        return Err(EnvelopeError::MissingHeadSum);
    }
    let body_without_last_nl = &head[..head.len() - 1];
    let line_start = body_without_last_nl.rfind('\n').map_or(0, |i| i + 1);
    let last_line = &body_without_last_nl[line_start..];
    let claimed = last_line.strip_prefix("--@ head ").ok_or(EnvelopeError::HeadSumNotFinalLine)?;

    let prefix = &head[..line_start];
    let mut seen = BTreeSet::new();
    for line in prefix.split('\n') {
        if line.is_empty() {
            continue;
        }
        for key in SINGLETON_KEYS {
            if line.starts_with(key) {
                if key == "--@ head " || !seen.insert(key) {
                    return Err(EnvelopeError::DuplicateSingletonKey(key.trim().to_string()));
                }
            }
        }
    }
    let expected = hex_encode(sha256(prefix.as_bytes()));
    if claimed != expected {
        return Err(EnvelopeError::HeadSumMismatch);
    }
    Ok(())
}
