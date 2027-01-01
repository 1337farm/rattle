//! Pure-std SHA-256 and archive integrity-before-parse (`WP-5g`, Verifier Invariant 1).

use std::collections::BTreeSet;

/// Pure-std SHA-256 digest (FIPS 180-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest(pub [u8; 32]);

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Compute SHA-256 over a byte slice.
pub fn sha256(data: &[u8]) -> Digest {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            let off = i * 4;
            w[i] = u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    Digest(out)
}

/// Format digest as lowercase hex.
pub fn hex_encode(d: Digest) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(64);
    for b in d.0 {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

/// Archive parse error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    MissingTrailer,
    DigestMismatch,
    MalformedHeader,
    InvalidModuleName,
    DuplicateModule(String),
}

/// Validated archive entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub name: String,
    pub body: Vec<u8>,
}

/// Validate a module name: non-empty, no newlines, no path traversal (`..`, `/`, `\`, NUL).
pub fn is_valid_module_name(name: &str) -> bool {
    if name.is_empty() || name.contains('\n') || name.contains('\r') || name.contains('\0') {
        return false;
    }
    if name.contains('/') || name.contains('\\') || name == ".." || name.contains("..") {
        return false;
    }
    true
}

/// Encode archive entries with trailing SHA-256 integrity footer.
pub fn encode_archive(entries: &[ArchiveEntry]) -> Result<Vec<u8>, ArchiveError> {
    let mut seen = BTreeSet::new();
    let mut buf = Vec::new();
    for e in entries {
        if !is_valid_module_name(&e.name) {
            return Err(ArchiveError::InvalidModuleName);
        }
        if !seen.insert(e.name.clone()) {
            return Err(ArchiveError::DuplicateModule(e.name.clone()));
        }
        buf.extend_from_slice(b"--@ module ");
        buf.extend_from_slice(e.name.as_bytes());
        buf.push(b'\n');
        buf.extend_from_slice(format!("--@ len {}\n", e.body.len()).as_bytes());
        buf.extend_from_slice(&e.body);
        buf.push(b'\n');
    }
    let hex = hex_encode(sha256(&buf));
    buf.extend_from_slice(b"--@ sha256 ");
    buf.extend_from_slice(hex.as_bytes());
    buf.push(b'\n');
    Ok(buf)
}

/// Parse archive verifying trailing SHA-256 BEFORE trusting any entry (Verifier Invariant 1).
pub fn parse_archive(bytes: &[u8]) -> Result<Vec<ArchiveEntry>, ArchiveError> {
    let marker = b"--@ sha256 ";
    if bytes.len() < marker.len() + 65 || !bytes.ends_with(b"\n") {
        return Err(ArchiveError::MissingTrailer);
    }
    let trailer_start = bytes.len() - (marker.len() + 65);
    if &bytes[trailer_start..trailer_start + marker.len()] != marker {
        return Err(ArchiveError::MissingTrailer);
    }
    let payload = &bytes[..trailer_start];
    let claimed = &bytes[trailer_start + marker.len()..bytes.len() - 1];
    let actual = hex_encode(sha256(payload));
    if claimed != actual.as_bytes() {
        return Err(ArchiveError::DigestMismatch);
    }

    let mut pos = 0usize;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    while pos < payload.len() {
        if !payload[pos..].starts_with(b"--@ module ") {
            return Err(ArchiveError::MalformedHeader);
        }
        let nl = payload[pos..].iter().position(|&b| b == b'\n').ok_or(ArchiveError::MalformedHeader)?;
        let name_bytes = &payload[pos + 11..pos + nl];
        let name = std::str::from_utf8(name_bytes).map_err(|_| ArchiveError::InvalidModuleName)?;
        if !is_valid_module_name(name) {
            return Err(ArchiveError::InvalidModuleName);
        }
        if !seen.insert(name.to_string()) {
            return Err(ArchiveError::DuplicateModule(name.to_string()));
        }
        pos += nl + 1;
        if !payload[pos..].starts_with(b"--@ len ") {
            return Err(ArchiveError::MalformedHeader);
        }
        let nl2 = payload[pos..].iter().position(|&b| b == b'\n').ok_or(ArchiveError::MalformedHeader)?;
        let len_str = std::str::from_utf8(&payload[pos + 8..pos + nl2]).map_err(|_| ArchiveError::MalformedHeader)?;
        let len: usize = len_str.parse().map_err(|_| ArchiveError::MalformedHeader)?;
        pos += nl2 + 1;
        if len.checked_add(1).and_then(|n| pos.checked_add(n)).map_or(true, |end| end > payload.len()) || payload[pos + len] != b'\n' {
            return Err(ArchiveError::MalformedHeader);
        }
        out.push(ArchiveEntry {
            name: name.to_string(),
            body: payload[pos..pos + len].to_vec(),
        });
        pos += len + 1;
    }
    Ok(out)
}
