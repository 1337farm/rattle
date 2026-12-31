#![forbid(unsafe_code)]

use crate::w5f_i01::{put_u64, BytesMode, DecodeError, Reader};

/// `ReadKind` variants (tags 0..=15 excluding reserved tags 3 and 4, Verifier Invariant 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReadKind {
    Def,
    Type,
    Data,
    Record,
    Level,
    Face,
}

impl ReadKind {
    pub fn tag(self) -> u8 {
        match self {
            ReadKind::Def => 0,
            ReadKind::Type => 1,
            ReadKind::Data => 2,
            ReadKind::Record => 5,
            ReadKind::Level => 6,
            ReadKind::Face => 7,
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, DecodeError> {
        match tag {
            0 => Ok(ReadKind::Def),
            1 => Ok(ReadKind::Type),
            2 => Ok(ReadKind::Data),
            5 => Ok(ReadKind::Record),
            6 => Ok(ReadKind::Level),
            7 => Ok(ReadKind::Face),
            other => Err(DecodeError::InvalidTag(other)),
        }
    }
}

/// Owned read record for canonical `ARD2` encoding (Verifier Invariant 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedRead {
    pub name: String,
    pub kind: ReadKind,
    pub hash: u64,
    pub owner: Option<String>,
}

/// Order-independent canonical `encode_reads` (Verifier Invariant 5):
/// sorts by `(name, kind.tag(), hash, owner)` and deduplicates so any permutation produces
/// byte-identical output.
pub fn encode_reads(reads: &[OwnedRead]) -> Vec<u8> {
    let mut sorted: Vec<&OwnedRead> = reads.iter().collect();
    sorted.sort_by(|a, b| {
        (a.name.as_str(), a.kind.tag(), a.hash, a.owner.as_deref())
            .cmp(&(b.name.as_str(), b.kind.tag(), b.hash, b.owner.as_deref()))
    });
    sorted.dedup_by(|a, b| {
        a.name == b.name && a.kind == b.kind && a.hash == b.hash && a.owner == b.owner
    });

    let mut names: Vec<&str> = Vec::new();
    for r in &sorted {
        if !names.contains(&r.name.as_str()) {
            names.push(r.name.as_str());
        }
        if let Some(ref o) = r.owner {
            if !names.contains(&o.as_str()) {
                names.push(o.as_str());
            }
        }
    }
    names.sort_unstable();

    let mut out = Vec::new();
    out.extend_from_slice(b"ARD2");
    put_u64(&mut out, names.len() as u64);
    for n in &names {
        put_u64(&mut out, n.len() as u64);
        out.extend_from_slice(n.as_bytes());
    }
    put_u64(&mut out, sorted.len() as u64);
    for r in &sorted {
        let name_ix = names.binary_search(&r.name.as_str()).unwrap_or(0) as u64 + 1;
        let owner_ix = match &r.owner {
            None => 0u64,
            Some(o) => names.binary_search(&o.as_str()).unwrap_or(0) as u64 + 1,
        };
        put_u64(&mut out, name_ix);
        out.push(r.kind.tag());
        put_u64(&mut out, r.hash);
        put_u64(&mut out, owner_ix);
    }
    out
}

/// Strict `ARD2` decoder rejecting trailing bytes, reserved tags (3, 4), and out-of-range indices.
pub fn decode_reads(blob: &[u8], mode: BytesMode) -> Result<Vec<OwnedRead>, DecodeError> {
    let mut r = Reader::new(blob);
    let magic = r.take_slice(4)?;
    if magic != b"ARD2" {
        return Err(DecodeError::InvalidTag(0xff));
    }
    let name_count = r.checked_count(1, mode)?;
    let mut names: Vec<&str> = Vec::with_capacity(name_count);
    for _ in 0..name_count {
        let len = r.checked_count(1, mode)?;
        let raw = r.take_slice(len)?;
        let s = core::str::from_utf8(raw).map_err(|_| DecodeError::InvalidTag(0xfe))?;
        names.push(s);
    }
    let read_count = r.checked_count(4, mode)?;
    let mut out = Vec::with_capacity(read_count);
    for _ in 0..read_count {
        let name_ix = usize::try_from(r.uint(mode)?).map_err(|_| DecodeError::Overflow)?;
        if name_ix == 0 || name_ix - 1 >= names.len() {
            return Err(DecodeError::OutOfBounds);
        }
        let tag_byte = *r.take_slice(1)?.first().ok_or(DecodeError::Truncated)?;
        let kind = ReadKind::from_tag(tag_byte)?;
        let hash = r.uint(mode)?;
        let owner_ix = usize::try_from(r.uint(mode)?).map_err(|_| DecodeError::Overflow)?;
        let owner = if owner_ix == 0 {
            None
        } else if owner_ix - 1 < names.len() {
            Some(names[owner_ix - 1].to_string())
        } else {
            return Err(DecodeError::OutOfBounds);
        };
        out.push(OwnedRead {
            name: names[name_ix - 1].to_string(),
            kind,
            hash,
            owner,
        });
    }
    r.finish()?;
    Ok(out)
}
